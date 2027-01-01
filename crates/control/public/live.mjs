import { post, save } from './client.mjs';
import { createFeed, wantsReply } from './feed.mjs';
import { t, why } from './i18n.mjs';
import { runUpdate } from './info.mjs';
import { pending, platforms } from './publish.mjs';
import { button, byId, clock, copy, element, icon, toast } from './ui.mjs';

export const screens = ['starting', 'brb', 'ending'];
const timers = [...screens, 'timer'];
const limits = { Twitch:500, Kick:500, YouTube:200 };

export function eventText(m) {
  const n = m.count;
  const key = m.type === 'gift' && n === 1 ? 'ev.gift.1' : m.type === 'resub' && !n ? 'ev.sub' : 'ev.' + m.type;
  return t(key, { n:n ?? '?', amount:m.amount, label:m.label });
}

// The first press asks, the second does it.
function sure(b, question, act) {
  const before = b.textContent;
  let back;
  b.onclick = () => {
    if (b.dataset.sure) { clearTimeout(back); reset(); act(); return; }
    b.dataset.sure = '1';
    b.textContent = question();
    b.classList.add('danger');
    back = setTimeout(reset, 4000);
  };
  function reset() { delete b.dataset.sure; b.textContent = before; b.classList.remove('danger'); }
  return b;
}

