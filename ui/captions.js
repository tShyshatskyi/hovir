// The captions window: only text. The last few phrases in the user's language (translated when spoken in the
// other one), in white; under them, in grey, the sentence being said right now: as said when it is already in that
// language, else its translation so far (it may still change).
const $ = (id) => document.getElementById(id);
let settings = { lang: 'en', opacity: 35, size: 26, lines: 2, original: false };
let recent = []; // the last phrases
const partial = { them: null, me: null }; // {text, lang, seq}: the sentence being said
const live = { them: null, me: null }; // {seq, translation}: its translation so far

function apply() {
  const r = document.documentElement.style;
  r.setProperty('--panel-alpha', (settings.opacity / 100).toFixed(2));
  r.setProperty('--cap-size', `${settings.size}px`);
  render();
}

function render() {
  const box = $('lines');
  box.replaceChildren();
  for (const p of recent.slice(-settings.lines)) {
    const line = el('div', 'cap');
    if (p.to) {
      if (p.translation == null) {
        // finished, final translation still coming: keep the last live one meanwhile
        line.append(p.preview ? el('div', 'cap-text live', p.preview) : el('div', 'cap-text pending', '…'));
      } else {
        line.append(el('div', 'cap-text', p.translation));
      }
      if (settings.original) line.append(el('div', 'cap-orig', p.text));
    } else {
      line.append(el('div', 'cap-text', p.text));
    }
    box.append(line);
  }
  // the sentences being said, grey
  for (const who of ['them', 'me']) {
    const q = partial[who];
    if (!q || !q.text) continue;
    const l = live[who];
    const text = q.lang === settings.lang ? q.text : l && l.seq === q.seq ? l.translation : null;
    if (text) box.append(el('div', 'cap cap-text live', text));
  }
}

// drag anywhere to move; edges and corners to resize
const win = window.__TAURI__.window.getCurrentWindow();
document.addEventListener('mousedown', (e) => {
  if (e.button !== 0) return;
  e.preventDefault();
  const grip = e.target.closest('.grip');
  if (grip) win.startResizeDragging(grip.dataset.dir);
  else win.startDragging();
});

listen('settings', (e) => { settings = e.payload; apply(); });
listen('phrase', (e) => {
  const p = e.payload;
  const l = live[p.who];
  if (p.to && l && l.seq === p.seq) p.preview = l.translation;
  recent.push(p);
  recent = recent.slice(-6);
  partial[p.who] = null;
  live[p.who] = null;
  render();
});
listen('live', (e) => {
  const l = e.payload;
  // only for the sentence being said now (an answer can come late, after its sentence ended)
  const q = partial[l.who];
  if (q && q.seq === l.seq) { live[l.who] = l; render(); }
});
listen('translation', (e) => {
  const p = recent.find((x) => x.id === e.payload.id);
  if (p) { p.translation = e.payload.translation; render(); }
});
listen('partial', (e) => { partial[e.payload.who] = e.payload; render(); });
listen('cleared', () => { recent = []; render(); });

invoke('get_state').then((s) => {
  settings = s.settings;
  recent = s.phrases.slice(-6);
  apply();
});
