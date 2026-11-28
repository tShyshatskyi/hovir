// Calmer live translation: the sentence being said is translated again and again as it grows, and Google often
// rewords what it already gave. Words that two translations in a row agree on are frozen and never change again;
// only the words after them (the tail) may still change.

(function (root) {
  const norm = (w) => w.toLowerCase().replace(/[^\p{L}\p{N}']/gu, '');
  const words = (s) => s.split(/\s+/).filter(Boolean);

  function commonPrefix(a, b) {
    let n = 0;
    while (n < a.length && n < b.length && norm(a[n]) === norm(b[n])) n++;
    return n;
  }

  // Where in `t` the text after `frozen` starts: right after it when `t` begins with it, else after the last place
  // `t` has the last 3 (or 2) frozen words, near where the frozen text should end (pairs like "in the" recur all
  // over a sentence: a far match would drop the words in between); -1 when it can't be found.
  const NEAR = 4;
  function after(frozen, t) {
    if (commonPrefix(frozen, t) === frozen.length) return frozen.length;
    for (const k of [3, 2]) {
      if (frozen.length < k) continue;
      const key = frozen.slice(-k).map(norm);
      let best = -1;
      for (let i = 0; i + k <= t.length; i++) {
        const end = i + k;
        if (Math.abs(end - frozen.length) > NEAR || !key.every((w, j) => norm(t[i + j]) === w)) continue;
        if (best < 0 || Math.abs(end - frozen.length) < Math.abs(best - frozen.length)) best = end;
      }
      if (best >= 0) return best;
    }
    return -1;
  }

  class Stable {
    constructor() {
      this.frozen = [];
      this.prev = null;
    }

    // A new translation of the sentence so far: what to show, {frozen, tail}.
    update(text) {
      const t = words(text);
      let i = after(this.frozen, t);
      if (this.prev && i >= 0) {
        const agreed = commonPrefix(this.prev, t);
        if (agreed > i) {
          this.frozen = this.frozen.concat(t.slice(i, agreed));
          i = agreed;
        }
      }
      this.prev = t;
      const tail = i >= 0 ? t.slice(i) : t.slice(Math.min(this.frozen.length, t.length));
      return { frozen: this.frozen.join(' '), tail: tail.join(' ') };
    }

    // The final translation of the finished sentence, kept consistent with the frozen words when it can be.
    final(text) {
      if (!this.frozen.length) return text;
      const t = words(text);
      // the last frozen words may have been reworded in the final: let up to 6 of them go, keep the start
      for (let drop = 0; drop <= Math.max(0, Math.min(6, this.frozen.length - 2)); drop++) {
        const f = this.frozen.slice(0, this.frozen.length - drop);
        const i = after(f, t);
        if (i >= 0) return f.concat(t.slice(i)).join(' ');
      }
      return text;
    }
  }

  root.Stable = Stable;
  if (typeof module !== 'undefined') module.exports = { Stable };
})(typeof window !== 'undefined' ? window : globalThis);
