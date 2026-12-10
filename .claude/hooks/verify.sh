#!/usr/bin/env bash
# Stop hook: offline build/test verification. Exit 2 blocks stop and returns stderr to Claude.
set -uo pipefail
input="$(cat)"
# Avoid loops: if Claude is already continuing because of this hook, allow stop.
if echo "$input" | grep -q '"stop_hook_active"[[:space:]]*:[[:space:]]*true'; then exit 0; fi
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
fail=0
if [ -f src-tauri/Cargo.toml ] && command -v cargo >/dev/null; then
  cargo check --offline --manifest-path src-tauri/Cargo.toml -q 2>/tmp/tidyx-verify.log || fail=1
  [ $fail -eq 0 ] && { cargo test --offline --manifest-path src-tauri/Cargo.toml -q >>/tmp/tidyx-verify.log 2>&1 || fail=1; }
fi
if [ -f package.json ] && [ -d node_modules ]; then
  npx --no-install tsc --noEmit >>/tmp/tidyx-verify.log 2>&1 || fail=1
  npx --no-install vitest run >>/tmp/tidyx-verify.log 2>&1 || fail=1
fi
if [ $fail -ne 0 ]; then
  echo "Verification failed. Last lines:" >&2
  tail -n 40 /tmp/tidyx-verify.log >&2
  exit 2
fi
exit 0
