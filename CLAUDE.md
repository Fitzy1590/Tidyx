# TidyX

Windows file manager, disk analyzer, cleaner. Tauri 2 (Rust) + React/TS/Vite. Android/TV: planned, no code yet.

## Docs
`SPEC.md` (requirements, audit, roadmap) · `ARCHITECTURE.md` · `FEATURE_PROGRESS.md` (update when state changes) · `PREVIEW.html` (visual target) · `.claude/rules/*.md` (path-scoped).

## Layout
`src/lib/<x>/` TS logic · `src/components/<x>/` UI · `crates/core/src/<x>/` Rust engines (Linux-testable) · `src-tauri/src/cmds.rs` thin command shell.

## Verify (one line each)
- Rust: `cargo check 2>&1 | tail -20` · `cargo test 2>&1 | grep -E "test result|FAILED"`
- Shell crate: `cargo check -p tidyx 2>&1 | head -50` (needs WebKit libs)
- TS: `npm test 2>&1 | head -50` · `npm run typecheck 2>&1 | head -50`
- Stop hook `.claude/hooks/verify.sh` runs all of the above offline.

## Guardrails
1. Read the target file before editing. No preamble.
2. Minimal delta: under 10 changed lines where possible; no reformatting of untouched code.
3. No unasked abstractions or wrappers.
4. Failing test first when testable. Re-run only what failed.
5. Never claim a speed number you did not measure. Never mark `[x]` for code that does not exist.
6. Destructive ops: dry-run + confirm + journal (SPEC §3). Elevated code stays in the helper, opt-in.
7. Filter logs: pipe build/test output through `head`/`tail`; redact tokens, keys, cookies.
8. UI: dark tokens and Geist per SPEC §2; 44px targets; lists over 500 rows virtualized.
