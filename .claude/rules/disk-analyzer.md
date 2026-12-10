---
paths:
  - "src/lib/disk/**"
  - "src/components/disk/**"
  - "crates/core/src/disk/**"
---
# Disk analyzer

- MFT reading runs only in `tidyx-elevated.exe`. Main process never requests admin.
- MFT path is NTFS only. FAT32/exFAT/ReFS and Android use the parallel walker.
- Size tree uses u32 node ids and interned names. Stream to frontend in 5k-node chunks.
- Report allocated size and logical size separately; default display is allocated.
- Hard links counted once. Skip reparse points (no junction follow).
- Treemap layout (squarify) is a pure function in `src/lib/disk/` with unit tests. Runs in a Web Worker for >50k nodes.
- Never publish speed claims in UI copy. Show measured scan time only.
