// The captions window: only text. The last few phrases in the user's language (translated when spoken in the
// other one), in white; under them, in grey, the sentence being said right now: as said when it is already in that
// language, else its translation so far: its start freezes once two translations agree (stable.js), only the
// last words may still change.
const $ = (id) => document.getElementById(id);
let settings = { lang: 'en', opacity: 35, size: 26, lines: 2, original: false };
let recent = []; // the last phrases
const partial = { them: null, me: null }; // {text, lang, seq}: the sentence being said
const live = { them: null, me: null }; // {seq, st: Stable, frozen, tail}: its translation so far

function apply() {
  const r = document.documentElement.style;
  r.setProperty('--panel-alpha', (settings.opacity / 100).toFixed(2));
  r.setProperty('--cap-size', `${settings.size}px`);
  render();
}

// grey text of a sentence not finished: the frozen start, then the words that may still change (dimmer)
function liveEl(frozen, tail) {
  const d = el('div', 'cap cap-text live');
  if (frozen) d.append(el('span', '', frozen + (tail ? ' ' : '')));
  if (tail) d.append(el('span', 'tail', tail));
  return d;
}

function render() {
  const box = $('lines');
  const before = box.offsetHeight;
  box.replaceChildren();
  for (const p of recent.slice(-settings.lines)) {
    const line = el('div', 'cap');
    if (p.to) {
      if (p.translation == null) {
        // finished, final translation still coming: keep the last live one meanwhile
        line.append(p.preview ? liveEl(p.preview.frozen, p.preview.tail) : el('div', 'cap-text pending', '…'));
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
    if (q.lang === settings.lang) box.append(liveEl('', q.text));
    else if (l && l.seq === q.seq) box.append(liveEl(l.frozen, l.tail));
  }
  // a new line pushes the text up: slide it instead of jumping
  const grew = box.offsetHeight - before;
  if (grew > 0 && before > 0) {
    // a slide still under way: carry on from where the text is now
    const tr = getComputedStyle(box).transform;
    const now = tr && tr !== 'none' ? new DOMMatrixReadOnly(tr).m42 : 0;
    box.style.transition = 'none';
    box.style.transform = `translateY(${grew + now}px)`;
    void box.offsetHeight;
    box.style.transition = 'transform 220ms ease-out';
    box.style.transform = '';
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
  if (p.to && l && l.seq === p.seq) {
    p.preview = { frozen: l.frozen, tail: l.tail };
    p.stable = l.st;
  }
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
  if (!q || q.seq !== l.seq) return;
  let cur = live[l.who];
  if (!cur || cur.seq !== l.seq) cur = live[l.who] = { seq: l.seq, st: new Stable() };
  Object.assign(cur, cur.st.update(l.translation));
  render();
});
listen('translation', (e) => {
  const p = recent.find((x) => x.id === e.payload.id);
  // keep the start the reader already saw, when the final translation allows it
  if (p) { p.translation = p.stable ? p.stable.final(e.payload.translation) : e.payload.translation; render(); }
});
listen('partial', (e) => { partial[e.payload.who] = e.payload; render(); });
listen('cleared', () => { recent = []; render(); });

invoke('get_state').then((s) => {
  settings = s.settings;
  recent = s.phrases.slice(-6);
  apply();
});
