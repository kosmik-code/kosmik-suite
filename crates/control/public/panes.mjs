import { t } from './i18n.mjs';
import { initial, move, names, normalize, nudge, place, resize, target, toggle } from './layout.mjs';
import { button, byId, element } from './ui.mjs';

const GAP = 12, PAD = 14;
const read = key => { try { return JSON.parse(localStorage.getItem(key)); } catch { return null; } };
const keep = (key, value) => { try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* This visit only. */ } };

// The panels of the Live page. Wide: they can be shown, hidden, resized and moved.
// In a dock or a narrow window: activity over the chat with a movable line between them.
export function mountPanes(changed) {
  const area = byId('workspace');
  const boxes = { chat:document.querySelector('.chat-side'), activity:byId('activity'), info:byId('info'), tools:document.querySelector('.side') };
  let layout = normalize(read('kosmik.layout.v1'));
  const saved = read('kosmik.layout.dock');
  const dock = { size:Number.isFinite(saved?.size) ? saved.size : 20, off:Array.isArray(saved?.off) ? saved.off : [] };
  let spots = { panes:{}, gutters:[] }, waiting = 0;

  const together = () => document.body.classList.contains('together');
  const showing = name => !(together() ? layout.off : dock.off).includes(name);
  const room = () => [area.clientWidth - PAD * 2, area.clientHeight - PAD * 2, GAP];
  const set = (el, r) => Object.assign(el.style, { left:r.x + PAD + 'px', top:r.y + PAD + 'px', width:r.w + 'px', height:r.h + 'px' });

  function arrange() {
    const wide = together();
    for (const n of names) boxes[n].classList.toggle('pane-off', !showing(n) && (wide || n === 'activity'));
    document.body.classList.toggle('no-tools', !wide && !showing('tools'));
    split.hidden = wide || !showing('activity');
    boxes.activity.style.flexBasis = dock.size + '%';
    split.setAttribute('aria-valuenow', Math.round(dock.size));
    if (!wide) {
      for (const n of names) for (const k of ['left', 'top', 'width', 'height']) boxes[n].style[k] = '';
      for (const g of area.querySelectorAll('.gutter')) g.hidden = true;
      return;
    }
    const size = room();
    if (size[0] <= 0 || size[1] <= 0) return;
    spots = place(layout, ...size);
    for (const n of names) if (spots.panes[n]) set(boxes[n], spots.panes[n]);
    // The same elements are used again, so the one being dragged stays alive.
    const lines = [...area.querySelectorAll('.gutter')];
    while (lines.length < spots.gutters.length) lines.push(gutter(lines.length));
    lines.forEach((el, i) => {
      const g = spots.gutters[i];
      el.hidden = !g;
      if (!g) return;
      set(el, g);
      el.classList.toggle('row-line', g.dir === 'row');
      el.setAttribute('aria-orientation', g.dir === 'row' ? 'horizontal' : 'vertical');
      el.setAttribute('aria-valuenow', Math.round(g.part * 100));
    });
  }
  function use(next, final = true) {
    layout = next;
    arrange();
    if (final) { keep('kosmik.layout.v1', layout); views(); changed(); }
  }

  // Dragging with the pointer; Escape puts things back.
  function drag(el, { start, moved, end }) {
    el.addEventListener('pointerdown', event => {
      if (event.button || (start && !start(event))) return;
      const from = [event.clientX, event.clientY];
      el.setPointerCapture(event.pointerId);
      const go = e => moved(e.clientX - from[0], e.clientY - from[1], e);
      const stop = done => {
        el.removeEventListener('pointermove', go);
        el.removeEventListener('pointerup', up);
        el.removeEventListener('pointercancel', cancel);
        removeEventListener('keydown', key, true);
        if (el.hasPointerCapture(event.pointerId)) el.releasePointerCapture(event.pointerId);
        end(done);
      };
      const up = () => stop(true), cancel = () => stop(false);
      const key = e => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); stop(false); } };
      el.addEventListener('pointermove', go);
      el.addEventListener('pointerup', up);
      el.addEventListener('pointercancel', cancel);
      addEventListener('keydown', key, true);
    });
  }
  function line(className) {
    const el = element('div', '', className);
    el.tabIndex = 0;
    el.setAttribute('role', 'separator');
    el.setAttribute('aria-valuemin', 0);
    el.setAttribute('aria-valuemax', 100);
    return el;
  }
  function gutter(i) {
    const el = line('gutter');
    const label = () => { el.title = t('pane.size'); el.setAttribute('aria-label', el.title); };
    label();
    let before;
    const along = (dx, dy) => spots.gutters[i].dir === 'row' ? dy : dx;
    drag(el, {
      start:() => { before = layout; el.classList.add('held'); return true; },
      moved:(dx, dy) => use(resize(before, spots.gutters[i], along(dx, dy), ...room()), false),
      end:done => { el.classList.remove('held'); use(done ? layout : before); }
    });
    el.ondblclick = () => use(resize(layout, spots.gutters[i], 'even', ...room()));
    el.onkeydown = e => {
      const by = { ArrowLeft:[-24, 0], ArrowRight:[24, 0], ArrowUp:[0, -24], ArrowDown:[0, 24] }[e.key];
      if (!by || !along(...by)) return;
      e.preventDefault();
      use(resize(layout, spots.gutters[i], along(...by), ...room()));
    };
    area.append(el);
    return el;
  }

  // The line between activity and chat in a dock.
  const split = line('split');
  split.setAttribute('aria-orientation', 'horizontal');
  boxes.activity.after(split);
  const dockSize = v => { dock.size = Math.min(70, Math.max(8, v)); arrange(); };
  let was;
  drag(split, {
    start:() => { was = dock.size; split.classList.add('held'); return true; },
    moved:(_, dy) => dockSize(was + dy / byId('live').clientHeight * 100),
    end:done => { split.classList.remove('held'); if (!done) dockSize(was); keep('kosmik.layout.dock', dock); }
  });
  split.onkeydown = e => {
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
    e.preventDefault();
    dockSize(dock.size + (e.key === 'ArrowUp' ? -4 : 4));
    keep('kosmik.layout.dock', dock);
  };

  // Moving a panel by its title.
  const drop = element('div', '', 'drop');
  drop.hidden = true;
  area.append(drop);
  for (const grip of document.querySelectorAll('.grip')) {
    const name = grip.dataset.pane;
    let goal = null, moving = false;
    drag(grip, {
      start:together,
      moved:(dx, dy, e) => {
        if (!moving && Math.hypot(dx, dy) < 6) return;
        moving = true;
        document.body.classList.add('moving');
        boxes[name].classList.add('lifted');
        const box = area.getBoundingClientRect();
        goal = target(layout, spots.panes, name, e.clientX - box.left - PAD, e.clientY - box.top - PAD);
        drop.hidden = !goal;
        if (goal) set(drop, goal);
      },
      end:done => {
        const to = goal;
        goal = null;
        moving = false;
        drop.hidden = true;
        document.body.classList.remove('moving');
        boxes[name].classList.remove('lifted');
        if (done && to) use(move(layout, name, to));
      }
    });
    grip.onkeydown = e => {
      if (!together() || !/^Arrow/.test(e.key)) return;
      e.preventDefault();
      use(nudge(layout, name, e.key));
    };
  }
  for (const b of document.querySelectorAll('.shut')) b.onclick = () => flip(b.dataset.pane);

  function flip(name) {
    if (together()) return use(toggle(layout, name));
    dock.off = dock.off.includes(name) ? dock.off.filter(n => n !== name) : [...dock.off, name];
    keep('kosmik.layout.dock', dock);
    arrange();
    views();
    changed();
  }
  function views() {
    const box = byId('views'), wide = together();
    const had = box.contains(document.activeElement) && document.activeElement.dataset.pane;
    const list = wide ? names : ['activity', 'tools'];
    const alone = wide && layout.off.length === names.length - 1;
    box.replaceChildren(...list.map(n => {
      const on = showing(n);
      const b = button(t('pane.' + n), () => flip(n), 'lamp');
      b.dataset.pane = n;
      b.setAttribute('aria-pressed', String(on));
      b.title = t(on ? 'pane.on' : 'pane.off');
      b.disabled = on && alone;
      if (n === 'activity' && !on && waiting) b.append(' ', element('b', String(waiting), 'num'));
      return b;
    }));
    if (wide && JSON.stringify(layout) !== JSON.stringify(initial())) box.append(button(t('pane.reset'), () => use(initial()), 'link'));
    if (had) box.querySelector('[data-pane="' + had + '"]')?.focus();
    for (const b of document.querySelectorAll('.shut')) { b.title = t('pane.hide'); b.setAttribute('aria-label', b.title); b.disabled = alone; }
    for (const g of document.querySelectorAll('.grip')) { g.title = wide ? t('pane.move') : ''; g.tabIndex = wide ? 0 : -1; }
    for (const s of [split, ...area.querySelectorAll('.gutter')]) { s.title = t(s === split ? 'pane.split' : 'pane.size'); s.setAttribute('aria-label', s.title); }
  }
  new ResizeObserver(arrange).observe(area);

  return {
    showing, together,
    show(name) { if (!showing(name)) flip(name); },
    waiting(n) { if (n !== waiting) { waiting = n; if (!showing('activity')) views(); } },
    refresh() { arrange(); views(); }
  };
}
