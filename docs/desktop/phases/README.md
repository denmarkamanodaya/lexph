# LexPH Desktop: phased implementation

Approved by the owner on 2026-11-12, including decision D-1 (no `v<N>` units for Rust yet) and the
new crates (candle, tokenizers, lopdf, parquet). The design and the reasons behind it are in
[`../plan.md`](../plan.md). This folder says how to build it, one phase per file.

| Phase | File | Days | Branch | Exit (one line) |
|---|---|---|---|---|
| 0 | [phase-0-spikes.md](phase-0-spikes.md) | 0.5–1 | `spike/desktop-*` (thrown away) | Six spikes recorded as yes/no in this file |
| 1 | [phase-1-core-storage.md](phase-1-core-storage.md) | 1.5 | `feat/desktop-core` | The whole UI works on the desktop except asking |
| 2 | [phase-2-ask-flow.md](phase-2-ask-flow.md) | 1.5 | `feat/desktop-ask` | An answer cites a page of a 150-page, 60 MB PDF |
| 3 | [phase-3-law-index.md](phase-3-law-index.md) | 1 | `feat/desktop-law-index` | The 20-query smoke test hits the top 5 |
| 4 | [phase-4-statute-tools.md](phase-4-statute-tools.md) | 1 | `feat/desktop-statutes` | One answer cites a PDF page and RA 9262 Sec. 5 |
| 5 | [phase-5-eval-package.md](phase-5-eval-package.md) | 1 | `feat/desktop-package` | Eval passes; the DMG installs on a clean account |
| 6 | [phase-6-retire-aws.md](phase-6-retire-aws.md) | 0.5 | `chore/retire-aws` | AWS destroyed, with a yes for each apply |
| 10 | [phase-10-claude-subscription.md](phase-10-claude-subscription.md) | 1 | `feat/desktop-claude-subscription` | Answers run on the user's own Claude plan, with no API key |

## Spike results

Phase 0 fills this table. If a spike says no, change the plan before Phase 1.

| # | Spike | Result | Consequence |
|---|---|---|---|
| S1 | Ad-hoc signed DMG opens on a second macOS account after quarantine | **Yes, on this account only** (2026-11-12) | Signature is ad-hoc. A quarantined copy shows macOS 26 "Not Opened" with only Move to Trash / Done; right-click > Open no longer bypasses it. It launches after System Settings > Privacy & Security > Open Anyway, or after `xattr -dr com.apple.quarantine`. App 10 MiB before resources. Still to do: a second-account test and an actual Open Anyway click, before handover (Phase 5) |
| S2 | `webkitSpeechRecognition` works in the Tauri WKWebView | **Partial** (2026-11-12) | `webkitSpeechRecognition` exists, the Info.plist keys merge, and `start()` raises the macOS Speech Recognition prompt. No speech has been tested yet (needs a human: press Allow, then speak). Phase 2 must handle the pending/denied permission case, because the existing feature check alone won't hide the mic button |
| S3 | A PDF opens at `#page=N` from `window.open` through the custom scheme | **Partial → redesigned** (2026-11-12) | A `WebviewWindow` that Rust opens at `lexph://doc/x#page=7` shows page 7. `window.open` returns null in WKWebView (popups are blocked), and `open file://…#page=N` drops the fragment. Hence D-12 |
| S4 | Files API document + `citations.enabled` returns page locations | **Yes** (2026-11-12) | `page_location` with correct `start_page_number` (3, 4) on a 5-page PDF. The citation also carries `file_id`; `cited_text` contains `\r\n`, so normalise it. Fixtures: `contracts/fixtures/anthropic-file-doc-*` |
| S5 | `search_result` tool content streams `citations_delta` | **Yes** (2026-11-12) | `search_result_location` with `source`, `title` and `search_result_index`. Sonnet 5.5 called the tool unprompted with a `law_number`. Fixtures: `contracts/fixtures/anthropic-tool-*` |
| S6 | candle e5-small matches the reference vectors (cosine ≥ 0.999) | **Yes** (2026-11-12) | Min cosine 0.9999999. Warm query 4.3 ms on Metal, 15.5 ms on CPU. Model `intfloat/multilingual-e5-small@614241f6`, which loads with candle's `bert` module unchanged; Rust tokens match Python. candle 0.11.1 (metal), tokenizers 0.23.2 (default features off, `onig`). Golden file: `contracts/fixtures/e5-small-golden.json`. Hence D-13 |

