import test from 'node:test';
import assert from 'node:assert/strict';
import { changes, outcome, pending, request, rows, update } from '../public/publish.mjs';

const by = (preset, platform) => rows(preset).find(r => r.platform === platform);
const live = info => ({ live:{ broadcast:'b1', platforms:{ Twitch:{}, Kick:{ connected:false }, YouTube:{ connected:true } }, info } });

test('one preset becomes a title and category per platform', () => {
  const preset = { game:' Minecraft ', title:'Hoy {game}', Twitch:{ category:'Art' }, YouTube:{ override:'{game} largo' }, Kick:{ off:true } };
  assert.deepEqual([by(preset, 'Twitch').title, by(preset, 'Twitch').category], ['Hoy Minecraft', 'Art']);
  assert.deepEqual([by(preset, 'Kick').category, by(preset, 'Kick').off], ['Minecraft', true]);
  // YouTube categories aren't games: they are only changed when written down.
  assert.deepEqual([by(preset, 'YouTube').title, by(preset, 'YouTube').category], ['Minecraft largo', '']);
});

test('titles a platform would refuse are held back, but not the category', () => {
  assert.equal(by({ title:'{game}!' }, 'Twitch').issue, 'needs_game');
  assert.equal(by({ title:'a < b' }, 'YouTube').issue, 'youtube_brackets');
  assert.equal(by({ title:'x'.repeat(101) }, 'YouTube').issue, 'too_long_title');
  assert.equal(by({ title:'🎮'.repeat(140) }, 'Twitch').issue, '');
  assert.deepEqual(changes({ title:'bad', category:'Art', issue:'needs_game' }, {}), ['category']);
});

test('only connected, included channels that differ are updated', () => {
  const preset = { game:'Minecraft', title:'Hola' };
  assert.deepEqual(pending(preset, live({ Twitch:{ title:'Hola', category:'minecraft' }, YouTube:{ title:'Otro' } })).map(r => r.platform), ['YouTube']);
  assert.deepEqual(pending({ ...preset, YouTube:{ off:true } }, live({})).map(r => r.platform), ['Twitch']);
  const none = live({});
  none.live.broadcast = '';
  assert.deepEqual(pending(preset, none).map(r => r.platform), ['Twitch']);
});

test('a write names the account and the values it replaces', () => {
  const current = { account:'a', title:'before', category:'Gaming' };
  assert.deepEqual(request({ platform:'YouTube', title:'¡Hola! 🎮', category:'Music' }, current, 'b1', ['title']), {
    operation:'apply', platform:'YouTube', account:'a', broadcast:'b1', beforeTitle:'before', beforeCategory:'Gaming', title:'¡Hola! 🎮'
  });
});

test('done needs a matching read from the same account', () => {
  const sent = { account:'a', title:'x' };
  assert.equal(outcome(sent, 'title', { titleAccepted:true }, { account:'a', title:'x' }), 'done');
  assert.equal(outcome(sent, 'title', { titleAccepted:true }, { account:'b', title:'x' }), 'sent');
  assert.equal(outcome(sent, 'title', { titleAccepted:false }, null), 'refused');
  assert.equal(outcome(sent, 'title', { error:'no_reply' }, null), 'no_reply');
});

function channel(state, reply) {
  const calls = [];
  return { calls, call:async body => {
    calls.push(body);
    if (body.operation === 'read') return { account:'a', ...state };
    if (reply) return reply;
    Object.assign(state, { title:body.title ?? state.title, category:body.category ?? state.category });
    return { titleAccepted:true, categoryAccepted:true };
  } };
}
const row = { platform:'Twitch', title:'new', category:'Art', issue:'' };

test('an update reads, writes once and reads back', async () => {
  const c = channel({ title:'old', category:'art' });
  assert.deepEqual(await update(row, { shown:{ title:'old', category:'Art' }, broadcast:'b1', call:c.call }), { title:'done' });
  assert.deepEqual(c.calls.map(x => x.operation), ['read', 'apply', 'read']);
  assert.equal(c.calls[0].broadcast, '');
});

test('a channel changed elsewhere is left alone', async () => {
  const c = channel({ title:'typed by hand', category:'Art' });
  assert.deepEqual(await update(row, { shown:{ title:'old', category:'Art' }, call:c.call }), { error:'stale' });
  assert.deepEqual(c.calls.map(x => x.operation), ['read']);
});

test('no answer is reported and never repeated', async () => {
  const c = channel({ title:'old', category:'Art' }, { error:'no_reply' });
  assert.deepEqual(await update(row, { shown:null, call:c.call }), { title:'no_reply' });
  assert.equal(c.calls.filter(x => x.operation === 'apply').length, 1);
});

test('Kick can only say it was sent', async () => {
  const c = channel({});
  assert.deepEqual(await update({ ...row, platform:'Kick' }, { shown:null, call:c.call }), { title:'sent', category:'sent' });
});
