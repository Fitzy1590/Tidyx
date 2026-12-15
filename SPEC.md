# TidyX — Product Specification

Status: Phase 1 draft (2026-12-10). Owner sign-off pending.
Confidence tags: [ESTABLISHED] confirmed fact, [PLAUSIBLE] strong inference, [UNCERTAIN] verify before acting.

## 1. Scope

| Platform | Target | Shell |
|---|---|---|
| Windows 10 1809+ / 11 (x64, ARM64) | Desktop | Tauri 2 + WebView2 |
| Android 10+ (API 29+) phones, tablets | Mobile | Tauri 2 Android + Kotlin plugin |
| Android TV / Google TV (API 29+) | 10-foot UI, D-pad | Same APK, leanback launcher entry |

Out of scope for v1: macOS, Linux, iOS, Tizen. Note: "SDB" is Samsung's Tizen bridge, not Android. v1 ships ADB only. [ESTABLISHED]

### 1.1 Stack decision
- Tauri 2 single codebase. Tauri 2 supports Windows desktop and Android targets. [ESTABLISHED]
- Rust owns all filesystem, scanning, archive, hashing and network work. Frontend never touches the disk directly.
- C# WinUI 3 is NOT used. Rationale: second UI stack doubles UI work; the Win11 context-menu handler can be written in Rust with the `windows` crate. [PLAUSIBLE]
- Kotlin is used only inside a Tauri plugin for Android APIs Rust cannot reach (SAF, MediaStore, StorageManager intents, TV focus).
- Frontend: React 19 + TypeScript + Vite. Virtualization with `@tanstack/react-virtual`. State with Zustand.

## 2. Design system

### 2.1 Themes
| Theme | Surface | Notes |
|---|---|---|
| Obsidian Glass (default) | bg `#0B0E14`, panel `rgba(255,255,255,0.05)`, blur 20px, border `rgba(255,255,255,0.08)` | Ships on all platforms |
| Fluent Mica | Windows 11 Mica via `window-vibrancy` crate; transparent webview | Windows 11 only; falls back to Obsidian on Win10 [PLAUSIBLE] |
| Neumorphic Dark | bg `#151A23`, dual shadows `#0D1117` / `#1D2430` | Low contrast risk: must pass 4.5:1 for text |

### 2.2 Tokens
- Accent teal `#00F2FE` (focus, selection, active tab). Emerald `#10B981` (success, Safe). Amber `#F59E0B` (Caution). Red `#EF4444` (Advanced, destructive).
- Text: primary `#E6EDF3`, secondary `#8B95A7`, muted `#5B6577`.
- Spacing: 8px grid (4px allowed for icon nudges only). Radius: 6 / 10 / 14.
- Type: Geist 500 headings, Geist 400/500 controls and data (sizes, dates, paths, hashes) with tabular figures; code previews use the system monospace. Fonts bundled offline (all SIL OFL). [ESTABLISHED]
- Touch targets ≥ 44×44px on every platform. Desktop rows may render at 32px visual height but hit area extends to 44px on touch input.
- Icons: one stroke icon set (Lucide), 1.5px stroke. No emoji in UI.
- Banned: purple-to-pink gradients, neon glow blobs, gradient text, uppercase tracked labels, pulsing decorations.

### 2.3 Layout
- Left: expandable tree sidebar (resizable, 220–480px).
- Top: tab bar (multi-tab, middle-click close, Ctrl+T / Ctrl+W / Ctrl+Tab).
- Center: file list (details / grid), optional dual-pane split (F3 toggle).
- Bottom: status telemetry bar (selection count, selection size, free space, transfer queue, scan state).
- Android phone: tree becomes a drawer; tabs become a horizontal chip strip; dual-pane off below 840dp width.
- Android TV: D-pad focus ring (2px teal), no hover-only actions, every action reachable via Menu key.

### 2.4 Performance budgets (acceptance)
| Metric | Budget |
|---|---|
| Tab switch | < 16ms (one frame), state kept in memory |
| Open folder with 100k entries | first paint < 300ms, scroll 60fps |
| Cold start (Windows, SSD) | < 800ms to first interactive frame |
| Idle RAM | < 150MB desktop |

