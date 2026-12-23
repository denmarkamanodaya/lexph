// Pure rules for the Settings panel and the Claude connection (the user's own Claude Code install and
// sign-in; LexPH never asks for a key or handles a token). No DOM, so test/settings-flow.test.mjs can
// load it; ui/settings.js renders the panel. Contract: docs/contract.md, "Desktop IPC".

/** OmniCorpus dataset page, for the ODC-By credit (opened through open_external). */
export const OMNICORPUS_URL = 'https://huggingface.co/datasets/mongramosjr/philippine-omnicorpus';

/** Daily question limit range (contract `update_settings`: int 1..10000). */
export const CAP_BOUNDS = Object.freeze({ min: 1, max: 10000 });

const CHECK_AGAIN = 'Then press Check again.';

/** What the Claude connection section says for each `get_claude_status` status; backticks mark commands. */
const CLAUDE_VIEWS = Object.freeze({
  ready: { text: 'Ready. LexPH uses your Claude plan through Claude Code on this Mac.', steps: [] },
  not_installed: {
    text: 'Claude Code is not installed.',
    steps: ['Open Terminal.', 'Run `curl -fsSL https://claude.ai/install.sh | bash`', 'Run `claude` and sign in.', CHECK_AGAIN],
  },
  not_signed_in: {
    text: 'Claude Code is not signed in.',
    steps: ['Open Terminal.', 'Run `claude`', 'Sign in with your Claude account.', CHECK_AGAIN],
  },
  api_key: {
    text: 'Claude Code is signed in with an API key. LexPH does not use API keys, so that nothing is billed to one.',
    steps: ['In Terminal, run `claude`', 'Type `/login` and choose your Claude subscription.', CHECK_AGAIN],
  },
  unavailable: { text: 'LexPH could not check Claude Code.', steps: [CHECK_AGAIN] },
});

/**
 * The Claude connection section for a status. An unknown or unreadable status reads as `unavailable`,
 * never as ready.
 * @param status - `status` from `get_claude_status`.
 * @returns `{ text, steps }`.
 */
export const claudeView = (status) => (Object.hasOwn(CLAUDE_VIEWS, status) ? CLAUDE_VIEWS[status] : CLAUDE_VIEWS.unavailable);

/**
 * Splits a step into plain text and commands.
 * @param step - Text with commands between backticks.
 * @returns `[{ text, command }]` in order, without empty parts.
 */
export const stepParts = (step) => step.split('`').map((text, i) => ({ text, command: i % 2 === 1 })).filter((p) => p.text);

/**
 * Checks the daily question limit field.
 * @param raw - The input value.
 * @param bounds - `{ min, max }` inclusive.
 * @returns `{ value }` (integer) or `{ error }`.
 */
export function checkDailyCap(raw, { min, max }) {
  const text = String(raw ?? '').trim();
  const value = Number(text);
  if (!/^\d+$/.test(text) || !Number.isInteger(value) || value < min || value > max) {
    return { error: `Enter a whole number from ${min} to ${max}.` };
  }
  return { value };
}

/**
 * Whether Settings opens by itself after the launch screen: Claude is not ready.
 * @param features - `get_config().features`.
 * @param status - `status` from `get_claude_status`.
 * @returns True to open Settings in its "Connect your Claude account" mode.
 */
export const shouldOnboard = (features, status) => features?.aiReady === false && status !== 'ready';

/** Whether asking is blocked until Claude is connected (`aiReady` absent means a build without it: not blocked). */
export const askBlocked = (features) => features?.aiReady === false;

/**
 * Whether Send runs a search-only turn (phase 9): only with the law index (`features.statutes`),
 * when the user chose it, and always while Claude is not connected, so research still works without it.
 * @param features - Config features.
 * @param chosen - The composer's Search only choice.
 * @returns True for a search-only turn.
 */
export const searchOnly = (features, chosen) => features?.statutes === true && (chosen === true || askBlocked(features));

/** Error codes that mean "fix the Claude connection", with the sentence each one shows. */
const CONNECTION_ERRORS = Object.freeze({
  CLAUDE_NOT_INSTALLED: 'Claude Code is not installed. See the steps in Settings.',
  CLAUDE_NOT_SIGNED_IN: 'Claude Code is not signed in. Sign in, then press Check again in Settings.',
  CLAUDE_KEY_LOGIN: 'Claude Code is signed in with an API key, which LexPH does not use. See the steps in Settings.',
});

/** True when an error should offer the "open Settings" button. */
export const isConnectionError = (err) => Object.hasOwn(CONNECTION_ERRORS, err?.code);

/** " It resets at 3:45 PM.", with the date when that is another day; empty when the time is unknown. */
function resetText(retryAfter, now) {
  if (!Number.isFinite(retryAfter) || retryAfter <= 0) return '';
  const at = new Date(now + retryAfter * 1000);
  const time = at.toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });
  if (at.toDateString() === new Date(now).toDateString()) return ` It resets at ${time}.`;
  return ` It resets on ${at.toLocaleDateString('en-US', { weekday: 'short', month: 'short', day: 'numeric' })} at ${time}.`;
}

/**
 * Friendly text for the Claude connection and plan-limit error codes.
 * @param err - `{ code, retryAfter }`; `retryAfter` is seconds or null.
 * @param now - Epoch milliseconds, for the reset time.
 * @returns The message, or null for any other code.
 */
export function claudeErrorText(err, now) {
  if (err?.code === 'PLAN_LIMIT_REACHED') return `You have reached your Claude plan's limit.${resetText(err.retryAfter, now)}`;
  return isConnectionError(err) ? CONNECTION_ERRORS[err.code] : null;
}
