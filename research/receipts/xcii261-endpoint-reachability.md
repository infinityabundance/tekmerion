# XCII.261 — the pilot endpoint is unreachable outside madd (confirmed), and two doc figures corrected

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `44fe5e2`
- **Deliverable:** check the reviewer's item 1 — whether the pre-registered primary endpoint
  (`strict_certified_invariant_count`) can be non-zero on a sealed (non-madd) target — and correct
  the two documentation figures the review flagged.

## 1. The endpoint is unreachable outside madd — confirmed by probe

The three strict flags are read at exactly three sites, all inside
`inner_padown_close_checked` (`src/tools/emit.rs` 13127, 13463, 14362). A supported **non-madd
loop** target emits byte-identically with and without all three:

```
$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/add_plain.tactic
$ TEKMERION_STRICT_P3=1 TEKMERION_STRICT_ACC=1 TEKMERION_STRICT_ZT=1 \
    target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/add_strict.tactic
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/add_plain.tactic
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/add_strict.tactic
```

So on a non-madd target no strict wrap is emitted, and the primary endpoint is **0 by
construction** for both the engine and baseline arms. The reviewer's reading is correct. The
endpoint cannot distinguish a working engine from a non-dispatched one until strict emission is a
property of every certificate-driven subproof on the general route (T11.49.1.2), with a generic
`noop` control and a non-madd dry run that shows a non-zero count (T11.49.1.3).

`research/sealed/endpoint.json` now carries
`"status": "unreachable-pending-generic-strict-emission"` with a note. The endpoint *definition* is
not rewritten; the pilot is not run.

## 2. Two documentation figures corrected

- `research/CLAIMS.md`: "843 additional closures" → **644** (898 − 254 remaining).
- `README.md` line 78: "71 text-ports" → **72** (the machine-readable ledger reports 72; XCII.255
  already fixed the two other 71→72 sites).

## 3. PROFILE units

`PROFILE <task> <float> <verdict>` is **seconds**: `elapsed = Unix.gettimeofday () - t0` at
`.bench/s2n-bignum-bench/combine-answer-and-setup.py:63`. The madd profile `4.763` is 4.763 s.

## 4. What is already closed from the same review

The review's item 4 (dependency-closed replay + artefact binding for `9b72b5a0…`) was completed in
XCII.255: genuine-session replay `PASS 1,2,3`, `nhyps=0`, `nfrees=0`; artifact binding
`efbcd67b…`; `currently_admissible=yes`; README/CLAIMS read 254/254. Item 2's store-conservation
constructor is also done (XCII.258). The remaining §5.2 fences (decoded adds/adcs predicate,
csel/b.ls shape fence, X6/X7/X8 refusal) and the `MATCH_MP` wiring are filed in T11.49.

## 5. Scope

No pilot target was run; no `proved`/`refused` row is claimed. The frozen target set, strata, engine
freeze and `frozen.json` are unchanged; coverage stays **254/898**.
