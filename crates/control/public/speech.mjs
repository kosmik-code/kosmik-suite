// Reading the chat aloud: what is read, with which voice and where it is heard.
import { post, save } from './client.mjs';
import { language, t, why } from './i18n.mjs';
import { platforms } from './publish.mjs';
import { button, byId, element, toast } from './ui.mjs';

const kinds = ['follow', 'sub', 'resub', 'gift', 'raid', 'cheer', 'tip', 'reward'];
export const phrases = {
  es:{ follow:'{name} te empezó a seguir', sub:'{name} se suscribió', resub:'{name} renovó su suscripción. {text}', gift:'{name} regaló suscripciones: {n}', raid:'Raid de {name} con {n} personas', cheer:'{name} mandó {n} {unit}. {text}', tip:'{name} donó {amount}. {text}', reward:'{name} canjeó {label}. {text}' },
  en:{ follow:'{name} just followed', sub:'{name} just subscribed', resub:'{name} subscribed again. {text}', gift:'{name} gifted subs: {n}', raid:'Raid from {name} with {n} people', cheer:'{name} sent {n} {unit}. {text}', tip:'{name} tipped {amount}. {text}', reward:'{name} redeemed {label}. {text}' }
};
const split = text => text.split(',').map(s => s.trim()).filter(Boolean);

