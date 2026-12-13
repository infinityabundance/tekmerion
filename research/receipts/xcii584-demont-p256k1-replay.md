# XCII.584 — dependency-closed replay of the ARM `demont_p256k1` answer

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `f44c8df` (checked out; the orchestrator commits)
- **Deliverable:** produce a dependency-closed `PASS` row for the ARM Montgomery
  answer `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT`, which the
  unmodified official evaluator returned `OK` (XCII.584), following the XCII.565
  replay procedure (itself from XCII.255).
- **Result in one line:** the answer replays **`PASS 1,2,3`** in the genuine
  stamped session with `NHYPS 0`, `NFREES 0`, registry `3` / axioms `3`; one row
  is appended to `research/receipts/xcii25-dependency-closed-replay.json`
  (260 → 261, purely additive) plus one `xcii584_extension` block.

The machine-readable replay ledger is the shared
`research/receipts/xcii25-dependency-closed-replay.json` (the naming the XCII.569
receipt uses); no separate replay JSON is written.

## 1. Inputs — the exact adjudicated bytes

The answer is the exact bytes the XCII.583 capture and the XCII.584 evaluator
adjudicated. The generator re-asserts the digest and byte length before any
substitution; the digest was confirmed from the file, not hand-typed:

```
$ sha256sum .bench/xcii583/capture-arm-p256k1/answer.fed
9f9847e879f218e77ce03e8e6413a3953a3efd8bc2683e4007491bfd0fbc0f68  .bench/xcii583/capture-arm-p256k1/answer.fed
$ wc -c .bench/xcii583/capture-arm-p256k1/answer.fed
8374
```

## 2. The generator — mechanical substitution only

`.bench/xcii584/gen_x584.py` is a copy-adaptation of the XCII.569 generator
`gen_x569.py` (itself from `gen_x565.py`/`gen_x245.py`). It writes one module into
the shared, unmodified XCII.34 harness `gen/` directory and never loads the
benchmark's cheated `ml_files` corpus.

For the task the generator:

1. reads the adjudicated answer bytes from the `.fed` file and refuses unless
   `sha256 == 9f9847e8…` **and** length == 8374;
2. refuses if the answer mentions `ml_files` or calls `CHEAT_TAC`;
3. reads the upstream proof module **only** to (a) copy the pre-`_CORRECT`
   prefix (the ELF byte definition and the `*_EXEC` rule; the `needs` directive
   and the modulus `new_definition` are stripped and supplied by the shared
   `X25` prelude/defs, exactly as `gen_x569.py` does) and (b) locate the
   `_CORRECT` proof block and keep its statement *verbatim, including the
   surrounding backticks*;
4. proves the located statement with the adjudicated answer inserted **verbatim**
   as the binding `x584_tac`, which is then handed to `prove` — the answer is
   never augmented with any content from the proof file.

The insertion is therefore a pure text substitution:
`let x584_tac = <adjudicated answer>;; ... prove (<statement>, x584_tac)`. The
located statement is cross-checked to equal the benchmark `problems.json` query
modulo whitespace/backticks (`statement_equals_problems_json: true`), so the
replayed theorem is exactly the benchmark statement.

### 2.1 Structure note — `Selection.size_expr`

Binding the answer to its own `let x584_tac` (rather than inlining it beside the
675-byte statement as `prove (stmt, <answer>)`) is required by this answer's size:
OCaml 5.4's post-parse `Selection.size_expr` guard fires on the inlined form for
the 8374-byte answer, while the same bytes compile when bound to a `let` and passed
to `prove` — which is exactly the sealed capture driver's structure (the tactic is
an argument). The answer text is byte-for-byte identical in both forms; only the
syntactic placement differs. This was isolated empirically (the inline form fails;
the `let`-bound form compiles in `~1 s`).

Generator run (verbatim):

```
$ python3 .bench/xcii584/gen_x584.py
[X584_t_000] arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT
  block lines 73..132  answer 9f9847e879f2… (8374 B)
  stripped prefix: ['needs "arm/proofs/base.ml";;', 'let p_256k1 = new_definition `p_256k1 = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEFFFFFC2F`;;']
generated 1 task modules; moduli=['p_256k1']
```

The substitution inputs are captured for audit at
`.bench/xcii584/X584_t_000.block.txt` (the located block) and
`.bench/xcii584/X584_t_000.substituted.txt` (the generated module). Manifest:
`.bench/xcii584/manifest_x584.json`.

## 3. Command and verbatim output

`free -g` before the work (≥ 3 × 12 G required): **96 GB available**, 42 GB free
disk. One HOL process at a time; the run is one chunk under the harness's own
`tools/cap.sh` (compile/link capped at `12G`; the run capped `--timeout 3600 12G`).
No cap fired.

```
$ bash .bench/xcii34/run_chunk.sh x584demontp256k1 arm 3600 X584_t_000
=== COMPILE X584_t_000 11:47:26 ===
=== COMPILE MAIN 11:47:27 ===
=== LINK 11:47:27 ===
=== RUN x584demontp256k1 11:47:27 timeout=3600s ===
=== DONE x584demontp256k1 rc=0 11:47:58 ===
```

