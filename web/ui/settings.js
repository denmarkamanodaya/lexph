// Settings panel (desktop only): the Claude connection (the user's own Claude Code sign-in), the daily
// question limit, the data and privacy notices, and links. Opens from the sidebar gear, from any
// [data-open-settings] button, and by itself at launch when Claude is not ready. It never asks for a
// key or shows a sign-in form. Rules live in ui/settings-flow.js.
import * as api from '../services/api.js';
import { hydrateIcons } from '../services/icons.js';
import { $, messageFor } from './dom.js';
import { state } from './state.js';
import { renderComposer } from './composer.js';
import { handleError } from './errors.js';
import { CAP_BOUNDS, OMNICORPUS_URL, checkDailyCap, claudeView, stepParts } from './settings-flow.js';

const panel = $('#settings');
const statusLine = $('.claude-status', panel);
const stepList = $('.claude-steps', panel);
const checkBtn = $('.claude-check', panel);
const claudeMsg = $('.claude-msg', panel);
const capInput = $('#dailyCap');
const capMsg = $('.cap-msg', panel);
let opener = null;
let onboardingMode = false;

hydrateIcons(panel);
capInput.min = String(CAP_BOUNDS.min);
capInput.max = String(CAP_BOUNDS.max);

/** Re-reads config so `features.aiReady` (and the composer gating) follows the connection. */
async function refreshFeatures() {
  const cfg = await api.getConfig();
  state.features = cfg.features ?? {};
  renderComposer();
}

function setBusy(form, busy) {
  form.querySelectorAll('button, input').forEach((el) => { el.disabled = busy; });
}

function stepItem(step) {
  const li = document.createElement('li');
  for (const part of stepParts(step)) {
    const el = document.createElement(part.command ? 'code' : 'span');
    if (part.command) el.className = 'cmd';
    el.textContent = part.text;
    li.append(el);
  }
  return li;
}

function renderClaude(status) {
  const view = claudeView(status);
  statusLine.textContent = view.text;
  stepList.replaceChildren(...view.steps.map(stepItem));
  stepList.hidden = !view.steps.length;
  $('.settings-intro', panel).hidden = !onboardingMode || status === 'ready';
}

function setChecking(busy) {
  checkBtn.disabled = busy;
  checkBtn.setAttribute('aria-busy', String(busy));
  checkBtn.textContent = busy ? 'Checking…' : 'Check again';
}

/** Asks the shell about Claude Code, shows the answer, then re-reads config so the composer follows. */
async function checkClaude() {
  setChecking(true);
  statusLine.textContent = 'Checking Claude Code…';
  claudeMsg.textContent = '';
  try {
    const status = await api.getClaudeStatus().then((r) => r?.status, (err) => {
      claudeMsg.textContent = messageFor(err);
      return 'unavailable';
    });
    renderClaude(status);
    await refreshFeatures();
  } catch (err) {
    claudeMsg.textContent = messageFor(err);
  } finally {
    setChecking(false);
  }
}

async function loadCap() {
  const settings = await api.getSettings();
  capInput.value = String(settings?.dailyQuestionCap ?? '');
}

/**
 * Opens Settings.
 * @param opts - `{ onboarding }`: true shows the "Connect your Claude account" header and intro.
 */
export function openSettings({ onboarding = false } = {}) {
  opener = document.activeElement;
  onboardingMode = onboarding;
  $('#settingsTitle').textContent = onboarding ? 'Connect your Claude account' : 'Settings';
  $('.settings-intro', panel).hidden = !onboarding;
  stepList.hidden = true;
  capMsg.textContent = '';
  panel.hidden = false;
  $('.settings-close', panel).focus();
  checkClaude();
  loadCap().catch((err) => { capMsg.textContent = messageFor(err); });
}

/** Closes Settings and returns focus to whatever opened it. */
export function closeSettings() {
  panel.hidden = true;
  opener?.focus?.();
}

async function saveCap(e) {
  e.preventDefault();
  const checked = checkDailyCap(capInput.value, CAP_BOUNDS);
  if (checked.error) { capMsg.textContent = checked.error; capInput.focus(); return; }
  const form = e.currentTarget;
  setBusy(form, true);
  try {
    const s = await api.updateSettings({ dailyQuestionCap: checked.value });
    capInput.value = String(s?.dailyQuestionCap ?? checked.value);
    capMsg.textContent = 'Saved.';
    await refreshFeatures();
  } catch (err) {
    capMsg.textContent = messageFor(err);
  } finally {
    setBusy(form, false);
  }
}

/** Shows the sidebar gear in builds that have Settings (config reports `aiReady`). */
export function renderSettingsEntry() {
  $('#settingsBtn').hidden = state.features?.aiReady === undefined;
}

/** Sets the OmniCorpus credit line; its link opens through open_external. */
function renderCredit() {
  $('.credit', panel).innerHTML = 'Statute and decision data: <button type="button" class="link-btn" data-credit>OmniCorpus</button> (ODC-By), with credit to its author. Decisions show party names as published by the Supreme Court.';
}

// ---------- wiring ----------
renderCredit();
checkBtn.onclick = async () => {
  await checkClaude();
  checkBtn.focus(); // disabling the button while busy drops focus
};
$('.cap-form', panel).addEventListener('submit', saveCap);
$('.settings-close', panel).onclick = closeSettings;
$('#settingsBtn').onclick = () => openSettings();
panel.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.preventDefault(); closeSettings(); } });
panel.addEventListener('click', (e) => {
  if (e.target === panel) closeSettings();
  if (e.target.closest('[data-credit]')) api.openExternal(OMNICORPUS_URL).catch(handleError);
});
document.addEventListener('click', (e) => {
  if (e.target.closest('[data-open-settings]')) { e.preventDefault(); openSettings(); }
});
