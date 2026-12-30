// One socket to the local Kosmik Control server. Every page shares the same state through it.
export function connect({ change = () => {}, item = () => {}, remove = () => {}, link = () => {}, reload = () => location.reload(), query = '' } = {}) {
  const state = { ready:false };
  let build, retry = 500;

  function open() {
    const ws = new WebSocket((location.protocol === 'https:' ? 'wss://' : 'ws://') + location.host + '/ws' + query);
    ws.onmessage = event => {
      const m = JSON.parse(event.data);
      if (m.t === 'hello') {
        // The program was restarted or updated: this page may be older than it.
        if (build && build !== m.build) return reload();
        build = m.build;
        retry = 500;
        const { t, ...rest } = m;
        Object.assign(state, rest, { ready:true });
        link(true);
        change('hello', state);
      } else if (m.t === 'item') item(m.item, state);
      else if (m.t === 'remove') remove(m.keys, m.why, state);
      else if (m.t === 'clear') change('clear', state);
      else if (m.t === 'done') change('done', state, m);
      else if (m.t === 'password') { state.hasPassword = m.saved; change('password', state); }
      else if (m.t === 'emotes') { state.emotes[m.source] = m.sets; change('emotes', state, m); }
      else if (m.t in m) { state[m.t] = m[m.t]; change(m.t, state); }
    };
    ws.onclose = () => {
      state.ready = false;
      link(false);
      setTimeout(open, retry);
      retry = Math.min(4000, retry * 2);
    };
  }
  open();
  return state;
}

// Resolves to the reply. Failures come back as { error }, never as an exception.
export async function post(path, body = {}, method = 'POST') {
  try {
    const response = await fetch('/api/' + path, {
      method, headers:{ 'Content-Type':'application/json' }, body:JSON.stringify(body)
    });
    const result = await response.json().catch(() => ({}));
    if (!response.ok && !result.error) result.error = 'failed';
    return result;
  } catch {
    return { error:'control_offline' };
  }
}
export const save = patch => post('settings', patch, 'PUT');
