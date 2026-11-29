"""Sondes système en lecture seule (stdlib uniquement).

Linux : /proc, /sys, df. Windows : subprocess PowerShell Get-CimInstance.
Chaque sonde : name() + poll() -> Metric dict {"probe", "timestamp", "samples": [...]}.
"""

import os
import subprocess
import threading
import time

from .timeutil import now_unix


def _sample(label, value, unit):
    return {"label": label, "value": float(value), "unit": unit}


def _metric(probe, samples):
    return {"probe": probe, "timestamp": now_unix(), "samples": samples}


def _run(cmd):
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=10)
        if proc.returncode == 0:
            return proc.stdout
    except (OSError, subprocess.SubprocessError):
        pass
    return None


class _CpuProbe:
    name = "cpu"

    def __init__(self):
        self._lock = threading.Lock()
        self._prev = None

    @staticmethod
    def _read():
        if sys_platform_win():
            out = _run(["powershell", "-NoProfile", "-Command",
                        "(Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average"])
            if out is None:
                return None
            try:
                pct = float(out.strip())
            except ValueError:
                return None
            return (pct, 100.0, 0)
        try:
            with open("/proc/stat") as f:
                lines = f.readlines()
        except OSError:
            return None
        global_line = None
        cores = 0
        for line in lines:
            if line.startswith("cpu "):
                global_line = line
            elif line.startswith("cpu") and line[3:4].isdigit():
                cores += 1
        if global_line is None:
            return None
        fields = [int(x) for x in global_line.split()[1:]]
        idle = fields[3] + (fields[4] if len(fields) > 4 else 0)
        total = sum(fields)
        return (total - idle, total, cores)

    def poll(self):
        cur = self._read()
        if cur is None:
            return _metric(self.name, [])
        with self._lock:
            prev = self._prev
            if prev is None:
                time.sleep(0.2)
                cur2 = self._read()
                if cur2 is not None:
                    dbusy = max(0, cur2[0] - cur[0])
                    dtotal = max(0, cur2[1] - cur[1])
                    pct = dbusy / dtotal * 100.0 if dtotal > 0 else 0.0
                    cur = cur2
                else:
                    pct = 0.0
            else:
                dbusy = max(0, cur[0] - prev[0])
                dtotal = max(0, cur[1] - prev[1])
                pct = dbusy / dtotal * 100.0 if dtotal > 0 else 0.0
            self._prev = (cur[0], cur[1])
        samples = [_sample("global", pct, "%")]
        for i in range(cur[2]):
            samples.append(_sample(f"cpu{i}", pct / max(1, cur[2]), "%"))
        return _metric(self.name, samples)


class _RamProbe:
    name = "ram"

    def poll(self):
        if sys_platform_win():
            out = _run(["powershell", "-NoProfile", "-Command",
                        "$os = Get-CimInstance Win32_OperatingSystem; "
                        "\"$([math]::Round($os.TotalVisibleMemorySize/1024)) $([math]::Round($os.FreePhysicalMemory/1024))\""])
            if out is None:
                return _metric(self.name, [])
            parts = out.split()
            if len(parts) < 2:
                return _metric(self.name, [])
            total_kb, free_kb = int(parts[0]), int(parts[1])
            avail_kb = total_kb - min(free_kb, total_kb)
        else:
            try:
                with open("/proc/meminfo") as f:
                    content = f.read()
            except OSError:
                return _metric(self.name, [])
            total_kb = avail_kb = 0
            for line in content.splitlines():
                if line.startswith("MemTotal:"):
                    total_kb = int(line.split()[1])
                elif line.startswith("MemAvailable:"):
                    avail_kb = int(line.split()[1])
        total = total_kb * 1024.0
        used = max(0, total_kb - min(avail_kb, total_kb)) * 1024.0
        pct = used / total * 100.0 if total > 0 else 0.0
        gb = 1073741824.0
        return _metric(self.name, [
            _sample("used_percent", pct, "%"),
            _sample("used", used / gb, "Gio"),
            _sample("total", total / gb, "Gio"),
        ])


