# Declaration of held-out Go targets (T11.65.9)

- **Written:** 2026-12-09T07:08Z
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, HEAD `64dd1d0354bacdb71bcf66e7e6ca9554fd301efe`
- **Status:** declaration of record. Frozen by the OpenTimestamps proof committed
  beside this file (`.ots`), not by an engine freeze.

## Purpose

The amd64 `addMulVVW1024` target is **development-exposed**: its r2 specification
was written by studying the body, so any closure on it is a *transfer
demonstration*, not a blind prospective result. To recover a blind result inside
Go, this document declares, in writing and ahead of any further work, the bodies
that must stay unread until a frozen engine run has executed. Only hashes,
sizes and line ranges are recorded here. No held-out instruction is quoted, and
none was disassembled for this document.

**Integrity finding (read this before relying on Holdout 1).** Holdout 1 below
was already statically bound and fully disassembled on 2026-12-08 in
`research/receipts/xcii364-go-assembly.md` §9–§11, which quotes its
instructions (source lines 11–69). That is **prior exposure**, and it is
recorded here rather than concealed. Holdout 1 is therefore **NOT a blind
holdout**: it is frozen only from this timestamp forward, and no future result
on it may be claimed as blind or prospective. Holdout 2 has no prior body
inspection found in the repository (search recorded in the receipt
`research/receipts/xcii379-go-holdouts.md`); it is the genuinely blind target.

## 1. The development-exposed target (NOT a holdout)

- **Function:** amd64 `addMulVVW1024` (16 limbs).
- **Source:** `/usr/lib/go/src/crypto/internal/fips140/bigmod/nat_amd64.s`
  (scratch build `goasmtest.addMulVVW1024` under `.bench/goasm/`).
- **What exposure means here:** the r2 specification
  `research/specs/go-addmulvvw-statement-r2.txt` was written by studying the
  compiled body (disassembly and HOL decode). The body has been read. Any
  closure reached on this target demonstrates transfer from an already-studied
  artefact to the engine; it is not evidence of finding a specification for an
  unread body. This target does not count toward the blind-transfer claim.

## 2. Holdout 1 — arm64 `nat_arm64.s`

- **Primary path (the one hashed):**
  `/mnt/1tb_kingston/Tekmerion/.bench/goasm-arm64/nat_arm64.s`
- **SHA-256:** `e48ea304e2433cec8d480cac7d326cef2556eef5dc0852c0228c3c8280b55d53`
- **Size:** 1484 bytes, 69 lines.
- **Line range (labels only, no body recorded):** `TEXT` at line 10
  (`·addMulVVW1024`), line 15 (`·addMulVVW1536`), line 20 (`·addMulVVW2048`),
  line 24 (`addMulVVWx`, the shared four-word body, to end of file, lines
  24–69). Stubs occupy 10–14, 15–19, 20–23.
- **Go-tree copy:** `/usr/lib/go/src/crypto/internal/fips140/bigmod/nat_arm64.s`,
  SHA-256 `e48ea304e2433cec8d480cac7d326cef2556eef5dc0852c0228c3c8280b55d53`
  (identical), 1484 bytes. Both paths were hashed; the `.bench` copy is the
  build source.
- **Taskfile note:** the brief states the Taskfile references a Go-tree copy.
  No `Taskfile*` exists anywhere in this repository or its parent (verified by
  `find`); the GOROOT copy above is the copy documented in
  `xcii364-go-assembly.md` §9. This discrepancy is recorded, not papered over.
- **Status: EXPOSED — NOT BLIND.** See the integrity finding above. This body
  may not be read, disassembled, or used to derive a specification from this
  timestamp until a frozen engine run executes; that constraint is
  forward-only because the 2026-12-08 disassembly already happened.

## 3. Holdout 2 — `math/big` `mulAddVWW` (amd64)

