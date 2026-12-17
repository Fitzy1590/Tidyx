# TidyX — Feature Progress

Legend: `[x]` done, `[~]` in progress, `[ ]` not started.

## Phase 1 — Blueprint (2026-12-10)
- [x] Repository audit (only `README.md` existed)
- [x] `SPEC.md`, `ARCHITECTURE.md`
- [x] `CLAUDE.md`, `.claude/rules/` (5 domain rules), `.claude/settings.json`, Stop hook, agents
- [x] `PREVIEW.html` interactive mockup (unslop polish pass applied, 0 console errors in Playwright check)
- [ ] Owner sign-off on SPEC §6 open decisions

## Phase 2 — Foundation
- [x] Tauri 2 shell (`cargo check -p tidyx` passes on Linux) + React/Vite UI, fonts bundled; `tauri dev` window and Windows/Android builds NOT run
- [~] Progress events (`transfer://progress`) for archive + remote; no generic job runner
- [x] Diagnostics toggle + redaction + export (core, 4 tests)
- [x] Stop hook runs workspace `cargo check/test` + tsc + vitest, exit 0

## Phase 3 — Explorer core
- [x] list_dir (core, tested); lazy sidebar tree UI (Playwright vs mock)
- [x] Tabs, history, persistence, dual-pane (vitest 8 + Playwright vs mock)
- [x] File ops with journal, trash (core, 8 tests); UI wired (clipboard, DnD, F2/Del/F5/F6, Properties). Conflict prompt (ask) not built: UI always renames on conflict
- [x] Undo verified on Windows by user (move, paste). Undo (Ctrl+Z + toast button) for rename, move, copy (copies go to Recycle Bin). Core `move_exact` tested; flow verified vs mock. Recycle Bin restore for deletes: NOT built. Permanent delete, shred, clean are not undoable by design
- [x] Folder sizes (background walk, 3 at a time, cancelled on navigation, cached by path+mtime; core `dir_size` 4 tests). Windows behaviour on huge folders untested
- [x] Editable address bar (click, Ctrl+L, F4, Alt+D; validates before navigating), single-click-open setting (persisted), Settings modal (single click, theme)
- [x] Frameless window with tabs in the title bar and custom min/max/close. NOT tested on Windows. No Win11 snap-layout flyout (native feature lost with `decorations: false`)
- [x] Double-click/Enter on a non-archive file opens it with the default app (`open_path`, via explorer.exe). Space still opens QuickLook
- [~] Virtualized list renders only visible rows; no 100k-row perf measurement yet

## Phase 4 — Disk analyzer
- [x] Parallel walker + compact tree (core, tests)
- [x] Treemap: squarify (tested) + canvas, zoom by click, ext breakdown (Playwright vs mock; fake cushion shading is a gradient, not true cushion shading)
- [x] Largest files by type (Games, Movies, Music, Photos, Archives, VMs, Documents, Apps, System): core `top_report` + `categorize` (tests), list with preview pane, Send to Recycle Bin, Delete permanently (confirm). Ranks by allocated size, files over 64 MB, 100 per type. Verified vs mock only; real-drive run, video first-frame preview and Windows delete NOT yet verified. Delete protection for System files is UI-only
- [~] MFT parser verified on synthetic NTFS image (Linux). Raw `\\.\C:` open + elevated helper process: NOT built or tested (needs Windows)

## Phase 5 — Archive extractor
- [x] ZIP/TAR/GZ, zip-slip tests (core)
- [x] 7Z, RAR (real fixtures), ISO 9660 (synthetic; no Joliet/Rock Ridge)
- [x] Destination modal (recent paths, subfolder toggle, progress, password prompt) + context menu Extract Here/To Folder/…
- [ ] Windows Explorer shell integration (Win11 context menu): NOT built

## Phase 6 — Junk cleaner
- [x] Target registry + dry-run + guarded clean (core, 13 tests)
- [x] Cleaner UI: scan, tick/untick, live reclaim total, risk badges, 2-step confirm for Windows Update (Playwright vs mock)
- [ ] Android cache intent (Kotlin plugin, Phase 10)

## Phase 7 — QuickLook preview
- [x] Image, video, audio (asset protocol), text/code (plain, no highlighting), Markdown (minimal: headings, paragraphs, inline code; escaped)
- [ ] PDF, syntax highlighting, audio waveform, HEVC check: NOT built

## Phase 8 — Remote ADB
- [x] Crate evaluation: adb_client 4.0.1 connects directly over TLS but pairs only via a running `adb` server (source-verified)
- [~] Pairing via adb server + mDNS wrapper: compiles, NOT tested (no device)
- [x] Transfer engine (progress, cancel, name sanitizing) tested on in-memory fake; real AdbDevice untested
- [x] Devices UI: discover, pair, connect, device tabs, drag between local and device (Playwright vs mock only)

