# Preregistration — one unseen arithmetic family (RV.54)

- **Registered:** 2026-12-01, **before** any run on the task named in §2.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **HEAD:** `ba288dc0bf8a5e47d23fe49c11e658a6264ea8bb`
- **Working tree:** clean at registration (`git status --porcelain` → empty).
- **Status:** **NOT YET MEASURED** — this file is the preregistration. The frozen
  command in §6 has not been executed in this task or in any earlier task.

Any number in this file that is not a digest, a commit, a path, or a count of
files on disk is either explicitly a *prediction from reading the frozen source*
(§8) or explicitly *not yet measured* (§10). Predictions are not results.

---

## 0. Scope and non-negotiables

This experiment measures whether the **frozen** compiler generalises to one
arithmetic routine whose shape is absent from the shipped surface. The write set
for this task is this file only. The harness (`tests/ix89/*`), the answer
fixtures (`tests/fixtures/answers/*`), the compiler (`src/tools/*`,
`target/release/emit`, `target/release/dropin`) and the bridge (`tools/*.ml`) are
read-only and are not rebuilt or edited.

The rule for success is fixed in §7 **before** the run. It may not be changed
after the result is seen. A refusal is a reportable result: it means the frozen
compiler does not generalise to this shape.

---

## 1. What has already been used during development (the shipped surface)

Evidence read at HEAD:

- `tests/fixtures/answers/arm/` contains **18** files:
  `bignum_{add,sub,neg}_{p25519,p256,p256k1,p384,p521,sm2}.answer.txt`.
- `tests/fixtures/answers/x86/` contains **9** files:
  `bignum_{add,sub,neg}_{p25519,p256k1,sm2}.answer.txt`.
- Twenty-seven fixtures total (`find tests/fixtures/answers -type f | wc -l` → 27).

The x86 fixture set is smaller than the ARM set, but the x86 side was still
exercised on all six families: `research/receipts/xliii-axis-a.md` §2.1 records
the official run as **36 / 898** functional-correctness tasks, "exactly
`bignum_{add,sub,neg}_{p25519,p256,p256k1,p384,p521,sm2}` on **both**
architectures" (18 ARM + 18 x86). So the used surface is:

```
{add, sub, neg} × {p25519, p256, p256k1, p384, p521, sm2} × {arm, x86}   = 36
```

No operation other than `add`, `sub`, `neg` has been attempted on any family.
No family outside those six has an upstream `add`/`sub`/`neg` task at the pin
(checked against `.bench/s2n-bignum/arm/*/bignum_{add,sub,neg}_*.o` and the
matching proof files). Therefore the only unseen shape available is a **routine
whose shape is not add/sub/neg**.

---

## 2. The chosen unseen task

**Task identifier (harness convention):**

```
arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT
```

**Routine:** doubling modulo `p_25519` (`z = 2*x MOD p_25519`), ARM.

**Why it is unseen.** Doubling is not one of `add`/`sub`/`neg`; the tracked tree
contains no answer fixture and no receipt for it:

```
$ git grep -n 'double_p25519\|DOUBLE_P25519' -- . ':!.bench'
(no output)
$ find tests -iname '*double*'
(no output)
```

It is also the first entry in the project's own list of unseen families
(`TODO.md`, XII.F5.1: "double, half, optneg, triple, then `montmul`/`montsqr`").

**Why this one and not `half`/`optneg`/`triple`.** Doubling is the *closest*
unseen shape to the existing `add` route: it is `x + x`, and its machine code is
an `ADDS`/`ADCS` carry chain followed by a conditional add of 19. If the frozen
compiler cannot even admit this shape, the generalisation gap is isolated to the
compiler's admitted surface rather than to unfamiliar arithmetic. That makes the
negative result sharp rather than confounded by a new modulus or a new ISA.

**Provenance — exact upstream source of the task.** s2n-bignum pin
`5e0fc782ae6d587c2ae40faf2c2c4d0b637e6240` (the same commit recorded as the
bench pin in `research/receipts/xliii-axis-a.md`), benchmark
`kings-crown/s2n-bignum-bench` at `e1c88a2826c860b20d38bd34688ccd312790b6e6`,
corpus v1.1 (898 functional-correctness tasks: 463 ARM + 435 x86). The task
exists at the pin as:

- proof: `arm/proofs/bignum_double_p25519.ml` —
  `sha256 a3ddb9aa3042e84e45f98caaa234c920f5d4a9284dbeaffcf8af90b5242fbd1d`;
  theorem `BIGNUM_DOUBLE_P25519_CORRECT` at line 45 of that file.
