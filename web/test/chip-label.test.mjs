import { test } from 'node:test';
import assert from 'node:assert/strict';
import { chipLabel } from '../ui/dom.js';

test('a law label always shows its provision, however long the law name is', () => {
  assert.equal(chipLabel('Republic Act No. 9262 · SEC. 5'), 'Republic Act No. 9262 · SEC. 5');
  assert.equal(chipLabel('Executive Order No. 209 (Family Code of the Philippines) · ART. 45'), 'Executive Order No. 209 (Fa… · ART. 45');
});

test('a title without a provision is shortened as before', () => {
  assert.equal(chipLabel('Obligations and Contracts reviewer'), 'Obligations and Contracts r…');
});
