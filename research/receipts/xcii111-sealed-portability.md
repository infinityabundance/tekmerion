# XCII.111 — architecture-generic sealed capture and enforced admission (T11.19.1, T11.19.2)

Date: 5 December 2026. Tree: `staging` at `b8de6fc` (clean, pushed) plus this
commit. Every number below is copied from a command run recorded here or from a
committed file. Intermediates are under `.bench/xcii111/` (git-ignored).

## 0. Environment and resource cap

Verbatim `free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          47           1           2          74          78
Swap:            125           0         125
```

After the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          35          12           1          76          89
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 26G) = 12G`. Every Rust build, every
test run and every OCaml compile/link/proof ran through `tools/cap.sh 12G`, one
at a time, no network. Disk: `168G` free on the project volume. No HOL rebuild:
the `.bench/xcii34/gen` prelude and the `.bench/hol-light-stamp3` kernel were
reused.

This is a **contamination guard, not isolation** (T11.19.3 remains open; §6).

## 1. T11.19.1 — architecture-generic execution rule

`tools/sealed_capture.sh` selected `ARM_MK_EXEC_RULE` at line ~244 for every
architecture. It now dispatches on `--arch` and refuses anything that is not
`arm` or `x86` *before* it touches a library or object:

```
case "$arch" in
  arm) exec_ctor="ARM_MK_EXEC_RULE"; object_const="$mc_name";;
  x86)
    case "$theorem" in *WINDOWS*) mc="${base}_windows_mc";; *) mc="${base}_mc";; esac
    trim_name="${mc%_mc}_tmc"      # <base>_tmc or <base>_windows_tmc
    exec_ctor="X86_MK_EXEC_RULE"; object_const="$trim_name";;
  *) echo "sealed: refused: unsupported architecture '$arch' ..." >&2; exit 2;;
esac
```

Three shapes, matching the emitter's answers and the specification statements:

| Shape | Raw constant (`define_from_elf`) | Trimmed constant | Constructor | Goal's `bytes_loaded` |
|---|---|---|---|---|
| ARM | `<base>_mc` | — | `ARM_MK_EXEC_RULE` | `<base>_mc` |
| x86 standard | `<base>_mc` | `<base>_tmc` (`define_trimmed`) | `X86_MK_EXEC_RULE` | `<base>_tmc` |
| x86 Windows | `<base>_windows_mc` | `<base>_windows_tmc` (`define_trimmed`) | `X86_MK_EXEC_RULE` | `<base>_windows_tmc` |

The generated sealed unit now emits, for x86:

```
let bignum_add_mc = define_from_elf "bignum_add_mc" "<object>";;
let bignum_add_tmc = define_trimmed "bignum_add_tmc" bignum_add_mc;;
let BIGNUM_ADD_EXEC = X86_MK_EXEC_RULE bignum_add_tmc;;
```

and for ARM the single `let <base>_mc = define_from_elf …;; let <base>_EXEC =
ARM_MK_EXEC_RULE <base>_mc;;`. The object-binding stub (`TEKMERION_CAPTURE_SETUP`,
consumed by the producer's `asserted_object_path`) is named with the constant the
goal actually names (`object_const`): `<base>_mc` for ARM, the trimmed name for
x86. The Windows object is the PE `.obj` (the upstream proof uses
`define_from_elf` on it); the standard x86 object is the ELF `.o`.

Explicit refusal when the architecture is unsupported:

```
$ tools/sealed_capture.sh --task arm.bignum_iszero.BIGNUM_ISZERO_CORRECT --arch mips \
    --statement-from-problems .bench/problems.json --library-dir .bench/xcii34/gen --derive-expected
