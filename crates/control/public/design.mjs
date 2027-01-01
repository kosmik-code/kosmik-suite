// What can be changed about how an overlay looks, shared by the overlays themselves and their editor.
import { contrast, css, mix, parse } from './color.mjs';

export const kindOf = id => id.split('-')[0];

// The pieces of each overlay that can have their own letters and colour.
export const parts = {
  chat:{ name:'.who .name', body:'.body', event:'.what', icon:'.who > .mark', photo:'.photo', badge:'.chat-badge' },
  featured:{ name:'header .name', body:'.body', event:'header .what', icon:'header .mark' },
  poll:{ title:'h1', body:'.option .text', label:'.option b', number:'.option .percent', second:'footer', bar:'.option i' },
  emotes:{},
  alert:{ name:'header .name', event:'.words > .what', body:'.body', icon:'.mark' },
  goal:{ label:'.goal-name', number:'.goal-row b', second:'.goal-row small', bar:'.bar' },
  latest:{ label:'.kicker', name:'.person bdi', second:'.person small', icon:'.mark' },
  song:{ title:'.words > .title', second:'.artist', art:'.art', bar:'.bar' },
  topic:{ label:'.kicker', title:'.topic-text' },
  counter:{ label:'.kicker', number:'.count b' },
  timer:{ label:'.kicker', number:'.digits' },
  title:{ label:'.kicker', title:'.title-text' },
  uptime:{ label:'.kicker', number:'.digits' },
  clock:{ label:'.kicker', number:'.digits', second:'.date', body:'.link bdi', icon:'.link .mark' },
  viewers:{ number:'.total b', second:'.each .num', icon:'.each .mark' },
  links:{ body:'.link bdi', icon:'.link .mark' },
  screen:{ label:'.kicker', title:'.headline', second:'.second', body:'.panel .line', number:'.left' },
  credits:{ title:'.headline', second:'.second', label:'.kicker', name:'.person bdi', icon:'.person .mark' },
  camera:{ name:'.plate-name', second:'.plate-line' },
  speech:{ name:'.name', body:'.said', icon:'.mark' }
};
export const typeOf = part => ['icon', 'badge', 'art', 'photo'].includes(part) ? 'picture' : part === 'bar' ? 'bar' : 'text';

// What a copy of an overlay has for itself. store.rs has the same list. The rest is one for all.
export const keeps = {
  chat:['platform', 'style', 'size', 'limit', 'fade', 'delay', 'commands', 'events', 'ignore', 'pictures'],
  featured:['layout'], poll:['layout'], counter:['layout'], screen:['layout'], credits:['layout'],
  song:['layout', 'progress', 'tint', 'paused', 'seconds', 'scroll'], timer:['es', 'en'], title:['seconds'], uptime:['label'],
  clock:['layout', 'hours', 'seconds', 'date', 'label', 'every'], goal:['follow', 'sub', 'custom'],
  alert:['text', 'follow', 'sub', 'support', 'raid', 'reward', 'sound', 'volume'],
  latest:['layout', 'follow', 'sub', 'support', 'raid'], viewers:['each'],
  links:['layout', 'seconds', 'rest', 'list'], camera:['shape', 'name', 'line'], emotes:['when', 'size', 'limit'], speech:['layout', 'text']
};
const plain = v => v && typeof v === 'object' && !Array.isArray(v);
const over = (a, b) => plain(a) && plain(b) ? Object.fromEntries([...new Set([...Object.keys(a), ...Object.keys(b)])].map(k => [k, k in b ? over(a[k], b[k]) : a[k]])) : b;
// The settings as one overlay sees them: a copy puts its own on top.
export function viewOf(overlays, id) {
  const kind = kindOf(id), mine = overlays.copies?.[id];
  return mine ? { ...overlays, [kind]:over(overlays[kind], mine.set) } : overlays;
}
// The patch that takes another patch back.
export function inverse(now, patch) {
  if (now === undefined) return null;
  return plain(now) && plain(patch) ? Object.fromEntries(Object.keys(patch).map(k => [k, inverse(now[k], patch[k])])) : now;
}

// Everything a theme remembers.
export const saved = ['look', 'accent', 'panel', 'panel2', 'angle', 'text', 'opacity', 'radius', 'font', 'frame', 'border', 'borderColor', 'shadow', 'outline', 'outlineColor', 'pad', 'motion', 'speed', 'idle', 'tilt', 'css'];
export const designOf = own => Object.fromEntries([...saved, 'parts'].map(k => [k, own[k]]));
// Puts a design on an overlay, also taking away what the design doesn't have.
export const wear = (now, design) => ({ ...Object.fromEntries(saved.map(k => [k, design[k] ?? null])), parts:{ ...Object.fromEntries(Object.keys(now.parts || {}).map(k => [k, null])), ...design.parts } });

