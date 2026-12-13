# XCII.565 — dependency-closed replay of the two ARM `demont` answers

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `47676fa` (checked out; the orchestrator commits)
- **Deliverable (T11.96.7, second half):** produce dependency-closed `PASS`
  rows for the two ARM Montgomery answers `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT`
  and `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT`, which the unmodified
  official evaluator returned `OK` (XCII.564), following the XCII.255 replay
  procedure.
- **Result in one line:** both answers replay **`PASS 1,2,3`** in the genuine
  stamped session with `NHYPS 0`, `NFREES 0`, registry `3` / axioms `3`; two
  rows are appended to `research/receipts/xcii25-dependency-closed-replay.json`
  (256 → 258, purely additive) and one `xcii565_extension` block is added.

## 1. Inputs — the exact adjudicated bytes

The answers are the exact bytes the XCII.564 evaluator adjudicated. The
generator re-asserts each digest and byte length before any substitution; the
digests were confirmed from the files, not hand-typed:

```
$ sha256sum .bench/xcii559/capture-p256/answer.fed .bench/xcii558/capture-sm2/answer.fed
f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638  .bench/xcii559/capture-p256/answer.fed
43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7  .bench/xcii558/capture-sm2/answer.fed
```

| task | answer file | sha256 (first 12) | bytes |
|---|---|---|---:|
| `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | `.bench/xcii559/capture-p256/answer.fed` | `f9e95c24…` | 1681 |
| `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | `.bench/xcii558/capture-sm2/answer.fed` | `43e574f7…` | 1680 |

The generator refuses if either digest or byte length differs.

## 2. The generator — mechanical substitution only

`gen_x565.py` is a copy-adaptation of the XCII.255 generator `gen_x245.py`
(the original `gen_x245.py` and `run_chunk.sh` are **not** modified). It is
stored at `.bench/xcii565/gen_x565.py`; it writes modules into the shared,
unmodified XCII.34 harness `gen/` directory and never loads the benchmark's
cheated `ml_files` corpus.

For each task the generator:

1. reads the adjudicated answer bytes from the `.fed` file and refuses unless
   `sha256 == expected` **and** length matches;
2. refuses if the answer mentions `ml_files` or calls `CHEAT_TAC`;
3. reads the upstream proof module **only** to (a) copy the pre-`_CORRECT`
   prefix (the ELF byte definition and the `*_EXEC` rule; the `needs` directive
   and the modulus `new_definition` are stripped and supplied by the shared
   `X25` prelude/defs, exactly as `gen_x245.py` does) and (b) locate the
   `_CORRECT` proof block and keep its statement *verbatim, including the
   surrounding backticks*;
4. proves the located statement with the adjudicated answer inserted **verbatim
   in place of the block's tactic body** — the answer is never augmented with
   any content from the proof file.

The insertion is therefore a pure text substitution: `prove (<statement from the
located block>, <adjudicated answer>)`. The located statement is cross-checked to
equal the benchmark `problems.json` query modulo whitespace/backticks (both
tasks: `True`), so the replayed theorem is exactly the benchmark statement.

Generator run (verbatim):

```
$ python3 .bench/xcii565/gen_x565.py
[X565_t_000] arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
  block lines 65..115  answer f9e95c242beb… (1681 B)
  stripped prefix: ['needs "arm/proofs/base.ml";;', 'let p_256 = new_definition `p_256 = 115792089210356248762697446949407573530086143415290314195533631308867097853951`;;']
[X565_t_001] arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT
  block lines 65..115  answer 43e574f70165… (1680 B)
  stripped prefix: ['needs "arm/proofs/base.ml";;', 'let p_sm2 = new_definition `p_sm2 = 0xFFFFFFFEFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF00000000FFFFFFFFFFFFFFFF`;;']
generated 2 task modules; moduli=['p_256', 'p_sm2']
```

The substitution inputs are captured for audit at
`.bench/xcii565/X565_t_000.block.txt` (the located block) and
`.bench/xcii565/X565_t_000.substituted.txt` (the generated module), and likewise
for `X565_t_001`. Manifest: `.bench/xcii565/manifest_x565.json`.

## 3. Commands and verbatim output