sealed: refused: unsupported architecture 'mips' (supported: arm, x86)
rc=2
```

There is no ARM fallback anywhere.

## 2. T11.19.2 — a zero exit is not an admission

### 2.1 The adjudicator

New `src/bin/adjudicate.rs` is a thin wrapper around
`tekmerion::tools::verdict::adjudicate`. It parses arguments, reads the transcript
and the emitted answer bytes, builds `ExpectedTheorem { name, conclusion_sha256,
object_sha256 }`, and calls `adjudicate`. It does **not** reimplement any check:
the structured `===VERDICT===` parse, the conclusion-hash comparison, the
`[1,2,3]` mask, `hyp = 0`, `frees = 0` and the object-digest comparison all live
in `verdict.rs`. The wrapper re-asserts the mask/hyp/frees contract on the
returned `CheckedVerdict` so a future widening of the library cannot silently
widen this binary. Exit status: `0` only on a `CheckedVerdict`, `1` on a
`Rejection` (printed verbatim), `2` on a usage or I/O error.

### 2.2 The script's admission path

After the kernel returns, `sealed_capture.sh` writes the whole stdout/stderr to
`verdict.transcript`, records the kernel exit code, and then runs:

```
target/debug/adjudicate \
  --theorem        "$theorem" \
  --conclusion-sha256 "$expected"          # research/axis-a/expected-statements.csv
  --object-sha256     "$expected_object"   # research/axis-a/artifact-bindings.csv
  --answer            "$answer" \
  --transcript        "$transcript" \
  --exit-code         "$kernel_rc" --source "$task"
```

The expected statement digest is the independent CSV input; the expected object
digest is the independent artifact binding, **not** the manifest's own re-hash.
The script exits `5` on a refusal and prints `sealed: REFUSED: …`. Only a zero
adjudicator exit prints `sealed: ADMITTED`. A zero kernel exit alone reaches no
admission.

The manifest now also records `expected_object_sha256=` and the adjudicator
binary's path and SHA-256.

## 3. Expected statements derived from the specification

For each of the six anchors the digest was produced with sealed derive mode
(the specification text from `.bench/problems.json`), never from a capture:

```
$ tools/sealed_capture.sh --task <task> --arch <arm|x86> \
    --statement-from-problems .bench/problems.json \
    --library-dir .bench/xcii34/gen --derive-expected --cap 12G --timeout 1800
```

| Task | `--derive-expected` digest |
|---|---|
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | `9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36` |
| `arm.bignum_sub.BIGNUM_SUB_CORRECT` | `fafc80da3ffe20f01649f059e4bd2d70d33a56c1ad77bac810ba8e388d8c630a` |
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | `60ab91857b2496324d9ffb486dfcb65768baf9d829ea0cb64739332ee13def87` |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | `977c238ead2451247dc4c50f168ff2af1703f8baf1d2399bf72284fcbdde5fa0` |
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | `db23b4c7a18fb7fea37d05dfe4ad6a37579490b2b58ee4db4214beda819a2400` |
| `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | `5ab09d659ac3e14d3fed79e34e1e9e150dd79849aced09adfa4dade6a7de90bb` |

All six were committed to `research/axis-a/expected-statements.csv` (the existing
`iszero` row is unchanged). The derive logs are `.bench/xcii111/*.derive.log`;
the `===GOAL===` line in each proves the goal names the shape's constant
(`bignum_add_mc`, `bignum_add_tmc`, `bignum_add_windows_tmc`, …).

## 4. Portability gate — sealed replay of all six anchors

Candidate = the emitter's existing answer bytes under `.bench/xcii100/` (the
emitter was not touched). Command shape:

```
$ tools/sealed_capture.sh --task <task> --arch <arch> \
    --statement-from-problems .bench/problems.json --library-dir .bench/xcii34/gen \
    --answer <emitter answer> --cap 12G --timeout 1800
```

Every run printed `sealed: ADMITTED: kernel rc=0, adjudicator rc=0`, and the
adjudicator's `CheckedVerdict` conclusion digest equalled the independent
specification digest in every row.

