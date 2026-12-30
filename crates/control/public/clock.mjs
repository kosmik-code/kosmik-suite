// What the clock overlay says, apart from the page so it can be tested.
const two = n => String(n).padStart(2, '0');
// The time, and AM or PM when it needs one.
export function time(now, { hours, seconds }) {
  const h = now.getHours(), rest = ':' + two(now.getMinutes()) + (seconds ? ':' + two(now.getSeconds()) : '');
  return hours === '12' ? [(h % 12 || 12) + rest, h < 12 ? 'AM' : 'PM'] : [two(h) + rest, ''];
}
// The whole date in one language, or a short one in both.
export function day(now, lang) {
  const size = lang === 'both' ? 'short' : 'long';
  const say = locale => now.toLocaleDateString(locale, { weekday:size, day:'numeric', month:size });
  return lang === 'es' ? say('es-AR') : lang === 'en' ? say('en-US') : say('es-AR') + ' / ' + say('en-US');
}
// Which link is on, or -1 for the clock. Counted from the time itself, so every scene shows the same one.
export function turn(at, links, each, every = 0) {
  const s = Math.floor(at / 1000), lap = every + each;
  return s % lap < every ? -1 : Math.floor(s / lap) % links;
}
