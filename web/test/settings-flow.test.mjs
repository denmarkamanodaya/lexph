// Tests for ui/settings-flow.js (Claude connection rules) and the theme-key migration in
// services/prefs.js (LexPH rename).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  CAP_BOUNDS, askBlocked, checkDailyCap, claudeErrorText, claudeView, isConnectionError, searchOnly, shouldOnboard, stepParts,
} from '../ui/settings-flow.js';

test('search only turns on by itself when Claude is not connected, and needs the law index', () => {
  assert.equal(searchOnly({ statutes: true, aiReady: false }, false), true);
  assert.equal(searchOnly({ statutes: true, aiReady: true }, false), false);
  assert.equal(searchOnly({ statutes: true, aiReady: true }, true), true);
  assert.equal(searchOnly({ statutes: true }, false), false);
  assert.equal(searchOnly({ statutes: false, aiReady: false }, true), false);
  assert.equal(searchOnly(undefined, true), false);
});

const commandsOf = (status) => claudeView(status).steps.flatMap(stepParts).filter((p) => p.command).map((p) => p.text);

test('every status has its own text, and every state but ready ends with Check again', () => {
  assert.equal(claudeView('ready').text, 'Ready. LexPH uses your Claude plan through Claude Code on this Mac.');
  assert.deepEqual(claudeView('ready').steps, []);
  assert.match(claudeView('not_installed').text, /not installed/);
  assert.match(claudeView('not_signed_in').text, /not signed in/);
  assert.match(claudeView('api_key').text, /signed in with an API key.*does not use API keys.*nothing is billed/);
  assert.match(claudeView('unavailable').text, /could not check/);
  for (const s of ['not_installed', 'not_signed_in', 'api_key', 'unavailable']) {
    assert.equal(claudeView(s).steps.at(-1), 'Then press Check again.', s);
  }
});

test('the steps name the commands to run', () => {
  assert.deepEqual(commandsOf('not_installed'), ['curl -fsSL https://claude.ai/install.sh | bash', 'claude']);
  assert.deepEqual(commandsOf('not_signed_in'), ['claude']);
  assert.deepEqual(commandsOf('api_key'), ['claude', '/login']);
});

test('an unknown or missing status never reads as ready', () => {
  for (const s of [undefined, null, '', 'READY', 'toString']) assert.equal(claudeView(s), claudeView('unavailable'), String(s));
});

test('the daily limit accepts whole numbers inside the bounds only', () => {
  const b = { min: 1, max: 1000 };
  assert.deepEqual(checkDailyCap('100', b), { value: 100 });
  assert.deepEqual(checkDailyCap(' 1 ', b), { value: 1 });
  assert.deepEqual(checkDailyCap('1000', b), { value: 1000 });
  for (const bad of ['0', '1001', '2.5', '-3', 'ten', '']) assert.ok(checkDailyCap(bad, b).error, bad);
});

test('the daily limit range is the contract range 1..10000', () => {
  assert.deepEqual({ ...CAP_BOUNDS }, { min: 1, max: 10000 });
  assert.deepEqual(checkDailyCap('10000', CAP_BOUNDS), { value: 10000 });
  assert.ok(checkDailyCap('10001', CAP_BOUNDS).error);
});

test('Settings opens by itself for every status but ready, and only when AI is not ready', () => {
  for (const s of ['not_installed', 'not_signed_in', 'api_key', 'unavailable']) {
    assert.equal(shouldOnboard({ aiReady: false }, s), true, s);
  }
  assert.equal(shouldOnboard({ aiReady: false }, 'ready'), false);
  assert.equal(shouldOnboard({ aiReady: true }, 'unavailable'), false);
  assert.equal(shouldOnboard({}, 'not_signed_in'), false); // build without Claude
});

test('asking is blocked only when aiReady is explicitly false', () => {
  assert.equal(askBlocked({ aiReady: false }), true);
  assert.equal(askBlocked({ aiReady: true }), false);
  assert.equal(askBlocked({}), false);
  assert.equal(askBlocked(undefined), false);
});

const NOW = new Date(2026, 11, 23, 10, 0).getTime(); // local time, so the test needs no time zone
const LIMIT = "You have reached your Claude plan's limit.";
const limit = (retryAfter) => claudeErrorText({ code: 'PLAN_LIMIT_REACHED', retryAfter }, NOW);

test('each connection code gets its text and the Settings button', () => {
  for (const [code, text] of [
    ['CLAUDE_NOT_INSTALLED', /not installed/],
    ['CLAUDE_NOT_SIGNED_IN', /not signed in/],
    ['CLAUDE_KEY_LOGIN', /API key/],
  ]) {
    assert.equal(isConnectionError({ code }), true, code);
    assert.match(claudeErrorText({ code }, NOW), text);
  }
});

test('other codes, the plan limit and the removed key codes offer no Settings button', () => {
  for (const code of ['PLAN_LIMIT_REACHED', 'INTERNAL', 'KEY_MISSING', 'KEY_INVALID', 'toString', undefined]) {
    assert.equal(isConnectionError({ code }), false, String(code));
  }
  assert.equal(claudeErrorText({ code: 'INTERNAL' }, NOW), null);
});

test('the plan limit names the reset time, with the date when it is another day', () => {
  assert.match(limit(5 * 3600 + 45 * 60), /limit\. It resets at 3:45\sPM\.$/);
  assert.match(limit(3 * 86400), /limit\. It resets on Sat, Dec 26 at 10:00\sAM\.$/);
});

test('the plan limit omits the reset time when it is unknown', () => {
  for (const unknown of [null, undefined, 0, -5, Number.NaN]) assert.equal(limit(unknown), LIMIT, String(unknown));
});

test('the page has no key field and no sign-in or console link', () => {
  const html = readFileSync(new URL('../index.html', import.meta.url), 'utf8');
  const settings = html.slice(html.indexOf('id="settings"'), html.indexOf('<!-- App -->'));

  assert.doesNotMatch(settings, /type="password"|data-console|console\.anthropic|sk-ant/);
  assert.match(settings, /class="claude-status" role="status" aria-live="polite"/);
});

test('the theme moves from the pre-rename key to lexph.theme once', async () => {
  const store = new Map([['kristoff.theme', 'light']]);
  globalThis.localStorage = {
    getItem: (k) => (store.has(k) ? store.get(k) : null),
    setItem: (k, v) => store.set(k, String(v)),
    removeItem: (k) => store.delete(k),
  };
  const prefs = await import('../services/prefs.js');

  assert.equal(prefs.getTheme(), 'light');
  assert.deepEqual([...store.entries()], [['lexph.theme', 'light']]);
  prefs.setTheme('dark');
  assert.equal(prefs.getTheme(), 'dark');
  assert.equal(store.get('lexph.theme'), 'dark');
});
