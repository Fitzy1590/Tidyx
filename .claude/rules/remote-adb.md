---
paths:
  - "src/lib/remote/**"
  - "src/components/remote/**"
  - "crates/core/src/remote/**"
---
# Remote ADB engine

- Pairing: Android 11+ TLS pairing with 6-digit code. Discovery via mDNS `_adb-tls-pairing._tcp` and `_adb-tls-connect._tcp`.
- Legacy fallback: TCP 5555. Label it "Legacy (unencrypted)" in UI.
- Pairing keys go to OS keystore only. Never write keys, codes or auth tokens to logs; `diag` redaction must cover them.
- Remote paths use `adb://<serial>/<abs path>`. Treat remote names as untrusted: sanitize before creating local files (reject `..`, reserved Windows names, trailing dots/spaces).
- Transfers run as jobs with progress events; cancel must close the sync stream cleanly.
- APK install requires explicit confirm showing package name and size.
- Do not claim SDB/Tizen support. Out of scope for v1.
