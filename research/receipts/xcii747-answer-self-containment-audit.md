# XCII.747 — T11.118.1 answer self-containment audit and `mmlemma`/`swlemma` provenance

- **Date:** 2026-12-18
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **State at write time (`tools/receipt_state.sh`):**

```text
base=dc69e3aa17f112000c1c067ba5edea40b5f7fbf6 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

- **Deliverable:** trace the provenance of proof-local `mmlemma` (ARM p384)
  and `swlemma` (x86 p384) to the exact file/line/commit that introduced them
  into the emitter/template/answer, record the exposure class honestly, and
  add a deterministic fail-closed self-containment scanner with tests over all
  279 accepted answers.
- **Outcome in one line:** `mmlemma` entered the hand-written/ported ARM p384
  emitter templates in `src/tools/emit.rs` at commit `8c05be4f` (lines
  5344/5450) and `swlemma` entered the x86 p384 templates at commit `c91ba8fb`
  (lines 6477/6606), both without local definitions; the benchmark harness
  template supplied the bindings (receipts XCII.17 §4 and XCII.20 §2), with the
  exact ARM harness line left as a named evidence gap. The static scanner
  scanned all **279** accepted rows: **246 self-contained / 33 unbound rows /
  12 distinct unbound identifiers / 37 occurrences**, including `mmlemma`
  (3 rows) and `swlemma` (5 rows). Proof exposure log remains **0** lines; no
  coverage, ledger, admission or proof-index change was made.

The prompt referenced base `3907df3d`, which is not an object in this clone;
work was verified on the actual `staging` HEAD `dc69e3aa` (parent `cc42b725`).

## 0. Resources, caps and proof access

```text
               total        used        free      shared  buff/cache   available
Mem:             125         116           7           0           2           9
Swap:            125         125           0
/dev/nvme1n1p1  1.3T  1.2T  100G  93% /mnt/1tb_kingston
```

Available memory was 9 GiB at write time, below the 48 GiB preflight for the
16 GiB cap, so no 16 GiB capped heavy command was run. The scanner, Python
tests and derived-report refreshes are light Python reads/writes (all under
~1 GiB) and were run directly; no cap or timeout fired.

Proof tree locked and exposure log empty (no proof file was opened, listed or
chmodded):

```text
$ python3 tools/proof_access.py status
"content_read": false,
"locked": true
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

No file under `.bench`, `*/proofs/*`, `*/ml_files` or `*/toplevel-thms` was
read. Only committed receipt files and committed generic HOL files were used as
evidence/symbol sources.

## 1. Provenance trace for `mmlemma` and `swlemma`

| name | first emitter occurrence | exact location in that commit | exposure class and evidence |
|---|---|---|---|
| `mmlemma` (ARM p384) | commit `8c05be4fff0e012021e4432d9111e61ca76086d4` (2026-12-02, T4.1) | `src/tools/emit.rs` lines **5344** in `MONT_P384_MUL_CLOSE` (const line 5318) and **5450** in `MONT_P384_SQR_CLOSE` (const line 5425) | Hand-written/ported emitter template includes the reference; no local definition. The definition is supplied by the benchmark template prefix (XCII.17 §4: "defined by the benchmark before the target theorem (template prefix)"). XCII.17 §8 states the entire applied proof body is a port, identical to the pinned upstream proof after whitespace normalisation (earlier consulted-proof work). Exact ARM harness file/line is an evidence gap: committed permitted receipts record only "template prefix", and `.bench/ml_files` is forbidden proof-environment input. |
| `swlemma` (x86 p384) | commit `c91ba8fb8911bd953bd6333cc1927d1f4157235a` (2026-12-02, T4.3) | `src/tools/emit.rs` lines **6477** in `MONT_X86_P384_MUL_CLOSE` (const line 6443) and **6606** in `MONT_X86_P384_SQR_CLOSE` (const line 6574) | Hand-written/ported emitter template includes the reference; the same commit inlines a genuine `let mmlemma = prove` at lines 6444/6575 but defines no `swlemma`. XCII.20 §2 records `swlemma` as a genuine `WORD_RULE` in the harness at `ml_files/x86/bignum_montmul_p384.ml:38851`, "used as in upstream"; XCII.19 §5 says the applied arithmetic body is a full port of the upstream proof. Exposure class: earlier consulted-proof work introduced the name; hand-written/ported template includes it; harness template supplies the binding. |
| XCII.746 almost-square reuse | commits `3827a048faa864635e49ad2ab1612ce8257bef85` (2026-12-17, T11.113.4) and `3196057d` / `2f5fe0a0` runtime evidence | `src/tools/emit.rs` in `3827a048`: `MONT_AMONTSQR_P384_ALT_CLOSE` at line 32903, `MATCH_MP mmlemma` at line 32921; `MONT_X86_AMONTSQR_P384_ALT_CLOSE` at line 34283, `let mmlemma = prove` at line 34284, `REWRITE_RULE[swlemma]` at line 34310 (current HEAD: lines 33063/33081 and 34443/34444/34470) | Reuses the existing convention without new human-proof text: XCII.712 §7 records "ARM relies on the benchmark setup's `mmlemma`, x86 inlines the genuine local `mmlemma` ... no new human proof text was read or copied". XCII.746 confirms the ARM p384 answer fails compile with `Unbound value mmlemma` and the x86 p384 answer fails with `Unbound value swlemma`. |

