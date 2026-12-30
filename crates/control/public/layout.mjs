// Where each panel of the Live page goes. Sizes are shares, so a layout fits any window.
export const names = ['chat', 'activity', 'info', 'tools'];
const smallest = { chat:[290, 220], activity:[210, 90], info:[290, 140], tools:[230, 100] };

export const initial = () => ({
  cols:[{ w:1.25, panes:['chat'] }, { w:1, panes:['info'] }, { w:.75, panes:['activity', 'tools'] }],
  h:{ chat:1, info:1, activity:.8, tools:1 }, off:[]
});

// Saved layouts come from the browser: keep what makes sense, and never lose a panel.
export function normalize(saved) {
  const size = v => Number.isFinite(v) && v > 0 ? v : 1;
  const start = initial(), seen = new Set();
  const fresh = p => names.includes(p) && !seen.has(p) && !!seen.add(p);
  const cols = (Array.isArray(saved?.cols) ? saved.cols : [])
    .map(c => ({ w:size(c?.w), panes:(Array.isArray(c?.panes) ? c.panes : []).filter(fresh) })).filter(c => c.panes.length);
  if (!cols.length) return start;
  cols.at(-1).panes.push(...names.filter(fresh));
  const off = names.filter(n => Array.isArray(saved.off) && saved.off.includes(n));
  return { cols, h:Object.fromEntries(names.map(n => [n, size(saved.h?.[n] ?? start.h[n])])), off:off.length < names.length ? off : [] };
}

const shown = (l, col) => col.panes.filter(p => !l.off.includes(p));
const columns = l => l.cols.filter(c => shown(l, c).length);
const add = list => list.reduce((a, b) => a + b, 0);

// Splits a length by shares without making anything smaller than its minimum.
function share(weights, least, total) {
  if (add(least) >= total) return least.map(m => m * total / add(least));
  const fixed = new Set();
  for (;;) {
    const room = total - add(least.filter((_, i) => fixed.has(i)));
    const sum = add(weights.filter((_, i) => !fixed.has(i)));
    const sizes = weights.map((w, i) => fixed.has(i) ? least[i] : w / sum * room);
    const small = sizes.findIndex((s, i) => !fixed.has(i) && s < least[i]);
    if (small < 0) return sizes;
    fixed.add(small);
  }
}
const widths = (l, cols, W, gap) => share(cols.map(c => c.w), cols.map(c => Math.max(...shown(l, c).map(p => smallest[p][0]))), W - gap * (cols.length - 1));
const heights = (l, list, H, gap) => share(list.map(p => l.h[p]), list.map(p => smallest[p][1]), H - gap * (list.length - 1));

export function place(l, W, H, gap) {
  const cols = columns(l), wide = widths(l, cols, W, gap), panes = {}, gutters = [];
  let x = 0;
  cols.forEach((col, i) => {
    const list = shown(l, col), tall = heights(l, list, H, gap);
    let y = 0;
    list.forEach((p, j) => {
      panes[p] = { x, y, w:wide[i], h:tall[j] };
      y += tall[j];
      if (j < list.length - 1) gutters.push({ dir:'row', col:i, at:j, x, y, w:wide[i], h:gap, part:tall[j] / (tall[j] + tall[j + 1]) });
      y += gap;
    });
    x += wide[i];
    if (i < cols.length - 1) gutters.push({ dir:'col', at:i, x, y:0, w:gap, h:H, part:wide[i] / (wide[i] + wide[i + 1]) });
    x += gap;
  });
  return { panes, gutters };
}

// Moves the line between two neighbours by some pixels. The rest keeps its size.
export function resize(l, g, by, W, H, gap) {
  const next = structuredClone(l), cols = columns(next), col = cols[g.dir === 'col' ? 0 : g.col];
  const list = g.dir === 'col' ? cols : shown(next, col);
  const sizes = g.dir === 'col' ? widths(next, cols, W, gap) : heights(next, list, H, gap);
  const least = list.map(i => g.dir === 'col' ? Math.max(...shown(next, i).map(p => smallest[p][0])) : smallest[i][1]);
  const get = i => g.dir === 'col' ? i.w : next.h[i], set = (i, v) => { if (g.dir === 'col') i.w = v; else next.h[i] = v; };
  const [a, b] = [g.at, g.at + 1], both = sizes[a] + sizes[b];
  const low = Math.min(least[a], sizes[a]), high = both - Math.min(least[b], sizes[b]);
  sizes[a] = Math.min(high, Math.max(low, by === 'even' ? both / 2 : sizes[a] + by));
  sizes[b] = both - sizes[a];
  const unit = add(list.map(get)) / add(sizes);
  list.forEach((i, n) => set(i, sizes[n] * unit));
  return next;
}

export function toggle(l, name) {
  const off = l.off.includes(name) ? l.off.filter(n => n !== name) : [...l.off, name];
  return off.length < names.length ? { ...l, off } : l;
}

// target: { side:'left' | 'right' | 'above' | 'below', of:panel }
export function move(l, name, { side, of }) {
  if (name === of && ['above', 'below'].includes(side)) return l;
  const next = structuredClone(l);
  const from = next.cols.find(c => c.panes.includes(name));
  if (name === of && from.panes.length === 1) return l;
  let to = next.cols.find(c => c.panes.includes(of));
  from.panes = from.panes.filter(p => p !== name);
  if (side === 'above' || side === 'below') {
    to.panes.splice(to.panes.indexOf(of) + (side === 'below' ? 1 : 0), 0, name);
    next.h[name] = next.h[of];
  } else {
    let w = from.w;
    if (from.panes.length) w = to.w /= 2;
    next.cols.splice(next.cols.indexOf(to) + (side === 'right' ? 1 : 0), 0, { w, panes:[name] });
  }
  next.cols = next.cols.filter(c => c.panes.length);
  return next;
}

// What a panel dropped at this point would do: the edges of a panel make a new column, the rest goes above or below it.
export function target(l, panes, name, x, y) {
  const hit = Object.entries(panes).find(([, r]) => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h);
  if (!hit) return null;
  const [of, r] = hit, edge = Math.min(80, r.w / 4);
  const side = x < r.x + edge ? 'left' : x > r.x + r.w - edge ? 'right' : y < r.y + r.h / 2 ? 'above' : 'below';
  if (JSON.stringify(move(l, name, { side, of }).cols.map(c => c.panes)) === JSON.stringify(l.cols.map(c => c.panes))) return null;
  const half = side === 'left' || side === 'right';
  return { side, of, x:side === 'right' ? r.x + r.w / 2 : r.x, y:side === 'below' ? r.y + r.h / 2 : r.y, w:half ? r.w / 2 : r.w, h:half ? r.h : r.h / 2 };
}

// The same from the keyboard: up and down inside the column, left and right out of it and into the next one.
export function nudge(l, name, key) {
  const cols = columns(l), at = cols.findIndex(c => c.panes.includes(name));
  if (at < 0) return l;
  const list = shown(l, cols[at]), row = list.indexOf(name), by = key === 'ArrowUp' || key === 'ArrowLeft' ? -1 : 1;
  if (key === 'ArrowUp' || key === 'ArrowDown') return list[row + by] ? move(l, name, { side:by < 0 ? 'above' : 'below', of:list[row + by] }) : l;
  if (list.length > 1) return move(l, name, { side:by < 0 ? 'left' : 'right', of:name });
  const beside = cols[at + by];
  return beside ? move(l, name, { side:'below', of:shown(l, beside).at(-1) }) : l;
}
