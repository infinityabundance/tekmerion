# XCII.554 — construction exposure and the standard-path verdict for the Montgomery route

Task: **T11.95.1 / T11.95.2**. This receipt records the information-flow ledger
for the eight Montgomery census targets, the change that lets the **standard**
sealed capture issue a verdict for a sealed-population target, the one kernel run
it produced, and the tests that pin both.

Files written:

* `research/axis-a/construction-exposure.json`
* `research/axis-a/construction-exposure.md`
* `tools/sealed_capture.sh` (the standard path)
* `tools/sealed_capture_binding.sh` (new; manifest lookup and transcript digest
  extraction)
* `tests/sealed_capture_binding_test.sh` (new)
* `tests/xcii232_lint_gate.rs` (the pinned fail-open line moved with the edit)
* this receipt

Nothing else was modified. `TODO.md`, `src/**`, `research/sealed/**` inputs,
`Cargo.*`, `.bench/s2n-bignum/**/proofs/**`, `.bench/ml_files/**` and `proofs/**`
were **not** touched. `TODO.md` was already dirty when the task began and was
left alone.

base=staging  commit not created  branch not switched

Resources before the kernel run (`free -g`, disk):

```
Mem:             125          24          90           0          10         100
Swap:            125          36          89
/dev/nvme1n1p1  1.3T  1.2T   48G  97% /mnt/1tb_kingston
```

(≥ 30 GB RAM, ≥ 5 GB disk; one HOL process; cap 3 G, timeout 600 s.)

## 1. The exposure ledger (T11.95.1)

`research/axis-a/construction-exposure.json` (validated with
`python3 -m json.tool`) and `.md` record, for each census target, whether the
human proof was consulted, the evidence (receipt section and line), the exposure
class, and the frozen object/query digests read from
`research/sealed/population2/harness-manifest.json`.

