import { post, save } from './client.mjs';
import { t, why } from './i18n.mjs';
import { mountObs } from './obs.mjs';
import { platforms } from './publish.mjs';
import { play, sounds } from './sound.mjs';
import { button, byId, copy, element, toast } from './ui.mjs';

const groups = [['chat', ['chat', 'featured', 'poll', 'emotes']], ['support', ['alert', 'goal', 'latest']], ['music', ['song']],
  ['stream', ['topic', 'counter', 'timer', 'title', 'uptime', 'clock', 'viewers', 'links']], ['screens', ['screen', 'credits', 'camera']]];
const kinds = groups.flatMap(g => g[1]);
const songs = { card:[540, 152], compact:[440, 104], cover:[320, 440] };
const sizes = { chat:[600, 900], featured:[900, 320], poll:[640, 560], topic:[800, 180], counter:[540, 150], timer:[420, 160], title:[840, 170], uptime:[440, 100], screen:[1280, 600], credits:[720, 900], alert:[800, 240], emotes:[900, 700] };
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
  camera:o => cameras[o.camera.shape]
};
const looks = [['studio', 'Studio', '#131319', '#ecebf2', '#f3b562', 'Bahnschrift'], ['daylight', 'Daylight', '#fafafc', '#1c1a24', '#95540a', 'Bahnschrift'], ['pixel', 'Pixel', '#24223f', '#f3e9d2', '#ffcf8b', 'Consolas'],
  ['print', 'Print', '#eef0eb', '#15181b', '#b8281c', 'Georgia'], ['trackside', 'Trackside', '#101e22', '#f2f7f5', '#d5ee50', 'Bahnschrift'],
  ['bubble', 'Bubble', '#fff0d9', '#301832', '#9a2346', '"Trebuchet MS"'], ['blueprint', 'Blueprint', '#092849', '#ecf8ff', '#75e6ff', 'Consolas'],
  ['marquee', 'Marquee', '#302012', '#fff4d7', '#ffc65d', 'Constantia'], ['ticket', 'Ticket', '#dff4e8', '#102f2d', '#005f57', 'Bahnschrift']];