| Task | Verdict (kernel) | Adjudicator | Object digest (expected = found) | Wall |
|---|---|---|---|---|
| `arm.bignum_add` | `status=checked … hyp=0 frees=0 axiom_mask=1,2,3` | `CheckedVerdict … mask=[1, 2, 3]` | `69c1adee…1a1` | 42.9 s |
| `arm.bignum_sub` | `status=checked … hyp=0 frees=0 axiom_mask=1,2,3` | `CheckedVerdict … mask=[1, 2, 3]` | `4a6e0750…e33` | 42.0 s |
| `x86.bignum_add` | `status=checked … hyp=0 frees=0 axiom_mask=1,2,3` | `CheckedVerdict … mask=[1, 2, 3]` | `b43f1247…490` | 67.4 s |
| `x86.bignum_sub` | `status=checked … hyp=0 frees=0 axiom_mask=1,2,3` | `CheckedVerdict … mask=[1, 2, 3]` | `183ac771…df4` | 66.2 s |
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | `status=checked … hyp=0 frees=0 axiom_mask=1,2,3` | `CheckedVerdict … mask=[1, 2, 3]` | `0ae09767…1f7` | 67.8 s |
| `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | `status=checked … hyp=0 frees=0 axiom_mask=1,2,3` | `CheckedVerdict … mask=[1, 2, 3]` | `dc381846…08d` | 67.7 s |

Exact `===VERDICT===` lines (one per task, all six `status=checked`):

```
arm.bignum_add:
===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT conclusion_sha256=9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1
arm.bignum_sub:
===VERDICT=== status=checked theorem=BIGNUM_SUB_CORRECT conclusion_sha256=fafc80da3ffe20f01649f059e4bd2d70d33a56c1ad77bac810ba8e388d8c630a hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=4a6e0750fd867e404f910285a7d8db75ae150221bf5d9338f357cf34a78a2e33
x86.bignum_add:
===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT conclusion_sha256=60ab91857b2496324d9ffb486dfcb65768baf9d829ea0cb64739332ee13def87 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b43f124749a231d992a08ca9f770cf166ff86f10d409d57a832a08091ee24490
x86.bignum_sub:
===VERDICT=== status=checked theorem=BIGNUM_SUB_CORRECT conclusion_sha256=977c238ead2451247dc4c50f168ff2af1703f8baf1d2399bf72284fcbdde5fa0 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=183ac77193e0804bd561ca25da0bae88feb6c1df372af6bb0ecbac1941dd5df4
x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT:
===VERDICT=== status=checked theorem=BIGNUM_ADD_WINDOWS_CORRECT conclusion_sha256=db23b4c7a18fb7fea37d05dfe4ad6a37579490b2b58ee4db4214beda819a2400 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0ae09767874697493e8fad47433b9728f98459a54f900ea1ae0e94857e4ec1f7
x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT:
===VERDICT=== status=checked theorem=BIGNUM_SUB_WINDOWS_CORRECT conclusion_sha256=5ab09d659ac3e14d3fed79e34e1e9e150dd79849aced09adfa4dade6a7de90bb hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=dc381846051ea6c99bf6516dbc2c3434ffdbd065f8856337ca4861d2b7ed008d
```

`cap.sh` lines (memory under each run, one at a time):

```
arm.bignum_add             cap.sh: group=1027294 rc=0 sampled_group_peak_rss_kb=199908 max_process_vmhwm_kb=199908
arm.bignum_sub             cap.sh: group=1028219 rc=0 sampled_group_peak_rss_kb=200032 max_process_vmhwm_kb=200032
x86.bignum_add             cap.sh: group=1029114 rc=0 sampled_group_peak_rss_kb=312580 max_process_vmhwm_kb=312580
x86.bignum_sub             cap.sh: group=1030465 rc=0 sampled_group_peak_rss_kb=312088 max_process_vmhwm_kb=312088
x86 add Windows            cap.sh: group=1031802 rc=0 sampled_group_peak_rss_kb=320352 max_process_vmhwm_kb=320768
x86 sub Windows            cap.sh: group=1033166 rc=0 sampled_group_peak_rss_kb=312684 max_process_vmhwm_kb=312684
```

All six anchors are admitted; the T11.19.1 portability gate is met.

## 5. Negative control

A temporary CSV (`/mnt/1tb_kingston/Tekmerion/.bench/xcii111/bad-expected.csv`,
git-ignored) copied the `arm.bignum_add` row with the **last hex digit flipped**
(`…c36` → `…c37`) and was passed with `--expected-statements`. The kernel still
proved the theorem correctly (kernel rc = 0, verdict conclusion `…c36`), but the
adjudicator compared against the wrong expected digest:

```
$ tools/sealed_capture.sh --task arm.bignum_add.BIGNUM_ADD_CORRECT --arch arm \
    --statement-from-problems .bench/problems.json --library-dir .bench/xcii34/gen \
    --answer .bench/xcii100/anchors/arm.bignum_add.BIGNUM_ADD_CORRECT.txt \
    --expected-statements .bench/xcii111/bad-expected.csv --cap 12G --timeout 1800
