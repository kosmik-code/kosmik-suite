import { post, save } from './client.mjs';
import { t, why } from './i18n.mjs';
import { changes, pending, platforms, rows, update } from './publish.mjs';
import { button, byId, element, icon, toast } from './ui.mjs';

const call = body => post('metadata', body);

function resultText(platform, result) {
  if (result.error) return { text:why(result.error), bad:true };
  const values = Object.entries(result);
  const bad = values.filter(([, s]) => !['done', 'sent'].includes(s));
  if (bad.length) return { text:bad.map(([f, s]) => t('st.field', { field:t('field.' + f), status:why(s) })).join(' · '), bad:true };
  if (values.some(([, s]) => s === 'sent')) return { text:t(platform === 'Kick' ? 'st.sent' : 'st.sent.other') };
  return { text:t('st.done') };
}

// Updates every channel that differs from the preset. One failing never stops the others.
export function runUpdate(state, preset, step = () => {}) {
  return Promise.all(pending(preset, state).map(async row => {
    const p = row.platform;
    const result = await update(row, {
      shown:state.live.info[p], broadcast:state.live.broadcast, call, step:s => step(p, { text:t('st.' + s), busy:true })
    });
    let said = resultText(p, result);
    // The category went out by itself: the title has something to fix first.
    if (row.issue && !said.bad) said = { text:t('st.partial'), warn:true };
    step(p, said);
    return { platform:p, error:said.bad || said.warn ? said.text : '' };
  }));
}

