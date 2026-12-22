# Two complementary protected evaluation populations (T11.112.3 / XCII.705)

**Status: preregistered design and deterministic registry. No reserve id was
spent. No `targets.json`, spent record, coverage cell or reserve task list was
modified.**

- Registry (machine-readable): `research/sealed/reserve-populations.json`
- Schema: `tekmerion.reserve-populations/v1`
- Registry SHA-256:
  `3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329`
- Tool: `tools/reserve_populations.py`
- Tests: `tests/t11_131_8f_batch/reserve_populations.rs` (native)
- Decision record: `research/decisions/0004-two-protected-evaluation-populations.md`
- Receipt: `research/receipts/xcii705-two-reserve-populations.md`
- Protected reserve: `research/axis-a/sealed-reserve.json` (33 remaining ids,
  task-list sha256 `a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a`)
- Shape-tested witness table: `research/axis-a/reserve-shape-witnesses.json`
- Static public-statement classification:
  `research/experiments/xcii678/reserve-classification.json`
  (XCII.678; public query strings only, no human proof opened or read).

## 1. Why two populations

The reviewer requirement is:

> "I would eventually introduce two complementary evaluation populations.
> Population A: Supported specification shapes — measure reliability and
> implementation generalisation. Population B: Previously unsupported shapes —
> measure mathematical discovery and algorithmic generalisation. Otherwise,
> selecting only shapes already known to be supported could overestimate
> Tekmerion's general reasoning capabilities."

The two populations answer different questions and are never pooled:

- **Population A** asks whether a frozen constructor is *reliable and
  implementable* on shapes it already supports: same typed query shape, new
  target/family/width instance.
- **Population B** asks whether a constructor can *discover/discharge a shape it
  did not support before*: a previously unsupported typed query shape, held out
  until a constructor proves a same-shaped non-benchmark private/development
  instance and a separate protocol is preregistered.

## 2. Deterministic partition of the 33 remaining protected reserve ids

Every active reserve id is assigned to exactly one population by the
preregistered rule:

> At v1 registration an id is assigned **Population A** iff the canonical
> witness table contains a valid kernel-checked same-shape witness for its typed
> query shape and arch (`tools/reserve_scope.evaluate_candidate` reports
> `in_scope=true`); otherwise it is assigned **Population B**.

The partition is disjoint and exhaustive over the 33 remaining ids and is
frozen in `research/sealed/reserve-populations.json` (`partition.A`,
`partition.B`, `assignment_frozen: true`). The 33 remaining ids are preserved;
no id is spent, added or removed.

### Current classification (derived from the committed registry)

At registration the witness table has valid witnesses only for
`fixed_width_x86_demont_inverse_mod`, whose three reserve ids were already spent
in reserve2 (XCII.679). Therefore **0 of the 33 remaining ids are assigned to
Population A and 33 are assigned to Population B**:

| shape class | count | assigned population |
| --- | ---: | --- |
| `curve_group_point_scalar` | 16 | B |
| `post_quantum_mlkem` | 7 | B |
| `forward_montgomery_conversion` | 3 | B |
| `post_quantum_mldsa` | 3 | B |
| `constant_multiply_mod` | 2 | B |
| `modular_inverse` | 1 | B |
| `variable_length_montgomery_reduction` | 1 | B |
| **total** | **33** | **A 0 / B 33** |

Registry counts: `assigned_A=0`, `assigned_B=33`, `eligible_A=0`,
`eligible_B=0`, `private_dev_witness_ready_B=0`, `spendable_total=0`,
`reserve_spent_this_operation=0`. This is reported honestly: we do **not**
fabricate supported ids to populate A. Population A is empty until a frozen
constructor has a valid kernel-checked same-shape witness for an in-scope
remaining reserve id; Population B holds all 33 and cannot be spent under the
current frozen constructors.

### Capability reclassification without silent migration

The shape/capability fields are recomputed deterministically from the current
witness table on each `--write` (refresh) and `--check`, so classification can
change as capabilities grow. Each id's `assigned_population` and
`shape_supported_at_registration` are preserved from the existing registry when
refreshed. A Population B id whose shape later gains a witness is **not**
silently migrated to A: `migration_blocked=true` is recorded and it remains B.
Silent migration after seeing results is impossible; any reassignment or
partition change requires a new versioned preregistration committed and anchored
before any run.

## 3. Population A — supported-shape reliability / implementation

**Eligibility.** An id is eligible only when `assigned_population == A` and
`tools/reserve_scope.py` validates a kernel-checked same-shape witness on an
exposed target or a private/development-corpus routine of the exact same typed
query shape and arch (cited verdict receipt exists, digest matches, exact
`===VERDICT=== status=checked ...` line is a receipt line with `hyp=0`,
`frees=0`, `axiom_mask`, `object_sha256`, and `source_class` is `exposed` or
`private_dev_corpus`). Merely recognised shapes, emitted answers, residuals, or
missing/not-run verdicts are not witnesses. This preserves the existing
shape-tested rule (XCII.684).