expected_statement_sha256=9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c37
===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT conclusion_sha256=9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1
Rejection: ConclusionMismatch { expected: "9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c37", found: "9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
SCRIPT_RC=5
```

The committed `research/axis-a/expected-statements.csv` was not modified for the
control and is restored/unchanged.

## 6. Honest limits — what this does and does not establish

* **T11.19.3 stays open.** The candidate is arbitrary OCaml compiled into the
  same executable as the producer; it has filesystem access. Load-path exclusion
  and refusal-when-reachable are an accidental-contamination guard, **not
  isolation**. A candidate that subverts the ML toplevel or prints its own
  `===VERDICT===` line is not stopped by this work. A network-disabled,
  filesystem-isolated execution environment with separate permissions for the
  construction engine and the checker is still required for any external
  evaluation.
* **The adjudicator is a separate process, but the verdict line is
  producer-generated.** `adjudicate` enforces the expected statement, the
  independent object binding, the answer bytes and the `[1,2,3]`/`hyp=0`/`frees=0`
  contract. It does not move the oracle out of the candidate's OCaml process
  (T11.2.3). The conclusion hash and object digest are still computed in that
  process. What is new is that a zero kernel exit no longer authorises anything:
  an independent process must match the verdict against a committed expected
  statement and an independent artifact binding.
* **The candidate is the emitter's answer, not independent synthesis.** The six
  answers under `.bench/xcii100` are the dependency-closed emitter outputs (their
  SHA-256 values match `research/axis-a/current-emission.csv`). The gate proves
  the sealed *environment* is portable across the three machine-code shapes; it
  makes no synthesis claim.
* **Windows** support means the sealed unit loads the PE `.obj` with
  `define_from_elf`, trims it, and checks the Windows goal; the object digest is
  the committed `.obj` binding. It is not a different verification method.

## 7. Non-regression

Retrospective capture (XCII.105) still works — one live run of
`tools/residual_capture.sh arm.bignum_iszero.BIGNUM_ISZERO_CORRECT arm
.bench/xcii105/iszero.answer` produced:

```
===VERDICT=== status=checked theorem=BIGNUM_ISZERO_CORRECT conclusion_sha256=dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ce3b7bcfdf294f2bcf5e918ae7c178185fe638db9660cdaf24c11a79a3a025c6
===CLOSED===
cap.sh: group=1035454 rc=0 sampled_group_peak_rss_kb=159648 max_process_vmhwm_kb=159648
```

Emitted answer bytes unchanged (the emitter was not touched). The six answer
files hash to the `current-emission.csv` values:

```
fec6d538… 376129  arm.bignum_add.BIGNUM_ADD_CORRECT
74f29f03… 376644  arm.bignum_sub.BIGNUM_SUB_CORRECT
04a6a56e… 372319  x86.bignum_add.BIGNUM_ADD_CORRECT
674d3ed9… 376452  x86.bignum_sub.BIGNUM_SUB_CORRECT
9e5fe2d5… 373177  x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT
035e1634… 377206  x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT
```

Ledger unchanged: `coverage.csv` = `{official_accepted: 253, superseded: 2,
unsupported: 643}`; `artifact-bindings.csv` = 253 data rows;
`evidence-dimensions.csv` = 253 data rows.

### 7.1 Tests and clippy

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
cap.sh: group=1038493 rc=0 sampled_group_peak_rss_kb=92048 max_process_vmhwm_kb=66296

$ tools/cap.sh 12G -- cargo test --offline
… passed=1109 failed=0 ignored=7
cap.sh: group=1038552 rc=0 sampled_group_peak_rss_kb=3906332 max_process_vmhwm_kb=390844
```

The new `tests/adjudicate_bin.rs` runs 5 tests (matching verdict admitted; wrong
expected digest refused with `ConclusionMismatch`; zero exit without a verdict
refused with `MissingVerdict`; nonzero exit with a verdict refused with
`ProcessFailed`; mask `1,2,3,4` refused with `NonFoundationalAxiomMask`):

```
test result: ok. 5 passed; 0 failed; 0 ignored
```

## 8. Files

```
research/axis-a/expected-statements.csv |   6 ++
tools/sealed_capture.sh                 | 154 ++++++++++++++++++++++++++-----
src/bin/adjudicate.rs                   | (new)
tests/adjudicate_bin.rs                 | (new)
```

`src/tools/emit.rs`, `src/tools/arith_derive.rs`, the ledger/aggregates,
`.bench/s2n-bignum-bench/**`, the evaluator/setup/objects, README and tags were
not touched. No `.o` or `.obj` file is committed; everything under `.bench/` is
git-ignored.
