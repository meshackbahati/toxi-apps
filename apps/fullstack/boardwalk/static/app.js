// Fetch for the REST calls, a WebSocket that reconnects for live updates,
// multipart for uploads.
var sock;
const $ = (s) => document.querySelector(s);
const me = document.body.dataset.user;

function fail(text) {
  let msg = text;
  try { msg = JSON.parse(text).error || text; } catch (_) { /* plain text */ }
  const el = $('#error');
  if (el) el.textContent = msg;
}

async function post(url, body) {
  const r = await fetch(url, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  });
  const text = await r.text();
  if (!r.ok) fail(text);
  return r.ok;
}

const signin = $('#signin');
if (signin) {
  const creds = () => {
    const f = new FormData(signin);
    return { username: f.get('username'), password: f.get('password') };
  };
  signin.addEventListener('submit', async (e) => {
    e.preventDefault();
    if (await post('/api/login', creds())) location.reload();
  });
  $('#register').addEventListener('click', async () => {
    if (await post('/api/register', creds()) && await post('/api/login', creds())) location.reload();
  });
}

const signout = $('#signout');
if (signout) {
  signout.addEventListener('click', async () => { await post('/api/logout', {}); location.reload(); });
}

const newboard = $('#newboard');
if (newboard) {
  newboard.addEventListener('submit', async (e) => {
    e.preventDefault();
    if (await post('/api/boards', { name: new FormData(newboard).get('name') })) location.reload();
  });
}

function addDelete(li) {
  if (!me || li.dataset.author !== me) return;
  const b = document.createElement('button');
  b.textContent = 'delete';
  b.onclick = async () => {
    const r = await fetch(`/api/notes/${li.dataset.id}`, { method: 'DELETE' });
    if (!r.ok) fail(await r.text());
  };
  li.appendChild(b);
}

function addNote(note) {
  if (document.querySelector(`#notes li[data-id="${note.id}"]`)) return;
  const li = document.createElement('li');
  li.dataset.id = note.id;
  li.dataset.author = note.author;
  const b = document.createElement('b');
  b.textContent = note.author;
  const span = document.createElement('span');
  span.textContent = ' ' + note.body;
  li.append(b, span);
  addDelete(li);
  $('#notes').appendChild(li);
}

function addFile(f) {
  const img = document.createElement('img');
  img.src = f.url;
  img.alt = f.name;
  img.title = f.name;
  $('#files').prepend(img);
}

const board = $('#board');
if (board) {
  const id = board.dataset.board;
  const live = $('#live');
  document.querySelectorAll('#notes li').forEach(addDelete);
  fetch(`/api/boards/${id}/files`).then((r) => r.json()).then((d) => d.files.reverse().forEach(addFile));

  let tries = 0;
  function connect() {
    const proto = location.protocol === 'https:' ? 'wss' : 'ws';
    window.sock = sock = new WebSocket(`${proto}://${location.host}/ws/board/${id}`);
    sock.onopen = () => { tries = 0; live.textContent += 'open\n'; };
    sock.onmessage = (ev) => {
      live.textContent += ev.data + '\n';
      const msg = JSON.parse(ev.data);
      if (msg.type === 'note') addNote(msg.note);
      if (msg.type === 'upload') addFile(msg);
      if (msg.type === 'deleted') {
        const li = document.querySelector(`#notes li[data-id="${msg.id}"]`);
        if (li) li.remove();
      }
    };
    sock.onclose = () => {
      live.textContent += 'closed\n';
      tries += 1;
      setTimeout(connect, Math.min(1000 * tries, 10000));
    };
  }
  connect();

  const newnote = $('#newnote');
  if (newnote) {
    newnote.addEventListener('submit', async (e) => {
      e.preventDefault();
      const f = new FormData(e.target);
      if (await post(`/api/boards/${id}/notes`, { body: f.get('body') })) e.target.reset();
    });
  }

  const upload = $('#upload');
  if (upload) {
    upload.addEventListener('submit', async (e) => {
      e.preventDefault();
      const r = await fetch(`/api/boards/${id}/upload`, { method: 'POST', body: new FormData(e.target) });
      const text = await r.text();
      live.textContent += 'upload ' + r.status + ' ' + text + '\n';
      if (r.ok) e.target.reset(); else fail(text);
    });
  }
}