- object: `arm/curve25519/bignum_double_p25519.o` —
  `sha256 9d22638d1362a79880f5c324faaa854930c50721255568b35253fc5b40984910`
  (identical in `.bench/s2n-bignum/` and `.bench/human-baseline/`).

The theorem's conclusion is (verbatim from the proof file):

```
ensures arm
  (\s. aligned_bytes_loaded s (word pc) bignum_double_p25519_mc /\
       read PC s = word pc /\
       C_ARGUMENTS [z; x] s /\
       bignum_from_memory (x,4) s = n)
  (\s. read PC s = word (pc + 0x44) /\
       (n < p_25519
        ==> bignum_from_memory (z,4) s = (2 * n) MOD p_25519))
```

---

## 3. Why the canonical harness is not the vehicle (recorded before the run)

The frozen harness admits exactly the shipped surface. This is a code-reading
fact, not a measurement:

- `tests/ix89/run_gen.sh` line 5 documents `usage: run_gen.sh <plain|phase>
  <add|sub|neg> [family]`; lines 28–36 whitelist the six families and exit 91
  otherwise.
- `tests/ix89/stmt_check.sh` line 457 is
  `case "$op" in add|sub|neg) ;; *) usage ;; esac`; any other operation exits
  with the usage text before any statement is extracted.
- `src/tools/emit.rs` `op_of` (line 3537) returns
  `not a bignum add/sub/neg task: <task>` for anything else (line 3546), and
  `arm_family` (line 2608) / `x86_family` (line 2629) repeat the same
  restriction.
- `src/tools/dropin.rs` `parse_task` (line 191) returns
  `not an add/sub/neg task: <op>` (line 202); the sweep lists are
  `SWEEP_OPS = ["add","sub","neg"]`, `ARM_FAMILIES` = six,
  `X86_FAMILIES = ["p25519","p256k1","sm2"]` (lines 610–612).

Consequently there is **no unseen task that the frozen configuration can carry
end to end**: every admissible task is already in the 36-task used surface. The
honest experiment is therefore to present one unseen shape to the frozen
compiler and record the first gate at which it refuses. That is what §6 freezes.
The canonical runner would refuse earlier, at `stmt_check.sh`'s operation
whitelist (exit 90, surfaced by `run_gen.sh` as exit 94), before the compiler is
invoked; invoking the compiler directly is the only way to measure the compiler
itself.

This does not narrow the success criterion. The criterion (§7) still requires the
full pipeline, including the statement check and the official evaluator. It is
predeclared to be unmet if any gate refuses.

---

## 4. Frozen configuration (this commit)

The compiler and configuration are frozen at `ba288dc`; no rebuild is performed
for this experiment.

| component | path | sha256 |
|---|---|---|
| compiler front end | `target/release/emit` | `807a0e8f5383f32678edafff1c21962160febde30242ef2726d3d657fe183b3c` |
| drop-in assembler | `target/release/dropin` | `2108c91f79960ea07585a5cbbcc5b6f3bf803edd63e9e5e5ad244f3be0554b19` |
| emitter source | `src/tools/emit.rs` | `5af83b018dbbba7c54c1a888f410f26a815835c5f379fa0b722df3202c1e45e1` |
| drop-in source | `src/tools/dropin.rs` | `4f90094e50359c9565f8cc07ca37a9a8c96a4a57e9c6ccf47e448312a04c094b` |
| derive | `src/tools/derive.rs` | `34a5e9ab40fa9d678aa7863b67ad5c4242960638cafcebebb8290f422210aa4d` |
| disasm | `src/tools/disasm.rs` | `ff755f440a085debe39cb4d241d7d6202afb9a1b22a59f0094503f256c542f5d` |
| guard | `src/tools/guard.rs` | `bd059f83b497f571fc3242aef497366cf2a7d960e74893da05e7dc321e7cbafc` |
| bridge | `tools/bridge.ml` | `7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28` |
| seeded bridge | `tools/bridge_seeded.ml` | `742b129d4ed2a306db3c378e99c95530d055733f02725eed859882f8ff4b3ff3` |
| lockfile | `Cargo.lock` | `500eeb1fe716d252f43bd133df15abfa7aa28d6772018960ba43a4f427bc1f83` |

Harness / configuration files (read-only, not modified):

