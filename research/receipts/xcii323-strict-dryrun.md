# XCII.323 — strict certification on the `muladd_const` route and the observed-analogue dry run

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created).
- **Tickets:** T11.53.3.2 and T11.53.9.3.
- **Target:** the development-exposed analogue `x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT` only.
  **No sealed target was constructed, read or probed** (binding no-probe rule,
  `research/protocols/tekmerion-sealed.md` §13). The 12 sealed targets and the manifest are
  unchanged.

## 0. Scope

This is an **exposed-analogue dry run**. It demonstrates that the primary endpoint
`strict_certified_invariant_count` is reachable **outside `madd`**, on the decoded
`muladd_const` route, and that its noop control fires. It covers the **S2/muladd10 stratum
only**. The sealed pilot is **still not run**; S3/S4 analogues are still required before the
dry-run gate is satisfied for every targeted stratum. A muladd10 strict count of 6 is a
reachability result on a development analogue, not a sealed-pilot result and not independent
synthesis.

## 1. Resource check before the runs

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          82          12           0          31          43
Swap:            125         106          19
```

`available` 43 GB ≥ 3 × the 12 G cap (36 GB); disk 128 GB free on the project volume. No cap
fired. The full sequence is packaged in `tools/xcii323_strict_dryrun.sh`; the decisive commands
below are the driver's steps, recorded verbatim from its log.

## 2. Strict wrapper on the `muladd_const` route

`src/tools/emit.rs`, `VarArith::MulAddConst` branch of `build_short`: both the `--mode partial`
and the default `--mode answer` returns now apply `strict_cert_wrap(&tactic)` before returning.
The wrapping is not gated on a task id and touches no other route. `strict_cert_wrap` returns
the tactic unchanged when `TEKMERION_STRICT_CERT` is unset, so default emission is byte-
identical.

`src/tools/certificate.rs`, `build_answer_ledger` gained an explicit `AnswerRoute` token. The
x86 emitter derives it from the **decoded** `info.spec.conclusion`
(`Conclusion::VariableArith { form: MulAddConst, .. }`), never from the benchmark task id. The
decoded route produces five additional records sharing the artifact digest and strict flag, in
fixed order:

| obligation | provenance | certificate |
| --- | --- | --- |
| `entry-base` | `templated` | `entry-base` |
| `forward-fold` | `certified-template` | `MULADD_FOLD_N` |
| `backward-step` | `templated` | `backward-step` |
| `exit-split` | `templated` | `exit-split` |
| `zero-trip` | `templated` | `zero-trip` |

`zero-trip` stays `Templated`: the emitted zero-trip branch carries no genuinely discovered
ghost that would justify `TemplatedWithDiscoveredGhost`. No schema bump and no new provenance
token.

## 3. Strict-off goldens (byte-identical to the committed goldens)

```
$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out …/arm_add.answer
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out …/arm_madd.answer
$ target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out …/x86_add.answer
$ target/debug/emit_x86 --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o \
    --query /tmp/muladd10.query --theorem BIGNUM_MULADD10_CORRECT --op muladd10 \
    --mode answer --out …/x86_muladd10.answer
GOLDEN arm_add        bytes=29473  sha256=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14
GOLDEN arm_madd       bytes=123653 sha256=f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05
GOLDEN x86_add        bytes=25663  sha256=2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d
GOLDEN x86_muladd10   bytes=5760   sha256=9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8
```

All four match the acceptance goldens (`29473`/`8daa5155…`, `123653`/`f6397ed4…`,
`25663`/`2b098f22…`, `5760`/`9c605873…`).

## 4. Strict-on and noop-control emission

```
$ TEKMERION_STRICT_CERT=1 target/debug/emit_x86 --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o \
    --query /tmp/muladd10.query --theorem BIGNUM_MULADD10_CORRECT --op muladd10 --mode answer \
    --out …/x86_muladd10.strict.answer --certificates-out …/x86_muladd10.strict.certs.json
$ TEKMERION_STRICT_CERT=1 TEKMERION_BREAK_CERT=noop target/debug/emit_x86 … \
    --out …/x86_muladd10.noop.answer --certificates-out …/x86_muladd10.noop.certs.json
