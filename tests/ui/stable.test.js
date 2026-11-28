// node --test tests/ui/stable.test.js
const test = require('node:test');
const assert = require('node:assert');
const { Stable } = require('../../ui/stable.js');

test('the first translation is all tail', () => {
  const s = new Stable();
  assert.deepStrictEqual(s.update('Well, I wanted'), { frozen: '', tail: 'Well, I wanted' });
});

test('words two translations agree on are frozen', () => {
  const s = new Stable();
  s.update('Well, I wanted to');
  assert.deepStrictEqual(s.update('Well, I wanted to say that'), { frozen: 'Well, I wanted to', tail: 'say that' });
});

test('frozen words stay when Google rewords the start', () => {
  const s = new Stable();
  s.update('So I was trying to');
  s.update('So I was trying to say that last');
  // Google now starts differently: the frozen words stay, the rest follows them
  const r = s.update('Well, I was trying to say that last week we');
  assert.strictEqual(r.frozen, 'So I was trying to');
  assert.strictEqual(r.tail, 'say that last week we');
});

test('frozen never shrinks', () => {
  const s = new Stable();
  s.update('a b c d');
  s.update('a b c d e');
  const r = s.update('x y z');
  assert.strictEqual(r.frozen, 'a b c d');
});

test('final keeps the frozen start', () => {
  const s = new Stable();
  s.update('So I was trying to say');
  s.update('So I was trying to say that');
  assert.strictEqual(s.final('Well, I was trying to say that we met.'), 'So I was trying to say that we met.');
});

test('final with nothing frozen is the translation as is', () => {
  assert.strictEqual(new Stable().final('Hello there.'), 'Hello there.');
});

test('final that cannot be matched is the translation as is', () => {
  const s = new Stable();
  s.update('a b c');
  s.update('a b c d');
  assert.strictEqual(s.final('x y z'), 'x y z');
});

test('final still keeps the start when the last frozen words were reworded', () => {
  const s = new Stable();
  s.update('So I was trying to say that before they decide anything');
  s.update('So I was trying to say that before they decide anything at');
  // the final says "make any decision" where the frozen words end in "decide anything"
  assert.strictEqual(
    s.final('Well, I wanted to say that before they make any decision, we need a model.'),
    'So I was trying to say that before they make any decision, we need a model.',
  );
});

test('final keeps a one-word frozen start', () => {
  const s = new Stable();
  s.update('Well');
  s.update('Well I');
  assert.strictEqual(s.final('Well I said.'), 'Well I said.');
  const t = new Stable();
  t.update('So we');
  t.update('So they');
  assert.strictEqual(t.final('Then they left.'), 'Then they left.');
});

test('final never matches common word pairs far from where the frozen text ends', () => {
  const s = new Stable();
  s.update('So I was trying to say in the');
  s.update('So I was trying to say in the first');
  const out = s.final('Well, I wanted to say that in the first place, we met people in the park.');
  // nothing from the middle is lost, and the start the reader saw stays
  assert.ok(out.startsWith('So I was trying to say'), out);
  assert.ok(out.includes('first place, we met people in the park.'), out);
});
