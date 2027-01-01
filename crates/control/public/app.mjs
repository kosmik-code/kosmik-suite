import { mountAnnounce } from './announce.mjs';
import { connect, save } from './client.mjs';
import { initialLanguage, language, setLanguage, t, translate } from './i18n.mjs';
import { mountInfo } from './info.mjs';
import { mountLive } from './live.mjs';
import { mountPanes } from './panes.mjs';
import { mountOverlays } from './overlays.mjs';
import { mountSetup } from './setup.mjs';
import { mountSpeech } from './speech.mjs';
import { platforms } from './publish.mjs';
import { byId } from './ui.mjs';

const dock = location.pathname.startsWith('/dock');
document.body.classList.toggle('dock', dock);
if (location.pathname === '/dock/info') document.body.classList.add('single');

setLanguage(initialLanguage());
let pages = [];
const all = (name, ...args) => { for (const page of pages) page[name]?.(...args); };
const state = connect({
  change(what, s, detail) {
    if (what === 'hello') importDrafts(s);
    all('change', what, detail);
  },
  item: m => all('item', m),
  remove: (keys, why) => all('remove', keys, why),
  link(online) { byId('offline').hidden = online; }
});

const names = ['live', 'info', 'overlays', 'speech', 'discord', 'setup'];
// With room for it, Stream info is a panel beside the chat instead of a tab.
const wide = matchMedia('(min-width:1100px)');
const together = () => wide.matches && !dock;
export function go(name) {
  if (name === 'info' && together()) { panes.show('info'); byId(state.settings?.preset && byId('title').value ? 'title' : 'game').focus(); return; }
  location.hash = name;
}
function navigate() {
  // #chat and #stream are the addresses of the first preview.
  const asked = { chat:'live', stream:'info' }[location.hash.slice(1)] || location.hash.slice(1);
  const fallback = location.pathname === '/dock/info' ? 'info' : 'live';
  let name = names.includes(asked) ? asked : fallback;
  if (together() && name === 'info') name = 'live';
  for (const id of names) byId(id).hidden = id !== name && !(id === 'info' && name === 'live' && together());
  byId('workspace').hidden = byId('live').hidden && byId('info').hidden;
  document.body.classList.toggle('together', together());
  document.body.dataset.page = name;
  for (const a of document.querySelectorAll('nav a')) {
    a.classList.toggle('active', a.hash === '#' + name);
    if (a.hash === '#' + name) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current');
  }
  panes.refresh();
  all('shown', name);
}

function words() {
  translate();
  KosmikUI.mountLooks(byId('looks'), { studio:'Studio', daylight:'Daylight', pixel:'Pixel' });
  for (const b of byId('langs').children) b.classList.toggle('active', b.dataset.lang === language());
  panes.refresh();
  all('words');
  if (state.ready) all('change', 'hello');
}
for (const b of byId('langs').children) b.onclick = () => { setLanguage(b.dataset.lang, true); words(); };

// The first preview kept drafts in each browser. Bring over any the program doesn't have yet, once.
function importDrafts(s) {
  try {
    if (localStorage.getItem('kosmik.control.imported')) return;
    const presets = {};
    for (const key of Object.keys(localStorage)) {
      if (!key.startsWith('kosmik.control.v1:')) continue;
      const id = key.slice(18) || 'manual';
      const old = JSON.parse(localStorage.getItem(key));
      if (!old || s.settings.presets[id]) continue;
      presets[id] = { name:s.layouts.profiles.find(p => p.id === id)?.name || old.game || '', game:old.game, title:old.title };
      for (const p of platforms) presets[id][p] = old[p] || {};
    }
    const finish = r => { if (!r.error) localStorage.setItem('kosmik.control.imported', '1'); };
    if (Object.keys(presets).length) save({ presets }).then(finish); else finish({});
  } catch { /* Storage is optional. */ }
}

const panes = mountPanes(() => all('arranged'));
const overlays = mountOverlays(state);
pages = [mountLive(state, go, panes, overlays.obs), mountInfo(state), overlays, mountSpeech(state, overlays.obs), mountAnnounce(state), mountSetup(state)];
words();
addEventListener('hashchange', navigate);
wide.onchange = navigate;
navigate();
