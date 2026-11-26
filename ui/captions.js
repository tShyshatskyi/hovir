// The captions window: only text. The last few phrases in the user's language (translated when spoken in the
// other one), and what is being said right now when it is already in that language.
const $ = (id) => document.getElementById(id);
let settings = { lang: 'en', opacity: 35, size: 26, lines: 2, original: false };
let recent = []; // the last phrases
const partial = { them: null, me: null };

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
        line.append(el('div', 'cap-text pending', '…'));
      } else {
        line.append(el('div', 'cap-text', p.translation));
      }
      if (settings.original) line.append(el('div', 'cap-orig', p.text));
    } else {
      line.append(el('div', 'cap-text', p.text));
    }
    box.append(line);
  }
  // live words, only when already in the user's language (the rest appears translated when the sentence ends)
  for (const who of ['them', 'me']) {
    const q = partial[who];
    if (q && q.text && q.lang === settings.lang) box.append(el('div', 'cap cap-text live', q.text));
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
  recent.push(e.payload);
  recent = recent.slice(-6);
  partial[e.payload.who] = null;
  render();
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
