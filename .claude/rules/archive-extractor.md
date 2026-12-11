---
paths:
  - "src/lib/archive/**"
  - "src/components/archive/**"
  - "crates/core/src/archive/**"
---
# Archive extractor

- Zip-slip guard on every format: reject `..` components, absolute paths, drive prefixes, UNC prefixes. Test with malicious fixtures.
- Do not extract symlink entries that point outside the destination.
- RAR: extract only (UnRAR licence). Never add RAR creation.
- Smart Extract: single top-level folder → extract as-is; otherwise create `<ArchiveName>/`.
- Encrypted archives: prompt for password in modal; never log or persist the password.
- Disk space check before extract: compare uncompressed total to free space; warn if short.
- Recent destinations: last 10, stored in app config, paths only.
