# Duplicate review — every duplicate identifier

Recorded duplicate identifiers: 1.  Reviewed: 0.  Unreviewed: 1.

| Verdict | Count |
|---|---:|
| unreviewed | 1 |

A `duplicate` verdict is a justified collapse: the canonical id remains
authoritative and this occurrence is only a pointer.  A `distinct` verdict
re-opens the occurrence as its own requirement under a stable derived id;
the id is based on the re-used identifier plus the section slug, so ordinary
reordering does not change it.  No collapse happens without a rationale.

| Duplicate ID | Base ID | Verdict | Final ID | Rationale |
|---|---|---|---|---|
| `T1.2#2` | `T1.2` | unreviewed | `T1.2#2` | no recorded decision; kept as duplicate pending review |