Additional line facts at current `staging` HEAD `dc69e3aa`:

- `mmlemma` references in ARM p384 templates: `src/tools/emit.rs` lines
  32148 (`MONT_P384_MUL_CLOSE`), 32251 (`MONT_P384_SQR_CLOSE`),
  32897 (`MONT_AMONTMUL_P384_ALT_CLOSE`), 33081
  (`MONT_AMONTSQR_P384_ALT_CLOSE`); none of these ARM templates defines it.
- `swlemma` references in x86 p384 templates: `src/tools/emit.rs` lines
  33382 (`MONT_X86_P384_MUL_CLOSE`), 33511 (`MONT_X86_P384_SQR_CLOSE`),
  34258 (`MONT_X86_AMONTMUL_P384_ALT_CLOSE`), 34470
  (`MONT_X86_AMONTSQR_P384_ALT_CLOSE`), 34759
  (`MONT_X86_MULX_P384_MONTMUL_CLOSE`), 34899
  (`MONT_X86_MULX_P384_MONTSQR_CLOSE`); none defines `swlemma` locally.
- Commit `de86d5fb` (T11.108.1, 2026-12-16) added the separate
  `mont_shift_cancel_lemmas` generator (commit lines 4627–4697; current
  lines 4784–4858) which emits local `let swlemma = WORD_RULE` and
  `let mmlemma = prove` definitions for the decoded x86 shift-cancel
  (`demont`/`deamont`) route only. That does not change the
  `montmul`/`montsqr`/almost templates above. The scanner confirms the four
  accepted x86 `demont`/`deamont` p384 answers define both names locally and are
  self-contained, while the five accepted x86 `montmul`/`montsqr` p384 answers
  still rely on the harness binding for `swlemma`.
- Committed observation answer artefacts for the affected accepted rows carry
  the same unbound reference: for example
  `research/axis-a/observations/arm__bignum_montsqr_p384_alt__BIGNUM_MONTSQR_P384_ALT_CORRECT/answer.fed`
  line 28 uses `MATCH_MP mmlemma`, and
  `research/axis-a/observations/x86__bignum_montsqr_p384_alt__BIGNUM_MONTSQR_P384_ALT_CORRECT/answer.fed`
  line 37 uses `REWRITE_RULE[swlemma]`. Those committed observation files were
  added/updated in commits `71619c5e`, `ded1ab7c`, and `659b3096`; the emitter
  text, not those bind steps, is the origin of the names.

**Exposure-class conclusion:** the names are not new theorems invented by this
audit and were not injected by a later harness edit. Earlier consulted-proof
work introduced them into hand-written/ported emitter templates, and the
benchmark harness template supplied the missing definitions (for ARM
`mmlemma`, the exact harness line is not recorded in a permitted committed
file — stated evidence gap). The audit itself opened no proof file and the
proof exposure log remains 0.

