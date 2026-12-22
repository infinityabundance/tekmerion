# XCII.455 provenance erratum (T11.135.2 / T11.135.3)

- **Task:** T11.135.2 / T11.135.3 — record the xcii455 provenance drift and the
  preserved original failure-store content addresses.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Historical receipt left untouched in content:** `research/receipts/xcii455-modular-close.md`.
- **Failure-store records left untouched:** `research/failures/events/*.json` are
  content-addressed; no existing record bytes were edited or rewritten.

## 1. What changed in the xcii455 receipt

The two n25519 failure events were recorded on 2026-12-10 against the then-current
receipt bytes:

- original receipt SHA-256:
  `98ce8c9de3f214a83d47eb5f8a87fe3fb78680e370b5531b7ae1754e9d9ef549`
  (`git show b8ec4d2e^:research/receipts/xcii455-modular-close.md | sha256sum`).

T11.134.5 (commit `b8ec4d2e`) appended an append-only repository-state correction
section to the end of the receipt:

```diff
@@ -276,3 +276,9 @@ named**: from "a modular reduction of the product-plus-addend" to "`REDUCE_STEP_
 (single-round conditional value lemma) + its five-round `MOD_STEP` application + the
 instruction-level simulation", with the composition law and the two ring steps now
 kernel-checked and the reduction arithmetic confirmed by replay.
+
+## Repository-state correction (T11.134.5)
+
+<!-- receipt-state-lint: corrected -->
+
+The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
```

The original 278 lines were not changed; only the 6-line correction section was
appended. The current receipt SHA-256 is:

- current receipt SHA-256:
  `518a05a797ff988ec3e10a0d6b080a7e4d1f607fce8869bd4db6c098fef89c71`
  (`sha256sum research/receipts/xcii455-modular-close.md`).

The failure store's `verify` command therefore reports the two n25519 events as
`PROVENANCE_DRIFT` with `recorded 98ce8c9d...` and `current 518a05a7...`; this is
non-fatal and preserves the old records.

## 2. Original content-addressed record digests and parent (preserved)

| event | original digest (committed address) | parent (committed) |
| --- | --- | --- |
| n25519 coarse residual (`.../close`) | `90ad1a7542b5945615b037707bbd3544c135fa9aaae92fb98eb56fe49710f24d` | `null` |
| n25519 refined residual (`.../close-refined`) | `fec891158671822410fc3e29a3e5264b8d6dd870a72e42ff2a22da74e4aaad69` | `90ad1a7542b5945615b037707bbd3544c135fa9aaae92fb98eb56fe49710f24d` |

Both events record provenance `{"path":"research/receipts/xcii455-modular-close.md","sha256":"98ce8c9de3f214a83d47eb5f8a87fe3fb78680e370b5531b7ae1754e9d9ef549"}`.
The refined event's `parent` remains the original coarse event address
`90ad1a7542b5945615b037707bbd3544c135fa9aaae92fb98eb56fe49710f24d`.

## 3. Freshly seeded addresses under the current receipt (informational)

A fresh `failure_store seed-real` against the current repository computes the
same canonical event content with the current receipt digest
`518a05a797ff988ec3e10a0d6b080a7e4d1f607fce8869bd4db6c098fef89c71`, yielding:

| event | current-content address | parent (current-content) |
| --- | --- | --- |
| n25519 coarse residual (`.../close`) | `9faf404b6d7c1ca318432ab50160e0362cb66e1463feffe7bb94d4ca5a679f43` | `null` |
| n25519 refined residual (`.../close-refined`) | `78bff674fbe4bf07c87a6c68eac050c57cdb72bad621e47cda2072746281c99a` | `9faf404b6d7c1ca318432ab50160e0362cb66e1463feffe7bb94d4ca5a679f43` |

These addresses are **not** substituted for the committed event records. The
committed store keeps the original digest `98ce8c9d...`, the original addresses
`90ad1a75...` / `fec89115...`, and the original parent `90ad1a75...`. The native
port asserts this exact original content/erratum and does not normalise the
different addresses into equality.

## 4. Erratum rule applied

The erratum is a documented record (this file) because rewriting existing
content-addressed bytes would change their addresses and destroy the store's
original evidence. It preserves the original digest and parent and records the
before/after receipt digests. The corresponding fixture update in
`tests/fixtures/t11_131_2a/failure_store_verify.txt` reflects the actual current
`verify` output (three provenance drifts: `emit.rs` plus the two n25519
receipt-provenance events).
