# TidyX — Feature Progress

Legend: `[x]` done, `[~]` in progress, `[ ]` not started.

## Phase 1 — Blueprint (2026-12-10)
- [x] Repository audit (only `README.md` existed)
- [x] `SPEC.md`, `ARCHITECTURE.md`
- [x] `CLAUDE.md`, `.claude/rules/` (5 domain rules), `.claude/settings.json`, Stop hook, agents
- [x] `PREVIEW.html` interactive mockup (unslop polish pass applied, 0 console errors in Playwright check)
- [ ] Owner sign-off on SPEC §6 open decisions

## Phase 2 — Foundation
- [ ] Tauri 2 + React + Vite scaffold, tokens.css, fonts bundled
- [ ] Job runner + progress events
- [x] Diagnostics toggle + redaction + export (core, 4 tests)
- [ ] Stop hook verified against real build

## Phase 3 — Explorer core
- [x] list_dir (core, tested); lazy tree UI pending
- [ ] Tabs, history, dual-pane
- [x] File ops with journal, trash (core, 8 tests); UI wiring pending
- [ ] 100k virtualization test

## Phase 4 — Disk analyzer
- [x] Parallel walker + compact tree (core, tests)
- [ ] Treemap (squarify + cushion)
- [~] MFT parser verified on synthetic NTFS image (Linux). Raw `\\.\C:` open + elevated helper process: NOT built or tested (needs Windows)

## Phase 5 — Archive extractor
- [x] ZIP/TAR/GZ, zip-slip tests (core)
- [x] 7Z, RAR (real fixtures), ISO 9660 (synthetic; no Joliet/Rock Ridge)
- [ ] Destination modal, shell integration

## Phase 6 — Junk cleaner
- [x] Target registry + dry-run + guarded clean (core, 13 tests)
- [ ] Android cache intent (Kotlin plugin, Phase 10)

## Phase 7 — QuickLook preview
- [ ] Image, text, code, Markdown
- [ ] PDF, video, audio waveform

## Phase 8 — Remote ADB
- [x] Crate evaluation: adb_client 4.0.1 connects directly over TLS but pairs only via a running `adb` server (source-verified)
- [~] Pairing via adb server + mDNS wrapper: compiles, NOT tested (no device)
- [x] Transfer engine (progress, cancel, name sanitizing) tested on in-memory fake; real AdbDevice untested

## Phase 9 — Power utilities
- [x] Batch renamer (core, tests)
- [x] Duplicate finder (core, tests)
- [x] Speed test (core; results approximate, page cache)
- [x] Shredder (core, overwrite verified); SSD warning is UI copy

## Phase 10 — Android + TV polish
- [ ] Kotlin plugin, permissions flow
- [ ] TV leanback entry, D-pad focus audit