EMIT strict bytes=5774 sha256=4e4da108aa1d43117142568d448d8bfa58b64fe962eb5e31ef3c2326d5c0f0c1 THEN_NO_TAC=1
EMIT noop   bytes=184  sha256=61b579da943351fd2310cfbef8c0901de6ac094222049ea2ff8f9cd4af9cbc52 THEN_NO_TAC=1
```

Verbatim route lines from the strict emit:

```
ROUTE_REASON reason=variable-arith form=muladd_const phases=1 direction=up counter=R8 head=0x11 test=0x29 ret=0x31
ROUTE_REASON reason=principal-loop principal=0 head=0x11 tail=0x2c test=0x29 counter=R8 direction=up carry=RDX:adc(["RCX", "RDX"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x11 tail=0x2c test=0x29 counter=R8 dir=up loads=1 base=None
ROUTE_REASON reason=multitail-exits form=muladd_const stated=0x31 decoded=0x31
ROUTE_REASON reason=muladd_const-partial counter=R8 base=RSI stride=8 multiplier=10 mult_reg=R9 carry=RCX addend=RDX result_reg=RAX exit=0x31 head=0x11 test=0x29 invariant=\i s. read RDI s = word k /\ read RSI s = z /\ read R9 s = word 10 /\ read R8 s = word i /\ 2 EXP (64 * i) * val(read RCX s) + bignum_from_memory(z,i) s = 10 * lowdigits n i + d /\ bignum_from_memory(word_add z (word (8 * i)),k - i) s = highdigits n i
ANSWER_CLOSED form=muladd_const counter=R8 base=RSI stride=8 multiplier=10 mult_reg=R9 carry=RCX addend=RDX result_reg=RAX writes=1
```

The noop answer is exactly `((ALL_TAC) THEN NO_TAC) g` inside the emitted wrapper; the strict
answer ends `…)) THEN NO_TAC) g` (its parenthesised core is the decoded close).

Both emit ledgers have **6 records, all `strict:true`** (arithmetic-close + the five
obligations, all `pending` before capture). The `task` field is `BIGNUM_MULADD10_CORRECT`
because the object-driven build uses the theorem name as a synthetic label; it is not a
benchmark task id.

## 5. Observed strict ledger through the real capture

The expected conclusion digest is derived from the **specification statement**, not from the
candidate:

```
$ tools/sealed_capture.sh --task x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT --arch x86 \
    --statement /tmp/muladd10.query --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o --derive-expected … 
===EXPECTED=== 3a8adf1b03d4ec5abac4f0aeef9fb793f4535d1647fad1c94ffa1382499327e3
```

`research/axis-a/expected-statements.csv` has no muladd10 row, so a **temporary one-row CSV**
(`/tmp/x323/expected-muladd10.csv`) supplied that expected digest for this task. It is derived
from the statement, not from the candidate. The artifact binding already exists in
`research/axis-a/artifact-bindings.csv`.

Strict run (`tools/sealed_capture.sh … --answer …/x86_muladd10.strict.answer`), kernel rc 0,
adjudicator admitted:

```
===VERDICT=== status=checked theorem=BIGNUM_MULADD10_CORRECT conclusion_sha256=3a8adf1b03d4ec5abac4f0aeef9fb793f4535d1647fad1c94ffa1382499327e3 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=df6094493414a2d1326d48a9fbd98054c72a3a987f83191dacadf6c4b419b117
===RESIDUAL===
===CLOSED===
===END===
CheckedVerdict theorem=BIGNUM_MULADD10_CORRECT … answer_sha256=4e4da108aa1d… hyp=0 frees=0 mask=[1, 2, 3]
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

Noop control run: kernel rc 0, the strict tail raises, adjudicator rejects (rc 1):

```
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
===END===
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The transcripts were then adjudicated by the real `capture_outcome` classifier:

```
$ target/debug/capture_outcome classify --transcript …/strict/verdict.transcript --exit-code 0 \
    --problem aaaa… --attempt bbbb… --adjudicate-exit 0 --adjudicator-log …/strict.adj.log \
    --ledger-in …/x86_muladd10.strict.certs.json \
    --observed-out research/sealed/dryrun/x86.bignum_muladd10.strict.observed.json
{"outcome":"Closed", … "theorem":"BIGNUM_MULADD10_CORRECT","adjudicated":true}
CERTIFICATE_LEDGER records=6 strict_closed=6 strict_failed=0

