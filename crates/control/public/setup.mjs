import { post, save } from './client.mjs';
import { t, why } from './i18n.mjs';
import { platforms } from './publish.mjs';
import { button, byId, copy, element, toast } from './ui.mjs';

export function mountSetup(state) {
  const root = byId('setup');
  let checks, address, port, password, saved, steps, advanced;

  function line(name, tone, text) {
    const row = element('li', '', 'tone-' + tone);
    row.append(element('b', name), element('span', text));
    return row;
  }
  function paint() {
    if (!state.bot || !checks) return;
    const { bot, layouts } = state;
    const online = bot.state === 'online';
    const old = bot.action === 'ready' && bot.actionVersion < bot.latest;
    checks.replaceChildren(
      line(t('setup.bot'), online ? 'ok' : bot.state === 'connecting' ? 'warn' : 'bad', t('setup.bot.' + bot.state, { version:bot.version || '?' })),
      line(t('setup.action'), !online ? 'none' : old || bot.action === 'unknown' ? 'warn' : bot.action === 'ready' ? 'ok' : 'bad', online && bot.action === 'unknown' ? t('st.checking') : t('setup.action.' + (old ? 'old' : online ? bot.action : 'unknown'))),
      ...platforms.map(p => {
        const c = state.live.platforms[p].connected;
        return line(p, c ? 'ok' : c === false ? 'bad' : 'none', t(c ? 'setup.connected' : c === false ? 'setup.disconnected' : 'chip.unknown'));
      }),
      line(t('setup.layouts'), layouts.online ? 'ok' : 'none', layouts.online ? t('setup.layouts.on', { n:layouts.profiles.length }) : t('setup.layouts.off')));
    saved.hidden = !state.hasPassword;
    for (const [input, value] of [[address, state.settings.bot.host], [port, state.settings.bot.port]]) if (input !== document.activeElement) input.value = value;
    if (['auth', 'denied'].includes(bot.state)) advanced.open = true;
    if (!steps.dataset.touched) steps.open = online && (bot.action !== 'ready' || old);
  }
  function labelled(text, input) {
    const row = element('label');
    row.append(element('span', text), input);
    return row;
  }
  function build() {
    root.replaceChildren();
    const connections = element('section', '', 'card');
    checks = element('ul', '', 'checks-list');
    const again = button(t('setup.again'), () => post('bot', { do:'refresh' }));
    connections.append(element('h2', t('setup.check')), checks, again);

    steps = element('details', '', 'card');
    const heading = element('summary', t('setup.steps'));
    heading.onclick = () => { steps.dataset.touched = '1'; };
    const list = element('ol');
    for (const n of [1, 2, 3]) list.append(element('li', t('setup.step' + n)));
    const copyCode = button(t('setup.copy'), async () => {
      const response = await fetch('/Control.cs').catch(() => null);
      copy(response?.ok ? await response.text() : '', copyCode, t('copied'), t('copy.failed'));
    }, 'primary');
    const view = element('a', t('setup.view'));
    view.href = '/Control.cs'; view.target = '_blank'; view.rel = 'noopener';
    const actions = element('div', '', 'row wrap');
    actions.append(copyCode, button(t('setup.again'), () => post('bot', { do:'refresh' })), view);
    steps.append(heading, list, actions, element('p', t('setup.why'), 'hint'));

    advanced = element('details', '', 'card');
    address = element('input');
    port = element('input');
    port.type = 'number'; port.min = 1; port.max = 65535;
    password = element('input');
    password.type = 'password'; password.autocomplete = 'off';
    saved = element('p', t('setup.password.saved') + ' ', 'hint');
    saved.append(button(t('setup.forget'), () => post('bot', { do:'forget' }), 'link'));
    const form = element('form', '', 'form');
    const pair = element('div', '', 'row');
    pair.append(labelled(t('setup.address'), address), labelled(t('setup.port'), port));
    const submit = element('button', t('setup.save'), 'primary');
    form.append(pair, labelled(t('setup.password'), password), saved, element('p', t('setup.password.hint'), 'hint'), submit);
    form.onsubmit = async event => {
      event.preventDefault();
      const secret = password.value;
      password.value = '';
      const results = [await save({ bot:{ host:address.value.trim(), port:Number(port.value) } })];
      if (secret) results.push(await post('bot', { do:'password', password:secret }));
      const failed = results.find(r => r.error);
      toast(failed ? why(failed.error) : t('info.saved'), failed ? 'bad' : 'ok');
    };
    advanced.append(element('summary', t('setup.advanced')), form);

    const docks = element('section', '', 'card');
    docks.append(element('h2', t('setup.docks')), element('p', t('setup.docks.about'), 'hint'));
    for (const [key, path] of [['live', '/dock/live'], ['info', '/dock/info']]) {
      const row = element('div', '', 'row address');
      const url = location.origin + path;
      const b = button(t('copy'), () => copy(url, b, t('copied'), t('copy.failed')), 'small');
      const text = element('div', '', 'grow');
      text.append(element('b', t('setup.dock.' + key)), element('code', url));
      row.append(text, b);
      docks.append(row);
    }
    root.append(connections, steps, docks, advanced);
    paint();
  }
  return { words:build, change:paint };
}
