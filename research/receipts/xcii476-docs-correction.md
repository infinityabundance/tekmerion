# XCII.476 — public-documentation correction to the measured kernel state

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging`; no branch created or switched, nothing committed,
  pushed, or tagged (the orchestrator does that).
- **Tasks:** T11.88.1, T11.88.2, T11.88.4 — align `README.md`, `CHANGELOG.md` and
  `research/CLAIMS.md` with the measured state recorded in receipts
  `xcii460-sibling-transfer.md`, `xcii464-register-mutations.md`,
  `xcii474-kernel-variant-checks.md`, `xcii465-ots-anchors.md`.
- **Scope:** documentation only. No source, test, tool, evidence binary, frozen
  file, `TODO.md`, `.bench/`, `proofs/*.ml`, or `ml_files/**` was read or
  written. This receipt is append-only (new file; no existing receipt edited).
- **`docs/SOUNDNESS.md`:** does not exist in the tree. The only `SOUNDNESS.md`
  tracked is at the repository root (`./SOUNDNESS.md`), which is outside this
  task's allowed edit set; a grep of it for the stale phrases found **no
  matches**, so it was not touched.

Every number below is read from the named existing receipt; this receipt adds
no measurement of its own.

---

## 1. Stale state that was corrected

The prior text said the 50 register-renaming variants and the all-eight-role
variant A were emission-only / withheld, with no kernel verdict. That is now
false. Per `xcii474-kernel-variant-checks.md`:

- 50/50 register-permutation variants return `===CLOSED===` and
  `===VERDICT=== status=checked` with `hyp=0`, `frees=0`, `axiom_mask=1,2,3`,
  no residual and no tactic exception (final cumulative count, §10.7).
- Strict admission admits **0**: 27 `ConclusionMismatch` (generated query names
  exit `pc+0x83`/`pc+0x85`, so the conclusion digest differs) and 23
  `ObjectMismatch` (frozen query, pinned original object) (§10.7).
- Variant A returns `===CLOSED===`/`status=checked`, answer
  `7bc1cf8f…` (169177 B), conclusion `00dd0e49…`, object `5270f8bd…`, and is
  refused only by `ObjectMismatch` against the original object `2cd7c6ce…`;
  `pass_close.rs` unmodified (§2.3).
- 3 G calibrated cap (≈5× the measured 473–571 MB group peak; `3 × 3 G = 9 GiB`
  availability gate), all 50 sequential, no cap fired and no OOM (§6.1, §10.8).
- Mutation operators (generated-query arm), per `xcii464-register-mutations.md`
  follow-up: register permutation 50/50 emitted; schedule reordering 41/50
  emitted, 9/50 `outer-composition-refused`; instruction substitution 12/50
  emitted (all xor-only), 38 lea-containing variants refuse at close;
  frozen-query substitution arm 0/50; five semantic controls per operator pass.
  The honest interpretation states scheduling, not register renaming, is the
  step that separates a template from a method.

Coverage is unchanged: `256 accepted / 898 = 212 generated + 44 transplanted`
(ARM 120/463; x86 136/435); 642 unsupported.

---

## 2. File-by-file edits

### 2.1 `README.md`

**Line 43 — "Next experiments"**

- Old: `… (XCII.473); sealed adjudication of the all-eight-role sibling variant A (answer emitted, run withheld by the resource gate); the n25519 REDUCE_STEP_ARITH residual; …`
- New: `… (XCII.473); the n25519 REDUCE_STEP_ARITH residual; …`
  (the variant-A item is done and is removed from the "next" list).

**Lines 84–90 — sibling-transfer bullet**

- Old: `The all-eight-role\n  variant A now emits a deterministic 169177-byte answer (\`7bc1cf8f…\`), but its sealed run was\n  withheld by the resource gate, so **no kernel verdict is claimed for variant A**\n  ([xcii460]…)`.
- New: `The all-eight-role\n  variant A is now **kernel-checked** as well: it emits the deterministic 169177-byte answer\n  \`7bc1cf8f…\`, the sealed kernel returns \`===CLOSED===\`/\`status=checked\` with \`hyp=0\`, \`frees=0\`,\n  \`axiom_mask=[1,2,3]\`, conclusion \`00dd0e49…\` and object \`5270f8bd…\`, and strict admission is\n  refused only by \`ObjectMismatch\` against the pinned original object \`2cd7c6ce…\`; \`pass_close.rs\`\n  was not modified ([xcii460], [xcii474]).`
- The generality-test limit is retained: "this is a generality test, not independent synthesis; `independently_constructed` stays false".

**Lines 135–156 — 50-variant bullet (heading and body replaced)**

- Old heading: `- **A 50-variant mechanical sweep separates layout from arithmetic (XCII.464).**`
- Old limit: `**Limit:** emission only — no HOL and **no kernel verdict** for any variant, so this is not a benchmark pass and does not move coverage`.
- New: heading `- **The 50 register-renaming variants are kernel-checked, and a mutation sweep separates layout from arithmetic (XCII.464, XCII.474).**`; body reports the frozen-query 23/50 vs generated-query 50/50 emission split, the 50/50 kernel CLOSED/status=checked result, the **0** strict admissions (27 `ConclusionMismatch`, 23 `ObjectMismatch`), the 3 G calibrated cap and no-OOM result, and a **Mutation operators** paragraph with 50/50, 41/50 (9 `outer-composition-refused`), 12/50 (all xor-only; 38 lea refuse), frozen-query 0/50, five semantic controls per operator, and the sentence **"Scheduling, not register renaming, is the step that separates a template from a method."** The limit is restated as a generality/robustness test, not independent synthesis, with no coverage change.

**Coverage first statement (unchanged, verified):** line 39 is the first
coverage statement and already reads
`**256 accepted / 898** … construction **212 generated / 44 transplanted**`,
i.e. it shows the generated/transplanted split itself. No edit was needed, but
the acceptance check below confirms it.

### 2.2 `CHANGELOG.md`

**Lines 56–62 — sibling bullet**

- Old: `The all-eight-role variant A now emits a deterministic 169177-byte answer\n  (\`7bc1cf8f…\`), but its sealed run was withheld by the resource gate, so it is **not**\n  kernel-checked.`
- New: `The all-eight-role variant A is now **kernel-checked** as well: it emits the\n  deterministic 169177-byte answer \`7bc1cf8f…\`, the sealed kernel returns\n  \`===CLOSED===\`/\`status=checked\` with \`hyp=0\`, \`frees=0\`, \`axiom_mask=[1,2,3]\`, conclusion\n  \`00dd0e49…\` and object \`5270f8bd…\`, and strict admission is refused only by \`ObjectMismatch\`\n  against the pinned original object \`2cd7c6ce…\`; \`pass_close.rs\` was not modified.` Receipts list extended to `xcii460-sibling-transfer.md`, `xcii474-kernel-variant-checks.md`. Generality-test limit retained.

**Lines 86–103 — section heading and bullets**

- Old heading: `### Mechanical register-variant sweep (emission only)`.
- Old limit: `**Limit:** emission only — no HOL and no kernel verdict, so it is not a benchmark pass and does not change coverage.`
- New heading: `### Register-variant kernel checks and mutation sweep`.
- New first bullet: all 50 variants kernel-checked (50/50 CLOSED/status=checked), **0** strict admissions (27 `ConclusionMismatch`, 23 `ObjectMismatch`), 3 G cap / no OOM, generality-test limit, receipt `xcii474-kernel-variant-checks.md`.
- New second bullet: mutation-operator generated-query rates (50/50, 41/50 + 9 `outer-composition-refused`, 12/50 all xor-only, frozen 0/50), five semantic controls per operator, and the scheduling conclusion; receipt `xcii464-register-mutations.md`.

### 2.3 `research/CLAIMS.md`

**Line 28 — claim (iv) table row**

- Old: `One same-shape register-renamed sibling transfer is kernel-checked (XCII.460), but that is not an S2–S4 result; …`
- New: `A same-shape register-renamed sibling and all 50 seeded register variants are kernel-checked (XCII.460, XCII.474), but that is a generality/robustness test, not an S2–S4 result; …`; evidence list adds `xcii474-kernel-variant-checks.md`.

**Lines 318–327 — generalisation "Current status" bullet**

- Old: `This is a generality test on one\n  renamed sibling, **not** an S2–S4 held-out result and **not** independent synthesis\n  (\`independently_constructed: no\`). [xcii460].`
- New: adds the all-eight-role variant A and all 50 seeded register-permutation variants as kernel-checked (`===CLOSED===`, `status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`), with **0** strict admissions (27 `ConclusionMismatch`, 23 `ObjectMismatch`); retains `This is a generality/robustness test on renamed siblings, **not** an S2–S4 held-out result and **not** independent synthesis (\`independently_constructed: no\`); coverage is unchanged.`; cites `xcii460-sibling-transfer.md`, `xcii474-kernel-variant-checks.md`.

### 2.4 Not changed

- `docs/SOUNDNESS.md` — absent; nothing to edit.
- Root `SOUNDNESS.md` — outside the allowed set; grep for the stale phrases returned no matches.
- `README.md`/`CHANGELOG.md` `cmadd` and historical "no HOL build" lines — these correctly describe work that is still emission-only or was built without HOL, and are **not** superseded by XCII.474.
- Release-hygiene text (`git tag -v v0.5.1` → `no signature found`; OTS pending Bitcoin confirmation at stamp time) already stated the blockers correctly; retained unchanged (XCII.465).

---

## 3. Commands run, verbatim

```
$ grep -rn "emission only\|emission-only\|no kernel verdict\|withheld by the resource gate\|23/50\|50/50 emit\|no HOL" README.md CHANGELOG.md research/CLAIMS.md docs/SOUNDNESS.md
README.md:101:  answer is emitted, so this is typed/certificate-level work only — no HOL run and no kernel
README.md:137:  `madd` was run under two queries: with the frozen statement, **23/50** emit and **27/50** are
README.md:142:  no residual and no tactic exception — so this is no longer emission-only. Strict admission admits
CHANGELOG.md:43:  so there is no HOL run and no kernel claim. Receipt `xcii456-cmadd-tail-channel.md`.
CHANGELOG.md:46:  limb) is checked and bound at 64 bits. No `cmadd` answer and no kernel verdict; the residual is
CHANGELOG.md:89:  rename of x86 `madd` emits **23/50** under the frozen query (27 refused `exit-offset-mismatch`) and
CHANGELOG.md:761:  change, no HOL rebuild. Receipt `research/receipts/xcii153-mul-library.md`.
CHANGELOG.md:1207:  1,217 passed / 0 failed; clippy `--all-targets -D warnings` clean; no HOL build. Receipt
CHANGELOG.md:1231:  `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); no HOL build. Receipt
CHANGELOG.md:1260:  `9e5fe2d5…` 373177, `035e1634…` 377206); `src/tools/emit.rs` untouched; no HOL build. Receipt
CHANGELOG.md:1325:  372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); no HOL build, no evaluator.
CHANGELOG.md:1359:  untouched; no HOL build. Receipt `research/receipts/xcii129-discovery.md`. Remaining:
grep: docs/SOUNDNESS.md: No such file or directory
```

Interpretation of the remaining hits:

- `README.md:101`, `CHANGELOG.md:43`, `CHANGELOG.md:46` — `cmadd` work, still typed/emission-only; **not** superseded.
- `README.md:137/142`, `CHANGELOG.md:89` — the corrected bullets: `23/50` is the measured **frozen-query emission** rate (current fact), and `no longer emission-only` is the corrected statement.
- `CHANGELOG.md:761/1207/1231/1260/1325/1359` — unrelated historical "no HOL build" lines.
- `grep: docs/SOUNDNESS.md: No such file or directory` — the file does not exist (exit status 2).

```
$ grep -n "256 accepted\|212 generated\|44 transplanted" README.md research/CLAIMS.md
README.md:39:**Coverage ledger** (`research/axis-a/coverage-summary.json`): **256 accepted / 898** (ARM 120 / 463; x86 136 / 435), **0 failures**, **642 unsupported**; provenance **117 structural / 72 ported / 67 mixed**; construction **212 generated / 44 transplanted**; solver **187 solver-free / 69 solver-assisted**.
README.md:76:**256 / 898** coverage ledger or the **212 generated + 44 transplanted** split.
README.md:184: …
README.md:225: …
README.md:235: …
README.md:237: …
README.md:438:  **117 structural, 72 ported, 67 mixed** (ambiguous), 0 unknown; ledger `construction` **212 generated / 44 transplanted / 0 unrecorded**
research/CLAIMS.md:255:`README.md` records the current ledger origin split as **212 generated / 44
```

(The first coverage statement, `README.md:39`, carries the `212 generated / 44 transplanted` split itself.)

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
```

```
$ git --no-optional-locks status --short
 M CHANGELOG.md
 M README.md
 M research/CLAIMS.md
?? research/receipts/xcii476-docs-correction.md
```

(The `??` line appears after this receipt is written; the `M` lines are the
three corrected documents. No other file was modified.)

---

## 4. Acceptance checklist

- [x] No stale emission-only / withheld / no-kernel-verdict statement remains for
      the register variants; the only remaining `no kernel verdict` / `no HOL`
      lines describe still-emission-only `cmadd` or older unrelated builds.
- [x] `README.md`'s first coverage statement (`line 39`) shows
      `212 generated / 44 transplanted`.
- [x] Per-operator mutation pass rates (50/50, 41/50, 12/50, frozen 0/50) and
      the scheduling conclusion are present in `README.md` and `CHANGELOG.md`.
- [x] "generality test, not independent synthesis" survives in `README.md`,
      `CHANGELOG.md`, and `research/CLAIMS.md`.
- [x] `receipt_lint` reports 0 offenders.
- [x] `git status --short` shows only the three documents and this receipt.