## Phase 9 — Power utilities
- [x] Batch renamer (core, tests)
- [x] Duplicate finder (core, tests)
- [x] Speed test (core; results approximate, page cache)
- [x] Shredder (core, overwrite verified); SSD warning shown in UI
- [x] Tools UI (rename preview/apply, dupes, speed, shred confirm, diagnostics toggle/export) vs mock. Paths are typed one per line: no native file picker yet

## Phase 10 — Android + TV polish
- [ ] Kotlin plugin, permissions flow
- [ ] TV leanback entry, D-pad focus audit

## Look
- [x] Geist everywhere (chrome, sizes, dates, paths, treemap labels) with tabular figures; code previews use the system monospace. Teal accent, neutral file icons (variant A of the design vote). Replaces Inter, Outfit and JetBrains Mono. Verified vs mock; not yet seen on Windows

## Explorer upgrades
- [x] Sidebar: Recents, Bookmarks (toolbar button, right-click removes), Storage, Places, Devices; sections fold and persist. Verified vs mock only
- [x] Right-click Properties opens the Windows properties dialog (`SHObjectProperties`); falls back to the in-app panel. Type-checks for Windows, NEVER run. [UNCERTAIN] whether the dialog stays open without its own message loop; the Tauri main thread should keep it alive
- [x] QuickLook PDF via pdf.js (first 30 pages, lazy chunk). Verified vs mock in Chromium; CSP now allows `asset:` in connect-src; NOT yet seen in WebView2
- [x] Search this computer (Ctrl+K): background name index of every drive (skips symlinks, node_modules, .git, Recycle Bin), All/Folders/Programs/Files filter, Enter opens, Ctrl+Enter shows in folder. Core tested on Linux (5 tests). Walk-based, not MFT: first index of a big drive may take minutes and use RAM. Programs are .exe, .msi and .lnk files by name


- [x] Responsiveness: file listing, volumes, copy/move/rename/trash/delete, properties, archive, rename and shred commands run on a worker thread (plain `fn` commands run on the UI thread and froze the window while the index walked a busy disk). Index walk runs in Windows background mode. Cause of the reported freeze is [PLAUSIBLE], not confirmed

- [x] New folder / New text document: right-click empty space or Ctrl+Shift+N, name prompt with a free default ("New folder (2)"), new item selected, Undo sends it to the Recycle Bin. Never overwrites. Core tested; UI verified vs mock only

## Phase 7 — Program uninstaller (Revo-style)
- [x] Core (Linux-tested): Uninstall-key parser, leftover matcher with Safe/Moderate/Advanced depth, protected-name and registry-key allow lists, install-size fill, env roots
- [x] UI: Programs view (search, sort, scan depth, optional restore point, Uninstall, Forced uninstall) and leftover review (likely items ticked, confirm, Recycle Bin, .reg backup). Verified vs mock only (14 Playwright checks)
- [~] Windows layer (winreg list, `cmd /C` uninstall run, `Checkpoint-Computer`, `reg export` + `reg delete`) type-checks for the Windows target but has NEVER been run. Needs a real Windows test, ideally on a throwaway program
- [x] Verified on Windows by user: real program list (134 programs), column sorting, forced-uninstall leftover scan, administrator prompt, elevated delete of an HKLM Uninstall key (Borderlands 4). Not yet verified: running a program's own uninstaller, restore point, HKCU keys, file and folder leftovers. Files and folders in Program Files still cannot be deleted elevated. Core job runner, allow-list re-check and expiry are tested on Linux
- [x] Bulk uninstall: checkbox column, shift-range, select all, one batch (sequential uninstallers, Stop button, one restore point), one grouped leftover review, one admin prompt. A cancelled or failed uninstaller leaves that program's leftovers unticked with a warning. Verified vs mock only; not yet run on Windows
- [ ] NOT built: Hunter mode (crosshair picker), Android uninstall, Autorun manager, Browsers cleaner
- Known limits: uninstallers that hand off to a second process can return before they finish, so scan leftovers after the program is gone; the restore point and some uninstallers need administrator rights

## Search palette: app-style results
- Start Menu shortcuts rank first as "Apps" with their own icons (PNG via `file_icons`, Windows only), grouped under Apps / Programs / Folders / Files headers.
- Toolbar "New folder" button and a footer in each pane (+ New folder, item count).
- Icon extraction is unverified on Windows; Store shortcuts without a target fall back to the shortcut icon.

## Cleaner: Windows Update downloads
- Cause of "Cleaned 0 B, N skipped": the folder needs administrator rights and TidyX itself never runs elevated.
- New elevated op `clean_windows_update` (no path in the job; folder from `SystemRoot`). It stops wuauserv and bits, empties `SoftwareDistribution\Download`, restarts only the services it stopped. The UI sends admin targets through it after a UAC prompt.
- Unverified on Windows.