- **Path:** `/usr/lib/go/src/math/big/arith_amd64.s`
- **SHA-256:** `388854f0d34f24afcc23c09b83a8dce7a6303c774dc9c0f2295a052ca12f2802`
- **Size:** 8884 bytes, 462 lines.
- **Line range (labels only, no body recorded):** `TEXT ·mulAddVWW` at line
  237; the next `TEXT ·addMulVVWW` is at line 302. The `mulAddVWW` block
  spans lines 237–301.
- **Status: blind as to the assembly body.** No objdump, disassembly, or body
  quote of `arith_amd64.s` was found in the repository. Note the *generic*
  algorithm `mulAddVWW_g` is already known (it appears in
  `research/specs/go_addmulvvw_oracle.py` and `research/specs/godiff/main.go`,
  copied from `math/big/arith.go`). The blind object is therefore the
  **assembly-level** body/specification (frame, registers, flags, branches),
  not the abstract recurrence, which is common knowledge.

### The arm64 counterpart: excluded, not a third holdout

`/usr/lib/go/src/math/big/arith_arm64.s` (`TEXT ·mulAddVWW` at line 222, next
`TEXT ·addMulVVWW` at line 290, block 222–289; SHA-256
`1688707cea27c4be6e0ce0555b6bad430dcd20309ae007616c76505d851d5fda`, 6630
bytes, 374 lines) is **excluded** as a holdout. Reasons:

1. It is the same `mulAddVWW` function produced by the same `math/big`
   generator as Holdout 2, differing only in instruction set — the same
   "same generator, different parameter" case that explicitly disqualifies the
   1536/2048 amd64 variants.
2. The development path is `linux/amd64`; the arm64 body is not reachable in
   the engine run and cannot be the site of the blind closure.
3. Declaring both would conflate independence: a single study of one `math/big`
   body would contaminate both. The brief says to declare exactly two
   holdouts; this is not a third.

Exclusion as a holdout does **not** authorise reading the arm64 body. It was
hashed for the record only. Using it to derive a specification would require its
own prior declaration.

## 4. Explicitly NOT holdouts

- **amd64 `addMulVVW1536` and `addMulVVW2048`.** Same generator as the
  1024-bit target, only `N` differs (24 / 32 limbs). They are not independent
  targets and are not declared. They remain development-exposed with the
  1024-bit target.

## 5. Dated commitment

From **2026-12-09T07:08Z**, the bodies declared in §2 and §3 will not be read,
disassembled, quoted, or used to derive specifications until a frozen engine run
has been executed and its state recorded. Any later inspection of these bodies
**voids** the corresponding holdout; the inspection and the reason must be
recorded in `research/receipts/` before the voided body is used again.

Because Holdout 1 was already disassembled on 2026-12-08, this commitment is
forward-only for it: it binds all future reading, and it cannot retroactively
make the 2026-12-08 reading blind. Holdout 2 is bound in both directions from
this timestamp.

## 6. Freeze / holdout policy

This holdout declaration is frozen by the **timestamp anchored in the
OpenTimestamps proof committed beside this file**, not by the engine freeze. The
engine freeze (the frozen run of §5) is a separate, later event: it freezes the
state that reaches HOL. A freeze spent on a refusal does not satisfy §5. The
declaration makes no claim that the bodies were unread before this timestamp;
the proof establishes only that this text existed at the stamped time.

## 7. Method and limits

- Recorded per holdout: absolute path, SHA-256, byte size, and line range. The
  line ranges were taken from `TEXT` labels only; no instruction byte or
  mnemonic of a held-out body was read, disassembled, or written for this
  document.
- A prior-exposure audit was run before declaring. That audit read
  `research/receipts/xcii364-go-assembly.md`, which already quotes Holdout 1's
  body; the finding is reported in §"Integrity finding" and in the receipt.
- The `math/big` assembly bodies were searched for prior disassembly and none
  was found (search recorded in the receipt).
- No network is used by this document itself; the only network step is the
  OpenTimestamps stamp, recorded verbatim in
  `research/receipts/xcii379-go-holdouts.md`.