// Settings live in the program, so an OBS source keeps its address and changes the moment something is edited.
export function mountOverlays(state) {
  const root = byId('overlays');
  let kind = 'chat', screen = 'brb', only = '', scope = 'all', actual = false, open = false, painters = [], loadPreview = () => {}, fit = () => {};
  try { const k = localStorage.getItem('kosmik.overlay'); if (kinds.includes(k)) kind = k; } catch { /* Start at the first one. */ }

  const all = () => state.settings.overlays;
  const at = path => path.split('.').reduce((v, k) => v?.[k], all());
  // One wait per setting: moving on to another field right away must not lose the first.
  const waits = new Map();
  function put(path, value, wait = 0) {
    clearTimeout(waits.get(path));
    waits.set(path, setTimeout(async () => {
      waits.delete(path);
      const r = await save({ overlays:path.split('.').reduceRight((v, k) => ({ [k]:v }), value) });
      if (r.error) toast(why(r.error), 'bad');
    }, wait));
  }
  const paint = () => { if (state.settings) for (const p of painters) p(); };
  // The source in OBS follows a new size, unless it was given another one by hand there.
  let sized = {}, resizing;
  function follow(size) {
    const key = kind, to = size.join();
    if (!open) { sized = { key, from:to, to }; return; }
    if (sized.key !== key) { if (resizing) { clearTimeout(resizing); sized.send(); } sized = { key, from:to, to }; }
    if (to === sized.to) return;
    clearTimeout(resizing);
    sized.to = to;
    const mine = sized;
    mine.send = () => {
      resizing = 0;
      // One at a time, each from the size OBS really has: a change that failed doesn't break the next one.
      mine.turn = (mine.turn || Promise.resolve()).then(async () => {
        const { from, to } = mine;
        if (from === to) return;
        const r = await post('obs', { do:'resize', key, from:from.split(',').map(Number), to:to.split(',').map(Number) });
        const [w, h] = to.split(',');
        if (!r.error) mine.from = to;
        // With OBS closed there is nothing to say: "Add to OBS" shows the sizes that don't match.
        else if (r.error === 'control_offline' || r.error === 'obs_failed') toast(t('ov.resize.failed', { w, h }), 'bad');
        if (r.kept && !r.changed && !mine.told) { mine.told = true; toast(t('ov.resize.kept'), 'warn'); }
      });
    };
    resizing = setTimeout(mine.send, 600);
  }
  // Never over what is being typed or dragged.
  const set = (input, value, prop = 'value') => { if (input !== document.activeElement && !waits.size) input[prop] = value; };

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
  const choice = (label, path, options) => { const s = select(options, v => put(path, v)); painters.push(() => set(s, at(path))); return labelled(label, s); };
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
    return labelled(label, i, hint);
  }
  function text(label, path, max, placeholder = '') {
    const i = element('input');
    i.maxLength = max; i.placeholder = placeholder;
    i.oninput = () => put(path, i.value, 300);
    painters.push(() => set(i, at(path)));
    return labelled(label, i);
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

  const size = kind => { const s = (at('own.' + kind + '.scale') || 100) / 100; return (special[kind]?.(all()) || sizes[kind]).map(n => Math.round(n * s)); };
  const obs = mountObs({ groups, size });

  // Each overlay speaks its own language. The link is for changing them all in one go.
  function languageOf() {
    const all = button(t('ov.lang.all'), () => save({ overlays:{ own:Object.fromEntries(spoken.map(k => [k, { lang:at('own.' + kind + '.lang') }])) } }), 'link');
    painters.push(() => { all.hidden = spoken.every(k => at('own.' + k + '.lang') === at('own.' + kind + '.lang')); });
    return [choice(t('ov.lang'), 'own.' + kind + '.lang', [['both', t('ov.lang.both')], ['es', 'Español'], ['en', 'English']]), all];
  }
  // So does its look: a pixel chat can sit next to a bubble now playing.
  function lookOf() {
    const box = element('section'), swatches = element('div', '', 'looks');
    for (const [id, name, panel, ink, accent, font] of looks) {
      const b = button('', () => put('own.' + kind + '.look', id), 'look'), i = element('i', 'Aa');
      i.style.cssText = '--p:' + panel + ';--x:' + ink + ';--a:' + accent + ';--f:' + font;
      b.append(i, name);
      painters.push(() => b.setAttribute('aria-pressed', String(at('own.' + kind + '.look') === id)));
      swatches.append(b);
    }
    const all = button(t('ov.look.all'), () => save({ overlays:{ own:Object.fromEntries(kinds.map(k => [k, { look:at('own.' + kind + '.look') }])) } }), 'link');
    painters.push(() => { all.hidden = kinds.every(k => at('own.' + k + '.look') === at('own.' + kind + '.look')); });
    box.append(element('h3', t('ov.look')), swatches, all);
    return box;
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
      return [alertTests(), ...['follow', 'sub', 'support', 'raid', 'reward'].map(k => check(t('kind.' + k), 'alert.' + k)), number(t('ov.seconds'), 'alert.seconds', 3, 30),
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
    if (kind === 'camera') return [choice(t('camera.shape'), 'camera.shape', ['wide', 'classic', 'square', 'tall', 'round'].map(s => [s, t('camera.' + s)])), text(t('camera.name'), 'camera.name', 40), text(t('ov.line'), 'camera.line', 60), element('p', t('camera.hint'), 'hint')];
    if (kind === 'emotes') return [choice(t('emotes.when'), 'emotes.when', ['all', 'combo'].map(w => [w, t('emotes.' + w)])), number(t('emotes.size'), 'emotes.size', 32, 200), number(t('emotes.limit'), 'emotes.limit', 3, 60)];
    if (kind === 'poll') return [layouts('poll.layout', 'card', 'wide')];
    if (kind === 'counter') return [layouts('counter.layout', 'row', 'column', 'versus'), element('p', t('counter.versus.hint'), 'hint')];
    if (kind === 'credits') return [layouts('credits.layout', 'roll', 'pages')];
    if (kind === 'chat') {
      const from = select([['', t('filter.any')], ...platforms.map(p => [p, p])], v => { only = v; loadPreview(); });
      from.value = only;
      return [labelled(t('ov.chat.one'), from), choice(t('ov.style'), 'chat.style', [['cards', t('ov.cards')], ['rows', t('ov.sheet')], ['plain', t('ov.plain')]]),
        number(t('ov.text'), 'chat.size', 12, 64), number(t('ov.rows'), 'chat.limit', 1, 50), number(t('ov.fade'), 'chat.fade', 0, 300, t('ov.fade.hint')),
        number(t('ov.delay'), 'chat.delay', 0, 10, t('ov.delay.hint')), check(t('ov.commands'), 'chat.commands'), check(t('ov.events'), 'chat.events')];
    }
    if (kind === 'featured') return [layouts('featured.layout', 'card', 'bar'), number(t('ov.seconds'), 'featured.seconds', 0, 120, t('ov.seconds.hint'))];
    if (kind === 'song') {
      const now = element('p', '', 'hint');
      painters.push(() => { now.textContent = state.music ? t('song.now', { title:[state.music.title, state.music.artist].filter(Boolean).join(' · ') }) : t(all().song.any ? 'song.none.any' : 'song.none'); });
      return [now, choice(t('song.layout'), 'song.layout', ['card', 'compact', 'cover'].map(l => [l, t('song.' + l)])), check(t('song.progress'), 'song.progress'), check(t('song.tint'), 'song.tint'),
        choice(t('song.paused'), 'song.paused', ['hide', 'keep'].map(l => [l, t('song.paused.' + l)])), number(t('song.seconds'), 'song.seconds', 0, 120, t('song.seconds.hint')), check(t('song.any'), 'song.any', t('song.any.hint'))];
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

  // Colour, opacity and so on: for every overlay, or for this one on top of that. Empty means "as before".
  function style() {
    const base = () => scope === 'all' ? 'style' : 'own.' + kind;
    const box = element('section');
    const get = k => at(base() + '.' + k);
    const change = (k, v, wait) => put(base() + '.' + k, v, wait);
    const unset = v => v === '' || v == null;
    function row(key, input, show, empty) {
      const line = element('div', '', 'set');
      const auto = button(t('style.auto'), () => change(key, empty));
      const name = element('label', t('style.' + key));
      input.id = 'style-' + key;
      name.htmlFor = input.id;
      line.append(name, input, auto);
      painters.push(() => { const v = get(key); auto.hidden = unset(v); line.classList.toggle('auto', unset(v)); show(v); });
      return line;
    }
    const lookNow = () => looks.find(l => l[0] === at('own.' + kind + '.look')) || looks[0];
    function color(key, index) {
      const i = element('input');
      i.type = 'color';
      i.oninput = () => change(key, i.value, 120);
      return row(key, i, v => set(i, v || (scope === 'one' && all().style[key]) || lookNow()[index]), '');
    }
    function range(key, min, max, step, fallback) {
      const i = element('input');
      Object.assign(i, { type:'range', min, max, step });
      i.oninput = () => change(key, Number(i.value), 120);
      return row(key, i, v => set(i, v ?? (scope === 'one' ? all().style[key] : null) ?? fallback), null);
    }
    function pick(key, options) {
      const s = select([['', t('style.auto')], ...options], v => change(key, v));
      return row(key, s, v => set(s, v), '');
    }
    const reset = button(t('style.reset'), () => save({ overlays:scope === 'all' ? { style:null } : { own:{ [kind]:Object.fromEntries(['accent', 'panel', 'opacity', 'radius', 'font', 'frame', 'motion'].map(k => [k, null])) } } }), 'link');
    box.append(element('h3', t('style.title')), segment([['all', t('style.all')], ['one', t('style.one')]], () => scope, s => { scope = s; }),
      color('accent', 4), color('panel', 2), range('opacity', 0, 100, 5, 90), range('radius', 0, 32, 2, 10),
      pick('font', [['segoe', 'Segoe UI'], ['bahnschrift', 'Bahnschrift'], ['consolas', 'Consolas'], ['georgia', 'Georgia'], ['trebuchet', 'Trebuchet'], ['cambria', 'Cambria'], ['impact', 'Impact']]),
      pick('frame', ['none', 'outline', 'shadow', 'hard'].map(f => [f, t('frame.' + f)])), pick('motion', ['off', 'fade', 'slide', 'pop'].map(m => [m, t('motion.' + m)])),
      element('p', t('style.hint'), 'hint'), reset);
    return box;
  }
  function position() {
    const box = element('section');
    const line = element('div', '', 'set'), i = element('input'), value = element('output');
    Object.assign(i, { type:'range', min:50, max:200, step:5, id:'scale' });
    const name = element('label', t('pos.scale'));
    name.htmlFor = 'scale';
    i.oninput = () => { value.textContent = i.value + '%'; put('own.' + kind + '.scale', Number(i.value), 120); };
    painters.push(() => { set(i, at('own.' + kind + '.scale')); value.textContent = i.value + '%'; });
    line.append(name, i, value);
    box.append(element('h3', t('pos.title')), segment(['left', 'center', 'right'].map(a => [a, t('ov.' + a)]), () => at('own.' + kind + '.align'), a => put('own.' + kind + '.align', a)), line);
    return box;
  }

  function view() {
    const box = element('div', '', 'view');
    const stage = element('div', '', 'preview'), frame = element('div', '', 'frame'), page = element('iframe');
    page.tabIndex = -1;
    page.title = t('ov.' + kind);
    page.setAttribute('aria-hidden', 'true');
    frame.append(page);
    stage.append(frame);
    const key = () => kind + (kind === 'screen' ? '?id=' + screen : kind === 'chat' && only ? '?platform=' + only : '');
    const address = () => location.origin + '/overlay/' + key();
    const dims = element('span', '', 'hint num');
    fit = () => {
      const [w, h] = size(kind);
      follow([w, h]);
      const s = actual ? 1 : Math.min(1, (stage.clientWidth - 24) / w, (stage.clientHeight - 24) / h);
      page.width = w; page.height = h;
      page.style.transform = 'scale(' + s + ')';
      frame.style.width = w * s + 'px'; frame.style.height = h * s + 'px';
      stage.style.overflow = actual ? 'auto' : '';
      dims.textContent = t('ov.size', { w, h });
    };
    painters.push(fit);
    new ResizeObserver(() => { if (stage.isConnected && state.settings) fit(); }).observe(stage);
    loadPreview = () => { const u = new URL(address()); u.searchParams.set('preview', '1'); page.src = u; };
    const actions = element('div', '', 'row wrap');
    const copyButton = button(t('ov.url'), () => copy(address(), copyButton, t('copied'), t('copy.failed')), 'primary');
    const add = button(t('obs.add'), async () => { add.disabled = true; await obs.open(key()); add.disabled = false; }, 'primary');
    copyButton.className = '';
    actions.append(add, copyButton);
    if (kind === 'featured') actions.append(button(t('ov.test'), async () => { const r = await post('feature', { sample:true, seconds:6 }); if (r.error) toast(why(r.error), 'bad'); }));
    const back = select(['checker', 'game', 'dark'].map(b => [b, t('ov.back.' + b)]), v => { root.dataset.back = v; });
    back.value = root.dataset.back ||= 'checker';
    back.setAttribute('aria-label', t('ov.backdrop'));
    back.style.flex = '0 0 140px';
    actions.append(dims, element('span', '', 'grow'), back, segment([['fit', t('pos.fit')], ['real', t('pos.real')]], () => actual ? 'real' : 'fit', v => { actual = v === 'real'; }));
    const examples = button('', async () => { const r = await post('obs', { do:'samples', on:!state.live.samples }); if (r.error) toast(t('obs.failed', { why:why(r.error) }), 'bad'); }, 'examples');
    painters.push(() => { examples.textContent = t(state.live.samples ? 'obs.samples.end' : 'obs.samples.on'); examples.classList.toggle('active', !!state.live.samples); });
    box.append(element('h2', t('ov.' + kind)), element('p', t('ov.' + kind + '.about'), 'hint'), stage, actions, element('p', t('ov.help'), 'hint'), examples);
    return box;
  }

  function choose(k) {
    kind = k;
    try { localStorage.setItem('kosmik.overlay', k); } catch { /* This visit only. */ }
    build();
  }
  function build() {
    painters = [];
    const rail = element('nav', '', 'rail');
    rail.setAttribute('aria-label', t('tab.overlays'));
    const picker = element('select');
    for (const [group, list] of groups) {
      rail.append(element('h3', t('cat.' + group)));
      const og = element('optgroup');
      og.label = t('cat.' + group);
      for (const k of list) {
        const b = button(t('ov.' + k), () => choose(k));
        b.setAttribute('aria-current', String(k === kind));
        rail.append(b);
        og.append(new Option(t('ov.' + k), k));
      }
      picker.append(og);
    }
    picker.value = kind;
    picker.onchange = () => choose(picker.value);
    const pickRow = labelled(t('ov.pick'), picker);
    pickRow.className = 'rail-pick';

    const inspect = element('div', '', 'inspect card');
    inspect.append(lookOf());
    const mine = own();
    if (spoken.includes(kind)) mine.unshift(...languageOf());
    if (mine.length) { const s = element('section'); s.append(...mine); inspect.append(s); }
    inspect.append(position(), style());
    const studio = element('div', '', 'studio');
    studio.append(rail, pickRow, view(), inspect);
    root.replaceChildren(studio);
    paint();
    // The preview is a real page with its own connection: only load it while someone looks.
    if (open) loadPreview();
  }
  return {
    words:build,
    change(what) { if (['hello', 'settings', 'music', 'live'].includes(what)) paint(); },
    shown(name) {
      if ((name === 'overlays') === open) return;
      open = name === 'overlays';
      build();
    }
  };
}
