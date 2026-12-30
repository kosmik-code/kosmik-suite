import test from 'node:test';
import assert from 'node:assert/strict';
import { visible, wantsReply } from '../public/feed.mjs';

const chat = (text, more) => ({ kind:'chat', source:'Kick', author:'Ana', login:'ana_l', text, ...more });

test('filters by platform, text, person and command compose', () => {
  const m = chat('!Hello');
  assert.ok(visible(m, { platform:'Kick', query:'hello' }));
  for (const o of [{ ignore:['ana'] }, { ignore:['ana_l'] }, { platform:'Twitch' }, { commands:true }, { query:'bye' }]) assert.ok(!visible(m, o), JSON.stringify(o));
  assert.ok(!visible(m, { hide:['Kick'] }) && visible(m, { hide:['Twitch'] }));
  assert.ok(visible(chat('hi', { also:['Twitch'] }), { hide:['Kick'] }));
  // One message of mine sent to several chats is one row that belongs to all of them.
  assert.ok(visible(chat('hi', { also:['Twitch'] }), { platform:'Twitch' }));
});

test('activity has its own tab and can leave the chat', () => {
  const e = { kind:'event', source:'Twitch', type:'follow', author:'Ana' };
  assert.ok(visible(e, { tab:'all' }) && visible(e, { tab:'events', events:false }));
  assert.ok(!visible(e, { tab:'all', events:false }) && !visible(e, { tab:'reply' }) && !visible(chat('hi'), { tab:'events' }));
});

test('to answer: questions, mentions, newcomers; never commands, votes, mine or finished ones', () => {
  for (const m of [chat('¿qué mod es'), chat('what mod?'), chat('hola', { first:true }), chat('hola', { highlight:true })]) assert.ok(wantsReply(m));
  assert.ok(wantsReply(chat('buenas Kosmik'), ['kosmik']));
  assert.ok(!wantsReply(chat('jaja')));
  for (const more of [{ own:true }, { done:true }, { removed:'deleted' }, { vote:true }]) assert.ok(!wantsReply(chat('hola?', more)));
  assert.ok(!wantsReply(chat('!uptime?')));
});
