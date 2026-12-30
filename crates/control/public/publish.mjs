// Titles and categories: what a preset means for each platform, and how one update runs.
export const platforms = ['Twitch', 'Kick', 'YouTube'];
export const fields = ['title', 'category'];
const same = (field, a, b) => field === 'category'
  ? (a || '').toLowerCase() === (b || '').toLowerCase() : (a ?? null) === (b ?? null);

// A preset as one row per platform. Empty category means "leave it alone".
export function rows(preset) {
  const game = (preset.game || '').trim();
  return platforms.map(platform => {
    const own = preset[platform] || {};
    const template = (own.override || '').trim() || (preset.title || '').trim();
    const title = template.replaceAll('{game}', () => game).trim();
    const category = (own.category || '').trim() || (platform === 'YouTube' ? '' : game);
    const length = [...title].length;
    let issue = '';
    if (template.includes('{game}') && !game) issue = 'needs_game';
    else if (platform === 'YouTube' && /[<>]/.test(title)) issue = 'youtube_brackets';
    else if (length > (platform === 'YouTube' ? 100 : 140)) issue = 'too_long_title';
    return { platform, title, category, issue, off:!!own.off };
  });
}

// Fields that differ from what the channel shows. A bad title never blocks the category.
export function changes(row, current) {
  return fields.filter(f => row[f] && !same(f, row[f], current?.[f]) && !(f === 'title' && row.issue));
}

export function pending(preset, state) {
  return rows(preset).filter(row => !row.off
    && (row.platform !== 'YouTube' || state.live.broadcast)
    && state.live.platforms[row.platform].connected !== false
    && changes(row, state.live.info[row.platform]).length);
}

export function request(row, current, broadcast, chosen) {
  const out = {
    operation:'apply', platform:row.platform, account:current.account, broadcast,
    beforeTitle:current.title ?? null, beforeCategory:current.category ?? null
  };
  for (const f of chosen) out[f] = row[f];
  return out;
}

// done: read back and matching. sent: accepted, but this platform can't be read back.
export function outcome(sent, field, result, after) {
  if (after && !after.error && after.account === sent.account && same(field, after[field], sent[field])) return 'done';
  if (result[field + 'Accepted'] === true) return 'sent';
  if (result[field + 'Accepted'] === false) return 'refused';
  return result.error || 'unknown';
}

// Reads the channel right before writing. If it no longer shows what the streamer was looking at, nothing
// is changed. A write is never repeated: no reply does not mean nothing happened.
export async function update(row, { shown, broadcast, call, step = () => {} }) {
  const where = { platform:row.platform, broadcast:row.platform === 'YouTube' ? broadcast : '' };
  step('checking');
  const current = await call({ ...where, operation:'read' });
  if (current.error || !current.account) return { error:current.error || 'failed' };
  if (shown && fields.some(f => shown[f] != null && current[f] != null && !same(f, shown[f], current[f]))) return { error:'stale' };
  const chosen = changes(row, row.platform === 'Kick' ? shown : current);
  if (!chosen.length) return { title:'done', category:'done' };
  const sent = request(row, current, where.broadcast, chosen);
  step('sending');
  const result = await call(sent);
  const after = row.platform === 'Kick' ? null : await call({ ...where, operation:'read' });
  return Object.fromEntries(chosen.map(f => [f, outcome(sent, f, result, after)]));
}