| task | arch | human proof consulted | exposure class | kernel-checked by constructor |
|---|---|---|---|---|
| `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | arm | yes | `development-exposed` | yes |
| `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | arm | yes | `development-exposed` | no |
| `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | arm | yes | `development-exposed` | no |
| `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | arm | yes | `development-exposed` | no |
| `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | x86 | unknown | `unknown` | no |
| `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | x86 | unknown | `unknown` | no |
| `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | x86 | unknown | `unknown` | no |
| `x86.bignum_demont.BIGNUM_DEMONT_CORRECT` | x86 | unknown | `unknown` | no |

Summary (from the JSON): `development-exposed=4`, `candidate-clean=0`,
`unknown=4`, `consulted=yes 4`, `consulted=unknown 4`, `kernel-checked 1`.

The ARM classification rests on the receipt's own words
(`research/receipts/xcii552-montgomery-constructor.md`):

* §2, lines 62–63 and 73–76: “The decoded slice is **straight-line**, 37
  instructions over `0x94` bytes … so `executed = 0x90/4 = 36` … For the other
  ARM fixed-modulus targets the same rule gives `p256k1: span 0x68, exit 0x64,
  executed 25`; `p521: span 0x58, exit 0x54, executed 21`; `sm2: exit 0x90,
  executed 36`.  Those match the hand proofs'
  `ARM_ACCSTEPS_TAC`/`ARM_STEPS_TAC` ranges exactly, but only p256 is
  kernel-checked in this task”.
* §3, lines 127–129 (p256 additionally): “The hand proof wraps its
  bound/congruence antecedent in `MATCH_MP_TAC(MESON[...])`.  The constructor
  emits the **propositional tautology of the same implication** under `TAUT`
  instead”.

A decoded range that matches the hand proof's step range was calibrated against
the human proof. **`demont_p256` is development-exposed; it is not a sealed
result**, and the CheckedVerdict in §3 below does not change that.

The x86 rows are `unknown`, not clean. §6 (lines 225–232) states the opposite of
a positive claim — “x86 is emitted, not checked … It was **not** run through the
kernel” — and while it describes the `_alt` hand proofs' tactic shape, the
receipt nowhere says an x86 emitted range was derived from or matched against
its hand proof. Absence of evidence is recorded as absence. `x86.bignum_demont`
is additionally refused by the constructor as a loop (§6, lines 233–236), so it
emits nothing to expose; the same `unknown` applies.

## 2. The standard capture path now issues the verdict (T11.95.2)

Before this change the standard `tools/sealed_capture.sh` refused any target
without an independently prepared row in
`research/axis-a/expected-statements.csv` — the eight `demont` targets have no
such row — so it labelled a closed run `Residual` and never reached a verdict.
The verdict it would have printed is produced by
`tools/w1_hol_capture.ml`'s `report_structured`, which already reports both
digests:

```
===VERDICT=== status=checked theorem=%s conclusion_sha256=%s hyp=%d frees=%d axiom_mask=%s object_sha256=%s
```

The separate XCII.552 verdict capture printed only
`status=checked theorem=… hyp=0 frees=0 axiom_mask=1,2,3` because it used its own
printer (`.bench/xcii552/verify/capture.ml:68`), not `report_structured`. That
read-out has been retired in favour of the standard path; it is not needed for a
verdict.

Changes, all in `tools/sealed_capture.sh` and the new helper:

1. **`--sealed-manifest <json>`** (default
   `research/sealed/population2/harness-manifest.json`). An override is an
   explicit caller input, like `--object`; the default is the committed
   population-2 seal, and the manifest digest is recorded in `manifest.txt`.
2. **Object path fallback.** If neither `--object` nor
   `research/axis-a/artifact-bindings.csv` supplies a path, the frozen
   `object_path` of a manifest task is used (resolved relative to the manifest).
   A target in neither place keeps the old `no artifact binding` refusal.
3. **In-process conclusion derivation.** If the target has no
   `expected-statements.csv` row, the manifest is consulted through
   `tools/sealed_capture_binding.sh lookup`, which returns the frozen object and
   query digests and refuses (exit 4) when the task is absent or the supplied
   statement does not hash to the sealed query. The driver then emits the
   `--derive-expected` computation *inside the unit that applies the tactic*:

   ```ocaml
   Printf.printf "===EXPECTED=== %s\n" (sha256_hex (canon (string_of_term capture_goal)));;
   ```

   The adjudicator's `--conclusion-sha256` is the value extracted from that same
   transcript **after** the proof attempt; `--object-sha256` is the manifest's
   frozen object digest. No second capture, no side channel: the verdict is
   printed by the run that applies the tactic.
4. **Unchanged refusal.** A target in neither `expected-statements.csv` nor the
   manifest still exits 4 with the historic sentence
   “no independently prepared expected statement digest for …”, now followed by
   the manifest detail. A wrong query is refused with
   “query sha256 … does not match the sealed query …”.
5. **`--plan-only`** resolves and prints the binding without compiling or
   running; the tests use it.
6. **Manifest.** `manifest.txt` now records `expected_statement_source`, and for
   the derived path appends the sealed-manifest digest, the frozen query digest
   and the derived conclusion digest after the run. `expected_statement_sha256`
   is omitted rather than written empty when no digest is pre-bound.

`src/**` and the adjudicator are unchanged: the driver now supplies the digests
the adjudicator already required. The fail-open lint gate pins the capture
driver's annotated handler by line; the XCII.554 insertions moved it from 425 to
503, and `tests/xcii232_lint_gate.rs` records the shift with its reason. The site
and its reason are unchanged.

## 3. The kernel run — standard path, one run

The tactic is the emitted partial candidate from `target/debug/emit`:

```
$ TEKMERION_PARTIAL=1 target/debug/emit \
    --object .bench/s2n-bignum/arm/p256/bignum_demont_p256.o \
    --query research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
    --theorem BIGNUM_DEMONT_P256_CORRECT --op demont_p256 --mode partial \
    --out .bench/xcii554/p256.tactic
wrote .bench/xcii554/p256.tactic mode=partial task=BIGNUM_DEMONT_P256_CORRECT accumulate=[1, …, 36] bytes=1681
sha256 f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638
```

The standard path was then run once (`tools/cap.sh --timeout 600 3G`):

```
$ tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
    --task arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT --arch arm \
    --statement research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
    --library-dir .bench/xcii34/gen \
    --answer .bench/xcii554/p256.tactic \
    --cap 3G --timeout 600 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii554/capture
```

No `--object` and no `--expected-statements` override were supplied: the object
path and both digests come from the sealed manifest. The resolved binding
(`--plan-only`, a separate no-kernel invocation of the same resolution code):

```
===CAPTURE PLAN===
task=arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
arch=arm
statement=/mnt/1tb_kingston/Tekmerion/research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt sha256=03917cf54006c80d628827777c3d3faea3adad709789579b0466bf454aab668f
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_demont_p256.o sha256=0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808
expected_source=sealed-manifest (conclusion derived in capture)
expected_statement_sha256=derive-in-capture
manifest_statement_sha256=03917cf54006c80d628827777c3d3faea3adad709789579b0466bf454aab668f
sealed_manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/population2/harness-manifest.json
expected_object_sha256=0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808
===END PLAN===
```

The kernel transcript (`.bench/xcii554/capture/verdict.transcript`, 22093 lines,
787703 bytes) contains one `===EXPECTED===` line, one `===VERDICT===` line and
zero `===TACTIC EXCEPTION===` lines. Verbatim tail:

```
===EXPECTED=== f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc
...
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P256_CORRECT conclusion_sha256=f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2003120 rc=0 sampled_group_peak_rss_kb=187952 max_process_vmhwm_kb=187952
```

The rendered output exceeded the terminal tool's display cap, so the driver's
own trailing `sealed: ADMITTED` line was not retained in a quote I can present;
the decisive verdict line above is from the run itself. The driver's final
adjudication step was re-executed deterministically on the same transcript and
the same `answer.fed` bytes (no kernel, no second proof):

```
$ target/debug/adjudicate --theorem BIGNUM_DEMONT_P256_CORRECT \
    --conclusion-sha256 f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc \
    --object-sha256 0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808 \
    --answer .bench/xcii554/capture/answer.fed \
    --answer-digest f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638 \
    --transcript .bench/xcii554/capture/verdict.transcript --exit-code 0 \
    --source arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
CheckedVerdict theorem=BIGNUM_DEMONT_P256_CORRECT conclusion_sha256=f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc answer_sha256=f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638 object_sha256=0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
rc=0
```

So the **standard** path yields `CheckedVerdict` with
`conclusion_sha256=f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc`
and
`object_sha256=0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808`,
`hyp=0`, `frees=0`, `mask=[1,2,3]`. The manifest annotation records the derived
digest next to the frozen ones:

```
expected_statement_source=sealed-manifest (conclusion derived in capture)
sealed_manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/population2/harness-manifest.json sha256=6d345fab10b63ec9092a089fcb64b6db2462663258aa887c8a76ebdc3ad48919
sealed_manifest_statement_sha256=03917cf54006c80d628827777c3d3faea3adad709789579b0466bf454aab668f
expected_statement_sha256=f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc
```

(The archived run's `manifest.txt` repeats the `expected_statement_source` line
once; the duplicate append was removed after the run without changing any
digest, the verdict, or the admission path.)

No second target was run and the single kernel run did not refuse.

## 4. Tests

`tests/sealed_capture_binding_test.sh` (fixture manifest, no compile, no kernel;
fixture digests vary per run, reproduced with short prefixes):

```
PASS lookup: present target exits 0
PASS lookup: reports expected_source=manifest
PASS lookup: reports derive_expected=1
PASS lookup: reports object_sha256=5f8ac73f…
PASS lookup: reports statement_sha256=b42f10dd…
PASS lookup: reports query_verified=yes
PASS lookup: no --query still binds
PASS lookup: absent target refuses with 4
PASS lookup: absent target names the missing entry
PASS lookup: wrong query refuses with 4
PASS lookup: wrong query is named
PASS extract: one digest is returned
PASS extract: no marker refuses with 4
PASS extract: two distinct digests refuse with 4
PASS standard path: manifest target plans
PASS standard path: plan reports expected_source=sealed-manifest
PASS standard path: plan reports expected_statement_sha256=derive-in-capture
PASS standard path: plan reports manifest_statement_sha256=b42f10dd…
PASS standard path: plan reports expected_object_sha256=5f8ac73f…
PASS standard path: unknown target refuses with 4
PASS standard path: refusal names both sources
PASS driver: derives in the tactic-applying unit
PASS driver: keeps the structured verdict producer
PASS driver: extracts the derived digest from its own transcript
sealed_capture_binding_test: failures=0
```

The test therefore covers: the standard path derives and binds a sealed target
(fixture manifest), refuses when no digest is derivable, refuses a statement that
is not the sealed query, and requires the verdict path to read the digest from
its own transcript rather than a side-channel capture.

Real-manifest controls (no kernel):

* wrong query for `arm.bignum_demont_p256` → exit 4:
  `sealed-binding: query sha256 00c77ea4… does not match the sealed query 03917cf5…`
* `arm.bignum_madd` (present in `expected-statements.csv` and
  `artifact-bindings.csv`) → `expected_source=expected-statements.csv`,
  `expected_statement_sha256=de78735c…`, `expected_object_sha256=efbcd67b…`.
  The existing CSV path is unchanged.

The fail-open lint gate, after updating its pinned line:

```
$ tools/cap.sh --timeout 900 8G -- cargo test --offline --test xcii232_lint_gate
running 6 tests
test a_shell_allowance_needs_a_nonempty_inline_reason ... ok
test empty_and_whitespace_only_input_fail_closed ... ok
test scan_tree_attributes_files_and_fails_closed_on_empty_or_missing_input ... ok
test the_evidence_path_is_gated_on_allowed_with_reason_or_reported ... ok
test check_claims_pins_the_xcii216_true_count_of_five ... ok
test check_claims_accepts_the_true_count_and_rejects_a_wrong_one ... ok
test result: ok. 6 passed; 0 failed; …
cap.sh: group=2005360 rc=0 sampled_group_peak_rss_kb=650368 max_process_vmhwm_kb=453028
```

## 5. The boundary

* **The p256 verdict does not seal p256.** The ARM ranges were matched against
  the hand proofs (§1). The target is `development-exposed`; the CheckedVerdict
  shows that the evidence path now works for the Montgomery route, not that the
  answer was independently synthesised.
* **The derived digest is not an independently prepared digest.** It binds the
  verdict to the supplied query — the statement must hash to the manifest's
  frozen query digest, and the unit computes the conclusion digest from the very
  `capture_goal` it proves — but the digest is computed in the same process as
  the answer. That is weaker than the `expected-statements.csv` path, which is
  prepared independently. This receipt presents it as such.
* **It cannot become an axis-a observation by accident.**
  `tools/bound_observation_from_capture.py` still refuses when
  `expected-statements.csv` has no row for the task (“refusing: no
  expected-statement digest for …”), so the derived path does not enter the
  admitted observation index. The target stays development-exposed and outside
  the sealed claim set.
* **x86 is unknown and unchecked.** No x86 target was kernel-checked, and the
  ledger does not call any of them clean.
* No `MachineSemanticCertified`, no benchmark row, no sealed claim. Only the
  single `CheckedVerdict` above, scoped to its object and the stamped prelude.

## 6. Working tree

`git status --short` at the end of the task:

```
 M TODO.md
 M tests/xcii232_lint_gate.rs
 M tools/sealed_capture.sh
?? research/axis-a/construction-exposure.json
?? research/axis-a/construction-exposure.md
?? research/receipts/xcii554-exposure-standard-verdict.md
?? tests/sealed_capture_binding_test.sh
?? tools/sealed_capture_binding.sh
```

(`TODO.md` was already modified before the task started; it was not touched.
`.bench/xcii554/**` is git-ignored scratch for the run.)

## 7. Reproduction

```
# binding resolution, no kernel
tools/sealed_capture.sh \
  --task arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT --arch arm \
  --statement research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
  --library-dir .bench/xcii34/gen --answer .bench/xcii554/p256.tactic \
  --plan-only

# the single kernel run (3 G, 600 s; one process)
tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
  --task arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT --arch arm \
  --statement research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
  --library-dir .bench/xcii34/gen \
  --answer .bench/xcii554/p256.tactic \
  --cap 3G --timeout 600 --workdir .bench/xcii554/capture

# tests
tests/sealed_capture_binding_test.sh
python3 -m json.tool research/axis-a/construction-exposure.json >/dev/null
```
