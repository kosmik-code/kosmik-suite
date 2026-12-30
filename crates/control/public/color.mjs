// Overlay colours. Whatever somebody picks, the words on top of it must stay readable on stream.
export function parse(value) {
  const s = String(value).trim();
  const hex = /^#([\da-f]{6})$/i.exec(s);
  if (hex) return [0, 2, 4].map(i => parseInt(hex[1].slice(i, i + 2), 16)).concat(1);
  const n = (/^rgba?\(([^)]+)\)$/i.exec(s)?.[1] || '').split(/[\s,/]+/).filter(Boolean).map(Number);
  return n.length >= 3 && n.every(Number.isFinite) ? [n[0], n[1], n[2], n[3] ?? 1] : null;
}
export const css = ([r, g, b, a = 1]) => 'rgba(' + [r, g, b].map(Math.round).join(', ') + ', ' + a + ')';
// t = 0 is the first colour, 1 the second.
export const mix = (a, b, t) => [0, 1, 2].map(i => a[i] + (b[i] - a[i]) * t).concat(1);
function light(c) {
  const [r, g, b] = c.map(v => v / 255).map(v => v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4);
  return .2126 * r + .7152 * g + .0722 * b;
}
export function contrast(a, b) {
  const [x, y] = [light(a), light(b)].sort((m, n) => n - m);
  return (x + .05) / (y + .05);
}
// Moves a colour towards the text colour only as far as needed.
export function readable(color, back, text, min = 4.5) {
  for (let t = 0; t < 1; t += .05) {
    const c = mix(color, text, t);
    if (contrast(c, back) >= min) return c;
  }
  return text;
}
const white = [255, 255, 255, 1], black = [16, 16, 20, 1];

// The look's own tokens plus somebody's choices, as the tokens that change.
export function tokens(base, style) {
  const out = {};
  let panel = parse(base.panel), text = parse(base.text);
  const alpha = style.opacity == null ? panel[3] : style.opacity / 100;
  // The second colour of a gradient is also behind the words. Somebody's own text colour is taken as it is.
  const own = parse(style.panel || ''), second = parse(style.panel2 || ''), words = parse(style.text || '');
  if (own || second || words) {
    if (own) panel = own;
    const least = c => Math.min(contrast(c, panel), second ? contrast(c, second) : 99);
    if (words) text = words;
    else if (least(text) < 7) text = least(white) >= least(black) ? white : black;
    out.text = css(text);
    out.muted = css(readable(mix(text, panel, .35), panel, text));
    out.track = css(mix(panel, text, .14));
    for (const p of ['twitch', 'kick', 'youtube']) out[p] = css(readable(parse(base[p]), panel, text, 3));
  }
  if (own || style.opacity != null) out.panel = css([panel[0], panel[1], panel[2], alpha]);
  const accent = parse(style.accent || '');
  if (accent || own || second || words || alpha < .6) {
    const picked = accent || parse(base.accent);
    // With the game showing through, a colour needs more contrast than on a solid panel.
    out.accent = css(readable(picked, panel, text, alpha < .6 ? 8 : 4.5));
    // Poll bars and progress carry words on top, so they give way to them.
    out.fill = css(readable(mix(panel, picked, .5), text, light(text) > .4 ? black : white));
  }
  // Thin or missing panels need an outline around the letters.
  if (alpha < .6) out.muted = css(mix(text, panel, .12));
  out.halo = alpha < .6 ? (light(text) > .4 ? '0 2px 4px rgba(0,0,0,.95), 0 0 6px rgba(0,0,0,.9)' : '0 0 5px #fff, 0 0 8px #fff') : 'none';
  return out;
}

// The strongest colour of a cover, from its RGBA pixels. Grey covers have none.
export function vivid(data) {
  const bins = new Map();
  for (let i = 0; i < data.length; i += 4) {
    const [r, g, b] = [data[i], data[i + 1], data[i + 2]];
    const max = Math.max(r, g, b), span = max - Math.min(r, g, b);
    if (data[i + 3] < 200 || max < 60 || span < 45) continue;
    const key = (r >> 5) + ',' + (g >> 5) + ',' + (b >> 5);
    const bin = bins.get(key) || [0, 0, 0, 0];
    bin[0] += r * span; bin[1] += g * span; bin[2] += b * span; bin[3] += span;
    bins.set(key, bin);
  }
  const best = [...bins.values()].sort((a, b) => b[3] - a[3])[0];
  return best ? '#' + best.slice(0, 3).map(v => Math.round(v / best[3]).toString(16).padStart(2, '0')).join('') : '';
}
