# TidyX — Claude Code Guide

TidyX: cross-platform file manager, disk analyzer and system utility for Windows, Android and Android TV.
Stack: Tauri 2 (Rust core) + React/TypeScript/Vite frontend + Kotlin Tauri plugins for Android-only APIs.

## Source of truth
- `SPEC.md` — requirements and acceptance criteria. Every PR is judged against it.
- `ARCHITECTURE.md` — module map, IPC contracts, data flow.
- `FEATURE_PROGRESS.md` — phase tracker. Update when a feature changes state.
- `PREVIEW.html` — approved visual direction. UI work must match it.
- `.claude/rules/*.md` — path-scoped domain rules. They load only when matching files are touched.

## Layout
```
src/                    React frontend
  lib/<subsystem>/      TS state, IPC wrappers, pure logic
  components/<subsystem>/  UI components
crates/core/src/<subsystem>/ Rust engines (pure, Linux-testable)
src-tauri/src/cmds.rs   thin Tauri command shell over tidyx-core
plugins/tidyx-android/  Kotlin Tauri plugin (SAF, MediaStore, StorageManager)
```
Subsystems: `explorer`, `remote`, `disk`, `archive`, `cleaner`, `preview`, `tools`, `diag`.

## Commands (once Phase 2 scaffolds them)
- `npm run dev` — Vite dev server
- `npm run tauri dev` — desktop app
- `npm run tauri android dev` — Android build
- `npm test` — Vitest
- `cargo test` (workspace default member: tidyx-core) — Rust tests
- `cargo clippy -- -D warnings`; shell: `cargo check -p tidyx`

## Working rules
1. Read before touch. Audit target files before writing a diff.
2. Minimal delta. Change only needed lines. No reformatting of untouched code.
3. No unasked abstractions. Direct, idiomatic code.
4. Proof first. Write or update a failing test before the fix when the change is testable.
5. Never overwrite working files wholesale. Prefer surgical edits.
6. Destructive file operations (delete, shred, clean) must go through the confirm + dry-run path in `SPEC.md` §3.
7. Elevated code paths (MFT reader, Windows Update cache) must be isolated and opt-in.

## UI rules (summary — full list in SPEC.md §2)
- Dark only by default. Tokens: bg `#0B0E14`, glass `rgba(255,255,255,0.05)` + 20px blur, teal `#00F2FE`, emerald `#10B981`, amber `#F59E0B`.
- Fonts: Geist everywhere, including sizes, dates and paths, with tabular figures on numbers. Code previews use the system monospace.
- 44px minimum touch target. 8px spacing grid. No emoji in controls. No purple-pink gradients, no glow blobs.
- Lists over 500 rows must be virtualized.

## Model routing
- Planning and spec edits: `opusplan` (Opus in plan mode, Sonnet when executing). Set in `.claude/settings.json`.
- Sub-agents: Haiku via `CLAUDE_CODE_SUBAGENT_MODEL`.

## Skills to apply
- `unslop` before committing UI components (Spacing, Color, Icons, Copy, Type, Layout, Details, Visuals, Motion).
- `fontpool-typography` for type hierarchy.
- `humanizer`-style pass on user-facing copy: plain verbs, no hype.

## Agents
- `.claude/agents/steward.md` — CI failures and merge conflicts.
- `.claude/agents/reviewer.md` — PR review against `SPEC.md`.

## Stop hook
`.claude/hooks/verify.sh` runs offline checks (cargo check/test, vitest) when manifests exist. It exits 0 until Phase 2 scaffolds code.
