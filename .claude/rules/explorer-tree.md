---
paths:
  - "src/lib/explorer/**"
  - "src/components/explorer/**"
  - "crates/core/src/explorer/**"
---
# Explorer tree and tabs

- Tree children load lazily on expand. Never walk the whole subtree to render the sidebar.
- File lists over 500 rows use `@tanstack/react-virtual`. Never render all rows.
- Each tab owns: path, history (back/forward), sort, view mode, selection, scroll offset. Tab switch must not refetch if the watcher has no changes.
- Delete defaults to trash (`trash` crate). Permanent delete only via Shift+Del or explicit toggle, and always confirmed.
- Recursive operations must not follow symlinks or junctions. Test exists for this; keep it green.
- Copy/move conflicts: ask / skip / rename / overwrite. Default is ask.
- Paths shown in UI use Geist with tabular figures. Sizes use binary units (KiB, MiB, GiB) with one decimal.
- Every destructive batch writes to the operation journal (SPEC §3).
