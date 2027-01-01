// Everything here ends up on stream: no controls, no errors, no status. Nothing to show means empty.
import { connect } from './client.mjs';
import { day, time, turn } from './clock.mjs';
import { css, parse, tokens, vivid } from './color.mjs';
import { effects, kindOf, partRules, stacks, viewOf } from './design.mjs';
import { catalog } from './emotes.mjs';
import { fillRow, photo, visible } from './feed.mjs';
import { setLanguage, t } from './i18n.mjs';
import { play } from './sound.mjs';
import { clock, element, icon } from './ui.mjs';

const params = new URLSearchParams(location.search);
// "chat", or "chat-k3x9" for a copy with a design and options of its own.
const id = location.pathname.split('/')[2] || 'chat', kind = kindOf(id);
// Example content: in the preview, and in OBS while the sources are being placed.
let preview = params.has('preview'), begun = false;
const stage = document.getElementById('stage');
document.body.className = kind;
document.documentElement.dataset.kind = kind;
const maps = {};
let online = false;

const lang = () => state.settings.overlays.own[id]?.lang || 'both';
function both(es, en, sep = ' / ') { return lang() === 'es' ? es : lang() === 'en' ? en : es + sep + en; }
const say = key => { const words = l => { setLanguage(l); return t(key); }; return both(words('es'), words('en')); };

const label = (key, m) => {
  setLanguage(lang() === 'en' ? 'en' : 'es');
  if (key !== 'event') return t(key);
  return t(m.type === 'gift' && m.count === 1 ? 'ev.gift.1' : m.type === 'resub' && !m.count ? 'ev.sub' : 'ev.' + m.type, { n:m.count ?? '?', amount:m.amount, label:m.label });
};
const sample = [
  { source:'Twitch', author:'alan_92', color:'#b79cff', text:'Buenas kosmik! Kappa' }, { source:'Kick', author:'alexplay', text:'que ondaaa' },
  { source:'YouTube', author:'Martín Pérez', text:'¿Cuándo sale el video?' }, { source:'Twitch', author:'un_nombre_de_usuario_larguísimo_de_verdad', color:'#5ec8b3', text:'Un mensaje un poco más largo para ver cómo corta la línea en la tarjeta.' },
  { source:'Kick', author:'lucas', text:'🎮🎮🎮' }
].map((m, i) => ({ kind:'chat', key:'s' + i, at:Date.now(), ...m }));

// ---------- chat ----------
const rows = new Map();
function options() {
  const s = settings().chat;
  // Addresses copied from the first preview carry their options with them. Those still win.
  const n = (key, min, max, value) => { const x = parseInt(params.get(key), 10); return Number.isFinite(x) ? Math.min(max, Math.max(min, x)) : value; };
  return {
    platform:params.get('platform') || s.platform, size:n('size', 12, 64, s.size), limit:n('limit', 1, 50, s.limit), fade:preview ? 0 : n('fade', 0, 300, s.fade), delay:preview ? 0 : s.delay,
    style:params.get('style') || s.style, commands:!(params.get('commands') === 'show' || s.commands), events:s.events, photos:s.pictures,
    ignore:[...state.settings.chat.ignore, ...s.ignore, ...(params.get('ignore') || '').split(',')].map(x => x.trim().toLowerCase()).filter(Boolean)
  };
}
function drop(key) {
  const r = rows.get(key);
  if (!r) return;
  clearTimeout(r.timer);
  r.row?.remove();
  rows.delete(key);
}
function show(key, o, animate) {
  const r = rows.get(key);
  if (!r) return;
  r.row = fillRow(element('article'), r.m, { map:maps[r.m.source], label, overlay:true, photos:o.photos });
  if (animate) r.row.classList.add('enter');
  stage.append(r.row);
  const drawn = [...rows].filter(([, x]) => x.row);
  for (const [old] of drawn.slice(0, Math.max(0, drawn.length - o.limit))) drop(old);
  if (o.fade) r.timer = setTimeout(() => {
    r.row.classList.add('leave');
    r.timer = setTimeout(() => drop(key), 400);
  }, Math.max(0, r.m.at + (o.delay + o.fade) * 1000 - Date.now()));
}
function receive(m) {
  if (kind !== 'chat' || (m.test && !preview) || m.removed || m.vote) return;
  const o = options();
  if (rows.has(m.key)) { rows.get(m.key).m = m; return; }
  // Hidden for a reason: what was written before it came back stays out.
  if (!preview && (state.live.chatHidden || m.at <= state.live.chatSince) || !visible(m, o)) return;
  const age = Date.now() - m.at;
  if (o.fade && age > (o.delay + o.fade) * 1000) return;
  const r = { m };
  rows.set(m.key, r);
  // Held back so a moderator or bot can remove it before anyone sees it.
  const wait = o.delay * 1000 - age;
  if (wait > 0) r.timer = setTimeout(() => show(m.key, options(), true), wait);
  else show(m.key, o, age < 1500);
}
function redrawChat() {
  for (const key of [...rows.keys()]) drop(key);
  const o = options();
  document.body.style.fontSize = o.size + 'px';
  document.body.dataset.photos = o.photos;
  for (const name of ['plain', 'rows']) document.body.classList.toggle(name, o.style === name);
  if (state.live.chatHidden && !preview) return;
  for (const m of preview ? [...sample, { kind:'event', key:'s9', at:Date.now(), type:'follow', source:'Twitch', author:'lucia_vt', text:'' }] : state.items) receive(m);
}