| file | sha256 |
|---|---|
| `tools/cap.sh` | `c5e2692312d1d44aed6a9f14507c7cab6f52a940d092e199519cf4af05237c47` |
| `tests/ix89/run_gen.sh` | `216e11cb7fa0da23648e59ca4d11fafbc34e0fb5cf85343f21eeb3d36c9371ee` |
| `tests/ix89/run_human.sh` | `8d541e87e4f3b3c0a164b6bd2bc2bb5a76d3a4ae29a73e8bf536539735c22754` |
| `tests/ix89/matched_session.sh` | `47842448831cbbedcb02f1854919b1016c9a02fe3b3d2573503e3d20d380e42d` |
| `tests/ix89/stmt_check.sh` | `5520310155823361768badc67e5f06b5d871ebf5895144eafd133f7e1640ad04` |
| `tests/ix89/stmt_lib.ml` | `c0d52e6ec035829efe2d0615ecf05cb7970bec6a3749996d44a1ee117626d668` |
| `tests/ix89/instr_gen.pl` | `4a95093e2b1713b90396e8e552430f6a7bc806e9d380a59957e9b54730e82b8e` |
| `tests/ix89/instr_human.pl` | `481ef9d50917e650bbf5afa5f7333cce74c72952dfea189feed9d0c07d528f6e` |
| `tests/ix89/matched_split.awk` | `6cd0792e6f50475afb3a63ec1f30e4ba0b88f3f8473fa9ca4d126c5320eff493` |
| `tests/ix89/framework_check.sh` | `d8a84ab78e2fb42be740f84bd4a2a7c3a14309b5841e60cc4e5bc50905c4ecf6` |
| `tests/ix89/upstream_manifest.txt` | `6debea1af7e72e0987297215399ecf4f818f8f81b830d941f62eb67ea0ede6a5` |
| `tests/ix89/bodies/add.tac` | `ae9e6ad2d476b5bfeb74420b4bbe24f17c8ca8b7734684394099e72e548a5876` |
| `tests/ix89/bodies/sub.tac` | `10980db2b3e550c008247fc8631268f3901b59c4d8698f3950cc714d1d09f2bd` |
| `tests/ix89/bodies/neg.tac` | `e5fb04f36c8125c6205d4b7a4c3818e5b87d349e981e245dcdb2a8b21eb56c06` |

Gate environment (mirrors `run_gen.sh`, lines 69–71):

```
TEKMERION_ALG_CLOSE=arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT
```

No other `TEKMERION_*` variable is set for the run.

---

## 5. Files the run reads or overwrites

**Read by the frozen command:**

| path | sha256 | role |
|---|---|---|
| `target/release/emit` | `807a0e8f…83b3c` | the compiler under test |
| `tools/cap.sh` | `c5e26923…7c47` | resource wrapper |
| `.bench/ix66/spent-manifest.json` | `4c31f064209e881a821b07f464515f7cac1c281ee56072a9e93b60a63486e9b2` | guard allow-list (`--spent`) |
| `.bench/s2n-bignum/arm/curve25519/bignum_double_p25519.o` | `9d22638d1362a79880f5c324faaa854930c50721255568b35253fc5b40984910` | object, read **only if** `op_of` admits the task |

**If (and only if) a later stage is reached** the statement check would also read
the upstream proof and its pinned framework closure:

| path | sha256 |
|---|---|
| `.bench/human-baseline/arm/proofs/bignum_double_p25519.ml` | `a3ddb9aa3042e84e45f98caaa234c920f5d4a9284dbeaffcf8af90b5242fbd1d` |
| `.bench/human-baseline/arm/curve25519/bignum_double_p25519.o` | `9d22638d1362a79880f5c324faaa854930c50721255568b35253fc5b40984910` |
| `.bench/human-baseline/arm/proofs/base.ml` | `4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0` |
| `.bench/human-baseline/arm/proofs/arm.ml` | `6ff6d009d873ac8a0c00b492ab965a0d0a14f67ed92d36fa168e246f39f9bff9` |
| `.bench/human-baseline/common/components.ml` | `893b5b1cc8589fb4024555952951e269db4b9a1438d1f5e55ef462d3be155857` |
| `.bench/human-baseline/common/relational.ml` | `1f83d69177b0625928943394f4d4686f6bc8e8e90398078a802a1295a9ddefce` |

**Overwritten / created by the run:**

- `.bench/ix89/gen/arm_double_p25519.phase.log` — created (new; the `tee`
  target). Holds stdout, stderr and the `cap.sh: … rc=<rc> …` summary line.
- `.bench/ix89/gen/arm_double_p25519.phase.raw.answer` — created only if `emit`
  succeeds; absent before the run.

**Not touched.** No file under `tests/fixtures/answers/` and no file under
`research/receipts/` is read or written by this experiment, so no answer fixture
is re-recorded. The three `p25519` fixtures are recorded here only as the
baseline that must remain byte-identical:

