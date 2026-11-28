# XXXIII — the first measured matched-session victories (`add`, `neg`)

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `a833e2f` (the measurement run); `main` untouched at the time of measurement.
- **Files:** `tools/bridge.ml` (aggregate cache, `XXXII.2`), `src/tools/emit.rs` (liveness + trailing-`ret`
  guard, `XXXI.E`/`XXXIII.1.4`), `src/tools/config.rs` (`TEKMERION_LIVENESS` in the freeze set),
  17 ARM answer fixtures, `tests/tools_receipt.rs`, `tests/fixtures/curve_check_bridge.txt`,
  `research/receipts/freeze-closure-v8.json`.
- **Shared framework:** untouched. `UPSTREAM_UNCHANGED 1` with the four pinned hashes below.

## The claim

> Tekmerion automatically generated a kernel-checked proof of the ARM Curve25519 negation
> correctness theorem requiring fewer primitive HOL Light inferences than the original hand-written
> s2n-bignum reference proof, under matched-session accounting.

The same holds for addition, narrowly. It does **not** hold for subtraction, and it is **not** a
strict self-contained win, a wall-clock win, or a world first (§7).

## 1. The measured result

Matched-session = task-only proof construction in the benchmark session with the support library
kernel-checked and loaded before the counter starts (`L7 = 1,496,597`, measured at `7acf887`, unchanged).
Strict = the whole proof-construction ledger including that library construction. Every figure below
is read from a fresh `.correct` file produced in this run (`.bench/xxxiii-win2/`), not derived except
where the column says so.

| task | strict (5-run, identical) | matched-session | human | matched ratio | verdict |
|---|---:|---:|---:|---:|---|
| add | **3,341,180** | **1,844,583** | 1,848,494 | **0.99788×** | **win by 3,911** |
| sub | **4,138,534** | **2,641,937** | 1,283,174 | 2.05891× | loss by 1,358,763 |
| neg | **2,184,655** | **688,058** | 721,473 | **0.95369×** | **win by 33,415** |

All three matched numbers are **measured** by `tests/ix89/matched_session.sh`, not obtained by
subtracting L7: `MATCHED_RESULT … l7=1496597 task=1844583 total=3341180`,
`… task=2641937 total=4138534`, `… task=688058 total=2184655`.

Strict ratios (strict includes L7): add 1.8075×, sub 3.2252×, **neg 3.0280×**. The strict column is
printed so the win cannot be read as a strict one.

### Cumulative since IX.89

| task | IX.89 | now (strict) | eliminated | reduction |
|---|---:|---:|---:|---:|
| add | 5,745,767 | 3,341,180 | 2,404,587 | **41.85 %** |
| sub | 9,029,510 | 4,138,534 | 4,890,976 | **54.17 %** |
| neg | 5,683,733 | 2,184,655 | 3,499,078 | **61.56 %** |
| **combined** | **20,459,010** | **9,664,369** | **10,794,641** | **52.76 %** |

## 2. What produced it (two mechanisms, decomposed)

1. **Aggregate-theorem sharing (`XXXII.2`).** The chain aggregate is a theorem about the selected
   chain's limb equations. `bridge_aggregates` now caches it, keyed on the chain's own
   `(weight, limb conclusion)` pairs, and reuses a cached theorem only when every `hyp` it carries
   (and every `hyp` of every limb theorem) is `aconv` a member of the current proof context
   (`concl :: hyp` of every assumption, set at both call sites). The kernel re-checks every use.
   Measured on `neg`: 5 constructions → 2 (3 `cache-hit`, 0 `cache-stale`, 2 `cache-miss`).
2. **Static liveness (`XXXI.E`), restored by a guard fix (`XXXIII.1.4b`).** The straight-line guard
   originally refused *any* control-flow mnemonic, including the trailing `ret` that `CFI_RET`
   expands to in every routine, so liveness was silently off. The guard now allows a single trailing
   return and still refuses a branch anywhere else.

Decomposition, measured at successive commits (the only difference between the cache-only and the
final column is the guard fix, which only re-enables liveness):

| task | IX.104 (pre-cache, pre-liveness) | + aggregate cache (liveness off) | + liveness restored | cache saving | liveness saving |
|---|---:|---:|---:|---:|---:|
| add | 3,749,057 | 3,476,188 | 3,341,180 | **272,869** | **135,008** |
| sub | 4,712,887 | 4,258,975 | 4,138,534 | **453,912** | **120,441** |
| neg | 2,276,021 | 2,239,382 | 2,184,655 | **36,639** | **54,727** |

The liveness deltas reproduce the earlier measured values exactly, so the conservative condition-code
defaults added in `XXXIII.1.3` changed no count on these three routines.

## 3. Every check, in the same run

