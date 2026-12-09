# XCII.369 — T11.64.5: frozen-engine attempt on the Go `addMulVVW1024` r2 statement

Task: **T11.64.5** (P0).
Branch: `staging`. HEAD: `57c8327234ca940b55921bbb476deb910bc81200`
(`T11.64.3A: evaluate the real postcondition in the spec gate; measure it by mutation`).
Repository: `/mnt/1tb_kingston/Tekmerion`.

## 0. Outcome

The attempt stopped at the **first** gate, the sealed-freeze check, as the brief
instructs ("If it fails, stop and report"). The check **does not authenticate**:

```
frozen_authenticity yes=20 no=1 unknown=0 overall=no
```

The failing artifact is `target/release/emit` (the ARM engine). Independently of that
byte drift, the pinned release engines are from the frozen commit `a93f5f6`
(2026-12-08), which **predates** `src/tools/arith_derive/range_engine.rs` and the r2
statement's supporting code — so the authenticated "frozen engine" bytes cannot emit the
r2 candidate at all, while the engine the brief actually names
(`target/debug/emit_x86`) is not in the frozen inventory.

No emitter candidate was produced and no HOL proof was run. This receipt records the
blocker and the exact evidence; it is not a proof result.

## 1. Resources at run time

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          24          62           0          38         101
Swap:            125          38          86

$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  115G  91% /mnt/1tb_kingston
```

Available memory 101 GB (well above 3 × the 12 GB proof cap); 115 GB disk free (above
the 3 GB floor). No command in this receipt allocates a proof build.

## 2. Freeze stamp — passes

```
$ sha256sum tools/montredc_check.ml
49e7cd907ac65d2f27baf47431d649677cb866c42a9e05af0febf4c002d7df3f  tools/montredc_check.ml

$ wc -c < tools/montredc_check.ml
13500
```

The sealed kernel script matches the required `49e7cd90…` digest and the frozen
13500-byte length exactly.

## 3. Sealed-authenticity check — fails

Exact command, from `research/receipts/xcii364-evidence-layering.md:159` and
`research/receipts/xcii364-freeze-reconcile.md:74`:

```
$ python3 tools/evidence_dimensions.py --verify-authenticity \
    research/sealed/frozen.json \
    --inventory-policy relative-to-recorded-inventory \
    --require-inventory-policy
engine_binaries target/release/emit: no digest-mismatch:recorded=203227c26df9dacc573f30c598ac7bf218cfb35dc4867df9412fd4574d8d8f88:actual=ec6fcc7b9493123ed097f613876cddec792ce206d33b0a488145b4fb544f3800
frozen_authenticity yes=20 no=1 unknown=0 overall=no
inventory_policy relative-to-recorded-inventory
inventory_scope validating every artifact in the recorded inventory authenticates those artifacts; it is not proof that every required artifact was listed. The result is relative to the recorded inventory, not exhaustive closure.
rc=1
```

The other 20 of 21 recorded artifacts authenticate: both HOL library sets, the HOL entry
point, all six kernel scripts, `Cargo.lock`, the target manifest, and `emit_x86`.

The same failure appears under the second, deterministic formulation of the check — the
byte-for-byte regeneration of the descriptor (the "identical to committed" check used in
`xcii228-sealed-freeze.md`):

```
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen-regen.json
freeze_sealed_engine: wrote /tmp/frozen-regen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)

$ diff /tmp/frozen-regen.json research/sealed/frozen.json
58c58
<       "bytes": 5776360,
---
>       "bytes": 5524440,
63c63
<       "sha256": "ec6fcc7b9493123ed097f613876cddec792ce206d33b0a488145b4fb544f3800"
---
>       "sha256": "203227c26df9dacc573f30c598ac7bf218cfb35dc4867df9412fd4574d8d8f88"
```

Only `target/release/emit` differs; every other recorded artifact is byte-identical both
ways. The gate is therefore genuinely failing, not an artefact of one command.

## 4. Root cause: the frozen release engine is stale, and the named engine is not pinned

Engine pins, frozen descriptor versus bytes on disk:

| path | frozen bytes / sha256 | actual bytes / sha256 | match |
|---|---|---|---|
| `target/release/emit` | 5524440 / `203227c2…` | 5776360 / `ec6fcc7b…` | **no** |
| `target/release/emit_x86` | 5380296 / `6202a6e5…` | 5380296 / `6202a6e5…` | yes |
| `target/debug/emit_x86` (named in brief) | not recorded | 136053800 / `8817744e…` | not in inventory |

`target/release/emit` is a build artifact, rebuilt at `2026-12-09 01:28:37`, i.e. after
the descriptor was written at `2026-12-08 02:00:53`. It now reflects source that moved a
long way past the frozen commit:

```
$ git --no-pager log -1 --format='%H %ci %s' a93f5f6
a93f5f62c4afc279f9597f5d76b7cb0daf24002b 2026-12-08 02:01:31 +0000 XCII.350-351: complete the freeze dependency set and separate constructor/checker/admission

$ git --no-pager diff --stat a93f5f6 HEAD -- src/ | tail -1
 23 files changed, 20504 insertions(+), 617 deletions(-)