class _DiskProbe:
    name = "disk"

    _SKIP_FS = {
        "proc", "sysfs", "devtmpfs", "devpts", "tmpfs", "cgroup", "cgroup2", "overlay",
        "squashfs", "ramfs", "fusectl", "mqueue", "hugetlbfs", "configfs", "debugfs",
        "tracefs", "securityfs", "pstore", "bpf", "autofs", "binfmt_misc", "nsfs",
    }

    def _mounts(self):
        if sys_platform_win():
            out = _run(["powershell", "-NoProfile", "-Command",
                        "Get-CimInstance Win32_LogicalDisk -Filter \"DriveType=3\" | Select-Object -ExpandProperty DeviceID"])
            if out is None:
                return []
            return [f"{l.strip()}:\\" for l in out.splitlines() if l.strip()]
        try:
            with open("/proc/mounts") as f:
                lines = f.readlines()
        except OSError:
            return []
        seen, out = set(), []
        for line in lines:
            fields = line.split()
            if len(fields) < 3:
                continue
            mount, fs = fields[1].replace("\\040", " "), fields[2]
            if fs in self._SKIP_FS or mount in seen:
                continue
            seen.add(mount)
            out.append(mount)
        return out

    def _df_kb(self, mount):
        if sys_platform_win():
            letter = mount.rstrip("\\")
            out = _run(["powershell", "-NoProfile", "-Command",
                        f"$d = Get-CimInstance Win32_LogicalDisk -Filter \"DeviceID='{letter}'\"; "
                        f"\"$([math]::Round($d.Size/1024)) $([math]::Round(($d.Size-$d.FreeSpace)/1024))\""])
            if out is None:
                return None
            parts = out.split()
            if len(parts) < 2:
                return None
            return int(parts[0]), int(parts[1])
        out = _run(["df", "-Pk", mount])
        if out is None:
            return None
        lines = out.splitlines()
        if len(lines) < 2:
            return None
        fields = lines[1].split()
        if len(fields) < 3:
            return None
        try:
            return int(fields[1]), int(fields[2])
        except ValueError:
            return None

    def poll(self):
        samples = []
        for mount in self._mounts():
            r = self._df_kb(mount)
            if r is None:
                continue
            total_kb, used_kb = r
            total, used = total_kb * 1024.0, used_kb * 1024.0
            pct = used / total * 100.0 if total > 0 else 0.0
            gb = 1073741824.0
            samples.append(_sample(f"{mount} used_percent", pct, "%"))
            samples.append(_sample(f"{mount} used", used / gb, "Gio"))
        return _metric(self.name, samples)


class _NetworkProbe:
    name = "network"

    def poll(self):
        samples = []
        if sys_platform_win():
            out = _run(["powershell", "-NoProfile", "-Command",
                        "Get-NetAdapterStatistics | Select-Object Name,ReceivedBytes,SentBytes | ConvertTo-Csv -NoTypeInformation"])
            ifaces = []
            if out:
                for line in out.splitlines()[1:]:
                    f = [x.strip('"') for x in line.split(",")]
                    if len(f) >= 3:
                        try:
                            ifaces.append((f[0], int(f[1]), int(f[2])))
                        except ValueError:
                            pass
        else:
            try:
                with open("/proc/net/dev") as f:
                    lines = f.readlines()[2:]
            except OSError:
                lines = []
            ifaces = []
            for line in lines:
                if ":" not in line:
                    continue
                name, rest = line.split(":", 1)
                fields = rest.split()
                if len(fields) >= 9:
                    ifaces.append((name.strip(), int(fields[0]), int(fields[8])))
        for name, rx, tx in ifaces:
            samples.append(_sample(f"{name} rx_total", rx, "o"))
            samples.append(_sample(f"{name} tx_total", tx, "o"))
        return _metric(self.name, samples)


class _ProcessProbe:
    name = "process"
    TOP_N = 5

    def __init__(self):
        self._lock = threading.Lock()
        self._prev = {}
        self._prev_total = 0

    @staticmethod
    def _total_jiffies():
        if sys_platform_win():
            return 1
        try:
            with open("/proc/stat") as f:
                line = f.readline()
            return sum(int(x) for x in line.split()[1:])
        except (OSError, ValueError):
            return 0

    @staticmethod
    def _read():
        if sys_platform_win():
            out = _run(["powershell", "-NoProfile", "-Command",
                        "Get-Process | Where-Object {$_.CPU -ne $null} | Sort-Object CPU -Descending | "
                        "Select-Object -First 10 Id,ProcessName,CPU | ConvertTo-Csv -NoTypeInformation"])
            procs = []
            if out:
                for line in out.splitlines()[1:]:
                    f = [x.strip('"') for x in line.split(",")]
                    if len(f) >= 4:
                        try:
                            procs.append((int(f[0]), f[1], float(f[2]) * 100.0))
                        except ValueError:
                            pass
            return procs
        procs = []
        try:
            entries = os.listdir("/proc")
        except OSError:
            return procs
        for name in entries:
            if not name.isdigit():
                continue
            pid = int(name)
            try:
                with open(f"/proc/{pid}/comm") as f:
                    comm = f.read().strip()
                with open(f"/proc/{pid}/stat") as f:
                    stat = f.read()
            except OSError:
                continue
            close = stat.rfind(")")
            if close < 0:
                continue
            fields = stat[close + 2:].split()
            if len(fields) < 13:
                continue
            procs.append((pid, comm, int(fields[11]) + int(fields[12])))
        return procs

    def poll(self):
        procs = self._read()
        total = self._total_jiffies()
        with self._lock:
            dtotal = max(0, total - self._prev_total)
            scored = []
            new_prev = {}
            for pid, name, jiffies in procs:
                new_prev[pid] = jiffies
                if sys_platform_win():
                    scored.append((name, jiffies / 100.0))
                elif dtotal > 0 and pid in self._prev:
                    d = max(0, jiffies - self._prev[pid])
                    scored.append((name, d / dtotal * 100.0))
            self._prev = new_prev
            self._prev_total = total
        scored.sort(key=lambda x: x[1], reverse=True)
        samples = [_sample(name, cpu, "%") for name, cpu in scored[: self.TOP_N]]
        return _metric(self.name, samples)