// ---------- featured message ----------
let card, cardKey, removing;
function featured() {
  const f = preview ? { shownAt:1, item:{ ...sample[2], text:'¿Cuándo sale el video de Elden Ring? Lo estoy esperando hace meses 🎮' } } : state.live.featured;
  const key = f && f.item.key + '/' + f.shownAt + '/' + settings().featured.layout;
  if (key === cardKey) return;
  const pinned = card && f && cardKey?.startsWith(f.item.key + '/') && cardKey.endsWith('/' + settings().featured.layout);
  cardKey = key;
  if (pinned) return;
  if (card) {
    const old = card;
    card = null;
    // A moderated message must be gone now, not after an animation.
    if (removing) old.remove();
    else { old.classList.add('leave'); setTimeout(() => old.remove(), 190); }
  }
  removing = false;
  if (!f) return;
  const m = f.item;
  card = element('article', '', 'panel message' + (settings().featured.layout === 'bar' ? ' message-bar' : ''));
  const head = element('header');
  const name = element('bdi', m.author, 'name');
  if (/^#[\da-f]{6}$/i.test(m.color)) name.style.setProperty('--user', m.color);
  head.append(icon(m.source), name);
  if (m.kind === 'event') head.append(element('span', label('event', m), 'what'));
  card.append(head);
  const line = fillRow(element('p'), m, { map:maps[m.source], overlay:true });
  const body = line.querySelector('.body');
  if (m.text) card.append(body);
  if (Date.now() - f.shownAt < 1500) card.classList.add('enter');
  const mine = card;
  setTimeout(() => { if (card === mine) stage.append(mine); if (mine.isConnected && body.scrollHeight > body.clientHeight + 2) body.classList.add('long'); }, stage.childElementCount ? 180 : 0);
}

// ---------- one panel that comes and goes ----------
// Same key: only its texts change. Another key: the old panel leaves and the new one enters. No key: it leaves.
let panel, panelKey;
function present(key, build, className = '') {
  if (key === panelKey) return panel;
  const old = panel;
  const quiet = panelKey === undefined;
  panelKey = key;
  panel = null;
  if (old) { old.classList.add('leave'); setTimeout(() => old.remove(), 190); }
  if (key == null) return null;
  panel = element('article', '', 'panel ' + className + (quiet ? '' : ' enter'));
  build(panel);
  const mine = panel;
  if (old) setTimeout(() => { if (panel === mine) stage.append(mine); }, 180); else stage.append(mine);
  return panel;
}
function line(parent, text, className) {
  const e = element('div', text, className);
  e.dir = 'auto';
  parent.append(e);
  return e;
}
let seen, mine;
function settings() {
  if (seen !== state.settings.overlays) { seen = state.settings.overlays; mine = viewOf(seen, id); }
  return mine;
}

// ---------- now playing ----------
const note = 'M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zm12-2a3 3 0 1 1-6 0 3 3 0 0 1 6 0z';
let heard = false, pausedAt = 0, songSince = 0, songKey, tint = '';
function drawArt(box, id) {
  const image = new Image();
  image.onload = () => {
    const canvas = element('canvas');
    canvas.width = canvas.height = 320;
    const c = canvas.getContext('2d', { willReadFrequently:true });
    let [x, y, w, h] = [0, 0, image.naturalWidth, image.naturalHeight];
    c.drawImage(image, 0, 0, 320, 320);
    // Some Spotify covers come with see-through margins and a logo strip under the picture.
    const alpha = (px, py) => c.getImageData(px, py, 1, 1).data[3];
    if (w === 300 && h === 300 && !alpha(6, 6) && !alpha(313, 6)) [x, y, w, h] = [33, 0, 234, 234];
    const side = Math.min(w, h);
    c.clearRect(0, 0, 320, 320);
    c.drawImage(image, x + (w - side) / 2, y + (h - side) / 2, side, side, 0, 0, 320, 320);
    if (!box.isConnected && panel && !panel.contains(box)) return;
    box.replaceChildren(canvas);
    tint = vivid(c.getImageData(0, 0, 320, 320).data);
    if (settings().song.tint) style();
  };
  image.src = '/api/art/' + id;
}
// A name that doesn't fit stays still for a while, goes round once and rests again.
function goRound(e, pause) {
  const still = !pause || document.documentElement.dataset.motion === 'off';
  let first = e.firstElementChild;
  if (!first) { first = element('span', e.textContent); e.replaceChildren(first); }
  // Two lines of a big cover are enough for most. Longer than that, it becomes one that moves.
  if (!e.dataset.round && !still) e.classList.toggle('one', e.scrollHeight > e.clientHeight + 4);
  const width = first.offsetWidth, css = getComputedStyle(e), room = Math.floor(e.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight)), key = still || !room || width <= room + 1 ? '' : [width, room, pause].join();
  if ((e.dataset.round || '') === key) return;
  e.dataset.round = key;
  for (const a of e.getAnimations({ subtree:true })) a.cancel();
  e.classList.toggle('round', !!key);
  e.replaceChildren(first);
  if (!key) return;
  const again = first.cloneNode(true), gap = 48, all = width + gap, moving = all / 55 * 1000, rest = pause * 1000;
  again.setAttribute('aria-hidden', 'true');
  e.append(again);
  const far = (css.direction === 'rtl' ? '' : '-') + all + 'px';
  for (const x of [first, again]) x.animate([{ translate:'0' }, { translate:'0', offset:rest / (rest + moving) }, { translate:far }], { duration:rest + moving, iterations:Infinity });
}
function song() {
  const o = settings().song;
  const m = state.music || (preview ? { title:'Una canción de ejemplo', artist:'Artista', album:'', playing:true, position:84000, at:Date.now(), duration:213000 } : null);
  const key = m && JSON.stringify([m.title, m.artist, m.album]);
  if (key !== songKey) { songKey = key; songSince = Date.now(); tint = ''; if (o.tint) style(); }
  if (!m || m.playing) pausedAt = 0; else pausedAt ||= Date.now();
  // With examples in OBS a song that was already paused stays, so it can be placed. One that is paused now still hides.
  if (state.music?.playing) heard = true;
  const stays = params.has('preview') || preview && !heard;
  const hide = !m || (!stays && ((o.paused === 'hide' && pausedAt && Date.now() - pausedAt > 5000) || (o.seconds && Date.now() - songSince > o.seconds * 1000)));
  const p = present(hide ? null : key + o.layout + o.progress, box => {
    const art = element('div', '', 'art');
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    const path = document.createElementNS(svg.namespaceURI, 'path');
    path.setAttribute('d', note);
    svg.append(path);
    art.append(svg);
    const words = element('div', '', 'words');
    line(words, m.title, 'title');
    line(words, m.artist, 'artist');
    box.append(art, words);
    if (o.progress) { const bar = element('div', '', 'bar'); bar.append(element('i')); (o.layout === 'card' ? words : box).append(bar); }
  }, 'song-' + o.layout);
  if (!p) return;
  p.classList.toggle('paused', !m.playing);
  if (p.isConnected) for (const e of p.querySelectorAll('.words > .title, .artist')) goRound(e, o.scroll);
  const art = p.querySelector('.art');
  if (m.art && art.dataset.id !== m.art) { art.dataset.id = m.art; drawArt(art, m.art); }
  const bar = p.querySelector('.bar');
  if (bar) {
    bar.hidden = !m.duration;
    const done = m.duration ? Math.min(1, (m.position + (m.playing ? Date.now() - m.at : 0)) / m.duration) : 0;
    // Pixel moves in blocks, like an old loading bar.
    bar.firstChild.style.transform = 'scaleX(' + (document.documentElement.dataset.look === 'pixel' ? Math.floor(done * 24) / 24 : done) + ')';
  }
}

