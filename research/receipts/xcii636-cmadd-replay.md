# XCII.636 — dependency-closed replay of the x86 `cmadd` answer

- **Date:** 2026-12-15
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `3282346` (checked out; the orchestrator commits)
- **Deliverable:** produce a dependency-closed `PASS` row for the x86 `cmadd`
  answer `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT`, which the unmodified official
  evaluator returned `OK` (XCII.635/XCII.636), following the XCII.584 replay
  procedure.
- **Result in one line:** the answer replays **`PASS 1,2,3`** in the genuine
  stamped session with `NHYPS 0`, `NFREES 0`, registry `3` / axioms `3`; one row
  is appended to `research/receipts/xcii25-dependency-closed-replay.json`
  (272 → 273, purely additive) plus one `xcii636_extension` block.

The machine-readable replay ledger is the shared
`research/receipts/xcii25-dependency-closed-replay.json`.

## 1. Inputs — the exact adjudicated bytes

The answer is the exact bytes the XCII.635 capture and the XCII.635 evaluator
adjudicated. The generator re-asserts the digest and byte length before any
substitution; the digest was confirmed from the file, not hand-typed:

```console
$ sha256sum .bench/xcii636/answer.fed
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii636/answer.fed
$ wc -c .bench/xcii636/answer.fed
249701 .bench/xcii636/answer.fed
```

`.`bench/xcii636/answer.fed` is a byte-identical copy of
`.bench/xcii635/emitted_final.answer` and `.bench/xcii635/sealed_emitted3/answer.fed`.

## 2. The generator — mechanical substitution only

`.bench/xcii636/gen_x636.py` is a copy-adaptation of the XCII.584 generator
`gen_x584.py`. It writes one module into the scratch library
`.bench/xcii636/gen/` (symlinks to the approved `x25_prelude_x86` and `x25_defs`)
and never loads the benchmark's cheated `ml_files` corpus.

For the task the generator:

1. reads the adjudicated answer bytes from `.bench/xcii636/answer.fed` and
   refuses unless `sha256 == 316f7887…` **and** length == 249701;
2. refuses if the answer mentions `ml_files` or calls `CHEAT_TAC`;
3. reads the upstream proof module **only** to (a) copy the pre-`_CORRECT`
   prefix (the ELF byte definition, trimmed definition and `*_EXEC` rule; the
   `needs` directive is stripped and supplied by the shared `X25` prelude) and
   (b) locate the `_CORRECT` proof block and keep its statement *verbatim,
   including the surrounding backticks*;
4. proves the located statement with the adjudicated answer inserted **verbatim**
   as the binding `x636_tac`, which is then handed to `prove` — the answer is
   never augmented with any content from the proof file.

The insertion is therefore a pure text substitution:
`let x636_tac = <adjudicated answer>;; ... prove (<statement>, x636_tac)`. The
located statement is cross-checked to equal the benchmark `problems.json` query
modulo whitespace/backticks (`statement_equals_problems_json: true`), so the
replayed theorem is exactly the benchmark statement.

Generator run (verbatim):

```
$ python3 .bench/xcii636/gen_x636.py
[X636_t_000] x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
  block lines 73..490  answer 316f7887307e… (249701 B)
  stripped prefix: ['needs "x86/proofs/base.ml";;']
generated 1 task modules; moduli=[]
```

The substitution inputs are captured for audit at
`.bench/xcii636/X636_t_000.block.txt` (the located block) and
`.bench/xcii636/X636_t_000.substituted.txt` (the generated module). Manifest:
`.bench/xcii636/manifest_x636.json`.

## 3. Command and verbatim output

`free -g` before the work (≥ 3 × 12 G required): **85 GB available** RAM, 64 GB
free disk. One HOL process; each compile/link/run is wrapped by `tools/cap.sh`
(12 G; the run is `--timeout 3600 12G --`). No cap fired.

```
$ bash .bench/xcii636/run_chunk.sh x636cmadd x86 3600 X636_t_000
=== COMPILE X636_t_000 09:45:36 ===
=== COMPILE MAIN 09:45:49 ===
=== LINK 09:45:49 ===
=== RUN x636cmadd 09:45:49 timeout=3600s ===
=== DONE x636cmadd rc=0 09:47:38 ===
```

`.bench/xcii636/work/x636cmadd.out` (decisive lines; the file is otherwise
dominated by prelude `Searching`/`solved` chatter):

```
X58_TASK_START x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 1797328003.861812
X58_TASK x86.bignum_cmadd.BIGNUM_CMADD_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 0
X58_NFREES x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 0
X58_REGISTRY x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 3
X58_AXIOMS x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 3
X58_TASK_END x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 1797328058.055544
```

Task-local wall `1797328058.055544 − 1797328003.861812 = 54.193732 s`. Verbatim
`cap.sh:` lines:

```
# compile module (x636cmadd.compile.log)
cap.sh: group=3038568 rc=0 sampled_group_peak_rss_kb=480396 max_process_vmhwm_kb=480396
# compile main (x636cmadd.compile.log)
cap.sh: group=3038894 rc=0 sampled_group_peak_rss_kb=32536 max_process_vmhwm_kb=13672
# link (x636cmadd.compile.log)
cap.sh: group=3038929 rc=0 sampled_group_peak_rss_kb=29908 max_process_vmhwm_kb=23476
# run (x636cmadd.err)
cap.sh: group=3039007 rc=0 sampled_group_peak_rss_kb=363480 max_process_vmhwm_kb=363480
```

Acceptance (`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`) is met.

## 4. Row added to the replay registry

`research/receipts/xcii25-dependency-closed-replay.json` grows **272 → 273**.
The file round-trips byte-for-byte under `json.dumps(obj, indent=1) + "\n"`, so
the append is purely additive; every pre-existing row and top-level key is
verified unchanged before writing.

```console
before_sha256 f10f6514bed865a6779d72c2168336f16b14e1f7e4fe39fd7a6d0e63388d6ad1
after_sha256 b69848092adc68b74036ea0a7d8cfa36f902a72490a9694d4b80c5e6e69384c8
rows 272 -> 273
new_top_level_key xcii636_extension
wall_s_task_local 54.193732
cap_line cap.sh: group=3039007 rc=0 sampled_group_peak_rss_kb=363480 max_process_vmhwm_kb=363480
existing_rows_byte_identical True
```

The appended row has `task = x86.bignum_cmadd.BIGNUM_CMADD_CORRECT`,
`status = PASS`, `axiom_mask_ids = [1,2,3]`, `nhyps = 0`, `nfrees = 0`,
`wall_s_task_local = 54.193732`, `answer_sha256 = 316f7887…`,
`rerun_receipt = research/receipts/xcii636-cmadd-replay.md`, and
`construction = generated:research/receipts/xcii635-cmadd-emitter.md`. An
`xcii636_extension` block records the receipt, HEAD `3282346`, the one task
(`closed: 1`, `passes: 1`), the answer source, session control (`registry 3`,
`axioms 3`, injected-axiom mask `[4]`), the method, the mask set `[[1,2,3]]`,
the chunk cap line, and the row.

## 5. `dependency_dimension()` now says yes

The canonical fold (`research/receipts/xcii636-cmadd-coverage.md`) reports
`dependency_closed: yes=273 no=0 unknown=0`, so `dependency_dimension()` returns
`yes` for this task (`status PASS`, mask `[1,2,3]`, `nhyps 0`, `nfrees 0`).