## 3. Safety contract (applies to all destructive actions)
1. Delete defaults to Recycle Bin (Windows) / app trash folder (Android). Permanent delete requires Shift+Del or explicit toggle.
2. Cleaner and shredder run a dry-run first and show exact file count and bytes.
3. Every destructive batch writes an operation journal (`%LOCALAPPDATA%/TidyX/journal/`) with paths and outcome.
4. Never follow symlinks or junctions during recursive delete. [ESTABLISHED risk: junction loops and out-of-tree deletes]
5. Elevated actions require a separate elevated helper process; the main UI never runs elevated.

## 4. Subsystems

### 4.1 Explorer core (`src/lib/explorer`, `src/components/explorer`, `crates/core/src/explorer`)
- Lazy tree: children load on expand via `list_dir(path, depth=1)`. Cache invalidated by filesystem watcher (`notify` crate).
- Multi-tab: each tab holds path, history stack, sort, view mode, selection, scroll offset.
- Dual-pane: two independent tab groups; F5 copy / F6 move to opposite pane.
- File ops: Copy, Move, Rename, Trash, Permanent Delete, New Folder, Properties (size, timestamps, attributes, hash on demand).
- Drag-and-drop between panes, tabs, tree nodes and to/from Windows Explorer (OS drag via Tauri drag-drop events).
- Acceptance: 100k-entry folder test fixture scrolls without dropped frames on reference hardware.

### 4.2 Remote device engine (`src/lib/remote`, `src/components/remote`, `crates/core/src/remote`)
- Pairing (Android 11+): `adb pair` flow with 6-digit code; discovery via mDNS service `_adb-tls-pairing._tcp`, connection via `_adb-tls-connect._tcp`. [ESTABLISHED]
- Legacy: TCP 5555 after `adb tcpip 5555` (requires one USB session or a device that exposes it). [ESTABLISHED]
- Implementation: native Rust ADB client (candidate crate `adb_client`) so Android-to-TV works without a bundled `adb` binary. [UNCERTAIN] — verify crate supports TLS pairing (SPAKE2) before committing; fallback is bundling platform-tools `adb.exe` on Windows only.
- Remote mount: remote paths appear as a tab with scheme `adb://<serial>/sdcard/...`. Listing via `ls`-free sync protocol (`LIST`/`STAT`), transfer via `SEND`/`RECV`.
- Transfers: queued, resumable at file granularity, live bytes/s and ETA in status bar. APK drop triggers install prompt (`pm install`).
- Security: pairing keys stored in OS keystore (Windows Credential Manager / Android Keystore). Never logged.

### 4.3 Disk analyzer (`src/lib/disk`, `src/components/disk`, `crates/core/src/disk`)
- Windows elevated path: open `\\.\C:` and parse `$MFT` records directly (candidate crate `ntfs`). Requires Administrator. [ESTABLISHED requirement] Speed claims to be measured, not promised.
- Non-elevated path: parallel walker (`jwalk` or `rayon` + `std::fs`). Used on Windows without admin, non-NTFS volumes, and Android.
- Output: compact tree (u32 ids, interned names) sent to frontend in chunks.
- Treemap: squarified layout with cushion shading on `<canvas>`; click to zoom, breadcrumb to zoom out, color by extension group.
- Extension breakdown table: extension, count, total bytes, % of volume.
- Android: scans shared storage only; `Android/data` and `Android/obb` are not readable on Android 11+ without root. [ESTABLISHED]

