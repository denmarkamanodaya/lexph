// Tests for ui/search-label.js: one label per `search` event kind.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { searchLabel } from '../ui/search-label.js';

test('a law, case or PDF search is named for what it searched', () => {
  assert.deepEqual(searchLabel({ query: 'q', count: 8, kind: 'law' }), { icon: 'search', text: 'Searched PH laws: “q” → 8 articles' });
  assert.deepEqual(searchLabel({ query: 'q', count: 1, kind: 'case' }), { icon: 'gavel', text: 'Searched SC decisions: “q” → 1 decision' });
  assert.deepEqual(searchLabel({ query: 'q', count: 3, kind: 'doc' }), { icon: 'file-text', text: 'Searched your PDF: “q” → 3 matches' });
  assert.equal(searchLabel({ query: 'q', count: 1, kind: 'doc' }).text, 'Searched your PDF: “q” → 1 match');
});

test('a search without a known kind reads as laws, and a long query is cut to 200 characters', () => {
  assert.equal(searchLabel({ query: 'q', count: 0 }).text, 'Searched PH laws: “q” → 0 articles');
  assert.equal(searchLabel({ query: 'a'.repeat(300), count: 2 }).text, `Searched PH laws: “${'a'.repeat(200)}” → 2 articles`);
});