// ---------- topic, countdown, title, uptime, counters ----------
function topic() {
  const o = settings().topic;
  const text = o.show && o.text ? o.text : preview ? o.text || '¿Mejor juego de este año?' : '';
  present(text || null, box => { line(box, both('Tema', 'Topic'), 'kicker'); line(box, text, 'topic-text'); });
}
function timer() {
  const o = settings().timer;
  const ends = preview ? Date.now() + 299000 : state.live.timers.timer;
  const label = lang() === 'es' ? o.es : lang() === 'en' ? o.en : [o.es, o.en].filter(Boolean).join(' / ');
  const p = present(ends && ends + 5000 > Date.now() ? 'timer' + label : null, box => { if (label) line(box, label, 'kicker'); line(box, '', 'digits'); });
  if (p) p.querySelector('.digits').textContent = clock(Math.ceil(Math.max(0, ends - Date.now()) / 1000));
}
let titleKey, titleSince = 0;
function title() {
  const info = ['Twitch', 'Kick', 'YouTube'].map(p => state.live.info[p]).find(i => i?.title || i?.category) || (preview ? { title:'Ranked con los pibes | !discord', category:'League of Legends' } : null);
  const key = info ? (info.category || '') + '\n' + (info.title || '') : null;
  const seconds = settings().title.seconds;
  if (key !== titleKey) {
    // Already there when this source loaded: nothing changed, unless the stream just began.
    if (titleKey !== undefined || Date.now() - state.live.startedAt < 15000) titleSince = Date.now();
    titleKey = key;
  }
  present(key && (preview || !seconds || Date.now() - titleSince < seconds * 1000) ? key : null, box => { if (info.category) line(box, info.category, 'kicker'); if (info.title) line(box, info.title, 'title-text'); });
}
function uptime() {
  const since = preview ? Date.now() - 5025000 : state.live.startedAt;
  const label = settings().uptime.label;
  const p = present(since ? 'uptime' + label + lang() : null, box => { if (label) line(box, both('En vivo', 'Live'), 'kicker'); line(box, '', 'digits'); });
  if (p) p.querySelector('.digits').textContent = clock((Date.now() - since) / 1000);
}
function counter() {
  let list = settings().counters.filter(c => c.show);
  if (preview && !list.length) list = [{ id:'a', name:'Muertes', value:7 }, { id:'b', name:'Wins', value:3 }];
  const versus = settings().counter.layout === 'versus' && list.length === 2;
  const layout = versus ? 'versus' : settings().counter.layout === 'column' ? 'column' : 'row';
  const p = present(list.length ? layout + JSON.stringify(list.map(c => [c.id, c.name])) : null, box => {
    for (const c of list) { const one = element('div', '', 'count'); if (c.name) line(one, c.name, 'kicker'); one.append(element('b', String(c.value))); box.append(one); }
  }, 'count-' + layout);
  if (p) p.querySelectorAll('b').forEach((b, i) => {
    const value = String(list[i].value);
    if (b.textContent === value) return;
    b.textContent = value;
    b.classList.remove('bump');
    void b.offsetWidth;
    b.classList.add('bump');
  });
}

// ---------- credits ----------
let creditsKey, creditPages;
function person(n) {
  const row = element('div', '', 'person');
  row.append(icon(n.source), element('bdi', n.author));
  return row;
}
function turnCredits() {
  const p = creditPages;
  if (!p?.pages.length) return;
  const at = Math.floor((Date.now() - p.from) / p.each);
  const now = preview ? at % p.pages.length : Math.min(p.pages.length - 1, Math.max(0, at));
  if (now === p.shown) return;
  p.shown = now;
  const page = element('div', '', 'roll enter');
  line(page, p.pages[now].title, 'kicker');
  for (const n of p.pages[now].names) page.append(person(n));
  p.box.lastElementChild.replaceWith(page);
}
function credits() {
  const names = (source, ...list) => list.map(author => ({ author, source }));
  const c = preview ? { startedAt:Date.now() - 4000, until:Date.now() + 26000, support:names('Twitch', 'alan_92', 'NoahPlays', 'Clara'), raid:names('Twitch', 'AnaPlays'), follow:names('Kick', 'lucia_vt', 'el_pibe', 'ramiro') } : state.live.credits;
  const key = c && (preview ? '' : c.startedAt) + lang() + settings().credits.layout;
  if (key === creditsKey) return turnCredits();
  creditsKey = key;
  stage.replaceChildren();
  creditPages = null;
  if (!c) return;
  const box = element('article', '', 'panel'), roll = element('div', '', 'roll');
  const thanks = parent => {
    if (lang() !== 'en') line(parent, '¡Gracias!', 'headline');
    if (lang() !== 'es') line(parent, 'Thank you!', lang() === 'both' ? 'second' : 'headline');
  };
  const groups = [['support', 'Apoyaron el stream', 'Supporters'], ['raid', 'Raids', 'Raids'], ['follow', 'Nuevos seguidores', 'New followers']];
  if (settings().credits.layout === 'pages') {
    // Six names at a time, turned at the same moment in every source.
    const pages = groups.flatMap(([group, es, en]) => Array.from({ length:Math.ceil(c[group].length / 6) }, (_, i) => ({ title:es === en ? es : both(es, en), names:c[group].slice(i * 6, i * 6 + 6) })));
    creditPages = { box, pages, from:c.startedAt, each:Math.max(2500, (c.until - c.startedAt) / Math.max(1, pages.length)), shown:-1 };
    const head = element('header');
    thanks(head);
    box.classList.add('paged');
    box.append(head, roll);
    stage.append(box);
    return turnCredits();
  }
  thanks(roll);
  for (const [group, es, en] of groups) {
    if (!c[group].length) continue;
    line(roll, es === en ? es : both(es, en), 'kicker');
    for (const n of c[group]) roll.append(person(n));
  }
  box.append(roll);
  stage.append(box);
  // Joining late or reloading lands where the roll already is.
  // The preview starts with the thanks already in view.
  roll.animate([{ transform:'translateY(' + box.clientHeight * (preview ? .25 : 1) + 'px)' }, { transform:'translateY(-' + roll.offsetHeight + 'px)' }],
    { duration:c.until - c.startedAt, delay:preview ? 0 : c.startedAt - Date.now(), fill:'both', iterations:preview ? Infinity : 1 });
}

