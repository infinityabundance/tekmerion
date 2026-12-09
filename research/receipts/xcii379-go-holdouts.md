# XCII.379 — Go holdouts declared and anchored (T11.65.9)

Branch `staging`, HEAD `64dd1d0354bacdb71bcf66e7e6ca9554fd301efe` at start.
One commit: **T11.65.9: declare and anchor the held-out Go targets**.

## 1. What this receipt covers

A written declaration of the held-out Go targets
(`research/specs/go-holdouts-declaration.md`) and its OpenTimestamps proof
(`...md.ots`), committed so that the declaration's existence at stamp time is
independently checkable. Only hashes, sizes and line ranges of the held-out
bodies are recorded; no held-out instruction is quoted, and none was
disassembled for this task.

## 2. Digests

```
$ sha256sum research/specs/go-holdouts-declaration.md
11d4a31ff4f3e0c7d487dbde4bf2b0110f3d8308ce8daf3d7547fe7fbd435392  research/specs/go-holdouts-declaration.md

$ sha256sum research/specs/go-holdouts-declaration.md.ots
d28615b0d1d0370295668ff329454e1860b4aa50f9523c5d94d1d3872e2f0b64  research/specs/go-holdouts-declaration.md.ots

$ stat -c '%s bytes' research/specs/go-holdouts-declaration.md.ots
805 bytes
```

The declaration file is 7770 bytes; `ots info` confirms its file hash equals
`11d4a31f…` (below).

## 3. Hold-out inputs (hash / size / line range only)

| # | path | sha256 | size | lines | status |
|---|---|---|---:|---:|---|
| 1 | `/mnt/1tb_kingston/Tekmerion/.bench/goasm-arm64/nat_arm64.s` | `e48ea304e2433cec8d480cac7d326cef2556eef5dc0852c0228c3c8280b55d53` | 1484 | 69 | **EXPOSED — NOT BLIND** |
| 1 | `/usr/lib/go/src/crypto/internal/fips140/bigmod/nat_arm64.s` (same content) | `e48ea304e2433cec8d480cac7d326cef2556eef5dc0852c0228c3c8280b55d53` | 1484 | 69 | same body, GOROOT copy |
| 2 | `/usr/lib/go/src/math/big/arith_amd64.s` (`·mulAddVWW`) | `388854f0d34f24afcc23c09b83a8dce7a6303c774dc9c0f2295a052ca12f2802` | 8884 | 462 | blind as to body |

Both holdout files exist; neither was absent.

Line ranges (from `TEXT` labels only, no body recorded):

- Holdout 1: `TEXT` at lines 10 / 15 / 20 (`·addMulVVW1024/1536/2048`) and line
  24 (`addMulVVWx`, shared four-word body, lines 24–69).
- Holdout 2: `TEXT ·mulAddVWW` at line 237; next `TEXT ·addMulVVWW` at line 302;
  block 237–301.

Excluded, recorded but not a holdout: `/usr/lib/go/src/math/big/arith_arm64.s`,
`·mulAddVWW` block 222–289, sha256
`1688707cea27c4be6e0ce0555b6bad430dcd20309ae007616c76505d851d5fda`, 6630
bytes, 374 lines — same function/generator as Holdout 2, different ISA; not an
independent target (see declaration §3).

## 4. Prior-exposure audit (integrity finding)

Before declaring, the tree was audited for prior reading of the holdouts.

- **Holdout 1 was already exposed.** `research/receipts/xcii364-go-assembly.md`
  (Date 2026-12-08) §9–§11 statically binds and **fully disassembles**
  `nat_arm64.s`, quoting its instructions and source lines 11–69. That receipt
  predates this declaration. Consequently Holdout 1 is **not a blind holdout**;
  the declaration freezes it only from 2026-12-09T07:08Z forward, and any future
  result on it must be labelled post-exposure, not blind. This is stated at the
  top of the declaration and is not concealed.
- **Holdout 2 has no prior body inspection.** Searches for `arith_amd64` /
  `arith_arm64` body quotes (objdump output, `arith_amd64.s:` line citations)
  returned nothing in the repository. The *generic* recursion `mulAddVWW_g` is
  already known in `research/specs/go_addmulvvw_oracle.py` and
  `research/specs/godiff/main.go`; the blind object is the assembly-level body,
  not the abstract recurrence.

**Taskfile discrepancy.** The brief states the Taskfile references a Go-tree
copy of `nat_arm64.s`. No `Taskfile*` exists anywhere in the repository or its
parent (`find` returned none). The GOROOT copy at
`/usr/lib/go/src/crypto/internal/fips140/bigmod/nat_arm64.s` is the copy
documented in `xcii364-go-assembly.md` §9 and is byte-identical to the `.bench`
copy. Recorded rather than substituted.

## 5. OpenTimestamps output, verbatim

### 5.1 `ots stamp`