## Rules for every phase

- **Branching.** Branch from the previous phase's branch until PR #1 (`feat/app-dk-rebuild`)
  merges, then from `develop`. Use one PR per phase and add commits to the open PR. The owner
  merges. Never push to `develop` or `main`.
- **Gate before every push:** `desktop/scripts/ci-local.sh` (built in Phase 1). Paste its output
  in the PR's **What ran** section. List anything only traced separately.
- **Dependencies.** Add only the crates named in `../plan.md`. Pin exact versions (`=x.y.z`). Check
  that each release is at least 7 days old. Record the version and the date checked in a comment
  in `desktop/Cargo.toml`.
- **Secrets.** LexPH has none (D-28): no API key, token or password, in the build or at run time.
- **Seams.** Trace every hop before saying it works: web call → `invoke` payload → command →
  use case → adapter → storage → read back. Assert the outgoing payloads in tests.
- **The contract stays the source.** If a shape changes, update [`../../contract.md`](../../contract.md)
  and `contracts/fixtures/` in the same PR.
- **Owner testing.** The owner tests only the final DMG (Phase 5). Phases 1–4 are verified by
  Claude on this Mac with `cargo tauri dev`.

## Decisions made while writing the phases

| ID | Decision | Why |
|---|---|---|
| D-8 | Uploads keep the web flow `createDoc → uploadFile → confirmDoc`. On desktop, `uploadFile` sends the `File` in 8 MiB chunks with raw-body `invoke`. `tauri-plugin-dialog` is dropped | `web/ui/library.js` stays unchanged, upload progress keeps working, and one dependency fewer |
| D-9 | `getDocLink` returns `lexph://doc/<id>[/part-<n>]`; the Rust shell handles `window.open` (spike S3) | `web/ui/citations.js` stays unchanged |
| D-10 | `parseSse` stays web-only. `api-desktop.js` exports a no-op stub with the same name, so the export-parity check holds | Desktop streams through `Channel`, not SSE |
| D-11 | Raw HTTP uses `anthropic-version: 2026-10-21`. The Files API is GA, so there is no beta header (this supersedes the beta header in Phase 2). Never send `temperature`/`top_p`/`top_k`. Never put `text` blocks with `citations` in a `user` turn. Send assistant `content` back unchanged in the tool loop, including any `thinking` blocks | Verified live in S4/S5 and against the Claude API skill's migration notes for 2026-10-21 |
| D-12 | PDF citations call a new command `open_doc {docId, part, page}`; Rust opens its own `WebviewWindow` at `lexph://doc/<id>[/part-n]#page=N`. `openDoc` is added to both API modules (the web version keeps today's window.open flow). Supersedes D-9's `window.open` handling; `getDocLink` stays for the web | Spike S3 |
| D-13 | Ship e5 weights as **f16 on disk (235 MB) and upcast to f32 at load**; never compute in f16, because candle's bert mask turns it into NaN. Ingest runs on Metal at batch 8: about 62 min for ~93k chunks, once per dataset snapshot, on the owner's Mac. The app ships the precomputed vectors and embeds only queries | Spike S6 |
| D-14 | The dataset holds only Republic Acts and the 1987 Constitution (no Revised Penal Code, Family Code, Labor Code or Rules of Court). A starter pack of code PDFs was researched, but the only bot-reachable free copies of the RPC and Labor Code are outdated, so the owner chose to **skip the starter pack** (2026-11-12). The system prompt and the Library must say that statute search covers RAs and the Constitution only, and that he can upload any code as a PDF | Phase 3 data finding; owner ruling |
| D-15 | `jscpd` 5.4.2 is a pinned web devDependency (owner approved 2026-11-12). The DRY gate and the web check never skip | Gate integrity |
| D-16 | Phase 5 eval accepted by the owner after run 2 (2026-11-12): look-ups 20/20 in the top 8; concept 10/10; mixed targets 9/10; mixed doc page 10/10; US$0.03 per statute question. Uncited-sentence bar not met: 75 flagged (48 name a law in a verify/scope note, 21 restate a retrieved provision outside its cited paragraph, 6 from memory). Shipped as is; the in-app disclaimer stays. Reports in desktop/target/eval/ | Owner ruling |
| D-17 | The desktop app has **no authentication**: the TOTP gate, `verify_otp`, the TOTP state and the build-time `LEXPH_TOTP_SECRET` are removed (2026-11-12). The `auth_state` table stays in existing databases but is unused. Supersedes D-6 and the gate half of D-4 for the desktop; the web (AWS) build keeps its gate | Owner ruling: the brother's Mac is personal and secured, and his authenticator never matched |
| D-18 | Phase 6 done 2026-11-12, at the owner's call (earlier than the one-week wait): compute (176 resources), Amplify, data (table, docs bucket, SSM, SNS) and bootstrap destroyed, each with its own yes; the account kristoff-prod was closed (SUSPENDED, removed for good after 90 days); OU lexph and its 3 SCPs deleted. Code kept in git (owner ruling); no code-removal PR. Backup: ~/Backups/kristoff-aws-final-2026-11-12. The Claude key is saved at ~/.lexph-anthropic-key for future DMG builds | Owner ruling |
| D-19 | Owner chose to add OmniCorpus codes (as-enacted, labelled) AND Supreme Court decisions (2026-11-12). Plan: phase-7-omnicorpus.md | Owner ruling after the evaluation |
| D-20 | Owner: enrich the data as much as possible, regardless of DMG size or workload (2026-11-12). Phase 7 widens to all legal OmniCorpus rows (including executive issuances) and fully chunked decisions with a vector per passage | Owner ruling |
| D-21 | Owner away ~8 h (2026-11-12 23:00 AWST): the lead decides for the owner, aiming at one goal: the OmniCorpus data in the brother's app. MVP: skip the full eval run and extra mutation checks; at most one live check under US$0.20; ci-local stays green. The brother will check answer quality himself | Owner instruction |
| D-22 | Phase 7 shipped as DMG 2026-11-13 09:26 (1.4 GB, sha256 cea58985…): 58,095 laws (10,870 RAs + OmniCorpus codes, statutes, issuances, treaties, records), 31,180 SC decisions (631,695 passages). Live check passed (US\$0.03). Raw-Taglish retrieval 0/5 accepted (Claude writes English queries). 6 case titles keep a stray character (title cut). phlaws.prev.db kept locally until the owner verifies | Lead decision under D-21 |
| D-23 | Owner approved Phase 8 (2026-11-13): rename to LexPH (bundle id ph.lexph.desktop, data migrated), each user enters their own Claude key in Settings, stored in the macOS Keychain (security-framework 3.7.0 approved), no baked key, no notarisation, shared privately. Plan: phase-8-lexph-byok.md | Owner ruling |
| D-27 | Search-only mode (phase 9, 2026-12-02): with no working Claude key (owner out of API credits), Send runs `search_offline` and returns the matching law provisions and SC decisions as cited cards, with no AI summary. A Search only pill lets a user with a key choose it too. A failed answer offers "Search laws instead". Results are stored as a normal turn. No new error code: a credit-exhausted 400 stays `UPSTREAM_REJECTED`. Plan: phase-9-search-only.md | Owner request |
| D-28 | No API key (2026-12-23): answers run on each user's own installed and signed-in Claude Code. The key store, the key screens and the Anthropic API client are removed. Supersedes D-4, D-11 and the key half of D-23. Plan: phase-10-claude-subscription.md | Owner ruling |
| D-29 | LexPH stays a Mac desktop app. No website, phone app or phone-friendly layout | Owner ruling 2026-12-23 |
| D-30 | Passages carry ids and Claude cites them as `[[S3]]`; LexPH draws the cards. A card shows the retrieved passage, not the exact sentence used | The API's own citations are not available through Claude Code |
| D-31 | PDFs are read on the Mac and only the needed pages are sent. Scanned PDFs are refused in plain words until OCR is chosen | Phase 10 §4 |
| D-32 | No public release on this engine before Anthropic answers in writing | Phase 10, "Is it allowed?" |
| D-33 | The app looks like the owner's portfolio (0.5.0): off-white page, black ink, Barlow Condensed headings, Roboto text, mono tags, hairlines, no rounded corners and no shadows. Source kinds differ by fill, icon and label instead of colour. Tokens: `web/style.css` | Owner ruling 2026-12-23 |
| D-35 | D-33 is reversed (0.6.0): the app follows Perplexity's current design instead, in light and dark: soft corners, system sans interface, Charter for headings and answers, mono source tags. Its fonts and logo are not used. Tokens: `web/style.css` | Owner ruling 2026-12-23 |
| D-34 | Sonnet 5.6 and Opus 5.6 join the model list; Sonnet 5.6 is the default | Owner ruling 2026-12-23; eval in phase 10 |