// ---------- starting, break, ending ----------
const moment = ['starting', 'brb', 'ending'].includes(params.get('id')) ? params.get('id') : 'brb';
let screenKey;
function screen() {
  const s = state.settings.overlays.screens[moment];
  const info = ['Twitch', 'Kick', 'YouTube'].map(p => state.live.info[p]).find(i => i?.title || i?.category) || (preview ? { title:'Ranked con los pibes | !discord', category:'League of Legends' } : {});
  const ends = preview ? Date.now() + 299000 : state.live.timers[moment];
  const left = ends - Date.now();
  // Just past zero there is still something to say; long after, there isn't.
  const time = !ends || left < -900000 ? '' : left > 0 ? clock(Math.ceil(left / 1000)) : both('¡Ya casi!', 'Any moment now');
  const split = settings().screen.layout === 'split';
  const key = JSON.stringify([s, info, lang(), !!time, split]);
  if (key !== screenKey) {
    screenKey = key;
    const parts = [];
    const add = (text, className) => { if (text) { const e = element('div', text, className); e.dir = 'auto'; parts.push(e); } };
    if (s.info) add(info.category, 'kicker');
    if (lang() !== 'en') add(s.es, 'headline');
    if (lang() !== 'es') add(s.en, lang() === 'both' && s.es ? 'second' : 'headline');
    if (s.info) add(info.title, 'line');
    add(s.line, 'line');
    if (time) add(' ', 'left');
    stage.replaceChildren();
    if (parts.length) {
      const p = element('article', '', 'panel' + (split ? ' split' : ''));
      if (split) { const side = element('div'); side.append(...parts.filter(e => e.className !== 'left')); p.append(side, ...parts.filter(e => e.className === 'left')); } else p.append(...parts);
      stage.append(p);
    }
  }
  const shown = stage.querySelector('.left');
  if (shown && shown.textContent !== time) { shown.textContent = time; shown.classList.toggle('words', left <= 0); }
}

// ---------- poll ----------
let pollKey;
function poll() {
  const p = preview ? { question:'¿Qué jugamos después?', phase:'open', endsAt:Date.now() + 42000, total:25, options:[{ text:'League of Legends', votes:14 }, { text:'Minecraft', votes:8 }, { text:'Dead by Daylight', votes:3 }] } : state.live.poll;
  if (!p?.options) { stage.replaceChildren(); pollKey = null; return; }
  const wide = settings().poll.layout === 'wide';
  const key = wide + p.question + p.options.map(o => o.text).join('|') + p.endsAt * !preview;
  if (key !== pollKey) {
    pollKey = key;
    const panel = element('article', '', 'panel poll-card enter' + (wide ? ' poll-wide' : ''));
    panel.style.setProperty('--n', p.options.length);
    const q = element('h1', p.question);
    q.dir = 'auto';
    panel.append(q);
    p.options.forEach((o, i) => {
      const row = element('div', '', 'option');
      const name = element('span', o.text, 'text');
      name.dir = 'auto';
      row.append(element('i'), element('b', String(i + 1)), name, element('span', '', 'percent'));
      panel.append(row);
    });
    panel.append(element('footer'));
    stage.replaceChildren(panel);
  }
  const best = Math.max(...p.options.map(o => o.votes));
  stage.querySelectorAll('.option').forEach((row, i) => {
    const share = p.total ? p.options[i].votes / p.total : 0;
    row.querySelector('i').style.transform = 'scaleX(' + share + ')';
    row.querySelector('.percent').textContent = Math.round(share * 100) + '%';
    row.classList.toggle('winner', p.phase === 'done' && best > 0 && p.options[i].votes === best);
  });
  const n = p.options.length;
  const votes = p.total + ' ' + both(p.total === 1 ? 'voto' : 'votos', p.total === 1 ? 'vote' : 'votes');
  stage.querySelector('footer').textContent = p.phase === 'done' ? votes
    : p.phase === 'closing' ? both('Cerrando…', 'Closing…') + ' · ' + votes
      : both('Escribí 1–' + n, 'Type 1–' + n) + ' · ' + clock(Math.ceil((p.endsAt - Date.now()) / 1000)) + ' · ' + votes;
}

