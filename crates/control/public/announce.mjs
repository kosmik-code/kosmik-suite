// The Discord announcement: what it says, and how it will look there.
import { post, save } from './client.mjs';
import { language, t, why } from './i18n.mjs';
import { platforms } from './publish.mjs';
import { button, byId, element, toast } from './ui.mjs';

const times = (content, now = Date.now()) => content.replace(/<t:(\d+):\w>/g, (_, s) => new Date(Number(s) * 1000 || now).toLocaleString([], { dateStyle:'long', timeStyle:'short' }));
// The little of Discord's formatting these messages use: [kind, text, address] pieces of one line.
export function pieces(line) {
  const out = [], put = (kind, text, url) => { if (text) out.push(url ? [kind, text, url] : [kind, text]); };
  const clean = s => s.replace(/\\([^a-z\d\s])/gi, '$1');
  const inner = String.raw`((?:\\.|[^\\])+?)`;
  const rule = new RegExp([String.raw`\[((?:\\.|[^\\\]])+)\]\((https:\/\/[^)\s]+)\)`, String.raw`\*\*${inner}\*\*`, String.raw`\*${inner}\*`, String.raw`<a?:(\w+):\d+>`].join('|'), 'g');
  let at = 0;
  for (const m of line.matchAll(rule)) {
    if (m.index && line[m.index - 1] === '\\') continue;
    put('', clean(line.slice(at, m.index)));
    const bold = m[3]?.match(/^\[((?:\\.|[^\\\]])+)\]\((https:\/\/[^)\s]+)\)$/);
    if (m[2]) put('link', clean(m[1]), m[2]); else if (bold) put('link', clean(bold[1]), bold[2]); else if (m[3]) put('bold', clean(m[3])); else if (m[4]) put('italic', clean(m[4])); else put('', ':' + m[5] + ':');
    at = m.index + m[0].length;
  }
  put('', clean(line.slice(at)));
  return out;
}
function write(content) {
  const box = element('div', '', 'dc-text');
  for (const raw of times(content).split('\n')) {
    const head = raw.match(/^(#{1,3}|-#) /)?.[1], line = element('div', '', head === '-#' ? 'dc-small' : head ? 'dc-h' + head.length : '');
    for (const [kind, text] of pieces(head ? raw.slice(head.length + 1) : raw)) line.append(kind ? element({ bold:'b', italic:'i', link:'span' }[kind], text, kind === 'link' ? 'dc-link' : '') : text);
    box.append(line);
  }
  return box;
}
function draw(c, shot) {
  if (c.type === 10) return write(c.content);
  if (c.type === 14) return element('hr');
  if (c.type === 12) {
    const box = element('div', '', 'dc-shot');
    box.append(shot || element('span', t('dc.shot')));
    return box;
  }
  const box = element('div', '', c.type === 17 ? 'dc-card' : 'dc-row');
  if (c.type === 17) {
    box.style.borderColor = '#' + c.accent_color.toString(16).padStart(6, '0');
    box.append(...c.components.map(x => draw(x, shot)));
    return box;
  }
  const words = element('div', '', 'grow');
  words.append(...c.components.map(x => draw(x, shot)));
  box.append(words);
  if (c.accessory.type === 2) box.append(element('span', c.accessory.label + ' ↗', 'dc-button'));
  else {
    const img = element('img', '', 'dc-thumb');
    img.alt = '';
    img.referrerPolicy = 'no-referrer';
    img.onerror = () => img.remove();
    img.src = c.accessory.media.url;
    box.append(img);
  }
  return box;
}

export function mountAnnounce(state) {
  const root = byId('discord');
  let painters = [], open = false, drawing, shown = '', seen = '', shot = null, view;
  const cfg = () => state.settings.announce, live = () => state.live.announce;
  const at = path => path.split('.').reduce((v, k) => v?.[k], cfg());
  async function put(path, value) {
    const r = await save({ announce:path.split('.').reduceRight((v, k) => ({ [k]:v }), value) });
    if (r.error) toast(why(r.error), 'bad');
  }
  async function act(body, done) {
    const r = await post('announce', body);
    if (r.error) toast(t('failed.action', { why:why(r.error) }), 'bad');
    else if (done) toast(done);
    return !r.error;
  }
  const set = (input, value, prop = 'value') => { if (input !== document.activeElement && input[prop] !== value) input[prop] = value; };
  const paint = () => { if (state.settings) for (const p of painters) p(); };

  // ---------- the preview: the very message that would be sent ----------
  async function look() {
    if (!open || !state.settings) return;
    const message = await post('announce', undefined, 'GET');
    if (message.error || !view) return;
    const key = JSON.stringify(message) + language() + !!shot;
    if (key === shown) return;
    shown = key;
    view.replaceChildren(...message.components.map(c => draw(c, shot)));
  }
  const later = () => { clearTimeout(drawing); drawing = setTimeout(look, 250); };
  function photo() {
    const img = new Image();
    img.onload = () => { img.alt = t('dc.shot'); shot = img; shown = ''; later(); };
    img.src = '/api/announce/shot?' + Date.now();
  }

  // ---------- fields ----------
  function labelled(text, input, hint) {
    const row = element('label');
    row.append(element('span', text), input);
    if (hint) row.append(element('small', hint, 'hint'));
    return row;
  }
  function choice(label, path, options, hint) {
    const s = element('select');
    for (const [v, name] of options) s.add(new Option(name, v));
    s.onchange = () => put(path, s.value);
    painters.push(() => set(s, at(path) || options[0][0]));
    return labelled(label, s, hint);
  }
  function number(label, path, min, max, hint) {
    const i = element('input');
    Object.assign(i, { type:'number', min, max });
    i.onchange = () => { const n = i.value === '' ? at(path) : Math.min(max, Math.max(min, Math.round(Number(i.value)))); i.value = n; if (n !== at(path)) put(path, n); };
    painters.push(() => set(i, String(at(path))));
    return labelled(label, i, hint);
  }
  function text(label, path, max, placeholder, hint) {
    const i = element('input');
    Object.assign(i, { maxLength:max, autocomplete:'off' });
    i.onchange = () => put(path, i.value.trim());
    painters.push(() => { i.placeholder = typeof placeholder === 'function' ? placeholder() : placeholder || ''; set(i, at(path)); });
    return labelled(label, i, hint);
  }
  function check(label, path, hint) {
    const box = element('div'), row = element('label', '', 'check'), i = element('input');
    i.type = 'checkbox';
    i.onchange = () => put(path, i.checked);
    painters.push(() => set(i, at(path), 'checked'));
    row.append(i, element('span', label));
    box.append(row);
    if (hint) box.append(element('small', hint, 'hint'));
    return box;
  }
  function card(title, about, ...inside) {
    const box = element('section', '', 'card');
    box.append(element('h2', title));
    if (about) box.append(element('p', about, 'hint'));
    box.append(...inside);
    return box;
  }
  const form = (...inside) => { const f = element('div', '', 'form'); f.append(...inside); return f; };

  // ---------- the page ----------
  function connect() {
    const steps = element('ol');
    for (const n of [1, 2, 3]) steps.append(element('li', t('dc.step' + n)));
    const ask = element('form', '', 'row'), i = element('input'), go = element('button', t('dc.connect'), 'primary');
    // Whoever has this address can write in the channel, so it is never shown again.
    Object.assign(i, { type:'password', autocomplete:'off', spellcheck:false, placeholder:'https://discord.com/api/webhooks/…' });
    i.setAttribute('aria-label', t('dc.hook'));
    i.className = 'grow';
    ask.append(i, go);
    ask.onsubmit = async e => {
      e.preventDefault();
      go.disabled = true;
      if (await act({ do:'hook', url:i.value }, t('dc.connected.ok'))) {
        i.value = '';
        if (!cfg().lang) put('lang', language());
      }
      go.disabled = false;
    };
    const fresh = element('div', '', 'dc-connect'), known = element('div', '', 'row wrap'), name = element('b');
    fresh.append(steps, ask, element('p', t('dc.hook.hint'), 'hint'));
    known.append(name, button(t('dc.forget'), () => act({ do:'forget' }), 'link'));
    painters.push(() => {
      const hook = live().hook;
      fresh.hidden = hook != null;
      known.hidden = hook == null;
      name.textContent = hook ? t('dc.connected', { name:hook }) : t('dc.connected.as');
    });
    return [fresh, known];
  }
  function main() {
    const power = button('', () => put('on', !cfg().on)), test = button('', () => live().test ? act({ do:'untest' }, t('dc.test.gone')) : act({ do:'test' }, t('dc.test.done'))),
      now = button('', () => act({ do:'now' }, t(live().posted ? 'dc.updated' : 'dc.posted'))), skip = button(t('dc.skip'), () => act({ do:'skip' }));
    const row = element('div', '', 'row wrap'), status = element('p', '', 'say-state'), trouble = element('p', '', 'hint tone-warn'), private_ = element('p', t('dc.private'), 'hint tone-warn');
    row.append(power, now, skip, test);
    painters.push(() => {
      const l = live(), on = cfg().on, air = state.live.startedAt;
      row.hidden = status.hidden = l.hook == null;
      power.textContent = t(on ? 'dc.off' : 'dc.on');
      power.classList.toggle('primary', !on);
      test.textContent = t(l.test ? 'dc.untest' : 'dc.test');
      now.textContent = t(l.posted ? 'dc.update' : 'dc.now');
      now.hidden = !air;
      skip.hidden = !l.due;
      status.textContent = t(l.posted ? 'dc.st.on' : l.due ? 'dc.st.soon' : !on ? 'dc.st.off' : air ? 'dc.st.none' : 'dc.st.ready');
      trouble.hidden = !l.error;
      trouble.textContent = l.error ? t('dc.trouble', { why:why(l.error) }) : '';
      const mine = state.broadcasts.find(b => b.id === state.live.broadcast);
      private_.hidden = !mine?.privacy || mine.privacy.toLowerCase() === 'public';
    });
    return card(t('dc.title'), t('dc.about'), ...connect(), row, status, trouble, private_);
  }
  function words() {
    const usual = () => t(cfg().lang === 'es' ? 'dc.text.es' : 'dc.text.en'), role = text(t('dc.role'), 'role', 25, '123456789012345678', t('dc.role.hint'));
    painters.push(() => { role.hidden = cfg().mention !== 'role'; });
    return card(t('dc.says'), '', form(text(t('dc.text'), 'text', 300, usual, t('dc.text.hint')), text(t('dc.line'), 'line', 300, t('dc.line.example')),
      choice(t('dc.lang'), 'lang', [['en', 'English'], ['es', 'Español']]), choice(t('dc.mention'), 'mention', ['none', 'here', 'everyone', 'role'].map(m => [m, t('dc.mention.' + m)]), t('dc.mention.hint')), role));
  }
  function looks() {
    const color = element('input'), auto = button(t('style.auto'), () => put('color', ''), 'link'), line = element('div', '', 'row'), from = element('div', '', 'checks');
    color.type = 'color';
    color.setAttribute('aria-label', t('dc.color'));
    color.onchange = () => put('color', color.value);
    painters.push(() => { set(color, cfg().color || '#9146ff'); auto.hidden = !cfg().color; });
    line.append(color, auto);
    for (const p of platforms) from.append(check(p, 'platforms.' + p));
    const more = element('details'), marks = form(...platforms.map(p => text(p, 'emoji.' + p, 80, { Twitch:'🟣', Kick:'🟢', YouTube:'🔴' }[p])));
    more.append(element('summary', t('dc.emoji')), element('p', t('dc.emoji.hint'), 'hint'), marks);
    return card(t('dc.look'), '', from, form(check(t('dc.picture'), 'picture', t('dc.picture.hint')), check(t('dc.viewers'), 'viewers')), form(labelled(t('dc.color'), line)), more);
  }
  function when() {
    const clip = check(t('dc.clip'), 'clip', t('dc.clip.hint')), lacks = element('p', t('dc.clip.old'), 'hint tone-warn');
    painters.push(() => {
      clip.hidden = cfg().end === 'delete';
      lacks.hidden = clip.hidden || !cfg().clip || state.bot.action !== 'ready' || state.bot.actionVersion >= 4;
    });
    return card(t('dc.when'), '', form(number(t('dc.delay'), 'delay', 0, 30, t('dc.delay.hint')), number(t('dc.every'), 'every', 1, 60, t('dc.every.hint')), choice(t('dc.end'), 'end', ['edit', 'delete'].map(e => [e, t('dc.end.' + e)])), clip), lacks);
  }
  function build() {
    painters = [];
    shown = '';
    const left = element('div', '', 'dc-left'), right = element('div', '', 'dc-right');
    view = element('div', '', 'dc-message');
    right.append(element('h2', t('dc.preview')), view, element('p', t('dc.preview.hint'), 'hint'));
    left.append(main(), words(), looks(), when());
    root.replaceChildren(left, right);
    paint();
    later();
  }
  return {
    words:build,
    change(what) {
      paint();
      if (!state.settings) return;
      // Only what the message is made of: chat and votes don't draw it again.
      const now = JSON.stringify([cfg(), state.live.info, state.live.platforms, state.live.broadcast, state.live.startedAt]);
      if (now !== seen || what === 'hello') { seen = now; later(); }
    },
    shown(name) { open = name === 'discord'; if (open) { later(); photo(); } }
  };
}