### 4.4 Archive extractor (`src/lib/archive`, `src/components/archive`, `crates/core/src/archive`)
| Format | Crate | Note |
|---|---|---|
| ZIP | `zip` | [ESTABLISHED] |
| 7Z | `sevenz-rust` | [PLAUSIBLE] verify AES and solid-block support |
| RAR | `unrar` (UnRAR source licence: extract only, no create) | [ESTABLISHED] licence restriction |
| TAR, GZ, BZ2, XZ | `tar`, `flate2`, `bzip2`, `xz2` | [ESTABLISHED] |
| ISO | `compress-tools` (libarchive) or dedicated ISO 9660 reader | [UNCERTAIN] libarchive on Windows adds a C build dependency |
- Path traversal guard: reject entries with `..`, absolute paths, or drive prefixes (zip-slip). Mandatory test.
- Actions: Extract Here, Extract to `<ArchiveName>\`, Smart Extract (single root folder → extract as-is, else wrap in folder).
- Destination modal: recent paths (last 10), create-subfolder toggle, overwrite policy (ask / skip / rename / overwrite).
- Windows shell: Win11 top-level context menu requires an `IExplorerCommand` handler plus package identity (sparse MSIX). Legacy registry verbs appear only under "Show more options". [ESTABLISHED]

### 4.5 Junk cleaner (`src/lib/cleaner`, `src/components/cleaner`, `crates/core/src/cleaner`)
| Target | Risk | Platform |
|---|---|---|
| `%TEMP%`, `C:\Windows\Temp` (skip files in use) | Safe | Win |
| Chrome, Edge, Brave `Cache`, `Code Cache`, `GPUCache` per profile | Safe | Win |
| Firefox `cache2` | Safe | Win |
| Thumbnail cache `thumbcache_*.db` | Caution (Explorer must restart) | Win |
| `C:\Windows\SoftwareDistribution\Download` | Advanced (needs admin, stop `wuauserv`) | Win |
| Crash dumps, `*.log` in known app folders | Caution | Win |
| Own app cache, user-readable `.cache` dirs in shared storage | Safe | Android |
| Other apps' caches | System dialog via `StorageManager.ACTION_CLEAR_APP_CACHE` (API 30+, needs `MANAGE_EXTERNAL_STORAGE`) | Android [PLAUSIBLE] verify |
- Browser caches skipped with a warning while the browser is running.
- UI: grouped checkboxes, live reclaimable total, risk badge per row, dry-run list before clean.

### 4.6 QuickLook preview (`src/lib/preview`, `src/components/preview`, `crates/core/src/preview`)
- Spacebar toggles overlay; arrow keys move selection while open; Esc closes.
- Images (incl. large: downscaled thumbnail first), video/audio via HTML5 media + Tauri asset protocol, PDF via `pdf.js`, Markdown via `markdown-it` (sanitized), code via `shiki`.
- 4K video: depends on WebView2 codecs. HEVC needs the Windows HEVC extension. [ESTABLISHED] H.264/VP9/AV1 expected to work. [PLAUSIBLE]
- Audio waveform computed in Rust (`symphonia`) and drawn on canvas.

### 4.7 Power utilities (`src/lib/tools`, `src/components/tools`, `crates/core/src/tools`)
- Batch renamer: pattern tokens (`{name}`, `{n:3}`, `{date}`) and regex with live preview; collision detection before apply; undo via journal.
- Duplicate finder: group by size → partial hash (first 64KB) → full SHA-256. Hard links detected and excluded.
- Speed test: sequential read/write (1MB blocks) and random 4K, with unbuffered I/O (`FILE_FLAG_NO_BUFFERING`) on Windows. Android results labelled approximate (page cache). [PLAUSIBLE]
- Shredder: N-pass overwrite then delete. UI must state: overwrite is not reliable on SSDs and flash (wear levelling, TRIM); recommend full-disk encryption. [ESTABLISHED]

### 4.8 Diagnostics (`src/lib/diag`, `crates/core/src/diag`)
- Toggle in Settings, default OFF. When off: no log file opened, log macros compile to a level check only.
- Redaction filter: tokens, passwords, cookies, ADB pairing keys, API keys → `[REDACTED]`. Unit tests required.
- "Export diagnostic package": one `.txt` with app version, OS, sanitized settings snapshot, last 2000 log lines with timestamps.

## 5. Quality gates
- Rust: `cargo clippy -D warnings`, `cargo test`. Frontend: `tsc --noEmit`, Vitest.
- Mandatory tests: zip-slip guard, symlink non-follow on delete, redaction filter, renamer collision detection, 100k virtualization smoke test.
- Accessibility: WCAG 2.1 AA contrast, full keyboard navigation, D-pad navigation on TV.

## 6. Open decisions (owner input needed)
1. Frontend framework: React (default here) vs SolidJS (smaller, faster) vs Svelte.
2. Distribution: MSIX (needed for Win11 top-level context menu) vs plain installer + legacy verbs.
3. Android store: Play Store restricts `MANAGE_EXTERNAL_STORAGE` to approved file managers; may need sideload/F-Droid build. [ESTABLISHED policy; approval outcome UNKNOWN]
4. Licence of TidyX itself (affects `unrar` and libarchive linking).

## 7. Audit findings (2026-12-14, from code on `main` at 033f6b4)
Method: read source, ran `cargo check`, `cargo test`, `npm test` on Linux. No benchmark was run. Windows-only paths (MFT raw read, elevated helper, WebView2) and ADB devices cannot run in this environment.

| # | Area | Finding | Tag |
|---|---|---|---|
| A1 | Virtualization | `FilePane`, `TopFiles`, `UninstallView` use `@tanstack/react-virtual`. Smoke tests for 100k rows now exist (`list.rs`, `browse100k.test.ts`); `list_dir` took 401 ms in a Linux debug build, so the §2.4 budget is still unverified end to end. | [ESTABLISHED] |
| A2 | Listing | `list_dir` returns every entry in one `Vec` over one IPC call, and `e.metadata()?` aborts the whole listing if one entry fails. Large folders pay full serialization before first paint. | [ESTABLISHED] code; impact [UNCERTAIN] until measured |
| A3 | Watcher | §4.1 specifies a `notify` watcher. `notify` is not a dependency; no watcher exists. | [ESTABLISHED] |
| A4 | Search index | Name index is in-memory `Vec`, built by walking drives (not MFT). First index of a large drive can be slow and RAM-heavy (already noted in FEATURE_PROGRESS). | [ESTABLISHED] |
| A5 | MFT | `disk/mft.rs` parses a generic `Read + Seek` and passes a synthetic-image test. Nothing opens `\\.\C:` and `elevated.rs` has no MFT op, so no real-drive scan exists. "Sub-second" is unmeasured. | [ESTABLISHED] |
| A6 | ADB discovery | Discovery uses `adb_client` mDNS (`_adb-tls-connect._tcp`, `_adb-tls-pairing._tcp`). Pairing needs a running `adb` server (`ADBServer::pair`). SSDP is not used and is not part of ADB. | [ESTABLISHED] |
| A7 | ADB sockets | Real `AdbDevice` push/pull has no test; the in-memory fake is the only transfer test. Drops, reconnect and resume are unbuilt. | [ESTABLISHED] |
| A8 | Memory leaks | Not audited at runtime; no leak found by reading, none ruled out. | [UNKNOWN] |
| A9 | Governance | `CLAUDE.md` still described Phase 2 as future and a nonexistent `plugins/tidyx-android/`. Fixed in this change. | [ESTABLISHED] |

Not supported by code: SDB/Tizen (out of scope, §1), Android and TV (no Kotlin plugin), drag-and-drop to Windows Explorer (not verified).

## 8. Prioritized roadmap (proposal, nothing here is built by this change)
1. **Measure first.** Add a 100k-entry fixture and a Vitest/Playwright smoke test for `FilePane` (closes A1, §5 mandatory test).
2. **Listing path.** Test `list_dir` with an unreadable entry, skip bad entries instead of failing the folder, then chunk results to the UI (A2).
3. **Raw volume open + elevated MFT op** in `tidyx-elevated.exe`, then measure on real NTFS drives (A5). Needs a Windows machine.
4. **Real-device ADB test** on one phone and one Android TV: pair, list, push, pull, cancel, Wi-Fi drop mid-transfer (A6, A7).
5. **Watcher** (`notify`) to invalidate tab and tree caches (A3).
6. **QuickLook gaps:** syntax highlighting, audio waveform, HEVC check.
7. **Shell integration** for Extract Here (needs MSIX decision, §6.2).
8. **Android and TV** Kotlin plugin.

Immediate next step: item 1, because every performance claim in the target depends on a number we do not yet have.

## 9. Candidate upgrades (unverified, evaluate before adopting)
- Chunked/streamed `list_dir` via Tauri channel instead of one Vec. [PLAUSIBLE]
- `symphonia` waveform in Rust and `shiki` highlighting, both already named in §4.6. [PLAUSIBLE]
- Bundled `adb` fallback for pairing if no server is present (§4.2 fallback). [UNCERTAIN]