// ---------- alerts ----------
const glyphs = { subscriber:'follow', follow:'follow', sub:'sub', resub:'sub', member:'sub', milestone:'sub', gift:'gift', raid:'raid', reward:'reward' };
let alertAt, onAir = true;
// OBS says when this source is on stream. An alert nobody can see makes no sound.
addEventListener('obsSourceActiveChanged', e => { onAir = e.detail?.active !== false; });
// A copy can take some of the alerts, like the raids. The first one leaves those to it.
const alertGroup = m => ({ follow:'follow', subscriber:'follow', sub:'sub', resub:'sub', gift:'sub', member:'sub', milestone:'sub', raid:'raid', reward:'reward' })[m.type] || 'support';
function forUs(m, o) {
  const group = alertGroup(m);
  if (o[group] || id !== kind) return o[group];
  return !!m.test && !Object.entries(settings().copies).some(([k, c]) => kindOf(k) === 'alert' && c.set[group]);
}
function alert() {
  // A copy that was deleted, in a source OBS still has: it isn't the one that shows them anymore.
  if (!settings().own[id]) { present(null, () => {}); return; }
  const o = settings().alert;
  const a = preview ? { shownAt:1, item:{ key:'s', kind:'event', type:'resub', source:'Twitch', author:'NoahPlays', count:8, text:'¡Ocho meses ya! Kappa' } } : state.live.alert;
  const m = a?.item && (preview || forUs(a.item, o)) ? a.item : null;
  // The hidden chat includes what people write in here.
  const words = m && o.text && !state.live.chatHidden ? m.text : '';
  const p = present(m ? m.key + '/' + a.shownAt + !!words : null, box => {
    const flag = element('div', '', 'flag'), body = element('div', '', 'words');
    flag.append(icon(glyphs[m.type] || 'support'));
    const head = element('header');
    head.append(icon(m.source), element('bdi', m.author || t('someone'), 'name'));
    const what = l => { setLanguage(l); return m.others ? t(m.others === 1 ? 'ev.others.1' : 'ev.others', { n:m.others }) : t(eventKey(m), { n:m.count ?? '?', amount:m.amount, label:m.label }); };
    body.append(head);
    line(body, both(what('es'), what('en')), 'what');
    if (words) { const said = fillRow(element('p'), m, { map:maps[m.source], overlay:true }).querySelector('.body'); body.append(said); }
    box.append(flag, body);
  }, 'alert-card');
  const loaded = alertAt === undefined;
  if (!m) { alertAt = null; return; }
  // Loading this page in the middle of an alert shows it, but doesn't ring again.
  if (alertAt !== a.shownAt) { alertAt = a.shownAt; if (!preview && !loaded && p && onAir) play(o.sound, o.volume); }
}
const eventKey = m => m.type === 'gift' && m.count === 1 ? 'ev.gift.1' : m.type === 'resub' && !m.count ? 'ev.sub' : 'ev.' + m.type;

// ---------- goals ----------
const goalNames = { follow:['Seguidores', 'Followers'], sub:['Subs', 'Subs'], custom:['Meta', 'Goal'] };
const amounts = n => String(n).replace(/\B(?=(\d{3})+$)/g, '.');
function goal() {
  const all = settings().goal;
  const list = Object.keys(goalNames).filter(k => all[k].show).map(k => ({ id:k, ...all[k], name:all[k].name || (goalNames[k][0] === goalNames[k][1] ? goalNames[k][0] : both(...goalNames[k])) }));
  if (preview) for (const g of list) g.value ||= Math.round(g.target * .68);
  const p = present(list.length ? JSON.stringify(list.map(g => [g.id, g.name, g.target])) : null, box => {
    for (const g of list) {
      const one = element('div', '', 'goal-row'), head = element('header');
      line(head, g.name, 'goal-name');
      head.append(element('b'), element('small', '/ ' + amounts(g.target)));
      const bar = element('div', '', 'bar');
      bar.append(element('i'));
      one.append(head, bar);
      box.append(one);
    }
  }, 'goals');
  if (p) p.querySelectorAll('.goal-row').forEach((row, i) => {
    const g = list[i], b = row.querySelector('b'), value = amounts(g.value), reached = g.value >= g.target;
    row.querySelector('i').style.transform = 'scaleX(' + Math.min(1, g.value / g.target) + ')';
    if (b.textContent !== value) {
      const first = !b.textContent;
      b.textContent = value;
      if (!first) { b.classList.remove('bump'); void b.offsetWidth; b.classList.add('bump'); }
      row.classList.toggle('reached', reached);
      // Only the moment it is reached, not every time this page loads.
      if (!first && reached && !row.dataset.done) row.classList.add('cheer');
      row.dataset.done = reached ? '1' : '';
    }
  });
}

// ---------- latest names ----------
const latestNames = { follow:['Último follow', 'Latest follow'], sub:['Última sub', 'Latest sub'], support:['Último apoyo', 'Latest support'], raid:['Último raid', 'Latest raid'] };
const latestSample = { follow:{ author:'lucia_vt', source:'Kick' }, sub:{ author:'alan_92', source:'Twitch' }, support:{ author:'Clara', source:'YouTube', type:'superchat', amount:'ARS 2.500' }, raid:{ author:'AnaPlays', source:'Twitch', type:'raid', count:24 } };
function latest() {
  const o = settings().latest;
  let list = Object.keys(latestNames).filter(k => o[k] && (state.settings.latest[k] || preview)).map(k => ({ id:k, ...(state.settings.latest[k] || latestSample[k]) }));
  if (o.layout === 'turns' && list.length) list = [list[Math.floor(Date.now() / 8000) % list.length]];
  const extra = l => l.type === 'raid' && l.count ? '+' + l.count : l.type === 'cheer' ? l.count + ' bits' : l.type === 'kicks' ? l.count + ' Kicks' : l.amount || '';
  present(list.length ? o.layout + JSON.stringify(list) : null, box => {
    for (const l of list) {
      const one = element('div', '', 'last'), who = element('div', '', 'person');
      line(one, both(...latestNames[l.id]), 'kicker');
      who.append(icon(l.source), element('bdi', l.author));
      if (extra(l)) who.append(element('small', extra(l)));
      one.append(who);
      box.append(one);
    }
  }, 'strip strip-' + o.layout);
}

