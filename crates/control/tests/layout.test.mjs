import test from 'node:test';
import assert from 'node:assert/strict';
import { initial, move, names, normalize, nudge, place, resize, target, toggle } from '../public/layout.mjs';

const W = 1600, H = 900, GAP = 12;
const order = l => l.cols.map(c => c.panes);
const at = l => place(l, W, H, GAP);
// Every shown panel is inside the window and none covers another.
function sound(l, w = W, h = H) {
  const { panes } = place(l, w, h, GAP), list = Object.entries(panes);
  assert.deepEqual(list.map(([n]) => n).sort(), names.filter(n => !l.off.includes(n)).sort());
  let area = 0;
  for (const [n, a] of list) {
    assert.ok(a.x >= -.01 && a.y >= -.01 && a.x + a.w <= w + .01 && a.y + a.h <= h + .01 && a.w > 0 && a.h > 0, n);
    for (const [m, b] of list) if (n < m) assert.ok(a.x + a.w <= b.x + .01 || b.x + b.w <= a.x + .01 || a.y + a.h <= b.y + .01 || b.y + b.h <= a.y + .01, n + ' over ' + m);
    area += a.w * a.h;
  }
  assert.ok(area > w * h * .9);
}

test('everything is on screen at first, and hiding a panel gives its room to the others', () => {
  const l = initial();
  sound(l);
  sound(l, 1050, 300);
  const off = toggle(toggle(l, 'info'), 'tools');
  sound(off);
  assert.ok(at(off).panes.activity.h === H && at(off).panes.chat.w > at(l).panes.chat.w);
  assert.deepEqual(toggle(toggle(off, 'info'), 'tools'), l);
  // The last one stays.
  assert.deepEqual(toggle(toggle(off, 'activity'), 'chat').off.length, 3);
});

test('a line moves only its two neighbours and stops at their smallest size', () => {
  const l = initial(), [first] = at(l).gutters, before = at(l).panes;
  const after = at(resize(l, first, 100, W, H, GAP)).panes;
  assert.ok(Math.abs(after.chat.w - before.chat.w - 100) < .01 && Math.abs(after.tools.w - before.tools.w) < .01);
  const end = resize(l, first, 5000, W, H, GAP);
  sound(end);
  assert.ok(Math.abs(at(end).panes.info.w - 290) < .01);
  const row = at(l).gutters.find(g => g.dir === 'row');
  const taller = at(resize(l, row, 60, W, H, GAP)).panes;
  assert.ok(Math.abs(taller.activity.h - before.activity.h - 60) < .01 && taller.chat.h === H);
  const even = at(resize(l, first, 'even', W, H, GAP)).panes;
  assert.ok(Math.abs(even.chat.w - even.info.w) < .01);
});

test('panels move beside, above and below each other', () => {
  let l = move(initial(), 'activity', { side:'below', of:'chat' });
  assert.deepEqual(order(l), [['chat', 'activity'], ['info'], ['tools']]);
  sound(l);
  l = move(l, 'activity', { side:'left', of:'chat' });
  assert.deepEqual(order(l), [['activity'], ['chat'], ['info'], ['tools']]);
  sound(l, 1050);
  l = move(l, 'tools', { side:'above', of:'info' });
  assert.deepEqual(order(l), [['activity'], ['chat'], ['tools', 'info']]);
  sound(l);
  assert.equal(move(l, 'chat', { side:'left', of:'chat' }), l);
});

test('dropping aims at what is under the pointer and ignores places that change nothing', () => {
  const l = initial(), { panes } = at(l), c = panes.chat;
  assert.equal(target(l, panes, 'activity', c.x + 5, 300).side, 'left');
  assert.equal(target(l, panes, 'activity', c.x + c.w / 2, 800).side, 'below');
  assert.equal(target(l, panes, 'chat', c.x + c.w / 2, 800), null);
  assert.equal(target(l, panes, 'chat', panes.info.x + 5, 400), null);
  assert.equal(target(l, panes, 'chat', -50, 400), null);
});

test('the keyboard reaches the same places', () => {
  let l = nudge(initial(), 'activity', 'ArrowDown');
  assert.deepEqual(order(l)[2], ['tools', 'activity']);
  l = nudge(l, 'activity', 'ArrowLeft');
  assert.deepEqual(order(l), [['chat'], ['info'], ['activity'], ['tools']]);
  l = nudge(l, 'activity', 'ArrowLeft');
  assert.deepEqual(order(l), [['chat'], ['info', 'activity'], ['tools']]);
  assert.equal(nudge(l, 'chat', 'ArrowLeft'), l);
});

test('a damaged saved layout never loses a panel', () => {
  for (const bad of [null, 5, {}, { cols:[] }, { cols:[null, { panes:'x' }] }, { cols:[{ w:-1, panes:['chat', 'chat', 'nope'] }], h:{ chat:'a' }, off:names }]) sound(normalize(bad));
  const mine = move(initial(), 'tools', { side:'left', of:'chat' });
  assert.deepEqual(normalize(JSON.parse(JSON.stringify(mine))), mine);
});
