# Phase 10: no API key, answers run on each user's own Claude Code

Versions 0.4.0 to 0.5.1. Branch `feat/desktop-claude-subscription`. Owner ruling 2026-12-23: LexPH uses **no
API key at all**. Each person runs it on their own Claude subscription. LexPH stays a Mac desktop app; there is no website or phone version.

## Is it allowed?

Read on 2026-12-23: <https://code.claude.com/docs/en/legal-and-compliance>.

| Use | What the page says | Decision |
|---|---|---|
| A person runs LexPH on their own signed-in Claude Code | "Nor does it prevent an end user from signing in to the unmodified Claude Code binary with their own Claude subscription". Limits "assume ordinary, individual usage". This exact use is not addressed | Built, for private use |
| LexPH shows a Claude login, or holds a token | "Anthropic does not permit third-party developers to offer Claude.ai login into their own applications"; "developers may not collect, store, or intermediate Claude.ai credentials or session tokens" | Never |
| LexPH pays for, resells or shares Claude usage | "Customers may not pay for, resell, or intermediate Claude usage on their end users' behalf" | Never |
| LexPH is offered to the public | "preinstalling or running Claude Code in your products or services … requires agreeing to our Commercial Terms of Service"; developers building products "should use API key authentication" | **Not before Anthropic answers in writing** |

This is a reading of a public page, not legal advice.

## 1. Engine and connection

`desktop/crates/lexph-claude-code` implements `AnswerModel`, `FollowUpSuggester` and
`ClaudeConnection` on the unmodified `claude` program that the user installed and signed in to.

```
LexPH window -> ask use case -> lexph-claude-code -> `claude -p` (the user's sign-in)
                    ^                                      |
                    |  private unix socket                 v
             law / case / PDF tools  <------  `lexph mcp <socket>` (same binary, copies lines)
```

- `claude` is looked up in `~/.local/bin`, `~/.claude/local`, `/opt/homebrew/bin` and
  `/usr/local/bin`, because a Mac app does not get the shell's `PATH`.
- One run per question: argument array, question on stdin, an empty private working folder,
  `--restricted` (keeps the user's hooks, plugins and instructions out), no built-in tools, no saved
  session. `--bare` is never used: it turns subscription sign-in off.
- **Three guards keep an API key from being billed.** The child gets an allowlisted environment, so
  no `ANTHROPIC_*`, Bedrock or Vertex variable can pass. `claude auth status` must report a
  `claude.ai` sign-in on Anthropic's own service. A run whose first line reports an API key is
  stopped before any text.
- Cancel, closing the window and quitting kill the child. An answer may take 5 minutes, a follow-up
  call 15 seconds, a connection check 10 seconds.
- A used-up plan is `PLAN_LIMIT_REACHED` with the wait in seconds. Search only still works.

## 2. Tools

Claude Code starts `lexph mcp <socket>`, which only copies lines to the running app, so the search
indexes and the embedding model are loaded once. The app answers MCP `initialize`, `ping`,
`tools/list` and `tools/call`. The four index tools are unchanged; `search_document` and
`read_document_pages` are new. Core validates every call and keeps the caps
(`lexph-core/src/limits.rs`).

## 3. Citations

Every passage a tool returns carries an id (`S1`, `S2`, …). Claude writes `[[S3]]` after a claim,
and core turns a known id into a numbered card and drops an unknown one, also when a mark is split
across stream pieces. The card shows the retrieved passage, not the exact sentence Claude used.

## 4. PDFs

PDFs are no longer uploaded. On upload LexPH reads the text of every page on the Mac and stores it
(table `doc_pages`). Claude gets only the pages a question needs. PDFs added before 0.4 are read
again at the first start. **A scanned PDF has no text**, and LexPH says so; OCR is not built.

## 5. Settings

"Claude API key" became "Claude connection": ready, not installed, not signed in, signed in with an
API key (not used), or unavailable. The screen lists the steps to do in Terminal. LexPH never opens
a login.

## 6. What was removed

- The `lexph-anthropic` crate, `reqwest`, the Keychain key store, the three key commands and the key
  screens.
- At start, 0.4 deletes the key that 0.2 and 0.3 saved in the Keychain. It never reads it.
- PDFs that older versions uploaded stay in the Anthropic account; delete them in its console.

## What leaves the Mac

The question, the recent messages of that chat, and the passages and pages the tools return go to
Anthropic through Claude Code. Claude Code also adds the account email, the macOS version, the
working folder and the date. The user's own Claude data settings apply.

## Results

### Phase 0: throwaway test (2026-12-23, Claude Code 2.1.357)

| Check | Result |
|---|---|
| Subscription sign-in works with these flags | Pass (`apiKeySource: none`) |
| The user's hooks and `CLAUDE.md` stay out | Pass |
| Tool calls and passage ids | Pass: 134 ids cited, 0 unknown |
| Time to the first word | 5.9 to 15.5 s |
| Text of 5 born-digital PDFs | Complete on all 5 |
| Real scanned court PDFs | **Not tested**: needs real files |

### Phase 1: the 40-question eval (2026-12-23, `claude-sonnet-5-5`, the owner's plan)

`ANTHROPIC_API_KEY` was set to a fake value for both runs, and every question was still answered.

| Measure | Bar | Run 1 | Run 2 |
|---|---|---|---|
| Look-ups found | 20 of 20 | 20 | 20 |
| Concept questions | 10 of 10 | 9 | 10 |
| PDF questions: right provision | at least 9 of 10 | 7 | 10 |
| PDF questions: right page | 10 of 10 | 10 | 10 |
| Sentences flagged as uncited | at most 75 | 64 | 65 |

Two things changed between the runs:

- **Prompt.** Claude read the PDF but did not look up the law it named (M05, M09, M10). The document
  rules now ask for each main provision to be looked up and cited.
- **Expected answer of C01.** It asked for Civil Code Art. 85 because the Family Code was not in the
  data then. It is now, and Family Code Art. 45 replaced Art. 85, so the target is Art. 45. Run 1
  had already cited Art. 45.

### 0.5.0: the 5.6 models

Same 40 questions on 2026-12-23, one run per model.

| Measure | Bar | Sonnet 5.5 | Sonnet 5.6 (default since 0.5.1) | Opus 5.6 |
|---|---|---|---|---|
| Look-ups | 20/20 | 20/20 | 20/20 | 20/20 |
| Concepts | 10/10 | 10/10 | 10/10 | 10/10 |
| PDF question targets | at least 9/10 | 10/10 | 10/10 | 10/10 |
| PDF pages cited | 10/10 | 10/10 | 10/10 | 10/10 |
| Sentences flagged as uncited | at most 75 | 65 | 42 | 57 |

The uncited count comes from a word-based check. It also flags notes such as "please verify this".

### 0.5.1: dependency advisories

`cargo deny` reported 7 advisories. Six are fixed by updates (`cookie`, `url`, `serde_json`, `parquet`),
and `serde` and `pin-project-lite` moved off yanked releases. RUSTSEC-2026-0543 stays open: `chrono`
is unmaintained and has no safe upgrade. Only `parquet` uses it, in the `lexph-ingest` build tool; it
is not in the app. `cargo deny` therefore still fails, on purpose, until the owner decides on it.
