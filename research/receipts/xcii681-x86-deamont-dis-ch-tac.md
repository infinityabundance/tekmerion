# XCII.681 — close the x86 deamont `DISCH_TAC` residual (T11.109.9)

Branch: `staging`, base commit `1c0d514` (HEAD). No commit, push, tag, or branch switch.
No human proof file was opened or read (decision 0002). The three spent reserve2 targets
were used only as development diagnostics; no coverage, synthesis, or admissibility claim
is made pending official evaluator/admissibility.

## 1. Root cause

The reserve2 statements for `x86.bignum_deamont_p256_alt`,
`x86.bignum_deamont_p384`, and `x86.bignum_deamont_p384_alt` have an unconditional
postcondition:

    bignum_from_memory (z, ...) s = (inverse_mod p (2 EXP bits) * a) MOD p

with no `a < p ==> ...` guard, unlike the stored population2 demont p384 queries which do
carry that guard.

The historical callback path was hard-coded for the guarded shape:

- `mont_reduction_tactic` emitted
  `ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN DISCH_TAC THEN ...` unconditionally.
  `DISCH_TAC` expects an implication goal. On the unguarded statement the goal is an
  equality, so the tactic raises `Failure("DISCH_TAC")` and the kernel transcript leaves
  `===RESIDUAL===` with `ANSWER_EXCEPTION: Failure("DISCH_TAC")`.
- The guarded close `mont_reduction_close` / `mont_shift_cancel_close` also assumes the
  `a < p` premise (`UNDISCH_TAC ...`), so simply removing `DISCH_TAC` is insufficient.

The unconditional statements are classified by `parse_spec` as
`Conclusion::Constructive(ConstructiveShape::MontgomeryReduction { .. })` with an empty
`guard`.

## 2. General production change

All production changes are in `src/tools/emit.rs` (final sha256
`d8eaebc6966aefc52b4feed1e0d23eab30b90a217ca739bee0e052117ccf7431`, 44,355 lines).
No task-id, modulus-literal, variant-index, or register-literal branch was added. The
modulus, factor exponent and operand are substituted from the decoded plan / parsed query.

- `MontReductionPlan::unguarded` (`src/tools/emit.rs:3851`): set in `plan_mont_reduction`
  from `parse_spec(query).ok()` as `spec.guard.is_empty()` defaulting to `false`
  (`src/tools/emit.rs:4589-4594`, field at `:4632`). A parse failure keeps the historical
  guarded path (fail closed).
- `mont_reduction_close_unguarded` (`src/tools/emit.rs:4847-4865`): structurally selects
  the decoded shape: if `plan.x86_cmov > 0` it uses the conditional-select/carry close,
  otherwise the mask/carry close. It fills `@M@` (modulus), `@F@` (factor bits), `@A@`
  (operand), and `@B@`/`@Q@` (the bound/congruence formula) from the plan/query.
- `MONT_UNGUARDED_MASK_TACTIC` (`src/tools/emit.rs:5346-5861`): generic mask/carry close.
  It derives the two final-correction identities from the decoded accumulator equations,
  proves the output bound, and reduces the congruence to the pre-correction value before
  `DECARRY_RULE`/`REAL_INTEGER_TAC`.
- `MONT_UNGUARDED_CONDITIONAL_TACTIC` (`src/tools/emit.rs:5868-6021`): generic
  conditional-select (`cmov`) close, discharging bound and congruence from the decoded
  accumulator equations and selected branch conditions.
- `mont_reduction_close` (`src/tools/emit.rs:4867-4870`): for `plan.unguarded &&
  plan.arch == "x86"` dispatches to `mont_reduction_close_unguarded`; all guarded and
  non-x86 paths are unchanged.
- `mont_reduction_tactic` (`src/tools/emit.rs:6024-6050`): `fin` (`:6033-6037`) keeps
  `DISCH_TAC` unless `plan.unguarded && plan.arch == "x86"`, in which case the final-state
  rewrite is followed directly by `CONV_TAC(LAND_CONV BIGNUM_EXPAND_CONV) THEN
  ASM_REWRITE_TAC[] THEN <unguarded close>`.
- Four existing `MontReductionPlan` test literals in `src/tools/emit.rs` were updated with
  `unguarded: false` (`:42543`, `:42579`, `:42629`, `:42797`).
- No new standalone diagnostic subsystem was added.

## 3. Rebuilt engine and emissions (before/after)

Release build command and verbatim result:

```
tools/mem_guard.sh --cap 6G
mem_guard: available_gb=39 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=13 chosen_gb=6 verdict=allow reason=ok
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii681/sessions.jsonl \
  tools/cap.sh --timeout 900 6G -- cargo build --release --offline
   Compiling tekmerion v0.5.5 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 1m 10s
cap.sh: group=3262712 rc=0 sampled_group_peak_rss_kb=2992328 max_process_vmhwm_kb=2179880 elapsed_s=70.524
```

