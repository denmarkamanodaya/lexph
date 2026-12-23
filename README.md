# LexPH

[![ci](https://github.com/denmarkamanodaya/lexph/actions/workflows/ci.yml/badge.svg?event=pull_request)](https://github.com/denmarkamanodaya/lexph/actions/workflows/ci.yml)
[![release](https://img.shields.io/github/v/release/denmarkamanodaya/lexph?label=release)](https://github.com/denmarkamanodaya/lexph/releases/latest)
![macOS: Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-black?logo=apple)
[![rust](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fdenmarkamanodaya%2Flexph%2Fmain%2Fdesktop%2Frust-toolchain.toml&query=%24.toolchain.channel&label=rust&logo=rust)](desktop/rust-toolchain.toml)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri)](https://v2.tauri.app)
[![AI: Claude](https://img.shields.io/badge/AI-Claude-D97757?logo=claude&logoColor=white)](https://www.anthropic.com/claude)
![search: works offline](https://img.shields.io/badge/search-works%20offline-informational)

A Philippine legal research assistant for the Mac. LexPH searches 58,095 Philippine laws and 31,180
Supreme Court decisions on your own computer, reads the PDFs you upload, and uses Claude to answer
questions with clickable citations to the exact law, decision or page.

No model was trained. LexPH is retrieval plus Claude: it finds the relevant passages locally, then
Claude answers only from those passages and cites them.

![LexPH home screen, light theme (sample data)](docs/screenshots/home.png)

## What it does

- **Asks over Philippine law.** The **Statutes** toggle lets Claude search the bundled laws and
  decisions while it answers. Each claim links to a law card or a case card ("G.R. No. … · title
  (year)"), with a link to the official text.
- **Works without Claude.** With no Claude connection (or with **Search only** on), Send returns the
  matching laws and decisions as cited cards, with no AI summary. This runs fully offline.
- **Reads your PDFs.** Upload decisions, statutes or papers (up to 200 MB each) to the **Library** and attach them to a thread. Answers cite the passage and page.
- **Keeps everything local.** Threads, projects and PDFs stay on your Mac. Only a question, the
  recent messages of its thread and the passages it needs go to Claude, through your own Claude Code.

![An answer with source tags and the Sources panel (sample data)](docs/screenshots/search-results.png)

## Where the data comes from

All three sources are free downloads from Hugging Face, pinned to a fixed revision in
`desktop/data/*.lock` and fetched by `desktop/scripts/fetch-dataset.sh` and `fetch-model.sh`.

- [`mongramosjr/philippine-omnicorpus`](https://huggingface.co/datasets/mongramosjr/philippine-omnicorpus)
  (ODC-By 1.0, gated: accept its terms first): codes and statutes such as the Revised Penal Code,
  Family Code, Labor Code and Rules of Court, plus Supreme Court decisions from 1996 to April 2024.
- [`endomorphosis/ipfs_philippines_laws`](https://huggingface.co/datasets/endomorphosis/ipfs_philippines_laws):
  Republic Acts and other statutes, split into articles.
- [`intfloat/multilingual-e5-small`](https://huggingface.co/intfloat/multilingual-e5-small): the
  embedding model used, unchanged, for meaning-based search.

The ingest step splits the texts into passages, embeds each one, and builds two SQLite files with
keyword search (FTS5) plus int8 vectors: `phlaws.db` (laws and codes) and `phcases.db` (decisions).
Both ship inside the app. Code provisions carry an **As enacted** label, because later amendments
may be missing. Always verify against the SC E-Library, Lawphil or the Official Gazette.

## Install

Apple Silicon Mac (M1 or newer), macOS 14 or later. The DMG (about 1.4 GB) is shared directly, not
through GitHub. Step-by-step instructions, including the first-open steps for an app that is not
notarised: [`docs/desktop/install-guide.md`](docs/desktop/install-guide.md).

LexPH has **no API key**. It answers through Claude Code, installed by you and signed in with your
own Claude plan; the guide shows the two Terminal steps. Without it, Search only still works.

**Settings → Claude connection** shows whether Claude is ready. Questions count against your normal
Claude limits. How it works and what is sent:
[`phase-10-claude-subscription.md`](docs/desktop/phases/phase-10-claude-subscription.md).

## Build from source

Requirements: Rust (the toolchain pinned in `desktop/rust-toolchain.toml`), the Tauri CLI
(`cargo tauri`), Node.js 24 and `cargo-deny`.

```bash
# 1. Data and model (needs a Hugging Face read token in ~/.lexph-hf-token for OmniCorpus)
bash desktop/scripts/fetch-dataset.sh
bash desktop/scripts/fetch-model.sh

# 2. Web UI dependencies
npm --prefix web ci

# 3. Run in development (uses this Mac's signed-in Claude Code, or Search only)
cd desktop/app/src-tauri && cargo tauri dev

# 4. Release DMG: desktop/dist/LexPH-<version>-arm64.dmg plus its .sha256
bash desktop/scripts/build-dmg.sh            # --dry-run runs every check without building
```

No key exists anywhere in the app; `build-dmg.sh` fails if the binary holds anything shaped like
one.

## Checks

```bash
bash desktop/scripts/ci-local.sh
```

Runs `cargo fmt`, `clippy` (pedantic), the file-size check, `cargo test`, the index contract tests
against the real databases, `cargo deny`, the web check, the eval set and the DRY gate. Live tests
use this Mac's Claude plan and run by hand: `cargo test -p lexph-app --test live -- --ignored`.

## Project layout

```
desktop/app/src-tauri   Tauri shell: composition root and IPC commands
desktop/crates          lexph-core (domain, use cases, ports), lexph-adapters (SQLite, disk,
                        ids), lexph-claude-code (runs Claude Code), lexph-law / lexph-embed
                        (law index and e5 search), lexph-ingest (index builder), lexph-pdf,
                        lexph-contracts (wire shapes), lexph-testkit
desktop/scripts         ci-local, build-dmg, dataset and model fetch, licence notices
web/                    The UI (vanilla JS + CSS), built into the app
contracts/              Shared fixtures and the eval question set
docs/                   Contract, desktop plan and phase notes, install guide, screenshots
```

Licences of the bundled Rust and JS packages: `desktop/THIRD_PARTY_NOTICES` (regenerate with
`node desktop/scripts/third-party-notices.mjs`); it ships inside the app.

## History

LexPH started as **Kristoff**, an Express web app and then an AWS-hosted web app. Both were retired
on 2026-11-12 in favour of this desktop app, and the project was renamed LexPH. The old web backend
and its Terraform were removed from the tree on 2026-12-05; they remain in git history (tag
`v0.3.1`). Existing installs keep their data: on first launch the database file `kristoff.db` is
renamed to `lexph.db` in place.

## Limits

- LexPH is a research aid, not legal advice. The AI can be wrong; verify every citation.
- Answers need a Claude plan that includes Claude Code. Search only needs none.
- Scanned PDFs have no text to read, and LexPH says so.