`.bench/xcii34/work/x584demontp256k1.out` (decisive lines; the file is otherwise
dominated by prelude `Searching`/`solved` chatter):

```
X58_TASK_START arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 1797162477.661199
X58_TASK arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT PASS 1,2,3
X58_NHYPS arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 0
X58_NFREES arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 0
X58_REGISTRY arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 3
X58_AXIOMS arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 3
X58_TASK_END arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 1797162478.377584
```

Task-local wall `1797162478.377584 − 1797162477.661199 = 0.716385 s`; chunk wall
~32 s (compile + link + run). Cap line:
`cap.sh: group=3715595 rc=0 sampled_group_peak_rss_kb=177184 max_process_vmhwm_kb=177184`.
Acceptance (`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`) is met.

## 4. Row added to the replay registry

`research/receipts/xcii25-dependency-closed-replay.json` grows **260 → 261**. The
file round-trips byte-for-byte under `json.dumps(obj, indent=1) + "\n"`, so the
append is purely additive; every pre-existing row and top-level key is verified
unchanged before writing.

```console
before_sha256 b592a54c5af1150855c933ca2a37bcf8fe7ba1be2c26ca76eb605594fd040f6f
after_sha256 fd28ace4e777bb337614c9fb4bf3ba3999b2ca0dbe1417e288621e7d3c6ead7b
rows 260 -> 261
new_top_level_key xcii584_extension
existing_rows_byte_identical True
```

The appended row:

```json
{
 "task": "arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT",
 "arch": "arm",
 "status": "PASS",
 "axiom_mask_ids": [1, 2, 3],
 "axiom_mask_standard": true,
 "extra_axiom_ids": [],
 "nhyps": 0,
 "nfrees": 0,
 "session_registry_size": 3,
 "session_axioms_count": 3,
 "wall_s_task_local": 0.716385,
 "estimate_xcii21_prove_s": null,
 "chunk": "x584demontp256k1",
 "defining_upstream_file": ".bench/s2n-bignum/arm/proofs/bignum_demont_p256k1.ml",
 "benchmark_template": "ml_files/arm/bignum_demont_p256k1.ml",
 "answer_sha256": "9f9847e879f218e77ce03e8e6413a3953a3efd8bc2683e4007491bfd0fbc0f68",
 "identity": "re-run-current",
 "rerun": true,
 "rerun_receipt": "research/receipts/xcii584-demont-p256k1-replay.md",
 "construction": "generated:research/receipts/xcii583-benchmark-folds.md"
}
```

An `xcii584_extension` block records the receipt, head `f44c8df`, the one task
(`closed: 1`, `passes: 1`), the answer source, session control (`registry 3`,
`axioms 3`, injected-axiom mask `[4]`), the method (including the `let`-bound
structure note), the mask set `[[1,2,3]]`, the chunk cap line, and the row.

## 5. `dependency_dimension()` now says yes

The canonical fold (XCII.584 integration) reports
`dependency_closed: yes=261 no=0 unknown=0`, so
`dependency_dimension()` returns `yes` for this task (`status PASS`, mask
`[1,2,3]`, `nhyps 0`, `nfrees 0`).

## 6. Resources and what was touched

Before the run: `free -g` = **96 GB available**; 42 GB free disk. One HOL process
at a time. The run was one chunk under `tools/cap.sh` (`12G`; run `--timeout 3600`),
no cap fired, sampled group peak RSS 177 MB, far below 12 G.

Allowed writes:

```
 M research/receipts/xcii25-dependency-closed-replay.json   (append-only; +1 row, +1 extension)
?? research/receipts/xcii584-demont-p256k1-replay.md        (this receipt)
```

Git-ignored scratch under `.bench/` (uncommitted, fresh this task):
`.bench/xcii584/` (generator, task list, manifest, captured block/substituted
module, append script), `.bench/xcii34/gen/X584_t_000.ml` and its build artefacts,
`.bench/xcii34/work/x584demontp256k1*`.

Not touched: `TODO.md`, `src/**`, `tools/**`, `tests/**`, `Cargo.*`,
`research/axis-a/coverage.csv`, the benchmark evaluator/problem/setup files,
`.bench/s2n-bignum/**/proofs/**`, `proofs/**`, `gen_x569.py`, `run_chunk.sh`.

## Appendix — exact command lines

```sh
cd /mnt/1tb_kingston/Tekmerion

# 0. resources
free -g

# 1. generate the substituted module (mechanical substitution, digest-gated)
python3 .bench/xcii584/gen_x584.py

# 2. replay, one task in one chunk, 12G / 3600 s
bash .bench/xcii34/run_chunk.sh x584demontp256k1 arm 3600 X584_t_000
grep '^X58_' .bench/xcii34/work/x584demontp256k1.out

# 3. append the row + extension (byte-preserving round-trip verified first)
python3 .bench/xcii584/append_row.py
```
