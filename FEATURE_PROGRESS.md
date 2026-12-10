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
- [ ] Diagnostics toggle + redaction + export
- [ ] Stop hook verified against real build

## Phase 3 — Explorer core
- [ ] list_dir + lazy tree
- [ ] Tabs, history, dual-pane
- [ ] File ops with journal, trash default
- [ ] 100k virtualization test

## Phase 4 — Disk analyzer
- [ ] Parallel walker
- [ ] Treemap (squarify + cushion)
- [ ] Elevated MFT helper (Windows)

## Phase 5 — Archive extractor
- [ ] ZIP/TAR/GZ, zip-slip test
- [ ] 7Z, RAR, ISO
- [ ] Destination modal, shell integration

## Phase 6 — Junk cleaner
- [ ] Target registry + dry-run
- [ ] Android cache intent

## Phase 7 — QuickLook preview
- [ ] Image, text, code, Markdown
- [ ] PDF, video, audio waveform

## Phase 8 — Remote ADB
- [ ] Crate evaluation (TLS pairing)
- [ ] Pairing, mDNS discovery
- [ ] Remote tab + transfer queue

## Phase 9 — Power utilities
- [ ] Batch renamer
- [ ] Duplicate finder
- [ ] Speed test
- [ ] Shredder (with SSD warning)

## Phase 10 — Android + TV polish
- [ ] Kotlin plugin, permissions flow
- [ ] TV leanback entry, D-pad focus audit
