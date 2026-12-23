// Rules for style.css that a later edit can break.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const css = readFileSync(new URL('../style.css', import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
const block = (start) => css.slice(css.indexOf(start), css.indexOf('}', css.indexOf(start)));
const colours = (text) => Object.fromEntries([...text.matchAll(/--([a-z-]+):\s*(#[0-9a-f]{6})/g)].map((m) => [m[1], m[2]]));

function luminance(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function contrast(a, b) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

test('every custom property that is used is defined', () => {
  const defined = new Set([...css.matchAll(/(--[a-z-]+)\s*:/g)].map((m) => m[1]));
  const missing = [...css.matchAll(/var\((--[a-z-]+)/g)].map((m) => m[1]).filter((n) => !defined.has(n));
  assert.deepEqual(missing, []);
});

test('the window opens in the default theme\'s page colour, with a title bar that shows it', () => {
  const conf = JSON.parse(readFileSync(new URL('../../desktop/app/src-tauri/tauri.conf.json', import.meta.url), 'utf8'));
  const [win] = conf.app.windows;
  assert.equal(win.backgroundColor, colours(block(':root[data-theme="dark"] {')).bg);
  assert.equal(win.titleBarStyle, 'Transparent');
  assert.equal(win.theme, 'Dark');
});

for (const [theme, start] of [['light', ':root {'], ['dark', ':root[data-theme="dark"] {']]) {
  test(`text is readable (4.5:1) on every surface of the ${theme} theme`, () => {
    const c = colours(block(start));
    const pairs = ['ink', 'muted', 'faint', 'accent', 'danger'].flatMap((t) => ['bg', 'panel', 'raise'].map((s) => [t, s]));
    pairs.push(['inverse-ink', 'inverse'], ['danger-ink', 'danger']);
    const low = pairs.filter(([t, s]) => contrast(c[t], c[s]) < 4.5).map(([t, s]) => `${t} on ${s}: ${contrast(c[t], c[s]).toFixed(2)}`);
    assert.deepEqual(low, []);
  });
}
