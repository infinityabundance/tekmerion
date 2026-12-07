# XCII.257 — sealed-pilot smoke probe: the frozen engine has no sealed dispatch

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `4f0db99` (checked out; the orchestrator commits)
- **Deliverable:** confirm, before running the 12-target pilot, that the frozen
  engine can actually be invoked on a sealed target.
- **Result in one line:** it cannot. The frozen `emit` is **task-name-driven**;
  none of the 12 sealed task ids is in its op registry, so it refuses before any
  route runs. A 0/12 pilot would therefore measure a dispatch gap, not the
  discovery machinery. **No pilot run was made.**

## 1. The probe

The frozen release engine (`target/release/emit`, sha `25e5f5ee…`, XCII.252) was
invoked exactly as an answer attempt, once per representative target:

```
$ target/release/emit --task arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT --mode answer --out /tmp/probe.tactic
rc=1 wrote=0
not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT"

$ target/release/emit --task arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT --mode answer --out /tmp/probe.tactic
rc=1 wrote=0
not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT"

$ target/release/emit --task x86.bignum_cmod.BIGNUM_CMOD_CORRECT --mode answer --out /tmp/probe.tactic
rc=1 wrote=0
not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "x86.bignum_cmod.BIGNUM_CMOD_CORRECT"
```

## 2. Why: the engine's interface

`parse_emit_args` (`src/tools/emit.rs`) accepts only `--task`, `--mode`, `--out`,
`--accumulate-out`, `--work` and guard flags. There is **no `--object` or
`--statement` input**: the engine selects a route from the task id, and its
supported families are `add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr`.
The 12 frozen pilot ops (`amontredc`, `cdiv_exact`, `divmod10`, `ksqr_16_32`,
`montifier`, `muladd10`, `cdiv`, `cmnegadd`, `cmod`, `kmul_16_32`, `modexp`,
`montredc`) are not in that registry, so every one refuses before decoding.

`tools/sealed_bench.py` supports a `{object} {statement}` compiler template, but
no shipped binary consumes those arguments for construction. `capture_emitted.sh`
passes `--object`/`--query` to its *kernel* step, and invokes the engine with
`--task` only.

## 3. What this means for the pilot

- The pre-registration (`research/sealed/STRATA.md`, `endpoint.json`) predicts
  **0/12 complete closes**. That prediction is confirmed, but for a **structural
  reason**: no route is invoked, so the primary endpoint
  (`strict_certified_invariant_count`) is 0 because there is no attempt, not
  because an invariant was constructed and failed to certify.
- Running the 12 now would produce 12 identical refusals and teach nothing about
  DSFB, coarsening or the certificate machinery. Per the reviewer's own warning,
  a result that cannot distinguish a working engine from a non-dispatched one is
  not a pilot result.
- Therefore the honest status is: **queries extracted (XCII.256), engines and
  libraries frozen (XCII.252), run blocked on the missing object-driven sealed
  dispatch.** This is a capability boundary, published as such.

## 4. The next engineering item this exposes

A sealed run needs a route that takes the **object and the formal query** and
decodes the target (as `capture_emitted.sh` already does on the kernel side),
rather than selecting a handler by task id. That is the general lowering the
pilot was meant to exercise; it is recorded as a new queue item (T11.48.1). Until
it exists, the pilot is not runnable.

## 5. Scope

- No pilot target was run; no `proved`/`refused` row is claimed.
- The frozen target set, strata, endpoint, engine freeze and `frozen.json` are
  unchanged; coverage stays **254/898**.
- The pre-registered 0/12 is retained as a prediction, with the structural
  explanation above.