Final rebuilt binaries:

- `target/release/emit_x86` sha256 `bb3f34854434d7777108233e24c0049d14848919b5c3abc019bd26e32be41e2a`, 6,187,888 bytes
- `target/release/emit` sha256 `3519ed58286443fb63def64bbf0f700cdb180bdfef7ceb7dc26b381ba89d53f5`, 6,094,368 bytes

Emission command shape (one per target, absolute paths; answers written under
`.bench/xcii681/`):

```
target/release/emit_x86 --task <task> --mode answer \
  --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/... \
  --query  /mnt/1tb_kingston/Tekmerion/research/sealed/reserve2/queries/<task>.txt \
  --out    /mnt/1tb_kingston/Tekmerion/.bench/xcii681/<answer>
```

| target | object sha256 | before answer sha256 / bytes | after answer sha256 / bytes |
|---|---|---|---|
| `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT` | `f1893ca2220a6f0c321c7f0a969cd4a6dae5242d18d1d6bab708922536275b8b` | `e523e1890a4cab165232e0e8644cd88d279e6e84b1c57ddfa9011a22f7a0e319` / 2,055 | `45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2` / 7,323 |
| `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | `8c1a5a4c036aa2ecfbc68091249e113312e8cfebec061dedfba9b123c678cccc` | `53f27d15eb1c0cf2539b6f8cbc07730e1884b341e1875be3fb8d740b93eaf53e` / 4,315 | `2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491` / 25,817 |
| `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` | `d3ecfcc9c3b98b8886e76d7ad09dfd2de09a6af86c2a26add2212626b82b6707` | `00a450ff46c7ebe2183bb0eafbd880bc6b2d91b0bf8d4aa0b4305e80e9703545` / 4,319 | `acab67c3b97f72087d6547423c9bf0c0b6e7e48168d685ad4eaf096fd354dcd0` / 25,821 |

After the final one-line x86/ARM predicate tightening, re-emission to
`.bench/xcii681/recheck_*.answer` was byte-identical to the three checked answers
(`p256_recheck_identical`, `p384_recheck_identical`, `p384_alt_recheck_identical`).

## 4. Sealed kernel checks (sequential, absolute paths)

Command shape (all three used this form with the respective task/statement/object/answer
and workdir; each ran under the outer 6G cap with the absolute ledger):

```
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii681/sessions.jsonl \
tools/cap.sh --timeout 900 6G -- tools/sealed_capture.sh \
  --task <task> --arch x86 \
  --statement /mnt/1tb_kingston/Tekmerion/research/sealed/reserve2/queries/<task>.txt \
  --library-dir /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen \
  --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/... \
  --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii681/<answer> \
  --sealed-manifest /mnt/1tb_kingston/Tekmerion/research/sealed/reserve2/harness-manifest.json \
  --exec-ctor X86_MK_CORE_EXEC_RULE --cap 6G --timeout 900 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii681/sealed_<name>
```

All three returned `wrapper_rc=0`, `sealed: CHECKED: kernel rc=0, adjudicator rc=0`.
Verbatim key lines from each `verdict.transcript`:

### p256_alt — `.bench/xcii681/sealed_p256_alt/verdict.transcript` lines 22333-22335

```
===VERDICT=== status=checked theorem=BIGNUM_DEAMONT_P256_ALT_CORRECT conclusion_sha256=68e3e3d2e4976008ba8779b943157b87420b1837eb2fd5e13248a44138e9adcd hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f1893ca2220a6f0c321c7f0a969cd4a6dae5242d18d1d6bab708922536275b8b
===RESIDUAL===
===CLOSED===
```

Wrapper key lines:

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_DEAMONT_P256_ALT_CORRECT conclusion_sha256=68e3e3d2e4976008ba8779b943157b87420b1837eb2fd5e13248a44138e9adcd answer_sha256=45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2 object_sha256=f1893ca2220a6f0c321c7f0a969cd4a6dae5242d18d1d6bab708922536275b8b hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3244726 rc=0 sampled_group_peak_rss_kb=313104 max_process_vmhwm_kb=313104 elapsed_s=57.953
```

### p384 — `.bench/xcii681/sealed_p384/verdict.transcript` lines 22596-22598

```
===VERDICT=== status=checked theorem=BIGNUM_DEAMONT_P384_CORRECT conclusion_sha256=cdb201a841bfa085ff3d47101d54ce4ec61a42a7060e0a93f87b1a98182283da hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=8c1a5a4c036aa2ecfbc68091249e113312e8cfebec061dedfba9b123c678cccc
===RESIDUAL===
===CLOSED===
```

