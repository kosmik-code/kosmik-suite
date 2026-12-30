import { post, save } from './client.mjs';
import { t, why } from './i18n.mjs';
import { mountObs } from './obs.mjs';
import { platforms } from './publish.mjs';
import { button, byId, copy, element, toast } from './ui.mjs';

const groups = [['chat', ['chat', 'featured', 'poll']], ['music', ['song']], ['stream', ['topic', 'counter', 'timer', 'title', 'uptime']], ['screens', ['screen', 'credits']]];
const kinds = groups.flatMap(g => g[1]);
const songs = { card:[540, 152], compact:[440, 104], cover:[320, 440] };
const sizes = { chat:[600, 900], featured:[900, 320], poll:[640, 560], topic:[800, 180], counter:[540, 150], timer:[420, 160], title:[840, 170], uptime:[440, 100], screen:[1280, 600], credits:[720, 900] };
const looks = [['studio', 'Studio', '#131319', '#ecebf2', '#f3b562', 'Bahnschrift'], ['daylight', 'Daylight', '#fafafc', '#1c1a24', '#95540a', 'Bahnschrift'], ['pixel', 'Pixel', '#24223f', '#f3e9d2', '#ffcf8b', 'Consolas'],
  ['print', 'Print', '#eef0eb', '#15181b', '#b8281c', 'Georgia'], ['trackside', 'Trackside', '#101e22', '#f2f7f5', '#d5ee50', 'Bahnschrift']];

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
      const body = { do:'resize', key, from:mine.from.split(',').map(Number), to:mine.to.split(',').map(Number) };
      mine.from = mine.to;
      if (body.from.join() !== body.to.join()) post('obs', body);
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

  const size = kind => { const s = (at('own.' + kind + '.scale') || 100) / 100; return (kind === 'song' ? songs[all().song.layout] : sizes[kind]).map(n => Math.round(n * s)); };
  const obs = mountObs({ groups, size });

  function own() {
    if (kind === 'chat') {
      const from = select([['', t('filter.any')], ...platforms.map(p => [p, p])], v => { only = v; loadPreview(); });
      from.value = only;
      return [labelled(t('ov.chat.one'), from), choice(t('ov.style'), 'chat.style', [['cards', t('ov.cards')], ['plain', t('ov.plain')]]),
        number(t('ov.text'), 'chat.size', 12, 64), number(t('ov.rows'), 'chat.limit', 1, 50), number(t('ov.fade'), 'chat.fade', 0, 300, t('ov.fade.hint')),
        number(t('ov.delay'), 'chat.delay', 0, 10, t('ov.delay.hint')), check(t('ov.commands'), 'chat.commands'), check(t('ov.events'), 'chat.events')];
    }
    if (kind === 'featured') return [number(t('ov.seconds'), 'featured.seconds', 0, 120, t('ov.seconds.hint'))];
    if (kind === 'song') {
      const now = element('p', '', 'hint');
      painters.push(() => { now.textContent = state.music ? t('song.now', { title:[state.music.title, state.music.artist].filter(Boolean).join(' · ') }) : t(all().song.any ? 'song.none.any' : 'song.none'); });
      return [now, choice(t('song.layout'), 'song.layout', ['card', 'compact', 'cover'].map(l => [l, t('song.' + l)])), check(t('song.progress'), 'song.progress'), check(t('song.tint'), 'song.tint'),
        choice(t('song.paused'), 'song.paused', ['hide', 'keep'].map(l => [l, t('song.paused.' + l)])), number(t('song.seconds'), 'song.seconds', 0, 120, t('song.seconds.hint')), check(t('song.any'), 'song.any', t('song.any.hint'))];
    }
    if (kind === 'timer') return [text(t('timer.es'), 'timer.es', 60, 'Próxima partida'), text(t('timer.en'), 'timer.en', 60, 'Next game')];
    if (kind === 'title') return [number(t('title.seconds'), 'title.seconds', 0, 120, t('title.seconds.hint'))];
    if (kind === 'uptime') return [check(t('uptime.label'), 'uptime.label')];
    if (kind === 'screen') {
      const p = 'screens.' + screen + '.';
      return [segment(['starting', 'brb', 'ending'].map(s => [s, t('screen.' + s)]), () => screen, s => { screen = s; build(); }),
        text(t('ov.es'), p + 'es', 80), text(t('ov.en'), p + 'en', 80), text(t('ov.line'), p + 'line', 140, t('ov.line.hint')), check(t('ov.info'), p + 'info')];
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
    const lookNow = () => looks.find(l => l[0] === all().look) || looks[0];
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
      pick('font', [['segoe', 'Segoe UI'], ['bahnschrift', 'Bahnschrift'], ['consolas', 'Consolas'], ['georgia', 'Georgia']]),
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
    const globals = element('div', '', 'globals');
    const swatches = element('div', '', 'looks');
    for (const [id, name, panel, ink, accent, font] of looks) {
      const b = button('', () => put('look', id), 'look'), i = element('i', 'Aa');
      i.style.cssText = '--p:' + panel + ';--x:' + ink + ';--a:' + accent + ';--f:' + font;
      b.append(i, name);
      painters.push(() => b.setAttribute('aria-pressed', String(all().look === id)));
      swatches.append(b);
    }
    globals.append(swatches, choice(t('ov.lang'), 'lang', [['both', t('ov.lang.both')], ['es', 'Español'], ['en', 'English']]));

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
    const mine = own();
    if (mine.length) { const s = element('section'); s.append(...mine); inspect.append(s); }
    inspect.append(position(), style());
    const studio = element('div', '', 'studio');
    studio.append(rail, pickRow, view(), inspect);
    root.replaceChildren(globals, studio);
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
