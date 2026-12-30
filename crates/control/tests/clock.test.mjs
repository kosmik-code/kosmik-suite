import test from 'node:test';
import assert from 'node:assert/strict';
import { day, time, turn } from '../public/clock.mjs';

const at = (h, m, s = 0) => new Date(2026, 11, 30, h, m, s);

test('the time in 24 and 12 hours, midnight and noon included', () => {
  assert.deepEqual(time(at(9, 5, 7), { hours:'24', seconds:false }), ['09:05', '']);
  assert.deepEqual(time(at(0, 0, 7), { hours:'24', seconds:true }), ['00:00:07', '']);
  assert.deepEqual([0, 9, 12, 21].map(h => time(at(h, 5), { hours:'12' }).join(' ')), ['12:05 AM', '9:05 AM', '12:05 PM', '9:05 PM']);
});

test('the date in each language, and a short one in both', () => {
  assert.match(day(at(9, 5), 'es'), /^miércoles,? 30 de diciembre$/);
  assert.equal(day(at(9, 5), 'en'), 'Wednesday, December 30');
  assert.match(day(at(9, 5), 'both'), /^mié.* \/ Wed, Dec 30$/);
});

test('links follow one another, with the clock in between when they share its place', () => {
  const seen = (n, ...o) => Array.from({ length:n }, (_, s) => turn(s * 1000, ...o));
  assert.deepEqual(seen(7, 3, 2), [0, 0, 1, 1, 2, 2, 0]);
  assert.deepEqual(seen(10, 2, 2, 3), [-1, -1, -1, 0, 0, -1, -1, -1, 1, 1]);
});
