---
paths:
  - "src/lib/cleaner/**"
  - "src/components/cleaner/**"
  - "crates/core/src/cleaner/**"
---
# Junk cleaner

- Each target declares: id, label, platform, path resolver, risk (Safe / Caution / Advanced), needs_admin, blocking_process.
- Always scan (dry-run) before clean. Show exact file count and bytes per target.
- Skip files in use; report skipped count. Never force-unlock.
- Skip browser caches while that browser runs; tell the user which browser to close.
- Advanced targets are unticked by default and need a second confirm.
- Never delete outside the resolved target root. Canonicalize and prefix-check every path.
- Android: own cache deleted directly; other apps only via system `ACTION_CLEAR_APP_CACHE` dialog.
- Copy: plain and specific. "Frees 1.2 GiB" not "Boost your PC".
