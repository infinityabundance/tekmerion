# Re-declaration of held-out Go targets against the r3 statement (T11.68.5)

- **Written:** 2026-12-10T00:40Z
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, HEAD `a45c963827637d5052fd963669670c43f4769c4b`
- **Supersedes, for the statement reference only:**
  `research/specs/go-holdouts-declaration.md` (2026-12-09T07:08Z, sha256
  `11d4a31ff4f3e0c7d487dbde4bf2b0110f3d8308ce8daf3d7547fe7fbd435392`). That
  file and its OpenTimestamps proof
  (`go-holdouts-declaration.md.ots`) are **kept unchanged as history**; this
  document adds the statement reference they lacked and does not restate or
  withdraw the holdout targets.

## 1. What the earlier declaration pinned

The earlier declaration does **not** pin a digest of the r2 statement. It names r2
by path in two places:

- *Purpose*: "its r2 specification was written by studying the body";
- *§1*: "`research/specs/go-addmulvvw-statement-r2.txt` was written by studying the
  compiled body (disassembly and HOL decode)".

No `bd9cb0b7…` and no other statement digest appears anywhere in it. The only
SHA-256 values it records are the two holdout **body** hashes, carried forward
unchanged in §3 below. So this is the "does not pin r2" case of the brief: the
check is recorded here, and the declaration is nevertheless re-anchored because the
path it does name is now known false (below).

The `.ots` proof beside the earlier declaration verifies it at sha256
`11d4a31f…`, i.e. the file as it stands today; `ots info` on that proof reports
four `PendingAttestation` calendar submissions (catallaxy, alice, bob, finney) and
**no** Bitcoin block attestation. It is calendar-only at the time of this check.

## 2. Why the r2 reference is superseded

`research/specs/go-addmulvvw-statement-r2.txt` has sha256
`bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f`. Whole-statement
evaluation of it (`tools/go_addmulvvw_concrete_gate.ml --whole-check`, T11.68.1b)
returns six `concrete_refutes` instances, all at `pc = sadr = 2^64`, because r2
asserts `pc < 2 EXP 64` as a conjunct of a bare universal conjunction. r2 is
therefore **false as written**, and no document may use it as the statement of
record.

It was superseded by `research/specs/go-addmulvvw-statement-r3.txt`, sha256
`32ba37264840e9664f0511c6c0a3276ea029ce0a1faad877ba05fbdc26435262`, which states the
same contract as an implication `A ==> C`; `pc = 2^64` is then outside the domain
(`input_inadmissible`) rather than a counter-example, and all 18 admissible
instances are `witness_satisfies`. Receipt:
`research/receipts/xcii409-verdicts-and-holdout.md`.

## 3. Statement of record and holdout targets (unchanged)

From **2026-12-10T00:40Z**, the specification of the development-exposed amd64
`addMulVVW1024` target, for the purpose of the earlier declaration, is **r3**,
sha256 `32ba37264840e9664f0511c6c0a3276ea029ce0a1faad877ba05fbdc26435262`.

The commitments to the two holdout bodies carry forward unchanged. Paths, sizes,
line ranges and hashes below are copied verbatim from the earlier declaration;
nothing was re-read, re-hashed against a body, disassembled, or analysed for this
document.

### Holdout 1 — arm64 `nat_arm64.s` (EXPOSED, not blind)

- Path: `/mnt/1tb_kingston/Tekmerion/.bench/goasm-arm64/nat_arm64.s`
- SHA-256: `e48ea304e2433cec8d480cac7d326cef2556eef5dc0852c0228c3c8280b55d53`
- Size: 1484 bytes, 69 lines. `TEXT` labels at lines 10, 15, 20, 24.
- Status: **EXPOSED — NOT BLIND** (prior disassembly on 2026-12-08, recorded in
  the earlier declaration's integrity finding). The forward-only constraint in
  the earlier §5 continues to bind.

### Holdout 2 — `math/big` `mulAddVWW` (amd64) (blind as to the assembly body)

- Path: `/usr/lib/go/src/math/big/arith_amd64.s`
- SHA-256: `388854f0d34f24afcc23c09b83a8dce7a6303c774dc9c0f2295a052ca12f2802`
- Size: 8884 bytes, 462 lines. `TEXT ·mulAddVWW` at line 237, block 237–301.
- Status: **blind as to the assembly body**, as stated in the earlier §3.

The exclusions of the earlier declaration (§4: amd64 `addMulVVW1536`/`addMulVVW2048`;
the arm64 `math/big` counterpart) are unchanged and are not repeated here.

## 4. Dated commitment

From 2026-12-10T00:40Z the bodies declared above remain unread, undisassembled,
unquoted, and unused to derive specifications until a frozen engine run has
executed and its state is recorded, exactly as in §5 of the earlier declaration.
This document changes the statement of record, not the holdout targets, and it
makes no claim that any body was unread before 2026-12-09T07:08Z.

## 5. Freeze / attestation

This re-declaration is frozen by the OpenTimestamps proof committed beside it
(`go-holdouts-declaration-r2.md.ots`), not by the engine freeze. The earlier
declaration's proof is retained as history and is not re-used to date this text.
The attestation level of this document's proof is recorded in
`research/receipts/xcii409-verdicts-and-holdout.md` after `ots stamp` and `ots
info`.

## 6. Method and limits

- The earlier declaration was read and its path references inspected; its `.ots`
  was verified to pin the current file's sha256 via `ots info`.
- Statement digests were computed with `sha256sum` on the two statement files before
  and after this work; both are unchanged.
- No held-out body was read, disassembled, hashed from source, or analysed for this
  document. The hashes above are copied from the earlier declaration.