Wrapper key lines:

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_DEAMONT_P384_CORRECT conclusion_sha256=cdb201a841bfa085ff3d47101d54ce4ec61a42a7060e0a93f87b1a98182283da answer_sha256=2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491 object_sha256=8c1a5a4c036aa2ecfbc68091249e113312e8cfebec061dedfba9b123c678cccc hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3236861 rc=0 sampled_group_peak_rss_kb=39732 max_process_vmhwm_kb=6292 elapsed_s=64.763
```

### p384_alt — `.bench/xcii681/sealed_p384_alt/verdict.transcript` lines 22620-22622

```
===VERDICT=== status=checked theorem=BIGNUM_DEAMONT_P384_ALT_CORRECT conclusion_sha256=5e3c34696a5e0b6ee1e726b2483907f8b6f2f26b6ca7772859cd42b320c9c0dc hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=d3ecfcc9c3b98b8886e76d7ad09dfd2de09a6af86c2a26add2212626b82b6707
===RESIDUAL===
===CLOSED===
```

Wrapper key lines:

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_DEAMONT_P384_ALT_CORRECT conclusion_sha256=5e3c34696a5e0b6ee1e726b2483907f8b6f2f26b6ca7772859cd42b320c9c0dc answer_sha256=acab67c3b97f72087d6547423c9bf0c0b6e7e48168d685ad4eaf096fd354dcd0 object_sha256=d3ecfcc9c3b98b8886e76d7ad09dfd2de09a6af86c2a26add2212626b82b6707 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_demont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3240645 rc=0 sampled_group_peak_rss_kb=39840 max_process_vmhwm_kb=6320 elapsed_s=66.203
```

All three targets: `status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`,
`object_sha256` equal to the target object; residual section is empty and immediately
followed by `===CLOSED===`.

## 5. Preservation of prior guarded emissions

Re-emitted with the rebuilt release engine to `.bench/xcii681/check_*.answer` and compared
byte-for-byte:

- Original x86 `bignum_madd`: `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, 169,177 bytes; `cmp` against `.bench/xcii672/baseline/madd.answer` -> `madd_cmp_ok`.
- Original x86 `bignum_cmadd`: `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`, 249,701 bytes; `cmp` against `.bench/xcii672/baseline/cmadd.answer` -> `cmadd_cmp_ok`.
- Stored x86 `bignum_demont_p384` (guarded population2 query): `b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12`, 4,314 bytes; byte-identical (`p384_cmp_ok`).
- Stored x86 `bignum_demont_p384_alt`: `c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488`, 4,318 bytes; byte-identical (`p384_alt_cmp_ok`).
- Stored x86 `bignum_demont_p256_alt`: `bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7`, 2,054 bytes.

The 30-emission baseline regression (scratch copy `.bench/xcii681/nonreg.py` with output
redirected to `.bench/xcii681/nonreg`; historical script/dir untouched) reported:

```
name rc sha bytes MATCH
... (30 rows, every row MATCH)
total=30 diff=0
cap.sh: group=3265699 rc=0 sampled_group_peak_rss_kb=163888 max_process_vmhwm_kb=129928 elapsed_s=1.609
```

## 6. Focused tests and clippy (final source)

Resource guard reported `mem_guard: available_gb=39 full_avg10=0.00 class=custom
class_cap_gb=12 recommended_gb=13 chosen_gb=12 verdict=allow reason=ok` before the test
runs.

A first `cargo test --offline --test tools_emit` attempt under the 6G cap fired in the
Rust/LLVM compile phase (recorded as a result, not silently retried):

```
rustc-LLVM ERROR: out of memory
Allocation failed
error: could not compile `tekmerion` (lib)
cap.sh: group=3248570 rc=101 sampled_group_peak_rss_kb=4400512 max_process_vmhwm_kb=4390752 elapsed_s=105.847
```

Per AGENTS.md §7a's documented test example cap (`tools/cap.sh 12G -- cargo test
--offline`), the test/clippy runs were then made under 12G after `mem_guard.sh --cap 12G`
reported allow. Final-source results:

- `cargo test --offline --test tools_emit`:
  `test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.60s`
  (`cap.sh: group=3265771 rc=0 sampled_group_peak_rss_kb=6890432 max_process_vmhwm_kb=5474684 elapsed_s=81.211`)
- `cargo test --offline --test tools_arith_derive`:
  `test result: ok. 184 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.27s`
  (`cap.sh: group=3269259 rc=0 sampled_group_peak_rss_kb=452188 max_process_vmhwm_kb=424552 elapsed_s=4.840`)
- `cargo test --offline --lib tools::emit`:
  `test result: ok. 260 passed; 0 failed; 0 ignored; 0 measured; 787 filtered out; finished in 0.33s`
  (`cap.sh: group=3269884 rc=0 sampled_group_peak_rss_kb=4360072 max_process_vmhwm_kb=4756148 elapsed_s=72.060`)
- `cargo clippy --offline --all-targets -- -D warnings`:
  `Checking tekmerion v0.5.5 (/mnt/1tb_kingston/Tekmerion)`
  `Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.37s`
  (`cap.sh: group=3271774 rc=0 sampled_group_peak_rss_kb=2153576 max_process_vmhwm_kb=995852 elapsed_s=3.457`)

No warnings/errors were emitted.

## 7. Resources and ledger

Initial checks before phases:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          87          25           0          13          37
Swap:            125         123           1
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  139G  90% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=37 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=12 chosen_gb=6 verdict=allow reason=ok
```

