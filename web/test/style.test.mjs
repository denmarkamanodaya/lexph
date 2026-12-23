// The look of the owner's portfolio, as rules a later edit can break (owner ruling 2026-12-23).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';

const css = readFileSync(new URL('../style.css', import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');

test('no element has rounded corners', () => {
  assert.doesNotMatch(css, /border(-[a-z]+)*-radius/);
});

test('every custom property that is used is defined', () => {
  const defined = new Set([...css.matchAll(/(--[a-z-]+)\s*:/g)].map((m) => m[1]));
  const missing = [...css.matchAll(/var\((--[a-z-]+)/g)].map((m) => m[1]).filter((n) => !defined.has(n));
  assert.deepEqual(missing, []);
});

test('every font file the styles name is in the repo', () => {
  const files = [...css.matchAll(/url\("([^"]+)"\)/g)].map((m) => m[1]);
  assert.ok(files.length > 0);
  assert.deepEqual(files.filter((f) => !existsSync(new URL(`../${f}`, import.meta.url))), []);
});
