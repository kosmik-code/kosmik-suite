import test from 'node:test';
import assert from 'node:assert/strict';
import { pieces } from '../public/announce.mjs';

test('the preview reads the formatting of the message, and escaped signs stay as text', () => {
  assert.deepEqual(pieces('**ana\\_92** está en *vivo*'), [['bold', 'ana_92'], ['', ' está en '], ['italic', 'vivo']]);
  assert.deepEqual(pieces('[Ranked \\[ES\\] \\*\\*hoy](https://www.twitch.tv/ana)'), [['link', 'Ranked [ES] **hoy', 'https://www.twitch.tv/ana']]);
  assert.deepEqual(pieces('**[Ranked \\[ES\\] 2](https://www.twitch.tv/ana)**'), [['link', 'Ranked [ES] 2', 'https://www.twitch.tv/ana']]);
  assert.deepEqual(pieces('<:twitch:123456> **Twitch** · 👥 **5** mirando'), [['', ':twitch:'], ['', ' '], ['bold', 'Twitch'], ['', ' · 👥 '], ['bold', '5'], ['', ' mirando']]);
  assert.deepEqual(pieces('\\*\\*nada\\*\\* \\<b\\>'), [['', '**nada** <b>']]);
});
