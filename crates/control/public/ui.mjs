const paths = {
  Twitch: 'M5 1h18v14l-6 6h-5l-3 3H6v-3H1V5zm2 2v14h4v3l3-3h3l4-4V3zm5 3h2v6h-2zm5 0h2v6h-2z',
  Kick: 'M2 2h7v7h2V6h3V2h8v7h-3v2h-3v2h3v2h3v7h-8v-4h-3v-3H9v7H2z',
  YouTube: 'M12 4C2 4 1 4 1 12s1 8 11 8 11 0 11-8S22 4 12 4zm-2 4 6 4-6 4z'
};
const donation = 'M12 21C5 15 2 12 2 8a5 5 0 0 1 10-2 5 5 0 0 1 10 2c0 4-3 7-10 13z';

export function element(tag, text = '', className) {
  const el = document.createElement(tag);
  el.textContent = text;
  if (className) el.className = className;
  return el;
}
export function icon(name) {
  const span = element('span', '', 'mark ' + name.toLowerCase());
  span.setAttribute('role', 'img');
  span.setAttribute('aria-label', name);
  span.title = name;
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  const path = document.createElementNS(svg.namespaceURI, 'path');
  path.setAttribute('d', paths[name] || donation);
  path.setAttribute('fill-rule', 'evenodd');
  svg.append(path);
  span.append(svg);
  return span;
}
export function button(text, act, className) {
  const b = element('button', text, className);
  b.type = 'button';
  b.onclick = act;
  return b;
}
export const byId = id => document.getElementById(id);

let hide;
export function toast(text, tone = 'ok') {
  const el = byId('toast');
  el.textContent = text;
  el.className = 'toast tone-' + tone;
  el.hidden = false;
  clearTimeout(hide);
  hide = setTimeout(() => { el.hidden = true; }, tone === 'ok' ? 2600 : 6000);
}
export async function copy(text, b, done, failed) {
  const before = b.textContent;
  try {
    await navigator.clipboard.writeText(text);
    b.textContent = done;
  } catch { b.textContent = failed; }
  setTimeout(() => { b.textContent = before; }, 1800);
}
export function clock(seconds) {
  const s = Math.max(0, Math.floor(seconds));
  const two = n => String(n).padStart(2, '0');
  const h = Math.floor(s / 3600);
  return (h ? h + ':' + two(Math.floor(s / 60) % 60) : Math.floor(s / 60)) + ':' + two(s % 60);
}