**Selection.** Among eligible ids, take every one sorted lexicographically by
task id, up to the preregistered batch cap of **4** targets per run. If none
qualify, select nothing and spend nothing. A cap above 4, a negative cap, or
selection without a witness is refused.

```sh
python3 tools/reserve_populations.py --select A          # cap defaults to 4
python3 tools/reserve_populations.py --select A --cap 2
```

Current result: `eligible_ids_sorted` empty, `selected_task_ids` empty,
`spend_permitted false`. No reserve is spent.

## 4. Population B — previously unsupported-shape discovery / algorithmics

**Definition.** A preregistered held-out population of the 33 target ids whose
typed query shapes were unsupported at registration (static public-statement
classification only) and therefore have no same-shape kernel-checked witness at
registration.

**Cannot be spent under current constructors.** A Population B id is **not**
spendable today. No Population B target may be selected or spent merely because
it is in the reserve, because a shape is recognised, or because a plan mentions
it.

**Eligibility (future).** A Population B target becomes eligible only when both
gates hold:

1. A constructor demonstrates a valid kernel-checked witness for the exact same
   typed query shape and arch on a **non-benchmark private/development
   instance**, recorded in the canonical witness table with:
   - `source_class == "private_dev_corpus"` (not an exposed benchmark target);
   - `human_proof_consulted == false` (explicit; constructors are developed
     without human-proof consultation per decision 0002);
   - witness `task`/`routine` is **not** the reserve target itself and not any
     benchmark/reserve classification task;
   - the canonical fail-closed witness validation (checked verdict line, cited
     receipt and digest, matching arch) passes.
2. A **separate Population B protocol** is preregistered and anchored. Its
   schema is `tekmerion.reserve-population-b-protocol/v1`, status
   `preregistered`, `preregistered_before_run: true`, pinned to the current
   registry sha256, reserve file sha256 and reserve task-list sha256, with an
   anchor proof file (`.ots`) present whose recorded sha256 matches the file.

Selecting Population B without a valid private/development same-shape witness
or without the separate preregistered protocol is refused (exit status 2); no
spend occurs. A B target never becomes eligible by consuming the reserve target
as its own witness, and never from a human proof.

```sh
python3 tools/reserve_populations.py --select B
python3 tools/reserve_populations.py --select B --b-protocol <preregistered-protocol.json>
```

Current result: `private_dev_witness_ready_B=0`, `eligible_B=0`, no protocol
exists; selection is refused and no reserve is spent.

## 5. Ordering, cap and attempt discipline

- **Ordering:** lexicographic ascending by full task id; the same ordering is
  used for eligibility and selection.
- **Batch cap:** at most **4** targets per preregistered run; the cap may not be
  raised within a run.
- **No retry:** each selected id is attempted once. A refusal, residual, crash
  or cap is recorded as the result, never retried in the same or a new run.
- **No cherry-pick:** every selected id is reported, including refused,
  residual, crashed or capped rows; no post-hoc dropping, replacement or subset
  selection.
- **No rerun:** a spent reserve id is removed from the active reserve and never
  re-entered, re-selected or rerun on another engine. A new engine requires a
  fresh preregistered selection from unspent ids.

## 6. Freeze, hash and anchor sequence (avoiding hash-change after anchoring)

The registry contains no timestamp and **no self-hash**; its own sha256 is
computed externally and recorded in the receipt and in a separate
preregistration file. For any future actual run:

1. Generate/verify the registry deterministically (`--write` / `--check`); record
   its sha256 and the exact source digests (reserve, witnesses, classification,
   spent).
2. Record the selection (or an explicit empty selection), exact commands, freeze
   commit/engine identity and source digests in a **separate** deterministic
   preregistration JSON, built without timestamps or self-references.
3. Fix the preregistration bytes; compute their sha256; OTS-anchor them to a
   separate `.ots` file **before preflight and before any spend, run or result
   file**. Record the preregistration sha256 and anchor proof digest in the
   receipt/ledger, never inside the anchored file.
4. Never edit or regenerate a file after it is anchored. Any change in any
   source digest (reserve, witness table, classification, witness receipts,
   selection, freeze) is a new freeze with a new preregistration file/hash and a
   new run; do not overwrite an existing `.ots` anchor or mutate the
   preregistration to match new bytes. This prevents the prior failure mode
   where a preregistration hash changed after anchoring.
5. Only after the preregistration anchor: archive the active reserve
   byte-identically before any spend, apply spend through the existing
   reserve/jail protocol, and run preflight.