Final checks:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          85          37           0           3          39
Swap:            125         125           0
$ df -h /mnt/1tb_kingston
/dev/nvme0n1p1  1.3T  1.2T  130G  90% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=39 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=13 chosen_gb=6 verdict=allow reason=ok
```

No two HOL sessions ran concurrently. Every capped command used the absolute ledger
`/mnt/1tb_kingston/Tekmerion/.bench/xcii681/sessions.jsonl`; the ledger has 289 records
including the recorded 6G test-compile cap fire. The deterministic footer is appended
below by `tools/session_budget.py`.

## 8. Stale construction records / orchestrator refresh (not edited)

No ledger cells were hand-edited. The source change makes these existing records stale:

- `research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json`
  and `...x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json`
  record `src/tools/emit.rs` sha256 `a6a3de87617ce92a760ad4f45d1ff824563266e7a85186e72bc992bc0c8b83f2`
  (now `d8eaebc6966aefc52b4feed1e0d23eab30b90a217ca739bee0e052117ccf7431`) and stale line
  references in `hand_choices`:
  - `decode_mont_shift_cancel`: recorded `4430-4606`, currently `4435-4510`
  - `mont_shift_cancel_lemmas`: recorded `4627-4677`, currently `4642-4686`
  - `mont_reduction_simulation`: recorded `4679-4699` / `4683-4699`, currently `4692-4729`
  - `mont_shift_cancel_close`: recorded `4812-4830`, currently `4825-4839`
  - `mont_reduction_close`: recorded `4832-4858`, currently `4867-4916`
  - `mont_reduction_tactic`: recorded `5303-5311`, currently `6024-6050` (new unguarded
    dispatch closes at `:4847-4870`, templates at `:5346-5861` and `:5868-6021`)
- `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`
  line reference `src/tools/emit.rs:39509-39522` shifted to `src/tools/emit.rs:40239-40252`.
- `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json`
  line references `src/tools/emit.rs:28161-28163` and `:39491-39497` shifted to
  `:28886-28888` and `:40221-40227`.
- The live release binary digests differ from the frozen engine snapshots recorded in
  `research/sealed/frozen.json` and `research/sealed/reserve2/frozen.json` (those files were
  not edited): rebuilt `target/release/emit_x86` is `bb3f34854434d7777108233e24c0049d14848919b5c3abc019bd26e32be41e2a`
  (6,187,888 bytes), rebuilt `target/release/emit` is
  `3519ed58286443fb63def64bbf0f700cdb180bdfef7ceb7dc26b381ba89d53f5` (6,094,368 bytes).

## 9. Changed files

Tracked:

- `src/tools/emit.rs` (modified; only production source changed)
- `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` (this receipt, new)

Scratch/untracked under ignored `.bench/xcii681/` only (answers, logs, workdirs, ledger).
No `TODO.md`, `README.md`, `CHANGELOG.md`, historical receipt, `research/sealed/**`,
`research/axis-a/**` ledger cell, historical experiment dir, or human proof file was edited.

## 10. Honesty and limits

- The three reserve2 targets are spent reserve targets used here as development
  diagnostics. Their kernel verdicts are recorded exactly as returned; no official
  evaluator or admissibility claim is made here.
- No human proof file was read; diagnosis used only the failure transcripts, decoded
  objects/instruction semantics, public query statements, and emitted answers.
- The p384/p384_alt mask close is generic over the decoded carry chain and substituted
  modulus/factor/operand; the p256_alt conditional close is selected structurally by the
  decoded `cmov` count. No task id, modulus literal, variant index, or register literal is
  special-cased.
- The 6G test-compile cap fire is reported as a capped result; the subsequent 12G test and
  clippy runs are reported with their exact outputs.
- Construction-record line references and source/binary hashes listed in §8 remain stale in
  the repository records pending the orchestrator's sanctioned refresh.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=289 elapsed_s=8314.879 max_session_s=184.161 nonzero_rc=96
<!-- END TEKMERION_HARNESS_SESSIONS -->