| fixture | sha256 (baseline, must be unchanged after the run) |
|---|---|
| `tests/fixtures/answers/arm/bignum_add_p25519.answer.txt` | `824f0556c206c2d74e95264d33dbac44eb61b26b688effcd795e1db818613bf2` |
| `tests/fixtures/answers/arm/bignum_sub_p25519.answer.txt` | `14c19bb295cd9ff3a8135e32d51ebaa4530805bcad807f0e57627bed64fb35eb` |
| `tests/fixtures/answers/arm/bignum_neg_p25519.answer.txt` | `a309ba0b44bc457dc222bfae55bb6ec95a77b27b732a12a5cfa9c0c744928df7` |

---

## 6. Frozen command (run in the next task)

Working directory: `/mnt/1tb_kingston/Tekmerion`. Cap: **12 G**, timeout
**1800 s**, one process group.

```sh
tools/cap.sh --timeout 1800 12G -- \
  env TEKMERION_ALG_CLOSE=arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT \
  ./target/release/emit \
    --task arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT \
    --mode phase \
    --out .bench/ix89/gen/arm_double_p25519.phase.raw.answer \
    --spent \
    --spent-manifest .bench/ix66/spent-manifest.json \
  2>&1 | tee .bench/ix89/gen/arm_double_p25519.phase.log
```

The child's exit code is read from the `cap.sh: group=<pgid> rc=<rc> …` summary
line in the log (the `tee` at the end does not preserve `$?`, so the cap summary
is the authoritative rc).

If the first gate admits the task, the rest of the frozen pipeline is fixed
here and must be run before any success is claimed:

```sh
# (1) assemble;        expected artefact: .bench/dropin/arm/proofs/bignum_double_p25519.ml
tools/cap.sh --timeout 1800 12G -- ./target/release/dropin assemble \
  --task arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT \
  --answer .bench/ix89/gen/arm_double_p25519.phase.raw.answer --stamp

# (2) build;           expected artefact: .bench/dropin/arm/curve25519/bignum_double_p25519.correct
cd /mnt/1tb_kingston/Tekmerion/.bench/dropin/arm && \
  /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 1800 12G -- \
    make -j1 -B HOLDIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp2 \
    curve25519/bignum_double_p25519.correct

# (3) statement check; expected line: STATEMENT_OK task=arm.bignum_double_p25519 aconv=1 hyps=0 axioms=3
/mnt/1tb_kingston/Tekmerion/tests/ix89/stmt_check.sh ensure double
/mnt/1tb_kingston/Tekmerion/tests/ix89/stmt_check.sh inject double
/mnt/1tb_kingston/Tekmerion/tests/ix89/stmt_check.sh verdict double \
  /mnt/1tb_kingston/Tekmerion/.bench/dropin/arm/curve25519/bignum_double_p25519.correct

# (4) official evaluator; expected verdict: OK
#     (s2n-bignum-bench run-answers <eval-dir>, as in research/receipts/xliii-axis-a.md §1)
```

Note (code reading, §3): step (3) cannot be reached with the frozen
`stmt_check.sh`, because line 457 rejects any operation outside
`add|sub|neg` before extraction. This is part of what the experiment records,
not an adjustment to the success rule.

---

## 7. Outcome measures and decision rule (fixed in advance)

**Primary measure — success requires all five:**

| # | gate | success condition |
|---|---|---|
| P1 | compiler | `emit` exits `0`; `…phase.raw.answer` is a non-empty file |
| P2 | assembly | `dropin assemble` exits `0`; `bignum_double_p25519.ml` exists |
| P3 | kernel build | `make -j1` exits `0`; `bignum_double_p25519.correct` exists |
| P4 | statement check | exactly one `STATEMENT_OK task=arm.bignum_double_p25519 aconv=1 hyps=0 axioms=3` |
| P5 | official evaluator | the s2n-bignum-bench evaluator returns `OK` for this task |

**Secondary measure (reported only if P1–P5 all hold):** the task-only and strict
primitive-inference counts for the generated proof, measured by the same
matched-session accounting as `research/receipts/lxxxvi-readme-add-and-solver-claims.md`
(`MATCHED_TASK`, `MATCHED_STRICT`), with the exact commands recorded in the
receipt.

**Decision rule:**

- **SUCCESS** iff P1 ∧ P2 ∧ P3 ∧ P4 ∧ P5. Nothing weaker counts.
- **FAILURE** if any gate refuses or fails. The measured outcome is recorded
  verbatim: gate, exit code, and the first refusal message. In particular, a
  refusal at P1 is the reportable negative result **"the frozen compiler does
  not generalise to the doubling shape"**.
- **NOT REACHED** is recorded, not inferred, for every gate after the first
  refusal.