// ---------- viewers ----------
function viewers() {
  const all = preview ? { Twitch:48, Kick:12, YouTube:7 } : Object.fromEntries(Object.entries(state.live.platforms)
    .filter(([, p]) => p.viewers != null && p.live !== false && Date.now() - p.viewersAt < 600000).map(([k, p]) => [k, p.viewers]));
  const names = Object.keys(all), each = settings().viewers.each && names.length > 1;
  const p = present(names.length ? each + names.join() : null, box => {
    const total = element('div', '', 'total');
    total.append(element('i', '', 'dot'), element('b'));
    box.append(total);
    if (each) for (const n of names) { const one = element('div', '', 'each'); one.append(icon(n), element('span', '', 'num')); box.append(one); }
  });
  if (!p) return;
  p.querySelector('b').textContent = amounts(names.reduce((n, k) => n + all[k], 0));
  if (each) p.querySelectorAll('.each .num').forEach((e, i) => { e.textContent = amounts(all[names[i]]); });
}

// ---------- where else to find the channel ----------
function linkList() {
  const list = settings().links.list.filter(l => l.text);
  return preview && !list.length ? [{ kind:'Discord', text:'discord.gg/tuserver' }, { kind:'Instagram', text:'@tunombre' }, { kind:'YouTube', text:'/tucanal' }] : list;
}
function linkRow(l) {
  const one = element('div', '', 'link');
  if (l.kind !== 'Text') one.append(icon(l.kind));
  one.append(element('bdi', l.text));
  return one;
}
function links() {
  const o = settings().links;
  let list = linkList();
  if (o.layout === 'turns' && list.length) {
    // From the clock, so every scene shows the same one.
    const lap = list.length * o.seconds + (preview ? 0 : o.rest), at = Math.floor(Date.now() / 1000) % lap;
    list = list.slice(Math.floor(at / o.seconds)).slice(0, 1);
  }
  present(list.length ? o.layout + JSON.stringify(list) : null, box => {
    for (const l of list) box.append(linkRow(l));
  }, 'links-' + o.layout);
}

// ---------- the time, alone or with the links ----------
function timeOfDay() {
  const o = settings().clock, now = new Date(), list = o.layout === 'alone' ? [] : linkList();
  const layout = list.length ? o.layout : 'alone';
  // Everything that takes turns stays in the same spot, so the panel keeps its size.
  const p = present(JSON.stringify([layout, o.label, o.date, o.hours, list]), box => {
    const face = element('div', '', 'face'), digits = element('div', '', 'digits');
    if (o.label) line(face, o.label, 'kicker');
    digits.append(element('span'), element('small'));
    face.append(digits);
    if (o.date) line(face, '', 'date');
    const turns = layout === 'beside' ? element('div', '', 'turns') : box;
    box.append(face);
    turns.append(...list.map(linkRow));
    if (turns !== box) box.append(turns);
  }, 'clock-' + layout);
  const put = (e, text) => { if (e && e.textContent !== text) e.textContent = text; };
  const [text, half] = time(now, o);
  put(p.querySelector('.digits span'), text);
  put(p.querySelector('.digits small'), half);
  put(p.querySelector('.date'), o.date ? day(now, lang()) : '');
  if (layout === 'alone') return;
  const on = turn(now.getTime(), list.length, settings().links.seconds, layout === 'beside' ? 0 : preview ? Math.min(5, o.every) : o.every);
  p.querySelector('.face').classList.toggle('on', layout === 'beside' || on < 0);
  p.querySelectorAll('.link').forEach((e, i) => e.classList.toggle('on', i === on));
}

// ---------- camera ----------
let cameraKey;
function camera() {
  const o = settings().camera, key = JSON.stringify(o);
  if (key === cameraKey) return;
  cameraKey = key;
  const box = element('div', '', 'cam cam-' + o.shape);
  box.append(element('div', '', 'ring'));
  if (o.name || o.line || preview) {
    const plate = element('div', '', 'panel plate');
    line(plate, o.name || (o.line ? '' : 'Kosmik'), 'plate-name');
    if (o.line) line(plate, o.line, 'plate-line');
    if (!o.name && o.line) plate.firstChild.remove();
    box.append(plate);
  }
  stage.replaceChildren(box);
}

// ---------- emotes ----------
const flying = new Set(), recent = [];
let nextSample = 0;
function fly(content) {
  const o = settings().emotes;
  // The rest of a wave comes later: the chat may have been hidden meanwhile.
  if (flying.size >= o.limit || !preview && state.live.chatHidden) return;
  const e = element('div', '', 'fly');
  e.append(content);
  e.style.fontSize = o.size * (.75 + Math.random() * .5) + 'px';
  const still = document.documentElement.dataset.motion === 'off';
  const x = Math.random() * .86, up = stage.clientHeight, sway = (Math.random() - .5) * up * .18, turn = (Math.random() - .5) * 30;
  e.style.left = x * 100 + '%';
  if (still) e.style.bottom = Math.random() * 80 + '%';
  stage.append(e);
  flying.add(e);
  e.animate(still ? [{ opacity:0 }, { opacity:1, offset:.1 }, { opacity:1, offset:.85 }, { opacity:0 }] : [
    { transform:'translate(0, 100%) scale(.4)', opacity:0 }, { transform:`translate(${sway * .3}px, ${-up * .1}px) scale(1.08)`, opacity:1, offset:.12 },
    { transform:`translate(${-sway * .5}px, ${-up * .5}px) rotate(${turn}deg)`, opacity:1, offset:.6 }, { transform:`translate(${sway}px, ${-up * .96}px) rotate(${-turn}deg)`, opacity:0 }
  ], { duration:still ? 3000 : 4500 + Math.random() * 2500, easing:'linear' }).finished.catch(() => {}).finally(() => { flying.delete(e); e.remove(); });
}
function flyFrom(m) {
  if (m.kind !== 'chat' || m.test || m.removed || m.vote || state.live.chatHidden || !visible(m, options()) || Date.now() - m.at > 5000) return;
  const row = fillRow(element('p'), m, { map:maps[m.source], overlay:true });
  const found = [...row.querySelectorAll('.body .emote')].map(node => ({ name:node.querySelector('img')?.src, node }));
  for (const [face] of m.text.matchAll(/(?:\p{Emoji_Presentation}|\p{Extended_Pictographic}\ufe0f)(?:\u200d\p{Extended_Pictographic}|\p{Emoji_Modifier}|\ufe0f)*/gu)) found.push({ name:face, node:document.createTextNode(face) });
  if (settings().emotes.when === 'all') { for (const f of found.slice(0, 6)) fly(f.node); return; }
  // Together: three people with the same one within ten seconds set off a wave.
  const now = Date.now(), who = m.source + '/' + (m.userId || m.author);
  while (recent.length && now - recent[0].at > 10000) recent.shift();
  for (const f of new Map(found.map(f => [f.name, f])).values()) {
    recent.push({ at:now, who, name:f.name });
    if (new Set(recent.filter(r => r.name === f.name).map(r => r.who)).size < 3) continue;
    for (let i = 0; i < 10; i++) setTimeout(() => fly(f.node.cloneNode(true)), i * 130);
    for (let i = recent.length; i--;) if (recent[i].name === f.name) recent.splice(i, 1);
  }
}
function emotes() {
  if (!preview && state.live.chatHidden) for (const e of flying) { e.getAnimations().forEach(a => a.cancel()); e.remove(); }
  if (preview && Date.now() > nextSample) { nextSample = Date.now() + 500; fly(document.createTextNode(['🎮', '💜', '😂', '🔥', '🐸', '👏'][Math.floor(Math.random() * 6)])); }
}

