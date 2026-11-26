// The main window: captions on/off, settings, and the full transcript (copy, save, clear).
const $ = (id) => document.getElementById(id);
const store = window.localStorage;

let settings = null;
let status = { state: 'loading', progress: 0, message: '' };
let on = false;
const phrases = new Map(); // id -> { p, node }
let view = store.getItem('view') || 'both';

// ---------- settings ----------

function fillControls() {
  document.querySelectorAll('#lang button').forEach((b) => b.classList.toggle('on', b.dataset.lang === settings.lang));
  $('them').checked = settings.them;
  $('me').checked = settings.me;
  $('opacity').value = settings.opacity;
  $('size').value = settings.size;
  $('lines').value = String(settings.lines);
  $('original').checked = settings.original;
  $('on_top').checked = settings.on_top;
  $('online').checked = settings.online;
  $('mic').value = settings.mic ?? '';
  $('output').value = settings.output ?? '';
}

async function saveSettings(patch) {
  settings = { ...settings, ...patch };
  try {
    await invoke('set_settings', { settings });
  } catch (e) {
    notice(String(e));
  }
}

function chooseLang(lang) {
  $('chooser').hidden = true;
  setUiLang(lang);
  saveSettings({ lang });
  fillControls();
  renderStatus();
  renderAll();
  loadDevices();
}

document.querySelectorAll('#chooser button, #lang button').forEach((b) => b.addEventListener('click', () => chooseLang(b.dataset.lang)));
$('them').addEventListener('change', (e) => saveSettings({ them: e.target.checked }));
$('me').addEventListener('change', (e) => saveSettings({ me: e.target.checked }));
$('opacity').addEventListener('input', (e) => saveSettings({ opacity: Number(e.target.value) }));
$('size').addEventListener('input', (e) => saveSettings({ size: Number(e.target.value) }));
$('lines').addEventListener('change', (e) => saveSettings({ lines: Number(e.target.value) }));
$('original').addEventListener('change', (e) => saveSettings({ original: e.target.checked }));
$('on_top').addEventListener('change', (e) => saveSettings({ on_top: e.target.checked }));
$('online').addEventListener('change', (e) => saveSettings({ online: e.target.checked }));
$('mic').addEventListener('change', (e) => saveSettings({ mic: e.target.value || null }));
$('output').addEventListener('change', (e) => saveSettings({ output: e.target.value || null }));

async function loadDevices() {
  const d = await invoke('devices');
  for (const [sel, list, chosen] of [['mic', d.inputs, settings.mic], ['output', d.outputs, settings.output]]) {
    const s = $(sel);
    s.replaceChildren(new Option(T.systemDefault, ''));
    for (const dev of list) s.append(new Option(dev.name, dev.id));
    // a chosen device that is not plugged in now: keep it in the list so the setting isn't lost
    if (chosen && !list.some((x) => x.id === chosen)) s.append(new Option(`${chosen} (?)`, chosen));
    s.value = chosen ?? '';
  }
}

// ---------- on / off ----------

function renderPower() {
  const ready = status.state === 'ready';
  $('power').disabled = !ready;
  $('power').checked = on;
  $('power-label').textContent = on ? T.on : T.off;
  $('power-box').classList.toggle('on', on);
}

$('power').addEventListener('change', async (e) => {
  const want = e.target.checked;
  try {
    on = await invoke('set_on', { on: want });
  } catch (err) {
    on = false;
    notice(String(err) === 'not ready' ? T.notReady : String(err));
  }
  renderPower();
});

function renderStatus() {
  const box = $('status');
  const st = status.state;
  box.hidden = st === 'ready';
  box.classList.toggle('error', st === 'error');
  let text = '';
  if (st === 'downloading') text = `${T.downloading} – ${status.message}`;
  else if (st === 'loading') text = T.loading;
  else if (st === 'error') text = `${T.error} (${status.message})`;
  $('status-text').textContent = text;
  $('progress').hidden = st !== 'downloading';
  $('progress').firstElementChild.style.width = `${Math.round(status.progress * 100)}%`;
  $('retry').hidden = st !== 'error';
  renderPower();
}
$('retry').addEventListener('click', () => invoke('retry_download'));

// ---------- tabs ----------

document.querySelectorAll('.tabs button').forEach((b) => b.addEventListener('click', () => {
  document.querySelectorAll('.tabs button').forEach((x) => x.classList.toggle('on', x === b));
  $('tab-settings').hidden = b.dataset.tab !== 'settings';
  $('tab-transcript').hidden = b.dataset.tab !== 'transcript';
  if (b.dataset.tab === 'transcript') $('list').scrollTop = $('list').scrollHeight;
}));

// ---------- transcript ----------

const LANG_NAME = { uk: 'UK', en: 'EN' };

function setView(v) {
  view = v;
  store.setItem('view', v);
  $('list').className = `list view-${v}`;
  document.querySelectorAll('#view button').forEach((b) => b.classList.toggle('on', b.dataset.view === v));
}
document.querySelectorAll('#view button').forEach((b) => b.addEventListener('click', () => setView(b.dataset.view)));

