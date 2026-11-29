"""Utilitaires de temps (stdlib)."""

import datetime
import time


def now_unix():
    return int(time.time())


def iso_utc(unix=None):
    if unix is None:
        unix = now_unix()
    return datetime.datetime.fromtimestamp(unix, datetime.timezone.utc).strftime(
        "%Y-%m-%dT%H:%M:%SZ"
    )


def parse_ics_dt(value):
    """Date ICS (20261128T180000Z / 20261128T180000 / 20261128) -> (ISO, unix) ou None."""
    digits = "".join(c for c in value if c.isdigit())
    if len(digits) < 8:
        return None
    try:
        y, mo, d = int(digits[0:4]), int(digits[4:6]), int(digits[6:8])
        if len(digits) >= 14:
            h, mi, s = int(digits[8:10]), int(digits[10:12]), int(digits[12:14])
        else:
            h = mi = s = 0
        dt = datetime.datetime(y, mo, d, h, mi, s, tzinfo=datetime.timezone.utc)
    except ValueError:
        return None
    return dt.strftime("%Y-%m-%dT%H:%M:%SZ"), int(dt.timestamp())
