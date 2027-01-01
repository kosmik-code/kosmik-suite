import { post, save } from './client.mjs';
import { contrast, parse } from './color.mjs';
import { designOf, fonts, inverse, keeps, kindOf, parts, saved, stacks, typeOf, viewOf, wear } from './design.mjs';
import { t, why } from './i18n.mjs';
import { mountObs } from './obs.mjs';
import { platforms } from './publish.mjs';
import { play, sounds } from './sound.mjs';
import { button, byId, copy, element, toast } from './ui.mjs';

const groups = [['chat', ['chat', 'speech', 'featured', 'poll', 'emotes']], ['support', ['alert', 'goal', 'latest']], ['music', ['song']],
  ['stream', ['topic', 'counter', 'timer', 'title', 'uptime', 'clock', 'viewers', 'links']], ['screens', ['screen', 'credits', 'camera']]];
const kinds = groups.flatMap(g => g[1]);
const songs = { card:[540, 152], compact:[440, 104], cover:[320, 440] };
const sizes = { chat:[600, 900], featured:[900, 320], poll:[640, 560], topic:[800, 180], counter:[540, 150], timer:[420, 160], title:[840, 170], uptime:[440, 100], screen:[1280, 600], credits:[720, 900], alert:[800, 240], emotes:[900, 700], speech:[640, 220] };
// The ones with words of their own. The rest only show names, numbers or what you typed.
const spoken = ['chat', 'featured', 'poll', 'alert', 'goal', 'latest', 'topic', 'timer', 'uptime', 'clock', 'screen', 'credits'];
const cameras = { wide:[640, 376], classic:[560, 431], square:[440, 444], tall:[370, 640], round:[440, 444] };
// Layouts that need another size than the usual one.
const special = {
  song:o => songs[o.song.layout],
  chat:o => o.chat.style === 'rows' && [420, 900],
  featured:o => o.featured.layout === 'bar' && [1280, 190],
  poll:o => o.poll.layout === 'wide' && [1000, 310],
  counter:o => { const n = o.counters.filter(c => c.show).length || 2; return o.counter.layout === 'column' ? [340, 50 + 72 * n] : o.counter.layout === 'versus' && n === 2 && [480, 190]; },
  screen:o => o.screen.layout === 'split' && [1280, 420],
  credits:o => o.credits.layout === 'pages' && [720, 660],
  goal:o => [540, 60 + 68 * Math.max(1, ['follow', 'sub', 'custom'].filter(g => o.goal[g].show).length)],
  latest:o => o.latest.layout === 'turns' ? [440, 110] : [80 + 320 * Math.max(1, ['follow', 'sub', 'support', 'raid'].filter(l => o.latest[l]).length), 110],
  viewers:o => [o.viewers.each ? 560 : 260, 90],
  links:o => [560, o.links.layout === 'turns' ? 100 : 56 + 46 * (o.links.list.filter(l => l.text).length || 3)],
  clock:o => [{ alone:460, beside:900, turns:600 }[o.clock.layout], 122 + (o.clock.label ? 36 : 0) + (o.clock.date ? 36 : 0)],
  camera:o => cameras[o.camera.shape],
  speech:o => o.speech.layout === 'bar' && [1100, 110]
};
const looks = [['studio', 'Studio', '#131319', '#ecebf2', '#f3b562', 'Bahnschrift'], ['daylight', 'Daylight', '#fafafc', '#1c1a24', '#95540a', 'Bahnschrift'], ['pixel', 'Pixel', '#24223f', '#f3e9d2', '#ffcf8b', 'Consolas'],
  ['print', 'Print', '#eef0eb', '#15181b', '#b8281c', 'Georgia'], ['trackside', 'Trackside', '#101e22', '#f2f7f5', '#d5ee50', 'Bahnschrift'],
  ['bubble', 'Bubble', '#fff0d9', '#301832', '#9a2346', '"Trebuchet MS"'], ['blueprint', 'Blueprint', '#092849', '#ecf8ff', '#75e6ff', 'Consolas'],
  ['marquee', 'Marquee', '#302012', '#fff4d7', '#ffc65d', 'Constantia'], ['ticket', 'Ticket', '#dff4e8', '#102f2d', '#005f57', 'Bahnschrift']];

