import { post } from './client.mjs';
import { kindOf } from './design.mjs';
import { t, why } from './i18n.mjs';
import { button, element, toast } from './ui.mjs';

const screens = ['starting', 'brb', 'ending'];
// "Add to OBS": pick a scene and the overlays it should have. Nothing is added before pressing Add.
// groups() are the overlays with their copies, nameOf(id) what they are called.
export function mountObs({ groups, size, nameOf }) {
  const nameFor = key => {
    const [id, option] = key.split('?'), value = option?.split('=')[1];
    return !value ? nameOf(id) : kindOf(id) !== 'screen' ? nameOf(id) + ' ' + value : t('screen.' + value) + (id === 'screen' ? '' : ' · ' + nameOf(id));
  };
  const reason = r => t('obs.failed', { why:why(r.error) });

  const item = key => ({ key, name:'Kosmik · ' + nameFor(key), size:size(key.split('?')[0]) });
  const put = (scene, keys) => post('obs', { do:'add', scene, items:keys.map(item) });

  async function open(key) {
    const obs = await post('obs', { do:'look' });
    if (obs.error) return toast(reason(obs), 'bad');
    const dialog = element('dialog', '', 'dialog obs');
    const scene = element('select'), note = element('p', '', 'hint tone-warn'), list = element('div', '', 'obs-list');
    for (const s of obs.scenes) scene.add(new Option(s, s));
    scene.value = obs.current;
    const label = element('label');
    label.append(element('span', t('obs.scene')), scene);
    // A toast would be under the dialog.
    const fail = r => { note.textContent = reason(r); note.hidden = false; };
    const picked = new Set([key]);
    const go = button('', add, 'primary');

    function draw() {
      const has = obs.has[scene.value] || [];
      note.textContent = obs.busy && scene.value === obs.program ? t('obs.onair') : '';
      note.hidden = !note.textContent;
      list.replaceChildren();
      for (const [group, kinds] of groups()) {
        const box = element('section');
        box.append(element('h3', t('cat.' + group)));
        for (const kind of kinds) {
          const keys = kindOf(kind) === 'screen' ? screens.map(s => kind + '?id=' + s) : key.startsWith('chat?') && kind === 'chat' ? ['chat', key] : [kind];
          for (const k of keys) {
            const row = element('div', '', 'obs-row'), name = element('label', '', 'check'), box2 = element('input');
            const there = has.includes(k);
            box2.type = 'checkbox';
            box2.value = k;
            box2.disabled = there;
            box2.checked = there || picked.has(k);
            box2.onchange = () => { if (box2.checked) picked.add(k); else picked.delete(k); count(); };
            name.append(box2, element('span', nameFor(k)));
            row.append(name);
            const want = size(kind), odd = there && obs.sources.find(s => s.key === k && s.size.join() !== want.join());
            if (odd) {
              const b = button(t('obs.use', { w:want[0], h:want[1] }), async () => {
                const r = await post('obs', { do:'resize', key:k, to:want, reset:true });
                if (r.error) return fail(r);
                for (const s of obs.sources) if (s.key === k) s.size = want;
                draw();
              }, 'small');
              b.title = t('obs.fit', { w:odd.size[0], h:odd.size[1] });
              row.append(b);
            } else if (there) row.append(element('span', t('obs.there'), 'hint'));
            box.append(row);
          }
        }
        list.append(box);
      }
      count();
    }
    const wanted = () => [...picked].filter(k => !(obs.has[scene.value] || []).includes(k));
    function count() { const n = wanted().length; go.textContent = n > 1 ? t('obs.go.n', { n }) : t('obs.go'); go.disabled = !n; }
    async function add() {
      go.disabled = true;
      const r = await put(scene.value, wanted());
      if (r.error) { fail(r); go.disabled = false; return; }
      dialog.close();
      // Most overlays are empty until something happens. Examples make them visible while they are moved.
      const shown = await post('obs', { do:'samples' });
      toast(t(shown.error ? 'obs.added.live' : 'obs.added', { scene:r.scene }));
    }
    scene.onchange = draw;
    const buttons = element('div', '', 'row');
    buttons.append(go, button(t('close'), () => dialog.close()));
    dialog.append(element('h2', t('obs.add')), label, note, list, element('p', t('obs.about'), 'hint'), buttons);
    dialog.onclose = () => dialog.remove();
    document.body.append(dialog);
    draw();
    dialog.showModal();
  }
  return { open, put };
}
