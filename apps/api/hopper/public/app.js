// Queue a job, then follow it over server-sent events.
const $ = (s) => document.querySelector(s);

async function submit(body) {
  const r = await fetch('/v1/jobs', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  });
  const text = await r.text();
  if (!r.ok) {
    alert(text);
    return;
  }
  watch(JSON.parse(text));
}

function watch(job) {
  const li = document.createElement('li');
  li.innerHTML = '<code></code> <b></b> <span class="state">queued</span>' +
    '<div class="bar"><span></span></div><div class="log"></div>';
  li.querySelector('code').textContent = job.id.slice(0, 8);
  li.querySelector('b').textContent = job.kind;
  $('#jobs').prepend(li);

  const state = li.querySelector('.state');
  const bar = li.querySelector('.bar span');
  const log = li.querySelector('.log');
  const es = new EventSource(`/v1/jobs/${job.id}/events`);
  const on = (kind, fn) => es.addEventListener(kind, (e) => fn(JSON.parse(e.data)));

  on('started', (ev) => { state.textContent = 'running, ' + ev.detail; });
  on('progress', (ev) => {
    state.textContent = ev.detail;
    const pct = parseInt(ev.detail.split(' ').pop(), 10);
    if (!isNaN(pct)) bar.style.width = pct + '%';
  });
  on('failed', (ev) => { log.textContent = 'failed: ' + ev.detail; });
  on('retry', (ev) => { state.textContent = 'retrying ' + ev.detail; });
  on('done', () => { state.textContent = 'done'; li.classList.add('done'); es.close(); });
  on('dead', (ev) => { state.textContent = 'dead letter: ' + ev.detail; es.close(); });
  on('status', (s) => {
    if (s.status === 'done') { state.textContent = 'done'; li.classList.add('done'); es.close(); }
  });
}

$('#grind').addEventListener('submit', (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  submit({ kind: 'grind', label: f.get('label'), ms: Number(f.get('ms')) });
});

$('#flaky').addEventListener('submit', (e) => {
  e.preventDefault();
  const f = new FormData(e.target);
  submit({ kind: 'flaky', fail_times: Number(f.get('fail_times')), token: 'dashboard' });
});

async function refresh() {
  try {
    const s = await (await fetch('/v1/stats')).json();
    document.querySelectorAll('#stats [data-k]').forEach((td) => { td.textContent = s[td.dataset.k]; });
    const dead = await (await fetch('/v1/dlq')).json();
    const ul = $('#dlq');
    ul.replaceChildren();
    dead.slice(0, 10).forEach((j) => {
      const li = document.createElement('li');
      li.textContent = `${j.id.slice(0, 8)} after ${j.attempts} attempts: ${j.error || ''} `;
      const b = document.createElement('button');
      b.textContent = 'retry';
      b.onclick = async () => {
        const r = await fetch(`/v1/dlq/${j.id}/retry`, { method: 'POST' });
        if (r.ok) watch({ id: j.id, kind: 'flaky' });
        refresh();
      };
      li.appendChild(b);
      ul.appendChild(li);
    });
  } catch (_) { /* next tick */ }
}
refresh();
setInterval(refresh, 3000);
