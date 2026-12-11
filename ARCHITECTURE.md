# TidyX — Architecture

## 1. Process model
```
+----------------------------------------------------------+
| Tauri main process (Rust, user privilege)                |
|  commands: explorer | remote | disk | archive | cleaner   |
|            preview  | tools  | diag                       |
|  job runner (tokio) -> progress events -> frontend        |
+----------------------+-----------------------------------+
           IPC (invoke + events, serde JSON / binary chunks)
+----------------------v-----------------------------------+
| WebView (React/TS)                                        |
|  src/lib/<subsystem>  state + typed IPC wrappers          |
|  src/components/<subsystem>  views                        |
+----------------------------------------------------------+

Windows only: elevated step (Rust, Administrator, on demand). Today it is `tidyx.exe --elevated-job <file>`, relaunched through the Windows prompt: no window, fixed command set (`delete_registry_key`), allow-list checked again, jobs expire after 5 minutes. The MFT reader may later get its own `tidyx-elevated.exe`
  - MFT scan, Windows Update cache clean
  - talks to main process over a named pipe with a per-launch random token (planned for the MFT scan; the registry step uses a one-shot job file and a result file instead, next to each other in `%LOCALAPPDATA%\app.tidyx.desktop\jobs`)
Android only: Kotlin plugin (plugins/tidyx-android)
  - SAF tree access, MediaStore, StorageManager intents, Keystore
```

## 2. Rust crate layout (`crates/core/src` engines; `src-tauri/src/cmds.rs` command shell)
| Module | Responsibility | Key crates |
|---|---|---|
| `explorer` | list, stat, watch, copy/move/rename/trash/delete, properties | `notify`, `trash`, `walkdir` |
| `remote` | ADB pairing, mDNS discovery, sync protocol, transfer queue | `adb_client` (verify), `mdns-sd`, `tokio` |
| `disk` | MFT reader, parallel walker, compact size tree | `ntfs`, `jwalk`, `rayon` |
| `archive` | detect, list, extract, zip-slip guard | `zip`, `sevenz-rust`, `unrar`, `tar`, `flate2` |
| `cleaner` | target registry, scan, dry-run, clean | `sysinfo` (process check) |
| `preview` | thumbnails, waveform, text sniffing | `image`, `symphonia` |
| `tools` | renamer, duplicates, speed test, shredder | `sha2`, `regex` |
| `diag` | toggleable logger, redaction, export | `tracing`, `tracing-subscriber` |
| `jobs` | cancellable job runner, progress events | `tokio`, `tokio-util` |

## 3. IPC contract conventions
- Commands: `snake_case`, return `Result<T, AppError>`; `AppError { code, message, path? }`.
- Long work returns a `JobId`; progress on event `job://<id>` with `{done, total, bytes, rate, phase}`; cancel via `cancel_job(id)`.
- Large payloads (disk tree, 100k listings) stream in chunks of 5k entries to keep IPC messages small.
- Paths cross IPC as UTF-8 strings plus a `raw` base64 field when the OS path is not valid UTF-8 (Windows WTF-16 edge cases).

## 4. Frontend layout (`src`)
```
src/
  app/            shell, theme provider, routing between views
  lib/explorer/   tabStore, paneStore, fs ipc
  lib/remote/     deviceStore, transferQueue
  lib/disk/       scanStore, treemap layout (squarify, pure, unit-tested)
  lib/archive/    extractOptions, recentPaths
  lib/cleaner/    targetStore, reclaim math
  lib/preview/    previewRouter (mime -> viewer)
  lib/tools/      renamer pattern engine (pure, unit-tested)
  lib/diag/       toggle, export trigger
  components/<subsystem>/...
  styles/tokens.css
```

## 5. Data flow examples
**Open folder:** click tree node → `tabStore.navigate(path)` → `invoke('list_dir')` → chunks → virtual list renders visible rows only.
**Remote copy:** drag rows from local tab to `adb://` tab → `invoke('transfer_start', {src, dst})` → JobId → status bar subscribes to `job://id`.
**Disk scan:** `invoke('scan_volume', {path, elevated})` → if elevated and NTFS, spawn helper → stream tree chunks → treemap layout in a Web Worker → canvas draw.

## 6. Security boundaries
- Tauri capabilities: frontend gets only the commands above; no generic `fs` plugin scope.
- Asset protocol scope limited to paths the user has opened (for preview).
- Elevated helper accepts a fixed command set; validates every path.
- Secrets (ADB keys) live in OS keystore; `diag` redaction runs on every log line.

## 7. Testing strategy
- Rust unit tests per module; integration tests with temp dirs (`tempfile`).
- Fixtures: 100k-file synthetic folder generated at test time, malicious zip (zip-slip), symlink loop.
- Frontend: Vitest for pure logic (squarify, renamer, reclaim math); Playwright against `vite preview` for UI smoke.