## 2. Static self-containment scanner

Tool: `tools/answer_self_containment.py` (sha256
`c8c4fccf3bfd46238ecc32b91bc339399c5d9e53aac924e56e2d23289f2b9099`).
Allowlist: `tools/answer_self_containment_allowlist.json` (sha256
`567e01d81aa75ef599c55860bb9a809dea87ecf33d356f75cecaced123f562e2`).
Tests: `tests/test_answer_self_containment.py` (sha256
`24e1e053f339bbd713b4ea9888e866b78ef61b7d6660b2471460d79f6bb2960f`).
Committed report: `research/axis-a/answer-self-containment.json`
(sha256 `190f2df683f2ea30e5b53bc3d53329f70c85ea3e64d123f3fe6dd041c8a5d25f`)
and `research/axis-a/answer-self-containment.md`
(sha256 `f8a575c96adb2563ed26585e335458689f1f146a0d7dde5def44a33526a17eaa`).

Allowlist sources: only committed generic HOL files matched by
`tools/answer_self_containment_allowlist.json` (`tools/**/*.ml`,
`research/dev-corpus/**/*.ml`, `tests/**/*.ml`) plus the reviewed standard HOL
Light / X25 prelude / OCaml `base_symbols` list. The scanner refuses any path
under `.bench/`, `proofs/`, `ml_files/`, or `toplevel-thms/`. Public query
symbols are read from each row's committed `statement.txt`; the authority
`*_EXEC` names are derived lexically from query `*_mc`/`*_tmc` constants.

Per-row result: every accepted row has a committed `answer.fed` and
`statement.txt`; the report lists every unbound identifier per row with class
`unbound-proof-local`, occurrence count, and first line. Summary:

```text
accepted_rows=279 scanned_rows=279 self_contained_rows=246 unbound_rows=33
distinct_unbound_identifiers=12 unbound_identifier_occurrences=37
```

Per-name unbound counts:

| identifier | rows | occurrences |
|---|---:|---:|
| `ADK_36_TAC` | 1 | 3 |
| `BIGNUM_FROMBEBYTES_4_CORRECT` | 4 | 4 |
| `BIGNUM_FROMBEBYTES_6_CORRECT` | 4 | 4 |
| `BIGNUM_FROMLEBYTES_4_CORRECT` | 4 | 4 |
| `BIGNUM_FROMLEBYTES_6_CORRECT` | 4 | 4 |
| `BIGNUM_FROM_MEMORY_LT_P521` | 2 | 2 |
| `WORD_NEGMODINV_SEED_LEMMA_16` | 2 | 2 |
| `lemma1` | 2 | 3 |
| `lemma2` | 1 | 1 |
| `mmlemma` | 3 | 3 |
| `p256k1redlemma` | 2 | 2 |
| `swlemma` | 5 | 5 |

Cross-check against committed observations: all 33 rows with
`Error: Unbound value ...` in their committed `refusal.json` are exactly the 33
rows the scanner marks unbound; the only other committed refusal
(`x86.bignum_madd.BIGNUM_MADD_CORRECT`, reason
`no-audited-answer-identity`) is self-contained under the scanner. The
committed `research/axis-a/evidence-refusals.csv` has 33 rows covering the same
33 tasks and 11 helper names; the scanner additionally reports `lemma2` in
`arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` (line 166), which the
compile-time first-error log did not reach because `lemma1` failed first.

**Parser/heuristic limits (stated, fail-closed):** the scanner strips nested
OCaml comments, strings/char literals and backtick HOL quotations before
resolving identifiers; identifiers occurring only inside quoted HOL terms are
not audited (they are usually HOL-bound term variables/constants, while
proof-local helpers are OCaml values referenced outside terms). It recognises
`let`/`and` bindings (including multi-line headers), `fun` parameters, simple
`match`/`function` clause variables, `for` variables, `try ... with`
variables, and `as` aliases. It is not a complete OCaml/HOL parser; any
unresolved identifier is reported `unbound-proof-local` and the row fails
closed rather than being silently exempted.