Verification ordering evidence must show
`mtime(preregistration) < mtime(preregistration.ots) < mtime(reserve archive
.ots) < mtime(active/spent update) < mtime(preflight-stamp) < mtime(results)`.

## 7. Isolation and preflight gates

A future run must pass the existing jailed harness gates and record `PREFLIGHT
OK` before any target runs:

- blindness check with explicit `publicly-enumerated-reserve` relaxation
  declaration (the reserve is publicly enumerated; no blindness claim is made);
- freeze identity (immutable commit SHA and verified release emitters);
- jail selftest;
- digest pins (selected targets, queries, manifests, guard/frozen/attestation,
  and registry sha256);
- reserve gate (active reserve disjoint from spent record and selected
  population; 33 ids preserved until a preregistered spend).

Isolation: run only inside the jailed sealed harness with proof roots locked;
no network; no human-proof access; no development-corpus mutation; no kernel in
the orchestrator foreground; one capped process at a time; every heavy command
through `tools/cap.sh` with the recorded cap and timeout; a fired cap is a
recorded result, never silently retried.

## 8. Result schema and reporting rules

Result columns:

`task`, `assigned_population`, `arch`, `op`, `family`, `query_shape_class`,
`emitted`, `kernel_verdict`, `answer_sha256`, `answer_bytes`, `session_count`,
`cap_fired`, `exposure_class`, `notes`.

- `emitted` is `true` only when the frozen emitter produced an answer inside the
  jail. It is **not** a proof and never fills `kernel_verdict`.
- `kernel_verdict` belongs only in its own column: `not-run` (default when no
  kernel check ran), `checked`, `residual`, `missing`, `refused`, `unknown`.
- `session_count` counts capped harness sessions (compile, link, kernel run and
  retries) recorded by `tools/cap.sh` for that population; it is not a count of
  target verdicts alone. Record and report session counts separately per
  population alongside that population's own row count.
- **Separate reporting:** report Population A and Population B separately with
  their own denominators, row tables and session counts. **Never sum A+B into a
  single rate.** Never compare or pool a held-out reserve population with
  development-corpus or already-exposed results. Never describe Population B
  results as algorithmic discovery unless an actual private/development
  same-shape witness was recorded before the run. State the exposure class and
  that the reserve is publicly enumerated, not blind.

## 9. Exposure accounting

The protected reserve is publicly enumerated by design (not blind). Every spent
reserve id becomes development-exposed permanently and is recorded in
`research/axis-a/sealed-reserve-spent.json` and the exposure ledger; it is
removed from the active reserve and never reused or re-entered. Registering
these populations spends no id. Results are reported with explicit exposure
class and no independent-synthesis claim beyond what the preregistered protocol
supports.

## 10. Honest limits

- **Current counts:** Population A has 0 assigned ids and 0 eligible ids;
  Population B has 33 assigned ids, 0 private/development witnesses, 0 eligible
  ids and 0 spendable ids. All 33 are held; no reserve id was spent.
- **Classification source:** shape classes come from the committed XCII.678
  static classifier built from public query strings only. No human proof file
  was opened or read, and no proof tree was accessed.
- **Population B cannot demonstrate algorithmic discovery yet.** No
  private/development same-shape witness exists for any of the 33 shapes; the
  B protocol therefore currently refuses every selection. Advertising B as
  evidence of mathematical discovery before such a witness exists would be
  dishonest.
- **Population A is empty.** No remaining reserve shape currently has a
  same-shape kernel-checked witness; A selection must not be presented as
  positive reliability/generalisation evidence until a real witness-backed
  selection runs.
- **No generalisation overstatement:** results from one population or a few
  targets are scoped to their version, engine, model and batch; they are not a
  general reasoning-capability claim. A supported-shape reliability result does
  not show discovery, and a held-out B target result (when one is eventually
  eligible) does not show generalisation beyond the witnessed shape class.
- **Witness validation checks cited receipt lines and digests**, not a fresh
  kernel run; the underlying kernel verdicts are the cited receipts.
- **No network, no kernel, no proof run** was used in this design/preregistration
  task.

## 11. Commands

```sh
python3 tools/reserve_populations.py --write
python3 tools/reserve_populations.py --check
python3 tools/reserve_populations.py --select A
python3 tools/reserve_populations.py --select B
cargo test --offline --test t11_131_8f_python_test_batch reserve_populations
```

## 12. Versioned v2 preregistration (T11.114.1 / XCII.715)

The v1 registry above is frozen and remains byte-identical
(`research/sealed/reserve-populations.json`, SHA-256
`3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329`).  It is
**not** edited when the witness table grows.  To preserve historical
verification of the frozen v1 file after the canonical witness table gained the
three private `forward_montgomery_conversion` witnesses, the byte-exact
pre-growth witness document is committed separately as
`research/sealed/reserve-populations-v1-witnesses.json`; `--check` verifies v1
against that recorded source snapshot when the live witness table has advanced.
Fixture registries without a snapshot still verify against the live witness
table, so witness drift continues to fail closed.

