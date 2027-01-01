import { button, element, icon } from './ui.mjs';
import { catalog, imageURL, renderText } from './emotes.mjs';

const sources = m => [m.source, ...(m.also || [])];
const has = (list, m) => list?.some(name => name === (m.author || '').toLowerCase() || name === (m.login || '').toLowerCase());

// What asks for the streamer: mentions, questions and people writing for the first time.
export function wantsReply(m, names = []) {
  if (m.kind !== 'chat' || m.own || m.removed || m.done || m.vote || m.text.trimStart().startsWith('!')) return false;
  const text = m.text.toLowerCase();
  return !!(m.first || m.highlight || /[?¿]/.test(text) || names.some(n => n && text.includes(n)));
}

export function visible(m, o) {
  if (o.platform && !sources(m).includes(o.platform)) return false;
  if (o.hide?.length && sources(m).every(s => o.hide.includes(s))) return false;
  if (o.query && !((m.author || '') + ' ' + (m.text || '')).toLowerCase().includes(o.query)) return false;
  if (m.kind === 'event') return o.tab !== 'reply' && (o.tab === 'events' || o.events !== false);
  if (o.tab === 'events') return false;
  if (has(o.ignore, m) || (o.commands && m.text.trimStart().startsWith('!'))) return false;
  return o.tab !== 'reply' || wantsReply(m, o.names);
}