$ target/debug/capture_outcome classify --transcript …/noop/verdict.transcript --exit-code 0 \
    --problem aaaa… --attempt bbbb… --adjudicate-exit 1 --adjudicator-log …/noop.adj.log \
    --ledger-in …/x86_muladd10.noop.certs.json \
    --observed-out research/sealed/dryrun/x86.bignum_muladd10.noop.observed.json
{"outcome":"TacticFailed", … "reason":"Failure(\"NO_TAC\")"}
CERTIFICATE_LEDGER records=6 strict_closed=0 strict_failed=6
```

(The `--problem`/`--attempt` values are 64-hex placeholders for this dry run; the classify path
validates only their digest shape and the ledger adjudication does not use them.)

Observed ledger counts:

| ledger | records | strict_closed | strict_failed |
| --- | ---: | ---: | ---: |
| `research/sealed/dryrun/x86.bignum_muladd10.strict.observed.json` | 6 | **6** | 0 |
| `research/sealed/dryrun/x86.bignum_muladd10.noop.observed.json` | 6 | 0 | **6** |

## 6. Endpoint counter

```
$ python3 tools/strict_endpoint.py --self-test
self-test ok: 10 cases
$ python3 tools/strict_endpoint.py --target x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT \
    --ledger research/sealed/dryrun/x86.bignum_muladd10.strict.observed.json \
    --control-ledger research/sealed/dryrun/x86.bignum_muladd10.noop.observed.json
TARGET x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT
STRICT_CERTIFIED_INVARIANTS 6
CONTROL_FIRES yes
# exit code 0
```

The endpoint is non-zero outside `madd` and the control fires, so the strict count is a
result rather than a fail-open artifact.

## 7. Tests and lint

```
$ tools/cap.sh 12G -- cargo test --offline
# rc=0; 183 `test result: ok` blocks; first block: 528 passed; 0 failed
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
# rc=0, clean
$ tools/cap.sh 12G -- cargo test --offline --test xcii228_sealed_freeze
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

New unit tests: `muladd_const_route_has_six_strict_records_and_round_trips` (6 records, all
strict, same digest, byte-identical round-trip) and
`a_task_id_alone_does_not_select_the_muladd_route` (a muladd task id with `AnswerRoute::Generic`
gets only the arithmetic close, proving classification is by route, not id).

## 8. Re-freeze

The release engine changed (both `emit` and `emit_x86`). The superseded freeze is preserved as
`research/sealed/frozen-superseded-8a552a3.json`; the new `frozen.json` sha256 is
`c78af15e81a1fabd62defea5b2234cb4a0be2ba7e998c539d2ea824d18ce5fc9`. Full detail is appended to
`research/receipts/xcii293-refreeze.md` (XCII.323 section):

| | superseded (XCII.322) | new (XCII.323) |
| --- | --- | --- |
| `emit` | `c6fe646e008e…` | `433456bfec94…` |
| `emit_x86` | `61c6a05fcf77…` | `056adc35c2dc…` |

`manifest_sha256` remains `4437f90f…`; `egress: unverified`.

## 9. Endpoint status

`research/sealed/endpoint.json` status is now `reachable-arithmetic-close-and-muladd-const`,
with a note naming the two dry-run ledgers and the fact that strict certification now wraps the
decoded `muladd_const` close. `primary_endpoint`, `baseline_arm`, `success_criterion`, the 12
targets, the strata and the manifest hash are unchanged.

## 10. Correction — the forward-fold is not `MULADD_FOLD_N` (XCII.333)

This section is append-only and corrects the provenance table in §3. It does not change any
emitted byte, any observed adjudication, or the fact that the six records are `strict-closed` with a
control that fires.

XCII.320 §2 records, verbatim:

> The kernel-checked fold `MULADD_FOLD_N` (`tools/muladd_check.ml`, XCII.317) is **not** used by
> this closure: the forward step is proved by the per-limb congruence instead. The helper block
> that the emitter still emits is a comment, so the emitted tactic is self-contained.

The §3 table nevertheless labelled

| obligation | provenance | certificate |
| --- | --- | --- |
| `forward-fold` | `certified-template` | `MULADD_FOLD_N` |

**That label is wrong.** Corrected row:

| obligation | provenance | certificate | what actually closed it |
| --- | --- | --- | --- |
| `forward-fold` | `templated` | `per-limb congruence` | the decoded per-limb digit/carry identity, retained through `X86_ACCSIM_TAC` and closed with `CONG_IMP_EQ` / `NUMBER_RULE` (XCII.320 §3 stage B) |

Consequences:

- The XCII.323 strict ledger's honest construction breakdown is
  `certified-template=1` (the `arithmetic-close` record) and `templated=5` (entry-base,
  **forward-fold**, backward-step, exit-split, zero-trip), not the `2 / 4` the emitted ledger
  carries. The XCII.332 endpoint prints the ledger as written; the correction is recorded here
  until the emitter's label is fixed (T11.54.1.1).
- No claim that "the general fold theorem closed the loop" is supported by this receipt. The fold
  is a checked library theorem (XCII.317) and the helper block is emitted as a comment, but it was
  not applied by the successful closure.
- The observed ledger remains the historical record of what the emitter wrote. It is not rewritten;
  the source label in `src/tools/certificate.rs` will be corrected and the ledger rebound on the
  next build (memory-gated).