// Settings live in the program, so an OBS source keeps its address and changes the moment something is edited.
export function mountOverlays(state) {
  const root = byId('overlays');
  // `current` is what is being edited: a kind like "chat", or a copy of it like "chat-k3x9".
  let current = 'chat', kind = 'chat', screen = 'brb', only = '', actual = false, open = false, painters = [], loadPreview = () => {}, fit = () => {};
  let page = null, part = '', theme = '', pending = '', installed = null, structure = '';
  try { const k = localStorage.getItem('kosmik.overlay'); if (kinds.includes(kindOf(k || ''))) { current = k; kind = kindOf(k); } } catch { /* Start at the first one. */ }

  const all = () => state.settings.overlays;
  const copies = () => Object.entries(all().copies).sort((a, b) => a[1].name.localeCompare(b[1].name)).map(([id]) => id);
  const everyone = () => [...kinds, ...copies()];
  const nameOf = id => all().copies[id]?.name || t('ov.' + kindOf(id));
  const mine = key => 'own.' + current + (key ? '.' + key : '');
  // Options of a copy are kept with the copy, except the few there is only one of.
  function real(path) {
    const [k, ...rest] = path.split('.');
    const its = current !== kind && k === kind && keeps[kind]?.includes(rest[0]) && !(kind === 'goal' && rest[1] !== 'show');
    return its ? 'copies.' + current + '.set.' + rest.join('.') : path;
  }
  const at = path => real(path).split('.').reduce((v, k) => v?.[k], all());

  // ---------- changes, and taking them back ----------
  const done = [], undone = [];
  let marks = () => {};
  async function change(patch, key = '') {
    const last = done.at(-1);
    // Dragging a slider is one change, not fifty.
    if (key && last?.key === key && Date.now() - last.at < 1500) Object.assign(last, { redo:patch, at:Date.now() });
    else { done.push({ key, undo:inverse(all(), patch), redo:patch, at:Date.now() }); if (done.length > 100) done.shift(); }
    undone.length = 0;
    marks();
    const r = await save({ overlays:patch });
    if (r.error) toast(why(r.error), 'bad');
    return r;
  }
  async function step(from, to, way) {
    // A field being edited would keep showing the old value.
    if (root.contains(document.activeElement) && document.activeElement.tagName !== 'BUTTON') document.activeElement.blur();
    const c = from.pop();
    if (!c) return;
    c.at = 0;
    to.push(c);
    marks();
    const r = await save({ overlays:c[way] });
    if (r.error) toast(why(r.error), 'bad');
  }
  const undo = () => step(done, undone, 'undo'), redo = () => step(undone, done, 'redo');
  function keys(e) {
    if (!open || !(e.ctrlKey || e.metaKey) || e.altKey || document.querySelector('dialog[open]')) return;
    const typing = e.target.matches?.('textarea, input:not([type=range]):not([type=color]):not([type=checkbox])');
    const k = e.key.toLowerCase();
    if (typing || (k !== 'z' && k !== 'y')) return;
    e.preventDefault();
    if (k === 'y' || e.shiftKey) redo(); else undo();
  }
  document.addEventListener('keydown', keys);

  // One wait per setting: moving on to another field right away must not lose the first.
  const waits = new Map();
  function put(path, value, wait = 0) {
    const key = real(path);
    clearTimeout(waits.get(key));
    waits.set(key, setTimeout(() => {
      waits.delete(key);
      change(key.split('.').reduceRight((v, k) => ({ [k]:v }), value), key);
    }, wait));
  }
  const paint = () => { if (state.settings) for (const p of painters) p(); };

  // The source in OBS follows a new size.
  let sized = {}, resizing;
  function follow(size) {
    const key = current, to = size.join();
    if (!open) { sized = { key, from:to, to }; return; }
    if (sized.key !== key) { if (resizing) { clearTimeout(resizing); sized.send(); } sized = { key, from:to, to }; }
    if (to === sized.to) return;
    clearTimeout(resizing);
    sized.to = to;
    const it = sized;
    it.send = () => {
      resizing = 0;
      // One at a time, each from the size it had before: a change that failed doesn't break the next one.
      it.turn = (it.turn || Promise.resolve()).then(async () => {
        const { from, to } = it;
        if (from === to) return;
        const r = await post('obs', { do:'resize', key, from:from.split(',').map(Number), to:to.split(',').map(Number) });
        const [w, h] = to.split(',');
        if (!r.error) it.from = to;
        // With OBS closed there is nothing to say: "Add to OBS" shows the sizes that don't match.
        else if (r.error === 'control_offline' || r.error === 'obs_failed') toast(t('ov.resize.failed', { w, h }), 'bad');
        lookAtObs();
      });
    };
    resizing = setTimeout(it.send, 600);
  }
  // What was done to the source by hand in OBS.
  let inObs = null, asking = 0;
  async function lookAtObs() {
    if (!open || !state.settings) return;
    const turn = ++asking, key = current;
    const r = await post('obs', { do:'source', key, to:size(key) });
    if (turn !== asking || key !== current) return;
    inObs = r.own ? r : null;
    paint();
  }
  addEventListener('focus', () => { if (!resizing) lookAtObs(); });
  // Never over what is being typed or dragged.
  const set = (input, value, prop = 'value') => { if (input !== document.activeElement && !waits.size) input[prop] = value; };

  // In a copy, an option there is only one of says so.
  const shared = path => current !== kind && path.split('.')[0] === kind && real(path) === path ? t('copy.shared') : '';
  function labelled(text, input, hint) {
    const row = element('label');
    row.append(element('span', text), input);
    if (hint) row.append(element('small', hint, 'hint'));
    return row;
  }
  function select(options, change) {
    const s = element('select');
    for (const [value, text] of options) s.add(new Option(text, value));
    s.onchange = () => change(s.value);
    return s;
  }
  const choice = (label, path, options) => { const s = select(options, v => put(path, v)); painters.push(() => set(s, at(path))); return labelled(label, s, shared(path)); };
  function number(label, path, min, max, hint) {
    const i = element('input');
    i.type = 'number'; i.min = min; i.max = max;
    i.oninput = () => { if (i.value !== '') put(path, Number(i.value), 300); };
    // What stays in the field is what gets saved.
    i.onchange = () => {
      const n = i.value === '' ? at(path) : Math.min(max, Math.max(min, Math.round(Number(i.value))));
      if (String(n) === i.value) return;
      if (i.value !== '') { put(path, n); toast(t('ov.range', { min, max }), 'warn'); }
      i.value = n;
    };
    painters.push(() => set(i, at(path)));
    return labelled(label, i, [hint, shared(path)].filter(Boolean).join('. '));
  }
  function text(label, path, max, placeholder = '') {
    const i = element('input');
    i.maxLength = max; i.placeholder = placeholder;
    i.oninput = () => put(path, i.value, 300);
    painters.push(() => set(i, at(path)));
    return labelled(label, i, shared(path));
  }
  // Names with commas between them. Saved on leaving the field, so a half-written name hides nobody.
  function people(label, path, hint) {
    const i = element('input');
    i.placeholder = t('set.ignore.hint'); i.autocomplete = 'off'; i.spellcheck = false;
    i.onchange = () => put(path, i.value.split(',').map(s => s.trim()).filter(Boolean));
    painters.push(() => set(i, at(path).join(', ')));
    return labelled(label, i, [hint, shared(path)].filter(Boolean).join('. '));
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
  function segment(options, get, pick) {
    const box = element('div', '', 'seg');
    for (const [value, label] of options) box.append(Object.assign(button(label, () => { pick(value); paint(); }), { value }));
    painters.push(() => { for (const b of box.children) b.classList.toggle('active', b.value === get()); });
    return box;
  }

  function size(id) {
    const k = kindOf(id), own = all().own[id] || {}, view = viewOf(all(), id), usual = special[k]?.(view) || sizes[k];
    return [own.width || usual[0], own.height || usual[1]].map(n => Math.round(n * (own.scale || 100) / 100));
  }
  const groupsNow = () => groups.map(([g, list]) => [g, list.flatMap(k => [k, ...copies().filter(id => kindOf(id) === k)])]);
  const obs = mountObs({ groups:groupsNow, size, nameOf });

  // The same setting in every overlay that has it, in one change.
  const everywhere = (ids, of) => change({ own:Object.fromEntries(ids.map(id => [id, of(id)])) });
  const speaking = () => everyone().filter(id => spoken.includes(kindOf(id)));
  // Each overlay speaks its own language. The link is for changing them all in one go.
  function languageOf() {
    const same = button(t('ov.lang.all'), () => { const lang = at(mine('lang')); everywhere(speaking(), () => ({ lang })); }, 'link');
    painters.push(() => { same.hidden = speaking().every(k => all().own[k].lang === at(mine('lang'))); });
    return [choice(t('ov.lang'), mine('lang'), [['both', t('ov.lang.both')], ['es', 'Español'], ['en', 'English']]), same];
  }

  // ---------- a part of the panel that opens and closes ----------
  let shut = ['shape', 'motion', 'css'];
  try { shut = JSON.parse(localStorage.getItem('kosmik.shut')) || shut; } catch { /* As it comes. */ }
  function group(id, title, ...inside) {
    const box = element('details', '', 'group'), head = element('summary', title);
    box.open = !shut.includes(id);
    box.dataset.group = id;
    box.ontoggle = () => {
      if (box.open === !shut.includes(id)) return;
      shut = box.open ? shut.filter(x => x !== id) : [...shut, id];
      try { localStorage.setItem('kosmik.shut', JSON.stringify(shut)); } catch { /* This visit only. */ }
    };
    const body = element('div', '', 'group-body');
    body.append(...inside.flat().filter(Boolean));
    box.append(head, body);
    return box;
  }

  // ---------- one line: a name, a control and "Auto" to leave it to the look ----------
  const unset = v => v === '' || v == null;
  let lines = 0;
  function row(label, path, input, show, { empty = '', unit } = {}) {
    const box = element('div', '', 'set'), name = element('label', label), auto = button(t('style.auto'), () => put(path, empty));
    auto.title = t('style.auto.hint');
    input.id = 'set-' + ++lines;
    name.htmlFor = input.id;
    box.append(name, input, auto);
    painters.push(() => {
      const v = at(path);
      auto.hidden = unset(v);
      box.classList.toggle('auto', unset(v));
      if (unit != null) name.textContent = label + (unset(v) ? '' : ' ' + v + unit);
      show(v);
    });
    return box;
  }
  function color(label, path, fallback) {
    const i = element('input');
    i.type = 'color';
    i.oninput = () => put(path, i.value, 120);
    return row(label, path, i, v => set(i, v || fallback()));
  }
  function range(label, path, min, max, step, fallback, unit = '') {
    const i = element('input');
    Object.assign(i, { type:'range', min, max, step });
    i.oninput = () => put(path, Number(i.value), 120);
    return row(label, path, i, v => set(i, v ?? fallback), { empty:null, unit });
  }
  function pick(label, path, options, number) {
    const s = select([['', t('style.auto')], ...options], v => put(path, !number ? v : v === '' ? null : Number(v)));
    return row(label, path, s, v => set(s, String(v ?? '')));
  }
  function fontOf(label, path) {
    const s = element('select');
    s.onchange = () => put(path, s.value);
    let filled = null;
    return row(label, path, s, v => {
      const key = (installed?.length ?? -1) + '/' + (v || '');
      if (key !== filled) {
        filled = key;
        const own = element('optgroup'), pc = element('optgroup');
        own.label = t('font.ours');
        pc.label = t('font.pc');
        for (const f of fonts) { const o = new Option(f, f); o.style.fontFamily = stacks(f)[1]; own.append(o); }
        for (const f of installed || []) if (!fonts.includes(f)) pc.append(new Option(f, f));
        const known = !v || fonts.includes(v) || !installed || installed.includes(v);
        s.replaceChildren(new Option(t('style.auto'), ''), own, pc);
        if (v && ![...s.options].some(o => o.value === v)) s.add(new Option(known ? v : t('font.missing', { name:v }), v), 1);
      }
      set(s, v || '');
    });
  }

  // ---------- looks and themes ----------
  const lookNow = () => looks.find(l => l[0] === at(mine('look'))) || looks[0];
  const sameDesign = (a, b) => saved.every(k => (a[k] ?? '') === (b[k] ?? '')) && JSON.stringify(Object.entries(a.parts || {}).sort()) === JSON.stringify(Object.entries(b.parts || {}).sort());
  function tile(name, panel, ink, accent, font, act) {
    const b = button('', act, 'look'), i = element('i', 'Aa');
    // Property by property: a value never becomes more CSS than one colour or font.
    for (const [k, v] of [['--p', panel], ['--x', ink], ['--a', accent], ['--f', font]]) i.style.setProperty(k, v);
    b.append(i, element('span', name));
    return b;
  }
  function lookOf() {
    const swatches = element('div', '', 'looks');
    for (const [id, name, panel, ink, accent, font] of looks) {
      const b = tile(name, panel, ink, accent, font, () => put(mine('look'), id));
      painters.push(() => b.setAttribute('aria-pressed', String(at(mine('look')) === id)));
      swatches.append(b);
    }
    const same = button(t('ov.look.all'), () => { const look = at(mine('look')); everywhere(everyone(), () => ({ look })); }, 'link');
    painters.push(() => { same.hidden = everyone().every(k => all().own[k].look === at(mine('look'))); });
    return group('look', t('ov.look'), swatches, same);
  }
  const id = () => Math.random().toString(36).slice(2, 8).padEnd(6, '0');
  const free = (name, taken) => { for (let n = 1; ; n++) { const full = n === 1 ? name : name + ' ' + n; if (!taken.includes(full)) return full; } };
  function themesOf() {
    const list = Object.entries(all().themes).sort((a, b) => a[1].name.localeCompare(b[1].name)), tiles = element('div', '', 'looks');
    for (const [key, { name, design }] of list) {
      const look = looks.find(l => l[0] === design.look) || looks[0];
      const b = tile(name, design.panel || look[2], design.text || look[3], design.accent || look[4], design.font ? stacks(design.font)[1] : look[5], () => {
        theme = key;
        change({ own:{ [current]:wear(all().own[current], design) } });
        paint();
      });
      painters.push(() => b.setAttribute('aria-pressed', String(!!all().own[current] && sameDesign(all().own[current], design))));
      tiles.append(b);
    }
    const add = button(t('theme.save'), () => {
      const key = id();
      theme = key;
      change({ themes:{ [key]:{ name:free(t('theme.new'), list.map(x => x[1].name)), design:designOf(all().own[current]) } } });
    }, 'small');
    const file = element('input');
    Object.assign(file, { type:'file', accept:'.json,application/json', hidden:true });
    file.onchange = () => { const f = file.files[0]; file.value = ''; if (f) bring(f); };
    const buttons = element('div', '', 'row wrap');
    buttons.append(add, button(t('theme.import'), () => file.click(), 'small'), file);

    const more = element('div', '', 'theme-more'), name = element('input'), acts = element('div', '', 'row wrap');
    name.maxLength = 40;
    name.setAttribute('aria-label', t('theme.name'));
    name.onchange = () => { if (name.value.trim()) change({ themes:{ [theme]:{ name:name.value.trim() } } }); };
    const update = button(t('theme.update'), () => change({ themes:{ [theme]:{ design:wear(all().themes[theme].design, designOf(all().own[current])) } } }), 'small');
    acts.append(update, button(t('theme.all'), () => { const { design } = all().themes[theme]; everywhere(everyone(), k => wear(all().own[k], design)); }, 'small'),
      button(t('theme.export'), () => send(all().themes[theme]), 'small'), button(t('delete'), () => { change({ themes:{ [theme]:null } }); toast(t('undo.can', { name:name.value })); }, 'small'));
    more.append(name, acts);
    painters.push(() => {
      const it = all().themes[theme];
      more.hidden = !it;
      if (!it) return;
      set(name, it.name);
      update.hidden = sameDesign(all().own[current], it.design);
    });
    return group('themes', t('theme.title'), list.length ? tiles : element('p', t('theme.none'), 'hint'), more, buttons);
  }
  function send({ name, design }) {
    const url = URL.createObjectURL(new Blob([JSON.stringify({ app:'kosmik-overlay-theme', version:1, name, design }, null, 2) + '\n'], { type:'application/json' }));
    const a = element('a');
    Object.assign(a, { href:url, download:'kosmik-theme-' + (name.normalize('NFD').replace(/[^\w]+/g, '-').replace(/^-+|-+$/g, '').toLowerCase() || 'overlay') + '.json' });
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
  async function bring(file) {
    let doc = null;
    try { if (file.size < 200000) doc = JSON.parse((await file.text()).replace(/^\ufeff/, '')); } catch { /* Not a theme. */ }
    if (doc?.app !== 'kosmik-overlay-theme' || !doc.design || typeof doc.design !== 'object') return toast(t('theme.bad'), 'bad');
    const design = { ...doc.design };
    // CSS can hide or move anything, so somebody else's only comes in if you say so.
    if (typeof design.css === 'string' && design.css.trim()) {
      const answer = await askCss(design.css);
      if (answer === 'no') design.css = '';
      else if (answer !== 'yes') return;
    }
    const key = id();
    theme = key;
    const r = await change({ themes:{ [key]:{ name:free(String(doc.name || t('theme.new')).slice(0, 36), Object.values(all().themes).map(x => x.name)), design } } });
    if (r.error) return;
    const wanted = [design.font, ...Object.values(design.parts || {}).map(p => p?.font)].filter(Boolean);
    const gone = installed ? [...new Set(wanted)].filter(f => !fonts.includes(f) && !installed.includes(f)) : [];
    toast(gone.length ? t('theme.fonts', { names:gone.join(', ') }) : t('theme.in'), gone.length ? 'warn' : 'ok');
  }
  const askCss = text => new Promise(resolve => {
    const box = element('dialog', '', 'dialog obs'), shown = element('pre', text), buttons = element('div', '', 'row wrap');
    let answer = '';
    const end = v => () => { answer = v; box.close(); };
    buttons.append(button(t('theme.css.no'), end('no'), 'primary'), button(t('theme.css.yes'), end('yes')), button(t('cancel'), end('')));
    box.append(element('h2', t('theme.css')), element('p', t('theme.css.about'), 'hint'), shown, buttons);
    box.onclose = () => { box.remove(); resolve(answer); };
    document.body.append(box);
    box.showModal();
  });

  // ---------- the pieces of this overlay ----------
  const partName = p => t(p === 'title' ? 'part.titleOf' : 'part.' + p);
  function partsOf() {
    const list = Object.keys(parts[kind]);
    if (!list.length) return null;
    if (!list.includes(part)) part = list[0];
    const chips = element('div', '', 'chips'), base = 'parts.' + part + '.', type = typeOf(part);
    for (const p of list) {
      const b = button(partName(p), () => { part = p; build(false); root.querySelector('.chips [aria-pressed=true]')?.focus(); }, 'chip');
      b.setAttribute('aria-pressed', String(p === part));
      b.onpointerenter = () => hot(p);
      b.onpointerleave = () => hot('');
      painters.push(() => b.classList.toggle('changed', !!at(mine('parts.' + p))));
      chips.append(b);
    }
    const p = k => mine(base + k), warn = element('p', t('part.contrast'), 'hint tone-warn');
    warn.dataset.warn = 'contrast';
    warn.hidden = true;
    const inside = [check(t('part.hide'), p('hide'))];
    if (type !== 'bar') inside.push(range(t('part.size'), p('size'), 30, 300, 5, 100, '%'));
    inside.push(...(['badge', 'art', 'photo'].includes(part) ? [] : [color(t('part.color'), p('color'), () => ['label', 'icon', 'bar', 'event'].includes(part) ? at(mine('accent')) || lookNow()[4] : at(mine('text')) || lookNow()[3]), warn]));
    if (type === 'text') inside.push(fontOf(t('style.font'), p('font')), pick(t('part.weight'), p('weight'), [300, 400, 500, 600, 700, 800, 900].map(w => [String(w), t('weight.' + w)]), true),
      range(t('part.space'), p('space'), -3, 20, 1, 0, ' px'), pick(t('part.caps'), p('caps'), [['upper', t('caps.upper')], ['normal', t('caps.normal')]]), pick(t('part.italic'), p('italic'), [['yes', t('yes')], ['no', t('no')]]));
    const reset = button(t('part.reset'), () => change({ own:{ [current]:{ parts:{ [part]:null } } } }), 'link');
    painters.push(() => { reset.hidden = !at(mine('parts.' + part)); });
    return group('parts', t('part.title'), element('p', t('part.hint'), 'hint'), chips, inside, reset);
  }

  const layouts = (path, ...names) => choice(t('song.layout'), path, names.map(n => [n, t('layout.' + n)]));
  // Where else to find the channel: a kind, the text and a way to take it out again.
  function linkRows() {
    const box = element('div', '', 'link-rows'), more = button(t('links.add'), () => put('links.list', [...at('links.list'), { kind:'Discord', text:'' }]), 'small');
    const collect = () => [...box.children].map(r => ({ kind:r.children[0].value, text:r.children[1].value }));
    painters.push(() => {
      const list = at('links.list');
      if (box.childElementCount !== list.length || !box.childElementCount) box.replaceChildren(...list.map(() => {
        const row = element('div', '', 'row'), i = element('input');
        const kind = select(['Discord', 'Instagram', 'TikTok', 'X', 'Bluesky', 'YouTube', 'Twitch', 'Kick', 'Web', 'Text'].map(k => [k, k === 'Text' ? t('links.text') : k]), () => put('links.list', collect()));
        i.maxLength = 80;
        i.oninput = () => put('links.list', collect(), 300);
        kind.setAttribute('aria-label', t('links.kind'));
        i.setAttribute('aria-label', t('links.what'));
        i.placeholder = '@…';
        const gone = button('×', () => { row.remove(); put('links.list', collect()); }, 'small');
        gone.title = t('links.gone');
        gone.setAttribute('aria-label', t('links.gone'));
        row.append(kind, i, gone);
        return row;
      }));
      list.forEach((l, n) => { const [kind, i] = box.children[n].children; set(kind, l.kind); set(i, l.text); });
      more.hidden = list.length >= 8;
    });
    const all = element('div', '', 'link-list');
    all.append(box, more);
    return all;
  }
  function alertTests() {
    const box = element('div', '', 'row wrap');
    for (const [type, name] of [['follow', 'Follow'], ['sub', 'Sub'], ['gift', '5 subs'], ['raid', 'Raid'], ['superchat', 'Super Chat'], ['cheer', 'Bits']])
      box.append(button(name, async () => { const r = await post('alert', { do:'test', type }); if (r.error) toast(why(r.error), 'bad'); }, 'small'));
    const all = element('div', '', 'tests');
    all.append(element('span', t('alert.test')), box, element('small', t('alert.test.hint'), 'hint'));
    return all;
  }

  function own() {
    if (kind === 'alert') {
      const sound = choice(t('alert.sound'), 'alert.sound', sounds.map(s => [s, t('sound.' + s)]));
      const volume = element('input'), loud = labelled(t('alert.volume'), volume), listen = button(t('alert.listen'), () => play(at('alert.sound'), at('alert.volume')), 'small');
      Object.assign(volume, { type:'range', min:0, max:100, step:5 });
      volume.oninput = () => put('alert.volume', Number(volume.value), 120);
      painters.push(() => { set(volume, at('alert.volume')); loud.hidden = listen.hidden = at('alert.sound') === 'none'; });
      return [alertTests(), element('p', t(current === kind ? 'alert.split' : 'alert.which'), 'hint'), ...['follow', 'sub', 'support', 'raid', 'reward'].map(k => check(t('kind.' + k), 'alert.' + k)), number(t('ov.seconds'), 'alert.seconds', 3, 30),
        check(t('alert.text'), 'alert.text'), sound, loud, listen, element('p', t('alert.sound.hint'), 'hint')];
    }
    if (kind === 'goal') return [...['follow', 'sub', 'custom'].map(g => {
      const box = element('div', '', 'goal-set'), more = element('div', '', 'goal-more'), pair = element('div', '', 'pair');
      pair.append(number(t('goal.value'), 'goal.' + g + '.value', 0, 9999999), number(t('goal.target'), 'goal.' + g + '.target', 1, 9999999));
      more.append(text(t('goal.name'), 'goal.' + g + '.name', 60, t('goal.' + g)), pair);
      box.append(check(t('goal.' + g), 'goal.' + g + '.show'), more);
      painters.push(() => { more.hidden = !at('goal.' + g + '.show'); });
      return box;
    }), check(t('goal.fresh'), 'goal.fresh', t('goal.fresh.hint'))];
    if (kind === 'latest') return [layouts('latest.layout', 'list', 'turns'), ...['follow', 'sub', 'support', 'raid'].map(k => check(t('kind.' + k), 'latest.' + k)), element('p', t('latest.hint'), 'hint')];
    if (kind === 'viewers') return [check(t('viewers.each'), 'viewers.each')];
    if (kind === 'links') {
      const seconds = number(t('links.seconds'), 'links.seconds', 3, 120), rest = number(t('links.rest'), 'links.rest', 0, 900, t('links.rest.hint'));
      painters.push(() => { seconds.hidden = rest.hidden = at('links.layout') !== 'turns'; });
      return [linkRows(), layouts('links.layout', 'turns', 'list'), seconds, rest];
    }
    if (kind === 'speech') {
      const more = element('div', '', 'link-list'), set = element('a', t('ov.speech.open'));
      set.href = '#speech';
      more.append(element('p', t('ov.speech.hint'), 'hint'), set);
      return [more, layouts('speech.layout', 'card', 'bar', 'hidden'), check(t('ov.speech.text'), 'speech.text')];
    }
    if (kind === 'camera') return [choice(t('camera.shape'), 'camera.shape', ['wide', 'classic', 'square', 'tall', 'round'].map(s => [s, t('camera.' + s)])), text(t('camera.name'), 'camera.name', 40), text(t('ov.line'), 'camera.line', 60), element('p', t('camera.hint'), 'hint')];
    if (kind === 'emotes') return [choice(t('emotes.when'), 'emotes.when', ['all', 'combo'].map(w => [w, t('emotes.' + w)])), number(t('emotes.size'), 'emotes.size', 32, 200), number(t('emotes.limit'), 'emotes.limit', 3, 60)];
    if (kind === 'poll') return [layouts('poll.layout', 'card', 'wide')];
    if (kind === 'counter') return [layouts('counter.layout', 'row', 'column', 'versus'), element('p', t('counter.versus.hint'), 'hint')];
    if (kind === 'credits') return [layouts('credits.layout', 'roll', 'pages')];
    if (kind === 'chat') {
      const every = [['', t('filter.any')], ...platforms.map(p => [p, p])], from = select(every, v => { only = v; loadPreview(); });
      from.value = only;
      const list = [current === kind ? labelled(t('ov.chat.one'), from) : choice(t('ov.chat.one'), 'chat.platform', every), choice(t('ov.style'), 'chat.style', [['cards', t('ov.cards')], ['rows', t('ov.sheet')], ['plain', t('ov.plain')]]),
        number(t('ov.text'), 'chat.size', 12, 64), number(t('ov.rows'), 'chat.limit', 1, 50), number(t('ov.fade'), 'chat.fade', 0, 300, t('ov.fade.hint')),
        number(t('ov.delay'), 'chat.delay', 0, 10, t('ov.delay.hint')), people(t('set.ignore'), 'chat.ignore', t('ov.ignore.hint')), check(t('ov.commands'), 'chat.commands'), check(t('ov.events'), 'chat.events')];
      const faces = choice(t('ov.photos'), 'chat.pictures', ['', 'round', 'soft', 'square'].map(p => [p, t('ov.photos.' + (p || 'off'))])), lacks = element('p', t('ov.photos.old'), 'hint tone-warn');
      painters.push(() => { lacks.hidden = !at('chat.pictures') || state.bot.action !== 'ready' || state.bot.actionVersion >= 3; });
      return [...list.slice(0, 2), faces, lacks, ...list.slice(2)];
    }
    if (kind === 'featured') return [layouts('featured.layout', 'card', 'bar'), number(t('ov.seconds'), 'featured.seconds', 0, 120, t('ov.seconds.hint'))];
    if (kind === 'song') {
      const now = element('p', '', 'hint');
      painters.push(() => { now.textContent = state.music ? t('song.now', { title:[state.music.title, state.music.artist].filter(Boolean).join(' · ') }) : t(all().song.any ? 'song.none.any' : 'song.none'); });
      return [now, choice(t('song.layout'), 'song.layout', ['card', 'compact', 'cover'].map(l => [l, t('song.' + l)])), check(t('song.progress'), 'song.progress'), check(t('song.tint'), 'song.tint'),
        choice(t('song.paused'), 'song.paused', ['hide', 'keep'].map(l => [l, t('song.paused.' + l)])), number(t('song.seconds'), 'song.seconds', 0, 120, t('song.seconds.hint')), number(t('song.scroll'), 'song.scroll', 0, 60, t('song.scroll.hint')), check(t('song.any'), 'song.any', t('song.any.hint'))];
    }
    if (kind === 'timer') return [text(t('timer.es'), 'timer.es', 60, 'Próxima partida'), text(t('timer.en'), 'timer.en', 60, 'Next game')];
    if (kind === 'title') return [number(t('title.seconds'), 'title.seconds', 0, 120, t('title.seconds.hint'))];
    if (kind === 'uptime') return [check(t('uptime.label'), 'uptime.label')];
    if (kind === 'clock') {
      const shared = element('div', '', 'link-list'), every = number(t('clock.every'), 'clock.every', 3, 600);
      shared.append(element('p', t('clock.links.hint'), 'hint'), linkRows(), every, number(t('links.seconds'), 'links.seconds', 3, 120));
      painters.push(() => { shared.hidden = at('clock.layout') === 'alone'; every.hidden = at('clock.layout') !== 'turns'; });
      return [choice(t('clock.links'), 'clock.layout', ['alone', 'beside', 'turns'].map(l => [l, t('clock.' + l)])), shared,
        choice(t('clock.hours'), 'clock.hours', [['24', '21:30'], ['12', '9:30 PM']]), check(t('clock.seconds'), 'clock.seconds'), check(t('clock.date'), 'clock.date'), text(t('clock.label'), 'clock.label', 40)];
    }
    if (kind === 'screen') {
      const p = 'screens.' + screen + '.';
      return [segment(['starting', 'brb', 'ending'].map(s => [s, t('screen.' + s)]), () => screen, s => { screen = s; build(); }),
        text(t('ov.es'), p + 'es', 80), text(t('ov.en'), p + 'en', 80), text(t('ov.line'), p + 'line', 140, t('ov.line.hint')), check(t('ov.info'), p + 'info'), layouts('screen.layout', 'card', 'split')];
    }
    return [];
  }

  // ---------- colours, shape, movement, place, CSS ----------
  const appearance = ['accent', 'panel', 'panel2', 'angle', 'text', 'opacity', 'radius', 'font', 'frame', 'border', 'borderColor', 'shadow', 'outline', 'outlineColor', 'pad', 'motion', 'speed', 'idle', 'tilt'];
  function colorsOf() {
    const same = button(t('style.same'), () => { const now = all().own[current]; everywhere(everyone(), () => Object.fromEntries(appearance.map(k => [k, now[k]]))); }, 'link');
    painters.push(() => { same.hidden = everyone().every(id => appearance.every(k => (all().own[id][k] ?? '') === (at(mine(k)) ?? ''))); });
    const reset = button(t('style.reset'), () => change({ own:{ [current]:Object.fromEntries(appearance.map(k => [k, null])) } }), 'link');
    painters.push(() => { reset.hidden = appearance.every(k => unset(at(mine(k)))); });
    const angle = range(t('style.angle'), mine('angle'), 0, 360, 5, 135, '°');
    painters.push(() => { angle.hidden = !at(mine('panel2')); });
    return group('colors', t('style.colors'), color(t('style.accent'), mine('accent'), () => lookNow()[4]), color(t('style.text'), mine('text'), () => lookNow()[3]),
      color(t('style.panel'), mine('panel'), () => lookNow()[2]), color(t('style.panel2'), mine('panel2'), () => at(mine('panel')) || lookNow()[2]), angle,
      range(t('style.opacity'), mine('opacity'), 0, 100, 5, 90, '%'), fontOf(t('style.font'), mine('font')), element('p', t('style.hint'), 'hint'), same, reset);
  }
  function shapeOf() {
    const edge = color(t('style.borderColor'), mine('borderColor'), () => lookNow()[4]), line = color(t('style.outlineColor'), mine('outlineColor'), () => '#101014');
    painters.push(() => { edge.hidden = !at(mine('border')); line.hidden = !at(mine('outline')); });
    return group('shape', t('style.shape'), range(t('style.radius'), mine('radius'), 0, 100, 2, 10, ' px'), pick(t('style.frame'), mine('frame'), ['none', 'outline', 'shadow', 'hard'].map(f => [f, t('frame.' + f)])),
      range(t('style.border'), mine('border'), 0, 12, 1, 0, ' px'), edge, range(t('style.shadow'), mine('shadow'), 0, 48, 2, 0, ' px'),
      range(t('style.pad'), mine('pad'), 0, 80, 2, 14, ' px'), range(t('style.outline'), mine('outline'), 0, 6, 1, 0, ' px'), line, range(t('style.tilt'), mine('tilt'), -10, 10, 1, 0, '°'));
  }
  function motionOf() {
    const again = button(t('style.play'), replay, 'small');
    return group('motion', t('style.motion'), pick(t('style.enter'), mine('motion'), ['off', 'fade', 'slide', 'down', 'left', 'right', 'pop', 'flip'].map(m => [m, t('motion.' + m)])),
      range(t('style.speed'), mine('speed'), 0, 1500, 20, 280, ' ms'), pick(t('style.idle'), mine('idle'), ['float', 'sway', 'pulse'].map(m => [m, t('idle.' + m)])), again);
  }
  // Empty means the usual size.
  function side(label, key, min, axis) {
    const i = element('input');
    Object.assign(i, { type:'number', min, max:4096 });
    i.oninput = () => { if (i.value === '' || (i.value >= min && i.value <= 4096)) put(mine(key), i.value === '' ? null : Math.round(i.value), 600); };
    painters.push(() => { set(i, at(mine(key)) ?? ''); i.placeholder = (special[kind]?.(viewOf(all(), current)) || sizes[kind])[axis]; });
    return labelled(label, i);
  }
  function position() {
    const scale = range(t('pos.scale'), mine('scale'), 50, 200, 5, 100), reset = scale.lastChild, value = scale.firstChild, pair = element('div', '', 'pair');
    // Always a number here, so 100% is what "Auto" goes back to.
    reset.textContent = '100%';
    reset.title = '';
    reset.onclick = () => put(mine('scale'), 100);
    painters.push(() => { const v = at(mine('scale')); value.textContent = t('pos.scale') + ' ' + v + '%'; reset.hidden = v === 100; scale.classList.remove('auto'); });
    pair.append(side(t('pos.width'), 'width', 64, 0), side(t('pos.height'), 'height', 32, 1));
    const own = element('div', '', 'in-obs'), said = element('p', '', 'hint');
    own.append(said, button(t('obs.reset'), async () => {
      const r = await post('obs', { do:'resize', key:current, to:size(current), reset:true });
      if (r.error) return toast(t('obs.failed', { why:why(r.error) }), 'bad');
      toast(t('obs.reset.done'));
      lookAtObs();
    }, 'small'));
    painters.push(() => {
      own.hidden = !inObs;
      if (inObs) said.textContent = t('obs.own', { w:inObs.size[0], h:inObs.size[1] }) + (inObs.scale ? ' ' + t('obs.own.scale', { x:Math.round(inObs.scale[0] * 100), y:Math.round(inObs.scale[1] * 100) }) : '');
    });
    return group('place', t('pos.title'), segment(['left', 'center', 'right'].map(a => [a, t('ov.' + a)]), () => at(mine('align')), a => put(mine('align'), a)), scale, own, pair, element('p', t('pos.size.hint'), 'hint'));
  }
  function cssOf() {
    const area = element('textarea'), names = Object.entries(parts[kind]).map(([p, sel]) => partName(p) + ': ' + sel);
    Object.assign(area, { rows:8, maxLength:12000, spellcheck:false, placeholder:'.panel {\n  border: 3px solid hotpink;\n}' });
    area.setAttribute('aria-label', t('css.title'));
    area.oninput = () => put(mine('css'), area.value, 500);
    painters.push(() => set(area, at(mine('css'))));
    const list = element('p', [t('css.panel') + ': .panel', ...names].join(' · '), 'hint selectable');
    return group('css', t('css.title'), element('p', t('css.about'), 'hint'), area, list);
  }

  // ---------- the preview is a real overlay: pieces of it can be pointed at ----------
  const inside = () => { try { return page?.contentDocument?.getElementById('stage') ? page.contentDocument : null; } catch { return null; } };
  const partAt = el => Object.entries(parts[kind]).map(([p, sel]) => [p, el.closest?.(sel)]).filter(([, e]) => e).sort((a, b) => a[1].contains(b[1]) ? 1 : -1)[0]?.[0];
  function hot(p) {
    const doc = inside();
    if (!doc) return;
    let mark = doc.getElementById('hot');
    if (!mark) { mark = doc.createElement('style'); mark.id = 'hot'; doc.head.append(mark); }
    mark.textContent = p && parts[kind][p] ? '#stage ' + parts[kind][p] + ' { outline:2px dashed #62d0b4 !important; outline-offset:2px }' : '';
  }
  function reach() {
    const doc = inside();
    if (!doc) return;
    doc.addEventListener('mousemove', e => { const p = partAt(e.target); hot(p); doc.body.style.cursor = p ? 'pointer' : ''; });
    doc.documentElement.addEventListener('mouseleave', () => hot(''));
    doc.addEventListener('mousedown', e => e.preventDefault());
    doc.addEventListener('keydown', keys);
    doc.addEventListener('click', e => {
      const p = partAt(e.target);
      if (!p && !e.target.closest?.('.panel, .line, .cam')) return;
      if (p) part = p;
      shut = shut.filter(x => x !== (p ? 'parts' : 'colors'));
      build(false);
      root.querySelector('[data-group=' + (p ? 'parts' : 'colors') + ']')?.scrollIntoView({ block:'nearest', behavior:'smooth' });
    });
    judge();
  }
  function replay() {
    for (const e of inside()?.querySelectorAll('#stage > .panel, #stage > .line') || []) { e.classList.remove('again'); void e.offsetWidth; e.classList.add('again'); }
  }
  // Says when something ends up outside the source, or when a colour can hardly be read.
  let judging, missing = null, moved = '';
  function judge() {
    clearTimeout(judging);
    judging = setTimeout(() => {
      const doc = inside(), own = all().own[current];
      if (!doc || !open || !own) return;
      const now = JSON.stringify([current, own.motion, own.speed]);
      if (moved && moved !== now && moved.startsWith('["' + current + '"')) replay();
      moved = now;
      const stage = doc.getElementById('stage'), box = stage.getBoundingClientRect();
      missing = null;
      if (!['chat', 'credits', 'emotes'].includes(kind) && box.width) {
        let [l, u, d, b] = [box.left, box.top, box.right, box.bottom];
        for (const e of stage.querySelectorAll('.panel, .panel *, .cam')) {
          const q = e.getBoundingClientRect();
          if (!q.width || !q.height) continue;
          l = Math.min(l, q.left); u = Math.min(u, q.top); d = Math.max(d, q.right); b = Math.max(b, q.bottom);
        }
        const wide = (d - l - box.width) / box.width, tall = (b - u - box.height) / box.height, [w, h] = size(current), scale = own.scale / 100;
        const need = [wide > .004 ? Math.ceil((w * (1 + wide) + 16) / scale) : 0, tall > .01 ? Math.ceil((h * (1 + tall) + 10) / scale) : 0];
        if (need[0] || need[1]) missing = need;
      }
      root.querySelector('.fits')?.toggleAttribute('hidden', !missing);
      const warn = root.querySelector('[data-warn=contrast]'), picked = own.parts[part]?.color, css = doc.defaultView.getComputedStyle(doc.documentElement);
      const back = parse(css.getPropertyValue('--panel').trim());
      if (warn) warn.hidden = !picked || !back || back[3] < .5 || contrast(parse(picked), back) >= 3;
    }, 450);
  }

  // ---------- copies ----------
  function duplicate() {
    const key = kind + '-' + id(), taken = Object.values(all().copies).map(c => c.name).concat(t('ov.' + kind));
    pending = key;
    change({ copies:{ [key]:{ name:free(t('ov.' + kind), taken), set:viewOf(all(), current)[kind] || {} } }, own:{ [key]:all().own[current] } });
    toast(t('copy.made'));
  }
  function gone() {
    const name = nameOf(current), key = current;
    choose(kind);
    change({ copies:{ [key]:null }, own:{ [key]:null } });
    toast(t('copy.gone', { name }), 'warn');
  }

  function view() {
    const box = element('div', '', 'view'), stage = element('div', '', 'preview'), frame = element('div', '', 'frame');
    page = element('iframe');
    page.tabIndex = -1;
    page.title = nameOf(current);
    page.setAttribute('aria-hidden', 'true');
    page.onload = reach;
    frame.append(page);
    stage.append(frame);
    const key = () => current + (kind === 'screen' ? '?id=' + screen : current === 'chat' && only ? '?platform=' + only : '');
    const address = () => location.origin + '/overlay/' + key();
    const dims = element('span', '', 'hint num');
    fit = () => {
      const [w, h] = size(current), it = page;
      follow([w, h]);
      const s = actual ? 1 : Math.min(1, (stage.clientWidth - 24) / w, (stage.clientHeight - 24) / h);
      it.width = w; it.height = h;
      it.style.transform = 'scale(' + s + ')';
      frame.style.width = w * s + 'px'; frame.style.height = h * s + 'px';
      stage.style.overflow = actual ? 'auto' : '';
      dims.textContent = t('ov.size', { w, h });
      judge();
    };
    painters.push(() => fit());
    new ResizeObserver(() => { if (stage.isConnected && state.settings) fit(); }).observe(stage);
    loadPreview = () => { const u = new URL(address()); u.searchParams.set('preview', '1'); page.src = u; };

    const head = element('div', '', 'view-head'), back1 = button(t('undo'), undo, 'small'), forth = button(t('redo'), redo, 'small');
    back1.title = 'Ctrl+Z';
    forth.title = 'Ctrl+Y';
    marks = () => { back1.disabled = !done.length; forth.disabled = !undone.length; };
    marks();
    head.append(element('h2', nameOf(current)), element('span', '', 'grow'), back1, forth, button(t('copy.make'), duplicate, 'small'));
    const about = element('div', '', 'copy-of');
    if (current === kind) about.append(element('p', t('ov.' + kind + '.about'), 'hint'));
    else {
      const name = element('input');
      name.maxLength = 40;
      name.value = nameOf(current);
      name.setAttribute('aria-label', t('copy.name'));
      name.onchange = () => { if (name.value.trim()) change({ copies:{ [current]:{ name:name.value.trim() } } }); else name.value = nameOf(current); };
      const line = element('div', '', 'row');
      line.append(name, button(t('copy.delete'), gone, 'small'));
      about.append(line, element('p', t('copy.about', { name:t('ov.' + kind) }), 'hint'));
    }
    const fits = element('div', '', 'fits');
    fits.hidden = true;
    fits.append(element('span', t('fit.cut')), button(t('fit.make'), () => { if (missing) change({ own:{ [current]:{ ...(missing[0] && { width:missing[0] }), ...(missing[1] && { height:missing[1] }) } } }); }, 'small primary'));

    const actions = element('div', '', 'row wrap');
    const copyButton = button(t('ov.url'), () => copy(address(), copyButton, t('copied'), t('copy.failed')));
    const add = button(t('obs.add'), async () => { add.disabled = true; await obs.open(key()); add.disabled = false; }, 'primary');
    actions.append(add, copyButton);
    if (kind === 'featured') actions.append(button(t('ov.test'), async () => { const r = await post('feature', { sample:true, seconds:6 }); if (r.error) toast(why(r.error), 'bad'); }));
    const back = select(['checker', 'game', 'dark'].map(b => [b, t('ov.back.' + b)]), v => { root.dataset.back = v; });
    back.value = root.dataset.back ||= 'checker';
    back.setAttribute('aria-label', t('ov.backdrop'));
    back.style.flex = '0 0 140px';
    actions.append(dims, element('span', '', 'grow'), back, segment([['fit', t('pos.fit')], ['real', t('pos.real')]], () => actual ? 'real' : 'fit', v => { actual = v === 'real'; }));
    const examples = button('', async () => { const r = await post('obs', { do:'samples', on:!state.live.samples }); if (r.error) toast(t('obs.failed', { why:why(r.error) }), 'bad'); }, 'examples');
    painters.push(() => { examples.textContent = t(state.live.samples ? 'obs.samples.end' : 'obs.samples.on'); examples.classList.toggle('active', !!state.live.samples); });
    box.append(head, about, stage, fits, actions, element('p', t('ov.help'), 'hint'), examples);
    return box;
  }

  function choose(id) {
    current = id;
    kind = kindOf(id);
    inObs = null;
    missing = null;
    try { localStorage.setItem('kosmik.overlay', id); } catch { /* This visit only. */ }
    build();
    lookAtObs();
  }
  function inspector() {
    const inspect = element('div', '', 'inspect card'), options = own();
    if (spoken.includes(kind)) options.unshift(...languageOf());
    inspect.append(lookOf(), themesOf());
    if (options.length) inspect.append(group('options', t('ov.options'), options));
    inspect.append(...[partsOf(), colorsOf(), shapeOf(), motionOf(), position(), cssOf()].filter(Boolean));
    return inspect;
  }
  // Without "whole" only the controls are made again: the preview goes on.
  let kept = [];
  function build(whole = true) {
    if (!state.settings) return;
    if (!all().own[current]) { current = kind; }
    structure = shape();
    const before = root.querySelector('.inspect');
    if (!whole && before) {
      const top = document.scrollingElement.scrollTop;
      painters = [...kept];
      before.replaceWith(inspector());
      document.scrollingElement.scrollTop = top;
      return paint();
    }
    painters = [];
    const rail = element('nav', '', 'rail');
    rail.setAttribute('aria-label', t('tab.overlays'));
    const picker = element('select');
    for (const [group, list] of groupsNow()) {
      rail.append(element('h3', t('cat.' + group)));
      const og = element('optgroup');
      og.label = t('cat.' + group);
      for (const id of list) {
        const b = button(nameOf(id), () => choose(id), id === kindOf(id) ? '' : 'its-copy');
        b.setAttribute('aria-current', String(id === current));
        rail.append(b);
        og.append(new Option((id === kindOf(id) ? '' : '– ') + nameOf(id), id));
      }
      picker.append(og);
    }
    picker.value = current;
    picker.onchange = () => choose(picker.value);
    const pickRow = labelled(t('ov.pick'), picker);
    pickRow.className = 'rail-pick';
    const studio = element('div', '', 'studio'), middle = view();
    kept = [...painters];
    studio.append(rail, pickRow, middle, inspector());
    root.replaceChildren(studio);
    paint();
    // The preview is a real page with its own connection: only load it while someone looks.
    if (open) loadPreview();
  }
  // What the page is made of. Anything else only changes values in it.
  const shape = () => JSON.stringify([Object.entries(all().copies).map(([k, c]) => [k, c.name]), Object.entries(all().themes)]);
  return {
    obs,
    words:() => build(),
    change(what) {
      if (['hello', 'settings'].includes(what)) {
        if (!structure) { build(); return lookAtObs(); }
        if (pending && all().own[pending]) { const id = pending; pending = ''; return choose(id); }
        if (!all().own[current]) return choose(kind);
        if (structure !== shape()) {
          const names = JSON.parse(structure)[0], same = JSON.stringify(names) === JSON.stringify(JSON.parse(shape())[0]);
          return build(!same);
        }
      }
      if (['hello', 'settings', 'music', 'live', 'bot'].includes(what)) paint();
    },
    shown(name) {
      if ((name === 'overlays') === open) return;
      open = name === 'overlays';
      build();
      lookAtObs();
      if (open && !installed) fetch('/api/fonts').then(r => r.json()).then(list => { installed = list; paint(); }).catch(() => {});
    }
  };
}