```
neg  STAMP_INFERENCES 2184655
     STATEMENT_OK task=arm.bignum_neg_p25519 aconv=1 hyps=0 axioms=3
add  STAMP_INFERENCES 3341180
     STATEMENT_OK task=arm.bignum_add_p25519 aconv=1 hyps=0 axioms=3
sub  STAMP_INFERENCES 4138534
     STATEMENT_OK task=arm.bignum_sub_p25519 aconv=1 hyps=0 axioms=3
matched add  STAMP_INFERENCES 1844583  STATEMENT_OK … aconv=1 hyps=0 axioms=3
matched sub  STAMP_INFERENCES 2641937  STATEMENT_OK … aconv=1 hyps=0 axioms=3
matched neg  STAMP_INFERENCES 688058   STATEMENT_OK … aconv=1 hyps=0 axioms=3
```

Liveness was **on** in every run: exactly one `TEKMERION_LIVENESS instructions=…` line and **zero**
`TEKMERION_LIVENESS_UNAVAILABLE non-straight-line` lines in all 15 plain `.correct` files, the phase
file and the three matched files. `neg`: `instructions=20 first_store=18`; `add`: 20/18; `sub`: 18/16.

- **Plain = phase.** neg plain and phase both `STAMP_INFERENCES 2184655`, both `STATEMENT_OK …`.
  Phase adds 178 `PHASE_MARK` lines and nothing else.
- **A/B identity.** `AB_COMPARE … states=39 assumptions=831 frames=38 bridge_hyps=7` and
  `AB_IDENTICAL …` (same counts); `AB_INFERENCES backend=tekmerion 688058`,
  `backend=upstream 740458`; `AB_STRICT … 2184655 / 2237055`; `GEN_AB_RC 0`. The upstream simulation
  backend is also above 721,473: the win comes from the state engine, not from a changed goal.
- **Upstream untouched.**
  ```
  UPSTREAM_HASH common/components.ml 893b5b1cc8589fb4024555952951e269db4b9a1438d1f5e55ef462d3be155857
  UPSTREAM_HASH common/relational.ml 1f83d69177b0625928943394f4d4686f6bc8e8e90398078a802a1295a9ddefce
  UPSTREAM_HASH arm/proofs/arm.ml 6ff6d009d873ac8a0c00b492ab965a0d0a14f67ed92d36fa168e246f39f9bff9
  UPSTREAM_HASH arm/proofs/base.ml 4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0
  UPSTREAM_UNCHANGED 1
  ```
- **Freeze.** `freeze-closure-v8.json` generated at `a833e2f`, 77 source files,
  `source_digest 28226e54f86b9ffd4c77f7480d7ce8c9201e3fc7e54c0e0990bb7041a806e721`,
  `OK: effective configuration verified: 8 TEKMERION_* variables`. The v6 tag is unmoved
  (`fce9ca4…` → `cb054bd…`).

## 4. Wall time (required second column, not a claim)

Harness wall time, median of five runs (`.bench/xxxiii-win2/`; counts are bit-identical across
repetitions, only time varies):

| task | wall median | range | inferences |
|---|---:|---:|---:|
| add | 91.097 s | 90.716–91.311 | 3,341,180 |
| sub | 91.752 s | 91.679–92.573 | 4,138,534 |
| neg | 88.007 s | 86.948–88.254 | 2,184,655 |

These are not compared to the human wall time here (it was not measured in this run), so **no
wall-clock claim is made**.

## 5. Commands (verbatim)

```
cargo build --release --offline
TEKMERION_RECORD_ANSWERS=1 cargo test --offline --test tools_emit -- --nocapture
cargo test --offline --no-fail-fast                 # passed=399 failed=0
cargo clippy --offline --all-targets -- -D warnings # rc=0
tools/cap.sh 4G -- cargo run --offline --quiet --bin freeze -- manifest \
  --out research/receipts/freeze-closure-v8.json --tag freeze-rust-closure-v8
tools/cap.sh 4G -- cargo run --offline --quiet --bin freeze -- verify \
  --manifest research/receipts/freeze-closure-v8.json
tests/ix89/run_gen.sh plain {add,sub,neg}            # ×5 each, sequential
tests/ix89/run_gen.sh phase neg
tests/ix89/matched_session.sh {add,sub,neg}
TEKMERION_AB=1 tests/ix89/run_gen.sh plain neg
tests/ix89/framework_check.sh hashes
```

Every HOL build ran through `tools/cap.sh 12G -- make -j1`, one at a time; no cap fired
(`sampled_group_peak_rss_kb` ≈ 1.9–2.1 GB, `max_process_vmhwm_kb` ≈ 1.7–1.9 GB). `free -g` before the
run: 85 GB available; `df`: 264 GB free.

## 6. Artefacts

`.bench/xxxiii-win2/` (git-ignored): `<op>_run1..5.correct` and `.log`; `neg_phase.log`;
`add|sub|neg.matched.correct`; `neg_ab.log`; `framework_hashes.log`; `step1_cargo_test.log`;
`step1_clippy.log`; `step2_freeze_{manifest,verify}.log`; `run_one.sh`.
The `matched_session.sh` console transcript is `.bench/xxxiii-win2/{add,sub,neg}_matched.log`.