export function mountSpeech(state, obs) {
  const root = byId('speech');
  let painters = [], voices = null, asking = 0, asked = '', open = false;
  const cfg = () => state.settings.speech;
  const at = path => path.split('.').reduce((v, k) => v?.[k], cfg());
  async function put(path, value) {
    const r = await save({ speech:path.split('.').reduceRight((v, k) => ({ [k]:v }), value) });
    if (r.error) toast(why(r.error), 'bad');
    return r;
  }
  async function act(body, done) {
    const r = await post('speech', body);
    if (r.error) toast(t('failed.action', { why:why(r.error) }), 'bad');
    else if (done) toast(done);
    return r;
  }
  const waits = new Map();
  const later = (path, value, wait) => { clearTimeout(waits.get(path)); waits.set(path, setTimeout(() => { waits.delete(path); put(path, value); }, wait)); };
  // Never over what is being typed or dragged.
  const set = (input, value, prop = 'value') => { if (input !== document.activeElement && !waits.size && input[prop] !== value) input[prop] = value; };
  const paint = () => { if (state.settings) for (const p of painters) p(); };

  // ---------- the voices there are ----------
  async function look() {
    const turn = ++asking;
    asked = cfg().server;
    const r = await post('speech', undefined, 'GET');
    if (turn !== asking) return;
    voices = r.error && !r.pc ? { pc:[], server:[], devices:[], error:r.error } : r;
    paint();
  }
  const nameOf = v => v === 'pc:' ? t('sp.voice.windows') : v.slice(v.indexOf(':') + 1);
  // `none` is what choosing nobody means here.
  function voiceSelect(get, change, none) {
    const s = element('select');
    let filled = '';
    s.onchange = () => change(s.value);
    s.refill = () => {
      const now = get() || '', key = JSON.stringify([voices, now]);
      if (key === filled) { set(s, now); return; }
      if (s === document.activeElement && filled) return;
      filled = key;
      s.replaceChildren(new Option(none, ''));
      const known = new Set(['']);
      for (const [from, list] of [['server', voices?.server || []], ['pc', voices?.pc || []]]) {
        if (!list.length) continue;
        const group = element('optgroup');
        group.label = t('sp.voices.' + from);
        for (const v of list) { group.append(new Option(v, from + ':' + v)); known.add(from + ':' + v); }
        s.append(group);
      }
      if (!known.has(now)) s.add(new Option(nameOf(now) + (voices ? ' · ' + t('sp.voice.gone') : ''), now));
      s.value = now;
    };
    return s;
  }

  // ---------- fields ----------
  function labelled(text, input, hint) {
    const row = element('label');
    row.append(element('span', text), input);
    if (hint) row.append(element('small', hint, 'hint'));
    return row;
  }
  function voice(label, path, none, hint) {
    const s = voiceSelect(() => at(path), v => put(path, v), none);
    painters.push(s.refill);
    return labelled(label, s, hint);
  }
  function choice(label, path, options, hint) {
    const s = element('select');
    for (const [v, name] of options) s.add(new Option(name, v));
    s.onchange = () => put(path, s.value);
    painters.push(() => set(s, at(path)));
    return labelled(label, s, hint);
  }
  function number(label, path, min, max, hint) {
    const i = element('input');
    Object.assign(i, { type:'number', min, max });
    i.onchange = () => { const n = i.value === '' ? at(path) : Math.min(max, Math.max(min, Math.round(Number(i.value)))); i.value = n; if (n !== at(path)) put(path, n); };
    painters.push(() => set(i, String(at(path))));
    return labelled(label, i, hint);
  }
  function range(label, path, min, max, step) {
    const i = element('input'), name = element('span'), row = element('label');
    Object.assign(i, { type:'range', min, max, step });
    i.oninput = () => { name.textContent = label + ' ' + i.value + '%'; later(path, Number(i.value), 150); };
    row.append(name, i);
    painters.push(() => { set(i, String(at(path))); name.textContent = label + ' ' + i.value + '%'; });
    return row;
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
  function text(label, path, max, placeholder = '', hint) {
    const i = element('input');
    Object.assign(i, { maxLength:max, placeholder, autocomplete:'off', spellcheck:false });
    i.onchange = () => put(path, i.value.trim());
    painters.push(() => set(i, at(path)));
    return labelled(label, i, hint);
  }
  // Names or words with commas between them. Saved on leaving the field.
  function many(label, path, hint, placeholder = '') {
    const i = element('input');
    Object.assign(i, { autocomplete:'off', spellcheck:false, placeholder });
    i.onchange = () => put(path, split(i.value));
    painters.push(() => set(i, at(path).join(', ')));
    return labelled(label, i, hint);
  }
  // Two things side by side, as many times as needed. A row without its first half isn't saved.
  function rows(path, a, b, labels, second) {
    const box = element('div', '', 'link-rows'), all = element('div', '', 'link-list');
    let shown = '';
    const collect = () => [...box.children].map(r => ({ [a]:r.children[0].value.trim(), [b]:r.children[1].value })).filter(r => r[a]);
    const send = () => { const list = collect(); shown = JSON.stringify(list); put(path, list); };
    function row(it = {}) {
      const r = element('div', '', 'row'), first = element('input'), other = second(() => it[b], () => send());
      Object.assign(first, { value:it[a] || '', maxLength:60, placeholder:labels[0], autocomplete:'off', spellcheck:false });
      first.setAttribute('aria-label', labels[0]);
      other.setAttribute('aria-label', labels[1]);
      first.onchange = send;
      const gone = button('×', () => { r.remove(); send(); }, 'small');
      gone.setAttribute('aria-label', t('sp.gone'));
      gone.title = t('sp.gone');
      r.append(first, other, gone);
      other.refill?.();
      return r;
    }
    all.append(box, button(labels[2], () => { const r = row(); box.append(r); r.firstChild.focus(); }, 'small'));
    painters.push(() => {
      const now = JSON.stringify(at(path));
      if (now !== shown && !box.contains(document.activeElement)) { shown = now; box.replaceChildren(...at(path).map(row)); }
      // What was just chosen in a row counts before what it had.
      else for (const r of box.children) if (r.children[1].options?.length <= 1) r.children[1].refill?.();
    });
    return all;
  }
  const words = (get, change) => { const i = element('input'); Object.assign(i, { value:get() || '', maxLength:120, autocomplete:'off' }); i.onchange = change; return i; };
  const withVoice = (get, change) => voiceSelect(get, change, t('sp.voice.same'));
  function card(title, about, ...inside) {
    const box = element('section', '', 'card');
    box.append(element('h2', title));
    if (about) box.append(element('p', about, 'hint'));
    box.append(...inside);
    return box;
  }
  function form(...inside) { const f = element('div', '', 'form'); f.append(...inside); return f; }

  // ---------- the page ----------
  function main() {
    const status = element('p', '', 'say-state'), trouble = element('p', '', 'hint tone-warn'), both = element('p', t('sp.both'), 'hint tone-warn');
    const power = button('', async () => {
      const on = !cfg().on;
      // The first time, it speaks the language of this page.
      await save({ speech:{ on, ...(on && !cfg().lang && { lang:language() }) } });
    }, 'primary');
    const pause = button('', () => act({ do:'pause' })), skip = button(t('sp.skip'), () => act({ do:'skip' })), mute = button('', () => act({ do:'mute' })), clear = button(t('sp.clear'), () => act({ do:'clear' }));
    const row = element('div', '', 'row wrap'), test = element('form', '', 'row'), i = element('input'), go = element('button', t('sp.test'));
    row.append(power, mute, pause, skip, clear);
    i.value = t('sp.test.text');
    i.maxLength = 300;
    i.setAttribute('aria-label', t('sp.test'));
    test.append(i, go);
    test.onsubmit = e => { e.preventDefault(); act({ do:'say', text:i.value }); };
    painters.push(() => {
      const live = state.live.speech, on = cfg().on, now = live.now;
      power.textContent = t(on ? 'sp.off' : 'sp.on');
      power.classList.toggle('primary', !on);
      mute.textContent = t(live.muted ? 'sp.unmute' : 'sp.mute');
      pause.textContent = t(live.paused ? 'ban.resume' : 'sp.pause');
      skip.disabled = !now && !live.making;
      clear.disabled = !live.waiting;
      mute.hidden = !on;
      status.textContent = [live.paused ? t('sp.st.paused') : now ? t('sp.st.now', { text:now.text }) : live.making ? t('sp.st.making') : !on ? t('sp.st.off') : live.muted ? t('sp.st.muted') : t('sp.st.ready'), live.waiting && t('ban.alerts.more', { n:live.waiting })].filter(Boolean).join(' · ');
      trouble.hidden = !live.error;
      trouble.textContent = live.error ? t('sp.trouble', { why:live.error }) : '';
      both.hidden = !(on && live.compat === 'busy');
    });
    return card(t('sp.title'), t('sp.about'), row, status, trouble, both, test, form(choice(t('sp.when'), 'when', ['obs', 'live', 'always'].map(w => [w, t('sp.when.' + w)])), choice(t('sp.lang'), 'lang', [['', t('sp.lang.none')], ['es', 'Español'], ['en', 'English']], t('sp.lang.hint'))));
  }
  function voiceCard() {
    const server = text(t('sp.server'), 'server', 200, 'http://192.168.1.20:8890', t('sp.server.hint')), found = element('p', '', 'hint');
    const again = button(t('sp.look'), () => { voices = null; paint(); look(); }, 'small');
    painters.push(() => {
      found.classList.toggle('tone-warn', !!voices?.error);
      found.textContent = !voices ? t('sp.looking') : voices.error ? t('sp.server.bad', { why:voices.error }) : t('sp.found', { server:voices.server.length, pc:voices.pc.length });
    });
    const device = element('select');
    let filled = '';
    device.onchange = () => put('device', device.value);
    painters.push(() => {
      const now = cfg().device, key = JSON.stringify([voices?.devices, now]);
      if (key !== filled && device !== document.activeElement) {
        filled = key;
        const list = voices?.devices || [];
        device.replaceChildren(new Option(t('sp.device.usual'), ''), ...[...new Set([...list, ...(now ? [now] : [])])].map(d => new Option(d, d)));
      }
      set(device, now);
    });
    const add = button(t('obs.add'), () => obs.open('speech')), line = element('div', '', 'row wrap'), heard = element('span', '', 'hint');
    painters.push(() => {
      line.hidden = cfg().place !== 'obs';
      heard.textContent = t(state.live.speech.pages ? 'sp.obs.there' : 'sp.obs.none');
      heard.classList.toggle('tone-warn', !state.live.speech.pages);
    });
    line.append(add, heard);
    const first = element('div', '', 'row wrap');
    first.append(again, found);
    return card(t('sp.voice.title'), '', form(server), first,
      form(voice(t('sp.voice'), 'voice', t('sp.voice.windows')), voice(t('sp.backup'), 'backup', t('sp.none'), t('sp.backup.hint')), number(t('sp.rush'), 'rush', 0, 20, t('sp.rush.hint')), range(t('sp.volume'), 'volume', 0, 100, 1), range(t('sp.speed'), 'speed', 50, 200, 5)),
      element('h3', t('sp.place')), form(choice(t('sp.place.where'), 'place', ['obs', 'pc'].map(p => [p, t('sp.place.' + p)]), t('sp.place.hint')), labelled(t('sp.device'), device, t('sp.device.hint'))), line);
  }
  function readCard() {
    const from = element('div', '', 'checks');
    for (const p of platforms) from.append(check(p, 'platforms.' + p));
    const command = text(t('sp.command'), 'command', 30, '!say', t('sp.command.hint'));
    return card(t('sp.read'), '', from, form(
      choice(t('sp.chat'), 'chat', ['all', 'command', 'off'].map(c => [c, t('sp.chat.' + c)])), command, choice(t('sp.who'), 'who', ['all', 'subs', 'mods'].map(w => [w, t('sp.who.' + w)])), choice(t('sp.names'), 'names', ['never', 'change', 'always'].map(n => [n, t('sp.names.' + n)])),
      number(t('sp.words'), 'words', 1, 300), many(t('sp.skips'), 'skip', t('sp.skips.hint'), '!'), number(t('sp.limit'), 'limit', 1, 60, t('sp.limit.hint')), number(t('sp.old'), 'old', 10, 900, t('sp.old.hint')),
      many(t('set.ignore'), 'mute', t('sp.mute.hint'), t('set.ignore.hint')), many(t('sp.block'), 'block', t('sp.block.hint')), check(t('sp.own'), 'own'), check(t('sp.emotes'), 'emotes')),
    element('h3', t('sp.swap')), element('p', t('sp.swap.hint'), 'hint'), rows('swap', 'from', 'to', [t('sp.swap.from'), t('sp.swap.to'), t('sp.swap.add')], words));
  }
  function eventCard() {
    const list = element('div', '', 'say-events');
    for (const k of kinds) {
      const row = element('div', '', 'say-event'), i = element('input'), path = 'events.' + k + '.text';
      i.maxLength = 200;
      i.setAttribute('aria-label', t('sp.ev.' + k));
      i.onchange = () => put(path, i.value.trim());
      painters.push(() => { i.placeholder = phrases[cfg().lang === 'en' ? 'en' : 'es'][k]; set(i, at(path)); });
      row.append(check(t('sp.ev.' + k), 'events.' + k + '.on'), i);
      list.append(row);
    }
    return card(t('sp.events'), t('sp.events.about'), form(check(t('sp.events.on'), 'events.on'), voice(t('sp.events.voice'), 'events.voice', t('sp.voice.same'))), list);
  }
  function viewerCard() {
    const pool = element('div', '', 'checks'), more = element('div', '', 'link-list');
    let filled = '';
    painters.push(() => {
      more.hidden = !cfg().each;
      const list = [...new Set([...(voices?.server || []).map(v => 'server:' + v), ...(voices?.pc || []).map(v => 'pc:' + v), ...cfg().pool])], key = JSON.stringify([list, cfg().pool]);
      if (key === filled) return;
      filled = key;
      pool.replaceChildren(...list.map(v => {
        const row = element('label', '', 'check'), i = element('input');
        i.type = 'checkbox';
        i.checked = cfg().pool.includes(v);
        i.onchange = () => put('pool', i.checked ? [...cfg().pool, v] : cfg().pool.filter(x => x !== v));
        row.append(i, element('span', nameOf(v)));
        return row;
      }));
    });
    more.append(element('span', t('sp.pool'), 'hint'), pool, form(text(t('sp.reroll'), 'reroll', 80, 'Reroll Voice', t('sp.reroll.hint'))));
    return card(t('sp.people'), '', check(t('sp.each'), 'each', t('sp.each.hint')), more, element('h3', t('sp.viewers')), rows('viewers', 'name', 'voice', [t('sp.viewer'), t('sp.voice'), t('sp.viewer.add')], withVoice));
  }
  function otherCard() {
    const bring = button(t('sp.import'), async () => {
      const r = await act({ do:'import' });
      if (r.error) return;
      toast(t('sp.import.done') + (r.lost.length ? '\n' + t('sp.import.lost', { names:r.lost.join(', ') }) : ''), r.lost.length ? 'warn' : 'ok');
    });
    const says = element('p', '', 'hint');
    painters.push(() => { const c = state.live.speech.compat; says.textContent = c ? t('sp.compat.' + c, { port:cfg().compat.port }) : ''; says.classList.toggle('tone-warn', c === 'busy'); says.hidden = !c; });
    return card(t('sp.other'), t('sp.other.about'), bring, element('p', t('sp.import.hint'), 'hint'), form(check(t('sp.compat'), 'compat.on', t('sp.compat.hint')), number(t('sp.port'), 'compat.port', 1024, 65535, t('sp.port.hint'))), says,
      element('h3', t('sp.aliases')), element('p', t('sp.aliases.hint'), 'hint'), rows('aliases', 'name', 'voice', [t('sp.alias'), t('sp.voice'), t('sp.alias.add')], withVoice));
  }
  function build() {
    painters = [];
    root.replaceChildren(main(), voiceCard(), readCard(), eventCard(), viewerCard(), otherCard());
    paint();
  }
  return {
    words:build,
    change() { paint(); if (open && state.settings && cfg().server !== asked) { voices = null; look(); } },
    shown(name) { open = name === 'speech'; if (open && state.settings) { voices ||= null; look(); } }
  };
}