```
$ .bench/ots-venv/bin/ots stamp research/specs/go-holdouts-declaration.md
Submitting to remote calendar https://a.pool.opentimestamps.org
Submitting to remote calendar https://b.pool.opentimestamps.org
Submitting to remote calendar https://a.pool.eternitywall.com
Submitting to remote calendar https://ots.btc.catallaxy.com
RC=0
```

### 5.2 `ots upgrade` (run once)

```
$ .bench/ots-venv/bin/ots upgrade research/specs/go-holdouts-declaration.md.ots
Calendar https://btc.calendar.catallaxy.com: Pending confirmation in Bitcoin blockchain
Calendar https://alice.btc.calendar.opentimestamps.org: Pending confirmation in Bitcoin blockchain
Calendar https://bob.btc.calendar.opentimestamps.org: Pending confirmation in Bitcoin blockchain
Calendar https://finney.calendar.eternitywall.com: Pending confirmation in Bitcoin blockchain
Failed! Timestamp not complete
UPGRADE_RC=1
```

**Anchor type: calendar-only at this time.** Four calendar attestations are
pending confirmation in the Bitcoin blockchain; `ots upgrade` did not obtain a
Bitcoin attestation in this run. `Failed! Timestamp not complete` (rc=1) is the
expected fresh-stamp result and is reported as-is. A later `ots upgrade` is
needed to attach the Bitcoin attestation once the calendars' commitment is
mined.

### 5.3 `ots info`

```
$ .bench/ots-venv/bin/ots info research/specs/go-holdouts-declaration.md.ots
File sha256 hash: 11d4a31ff4f3e0c7d487dbde4bf2b0110f3d8308ce8daf3d7547fe7fbd435392
Timestamp:
append d7102c3557a4e53b0dd5efdfc7e194b6
sha256
 -> append 56ee3bf5cbd6cc675b1ca002d3689bec
    sha256
    prepend 210b70e48e78e1b40506f3b3cdc1295481f3f700fc62823e65905e047b7384bf
    sha256
    prepend 9f77c471498df8436d904e930ae437e67ce379fcd53daccecb7ce6a78a2245a7
    sha256
    prepend 6b18fe7e
    append df8c9a306566c59d
    verify PendingAttestation('https://btc.calendar.catallaxy.com')
 -> append 7a1b332b6d6dd46e
    sha256
    append 210b30a95a58d13b3a234e8a00321ca9
    sha256
    prepend ca0a76c8e1b3b809db0f8bab1d70737b69a23fbd480266eb257923ab2f92ce4a
    sha256
    prepend 6b18fe7e
    append e20cfbfa0bee12c5
    verify PendingAttestation('https://alice.btc.calendar.opentimestamps.org')
 -> append 9f2d834654ab4f5c
    sha256
    prepend a0da230e0200f8660353f0c634205d864aeab8c9cca210d605d272d5d0351b8d
    sha256
    append 93ceaaa1023c1a3e28cf2842d927b6c5
    sha256
    prepend 6ab0816bba4973afbf38ea5400a86ba73815c7cc84ffced3ddcf5359cb49eca8
    sha256
    prepend 7da826e074ee2a919e2bb474574f45d3e23c12312c839cd12c17cd726894eaad
    sha256
    prepend 6b18fe7e
    append 3a52a9cfde5314f1
    verify PendingAttestation('https://bob.btc.calendar.opentimestamps.org')
 -> append a9b1e5aff84bab8245b748123d30af61
    sha256
    prepend 8dfbc1a4e03914aae6e3b8a9aa3deac26fab0ac8a73f7355e4dc8ce750a68469
    sha256
    prepend 87d9a2491d3153e0cec819af3339dd4f5b76c2f8c1b59bc4e7bdf1db0069167c
    sha256
    prepend 9c1692668f5585285b4ccb47df0b6f6b8ebefa35fa82b2bf9514faacc3271c55
    sha256
    append 5864051f81d5ba196850eaeae723b272dc6a0f70942db284738dc8245ddae221
    sha256
    prepend 6b18fe7e
    append a216652815646fb5
    verify PendingAttestation('https://finney.calendar.eternitywall.com')

INFO_RC=0
```

## 6. What the anchor proves — and what it does not

The anchor proves that the declaration file existed, with content hash
`11d4a31f…`, at the time the calendars accepted it. It does **not** prove that
the held-out bodies were unread before that time. In particular, Holdout 1 was
disassembled on 2026-12-08, before this declaration; the anchor cannot and does
not undo that. The anchor's honest scope is: "this declaration existed no later
than the stamped time." Any stronger claim about blindness would be false for
Holdout 1 and unproven for Holdout 2.

## 7. Limits

- The anchor is calendar-only in this run (Bitcoin attestation pending); a later
  `ots upgrade` is required to make it a Bitcoin-anchored proof.
- No held-out body was read, disassembled or quoted for this task. The
  prior-exposure audit read `xcii364-go-assembly.md`, which already quotes
  Holdout 1; that is why Holdout 1 is marked exposed.
- No `Taskfile` exists in scope; the brief's Taskfile reference could not be
  verified and is recorded as a discrepancy.
- The 1536/2048 amd64 variants are not holdouts (same generator, different N).
