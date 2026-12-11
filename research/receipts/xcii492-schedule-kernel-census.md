# XCII.492 (T11.89.5) — kernel census of the schedule-reordering answer digests

**Task.** Kernel-check the schedule-reordering variants. The 50 emitted answers
collapse into five distinct answer digests; four representatives (`002`, `000`,
`035`, `041`) were run through the sealed capture, one process at a time, to
decide whether the never-checked `2e636a1e…` group closes and to record the exact
tactic for the three known-failing groups.

**Result in one line.** **None of the four representatives closes.** `002` — the
representative of the 14-member `2e636a1e…` group — fails with
`===TACTIC EXCEPTION=== Failure("hd")`; because it does not close, the other 13
members of that group were **not** run (per the brief), and the identical answer
digest makes them the same proof text, so the residual is representative and not
hidden. `000`, `035`, `041` reproduce the already-recorded residuals. All four are
refused at strict admission by `TacticException`. The 27 `ac6c4c0e…` variants are
not re-run: their answer is byte-identical to the already-checked baseline.

---

## 1. Environment and resources

- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging` (checked out;
  no branch created or switched; nothing committed, pushed, or tagged).
- **Kernel:** `.bench/hol-light-stamp3`; adjudicator `target/debug/adjudicate`
  sha256 `ee2ed560e77a17002cecd61e1c275913fd9ff0cadcfcdd68cfe76cdd11235d83`.
- **Cap:** `tools/cap.sh --timeout 2400 3G -- …` per run (one sealed process at a
  time; no parallel proof). Internal `--cap 3G --timeout 2400`. No cap fired and no
  run printed `Cannot allocate` or an out-of-memory line.
- **Memory gate:** 9 GiB (`3 × 3 G`). `free -g` before the batch (verbatim):

```
               total        used        free      shared  buff/cache   available
Mem:             125          39          77           0          10          86
Swap:            125          67          57
```

  `free -g` after the batch (verbatim):

```
               total        used        free      shared  buff/cache   available