class _TemperatureProbe:
    name = "temperature"

    def poll(self):
        samples = []
        if sys_platform_win():
            out = _run(["powershell", "-NoProfile", "-Command",
                        "Get-CimInstance MSAcpi_ThermalZoneTemperature -Namespace root/wmi | "
                        "Select-Object InstanceName,CurrentTemperature | ConvertTo-Csv -NoTypeInformation"])
            if out:
                for line in out.splitlines()[1:]:
                    f = [x.strip('"') for x in line.split(",")]
                    if len(f) >= 2:
                        try:
                            samples.append(_sample(f[0], float(f[1]) / 10.0 - 273.15, "°C"))
                        except ValueError:
                            pass
        else:
            base = "/sys/class/thermal"
            try:
                zones = os.listdir(base)
            except OSError:
                zones = []
            for zone in zones:
                if not zone.startswith("thermal_zone"):
                    continue
                try:
                    with open(f"{base}/{zone}/temp") as f:
                        milli = float(f.read().strip())
                    with open(f"{base}/{zone}/type") as f:
                        label = f.read().strip()
                except (OSError, ValueError):
                    continue
                samples.append(_sample(label, milli / 1000.0, "°C"))
        return _metric(self.name, samples)


class _BatteryProbe:
    name = "battery"

    def poll(self):
        if sys_platform_win():
            out = _run(["powershell", "-NoProfile", "-Command",
                        "Get-CimInstance Win32_Battery | Select-Object EstimatedChargeRemaining,BatteryStatus | ConvertTo-Json"])
            if not out:
                return _metric(self.name, [])
            import json
            try:
                data = json.loads(out)
                pct = float(data["EstimatedChargeRemaining"])
                charging = 1.0 if float(data.get("BatteryStatus", 0)) == 2.0 else 0.0
            except (ValueError, KeyError, TypeError):
                return _metric(self.name, [])
        else:
            base = "/sys/class/power_supply"
            try:
                entries = os.listdir(base)
            except OSError:
                entries = []
            found = None
            for name in entries:
                if not name.startswith("BAT"):
                    continue
                try:
                    with open(f"{base}/{name}/capacity") as f:
                        pct = float(f.read().strip())
                    with open(f"{base}/{name}/status") as f:
                        status = f.read().strip()
                    charging = 1.0 if status.lower() == "charging" else 0.0
                    found = (pct, charging)
                    break
                except (OSError, ValueError):
                    continue
            if found is None:
                return _metric(self.name, [])
            pct, charging = found
        return _metric(self.name, [
            _sample("charge", pct, "%"),
            _sample("charging", charging, "bool"),
        ])


class _GpuProbe:
    name = "gpu"

    def poll(self):
        if sys_platform_win():
            out = _run(["powershell", "-NoProfile", "-Command",
                        "Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name"])
            names = [l.strip() for l in (out or "").splitlines() if l.strip()]
        else:
            out = _run(["lspci"])
            names = []
            if out:
                for line in out.splitlines():
                    if "VGA compatible controller" in line or "3D controller" in line:
                        parts = line.split(": ", 1)
                        if len(parts) == 2:
                            names.append(parts[1])
        utils_out = _run(["nvidia-smi", "--query-gpu=utilization.gpu", "--format=csv,noheader,nounits"])
        utils = []
        if utils_out:
            for line in utils_out.splitlines():
                try:
                    utils.append(float(line.strip()))
                except ValueError:
                    pass
        samples = [
            _sample(name, utils[i] if i < len(utils) else 0.0, "%")
            for i, name in enumerate(names)
        ]
        return _metric(self.name, samples)


import sys as _sys


def sys_platform_win():
    return _sys.platform == "win32"


_PROBES = {
    "cpu": _CpuProbe,
    "ram": _RamProbe,
    "gpu": _GpuProbe,
    "disk": _DiskProbe,
    "temperature": _TemperatureProbe,
    "network": _NetworkProbe,
    "battery": _BatteryProbe,
    "process": _ProcessProbe,
}


def build_probes(modules):
    return [_PROBES[name]() for name, enabled in modules.items() if enabled and name in _PROBES]


class HistoryBuffer:
    """Ring buffer borné (~24 h) : une deque par sonde, ordre chronologique."""

    def __init__(self, cap):
        from collections import deque

        self.cap = max(1, cap)
        self._map = {}
        self._deque = deque

    def push(self, metric):
        d = self._map.setdefault(metric["probe"], self._deque(maxlen=self.cap))
        d.append(metric)

    def get(self, probe):
        return list(self._map.get(probe, ()))

    def probes(self):
        return sorted(self._map.keys())