// Somebody's picture, or the first letter of their name while there is none.
export function photo(m) {
  const box = element('span', [...(m.author || '').replace(/^[^\p{L}\p{N}]+/u, '')][0]?.toUpperCase() || '?', 'photo'), url = imageURL(m.picture);
  box.setAttribute('aria-hidden', 'true');
  if (/^#[\da-f]{6}$/i.test(m.color)) box.style.setProperty('--user', m.color);
  if (url) {
    const img = element('img');
    img.alt = '';
    img.referrerPolicy = 'no-referrer';
    img.onload = () => box.replaceChildren(img);
    img.src = url;
  }
  return box;
}

export function fillRow(row, m, { map, label, overlay, photos }) {
  row.className = 'line' + (m.kind === 'event' ? ' event' : '');
  row.dataset.key = m.key;
  row.replaceChildren();
  if (!overlay) {
    const at = new Date(m.at || Date.now());
    row.append(element('time', at.toLocaleTimeString([], { hour:'2-digit', minute:'2-digit' })));
  }
  // On stream the icon, the badges and the name stay on one line, however long the name is.
  const who = overlay ? element('span', '', 'who') : row;
  if (overlay) row.append(who);
  for (const s of sources(m)) who.append(icon(s));
  if (photos) who.append(photo(m));
  if (m.test) who.append(element('span', 'Test', 'badge'));
  if (m.first && !overlay) row.append(element('span', label?.('first') || '1st', 'badge tone-ok'));
  for (const badge of (m.badges || []).slice(0, 6)) {
    const url = imageURL(badge.imageUrl ?? badge.ImageUrl);
    if (!url) continue;
    const img = element('img', '', 'chat-badge');
    img.src = url;
    img.title = img.alt = badge.name ?? badge.Name ?? '';
    img.referrerPolicy = 'no-referrer';
    img.onerror = () => img.remove();
    who.append(img);
  }
  const name = element('bdi', m.author || '…', 'name');
  if (/^#[\da-f]{6}$/i.test(m.color)) name.style.setProperty('--user', m.color);
  who.append(name);
  row.append(' ');
  if (m.kind === 'event') row.append(element('span', label?.('event', m) || '', 'what'), ' ');
  if (m.reply && !overlay) row.insertBefore(element('small', '↪ ' + m.reply.author + ': ' + m.reply.text, 'quote'), row.firstChild);
  const body = element('span', '', 'body');
  body.dir = 'auto';
  if (m.text) renderText(body, m, map);
  body.classList.toggle('only-emotes', !!body.childElementCount && ![...body.childNodes].some(n => n.nodeType === 3 && n.data.trim()));
  row.append(body);
  return row;
}

export function createFeed(feed, { limit = 400, changed = () => {}, label, menu } = {}) {
  const rows = new Map();
  const maps = {};
  let options = {}, paused = false, unseen = 0, open = null;
  // An open menu holds the list still, whatever comes in. Closing it goes back to how it was.
  let held = false;

  const notify = () => changed({
    empty:!feed.querySelector('.line:not([hidden])'), paused:paused && !(held && !unseen), unseen, items:[...rows.values()].map(r => r.m)
  });
  function paint({ row, m }) {
    row.hidden = !visible(m, options);
    row.classList.toggle('mention', !!(m.highlight || (options.highlight && (m.text || '').toLowerCase().includes(options.highlight))));
    row.classList.toggle('removed', !!m.removed);
    row.classList.toggle('done', !!m.done);
    row.classList.toggle('vote', !!m.vote);
    if (m.removed) row.dataset.why = label?.(m.removed) || m.removed;
  }
  function draw(item) {
    fillRow(item.row, item.m, { map:maps[item.m.source], label });
    if (menu) {
      const more = button('⋯', event => { event.stopPropagation(); toggle(item.m.key); }, 'more');
      more.setAttribute('aria-label', label?.('actions') || 'Actions');
      item.row.append(more);
      if (open === item.m.key) item.row.append(menu(item.m, () => toggle(item.m.key)));
    }
    paint(item);
  }
  function toggle(key) {
    const before = open;
    open = open === key ? null : key;
    if (open && !before) { held = !paused; paused = true; }
    for (const k of [before, open]) if (rows.has(k)) draw(rows.get(k));
    if (open) rows.get(open).row.scrollIntoView({ block:'nearest' });
    else release();
  }
  function release() {
    open = null;
    const back = held;
    held = false;
    if (back) pause(false);
  }
  function bottom() { if (!paused) feed.scrollTop = feed.scrollHeight; }
  function pause(value) {
    paused = value;
    if (!paused) unseen = 0;
    bottom();
    notify();
  }
  feed.addEventListener('scroll', () => {
    if (held) return;
    const away = feed.scrollHeight - feed.clientHeight - feed.scrollTop > 32;
    if (away !== paused) pause(away);
  });
  feed.addEventListener('load', bottom, true);
  // Opening a panel above makes the list shorter: stay at the newest message.
  new ResizeObserver(bottom).observe(feed);
  feed.addEventListener('click', event => {
    const row = event.target.closest('.line');
    if (menu && row && !event.target.closest('button,a,.row-menu') && !String(getSelection())) toggle(row.dataset.key);
  });

  function add(m, quiet) {
    const known = rows.get(m.key);
    if (known) { known.m = m; draw(known); if (!quiet) notify(); return; }
    const item = { m, row:element('article') };
    rows.set(m.key, item);
    draw(item);
    feed.append(item.row);
    if (rows.size > limit) {
      const [key, old] = rows.entries().next().value;
      old.row.remove();
      rows.delete(key);
      if (key === open) release();
    }
    if (quiet) return;
    if (paused && !item.row.hidden) unseen++;
    bottom();
    notify();
  }
  return {
    add,
    pause(value) {
      const key = open;
      if (!value) { open = null; held = false; }
      if (!value && rows.has(key)) draw(rows.get(key));
      pause(value);
    },
    reset(items) {
      open = null;
      held = false;
      rows.clear();
      feed.replaceChildren();
      for (const m of items) add(m, true);
      pause(false);
    },
    remove(keys, why) {
      for (const key of keys) {
        const item = rows.get(key);
        if (item) { item.m.removed = why; paint(item); }
      }
      notify();
    },
    done(key, done) {
      const item = rows.get(key);
      if (item) { item.m.done = done; draw(item); notify(); }
    },
    emotes(source, sets) {
      maps[source] = catalog(sets);
      for (const item of rows.values()) if (item.m.source === source && item.m.text) draw(item);
      bottom();
    },
    redraw() { for (const item of rows.values()) draw(item); bottom(); },
    filter(next) {
      // Asked again after every change of settings: the same answer must not move the list.
      if (JSON.stringify(next) === JSON.stringify(options)) return;
      options = next;
      for (const item of rows.values()) paint(item);
      if (held) notify(); else pause(false);
    }
  };
}