A new deterministic versioned preregistration is
`research/sealed/reserve-populations-v2.json` (`schema`
`tekmerion.reserve-populations/v2`, `protocol_version`
`reserve-populations/v2`, SHA-256
`7ebd3342cb8e4046dd4b7b0fb4184ee2213a8d79aab011648dedb28dd8c48a25`,
generated by `tools/reserve_populations.py --write --schema-version v2`).
The v2 registry applies the same witness-backed assignment rule at its own
registration time against the canonical witness table:

- `assigned_A=3`, `assigned_B=30`, `eligible_A=3`, `eligible_B=0`,
  `spendable_total=3`, `reserve_spent_this_operation=0`;
- Population A ids (all three reserve `forward_montgomery_conversion` ids):
  - `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` (covered by ARM
    width-6 private witness `arm.bignum_tomont_dev_n6.P_TOMONT_DEV_N6_CORRECT`
    and ARM width-9 `arm.bignum_tomont_dev_n9.P_TOMONT_DEV_N9_CORRECT`),
  - `arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT`,
  - `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` (covered by x86
    width-6 private witness `x86.bignum_tomont_x86_n6.P_TOMONT_X86_N6_CORRECT`);
- Population B ids are the remaining 30 reserve ids, unchanged from v1.

`--check` and `--select A` on v2 are selection/reporting only:

```sh
python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v2.json --check
# schema tekmerion.reserve-populations/v2
# check: OK total=33 assigned_A=3 assigned_B=30 eligible_A=3 eligible_B=0 spendable_total=3 reserve_spent_this_operation=0
python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v2.json --select A
# eligible_ids_sorted: the three tomont ids above (sorted)
# selected_task_ids: the same three ids (below cap 4)
# spend_permitted true
# spended false
```

The `spended false` field is the actual spend state: `--select A` never spends,
`research/axis-a/sealed-reserve-spent.json` is unmodified, no reserve id is
marked spent, and no `targets.json` is written.  v2 is a deterministic
preregistration artifact for review; any future run still requires the
anchored freeze/preflight sequence in section 6.  v1 `--check` still reports
`assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0` and
v1 `--select A` still selects nothing.

## 13. Versioned v3 preregistration (T11.114.2 / XCII.716)

v1 (`3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329`) and
v2 (`7ebd3342cb8e4046dd4b7b0fb4184ee2213a8d79aab011648dedb28dd8c48a25`) remain
frozen and byte-identical.  The pre-growth witness document recorded by v2 is
preserved as `research/sealed/reserve-populations-v2-witnesses.json` (SHA-256
`910e21f4abc4dd7dfab28dafc809cc40a6a73a2c7b2ca5be17bf4c6435387bc1`), so v2
`--check` still verifies after the live witness table gained the four private
`constant_multiply_mod` witnesses from XCII.716.

The new deterministic versioned preregistration is
`research/sealed/reserve-populations-v3.json` (`schema`
`tekmerion.reserve-populations/v3`, `protocol_version`
`reserve-populations/v3`, SHA-256
`8d55918b8cda419e45e756b6842d715b6e9389e53b421d534eb7f237f9eef08d`,
generated by `tools/reserve_populations.py --write --schema-version v3`).
Its witness source snapshot is
`research/sealed/reserve-populations-v3-witnesses.json` (SHA-256
`970a304fdd889101b079f1be9bde0820c9be003c244a0efc9f85d06c8f99636c`).

The v3 registry applies the witness-backed assignment rule at its own
registration time against the live witness table:

- `assigned_A=5`, `assigned_B=28`, `eligible_A=5`, `eligible_B=0`,
  `spendable_total=5`, `reserve_spent_this_operation=0`;
- Population A ids (sorted):
  - `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`
  - `arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT`
  - `x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT`
  - `x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT`
  - `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`
- Population B ids are the remaining 28 reserve ids.  The variable-length
  Montgomery-reduction id `x86.bignum_emontredc_8n.BIGNUM_EMONTREDC_8N_CORRECT`
  stays in B and its named blocker is recorded in
  `research/axis-a/reserve-shape-witnesses.json`.

Default `--select A` on v3 is capped at 4 and selects the sorted first four
ids (both x86 cmul ids plus the two ARM tomont ids); `spend_permitted true` and
`spended false` mean selection-only reporting.  No reserve id is spent and
`research/axis-a/sealed-reserve-spent.json` is unchanged.  Any actual run still
requires the anchored preregistration/preflight sequence in section 6.