## 7. What this does not establish

- **Not a strict win.** Strict neg is 3.0280× the human count; add 1.8075×; sub 3.2252×.
- **Not a wall-clock win.** No human wall time was measured.
- **Not a world first.** Automated systems have found shorter proofs than human-authored ones
  (for example GPT-f on Metamath); historical priority for this machine-code theorem is not claimed.
  Both upstream reference proofs derive from John Harrison's original work; the negation proof was
  added as “Add curve25519 field negation” on 2022-03-08 and has since been maintained upstream.
- **The win needs the Tekmerion state engine.** On the upstream simulation backend the same
  generated `neg` proof costs 740,458 (`AB_STRICT backend=upstream 2237055`), above the human 721,473.
  The arithmetic route alone does not beat the human proof; the state engine does. Beating the human
  proof with both proofs on the same simulator (arithmetic parity) is the next target.
- **One accounting model, one family.** Matched-session on `arm/neg_p25519` and `arm/add_p25519`.
  Sub loses. Other routines, other families and held-out generalisation are not measured.
- **No isolation of the two mechanisms beyond §2.** The cache-only and liveness-only columns are
  measured at successive commits; their sum is checked against the final measured total exactly.
- **The native checker soundness problem remains open**, as does timing superiority.

## 8. One-line verdict

```
WIN (matched session, measured): add 1,844,583 < 1,848,494 (0.99788x, -3,911); neg 688,058 < 721,473 (0.95369x, -33,415); sub 2,641,937 > 1,283,174 (2.05891x). Strict: 3,341,180 / 4,138,534 / 2,184,655. Every run STATEMENT_OK aconv=1 hyps=0 axioms=3, upstream unchanged, A/B identical, plain=phase, freeze v8 (8 vars) at a833e2f. Human baseline re-measured 5x in the same harness (delta 0).
```

## 9. Append 2026-11-28 — human baseline re-measured in the same harness, and the lever gate

**XXXIV.1.1.** The human figures were re-measured with `tests/ix89/run_human.sh plain <op>` — the
same harness, binary and counter placement as the generated proofs — **five times per task**, one
build at a time, each `tools/cap.sh 12G -- make -j1`:

| task | five values | median | carried forward | delta | wall median |
|---|---:|---:|---:|---:|---:|
| add | 1,848,494 ×5 | 1,848,494 | 1,848,494 | **0** | 73.474 s |
| sub | 1,283,174 ×5 | 1,283,174 | 1,283,174 | **0** | 73.171 s |
| neg | 721,473 ×5 | 721,473 | 721,473 | **0** | 76.459 s |

Every run `HUMAN_RUN … rc=0`, `HUMAN_CORRECT_INF` as above, and `UPSTREAM_UNCHANGED 1`; the scratch
proof files were restored and the three `.bench/human-baseline` files were byte-identical before and
after (`BYTE_IDENTICAL_ALL`). **The add margin is therefore 3,911 against a freshly measured human
baseline, not a carried-forward one.** The `add` generated side used the receipted matched artefact
(`STAMP_INFERENCES 1844583`) and the strict artefact (`3341180`), both unchanged at this tree; the
fresh `neg` run independently confirms the proof text is unchanged.

**Fresh generated `neg` at this tree:** plain `STAMP_INFERENCES 2184655`, phase `2184655`,
`STATEMENT_OK`, `GEN_UPSTREAM_UNCHANGED 1`.

**XXXIV.1.3 — no silent lever failure.** `tests/ix89/lever_report.sh` parses the phase `.correct` and
requires every declared lever to fire or to declare a reason; `run_gen.sh` fails a phase run whose
report fails. Output on the fresh `neg` phase artefact:

```
LEVER liveness fired=1 skipped=0 reasons=none
LEVER supersede fired=9 skipped=0 reasons=none
LEVER frame fired=19 skipped=0 reasons=none
LEVER aggregate cache fired=3 skipped=2 reasons=cache-miss
LEVER carry certificate fired=1 skipped=12 reasons=antecedent,antecedent-hoist,undetermined-relaxation
LEVER hoist fired=3 skipped=0 reasons=none
LEVER selector fold fired=0 skipped=1 reasons=not-instrumented
LEVER_REPORT_OK
```

Negative self-tests (scratch files) fail as required: `liveness:empty-reason`, `liveness:absent`,
`hoist:empty-reason` → `LEVER_REPORT_FAIL`, rc=1; a file with all skips declared → `LEVER_REPORT_OK`.
This is the gate that would have caught the trailing-`ret` regression before it reached a receipt.

**Environment note.** An orphaned HOL proof-object replay (`PID 925287`, parent `systemd --user`,
36 h elapsed, 9.6 MB RSS, no I/O, 3 voluntary context switches) was observed on the host. It is not
a build and was not started by this run; it was left alone. The measurement builds ran sequentially
with `-j1` and 76–81 GB available; counts are deterministic and unaffected.
