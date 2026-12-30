// Streamer.bot supplies channel aliases as well as the global sets.
const hosts = new Set(['cdn.7tv.app', 'cdn.betterttv.net', 'cdn.frankerfacez.com',
  'static-cdn.jtvnw.net', 'yt3.ggpht.com', 'yt3.googleusercontent.com',
  'fonts.gstatic.com', 'files.kick.com', 'images.kick.com']);

export function imageURL(value) {
  if (typeof value !== 'string') return;
  try {
    const url = new URL(value);
    if (url.protocol === 'https:' && hosts.has(url.host) && !url.username && !url.password) return url.href;
  } catch { /* Invalid image metadata leaves the original text intact. */ }
}

function entry(e) {
  const url = imageURL(e?.imageUrl ?? e?.ImageUrl);
  const name = e?.name ?? e?.Name;
  if (url && typeof name === 'string' && name) {
    return { name, url, zero: !!(e.zeroWidth ?? e.ZeroWidth), type: e.type ?? e.Type ?? '' };
  }
}

export function catalog(sets = {}) {
  const map = new Map();
  // Native subscription emotes are only valid when the event specifies them.
  for (const group of ['ffzEmotes', 'bttvEmotes', 'sevenTvEmotes', 'userEmotes']) {
    for (const raw of sets[group] || []) {
      const e = entry(raw);
      if (!e || (group === 'userEmotes' && !['youtube','twitch_globals'].includes(e.type))) continue;
      if (map.get(e.name)?.type.endsWith('Channel') && e.type.endsWith('Global')) continue;
      map.set(e.name, e);
    }
  }
  return map;
}

export function parts(text, emotes, map, source) {
  const result = [];
  function tokens(str) {
    for (const token of str.match(/\s+|\S+/gu) || []) {
      const emote = map?.get(token);
      result.push(emote || token);
    }
  }
  const spans = [];
  for (const raw of emotes || []) {
    const e = entry(raw);
    if (!e) continue;
    const index = raw.startIndex ?? raw.StartIndex ?? raw.start;
    const end = raw.endIndex ?? raw.EndIndex ?? raw.end;
    if (!Number.isInteger(index) || index < 0) continue;
    // Streamer.bot versions differ on UTF-16 vs code point offsets.
    let start = index;
    if (!text.startsWith(e.name, start)) start = [...text].slice(0,index).join('').length;
    let length = e.name.length;
    if (!text.startsWith(e.name, start)) {
      if (!Number.isInteger(end) || !/^\[emote:\d+:[^\]]+\]$/.test(text.slice(index,end+1))) continue;
      start = index;
      length = end-index+1;
    }
    const alias = map?.get(e.name);
    spans.push({ start, length, emote: { ...e, zero: e.zero || !!(alias?.zero && alias.url === e.url) } });
  }
  if (source === 'Kick') {
    for (const match of text.matchAll(/\[emote:(\d+):([^\]]+)\]/g)) {
      spans.push({start:match.index, length:match[0].length, emote:{
        name:match[2], type:'Kick', url:'https://files.kick.com/emotes/' + match[1] + '/fullsize'
      }});
    }
  }
  let cursor = 0;
  for (const span of spans.sort((a,b) => a.start-b.start)) {
    if (span.start < cursor) continue;
    tokens(text.slice(cursor, span.start));
    result.push(span.emote);
    cursor = span.start + span.length;
  }
  tokens(text.slice(cursor));
  return result;
}

export function renderText(container, message, map) {
  const out = document.createDocumentFragment();
  let stack, spaces = '';
  for (const part of parts(message.text, message.emotes, map, message.source)) {
    if (typeof part === 'string') {
      if (!part.trim()) { spaces += part; continue; }
      out.append(spaces + part);
      spaces = '';
      stack = null;
      continue;
    }
    if (!stack || !part.zero) {
      stack = document.createElement('span');
      stack.className = 'emote';
      out.append(spaces, stack);
    }
    spaces = '';
    const img = document.createElement('img');
    img.alt = part.name;
    img.title = [part.name,part.type].filter(Boolean).join(' · ');
    img.referrerPolicy = 'no-referrer';
    img.onerror = () => {
      if (img.src.startsWith('https://cdn.7tv.app/') && /\.(gif|png|avif)$/i.test(img.src)) {
        img.src = part.url.replace(/\.(gif|png|avif)$/i, '.webp');
        return;
      }
      img.replaceWith(document.createTextNode(part.name));
    };
    img.src = part.url;
    stack.append(img);
  }
  out.append(spaces);
  container.replaceChildren(out);
}
