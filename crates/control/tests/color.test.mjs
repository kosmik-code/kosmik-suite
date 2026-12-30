import test from 'node:test';
import assert from 'node:assert/strict';
import { contrast, parse, tokens, vivid } from '../public/color.mjs';

const studio = { panel:'rgba(19,19,25,.92)', text:'#ecebf2', muted:'#a09db0', accent:'#f3b562', track:'#2c2c38', fill:'#2f7f70', twitch:'#ba93ff', kick:'#63df55', youtube:'#ff525d' };

test('any accent on any panel stays readable', () => {
  const steps = ['00', '55', 'aa', 'ff'];
  const colors = steps.flatMap(r => steps.flatMap(g => steps.map(b => '#' + r + g + b)));
  for (const panel of ['', ...colors]) for (const accent of colors) {
    const o = tokens(studio, { panel, accent });
    const back = parse(o.panel || studio.panel), text = parse(o.text || studio.text);
    for (const [name, on, min] of [['accent', back, 4.4], ['fill', text, 4.4]]) {
      assert.ok(contrast(parse(o[name]), on) >= min, `${name} ${accent} on ${panel}: ${contrast(parse(o[name]), on)}`);
    }
    if (panel) assert.ok(contrast(text, back) >= 4.5 && contrast(parse(o.muted), back) >= 4.4);
  }
});
test('nothing chosen changes nothing', () => {
  assert.deepEqual(tokens(studio, { accent:'', panel:'', opacity:null }), { halo:'none' });
});
test('opacity keeps the colour, and thin panels get an outline', () => {
  const o = tokens(studio, { opacity:20 });
  assert.equal(o.panel, 'rgba(19, 19, 25, 0.2)');
  assert.notEqual(o.halo, 'none');
});
test('a cover gives its strongest colour, a grey one none', () => {
  const px = (...c) => c.flatMap(([r, g, b, n]) => Array.from({ length:n }, () => [r, g, b, 255]).flat());
  assert.equal(vivid(px([200, 30, 40, 50], [20, 20, 20, 400], [40, 60, 200, 10])), '#c81e28');
  assert.equal(vivid(px([90, 90, 92, 100])), '');
});