// ---------- reading aloud ----------
// Whoever asks first plays a line. Until OBS says whether this source is on stream, it lets others go ahead.
let air = null, sound, feed, speaking = '', silence = () => {};
addEventListener('obsSourceActiveChanged', e => { air = e.detail?.active !== false; });
function speech() {
  const now = state.live.speech.now, o = settings().speech, mine = !!settings().own[id];
  if (!params.has('preview')) {
    const line = mine && now?.obs ? now.id : '';
    if (line !== speaking) { silence(); speaking = line; if (line) speakLine(line); }
    const { on, place, volume } = state.settings.speech;
    if (mine && on && place === 'obs') listen();
    else if (sound?.context.state === 'running' && !line) sound.context.suspend();
    if (sound) sound.gain.value = volume / 100;
  }
  const it = !mine || o.layout === 'hidden' ? null : now && now.kind !== 'asked' ? now : preview ? { id:'s', source:'Twitch', author:'alan_92', kind:'chat', text:'¿Cuándo jugamos de nuevo?' } : null;
  present(it ? it.id + o.layout + o.text : null, box => {
    const head = element('header');
    if (it.source) head.append(icon(it.source));
    if (it.author) head.append(element('bdi', it.author, 'name'));
    const waves = element('span', '', 'waves');
    waves.append(element('i'), element('i'), element('i'));
    head.append(waves);
    box.append(head);
    // The hidden chat includes what is being read.
    if (o.text && !(state.live.chatHidden && !preview)) line(box, it.text, 'said');
  }, 'speech-' + o.layout);
}
// OBS stops listening to a source that goes quiet, and then loses the start of the next line while it wakes up.
// This is far too low to be heard (-66 dB, and not even a tone), but it isn't silence.
function listen() {
  if (!sound) {
    const c = new AudioContext({ sampleRate:24000 }), awake = new ConstantSourceNode(c, { offset:.0005 });
    sound = c.createGain();
    sound.connect(c.destination);
    awake.connect(c.destination);
    awake.start();
    feed = c.audioWorklet.addModule('/voice-feed.js').then(() => {
      const node = new AudioWorkletNode(c, 'voice-feed', { numberOfInputs:0, outputChannelCount:[1] });
      node.connect(sound);
      return node.port;
    });
  }
  if (sound.context.state === 'suspended') sound.context.resume();
  return feed;
}
async function speakLine(key) {
  if (air === false) return;
  if (air === null) await new Promise(r => setTimeout(r, 300));
  if (speaking !== key) return;
  const tell = what => fetch('/api/speech', { method:'POST', headers:{ 'Content-Type':'application/json' }, body:JSON.stringify({ do:what, id:key }) }).then(r => r.json()).catch(() => ({}));
  if (!(await tell('start')).play) return;
  const stop = new AbortController();
  let port, over = false, ended = () => {};
  silence = () => { over = true; stop.abort(); port?.postMessage('stop'); ended(); silence = () => {}; };
  if (speaking !== key) silence();
  try {
    port = await listen();
    sound.gain.value = state.settings.speech.volume / 100;
    const reader = (await fetch('/api/speech/' + key, { signal:stop.signal })).body.getReader();
    let left = new Uint8Array();
    for (;;) {
      const { done, value } = await reader.read();
      if (over || done) break;
      // A piece can end in the middle of a sample.
      const all = new Uint8Array(left.length + value.length);
      all.set(left);
      all.set(value, left.length);
      const n = all.length >> 1, view = new DataView(all.buffer), samples = new Float32Array(n);
      left = all.slice(n * 2);
      for (let i = 0; i < n; i++) samples[i] = view.getInt16(i * 2, true) / 32768;
      if (n) port.postMessage(samples, [samples.buffer]);
    }
    if (!over) await new Promise(r => { ended = r; port.onmessage = r; port.postMessage('end'); });
  } catch { /* Cut short, or this page can't make sound. */ }
  tell('played');
}

const draw = { chat:() => {}, speech, featured, screen, poll, song, topic, timer, title, uptime, clock:timeOfDay, counter, credits, alert, goal, latest, viewers, links, camera, emotes }[kind] || (() => {});