## 3. Validation (verbatim)

Scanner report freshness:

```console
$ python3 tools/answer_self_containment.py --check
answer_self_containment: OK accepted=279 self_contained=246 unbound_rows=33 distinct_unbound=12
rc=0
```

Targeted scanner tests:

```console
$ python3 -m unittest tests.test_answer_self_containment -v
Ran 8 tests in 15.490s
OK
```

Derived-report refresh and checks after the TODO mark:

```text
marginal_cost: accepted=279/898 windows=9 measured_receipts=60 measured_kernel_sessions=2737 measured_elapsed_s=105424.339 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: wrote research/axis-a/marginal-cost.json bytes=490373
marginal_cost: wrote research/axis-a/marginal-cost.md bytes=48449
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
lifecycle_perf_receipt: wrote json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md runs=3 stages=10
lifecycle_perf_receipt: check=ok runs=3 stages=10 json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md
performance_ambitions_report: wrote research/axis-a/performance-ambitions.json (98519 bytes)
performance_ambitions_report: wrote research/axis-a/performance-ambitions.md (45250 bytes)
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap
research_dashboard: wrote research/DASHBOARD.md (39490 bytes), research/dashboard.json (64998 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

Receipt lint:

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
lint_rc=0
```

Blob-size check on staged files (limit 8,388,608 bytes): recorded in the task
summary after staging; no changed blob exceeds the limit.

## 4. Files added/changed

| path | role | sha256 |
|---|---|---|
| `tools/answer_self_containment.py` | deterministic fail-closed scanner | `c8c4fccf3bfd46238ecc32b91bc339399c5d9e53aac924e56e2d23289f2b9099` |
| `tools/answer_self_containment_allowlist.json` | committed generic-HOL/base-symbol allowlist | `567e01d81aa75ef599c55860bb9a809dea87ecf33d356f75cecaced123f562e2` |
| `tests/test_answer_self_containment.py` | 8 scanner/allowlist/fail-closed tests | `24e1e053f339bbd713b4ea9888e866b78ef61b7d6660b2471460d79f6bb2960f` |
| `research/axis-a/answer-self-containment.json` | per-row + summary machine report | `190f2df683f2ea30e5b53bc3d53329f70c85ea3e64d123f3fe6dd041c8a5d25f` |
| `research/axis-a/answer-self-containment.md` | human-readable report | `f8a575c96adb2563ed26585e335458689f1f146a0d7dde5def44a33526a17eaa` |
| `research/decisions/0015-answer-self-containment-audit.md` | decision record | `c1982fff3877e34566842b2656eb92f94788d6f64c8374821328d5edd4864af1` |
| `research/receipts/xcii747-answer-self-containment-audit.md` | this receipt | (this file) |
| `TODO.md` | T11.118.1 marked done with receipt pointer | committed with derived refresh |
| `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md`, `research/axis-a/marginal-cost.*`, `research/axis-a/lifecycle-perf-receipt.*`, `research/axis-a/performance-ambitions.*` | derived report refresh | generated |

No `research/axis-a/coverage.csv`, `coverage-summary.json`,
`current-emission.csv`, `evidence-dimensions.csv`, `expected-statements.csv`,
`artifact-bindings.csv`, observations, proof-consultations log, or admission
record changed. Coverage remains **279 / 898**.

## 5. Limits and notes

- The scanner is a static lexer/structural heuristic, not a full OCaml/HOL
  parser; its confirmed blind spots are identifiers appearing only inside
  quoted HOL terms and unusual OCaml pattern syntax. It fails closed on
  unresolved identifiers, so future audit rows cannot silently pass.
- The exact ARM harness template line that defines `mmlemma` is not recorded in
  committed permitted files; only the x86 harness line is recorded
  (`ml_files/x86/bignum_montmul_p384.ml:38851`, receipt XCII.20 §2). The
  evidence gap is kept explicit in decision 0015.
- No repair, rewrite, removal, admission or coverage change was made; T11.118.2
  owns no-prefix sealed replay and the permanent admission condition.
