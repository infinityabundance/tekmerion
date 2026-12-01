# XCII.5 — provenance reconciliation: generation tree vs receipt commit

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Purpose:** resolve the apparent discrepancy flagged in review — the coverage report cited
  `bd5037f` while the evaluation receipt named `0f8f680` — against actual git history, and record
  that the 48-answer claim is unaffected.

## The two commits

```
$ git --no-pager log -1 --format='%H %ci %s' 0f8f680
0f8f680... 2026-12-01 09:40:47 +0000 XCII.1: unify x86 semantics tables; cost ledger; fix stale NatMul2 test refs
$ git --no-pager log -1 --format='%H %ci %s' bd5037f
bd5037f... 2026-12-01 10:58:45 +0000 XCII.1: unified official s2n-bignum-bench evaluation — 48/48 OK
```

- `0f8f680` is the **compiler tree** the 48 answers were generated from (the receipt's stated tree;
  the evaluator run started 2026-12-01 09:59:27, after this commit).
- `bd5037f` is the commit that **records** the run and commits its receipts and the answer CSV.

## Why the claim is unaffected

```
$ git --no-pager diff --stat 0f8f680 bd5037f -- src/ tools/
(empty)
```

No compiler source differs between the generation tree and the receipt commit; the intervening
commits touch only `TODO.md` and `research/` receipts/protocols. Therefore the 48 answers are
emitted byte-identically at `0f8f680` and at `bd5037f`, and "cited `bd5037f`, generated at
`0f8f680`" is a **documentation difference, not a provenance defect**. Per AGENTS.md §4 the claim
is kept and the document difference is named.

## Changes made

- `research/axis-a/REPORT.md`: the verdict-source line now states both commits explicitly and
  notes the empty `src/ tools/` diff.
- No counts change: still 48/898 official (24 ARM + 24 x86).