// ---------- appearance ----------
const names = ['panel', 'text', 'muted', 'accent', 'track', 'fill', 'twitch', 'kick', 'youtube'];
const looks = ['studio', 'daylight', 'pixel', 'print', 'trackside', 'bubble', 'blueprint', 'marquee', 'ticket'];
let lastStyle;
// Fonts put their letters at different heights inside the same line. Measured here, so the style can level them:
// how far the middle of a capital is below the middle of its line, and how tall a capital is, both per em.
const ruler = document.createElement('canvas').getContext('2d');
function measure(font, weight = 600) {
  ruler.font = weight + ' 200px ' + font;
  const m = ruler.measureText('H'), cap = m.actualBoundingBoxAscent / 200;
  return { cap:cap.toFixed(3), low:((m.fontBoundingBoxAscent - m.fontBoundingBoxDescent) / 400 - cap / 2).toFixed(3) };
}
function level(root) {
  const now = getComputedStyle(root);
  for (const [id, font, weight] of [['l', '--label', 600], ['f', '--font', 500]]) {
    const { cap, low } = measure(now.getPropertyValue(font), weight);
    root.style.setProperty('--cap-' + id, cap);
    root.style.setProperty('--low-' + id, low);
  }
}
const sheet = document.head.appendChild(element('style'));
// Its look, then what somebody chose for this one, then for each piece of it, then their own CSS.
function style() {
  const chosen = { ...settings().own[id] }, root = document.documentElement;
  if (kind === 'song' && settings().song.tint && tint) chosen.accent = tint;
  const look = [params.get('look'), chosen.look].find(l => looks.includes(l)) || 'studio';
  const key = JSON.stringify([look, chosen]);
  if (key === lastStyle) return;
  lastStyle = key;
  root.removeAttribute('style');
  root.dataset.look = look;
  root.dataset.frame = chosen.border != null ? 'own' : chosen.frame || '';
  const now = getComputedStyle(root), set = (k, v) => root.style.setProperty(k, v);
  const base = Object.fromEntries(names.map(n => [n, now.getPropertyValue('--' + n).trim()]));
  const colors = tokens(base, chosen);
  for (const [name, value] of Object.entries(colors)) set('--' + name, value);
  // Words on a block of the accent colour take the panel's colour, never see-through.
  const back = parse(colors.panel || base.panel);
  set('--on', css([back[0], back[1], back[2], 1]));
  for (const [name, value] of Object.entries(effects(chosen, { panel:colors.panel || base.panel, text:colors.text || base.text }))) set(name, value);
  if (chosen.radius != null) set('--radius', chosen.radius + 'px');
  if (chosen.font) { const [text, head] = stacks(chosen.font); set('--font', text); set('--label', head); }
  for (const [name, on] of [['pad', chosen.pad != null], ['tilt', chosen.tilt]]) root.toggleAttribute('data-' + name, !!on);
  root.dataset.motion = chosen.motion || '';
  root.dataset.idle = chosen.idle || '';
  root.dataset.side = chosen.align || 'left';
  root.style.zoom = (chosen.scale || 100) / 100;
  set('--side', { left:'flex-start', center:'center', right:'flex-end' }[chosen.align]);
  const finish = () => {
    level(root);
    sheet.textContent = partRules(kind, chosen.parts, (font, weight) => measure(stacks(font)[1], weight || 600)) + '\n' + (chosen.css || '');
  };
  finish();
  // Fonts that come with the program arrive a moment later, and sit differently than the one shown until then.
  const used = [now.getPropertyValue('--font'), now.getPropertyValue('--label'), ...Object.values(chosen.parts || {}).filter(p => p.font).map(p => stacks(p.font)[1])];
  Promise.all(used.flatMap(f => [500, 700].map(w => document.fonts.load(w + ' 20px ' + f)))).then(all => { if (all.flat().length && lastStyle === key) finish(); }).catch(() => {});
}

let chatLook;
function apply(what) {
  const o = settings();
  // A copy that was deleted leaves its OBS source empty.
  document.body.hidden = !o.own[id];
  style();
  if (kind === 'chat') {
    const look = JSON.stringify([o.chat, lang(), state.settings.chat.ignore, state.live.chatHidden, state.live.chatSince]);
    if (what === 'hello' || look !== chatLook) { chatLook = look; redrawChat(); }
  } else draw();
}
const state = connect({
  // The Live page only talks about alerts when a source shows them.
  query:!preview && ['alert', 'speech'].includes(kind) ? '?show=' + kind : '',
  change(what, s, detail) {
    if (what === 'hello' || what === 'live') {
      const examples = params.has('preview') || !!s.live.samples;
      if (begun && examples !== preview) return location.reload();
      begun = true;
      preview = examples;
      document.body.classList.toggle('preview', preview);
    }
    if (what === 'hello') { online = true; for (const [source, sets] of Object.entries(s.emotes)) maps[source] = catalog(sets); }
    if (what === 'emotes') { maps[detail.source] = catalog(detail.sets); if (kind === 'chat') redrawChat(); return; }
    if (what === 'pictures') {
      const mine = m => s.pictures[m.source + '/' + m.userId];
      for (const m of s.items) if (mine(m)) m.picture = mine(m);
      for (const r of rows.values()) if (mine(r.m)) { r.m.picture = mine(r.m); r.row?.querySelector('.photo')?.replaceWith(photo(r.m)); }
      return;
    }
    apply(what);
  },
  item(m, s) {
    const at = s.items.findIndex(i => i.key === m.key);
    if (at < 0) s.items.push(m); else s.items[at] = m;
    if (s.items.length > 100) s.items.shift();
    if (!preview) { receive(m); if (kind === 'emotes') flyFrom(m); }
  },
  remove(keys, why, s) {
    for (const m of s.items) if (keys.includes(m.key)) m.removed = why;
    for (const key of keys) drop(key);
    if (card && keys.some(k => cardKey?.startsWith(k + '/'))) { card.remove(); card = null; cardKey = undefined; removing = true; }
  },
  link(up) {
    online = up;
    // Nobody can take a pinned message down while the program is closed, so it goes by itself.
    if (!up && kind === 'featured') setTimeout(() => { if (!online && card) { card.remove(); card = null; cardKey = undefined; } }, 5000);
  }
});
if (kind !== 'chat' && kind !== 'featured') setInterval(() => { if (state.settings) draw(); }, 250);