`free -g` before the work (≥ 3 × 12 G required): **97 GB available**, 44 GB free
disk. One HOL process at a time; each run is a single task under the harness's
own `tools/cap.sh` (compiles capped at `12G`; the run is capped
`--timeout 3600 12G`). No cap fired.

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          27          67           0          30          97
Swap:            125          45          80
```

### 3.1 p256 — `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT`

```
$ bash .bench/xcii34/run_chunk.sh x565demontp256 arm 3600 X565_t_000
=== COMPILE X565_t_000 01:41:01 ===
=== COMPILE MAIN 01:41:02 ===
=== LINK 01:41:02 ===
=== RUN x565demontp256 01:41:02 timeout=3600s ===
=== DONE x565demontp256 rc=0 01:41:33 ===
```

`.bench/xcii34/work/x565demontp256.out` (decisive lines; the file is otherwise
dominated by prelude `Searching`/`solved` chatter):

```
X58_TASK_START arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 1797126092.597999
X58_TASK arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT PASS 1,2,3
X58_NHYPS arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 0
X58_NFREES arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 0
X58_REGISTRY arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 3
X58_AXIOMS arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 3
X58_TASK_END arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 1797126093.813755
```

Task-local wall `1797126093.813755 − 1797126092.597999 = 1.215756 s`; chunk wall
`32.033 s` (compile + link + run). Cap line:
`cap.sh: group=2339618 rc=0 sampled_group_peak_rss_kb=188552 max_process_vmhwm_kb=188552`.

### 3.2 sm2 — `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT`

```
$ bash .bench/xcii34/run_chunk.sh x565demontsm2 arm 3600 X565_t_001
=== COMPILE X565_t_001 01:41:39 ===
=== COMPILE MAIN 01:41:39 ===
=== LINK 01:41:39 ===
=== RUN x565demontsm2 01:41:39 timeout=3600s ===
=== DONE x565demontsm2 rc=0 01:42:11 ===
```

`.bench/xcii34/work/x565demontsm2.out` (decisive lines):

```
X58_TASK_START arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT 1797126129.851029
X58_TASK arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT PASS 1,2,3
X58_NHYPS arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT 0
X58_NFREES arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT 0
X58_REGISTRY arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT 3
X58_AXIOMS arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT 3
X58_TASK_END arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT 1797126131.148782
```

Task-local wall `1797126131.148782 − 1797126129.851029 = 1.297753 s`; chunk wall
`32.115 s`. Cap line:
`cap.sh: group=2340632 rc=0 sampled_group_peak_rss_kb=188284 max_process_vmhwm_kb=188284`.

Both runs: `PASS 1,2,3`, `NHYPS 0`, `NFREES 0` — the acceptance criterion. Two
runs total, one task each, sequential.

## 4. Rows added to the replay registry

`research/receipts/xcii25-dependency-closed-replay.json` grows `256 → 258`. The
file is exactly `json.dumps(obj, indent=1) + "\n"` (verified byte-for-byte before
editing), so the append is purely additive: `git diff --numstat` is
**154 insertions, 0 deletions**, and the first 256 rows plus every other
top-level key are confirmed byte-identical to `HEAD`. File sha256 before
`149980ff92b0321126350ee4f6d35a9e7ecd8c3e67263542e7f7924c9d3a51e3`, after
`42b3f7ab01f593b9a972f4ec44a87305da05217b5296010ea725192a5c5c9e50`.

Rows added (full objects):

```json
{
 "task": "arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT",
 "arch": "arm",
 "status": "PASS",
 "axiom_mask_ids": [1, 2, 3],
 "axiom_mask_standard": true,
 "extra_axiom_ids": [],
 "nhyps": 0,
 "nfrees": 0,
 "session_registry_size": 3,
 "session_axioms_count": 3,
 "wall_s_task_local": 1.215756,
 "estimate_xcii21_prove_s": null,
 "chunk": "x565demontp256",
 "defining_upstream_file": ".bench/s2n-bignum/arm/proofs/bignum_demont_p256.ml",
 "benchmark_template": "ml_files/arm/bignum_demont_p256.ml",
 "answer_sha256": "f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638",
 "identity": "re-run-current",
 "rerun": true,
 "rerun_receipt": "research/receipts/xcii565-demont-replay.md",
 "construction": "generated:research/receipts/xcii565-demont-replay.md"
},
{
 "task": "arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT",
 "arch": "arm",
 "status": "PASS",
 "axiom_mask_ids": [1, 2, 3],
 "axiom_mask_standard": true,
 "extra_axiom_ids": [],
 "nhyps": 0,
 "nfrees": 0,
 "session_registry_size": 3,
 "session_axioms_count": 3,
 "wall_s_task_local": 1.297753,
 "estimate_xcii21_prove_s": null,
 "chunk": "x565demontsm2",
 "defining_upstream_file": ".bench/s2n-bignum/arm/proofs/bignum_demont_sm2.ml",
 "benchmark_template": "ml_files/arm/bignum_demont_sm2.ml",
 "answer_sha256": "43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7",
 "identity": "re-run-current",
 "rerun": true,
 "rerun_receipt": "research/receipts/xcii565-demont-replay.md",
 "construction": "generated:research/receipts/xcii565-demont-replay.md"
}
```

An `xcii565_extension` block records the receipt, head `47676fa`, the two tasks
(`closed: 2`, `passes: 2`), the answer source (the two `.fed` digests), session
control (`registry 3`, `axioms 3`, injected-axiom mask `[4]`), the method, the
mask set `[[1,2,3]]`, the two chunk cap lines, and the `rows`. It also states
plainly that the demont tasks are **not yet admitted**.

`dependency_dimension()` (`tools/evidence_dimensions.py:1203`) now returns
`yes` for both tasks (`status PASS`, mask `[1,2,3]`, `nhyps 0`, `nfrees 0`).
This was checked by loading the committed file:

```
arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT -> dependency_dimension: yes | sha: f9e95c242beb
arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT   -> dependency_dimension: yes | sha: 43e574f70165
rows total: 258
first 256 rows byte-identical to HEAD: OK
all other top-level keys unchanged: OK
new top-level keys: ['xcii565_extension']
```

## 5. Remaining ledger steps (NOT done here — out of this task's write scope)

The two replay rows are the dependency-closed-evidence half of admission. The
remaining steps to a `currently_admissible` demont row, in order, are:

1. **`VERDICT_RECEIPTS` entry** in `tools/evidence_dimensions.py` — add
   `"xcii564-official-eval-demont.csv"` to the hard-coded list (after
   `"xcii16-official-eval-modp.csv"`), and the mirrored list + the
   `csv_ok.len() == 256` assertion in `tests/axis_a_ledger.rs`. (`tools/**` and
   `tests/**` are forbidden writes here.)
2. **Provenance-audit rows** in `research/receipts/xcii22-provenance-audit.json`
   for the two demont tasks, so the replay/audit sets line up again (see §6).
3. **Coverage status flip** in `research/axis-a/coverage.csv`
   (`unsupported → official_accepted` for the two rows), then the
   `tests/axis_a_ledger.rs` counts (`898` rows / `256` accepted) must move.
   (`research/axis-a/coverage.csv` is a forbidden write here.)
4. **Fold**: regenerate `research/axis-a/evidence-dimensions.csv` /
   `evidence-keys.csv` via `tools/evidence_dimensions.py`; the fold consumes
   only `coverage.csv` rows with `status == official_accepted`.
5. Optional follow-ups that the fold surfaces: `artifact-bindings.csv` and
   `expected-statements.csv` rows for the two demont tasks (the XCII.255
   precedent), if the fold is to report `artifact_bound` / `statement_bound`
   as `yes`.

## 6. Honesty disclosure — the XCII.30 guard now disagrees by two rows

`tests/xcii30_identity.rs::replay_evidence_names_the_current_audit_identities`
asserts the replay `rows` set **equals** the `xcii22` audit `tasks` set (exact
equality; audit currently has 256 tasks, none of them demont). Adding the two
demont rows makes the committed replay set 258 vs the audit's 256, so **this
test returns to red until steps 2–3 above add the audit rows and flip coverage.**
This is an expected consequence of the two hard constraints of this task —
"append the rows" and "do not edit `tools/**` or `tests/**` (or the audit)" — and
is recorded here rather than hidden. No other committed behaviour is affected:
`foundational_closure` / `current_artefact_closure` are left **unchanged**, because
they describe the admitted population and the coverage flip is a later step.

## 7. Resources and what was touched

Before the runs: `free -g` = **97 GB available**; 44 GB free disk. One HOL
process at a time. Both runs under `tools/cap.sh` (`12G`; run `--timeout 3600`),
no cap fired, sampled group peak RSS 188 MB (p256) / 187 MB (sm2), far below
12 G. Two runs total (the limit).

Allowed writes only:

```
 M research/receipts/xcii25-dependency-closed-replay.json   (append-only; +154 lines, −0)
?? research/receipts/xcii565-demont-replay.md               (this receipt)
```

Git-ignored scratch under `.bench/` (uncommitted, fresh this task):
`.bench/xcii565/` (generator, task list, manifest, captured block/substituted
modules, timing stamps), `.bench/xcii34/gen/X565_t_00{0,1}.ml` and their
build artefacts, `.bench/xcii34/work/x565demont*`.

Not touched: `TODO.md`, `src/**`, `tools/**`, `tests/**`, `Cargo.*`,
`research/axis-a/coverage.csv`, the benchmark evaluator/problem/setup files,
`.bench/s2n-bignum/**/proofs/**`, `proofs/**`, `gen_x245.py`,
`run_chunk.sh`, and the XCII.22 audit.

`git --no-optional-locks status --short` at the end:

```
 M research/receipts/xcii25-dependency-closed-replay.json
?? research/receipts/xcii565-demont-replay.md
```

No commit was created and no branch was switched; HEAD is `47676fa`.

## Appendix — exact command lines

```sh
cd /mnt/1tb_kingston/Tekmerion

# 0. resources
free -g

# 1. generate the two substituted modules (mechanical substitution, digest-gated)
python3 .bench/xcii565/gen_x565.py

# 2. replay, one task per chunk, 12G / 3600 s, sequential
bash .bench/xcii34/run_chunk.sh x565demontp256 arm 3600 X565_t_000
grep '^X58_' .bench/xcii34/work/x565demontp256.out

bash .bench/xcii34/run_chunk.sh x565demontsm2 arm 3600 X565_t_001
grep '^X58_' .bench/xcii34/work/x565demontsm2.out

# 3. append the two rows + extension (byte-preserving round-trip verified first)
python3 .bench/xcii565/append_rows.py
```
