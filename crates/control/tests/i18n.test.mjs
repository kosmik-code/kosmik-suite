import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { dictionaries } from '../public/i18n.mjs';

const folder = new URL('../public/', import.meta.url);
const files = readdirSync(folder).filter(f => /\.(mjs|html)$/.test(f) && f !== 'i18n.mjs').map(f => readFileSync(new URL(f, folder), 'utf8'));
const holes = s => (s.match(/\{\w+\}/g) || []).sort().join();

test('both languages have the same texts with the same blanks', () => {
  assert.deepEqual(Object.keys(dictionaries.es).sort(), Object.keys(dictionaries.en).sort());
  for (const [key, text] of Object.entries(dictionaries.en)) assert.equal(holes(dictionaries.es[key]), holes(text), key);
});

test('every text a page asks for exists', () => {
  const asked = files.flatMap(f => [...f.matchAll(/\bt\('([\w.]+)'[,)]|data-t="([\w.]+)"|say\('([\w.]+)'\)/g)].map(m => m[1] || m[2] || m[3]))
    .concat(files.flatMap(f => [...f.matchAll(/data-t-attr="([^"]+)"/g)].flatMap(m => m[1].split(',').map(p => p.split(':')[1]))));
  assert.ok(asked.length > 150);
  assert.deepEqual([...new Set(asked)].filter(k => !(k in dictionaries.en)), []);
});

test('every error the program can send has a text', () => {
  const rust = ['announce', 'bot', 'compat', 'hub', 'obs', 'server'].map(f => readFileSync(new URL('../src/' + f + '.rs', import.meta.url), 'utf8')).join('\n');
  const codes = [...rust.matchAll(/(?:\(\d{3}, |error\()"([a-z_]+)"\)|Some\("([a-z]+_action)"\)|code: "([a-z_]+)"/g)].map(m => m[1] || m[2] || m[3]);
  assert.ok(codes.length > 8);
  assert.deepEqual([...new Set(codes)].filter(c => !('why.' + c in dictionaries.en)), []);
});