## Tools: Disk speed per device
- Pick a drive, run the test on it (system drive uses the temp folder), see device type, filesystem, free space and TRIM state.
- Advice from rules of thumb (HDD defrag, TRIM off, low free space, USB port, slow sequential or small writes). Buttons only open Optimize Drives, Storage settings or the Cleaner; no system setting is changed.
- Device facts come from PowerShell and `fsutil` on Windows. Unverified on Windows; thresholds are heuristics.

## Cleaner: more targets, remembered choices
- [x] Chrome cache off by default (opt-in); other browser caches unchanged
- [x] Remember last ticked targets (localStorage `tidyx.cleaner.v1`); Advanced never remembered as ticked
- [x] New targets: Windows error reports (Safe), Discord cache (opt-in, blocks while Discord runs)
- Core and vitest tested on Linux; not run on Windows
- [x] Auto updater: `tauri-plugin-updater` 2.x (desktop only), signed with the minisign key in `tauri.conf.json`. Checks GitHub `latest.json` on launch (Settings toggle, default on) and via "Check now". Asks before installing. Builds need `TAURI_SIGNING_PRIVATE_KEY` and its password, and `latest.json` must be uploaded with each release. Compiles on Linux; NOT run on Windows
- [ ] FancyZones snap with Shift: NOT started (needs Windows testing)
- [ ] Disk speed improvements: deferred to next release

## Search palette: speed
- Query scan runs in parallel chunks (1M names: about 10-36 ms on 4 cores, was 29-56 ms, release build, synthetic index).
- No debounce; stale replies are dropped. Footer shows result count and query time in ms.
- Timing is measured in the UI around the IPC call. Not run on Windows.

## Audit 2026-12-14 (details in SPEC §7-9)
- [x] Repo audited from code on Linux; governance files already existed, so this pass corrected `CLAUDE.md` and extended `.claude/settings.json` deny list instead of recreating them
- [x] Build check, Linux, commit 033f6b4: `cargo check` passes; `cargo test` 106 + 10 passed, 0 failed; `npm test` 67 passed (16 files). `cargo check -p tidyx` (Tauri shell) not re-run here
- [ ] 100k-entry browse benchmark: NOT run, no fixture exists (SPEC A1)
- [ ] Real-drive MFT scan: NOT built; no benchmark possible without Windows (A5)
- [ ] ADB real-device pairing and transfer: NOT tested, no device here (A6, A7)
- [ ] `list_dir` skips unreadable entries instead of failing the folder: NOT fixed, proposed (A2)
- [ ] `notify` watcher: NOT built (A3)
- Next step: add the 100k fixture and smoke test (SPEC §8 item 1)

## Vote round 1 (2026-12-17): Arke-style speed and features
Verified: `cargo test` (core), `npm test`, `npm run typecheck` on Linux; UI checked vs mock in Chromium. `cargo check -p tidyx` could NOT run (no WebKit libs): `cmds.rs`/`lib.rs` edits are uncompiled. Nothing run on Windows.
- [x] S3 `list_dir` skips unreadable entries (test)
- [x] S4 folder watcher: core `explorer::watch` (debounced, 1 test); shell command `watch_dir` + `fs://changed` UI refresh. Windows behaviour untested
- [x] S5 listing cache already existed (stale-while-revalidate); now capped at 100 folders
- [x] S6 Recycle Bin delete batched via `trash::delete_all`. [UNKNOWN] whether it is faster on Windows: not measured
- [ ] S2 streaming listing: NOT built. Measured on Linux: `list_dir` of 100k files 250 ms (ignored test `bench_100k`). Needs a Windows measurement first
- [x] F1 icon grid view (virtualized). NOT built: thumbnails, Columns view
- [x] F2 per-folder sort + view memory (500 folders, tested)
- [x] F4 Shelf (context menu Add to shelf; Copy/Move here). UI only
- [x] F5 sync browsing (back/up/subfolder, tested) + compare marks (name missing or size differs; uses the other pane's cached listing)
- [x] F9 docked preview pane (Settings toggle). NOT built: syntax highlighting
- [x] P1 conflict prompt (Skip / Keep both / Replace for all; core `conflicts` tested)
- [x] P2 undo of Recycle Bin delete via `trash::os_limited` (not tested: needs a real trash)
- [x] P4 UI scale 80-150% (CSS zoom, clamped, tested)
- [~] P3 only "Open in Windows Explorer" in the folder menu. Default folder handler NOT built (registry, Windows-only, needs your sign-off on design)
- [x] New: Compress to ZIP… with chosen folder and name (core, 2 tests); Move to… with remembered destinations; shift + hold 1 s preview (files, images, video, folders list contents)

## Themes (2026-12-17)
- [x] Obsidian Glass, Nordic Slate, Linear Dark added as optional themes in Settings > Appearance; default stays Glass; choice persists (`tidyx.theme.v1`, tested). Visual direction from Luke's mocks, checked vs mock data in Chromium only; not seen on Windows
- NOT built (mock elements): file tags column (tags were voted Skip), IOPS telemetry card, thumbnails in grid, "Ready" badges, command-palette search bar and inline row key hints (only quiet kbd badge styling)