$ git --no-pager diff --stat a93f5f6 HEAD -- src/tools/emit.rs | tail -1
 1 file changed, 1052 insertions(+), 101 deletions(-)
```

This is not an edit made during this task. It is the accumulated development of
T11.59–T11.64 (the `arith_derive` range/certification work) landing in `src/`, so a
`cargo build --release` since the freeze necessarily produced a different `emit`.

The deeper incompatibility: the supporting module the brief relies on did not exist when
the freeze pinned these bytes.

```
$ git cat-file -e a93f5f6:src/tools/arith_derive/range_engine.rs
fatal: path 'src/tools/arith_derive/range_engine.rs' exists on disk, but not in 'a93f5f6'
```

So the **authenticated** release engine (`target/release/emit_x86`, frozen bytes) predates
`range_engine.rs` and the "range bounds for both paths" the brief says already exist, and
cannot emit the r2 candidate. The only engine that can is the current development build
`target/debug/emit_x86`, which `research/sealed/frozen.json` does not cover. "Run the
FROZEN engine against the r2 statement" is therefore not satisfiable with the frozen
inventory as recorded: the frozen bytes are too old, and the capable bytes are unpinned.

## 5. Frozen inputs' digests (recorded, untouched)

```
$ sha256sum research/specs/go-addmulvvw-statement-r2.txt
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt

$ sha256sum .bench/goasm-upstream/go_addmulvvw1024_mc.o
bf87909be4523dd41774132aed710c1902d571dadc3c07716cd6de23ab15f356  .bench/goasm-upstream/go_addmulvvw1024_mc.o
```

The statement digest equals the frozen `bd9cb0b7…`. The object is the 1672-byte ELF
container whose `.text` body is the recorded 902 bytes.

## 6. Decode sanity (from the stored fixture/log; not re-run)

The brief's step 2 says to confirm the decode before any proof. Because the freeze gate
failed first, the decoder was **not** re-run (it is a capped HOL process). The stored
fixture and its receipt already record the expected structure and are consistent:

```
$ awk -F'\t' '!/^#/ && NF>1 {n++; m[$2]++} END {print "rows="n; for (k in m) print k, m[k]}' \
    tests/fixtures/go_addmulvvw1024.steps.tsv | sort
adc 32
adcx 17
add 32
adox 17
cmpb 1
je 1
mov 72
mul 16
mulx 16
ret 2
rows=209
xor 3
```

Stored decode receipt `.bench/goasm-upstream/decode.log`:

```
val count : int = 209
val mulx : int = 16
val adcx : int = 17
val adox : int = 17
# DECODE_INSTRUCTIONS 209
# DECODE_FAILURE none
# DECODE_BYTES_TOTAL 902
cap.sh: group=4018009 rc=0 sampled_group_peak_rss_kb=871720 max_process_vmhwm_kb=871720
```

16 MULX / 17 ADCX / 17 ADOX, 209 instructions, 902 bytes, no decode failure — matching
the brief. (This is a consistency check of the recorded fixture and log, not a fresh
decode of the object.)

## 7. What was not done, and why

- No emitter candidate was generated, so there is no candidate path and no "first
  obligation the emitter could not form".
- `tools/sealed_capture.sh` was not invoked; there is no transcript and no
  `CheckedVerdict`, no `hyp`, no `axiom_mask`.
- No HOL process was started; no `cap.sh:` group line exists for this task.

Each of these is withheld because step 1 of the brief is a hard stop: the
sealed-authenticity check failed, so the experiment must not proceed. Running the current
debug engine would prove something against an engine the freeze does not pin, which is
exactly the substitution the gate exists to prevent. A fired gate is a result, not a
retry.

## 8. Honest scope

This run is development-exposed: the r2 statement, the concrete gate and the mutation gate
were all built here, and the only engine capable of emitting the candidate is the current
development build. A closure from such a run would be a **transfer demonstration**, not a
blind prospective result; a non-closure or a blocker changes no published count. Here the
result is a blocker, not a failed proof: nothing about `GO_ADDMULVVW1024_CORRECT` is
established or refuted, because no proof was attempted. The blocker is a freeze-integrity
and engine-compatibility fact, and it must be resolved by a decision before the proof
experiment can be run as specified.

## 9. Decision the blocker needs

Exactly one of these must be chosen before T11.64.5 can proceed:

1. **Re-freeze** the release engine binaries (and `Cargo.lock`, if it moved) to the
   current tree. This grows the trusted base and, under AGENTS.md §9, needs an explicit
   decision record — it is not a convenience edit. It also pins the engine that can emit
   the candidate, restoring the experiment's premise.
2. **Restore** the frozen release bytes from the `a93f5f6` source and run against them.
   This is impossible for the r2 statement: `range_engine.rs` is absent at `a93f5f6`, so
   the restored engine cannot emit the candidate.
3. **Amend the freeze to cover debug builds** and run `target/debug/emit_x86`. This
   changes what the seal means (debug, not release); it, too, is a trusted-base decision.

Options 1 and 3 are freeze decisions, not something a subagent may take; option 2 does
not support the r2 statement. Until one is recorded, the frozen-engine experiment at
T11.64.5 cannot run as briefed.
