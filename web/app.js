/* Archy — interface web minimale, ES5 uniquement (compatible Android 6.0, XHR sans fetch). */
(function () {
  'use strict';

  var token = window.ARCHY_TOKEN || window.localStorage.getItem('archy_token') || '';

  function api(method, path, body, cb) {
    var xhr = new XMLHttpRequest();
    var sep = path.indexOf('?') >= 0 ? '&' : '?';
    xhr.open(method, path + sep + 'token=' + encodeURIComponent(token), true);
    xhr.setRequestHeader('Authorization', 'Bearer ' + token);
    xhr.setRequestHeader('Content-Type', 'application/json');
    xhr.onreadystatechange = function () {
      if (xhr.readyState === 4) {
        if (xhr.status === 401) {
          document.getElementById('login-status').textContent = 'Jeton invalide.';
        }
        cb(xhr.status, xhr.responseText);
      }
    };
    xhr.send(body || null);
  }

  function el(id) { return document.getElementById(id); }

  function renderMetrics(data) {
    var tbody = el('metrics-table').getElementsByTagName('tbody')[0];
    tbody.innerHTML = '';
    var probes = data.probes || [];
    for (var i = 0; i < probes.length; i++) {
      var probe = probes[i];
      for (var j = 0; j < probe.samples.length; j++) {
        var s = probe.samples[j];
        var tr = document.createElement('tr');
        var cells = [probe.probe, s.label, s.value.toFixed(1), s.unit];
        for (var k = 0; k < cells.length; k++) {
          var td = document.createElement('td');
          td.textContent = cells[k];
          tr.appendChild(td);
        }
        tbody.appendChild(tr);
      }
    }
    el('metrics-status').textContent = probes.length + ' sonde(s) — maj ' + new Date().toLocaleTimeString();
  }

  function drawCurves(cpuPoints, ramPoints) {
    var canvas = el('curves');
    var ctx = canvas.getContext('2d');
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.strokeStyle = '#444';
    ctx.strokeRect(0.5, 0.5, canvas.width - 1, canvas.height - 1);
    function draw(points, color) {
      if (!points || points.length < 2) { return; }
      ctx.strokeStyle = color;
      ctx.beginPath();
      for (var i = 0; i < points.length; i++) {
        var p = points[i];
        var v = p.samples && p.samples.length ? p.samples[0].value : 0;
        var x = (i / (points.length - 1)) * (canvas.width - 4) + 2;
        var y = canvas.height - 2 - Math.min(Math.max(v, 0), 100) / 100 * (canvas.height - 4);
        if (i === 0) { ctx.moveTo(x, y); } else { ctx.lineTo(x, y); }
      }
      ctx.stroke();
    }
    draw(cpuPoints, '#4af');
    draw(ramPoints, '#f84');
  }

  function pollMetrics() {
    api('GET', '/api/metrics', null, function (status, text) {
      if (status === 200) {
        try { renderMetrics(JSON.parse(text)); } catch (e) { /* ignore */ }
      }
    });
    api('GET', '/api/metrics/history?probe=cpu', null, function (status, text) {
      if (status === 200) {
        try {
          var cpu = JSON.parse(text).points || [];
          api('GET', '/api/metrics/history?probe=ram', null, function (s2, t2) {
            var ram = s2 === 200 ? (JSON.parse(t2).points || []) : [];
            drawCurves(cpu, ram);
          });
        } catch (e) { /* ignore */ }
      }
    });
  }

  function pollAlerts() {
    api('GET', '/api/alerts', null, function (status, text) {
      if (status !== 200) { return; }
      try {
        var list = el('alerts-list');
        list.innerHTML = '';
        var triggered = JSON.parse(text).triggered || [];
        for (var i = 0; i < triggered.length; i++) {
          var a = triggered[i];
          var li = document.createElement('li');
          li.textContent = a.metric + ' = ' + a.value.toFixed(1) + ' > ' + a.gt + ' (' + new Date(a.triggered_at * 1000).toLocaleString() + ')';
          list.appendChild(li);
        }
      } catch (e) { /* ignore */ }
    });
  }

  function loadShortcuts() {
    api('GET', '/api/input', null, function (status, text) {
      if (status !== 200) { return; }
      try {
        var shortcuts = JSON.parse(text).shortcuts || [];
        var container = el('shortcuts');
        container.innerHTML = '';
        var byProfile = {};
        for (var i = 0; i < shortcuts.length; i++) {
          var s = shortcuts[i];
          if (!byProfile[s.profile]) { byProfile[s.profile] = []; }
          byProfile[s.profile].push(s);
        }
        for (var profile in byProfile) {
          if (!byProfile.hasOwnProperty(profile)) { continue; }
          var h = document.createElement('h3');
          h.textContent = profile;
          container.appendChild(h);
          var group = document.createElement('div');
          group.className = 'shortcut-group';
          var list = byProfile[profile];
          for (var j = 0; j < list.length; j++) {
            (function (shortcut) {
              var btn = document.createElement('button');
              btn.type = 'button';
              btn.textContent = shortcut.id;
              btn.onclick = function () {
                api('POST', '/api/input', JSON.stringify({ key: shortcut.id }), function (st) {
                  btn.style.background = st === 200 ? '#2a4' : '#a33';
                  setTimeout(function () { btn.style.background = ''; }, 600);
                });
              };
              group.appendChild(btn);
            })(list[j]);
          }
          container.appendChild(group);
        }
      } catch (e) { /* ignore */ }
    });
  }

  function pollWeather() {
    api('GET', '/api/weather', null, function (status, text) {
      if (status !== 200) { el('weather-box').textContent = 'indisponible (' + status + ')'; return; }
      try {
        var w = JSON.parse(text);
        el('weather-box').textContent = w.summary + ', ' + w.temperature_c.toFixed(1) + ' °C (ressenti ' +
          w.feels_like_c.toFixed(1) + ' °C), humidité ' + w.humidity_percent.toFixed(0) + ' %, vent ' +
          w.wind_speed_kmh.toFixed(0) + ' km/h [' + w.provider + ']';
      } catch (e) { el('weather-box').textContent = 'erreur de lecture'; }
    });
  }

  function pollAgenda() {
    api('GET', '/api/agenda?days=7', null, function (status, text) {
      if (status !== 200) { return; }
      try {
        var list = el('agenda-list');
        list.innerHTML = '';
        var events = JSON.parse(text).events || [];
        for (var i = 0; i < events.length; i++) {
          var li = document.createElement('li');
          li.textContent = events[i].start + ' — ' + events[i].summary;
          list.appendChild(li);
        }
      } catch (e) { /* ignore */ }
    });
  }

  function pollTasks() {
    api('GET', '/api/tasks', null, function (status, text) {
      if (status !== 200) { return; }
      try {
        var list = el('tasks-list');
        list.innerHTML = '';
        var tasks = JSON.parse(text).tasks || [];
        for (var i = 0; i < tasks.length; i++) {
          var li = document.createElement('li');
          li.textContent = (tasks[i].done ? '[x] ' : '[ ] ') + tasks[i].title +
            (tasks[i].due ? ' (échéance ' + tasks[i].due + ')' : '');
          list.appendChild(li);
        }
      } catch (e) { /* ignore */ }
    });
  }

  function sendAssist() {
    var prompt = el('assist-prompt').value;
    if (!prompt) { return; }
    el('assist-reply').textContent = '…';
    api('POST', '/api/assist', JSON.stringify({ prompt: prompt }), function (status, text) {
      if (status === 200) {
        try { el('assist-reply').textContent = JSON.parse(text).reply; }
        catch (e) { el('assist-reply').textContent = text; }
      } else {
        el('assist-reply').textContent = 'erreur ' + status + ' : ' + text;
      }
    });
    el('assist-prompt').value = '';
  }

  function tickClock() {
    el('clock').textContent = new Date().toLocaleString();
  }

  el('assist-send').onclick = sendAssist;
  el('assist-prompt').onkeypress = function (ev) {
    if (ev && ev.keyCode === 13) { sendAssist(); }
  };

  el('save-token').onclick = function () {
    token = el('token').value;
    window.localStorage.setItem('archy_token', token);
    el('login-status').textContent = 'Jeton enregistré.';
    pollMetrics();
    loadShortcuts();
  };
  el('token').value = token;

  pollMetrics();
  pollAlerts();
  loadShortcuts();
  pollWeather();
  pollAgenda();
  pollTasks();
  tickClock();
  window.setInterval(pollMetrics, 2000);
  window.setInterval(pollAlerts, 5000);
  window.setInterval(pollWeather, 60000);
  window.setInterval(pollAgenda, 60000);
  window.setInterval(pollTasks, 30000);
  window.setInterval(tickClock, 1000);
})();
