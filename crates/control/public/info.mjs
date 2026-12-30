import { post, save } from './client.mjs';
import { t, why } from './i18n.mjs';
import { changes, pending, platforms, rows, update } from './publish.mjs';
import { button, byId, element, icon } from './ui.mjs';

export const currentPreset = state => state.settings.presets[state.settings.preset];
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
    const said = resultText(p, result);
    step(p, said);
    return { platform:p, error:said.bad ? said.text : '' };
  }));
}

export function mountInfo(state) {
  const cards = {}, notes = {};
  let draft = {}, busy = false, timer, dirty = false, sureDelete;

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

  const id = () => state.settings.preset || 'manual';
  const profile = () => state.layouts.profiles.find(p => p.id === id());
  function read() {
    const p = { name:profile()?.name || byId('presetName').value.trim(), game:byId('game').value, title:byId('title').value };
    for (const x of platforms) p[x] = { override:cards[x].override.value, category:cards[x].category.value, off:!cards[x].on.checked };
    return p;
  }
  function edited() {
    draft = read();
    dirty = true;
    for (const p of platforms) delete notes[p];
    byId('saved').textContent = '…';
    clearTimeout(timer);
    timer = setTimeout(store, 500);
    paint();
  }
  async function store() {
    clearTimeout(timer);
    if (!dirty) return;
    dirty = false;
    const r = await save({ presets:{ [id()]:draft } });
    if (r.error) dirty = true;
    byId('saved').textContent = r.error ? why(r.error) : t('info.saved');
    byId('saved').classList.toggle('tone-bad', !!r.error);
  }
  addEventListener('pagehide', () => { if (dirty) fetch('/api/settings', { method:'PUT', keepalive:true, headers:{ 'Content-Type':'application/json' }, body:JSON.stringify({ presets:{ [id()]:draft } }) }); });

  function load() {
    const p = currentPreset(state) || { name:profile()?.name || '', game:profile()?.name || '', title:'' };
    byId('presetName').value = p.name || '';
    byId('game').value = p.game || '';
    byId('title').value = p.title || '';
    for (const x of platforms) {
      const own = p[x] || {};
      cards[x].on.checked = !own.off;
      cards[x].category.value = own.category || '';
      cards[x].override.value = own.override || '';
      cards[x].own.open = !!own.override;
    }
    draft = read();
    byId('saved').textContent = '';
  }
  function list() {
    const { presets } = state.settings;
    const active = state.layouts.active;
    const options = [new Option(t('info.manual'), 'manual')];
    for (const p of state.layouts.profiles) options.push(new Option(p.id === active ? t('info.active', { name:p.name }) : p.name, p.id));
    for (const [key, p] of Object.entries(presets)) {
      if (key !== 'manual' && !state.layouts.profiles.some(x => x.id === key)) options.push(new Option(p.name || p.game || key, key));
    }
    if (!options.some(o => o.value === id())) options.push(new Option(byId('presetName').value || t('info.new.name'), id()));
    byId('preset').replaceChildren(...options);
    byId('preset').value = id();
    byId('presetNameRow').hidden = id() === 'manual' || !!profile();
    byId('presetDelete').hidden = id() === 'manual' || !presets[id()];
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
      const word = row.off ? 'off' : s.connected === false ? 'offline' : differs.length ? 'change' : 'same';
      c.status.textContent = note?.text || (word === 'same' && !info ? '' : t('st.' + word));
      c.status.className = 'status ' + (note ? (note.bad ? 'bad' : note.busy ? '' : 'ok') : word === 'change' ? 'warn' : '');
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
    byId('update').textContent = !ready && state.bot.state !== 'online' ? t('ban.offline') : wanted.length === 1 ? t('info.update.1', { platform:wanted[0].platform }) : t(wanted.length ? 'info.update' : 'info.update.0', { n:wanted.length });
  }

  byId('update').onclick = async () => {
    if (busy) return;
    busy = true;
    for (const p of platforms) delete notes[p];
    await store();
    await runUpdate(state, draft, (p, said) => { notes[p] = said; paint(); });
    if (id() === state.layouts.active) post('handled', { profile:id() });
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
  byId('preset').onchange = async () => {
    const next = byId('preset').value;
    await store();
    for (const p of platforms) delete notes[p];
    save({ preset:next });
  };
  byId('presetNew').onclick = async () => {
    await store();
    const next = crypto.randomUUID();
    await save({ preset:next, presets:{ [next]:{ ...draft, name:t('info.new.name') } } });
    byId('presetName').focus();
    byId('presetName').select();
  };
  byId('presetDelete').onclick = () => {
    const b = byId('presetDelete');
    if (!b.dataset.sure) {
      b.dataset.sure = '1';
      b.textContent = t('info.delete.sure');
      clearTimeout(sureDelete);
      sureDelete = setTimeout(() => { delete b.dataset.sure; b.textContent = t('info.delete'); }, 4000);
      return;
    }
    dirty = false;
    clearTimeout(timer);
    save({ preset:'manual', presets:{ [id()]:null } });
  };

  let loaded;
  function sync() {
    const now = id() + JSON.stringify(currentPreset(state) || null);
    // Another dock's edits come in, but never over what is being typed here.
    if (now !== loaded && !dirty && !(loaded?.startsWith(id()) && byId('info').contains(document.activeElement) && document.activeElement.matches('input:not([type=checkbox])'))) load();
    loaded = now;
    list();
    paint();
  }
  return {
    words() {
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