export function mountInfo(state) {
  const cards = {}, notes = {};
  let draft = {}, busy = false, timer, dirty = false, sureDelete;
  // The preset on screen and what the program has of it. What is typed is only ever saved to this one.
  let mine, base = {}, naming;

  for (const p of platforms) {
    const card = element('section', '', 'block channel');
    const head = element('div', '', 'row');
    const on = element('input');
    on.type = 'checkbox';
    const name = element('label', '', 'check grow');
    name.append(on, icon(p), element('b', p));
    const status = element('span', '', 'status');
    head.append(name, status);
    const category = element('input');
    category.maxLength = 140;
    const categoryRow = element('label');
    categoryRow.append(element('span'), category);
    const own = element('details');
    const override = element('input');
    override.maxLength = 300;
    own.append(element('summary'), override);
    const compare = element('dl');
    const issue = element('p', '', 'hint tone-warn');
    card.append(head);
    let broadcast;
    if (p === 'YouTube') {
      const row = element('label');
      broadcast = element('select');
      broadcast.onchange = () => { delete notes.YouTube; post('broadcast', { id:broadcast.value }); };
      row.append(element('span'), broadcast);
      card.append(row);
    }
    card.append(categoryRow, own, compare, issue);
    byId('channels').append(card);
    cards[p] = { card, on, status, category, categoryRow, own, override, compare, issue, broadcast };
    on.onchange = category.oninput = override.oninput = edited;
  }
  byId('game').oninput = byId('title').oninput = byId('presetName').oninput = edited;

  // Every field by its place in a preset: "title", "Kick.category"...
  const inputs = { name:byId('presetName'), game:byId('game'), title:byId('title') };
  for (const p of platforms) Object.assign(inputs, { [p + '.override']:cards[p].override, [p + '.category']:cards[p].category, [p + '.off']:cards[p].on });
  const keys = Object.keys(inputs);
  const value = k => k.endsWith('.off') ? !inputs[k].checked : inputs[k].value;
  const put = (k, v) => { if (value(k) === v) return; if (k.endsWith('.off')) inputs[k].checked = !v; else inputs[k].value = v; };
  const flat = p => Object.fromEntries(keys.map(k => { const [a, b] = k.split('.'); return [k, b ? p[a]?.[b] || (b === 'off' ? false : '') : p[a] || '']; }));
  const nested = values => {
    const p = {};
    for (const [k, v] of Object.entries(values)) { const [a, b] = k.split('.'); if (b) (p[a] ??= {})[b] = v; else p[a] = v; }
    return p;
  };

  const profile = () => state.layouts.profiles.find(p => p.id === mine);
  const saved = () => state.settings.presets[mine];
  const stored = () => flat(saved() || { name:profile()?.name, game:profile()?.name });
  function read() {
    const now = Object.fromEntries(keys.map(k => [k, value(k)]));
    now.name = profile()?.name || now.name.trim();
    return now;
  }
  function edited() {
    draft = nested(read());
    dirty = true;
    for (const p of platforms) delete notes[p];
    say('…');
    clearTimeout(timer);
    timer = setTimeout(store, 500);
    paint();
  }
  function say(text, bad = false) {
    byId('saved').textContent = text;
    byId('saved').classList.toggle('tone-bad', bad);
  }
  // Only what was changed here goes out, so another window's edits to the rest stay.
  function changed() {
    const now = read();
    return saved() ? Object.fromEntries(keys.filter(k => now[k] !== base[k]).map(k => [k, now[k]])) : now;
  }
  async function store() {
    clearTimeout(timer);
    if (!dirty) return true;
    const sent = changed(), to = mine;
    dirty = false;
    const r = await save({ presets:{ [to]:nested(sent) } });
    if (r.error) {
      dirty = true;
      say(why(r.error), true);
      return false;
    }
    Object.assign(base, sent);
    if (!dirty) say(t('info.saved'));
    return true;
  }
  // Everything typed is safe before another preset takes its place.
  async function settle() {
    while (dirty) if (!await store()) return false;
    return true;
  }
  addEventListener('pagehide', () => { if (dirty) fetch('/api/settings', { method:'PUT', keepalive:true, headers:{ 'Content-Type':'application/json' }, body:JSON.stringify({ presets:{ [mine]:nested(changed()) } }) }); });

  function load(id) {
    mine = id;
    disarm();
    base = stored();
    for (const k of keys) put(k, base[k]);
    for (const p of platforms) { cards[p].own.open = !!base[p + '.override']; delete notes[p]; }
    draft = nested(read());
    say('');
    if (naming !== mine) return;
    naming = null;
    list();
    byId('presetName').focus();
    byId('presetName').select();
  }
  // Another window's edits come in field by field, and never over one being changed here.
  function merge() {
    const next = stored(), now = read();
    for (const k of keys) if (now[k] === base[k] && next[k] !== base[k]) {
      put(k, next[k]);
      if (k.endsWith('.override') && next[k]) cards[k.split('.')[0]].own.open = true;
    }
    base = next;
    draft = nested(read());
  }
  function list() {
    const { presets } = state.settings;
    const active = state.layouts.active;
    const options = [new Option(t('info.manual'), 'manual')];
    for (const p of state.layouts.profiles) options.push(new Option(p.id === active ? t('info.active', { name:p.name }) : p.name, p.id));
    for (const [key, p] of Object.entries(presets)) {
      if (key !== 'manual' && !state.layouts.profiles.some(x => x.id === key)) options.push(new Option(p.name || p.game || key, key));
    }
    if (!options.some(o => o.value === mine)) options.push(new Option(byId('presetName').value || t('info.new.name'), mine));
    byId('preset').replaceChildren(...options);
    byId('preset').value = mine;
    byId('presetNameRow').hidden = mine === 'manual' || !!profile();
    byId('presetDelete').hidden = mine === 'manual' || !presets[mine];
  }

  function compareLine(box, label, text, className) {
    if (!text) return;
    const value = element('dd', text, className);
    value.dir = 'auto';
    box.append(element('dt', label), value);
  }
  function paint() {
    if (!state.live) return;
    const wanted = pending(draft, state);
    for (const row of rows(draft)) {
      const p = row.platform, c = cards[p], info = state.live.info[p];
      const s = state.live.platforms[p];
      const differs = wanted.some(w => w.platform === p) ? changes(row, info) : [];
      // Changed somewhere else since the last update here: "Updated" is no longer true.
      if (differs.length && notes[p] && !notes[p].busy && !notes[p].bad) delete notes[p];
      const note = notes[p];
      const word = row.off ? 'off' : s.connected === false ? 'offline' : row.issue ? 'issue' : differs.length ? 'change' : 'same';
      c.status.textContent = note?.text || (word === 'same' && !info ? '' : t('st.' + word));
      c.status.className = 'status ' + (note ? (note.bad ? 'bad' : note.warn ? 'warn' : note.busy ? '' : 'ok') : ['change', 'issue'].includes(word) ? 'warn' : '');
      c.card.classList.toggle('off', row.off);
      const both = v => [v?.category, v?.title].filter(Boolean).join(' · ');
      c.compare.replaceChildren();
      compareLine(c.compare, t('info.now'), both(info) || (p === 'Kick' ? t('info.kick') : ''), 'now-value');
      if (differs.length && !row.off) compareLine(c.compare, t('info.next'), differs.slice().reverse().map(f => row[f]).join(' · '), 'next-value');
      c.issue.textContent = row.issue ? t('issue.' + row.issue, { platform:p }) : '';
      c.issue.hidden = !row.issue || row.off;
      c.category.placeholder = p === 'YouTube' ? t('info.category.keep') : (draft.game || '').trim() || t('info.category.keep');
    }
    const youtube = cards.YouTube.broadcast;
    const when = b => b.start && !Number.isNaN(Date.parse(b.start)) ? new Date(b.start).toLocaleString([], { weekday:'short', hour:'2-digit', minute:'2-digit' }) : '';
    youtube.replaceChildren(new Option(state.broadcasts.length ? t('info.broadcast.pick') : t('info.broadcast.none'), ''),
      ...state.broadcasts.map(b => new Option([b.title, when(b), b.privacy].filter(Boolean).join(' · '), b.id)));
    youtube.value = state.live.broadcast;
    youtube.disabled = !state.broadcasts.length;
    const ready = state.bot.state === 'online' && state.bot.action === 'ready';
    byId('update').disabled = busy || !ready || !wanted.length;
    const fix = !wanted.length && rows(draft).some(r => r.issue && !r.off);
    byId('update').textContent = !ready && state.bot.state !== 'online' ? t('ban.offline') : fix ? t('info.update.fix') : wanted.length === 1 ? t('info.update.1', { platform:wanted[0].platform }) : t(wanted.length ? 'info.update' : 'info.update.0', { n:wanted.length });
  }

  byId('update').onclick = async () => {
    if (busy) return;
    busy = true;
    for (const p of platforms) delete notes[p];
    await store();
    await runUpdate(state, draft, (p, said) => { notes[p] = said; paint(); });
    if (mine === state.layouts.active) post('handled', { profile:mine });
    busy = false;
    paint();
  };
  byId('recheck').onclick = async () => {
    for (const p of platforms) delete notes[p];
    post('bot', { do:'refresh' });
    await Promise.all(['Twitch', 'YouTube'].map(platform => call({ operation:'read', platform, broadcast:platform === 'YouTube' ? state.live.broadcast : '' })));
    paint();
  };
  byId('insert').onclick = event => {
    event.preventDefault();
    const title = byId('title');
    title.setRangeText('{game}', title.selectionStart, title.selectionEnd, 'end');
    title.focus();
    edited();
  };
  const refused = r => { byId('preset').value = mine; toast(t('info.kept', { why:why(r.error) }), 'bad'); };
  const unsaved = () => { byId('preset').value = mine; toast(t('info.kept', { why:byId('saved').textContent }), 'bad'); };
  byId('preset').onchange = async () => {
    const next = byId('preset').value;
    if (!await settle()) return unsaved();
    const r = await save({ preset:next });
    if (r.error) refused(r);
  };
  byId('presetNew').onclick = async () => {
    if (!await settle()) return unsaved();
    const next = crypto.randomUUID();
    naming = next;
    const r = await save({ preset:next, presets:{ [next]:{ ...draft, name:t('info.new.name') } } });
    if (r.error) { naming = null; refused(r); }
  };
  // The first press asks, and only about the preset that was on screen then.
  function disarm() {
    clearTimeout(sureDelete);
    delete byId('presetDelete').dataset.sure;
    byId('presetDelete').textContent = t('info.delete');
  }
  byId('presetDelete').onclick = async () => {
    const b = byId('presetDelete');
    if (!b.dataset.sure) {
      b.dataset.sure = '1';
      const name = profile()?.name || byId('presetName').value.trim() || t('info.new.name');
      b.textContent = t('info.delete.sure', { name:name.length > 30 ? name.slice(0, 29) + '…' : name });
      sureDelete = setTimeout(disarm, 4000);
      return;
    }
    disarm();
    clearTimeout(timer);
    const kept = dirty;
    dirty = false;
    const r = await save({ preset:'manual', presets:{ [mine]:null } });
    if (r.error) { dirty = kept; refused(r); }
  };

  async function sync() {
    const next = state.settings.preset || 'manual';
    if (next !== mine) {
      // Picked in another window: what was typed here is saved first, or stays on screen if it can't be.
      if (mine && dirty && !await settle()) return list();
      if ((state.settings.preset || 'manual') !== next) return;
      dirty = false;
      load(next);
    } else merge();
    list();
    paint();
  }
  return {
    words() {
      disarm();
      for (const p of platforms) {
        const c = cards[p];
        c.categoryRow.firstElementChild.textContent = t('info.category');
        c.own.firstElementChild.textContent = t('info.own', { platform:p });
        c.override.placeholder = t('info.own.none');
        c.override.setAttribute('aria-label', t('info.own', { platform:p }));
        c.on.setAttribute('aria-label', t('info.include', { platform:p }));
        if (c.broadcast) c.broadcast.previousElementSibling.textContent = t('info.broadcast');
      }
    },
    change(what) { if (['hello', 'settings', 'layouts'].includes(what)) sync(); else if (['live', 'bot', 'broadcasts'].includes(what)) paint(); }
  };
}
