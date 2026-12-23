// The label of one live `search` activity line (docs/contract.md, `search` event). No DOM, so
// test/search-label.test.mjs can load it; ui/thread.js escapes and renders it.
const KINDS = Object.freeze({
  law: { what: 'Searched PH laws', icon: 'search', units: ['article', 'articles'] },
  case: { what: 'Searched SC decisions', icon: 'gavel', units: ['decision', 'decisions'] },
  doc: { what: 'Searched your PDF', icon: 'file-text', units: ['match', 'matches'] },
});

/**
 * Describes one search.
 * @param s - `{ query, count, kind }`; an absent or unknown `kind` means laws.
 * @returns `{ icon, text }`; `text` is plain text, the query cut to 200 characters.
 */
export function searchLabel(s) {
  const kind = Object.hasOwn(KINDS, s?.kind) ? KINDS[s.kind] : KINDS.law;
  const n = Number(s?.count) || 0;
  return { icon: kind.icon, text: `${kind.what}: “${String(s?.query ?? '').slice(0, 200)}” → ${n} ${kind.units[n === 1 ? 0 : 1]}` };
}