export function mountLive(state, go, panes, obs) {
  const seen = {}, was = {};
  let waiting = false, reply = null, targets = new Set(platforms), dropped = new Set(), hide = new Set(), updating = '', names = [];

  // ---------- chat ----------
  function report(result, done, m) {
    if (!result.error) return toast(done);
    toast(m ? t('failed.moderate', { platform:m.source, why:why(result.error) }) : t('failed.action', { why:why(result.error) }), 'bad');
  }
  // A button that shows its own result only has to speak up when it failed. True when it worked.
  async function tried(request) {
    const { error } = await request;
    if (error) toast(t('failed.action', { why:why(error) }), 'bad');
    return !error;
  }
  const hideChat = hidden => tried(post('hide-chat', { hidden }));
  async function moderate(m, act) {
    report(await post('moderate', { key:m.key, act }), t('done.' + act, { name:m.author }), act === 'hide' ? null : m);
  }
  function menu(m, close) {
    const row = element('div', '', 'row-menu');
    const add = (key, act, className) => {
      const b = button(t(key), () => { close(); act(); }, 'small ' + (className || ''));
      row.append(b);
      return b;
    };
    const aloud = () => { if (state.settings.speech.on) add('act.read', () => tried(post('speech', { do:'read', key:m.key }))); };
    if (m.kind === 'event') {
      add(m.done ? 'act.undone' : 'act.thanked', () => tried(post('done', { key:m.key, done:!m.done })));
      if (m.type === 'raid' && m.source === 'Twitch' && m.login) add('act.shoutout', () => shoutout(m));
      if (m.text) add('act.show', () => feature(m));
      if (state.live.alertPages) add('act.alert', async () => report(await post('alert', { do:'again', key:m.key }), t('done.alert')));
      aloud();
      return row;
    }
    if (m.removed) return row;
    add('act.reply', () => startReply(m), 'primary');
    add('act.show', () => feature(m));
    add(m.done ? 'act.undone' : 'act.done', () => tried(post('done', { key:m.key, done:!m.done })));
    aloud();
    if (m.source === 'YouTube') add('act.hide', () => moderate(m, 'hide'));
    else add('act.delete', () => moderate(m, 'delete'));
    if (!m.own) {
      add('act.timeout', () => moderate(m, 'timeout'));
      sure(add('act.ban', () => {}, 'danger'), () => t('act.ban.sure', { name:m.author }), () => { close(); moderate(m, 'ban'); });
    }
    return row;
  }
  async function feature(m) { report(await post('feature', { key:m.key }), t('ban.featured', { name:m.author })); }
  async function shoutout(m) {
    const r = await post('twitch', { do:'shoutout', login:m.login });
    report(r, t('done.shoutout', { name:m.author }));
    if (!r.error) post('done', { key:m.key });
  }

  const label = (key, m) => key === 'event' ? eventText(m) : t(key);
  const jump = (b, { paused, unseen }) => { b.hidden = !paused; b.textContent = unseen ? t('jump.n', { n:unseen }) : t('jump'); };
  const filtered = () => waiting || hide.size > 0 || !!byId('query').value.trim();
  const feed = createFeed(byId('feed'), {
    menu, label,
    changed(now) {
      byId('empty').hidden = !now.empty;
      byId('empty').textContent = state.bot?.state !== 'online' ? t('empty.bot') : t(waiting ? 'empty.reply' : filtered() ? 'empty.filtered' : 'empty.live');
      jump(byId('resume'), now);
      byId('toAnswer').lastElementChild.textContent = now.items.filter(m => wantsReply(m, names)).length || '';
    }
  });
  const [activityEmpty, activityList, activityResume] = byId('activity').querySelector('.stage-area').children;
  const activity = createFeed(activityList, {
    menu, label,
    changed(now) {
      activityEmpty.hidden = !now.empty;
      activityEmpty.textContent = t('empty.events');
      jump(activityResume, now);
      panes.waiting(now.items.filter(m => !m.done && !m.test).length);
    }
  });
  activity.filter({ tab:'events' });
  const both = (name, ...args) => { feed[name](...args); activity[name](...args); };
  // "Clear chat here" is for this list alone: the activity and the stream keep theirs.
  let cleared = 0;
  try { cleared = Number(localStorage.getItem('kosmik.cleared')) || 0; } catch { /* This visit only. */ }
  const fill = () => { feed.reset(state.items.filter(m => m.at > cleared)); activity.reset(state.items.filter(m => m.kind === 'event')); };
  byId('resume').onclick = () => feed.pause(false);
  activityResume.onclick = () => activity.pause(false);

  // Reading preferences belong to this dock; people to ignore belong to every dock and overlay.
  const own = ['optActivity', 'optTime', 'optBadges', 'optCompact', 'optSize'].map(byId);
  const prop = i => i.type === 'checkbox' ? 'checked' : 'value';
  try {
    const stored = JSON.parse(localStorage.getItem('kosmik.dock.v2')) || {};
    for (const i of own) if (stored[i.id] != null) i[prop(i)] = stored[i.id];
  } catch { /* Defaults. */ }
  function filter() {
    const chat = state.settings?.chat || {};
    names = [...new Set([...(chat.highlight ? [chat.highlight.toLowerCase()] : [])])];
    feed.filter({
      tab:waiting ? 'reply' : 'all', names, hide:[...hide], query:byId('query').value.trim().toLowerCase(), events:byId('optActivity').checked,
      commands:chat.commands, highlight:(chat.highlight || '').toLowerCase(), ignore:(chat.ignore || []).map(n => n.toLowerCase())
    });
    for (const list of [byId('feed'), activityList]) {
      list.classList.toggle('no-time', !byId('optTime').checked);
      list.classList.toggle('no-badges', !byId('optBadges').checked);
      list.classList.toggle('compact', byId('optCompact').checked);
      list.style.fontSize = Math.min(28, Math.max(11, Number(byId('optSize').value) || 14)) + 'px';
    }
    byId('toAnswer').setAttribute('aria-pressed', String(waiting));
    reading();
  }
  // Says in words which chats are on screen, and how to get the rest back.
  function reading() {
    const on = platforms.filter(p => !hide.has(p)), query = byId('query').value.trim();
    document.querySelector('.grip[data-pane=chat]').textContent = hide.size ? t('chat.only', { list:on.join(' + ') }) : t('chat.all');
    byId('filtered').hidden = !filtered();
    byId('filtered').firstElementChild.textContent = [hide.size && t('chat.hidden', { list:[...hide].join(', ') }),
      waiting && t('chat.reply'), query && t('chat.search', { text:query })].filter(Boolean).join(' · ');
  }
  byId('filtered').lastElementChild.onclick = () => { hide.clear(); waiting = false; byId('query').value = ''; filter(); chips(); };
  for (const i of own) i.oninput = () => {
    filter();
    try { localStorage.setItem('kosmik.dock.v2', JSON.stringify(Object.fromEntries(own.map(o => [o.id, o[prop(o)]])))); } catch { /* This visit only. */ }
  };
  byId('query').oninput = filter;
  byId('toAnswer').onclick = () => { waiting = !waiting; filter(); };
  byId('optCommands').onchange = e => tried(save({ chat:{ commands:e.target.checked } }));
  byId('optHighlight').onchange = e => tried(save({ chat:{ highlight:e.target.value.trim() } }));
  byId('optIgnore').onchange = e => tried(save({ chat:{ ignore:e.target.value.split(',').map(s => s.trim()).filter(Boolean) } }));
  byId('clear').onclick = () => {
    cleared = Math.max(Date.now(), ...state.items.map(m => m.at));
    try { localStorage.setItem('kosmik.cleared', cleared); } catch { /* This visit only. */ }
    feed.reset([]);
    toast(t('done.clear'));
  };

  // ---------- writing ----------
  for (const p of platforms) {
    const b = button('', () => {
      // From here it is a message like any other, to the chats that are lit plus or minus this one.
      if (reply) { targets = new Set([reply.source]); reply = null; }
      if (targets.has(p)) targets.delete(p); else targets.add(p);
      composer();
    }, 'target');
    b.append(icon(p));
    b.dataset.platform = p;
    byId('targets').append(b);
  }
  function startReply(m) { reply = m; composer(); byId('message').focus(); }
  function stopReply() { reply = null; composer(); }
  byId('replying').lastElementChild.onclick = stopReply;
  function composer() {
    const to = reply ? [reply.source] : platforms.filter(p => targets.has(p));
    for (const b of byId('targets').children) b.setAttribute('aria-pressed', String(to.includes(b.dataset.platform)));
    byId('replying').hidden = !reply;
    if (reply) byId('replying').firstElementChild.textContent = t('send.reply', { name:reply.author });
    byId('message').placeholder = to.length ? t('send.placeholder', { where:to.join(', ') }) : t('send.placeholder.none');
    const text = byId('message').value;
    const long = to.find(p => [...text].length > limits[p]);
    const link = to.includes('Twitch') && /(youtube\.com|youtu\.be|kick\.com)\//i.test(text);
    byId('sendNote').hidden = !long && !link;
    byId('sendNote').textContent = long ? t('send.long', { platform:long, n:limits[long] }) : link ? t('send.links') : '';
    return to;
  }
  byId('message').oninput = composer;
  byId('message').onkeydown = e => { if (e.key === 'Escape' && reply) stopReply(); };
  let sending = false;
  byId('composer').onsubmit = async event => {
    event.preventDefault();
    const text = byId('message').value.trim();
    const to = composer();
    if (!text || sending) return;
    if (!to.length) return toast(why('no_target'), 'warn');
    sending = true;
    const answering = reply;
    byId('message').value = '';
    stopReply();
    const result = await post('send', { text, platforms:to, reply:answering?.key });
    sending = false;
    const failed = result.error ? [['', result.error]] : Object.entries(result).filter(([, r]) => r.error).map(([p, r]) => [p, r.error]);
    if (!failed.length) return;
    toast(failed.map(([p, code]) => p ? t('sent.partial', { platform:p, why:why(code) }) : why(code)).join('\n'), 'bad');
    // Put the text back for the chats that didn't get it, without repeating it on the others.
    if (!byId('message').value) {
      byId('message').value = text;
      if (answering) reply = answering;
      else if (!result.error) targets = new Set(failed.map(([p]) => p));
      composer();
    }
  };

  // ---------- tools ----------
  // In a dock one panel opens at a time; beside the chat each one folds by itself and stays as it was left.
  const { together } = panes;
  const panelOf = b => byId('panel-' + b.dataset.panel);
  let open;
  try { open = JSON.parse(localStorage.getItem('kosmik.panels')); } catch { /* Defaults. */ }
  open = Array.isArray(open) ? open : ['counter', 'moments'];
  let more = false;
  function panels() {
    for (const b of document.querySelectorAll('[data-panel]')) {
      const name = b.dataset.panel;
      const shown = name === 'chat' || !together() ? dockOpen === name : open.includes(name);
      panelOf(b).classList.toggle('closed', !shown);
      b.setAttribute('aria-expanded', String(shown));
      if (!b.classList.contains('fold')) b.classList.toggle('active', shown);
    }
    byId('panels').classList.toggle('more', more);
    byId('more').classList.toggle('active', more);
    byId('more').setAttribute('aria-expanded', String(more));
  }
  let dockOpen = '';
  function toggle(name) {
    if (name !== 'chat' && together()) {
      open = open.includes(name) ? open.filter(n => n !== name) : [...open, name];
      try { localStorage.setItem('kosmik.panels', JSON.stringify(open)); } catch { /* This visit only. */ }
    } else {
      dockOpen = dockOpen === name ? '' : name;
      if (['poll', 'timer', 'chat'].includes(dockOpen)) more = false;
    }
    panels();
    if (shows[name] && showing(name)) unseen(name);
    if (dockOpen === name || open.includes(name)) byId('panel-' + name).querySelector('.body input, .body select')?.focus({ preventScroll:true });
  }
  for (const b of document.querySelectorAll('[data-panel]')) b.onclick = () => toggle(b.dataset.panel);
  byId('more').onclick = () => { more = !more; dockOpen = ''; panels(); };
  const closePanel = name => { if (!together() && dockOpen === name) toggle(name); };
  // Warnings and raids need to be seen, so they move to another panel when Tools is hidden.
  function place() {
    const inside = panel => panel.querySelector('.pane-head').after(byId('banners'));
    const home = together() ? ['tools', 'activity', 'chat', 'info'].find(panes.showing) : 'tools';
    if (home === 'tools') document.querySelector('.top').after(byId('banners'));
    else if (home === 'chat') document.querySelector('.chat-top').after(byId('banners'));
    else inside(byId(home));
    if (together()) byId('info').querySelector('.grip').after(byId('now'));
    else document.querySelector('.top').prepend(byId('now'));
    if (together()) document.querySelector('.k-menu').before(byId('views'));
    else document.querySelector('.top').append(byId('views'));
    panels();
  }

  // ---------- can viewers see it? ----------
  // What each tool puts on stream, and whether it goes in a scene of its own instead of the one on stream.
  const shows = {
    poll:() => ['poll'], topic:() => ['topic'], counter:() => state.settings.overlays.counters.length ? ['counter'] : [], wrap:() => ['credits', true],
    timer:() => byId('timerScreen').value === 'timer' ? ['timer'] : ['screen?id=' + byId('timerScreen').value, true]
  };
  const showing = name => !panelOf(document.querySelector(`[data-panel="${name}"].fold`)).classList.contains('closed');
  const looked = {};
  async function unseen(name) {
    if (!shows[name] || !state.ready) return;
    const at = looked[name] = Date.now(), [key, anywhere = false] = shows[name]();
    const r = key ? await post('obs', { do:'seen', key, anywhere }) : {};
    if (looked[name] !== at) return;
    const body = byId('panel-' + name).querySelector('.body');
    body.querySelector('.unseen')?.remove();
    // With OBS closed there is nothing to say. Nothing here keeps a tool from being used.
    if (!['missing', 'hidden'].includes(r.state)) return;
    const note = element('div', '', 'unseen');
    note.setAttribute('role', 'status');
    note.append(element('span', t(r.state === 'hidden' ? 'unseen.hidden' : anywhere ? 'unseen.nowhere' : 'unseen.missing', { scene:r.scene })));
    if (r.state === 'missing') note.append(anywhere ? button(t('obs.add'), () => obs.open(key), 'small') : button(t('unseen.add', { scene:r.scene }), async () => {
      const added = await obs.put(r.scene, [key]);
      if (added.error) return toast(t('obs.failed', { why:why(added.error) }), 'bad');
      toast(t('unseen.added', { scene:r.scene }));
      unseen(name);
    }, 'small'));
    body.prepend(note);
  }
  for (const name of Object.keys(shows)) byId('panel-' + name).querySelector('.body').addEventListener('click', e => {
    // Panels stay open while scenes change, so look again when one is used.
    if (e.target.closest('button') && !e.target.closest('.unseen') && Date.now() - (looked[name] || 0) > 5000) unseen(name);
  });
  byId('timerScreen').onchange = () => unseen('timer');

  // ---------- topic, counters, credits ----------
  byId('topicShow').onclick = async () => {
    const { topic } = state.settings.overlays;
    const text = byId('topicText').value.trim();
    if (!text && !topic.show) return byId('topicText').focus();
    await tried(save({ overlays:{ topic:{ text, show:!topic.show || text !== topic.text } } }));
  };
  byId('topicText').onkeydown = e => { if (e.key === 'Enter') byId('topicShow').click(); };
  byId('topicText').oninput = topicButton;
  function topicButton() {
    const { topic } = state.settings.overlays;
    const off = topic.show && byId('topicText').value.trim() === topic.text;
    byId('topicShow').textContent = t(off ? 'topic.hide' : topic.show ? 'topic.change' : 'topic.show');
    byId('topicShow').classList.toggle('primary', !off);
  }
  const saveCounters = list => tried(save({ overlays:{ counters:list } }));
  byId('counterAdd').onclick = async () => {
    if (await saveCounters([...state.settings.overlays.counters, { id:crypto.randomUUID(), name:'', value:0, show:true }])) byId('counters').lastElementChild?.querySelector('input').focus();
  };
  function counters() {
    const box = byId('counters'), list = state.settings.overlays.counters;
    const same = [...box.children].map(r => r.dataset.id).join() === list.map(c => c.id).join() && box.childElementCount;
    if (!same) box.replaceChildren(...list.map(c => {
      const row = element('div', '', 'counter-row');
      row.dataset.id = c.id;
      const name = element('input');
      name.maxLength = 40;
      name.onchange = () => saveCounters(state.settings.overlays.counters.map(x => x.id === c.id ? { ...x, name:name.value.trim() } : x));
      const step = by => button(by > 0 ? '+' : '−', () => tried(post('count', { id:c.id, by })), 'step');
      const less = step(-1), plus = step(1);
      const eye = button('', () => saveCounters(state.settings.overlays.counters.map(x => x.id === c.id ? { ...x, show:!x.show } : x)), 'small eye');
      const zero = button('0', () => tried(post('count', { id:c.id, to:0 })), 'small zero');
      const gone = button('×', () => saveCounters(state.settings.overlays.counters.filter(x => x.id !== c.id)), 'small gone');
      row.append(name, less, element('b', '', 'num'), plus, eye, zero, gone);
      return row;
    }));
    for (const [i, row] of [...box.children].entries()) {
      const c = list[i], [name, less, value, plus, eye, zero, gone] = row.children;
      if (name !== document.activeElement) name.value = c.name;
      name.placeholder = t('counter.name');
      value.textContent = c.value;
      eye.textContent = t(c.show ? 'counter.on' : 'counter.off');
      eye.setAttribute('aria-pressed', String(c.show));
      for (const [b, key] of [[name, 'counter.name'], [less, 'counter.less'], [plus, 'counter.more'], [eye, 'counter.eye'], [zero, 'counter.zero'], [gone, 'counter.gone']]) { b.title = t(key); b.setAttribute('aria-label', t(key)); }
    }
    byId('counterAdd').hidden = list.length >= 6;
  }
  // Goals fill themselves. These are for what the platforms didn't report.
  function goals() {
    const all = state.settings.overlays.goal, list = ['follow', 'sub', 'custom'].filter(g => all[g].show), box = byId('goals');
    if ([...box.children].map(r => r.dataset.id).join() !== list.join()) box.replaceChildren(...list.map(id => {
      const row = element('div', '', 'goal-line'), step = by => button(by > 0 ? '+' : '−', () => tried(post('count', { goal:id, by })), 'step');
      row.dataset.id = id;
      row.append(element('span'), step(-1), element('b', '', 'num'), step(1));
      return row;
    }));
    for (const row of box.children) {
      const g = all[row.dataset.id], [name, less, value, plus] = row.children;
      name.textContent = g.name || t('goal.' + row.dataset.id);
      value.textContent = g.value + ' / ' + g.target;
      for (const [b, key] of [[less, 'counter.less'], [plus, 'counter.more']]) { b.title = t(key); b.setAttribute('aria-label', name.textContent + ': ' + t(key)); }
    }
  }
  byId('pauseAlerts').onclick = () => tried(post('alert', { do:'pause', on:!state.live.alertsPaused }));
  byId('creditsGo').onclick = async () => {
    const r = await post('credits', { show:!state.live.credits });
    if (r.error) toast(why(r.error), 'warn');
  };
  byId('muteSpeech').onclick = () => tried(post('speech', { do:'mute' }));
  byId('skipSpeech').onclick = () => tried(post('speech', { do:'skip' }));
  byId('moment').onclick = async () => {
    // Twitch and OBS can take a while: the next moment doesn't wait for them, a double click does.
    byId('moment').disabled = true;
    setTimeout(() => { byId('moment').disabled = false; }, 2000);
    const r = await post('moment');
    if (r.error === 'not_saved' || r.error === 'control_offline') return toast(why(r.error), 'bad');
    const where = r.error ? t('moment.local', { why:why(r.error) }) : [r.marker && t('moment.marker'), r.clip && t('moment.clip')].filter(Boolean).join(' ');
    const replay = { saved:'moment.replay', off:'moment.replay.off', unsure:'moment.replay.unsure', failed:'moment.replay.unsure' }[r.replay];
    toast([t('moment.saved') + (where && ' ' + where), replay && t(replay)].filter(Boolean).join('. '), r.error ? 'warn' : 'ok');
  };
  byId('hideChat').onclick = () => hideChat(!state.live.chatHidden);

  for (let i = 1; i <= 5; i++) byId('pollOptions').append(element('input', '', 'option'));
  byId('pollStart').onclick = async () => {
    const r = await post('poll', { do:'start', question:byId('pollQuestion').value, seconds:Number(byId('pollSeconds').value),
      options:[...byId('pollOptions').children].map(i => i.value) });
    if (r.error) return toast(why(r.error), 'bad');
    closePanel('poll');
  };
  const timer = body => tried(post('timer', { screen:byId('timerScreen').value, ...body }));
  byId('raidStop').onclick = async () => report(await post('twitch', { do:'unraid' }), t('done.unraid'));
  byId('clips').onchange = async e => { if (!await tried(save({ clip:e.target.checked }))) byId('clips').checked = state.settings.clip; };
  byId('replay').onchange = async e => { if (!await tried(save({ replay:e.target.checked }))) byId('replay').checked = state.settings.replay; };
  // The list doesn't change under somebody writing a note. It catches up when they leave it.
  byId('moments').addEventListener('focusout', () => setTimeout(() => { if (state.ready && !byId('moments').contains(document.activeElement)) moments(); }));

  function moments() {
    const box = byId('moments');
    const list = [...state.settings.moments].reverse();
    box.replaceChildren();
    if (!list.length) return box.append(element('p', t('moment.none'), 'hint'));
    const stamp = m => m.offset == null ? new Date(m.at).toLocaleString([], { day:'2-digit', month:'2-digit', hour:'2-digit', minute:'2-digit' }) : clock(m.offset);
    for (const m of list.slice(0, 30)) {
      const row = element('div', '', 'moment');
      const note = element('input');
      note.value = m.note;
      note.placeholder = m.game || '…';
      note.setAttribute('aria-label', stamp(m));
      note.onchange = () => { state.settings.moments = state.settings.moments.map(x => x.at === m.at ? { ...x, note:note.value } : x); tried(save({ moments:state.settings.moments })); };
      row.append(element('time', stamp(m), 'num'), note);
      if (/^https:\/\//.test(m.clip)) {
        const a = element('a', t('moment.open'));
        a.href = m.clip; a.target = '_blank'; a.rel = 'noopener noreferrer';
        row.append(a);
      }
      if (m.replay) {
        const b = button(t('moment.file'), () => copy(m.replay, b, t('copied'), t('copy.failed')), 'link');
        b.title = m.replay;
        row.append(b);
      }
      box.append(row);
    }
    const actions = element('div', '', 'row');
    const copyAll = button(t('moment.copy'), () => copy(state.settings.moments.map(m => [stamp(m), m.note || m.game, m.clip, m.replay?.split(/[\\/]/).pop()].filter(Boolean).join(' ')).join('\n'), copyAll, t('copied'), t('copy.failed')), 'small');
    const clear = sure(button(t('moment.clear'), null, 'small'), () => t('moment.clear.sure'), () => tried(save({ moments:[] })));
    actions.append(copyAll, clear);
    box.append(actions);
  }

  // ---------- status ----------
  // Every platform is shown until its button is pressed. Hiding the last one brings all of them back.
  for (const p of platforms) {
    const chip = button('', () => {
      if (hide.has(p)) hide.delete(p); else hide.add(p);
      if (hide.size === platforms.length) hide.clear();
      filter();
      chips();
    }, 'chip');
    chip.append(icon(p), element('span', '', 'num'), element('span', '', 'state'));
    byId('chips').append(chip);
  }
  function chips() {
    platforms.forEach((p, i) => {
      const s = state.live.platforms[p], chip = byId('chips').children[i], [, viewers, status] = chip.children;
      const old = s.viewersAt && Date.now() - s.viewersAt > 180000, off = s.connected === false;
      const count = s.viewers != null && s.live !== false && !off;
      chip.className = 'chip ' + (off ? 'off' : s.live ? 'on' : s.connected ? 'ready' : 'unknown');
      viewers.hidden = !count;
      viewers.textContent = count ? s.viewers : '';
      viewers.classList.toggle('old', !!old);
      status.hidden = !off;
      status.textContent = t('chip.off');
      const last = seen[p] ? t('chip.quiet', { time:clock((Date.now() - seen[p]) / 1000) }) : '';
      const words = [off ? t('chip.off.why') : t(s.live ? 'chip.live' : s.connected ? 'chip.ready' : 'chip.unknown'),
        s.viewers != null ? t('chip.viewers', { n:s.viewers }) : '', old ? t('chip.stale') : '', last, t(hide.has(p) ? 'chip.show' : 'chip.hide')].filter(Boolean);
      chip.title = p + ': ' + words.join(' · ');
      chip.setAttribute('aria-label', chip.title);
      chip.setAttribute('aria-pressed', String(!hide.has(p)));
    });
    const info = platforms.map(p => state.live.info[p]).find(i => i?.title || i?.category);
    byId('now').textContent = info ? [info.category, info.title].filter(Boolean).join(' · ') : t('now.none');
    byId('now').title = t('now');
  }
  byId('now').onclick = () => go('info');

  function suggestion() {
    const l = state.layouts;
    if (!l.online || !l.active || l.active !== l.wanted || state.live.handled === l.active) return;
    // Launchers and crashes flip layouts for a moment. Wait until it settles.
    if (Date.now() - l.since < 5000) return;
    const name = l.profiles.find(p => p.id === l.active)?.name || l.active;
    const preset = state.settings.presets[l.active];
    if (!preset) return { id:l.active, name };
    const rows = pending(preset, state);
    if (rows.length) return { id:l.active, name, preset, rows };
  }
  async function accept(s) {
    updating = s.name;
    banners();
    if (!await tried(save({ preset:s.id }))) { updating = ''; return banners(); }
    post('handled', { profile:s.id });
    const results = await runUpdate(state, s.preset);
    updating = '';
    const bad = results.filter(r => r.error);
    toast(bad.length ? bad.map(r => r.platform + ': ' + r.error).join('\n') : s.name + ': ' + t('st.done'), bad.length ? 'bad' : 'ok');
    banners();
  }

  let shown = '';
  function banners() {
    if (!state.live) return;
    const list = [];
    const add = (id, text, tone, actions = [], until) => list.push({ id, text, tone, actions, until });
    const bot = state.bot;
    if (['offline', 'auth', 'denied'].includes(bot.state)) add('bot', t('ban.' + bot.state), 'warn', [[t('ban.open'), () => go('setup')]]);
    else if (bot.state === 'online' && ['missing', 'multiple', 'denied', 'silent'].includes(bot.action)) add('action', t('ban.action'), 'warn', [[t('ban.open'), () => go('setup')]]);
    else if (bot.action === 'ready' && bot.actionVersion < 2) add('old', t('ban.old'), 'warn', [[t('ban.open'), () => go('setup')]]);
    if (state.live.chatHidden) add('chat', t('ban.chat'), 'bad', [[t('tool.show'), () => hideChat(false)]]);
    for (const p of dropped) add('drop' + p, t('ban.dropped', { platform:p }), 'bad');
    for (const name of state.live.missing) add('output' + name, t('ban.output', { name:name.replace(/^Aitum .*?Output /i, '') }), 'bad', [
      [t('ban.output.quiet'), () => tried(post('output', { do:'quiet', name }))], [t('ban.output.forget'), () => tried(post('output', { do:'forget', name }))]]);
    if (updating) add('updating', t('ban.updating', { name:updating }), 'ok');
    else if (bot.state === 'online' && bot.action === 'ready') {
      const s = suggestion();
      const later = [t('ban.later'), () => tried(post('handled', { profile:s.id }))];
      if (s?.preset) add('suggest' + s.id, t('ban.suggest', { name:s.name, where:s.rows.map(r => r.platform).join(', ') }), 'ok', [[t('ban.update'), () => accept(s), true], later]);
      else if (s) add('new' + s.id, t('ban.suggest.new', { name:s.name }), 'ok', [[t('ban.setup'), async () => { if (await tried(save({ preset:s.id }))) go('info'); }, true], later]);
      if (state.broadcasts.length > 1 && !state.live.broadcast) add('broadcast', t('ban.broadcast'), 'warn', [[t('ban.choose'), () => go('info')]]);
    }
    for (const m of state.items) {
      if (m.type === 'raid' && !m.done && Date.now() - m.at < 600000) {
        add('raid' + m.key, t('ban.raid', { name:m.author, n:m.count ?? '?' }), 'ok', [
          ...(m.source === 'Twitch' && m.login ? [[t('act.shoutout'), () => shoutout(m), true]] : []), [t('act.done'), () => tried(post('done', { key:m.key }))]]);
      }
    }
    const f = state.live.featured;
    if (f) add('feat' + f.shownAt + f.until, t('ban.featured', { name:f.item.author }), 'live', [
      [t('ban.hide'), () => tried(post('feature', { key:null }))], ...(f.until && f.item.key !== 'sample' ? [[t('ban.pin'), () => tried(post('feature', { key:f.item.key, seconds:0 }))]] : [])], f.until);
    const { alert, alertsWaiting:more, alertsPaused } = state.live;
    if (state.live.alertPages && (alert || alertsPaused)) add('alert' + alert?.shownAt + more + alertsPaused, [alertsPaused ? t('ban.alerts.paused') : t('ban.alert', { name:alert.item.author || t('someone') }), more && t('ban.alerts.more', { n:more })].filter(Boolean).join(' · '), alertsPaused ? 'warn' : 'live', [
      ...(alert ? [[t('ban.skip'), () => tried(post('alert', { do:'skip' }))]] : []), ...(alertsPaused ? [[t('ban.resume'), () => tried(post('alert', { do:'pause', on:false })), true]] : []),
      ...(more ? [[t('ban.empty'), () => tried(post('alert', { do:'empty' }))]] : [])]);
    const { speech } = state.live;
    if (speech.paused) add('speech', t('sp.st.paused') + (speech.waiting ? ' · ' + t('ban.alerts.more', { n:speech.waiting }) : ''), 'warn', [[t('ban.resume'), () => tried(post('speech', { do:'pause', on:false })), true]]);
    else if (speech.error && state.settings.speech.on) add('speech' + speech.error, t('sp.trouble', { why:speech.error }), 'warn', [[t('tab.speech'), () => go('speech')]]);
    const { announce } = state.live;
    if (announce.due && announce.due > Date.now()) add('discord' + announce.due, t('ban.discord'), 'ok', [[t('ban.discord.now'), () => tried(post('announce', { do:'now' }))], [t('ban.discord.skip'), () => tried(post('announce', { do:'skip' }))]], announce.due);
    else if (announce.error && (announce.posted || announce.due || state.live.startedAt)) add('discord' + announce.error, t('dc.trouble', { why:why(announce.error) }), 'warn', [[t('tab.discord'), () => go('discord')]]);
    const poll = state.live.poll;
    if (poll?.options) {
      const tallies = poll.options.map((o, i) => (i + 1) + ' ' + o.text + ' (' + o.votes + ')').join(' · ');
      add('poll' + poll.phase + tallies, t('poll.' + poll.phase) + ': ' + tallies, 'live',
        [poll.phase === 'done' ? [t('poll.hide'), () => tried(post('poll', { do:'hide' }))] : [t('poll.end'), () => tried(post('poll', { do:'end' }))]], poll.phase === 'open' ? poll.endsAt : null);
    }
    if (state.live.ad?.until > Date.now()) add('ad' + state.live.ad.until, t('ban.ad', { time:'' }).replace(/\s+\S*$/, ''), 'warn', [], state.live.ad.until);
    if (state.live.samples) add('samples', t('obs.samples'), 'warn', [[t('obs.samples.end'), () => tried(post('obs', { do:'samples', on:false }))]], state.live.samples);
    if (state.live.credits) add('credits', t('credits.on'), 'live', [[t('ban.hide'), () => tried(post('credits', { show:false }))]], state.live.credits.until);
    if (state.settings.overlays.topic.show && (!together() || !open.includes('topic') || !panes.showing('tools'))) add('topic' + state.settings.overlays.topic.text, t('ov.topic') + ': ' + state.settings.overlays.topic.text, 'live', [[t('topic.hide'), () => tried(save({ overlays:{ topic:{ show:false } } }))]]);
    for (const s of timers) {
      const until = state.live.timers[s];
      if (until > Date.now()) add('timer' + s + until, t('screen.' + s), 'live', [[t('timer.add'), () => tried(post('timer', { screen:s, add:60 }))], [t('timer.clear'), () => tried(post('timer', { screen:s }))]], until);
    }
    const signature = list.map(b => b.id + b.text).join('|');
    const box = byId('banners');
    if (signature !== shown) {
      shown = signature;
      box.replaceChildren(...list.map(b => {
        const row = element('div', '', 'banner tone-' + b.tone);
        row.append(element('span', b.text));
        if (b.until) { const c = element('b', '', 'num left'); c.dataset.until = b.until; row.append(c); }
        for (const [label, act, main] of b.actions) row.append(button(label, act, 'small' + (main ? ' primary' : '')));
        return row;
      }));
    }
    for (const c of box.querySelectorAll('.left')) c.textContent = clock((c.dataset.until - Date.now() + 999) / 1000);
  }

  function live() {
    for (const p of platforms) {
      const c = state.live.platforms[p].connected;
      if (was[p] === true && c === false) dropped.add(p);
      if (c !== false) dropped.delete(p);
      was[p] = c;
    }
    byId('hideChat').textContent = t(state.live.chatHidden ? 'tool.show' : 'tool.hide');
    byId('hideChat').classList.toggle('danger', state.live.chatHidden);
    const { speech } = state.live;
    for (const id of ['muteSpeech', 'skipSpeech']) byId(id).hidden = !state.settings.speech.on;
    byId('muteSpeech').textContent = t(speech.muted ? 'tool.speech.on' : 'tool.speech.off');
    byId('muteSpeech').classList.toggle('danger', speech.muted);
    byId('skipSpeech').disabled = !speech.now && !speech.making;
    byId('pauseAlerts').hidden = !state.live.alertPages && !state.live.alertsPaused;
    byId('pauseAlerts').textContent = t(state.live.alertsPaused ? 'tool.alerts.on' : 'tool.alerts.off');
    byId('pauseAlerts').classList.toggle('danger', state.live.alertsPaused);
    byId('creditsGo').textContent = t(state.live.credits ? 'credits.stop' : 'credits.go');
    chips();
    banners();
  }
  function shared() {
    const chat = state.settings.chat;
    const set = (id, value) => { const i = byId(id); if (i !== document.activeElement) i[prop(i)] = value; };
    set('optCommands', chat.commands);
    set('optHighlight', chat.highlight);
    set('optIgnore', chat.ignore.join(', '));
    set('clips', state.settings.clip);
    set('replay', state.settings.replay);
    set('topicText', state.settings.overlays.topic.text);
    topicButton();
    counters();
    goals();
    if (!byId('moments').contains(document.activeElement)) moments();
    filter();
    banners();
  }
  setInterval(() => { if (state.ready) { banners(); if (!document.hidden) chips(); } }, 1000);

  return {
    words() {
      for (const o of byId('pollSeconds').options) o.textContent = t('poll.seconds', { n:o.value });
      [...byId('pollOptions').children].forEach((i, n) => { i.maxLength = 60; i.placeholder = t('poll.option', { n:n + 1 }); i.setAttribute('aria-label', i.placeholder); });
      const screen = byId('timerScreen').value || 'brb';
      byId('timerScreen').replaceChildren(...timers.map(s => new Option(t('screen.' + s), s)));
      byId('timerScreen').value = screen;
      byId('timerButtons').replaceChildren(
        ...[5, 10, 15].map(n => button(t('timer.minutes', { n }), async () => { if (await timer({ seconds:n * 60 })) closePanel('timer'); }, 'small')),
        button(t('timer.add'), () => timer({ add:60 }), 'small'), button(t('timer.clear'), () => timer({}), 'small'));
      byId('ads').replaceChildren(...[30, 60, 90, 180].map(n => sure(button(t('poll.seconds', { n }), null, 'small'), () => t('twitch.ad.sure', { n }),
        async () => report(await post('twitch', { do:'ad', seconds:n }), t('done.ad')))));
      sure(byId('raidGo'), () => t('twitch.raid.sure', { name:byId('raidName').value.trim() }), async () => {
        const name = byId('raidName').value.trim();
        report(await post('twitch', { do:'raid', login:name }), t('done.raid', { name }));
      });
      shown = '';
      composer();
      if (state.ready) both('redraw');
    },
    change(what, detail) {
      if (what === 'hello') {
        for (const [source, sets] of Object.entries(state.emotes)) both('emotes', source, sets);
        for (const m of state.items) if (platforms.includes(m.source)) seen[m.source] = m.at;
        shared();
        fill();
        live();
        for (const name of Object.keys(shows)) if (showing(name)) unseen(name);
      } else if (what === 'emotes') both('emotes', detail.source, detail.sets);
      else if (what === 'settings') shared();
      else if (what === 'live') live();
      else if (what === 'done') {
        const m = state.items.find(i => i.key === detail.key);
        if (m) m.done = detail.done;
        both('done', detail.key, detail.done);
        banners();
      }
      else banners();
    },
    item(m) {
      const at = state.items.findIndex(i => i.key === m.key);
      if (at < 0) state.items.push(m); else state.items[at] = m;
      // A busy chat doesn't push the activity out, as in the program.
      if (state.items.length > 500) state.items.splice(Math.max(0, state.items.findIndex(i => i.kind !== 'event')), 1);
      seen[m.source] = Date.now();
      // News about a message that was cleared here doesn't bring it back.
      if (at < 0 || m.at > cleared) feed.add(m);
      if (m.kind === 'event') activity.add(m);
      if (m.type === 'raid') banners();
    },
    remove(keys, reason) {
      for (const m of state.items) if (keys.includes(m.key)) m.removed = reason;
      both('remove', keys, reason);
    },
    arranged() { place(); if (state.ready) banners(); },
    shown(name) { place(); if (name === 'live') both('pause', false); }
  };
}