Mem:             125          39          76           0          10          86
Swap:            125          67          57
```

  `free -g` was printed immediately before each run as well; availability never
  fell below the two retained snapshots above (≥ 86 GiB available), far above the
  9 GiB gate. The two snapshots above are the batch-boundary values retained
  verbatim.
- **Disk:** `/dev/nvme1n1p1  1.3T  1.2T   81G  94% /mnt/1tb_kingston` (81 G ≥ 3 G).
- **Answer source:** `.bench/xcii483/answer/` (present, 50 files). Every one is
  byte-identical to the corresponding `.bench/xcii464/answer/` file
  (`compared=50 differ=0`).
- `.bench/` is git-ignored.

---

## 2. The five answer-digest groups

Grouping command (verbatim):

```
for f in .bench/xcii483/answer/schedule_reordering_*.generated.answer; do
  b=$(basename "$f" .generated.answer); idx=${b##*_};
  sha=$(sha256sum "$f" | cut -d' ' -f1); echo "$sha $idx";
done | sort | awk '{if($1!=p){if(p!="")printf "\n"; printf "%s :",$1; p=$1} printf " %s",$2} END{printf "\n"}'
```

Output (verbatim):

```
05524833c1cda8098912523df60e5248e7626c395fa72fc72e0c2f73472f5058 : 035 036 037 038 039 040
2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62 : 002 017 018 019 020 021 026 027 029 030 031 032 033 034
41effe8f610fb49ba00ddf78894b15a448cb019295fad03e98c7783cd2e816ae : 000 016
6b7efd07dfc1dd3b8efe58a0a66d0f0a2f76fa2af2f8fcb03635b909cd5cc58e : 041
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 : 001 003 004 005 006 007 008 009 010 011 012 013 014 015 022 023 024 025 028 042 043 044 045 046 047 048 049
```

| group | answer sha256 | count | member indices | status before this task |
| --- | --- | --- | --- | --- |
| A | `ac6c4c0ed89f…` | 27 | 001, 003–015, 022–025, 028, 042–049 | previously emitting; byte-identical to checked baseline |
| B | `2e636a1e8eb4…` | 14 | 002, 017–021, 026, 027, 029–034 | previously emitting; never kernel-checked |
| C | `41effe8f610f…` | 2 | 000, 016 | newly emitting; known `Failure("hd")` |
| D | `05524833c1cd…` | 6 | 035–040 | newly emitting; known residuals |
| E | `6b7efd07dfc1…` | 1 | 041 | newly emitting; known residuals |

Count check: groups A + B = 27 + 14 = 41 previously emitting; groups C + D + E =
2 + 6 + 1 = 9 newly emitting; total 50. Answer bytes by group: A 169 177, B
148 434, C 168 731, D 147 988, E 168 586 (the `wc -c` of the fed answers below is
consistent with these).

---

## 3. Exact commands (verbatim)

Each representative used a fresh workdir under `.bench/xcii492/` and the §10.4
shape of `research/receipts/xcii474-kernel-variant-checks.md`. The four commands
differ only in `NNN`:

```
# 002
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 --statement .bench/xcii464/query/schedule_reordering_002.query --library-dir .bench/xcii34/gen --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_002.o --answer .bench/xcii483/answer/schedule_reordering_002.generated.answer --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii492/sealed_002

# 000
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 --statement .bench/xcii464/query/schedule_reordering_000.query --library-dir .bench/xcii34/gen --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_000.o --answer .bench/xcii483/answer/schedule_reordering_000.generated.answer --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii492/sealed_000

# 035
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 --statement .bench/xcii464/query/schedule_reordering_035.query --library-dir .bench/xcii34/gen --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_035.o --answer .bench/xcii483/answer/schedule_reordering_035.generated.answer --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii492/sealed_035

# 041
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 --statement .bench/xcii464/query/schedule_reordering_041.query --library-dir .bench/xcii34/gen --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_041.o --answer .bench/xcii483/answer/schedule_reordering_041.generated.answer --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii492/sealed_041
```

Full stdout+stderr for each is retained at `.bench/xcii492/logs/sealed_NNN.log`;
sealed workdirs (with `verdict.transcript`, `manifest.txt`, `answer.fed`) are at
`.bench/xcii492/sealed_NNN/`. Every run's statement digest was
`2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18`, the frozen
`BIGNUM_MADD_CORRECT` statement; every run's `expected_statement_sha256` was
`00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` and
`expected_object_sha256` was
`2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80` (the original
object), so the object identity differs for every run; had any transcript closed,
strict admission would have refused it by `ObjectMismatch`.

---

## 4. Verdict table (representatives)

`hyp` / `frees` / `axiom_mask` are blank because **no `===VERDICT===
status=checked` line was printed for any representative** — no checked verdict
was minted. `peak` is the inner kernel `cap.sh` sampled group peak
(`sampled_group_peak_rss_kb`). The strict-admission class is the adjudicator's
`Rejection:` line.

| idx | group | answer sha256 | object sha256 | answer B | kernel | peak KB | strict admission |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 002 | B `2e636a1e` | `2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` | `03d7916e91f2673bf162d2b470e85212b569a6cb16bd725dc541b62f4112b416` | 148434 | **NOT CLOSED** `Failure("hd")` | 483968 | `TacticException` |
| 000 | C `41effe8f` | `41effe8f610fb49ba00ddf78894b15a448cb019295fad03e98c7783cd2e816ae` | `dd0d3ee3b7ca7d2a2512d083518098a2d71834f6bab2ce20bb8360b3126cde2f` | 168731 | **NOT CLOSED** `EXIT_CONSERVATION_UNCLOSED` + `Failure("hd")` | 474856 | `TacticException` |
| 035 | D `05524833` | `05524833c1cda8098912523df60e5248e7626c395fa72fc72e0c2f73472f5058` | `81c88d2cc3e7650399ecb43300150b09f99aa05512d61a015af21dcf24135603` | 147988 | **NOT CLOSED** `Failure("hd")` | 441384 | `TacticException` |
| 041 | E `6b7efd07` | `6b7efd07dfc1dd3b8efe58a0a66d0f0a2f76fa2af2f8fcb03635b909cd5cc58e` | `0bd096fa8c01cfdce9798b04b9ef73a241a380f8cb6f37f998a7397464580735` | 168586 | **NOT CLOSED** `Failure("tryfind")`, `EXIT_CONSERVATION_UNCLOSED`, `Failure("dest_eq")` | 453744 | `TacticException` |

No representative printed `===CLOSED===` or `===VERDICT=== status=checked`
(checked by `grep -lE '===CLOSED===|status=checked' .bench/xcii492/logs/*.log`,
which returned `NONE`). `hyp`, `frees`, `axiom_mask` therefore do not exist for
these runs.

### 4.1 Verbatim key lines per representative

From `.bench/xcii492/logs/sealed_NNN.log` (identical to `verdict.transcript`).

```
--- 002 ---
===TACTIC EXCEPTION===
Failure("hd")
cap.sh: group=3759416 rc=0 sampled_group_peak_rss_kb=483968 max_process_vmhwm_kb=483968
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3759003 rc=5 sampled_group_peak_rss_kb=39776 max_process_vmhwm_kb=6232
--- 000 ---
EXIT_CONSERVATION_UNCLOSED: post-store conservation
===TACTIC EXCEPTION===
Failure("hd")
cap.sh: group=3766303 rc=0 sampled_group_peak_rss_kb=474856 max_process_vmhwm_kb=474856
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3765862 rc=5 sampled_group_peak_rss_kb=39636 max_process_vmhwm_kb=8228
--- 035 ---
===TACTIC EXCEPTION===
Failure("hd")
cap.sh: group=3773335 rc=0 sampled_group_peak_rss_kb=441384 max_process_vmhwm_kb=441384
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3772935 rc=5 sampled_group_peak_rss_kb=39448 max_process_vmhwm_kb=6240
--- 041 ---
Failed after (user) CPU time of 5.50000000032e-05: Failure("tryfind")
EXIT_CONSERVATION_UNCLOSED: post-store conservation
===TACTIC EXCEPTION===
Failure("dest_eq")
cap.sh: group=3780124 rc=0 sampled_group_peak_rss_kb=453744 max_process_vmhwm_kb=453744
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3779679 rc=5 sampled_group_peak_rss_kb=39788 max_process_vmhwm_kb=8284
```

The `000`, `035`, `041` residuals match `research/receipts/xcii483-schedule-independent-close.md`
§5 exactly. `002` is a new, never-before-checked result: it fails with
`Failure("hd")` **without** the `EXIT_CONSERVATION_UNCLOSED` guard line that `000`
prints, i.e. its distinct proof text `2e636a1e…` aborts earlier than class A.

---

## 5. Group-expansion decision (group B, `2e636a1e…`)

**`002` does not close.** Per the brief, the other 13 members of group B were
**not run**: `017, 018, 019, 020, 021, 026, 027, 029, 030, 031, 032, 033, 034`.

The exact residual for the group is the one the kernel printed for `002`:

```
===TACTIC EXCEPTION===
Failure("hd")
```

The identity argument that this residual is representative and not hidden: all 14
members share the **same answer digest**
`2e636a1e8eb43355a1c49f0e5cb3638cc3ec21dfb6c1bf67dc0ff6b827d0ef62` (verified by
sha256 of all 50 answer files, §2), which is the same **proof text** (148 434 B).
The kernel consumes that text; the exact tactic that aborts is a property of the
text plus the goal. The `Failure("hd")` printed for `002` is therefore the
representative failure of the shared text, not a hidden per-variant difference.
This does **not** claim the 13 close; it claims the same text fails the same way,
and it is reported as a residual, not as a checked verdict. (The 13 differ in
object bytes only; a per-object re-run was not performed because the brief stops
the group when `002` fails.)

**Conclusion for group B:** 0 closed, 1 checked (002), 13 not run; the residual is
`Failure("hd")` — a smaller residual than the `EXIT_CONSERVATION_UNCLOSED` class A
because the shared `2e636a1e` text aborts before the conservation guard.

---

## 6. Identity argument for the 27 `ac6c4c0e…` variants

The 27 variants `001, 003–015, 022–025, 028, 042–049` were **not run**. Their
answer is byte-identical to the already-checked original `x86.bignum_madd`
answer:

- The 27 answers all hash to
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`.
- The same digest is the original x86 `madd` answer across
  `.bench/xcii450/x86madd.answer`, `.bench/xcii453/x86_madd.answer`,
  `.bench/xcii455/x86_madd.answer`, `.bench/xcii456/x86_madd.answer`,
  `.bench/xcii457/x86_madd.answer`, and
  `.bench/xcii464/query_probe/bignum_madd.answer`.
- That answer minted a `CheckedVerdict` in
  `research/receipts/xcii438-emitter-closing.md` §5 (and reproduced in
  `research/receipts/xcii440-independent-rerun.md` §5):

```
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

Therefore no new kernel run is required for these 27: the proof text is the same
text the kernel already accepted with `hyp=0 frees=0 mask=[1, 2, 3]`. This is an
argument at the **answer-digest** level. Strict admission is a **separate** gate
that binds object and statement identity; the checked baseline used object
`2cd7c6ce…`, whereas each schedule-reordering variant has a different object
digest, so these 27 would be refused at strict admission by `ObjectMismatch`.
No strict admission is claimed for them, and no claim is made that their own
object digests were individually admitted.

---

## 7. Honest boundary

- **Checked verdicts are per answer digest.** The kernel check consumes the
  answer text; five digests therefore partition the 50 variants into at most five
  kernel behaviours. This census confirms the partition with one representative
  per untested digest and reproduces the three known residuals.
- **No checked verdict was minted for any of the four representatives.** There is
  no `status=checked`, `hyp`, `frees`, or `axiom_mask` to report; every run ended
  in `===TACTIC EXCEPTION===`.
- **Strict admission is separate and refused.** All four representatives are
  refused by `TacticException` (no checked verdict to admit). Even a closing
  variant would be refused at strict admission by object identity
  (`expected_object_sha256 = 2cd7c6ce…` vs each variant's object). The 27
  `ac6c4c0e` variants are likewise refused by `ObjectMismatch`, not admitted.
- **Coverage is unchanged.** The benchmark is still the same 50 schedule-
  reordering variants and the same 41 previously-emitting answers; this task adds
  a kernel census, it does not widen synthesis or coverage.
- **Boundaries of the identity arguments.** Group B's 13 unrun members and group
  A's 27 unrun members are not claimed to close on their own objects; the
  identity arguments are at the proof-text / answer-digest level and are labelled
  as such.
- **Resources.** Four sealed processes, one at a time, under a 3 G cap; peak group
  RSS `441 384–483 968 KB` (≈0.42–0.46 GiB); no cap fired; no OOM line; no retry.

Artifacts: `.bench/xcii492/sealed_{002,000,035,041}/` (each with
`verdict.transcript`, `manifest.txt`, `answer.fed`) and
`.bench/xcii492/logs/sealed_NNN.log`. `.bench/` is git-ignored.

---

## 8. Receipt lint and `git status --short`

```
$ python3 tools/receipt_lint.py
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 0 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts

$ git --no-optional-locks status --short
?? research/receipts/xcii492-schedule-kernel-census.md
```

The lint reports **0 offenders** (7 pre-existing corrected receipts, none of them
this task's). The only worktree change is the new receipt; `.bench/` is
git-ignored and does not appear.