function atBottom() {
  const l = $('list');
  return l.scrollHeight - l.scrollTop - l.clientHeight < 40;
}

function entry(p) {
  const d = el('article', `entry ${p.who}`);
  const arrow = p.to ? ` → ${LANG_NAME[p.to] ?? p.to}` : '';
  d.append(el('div', 'meta', `${timeOf(p.at)} · ${T[p.who]} · ${LANG_NAME[p.lang] ?? p.lang}${arrow}`));
  d.append(el('div', 'orig', p.text));
  if (p.to) {
    const tr = el('div', 'tr', p.translation ?? T.translating);
    if (p.translation == null) tr.classList.add('pending');
    d.append(tr);
  } else {
    d.classList.add('native');
  }
  return d;
}

function showEmpty() {
  $('list').replaceChildren(el('p', 'empty', T.empty));
}

function add(p) {
  const stick = atBottom();
  const node = entry(p);
  phrases.set(p.id, { p, node });
  $('list').querySelector('.empty')?.remove();
  $('list').append(node);
  if (stick) $('list').scrollTop = $('list').scrollHeight;
  else $('latest').hidden = false;
}

function renderAll() {
  const all = [...phrases.values()].map((x) => x.p);
  phrases.clear();
  if (!all.length) showEmpty();
  else $('list').replaceChildren();
  all.forEach(add);
}

$('list').addEventListener('scroll', () => { if (atBottom()) $('latest').hidden = true; });
$('latest').addEventListener('click', () => {
  $('list').scrollTop = $('list').scrollHeight;
  $('latest').hidden = true;
});

/// The transcript as text, as the current view shows it; markdown: for .md files.
function transcriptText(markdown) {
  const out = [];
  for (const { p } of phrases.values()) {
    const head = `${timeOf(p.at)} · ${T[p.who]} (${LANG_NAME[p.lang] ?? p.lang})`;
    const tr = p.translation ?? '';
    const shown = p.to ? tr : p.text; // what the captions showed: the user's language
    let body;
    if (view === 'original') body = p.text;
    else if (view === 'translation') body = shown;
    else body = p.to ? (markdown ? `${p.text}  \n*${tr}*` : `${p.text}\n    → ${tr}`) : p.text;
    out.push(markdown ? `**${head}**  \n${body}\n` : `[${head}] ${body}`);
  }
  return out.join('\n') + '\n';
}

$('copy').addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(transcriptText(false));
    notice(T.copied);
  } catch (e) {
    notice(String(e));
  }
});

$('save').addEventListener('click', async () => {
  const d = new Date();
  const pad = (n) => String(n).padStart(2, '0');
  const name = `${T.fileName} ${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}-${pad(d.getMinutes())}`;
  try {
    const path = await window.__TAURI__.dialog.save({
      defaultPath: `${name}.txt`,
      filters: [{ name: T.textFile, extensions: ['txt'] }, { name: T.mdFile, extensions: ['md'] }],
    });
    if (!path) return;
    await invoke('write_file', { path, text: transcriptText(path.toLowerCase().endsWith('.md')) });
    notice(T.saved + path);
  } catch (e) {
    notice(String(e));
  }
});

$('clear').addEventListener('click', async () => {
  if (phrases.size && window.confirm(T.confirmClear)) await invoke('clear');
});

// ---------- notices ----------

let noticeTimer = null;
function notice(msg) {
  const n = $('notice');
  n.textContent = msg;
  n.hidden = false;
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => { n.hidden = true; }, 7000);
}

// ---------- events ----------

listen('status', (e) => { status = e.payload; renderStatus(); });
listen('on', (e) => { on = e.payload; renderPower(); });
listen('phrase', (e) => add(e.payload));
listen('translation', (e) => {
  const x = phrases.get(e.payload.id);
  if (!x) return;
  x.p.translation = e.payload.translation;
  const stick = atBottom();
  const node = entry(x.p);
  x.node.replaceWith(node);
  x.node = node;
  if (stick) $('list').scrollTop = $('list').scrollHeight;
});
listen('cleared', () => { phrases.clear(); showEmpty(); });
listen('level', (e) => {
  const bar = $(`lvl-${e.payload.who}`);
  if (bar) bar.style.width = `${Math.round(e.payload.level * 100)}%`;
});
listen('notice', (e) => notice(e.payload));
listen('notice-key', (e) => notice(T[e.payload] ?? e.payload));

// ---------- start ----------

invoke('get_state').then(async (s) => {
  settings = s.settings;
  status = s.status;
  on = s.on;
  setUiLang(settings.lang ?? 'en');
  setView(view);
  fillControls();
  renderStatus();
  s.phrases.forEach(add);
  if (!s.phrases.length) showEmpty();
  if (!settings.lang) $('chooser').hidden = false;
  await loadDevices();
});
