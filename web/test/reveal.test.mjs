import { test } from 'node:test';
import assert from 'node:assert/strict';
import { revealWords } from '../ui/reveal.js';

test('a title keeps its words and letters, and each letter starts after the one before', () => {
  const words = revealWords('What are  we');

  assert.deepEqual(words.map((w) => w.map((l) => l.char).join('')), ['What', 'are', 'we']);
  const delays = words.flat().map((l) => l.delay);
  assert.ok(delays.every((d, i) => i === 0 || d > delays[i - 1]));
});