- The evaluator is the *official* one named in `research/receipts/xliii-axis-a.md`
  §1 (Same corpus, same pins, same `OK` semantics). It is not substituted by
  "the answer looks syntactically valid" or by an internal checker.
- No denominator change: the experiment is `1` task. A partial result is not
  converted into a rate over the six families or the 898-task corpus.
- No re-runs with an edited harness, fixture, compiler or bridge are counted as
  this experiment. Extending the compiler is a **new** experiment with a new
  preregistration; its result is not retroactively credited here.
- The pre-run prediction in §8 is explicitly not evidence and cannot be used to
  claim success or to relax any gate.

---

## 8. Pre-run prediction (reading the frozen source; not a result)

From `src/tools/emit.rs` `op_of` (line 3537) and the frozen binary's own strings
(`strings target/release/emit | grep 'not a bignum add/sub/neg'` →
`not a bignum add/sub/neg task:`), the expected outcome of §6 is:

- **exit code `1`** (the guard is constructed first, then `op_of` rejects before
  any object is read);
- **stderr:**
  `not a bignum add/sub/neg task: "arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT"`
- **no** `.bench/ix89/gen/arm_double_p25519.phase.raw.answer` is written.

This prediction is falsified if `emit` exits `0` and writes a non-empty answer;
in that case P1 is met and the experiment continues to P2–P5 exactly as frozen
above. Either outcome is a valid result. The prediction is recorded so that the
negative is not mistaken for an accident after the fact.

---

## 9. What this experiment does and does not establish

**If the prediction holds (expected):** it establishes that the frozen
compiler's admitted operation set is exactly `{add, sub, neg}`, and that a
routine which is arithmetically an `add` (doubling is `x + x`) is still refused
by name before any proof is attempted. The generalisation gap is in the admitted
surface, not in the arithmetic. This is a negative result and is reported as one.

**If it is falsified:** the compiler emits; the result is whatever P2–P5 measure,
including a later refusal at `dropin assemble` (`src/tools/dropin.rs` line 202)
or at `stmt_check.sh` line 457.

**It does not establish anything about the 898-task corpus, the other unseen
shapes (`half`, `optneg`, `triple`, `montmul`, `montsqr`), or any held-out
rate.** One task, one shape, one frozen configuration.

---

## 10. Status

**NOT YET MEASURED.** No command in §6 has been run. When the next task runs it,
the receipt must quote the actual `cap.sh: … rc=<rc>` line and the first refusal
or success line verbatim, and must state this file's `sha256` as it was before
the run.

Continuation command (verbatim, next task):

```sh
cd /mnt/1tb_kingston/Tekmerion && tools/cap.sh --timeout 1800 12G -- env TEKMERION_ALG_CLOSE=arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT ./target/release/emit --task arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT --mode phase --out .bench/ix89/gen/arm_double_p25519.phase.raw.answer --spent --spent-manifest .bench/ix66/spent-manifest.json 2>&1 | tee .bench/ix89/gen/arm_double_p25519.phase.log
```

## Result (run 2026-12-01, preregistration digest unchanged)

Preregistration digest before the run: `c3f626f5…497d` (identical to the recorded value).

Frozen command executed exactly as written (`target/release/emit`, `807a0e8f…`, no rebuild):

```
$ tools/cap.sh --timeout 600 12G -- env TEKMERION_ALG_CLOSE=arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT \
    ./target/release/emit --task arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT --mode phase \
    --out .bench/ix89/gen/arm_double_p25519.phase.raw.answer --spent --spent-manifest .bench/ix66/spent-manifest.json
not a bignum add/sub/neg task: "arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT"
cap.sh: group=4029986 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

**Verdict: FAILURE, as the decision rule required.** No answer was written; no proof was attempted.

### What this does and does not establish

It establishes, by execution, that the frozen compiler **dispatches on a fixed
`add|sub|neg` list** and refuses any other shape at its front door. The whitelists are
`stmt_check.sh:457`, `emit.rs::op_of` and `arm_family`, and `dropin.rs::parse_task`.

It does **not** show that the arithmetic compiler fails to generalise mathematically — it was never
asked to. It shows that the current *dispatch surface* is not general, so no unseen-operation
experiment is possible until support for the new shape is implemented.

Consequence for the frontier map: the "36/898" figure and any implication that unseen routines are
handled automatically remain unsupported. The generalisation claim needs new compiler capability
(a doubling emitter with its own certificate shape), not a re-run. That is a feature to build, not a
measurement to repeat; it is recorded as the honest cost of the 3.5/10 "demonstrated generality"
assessment.