// ---------- letters ----------
// These come with the program, so they are the same on every PC.
export const fonts = ['Inter', 'Barlow Semi Condensed', 'Oswald', 'Bebas Neue', 'Rajdhani', 'Orbitron', 'Space Grotesk', 'Nunito', 'Fredoka', 'Lilita One', 'Bangers', 'Caveat', 'Lora', 'Fraunces', 'JetBrains Mono', 'Pixelify Sans', 'Press Start 2P', 'VT323'];
// Some only work for headings, or have a narrower brother for them.
const pairs = { Bahnschrift:['Bahnschrift', '"Bahnschrift SemiCondensed",Bahnschrift'], Cambria:['Cambria', 'Constantia,Cambria'], Impact:['"Segoe UI"', 'Impact'], 'Bebas Neue':['Inter', '"Bebas Neue"'], 'Press Start 2P':['VT323', '"Press Start 2P"'] };
export function stacks(font) {
  const [text, head] = pairs[font] || ['"' + font + '"', '"' + font + '"'];
  return [text, head].map(s => s + ',"Segoe UI",Inter,sans-serif');
}

// ---------- rules ----------
// measure(font) says where its capitals sit, so another font stays level with the rest of its line.
export function partRules(kind, chosen, measure = () => ({})) {
  const out = [];
  for (const [part, sel] of Object.entries(parts[kind] || {})) {
    const p = chosen?.[part], type = typeOf(part);
    if (!p) continue;
    const rule = {};
    if (p.hide) rule.display = 'none';
    else {
      if (p.size && type !== 'bar') rule.zoom = p.size / 100;
      if (type === 'text') {
        if (p.color) rule.color = p.color;
        if (p.weight) rule['font-weight'] = p.weight;
        if (p.space != null) rule['letter-spacing'] = p.space + 'px';
        if (p.caps) rule['text-transform'] = p.caps === 'upper' ? 'uppercase' : 'none';
        if (p.italic) rule['font-style'] = p.italic === 'yes' ? 'italic' : 'normal';
        if (p.font) {
          rule['font-family'] = stacks(p.font)[1];
          const { cap, low } = measure(p.font, p.weight);
          if (cap) for (const id of ['l', 'f']) { rule['--cap-' + id] = cap; rule['--low-' + id] = low; }
        }
      }
    }
    const text = Object.entries(rule).map(([k, v]) => k + ':' + v + (k.startsWith('--') ? '' : ' !important')).join('; ');
    if (text) out.push('#stage ' + sel + ' { ' + text + ' }');
    if (!p.hide && p.color && type === 'picture') out.push('#stage ' + sel + ' svg { fill:' + p.color + ' !important }');
    if (!p.hide && p.color && type === 'bar') out.push('#stage ' + (kind === 'poll' ? sel : sel + ' i') + ' { background:' + p.color + ' !important }');
  }
  return out.join('\n');
}
// An outline made of shadows. The other way of doing it eats into thin letters.
export function outline(width, color) {
  const ring = (r, n) => Array.from({ length:n }, (_, i) => [Math.cos(i / n * 2 * Math.PI) * r, Math.sin(i / n * 2 * Math.PI) * r]);
  return [...ring(width, width > 3 ? 20 : 12), ...(width > 2 ? ring(width / 2, 8) : [])].map(([x, y]) => x.toFixed(1) + 'px ' + y.toFixed(1) + 'px 0 ' + color).join(', ');
}
// The variables behind background, border, shadow, outline and movement. Null leaves the look as it is.
export function effects(s, colors) {
  const out = {}, panel = parse(colors.panel), text = parse(colors.text);
  if (s.panel2) {
    const second = parse(s.panel2);
    out['--wash'] = 'linear-gradient(' + (s.angle ?? 135) + 'deg, ' + css(panel) + ', ' + css([second[0], second[1], second[2], panel[3]]) + ')';
    out['--under'] = 'transparent';
  }
  if (s.border != null) {
    const ring = s.border ? 'px ' + (s.borderColor || css(mix(text, panel, .55))) : '';
    out['--frame'] = ring ? '0 0 0 ' + s.border + ring : 'none';
    out['--line-frame'] = ring ? '0 0 0 ' + Math.max(1, Math.round(s.border * .6)) + ring : 'none';
  }
  if (s.shadow != null) out['--cast'] = s.shadow ? 'drop-shadow(0 ' + Math.round(s.shadow / 4) + 'px ' + Math.round(s.shadow / 2) + 'px rgba(0,0,0,.6))' : 'none';
  if (s.outline) {
    const dark = [16, 16, 20, 1], light = [255, 255, 255, 1];
    out['--stroke'] = out['--halo'] = outline(s.outline, s.outlineColor || css(contrast(text, dark) > contrast(text, light) ? dark : light));
  }
  if (s.pad != null) out['--pad'] = s.pad + 'px';
  if (s.speed != null) out['--speed'] = Math.max(1, s.speed) + 'ms';
  if (s.tilt) out['--tilt'] = s.tilt + 'deg';
  return out;
}
