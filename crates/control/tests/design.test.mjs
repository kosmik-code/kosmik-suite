import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { contrast, parse, tokens } from '../public/color.mjs';
import { designOf, effects, fonts, inverse, keeps, kindOf, outline, partRules, parts, saved, stacks, viewOf, wear } from '../public/design.mjs';
import { dictionaries } from '../public/i18n.mjs';

const read = f => readFileSync(new URL('../' + f, import.meta.url), 'utf8');

test('the program and the pages agree on what a copy keeps and what overlays are made of', () => {
  const rust = read('src/store.rs'), own = rust.slice(rust.indexOf('const OWN'), rust.indexOf('const PARTS'));
  const list = Object.fromEntries([...own.matchAll(/\("(\w+)", &\[([^\]]*)\]\)/g)].map(m => [m[1], m[2].match(/\w+/g)]));
  assert.deepEqual(list, keeps);
  const pieces = rust.match(/const PARTS: \[&str; \d+\] = \[([^\]]*)\]/)[1].match(/\w+/g);
  assert.deepEqual([...new Set(Object.values(parts).flatMap(Object.keys))].filter(p => !pieces.includes(p)), []);
  for (const p of pieces) assert.ok((p === 'title' ? 'part.titleOf' : 'part.' + p) in dictionaries.en, p);
  const design = rust.slice(rust.indexOf('fn design'), rust.indexOf('const LOOKS'));
  for (const k of saved) assert.ok(design.includes('"' + k + '":'), k);
});

test('a copy sees its own options over the shared ones', () => {
  const o = { goal:{ sub:{ show:false, value:7 }, fresh:true }, links:{ list:[1, 2], seconds:5 }, copies:{ 'goal-abc':{ set:{ sub:{ show:true } } }, 'links-abc':{ set:{ list:[3] } } } };
  assert.equal(kindOf('goal-abc'), 'goal');
  assert.deepEqual(viewOf(o, 'goal-abc').goal, { sub:{ show:true, value:7 }, fresh:true });
  assert.deepEqual(viewOf(o, 'links-abc').links, { list:[3], seconds:5 });
  assert.equal(viewOf(o, 'goal'), o);
});

test('undo puts back what was there, and takes away what was not', () => {
  const now = { own:{ chat:{ accent:'#ff0000', parts:{} } }, themes:{ a:{ name:'A' } } };
  assert.deepEqual(inverse(now, { own:{ chat:{ accent:'', parts:{ name:{ size:150 } } } }, themes:{ a:null, b:{ name:'B' } } }),
    { own:{ chat:{ accent:'#ff0000', parts:{ name:null } } }, themes:{ a:{ name:'A' }, b:null } });
});

test('a theme takes the whole design and only the design', () => {
  const own = { ...Object.fromEntries(saved.map(k => [k, k === 'look' ? 'pixel' : null])), parts:{ name:{ size:120 } }, lang:'es', align:'right', scale:80 };
  const design = designOf(own);
  assert.ok(!('lang' in design) && !('align' in design) && design.look === 'pixel');
  assert.deepEqual(wear({ parts:{ body:{ hide:true } } }, design).parts, { body:null, name:{ size:120 } });
});

test('pieces become rules for that overlay only', () => {
  const p = { name:{ size:150, color:'#00ff00', font:'Oswald', weight:700, space:2, caps:'upper', italic:'no' }, icon:{ color:'#ff0000' }, badge:{ hide:true, size:200 }, digits:{ size:200 } };
  const rules = partRules('chat', p, () => ({ cap:'0.7', low:'0.1' }));
  assert.match(rules, /#stage \.who \.name \{ zoom:1\.5 !important; color:#00ff00 !important; font-weight:700 !important; letter-spacing:2px !important; text-transform:uppercase !important; font-style:normal !important; font-family:"Oswald",.*--low-l:0\.1/);
  assert.match(rules, /\.mark svg \{ fill:#ff0000 !important \}/);
  assert.match(rules, /\.chat-badge \{ display:none !important \}/);
  assert.equal(rules.split('\n').length, 3);
  assert.equal(partRules('song', { bar:{ color:'#ff0000' } }), '#stage .bar i { background:#ff0000 !important }');
  assert.equal(partRules('emotes', p), '');
});

test('nothing chosen changes nothing, and each effect only its own', () => {
  const colors = { panel:'rgba(20, 20, 25, .5)', text:'#ffffff' };
  assert.deepEqual(effects({}, colors), {});
  assert.deepEqual(Object.keys(effects({ panel2:'#ff0000' }, colors)), ['--wash', '--under']);
  assert.match(effects({ panel2:'#ff0000', angle:90 }, colors)['--wash'], /^linear-gradient\(90deg, rgba\(20, 20, 25, 0\.5\), rgba\(255, 0, 0, 0\.5\)\)$/);
  assert.equal(effects({ border:0 }, colors)['--frame'], 'none');
  assert.equal(effects({ border:4, borderColor:'#00ff00' }, colors)['--frame'], '0 0 0 4px #00ff00');
  assert.equal(outline(2, 'red').split(', ').length, 12);
});

test('words stay readable on both ends of a gradient, unless somebody chose their colour', () => {
  const base = { panel:'#131319', text:'#ecebf2', accent:'#f3b562', twitch:'#ba93ff', kick:'#63df55', youtube:'#ff525d' };
  const light = tokens(base, { panel:'#ffffff', panel2:'#ffe9a0' });
  for (const back of ['#ffffff', '#ffe9a0']) assert.ok(contrast(parse(light.text), parse(back)) > 7, back);
  assert.deepEqual(parse(tokens(base, { text:'#222233' }).text), [34, 34, 51, 1]);
});

test('every font that comes with the program has its files', () => {
  const css = read('public/fonts.css');
  for (const f of fonts) assert.ok(css.includes('font-family:"' + f + '"'), f);
  for (const [, file] of css.matchAll(/url\((\/fonts\/[^)]+)\)/g)) assert.ok(existsSync(new URL('../public' + file, import.meta.url)), file);
  assert.equal(stacks('Oswald')[0], '"Oswald","Segoe UI",Inter,sans-serif');
});
