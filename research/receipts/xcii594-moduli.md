# XCII.594 — supplying the benchmark group moduli and integrating the six `mod` closes (+6 coverage)

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `7597895` (not switched; no commit, push, or tag)
- **Deliverable:** the seven `mod` targets from
  `research/experiments/xcii591/emission-census.csv` whose emitted answers
  reference the group moduli `m_25519`, `n_256k1`, `n_sm2` (absent from the
  approved `x25_defs`, which supplies only the field primes `p_*`). Supply the
  constants through the sanctioned additive-module mechanism, kernel-check each
  once, and integrate every `status=checked` with `hyp=0`/`frees=0`/mask
  `1,2,3` exactly as XCII.592/593 did.
- **Result in one line:** **6 of 7 close and are integrated**; the seventh
  (`arm.bignum_mod_m25519`) still refuses at compile on the pre-existing
  dangling-`THEN` emitter defect, not on a missing constant. Coverage is
  **272 / 898 (30.29%)**.
- **Scope:** +6 coverage, no synthesis claim. Every target is
  **development-exposed** (`research/axis-a/disclosed-development-allowlist.json`);
  no sealed claim is made.

## 0. Resource record

Before the captures (`free -g`): **95 GB available** RAM (≫ 3 × the 3 G capture
cap), 74 GB free, 40 GB free disk. Each capture ran in its own
`tools/cap.sh --timeout 900 3G` process group, one process at a time, `-j1`. The
official evaluator and the replays each ran under `12G`. No cap fired. The
largest capture group peak was `308312` KB (`x86.bignum_mod_m25519_4`); the
largest replay peak was `308196` KB.

## 1. Constant derivations — permitted sources only

Each value is reconstructed from the routine's **own constant loading** in
`.bench/s2n-bignum/{arm,x86}/**/bignum_mod_*.S` (permitted), with the benchmark
`query` text confirming which symbol each routine reduces by. The derivation
script is `.bench/xcii594/derive_module.py`; its machine-readable record is
`.bench/xcii594/derivation.json`, mirrored in
`research/experiments/xcii594/constant-derivation.csv`. Limbs are little-endian.

| constant | value (hex) | ARM limbs (n0..n3) | x86 cross-check |
|---|---|---|---|
| `m_25519` | `0x80000000000000000000000000000000A6F7CEF517BCE6B2C09318D2E7AE9F68` | `C09318D2E7AE9F68 A6F7CEF517BCE6B2 0000000000000000 8000000000000000` | x86 loads the value directly (same four limbs) |
| `n_256k1` | `0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141` | `BFD25E8CD0364141 BAAEDCE6AF48A03B FFFFFFFFFFFFFFFE FFFFFFFFFFFFFFFF` | x86 loads `2^256 − n` = `402DA1732FC9BEBF 4551231950B75FC4 0000000000000001 0000000000000000` |
| `n_sm2` | `0xFFFFFFFEFFFFFFFFFFFFFFFFFFFFFFFF7203DF6B21C6052B53BBF40939D54123` | `53BBF40939D54123 7203DF6B21C6052B FFFFFFFFFFFFFFFF FFFFFFFEFFFFFFFF` | x86 loads `2^256 − n` = `AC440BF6C62ABEDD 8DFC2094DE39FAD4 0000000000000000 0000000100000000` |

Why each is the benchmark's value:

- **`m_25519`.** `arm/curve25519/bignum_mod_m25519_4.S` loads `n0`/`n1` with
  `movbig` and `n3 = 0x8000000000000000`, leaving `n2 = 0` (used as `xzr` in
  the subtraction). Its header says "the full group order, 8 * the standard
  basepoint order"; the reconstructed value is exactly
  `8·(2^252 + 27742317777372353535851937790883648493)`. The x86 routine loads
  the same four limbs directly.
- **`n_256k1`.** `arm/secp256k1/bignum_mod_n256k1_4.S` loads `n0`/`n1` with
  `movbig`, `n2 = 0xFFFFFFFFFFFFFFFE`, and word 3 as all ones (its subtraction
  is `adcs n3, d3, xzr`, asserted by the script). The x86 routine loads
  `2^256 − n_256k1`, which sums with the ARM value to exactly `2^256`.
- **`n_sm2`.** `arm/sm2/bignum_mod_nsm2_4.S` loads `n0`/`n1`, word 2 as all
  ones (`adcs n2, d2, xzr`), and `n3 = 0xFFFFFFFEFFFFFFFF`. The x86 routine
  loads `2^256 − n_sm2`; the two encodings sum to `2^256`.

**`m_25519_4` is not defined.** It occurs **zero** times in
`.bench/problems.json`, in all seven `xcii591` queries, and in all seven emitted
answers: every target names `m_25519`. There is therefore no permitted source
for a distinct `m_25519_4`, and none is needed. This is recorded in
`derivation.json` under `m_25519_4`.

## 2. The additive module and the scratch library

Tracked module: **`tools/x25_moduli_extra.ml`** (sha256
`2a8fcb93c61a83c780dde2d9797d08c4075ffd8949dc3baa4b592ef42ac3d63b`) — three
`new_definition` facts, `m_25519`, `n_256k1`, `n_sm2`, each the hex value above.
No theorem about them is claimed.

Build step: `.bench/xcii594/build_gen.sh` (git-ignored scratch, the documented
`--extra-module` mechanism of XCII.581/587). It symlinks the **unchanged**
approved `x25_prelude_{arm,x86}` and `x25_defs` from `.bench/xcii34/gen` into
`.bench/xcii594/gen` and compiles only the additive module under `cap.sh 3G`:

```
library=x25_prelude_arm.cmx sha256=77c42eedb91bc00e3173175ea7e05cfd7e309d888d6ffca48001477e84803a5f
library=x25_prelude_x86.cmx sha256=8c775dd402cd8f5d93c3c8623f72170f2f571e1dd2cc277b8c6bca66596e0484
library=x25_defs.cmx        sha256=e78b3c4b9717163192200a94b2e63f357f1dd85f1014ec672da761e6ee6f3405
helper_library=x25_moduli_extra.ml  sha256=2a8fcb93c61a83c780dde2d9797d08c4075ffd8949dc3baa4b592ef42ac3d63b
helper_library=x25_moduli_extra.cmi sha256=18be10db7e38a3afdb6d85fdd22795ec1dfa61e0573860664a0e72dfd63a4be8
helper_library=x25_moduli_extra.cmx sha256=406bf2004a150b65d17bf3bfc1f623c5ca6c4d7652e1300017dd10c1879d6db8
```

Compiler line (`cap.sh: group=355762 rc=0 sampled_group_peak_rss_kb=30392`):

```
cap.sh 3G -- ocamlopt.byte -pp "$PP" -I "$HOL" -I "$GEN" -I +unix -c x25_moduli_extra.ml
```

**Environment distinction (required).** This module is only for our **local
capture**; the approved library is unmodified and its digests above are the
frozen ones. The **official evaluator** runs in the benchmark environment, whose
template already defines `m_25519` / `n_256k1` / `n_sm2`; the additive module is
**not** used there.

## 3. Kernel capture (one per target, no retry)

Each capture: `tools/sealed_capture.sh` under `tools/cap.sh --timeout 900 3G`,
absolute `--workdir` `.bench/xcii594/workdirs/<task>`, matching `--exec-ctor`
(`ARM_MK_EXEC_RULE` for ARM, `X86_MK_CORE_EXEC_RULE` for x86),
`--library-dir .bench/xcii594/gen --extra-module x25_moduli_extra`, with the
scratch sealed manifest `.bench/xcii594/capture-manifest.json` supplying the
object/query digests and the conclusion derived in-process. No target was
retried.

| # | task | outcome | conclusion sha256 / residual | cap peak (KB) |
|---:|---|---|---|---:|
| 1 | `arm.bignum_mod_m25519` | **refused (compile)** | `File "sealed.ml", line 1021, characters 2-6: Parse error: [expr] expected after 'THEN' (in [expr])` | 31668 |
| 2 | `arm.bignum_mod_m25519_4` | **checked** | `da20e7545762f38d1560e8de7aa01bfcb9b22bf83a959bf20149c87cb006e30c`, hyp 0, frees 0, mask 1,2,3 | 175988 |
| 3 | `arm.bignum_mod_n256k1_4` | **checked** | `6b1074209701bb16361b7cfc7a44203210267cae5b8595ac2dd91852751e7c35`, hyp 0, frees 0, mask 1,2,3 | 160928 |
| 4 | `arm.bignum_mod_nsm2_4` | **checked** | `d6c8d1b118a867350b59ded5ac01716d963f255a9dba02a6f5d1d12fa8eefce6`, hyp 0, frees 0, mask 1,2,3 | 161028 |
| 5 | `x86.bignum_mod_m25519_4` | **checked** | `dd0838534edac476e5f4d53f2d6c9a15275c09ce781e3a38510085acf494eb27`, hyp 0, frees 0, mask 1,2,3 | 308312 |
| 6 | `x86.bignum_mod_n256k1_4` | **checked** | `7cd5e423abb977248558242860b849496db69e1741544eef46f0b3c31e38a55b`, hyp 0, frees 0, mask 1,2,3 | 307932 |
| 7 | `x86.bignum_mod_nsm2_4` | **checked** | `27c9b251d38b44277a6b267b1a5e515ee0f1ba9d0c7d2c977a50bee094b21d2e`, hyp 0, frees 0, mask 1,2,3 | 306976 |

The machine table (answer digests, expected digests, peaks) is
`research/experiments/xcii594/capture-verdicts.csv`, generated from
`.bench/xcii594/captures.json`; raw logs are
`.bench/xcii594/captures/<task>.log`.

**Target 1 is not a constant failure.** The `arm.bignum_mod_m25519` answer
carries the same dangling `THEN` that XCII.591 and XCII.593 recorded; it fails
in the preprocessor before any name is resolved, so supplying `m_25519` cannot
admit it. It is recorded and left unsupported, not retried.

## 4. Integration of the six checked closes

Exposure: **development-exposed**; this is not a sealed evaluation.

### 4.1 Binding rows (append-only)

`research/axis-a/expected-statements.csv` and
`research/axis-a/artifact-bindings.csv` each gained six CRLF rows, derived by
`.bench/xcii594/append_bindings.py` from the capture log (`===EXPECTED===`
must equal the verdict `conclusion_sha256`) and the workdir manifest's
`object=`/`statement=` lines. Nothing typed.

### 4.2 Official evaluator (one unmodified run)

From the unmodified `.bench/s2n-bignum-bench/`, the six `answer.fed` byte
streams were staged at `work-xcii594/<task>/answer.txt` (digest re-asserted
against the captures) and evaluated with `num_cores=1`:

```
$ tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii594 1
… six …: syntactic check PASSED
eval-20261213_173037
cap.sh: group=372386 rc=0 sampled_group_peak_rss_kb=301100 …

$ tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_173037 1
… six ml_files_* units compiled and run one at a time …
cap.sh: group=372918 rc=0 sampled_group_peak_rss_kb=802252 max_process_vmhwm_kb=743540
```

| task | judge | `run.errlog` | `PROFILE` |
|---|---|---:|---|
| `arm.bignum_mod_m25519_4` | `OK` | 0 B | `0.310 OK` |
| `arm.bignum_mod_n256k1_4` | `OK` | 0 B | `0.296 OK` |
| `arm.bignum_mod_nsm2_4` | `OK` | 0 B | `0.306 OK` |
| `x86.bignum_mod_m25519_4` | `OK` | 0 B | `0.498 OK` |
| `x86.bignum_mod_n256k1_4` | `OK` | 0 B | `0.495 OK` |
| `x86.bignum_mod_nsm2_4` | `OK` | 0 B | `0.499 OK` |

**Verdict `OK` ×6**, exit `0`, no cap fired. Recorded per target in
`research/receipts/xcii594-official-eval-<arch>-<op>.{csv,md}` (frozen
`Problem,Verdict` format).

### 4.3 Dependency-closed replay (one chunk per target, 12G / 3600 s)

Because the brief forbids opening a human proof, the replay module is built
from **permitted sources only** (`.bench/xcii594/gen_x594.py`): the machine code
comes from the object with `define_from_elf` (+ `define_trimmed` and the
matching exec constructor for x86), exactly as `tools/sealed_capture.sh` builds
the sealed unit; the goal is the benchmark query; the moduli are the receipted
definitions. The answer is inserted verbatim as `x594_tac`. The cheated
`ml_files` corpus is never loaded. A local copy of the harness logic
(`.bench/xcii594/run_chunk.sh`) keeps all writes inside `.bench/xcii594/**`.

| task | chunk | PASS | nhyps | nfrees | registry | axioms | wall (s) | cap peak (KB) |
|---|---|---|---:|---:|---:|---:|---:|---:|
| `arm.bignum_mod_m25519_4` | `x594m255194` | `1,2,3` | 0 | 0 | 3 | 3 | 0.454816 | 175092 |
| `arm.bignum_mod_n256k1_4` | `x594n256k14` | `1,2,3` | 0 | 0 | 3 | 3 | 0.461487 | 169816 |
| `arm.bignum_mod_nsm2_4` | `x594nsm24` | `1,2,3` | 0 | 0 | 3 | 3 | 0.453996 | 175372 |
| `x86.bignum_mod_m25519_4` | `x594xm255194` | `1,2,3` | 0 | 0 | 3 | 3 | 0.510206 | 307664 |
| `x86.bignum_mod_n256k1_4` | `x594xn256k14` | `1,2,3` | 0 | 0 | 3 | 3 | 0.513942 | 308196 |
| `x86.bignum_mod_nsm2_4` | `x594xnsm24` | `1,2,3` | 0 | 0 | 3 | 3 | 0.523642 | 307472 |

Per-target receipts: `research/receipts/xcii594-<arch>-<op>-replay.md`. The
replay ledger `research/receipts/xcii25-dependency-closed-replay.json` grows
**266 → 272** (new key `xcii594_extension`); every pre-existing row is
byte-identical. Before `5a0250728f6445b4d624de532bff0045f3275cec468086456ef43209c42bb22d`,
after `f10f6514bed865a6779d72c2168336f16b14e1f7e4fe39fd7a6d0e63388d6ad1`.

### 4.4 Provenance — measured

`python3 .bench/verify-xcii65/measure.py <answer.fed> <upstream proof>` (the
token-overlap audit, mechanical; no proof text informed any answer):

| task | body | token_lcs | lcs_coverage | class |
|---|---:|---:|---:|---|
| `arm.bignum_mod_m25519_4` | 244 | 218 | 0.893443 | `mixed` |
| `arm.bignum_mod_n256k1_4` | 245 | 217 | 0.885714 | `mixed` |
| `arm.bignum_mod_nsm2_4` | 244 | 218 | 0.893443 | `mixed` |
| `x86.bignum_mod_m25519_4` | 255 | 206 | 0.807843 | `structural` |
| `x86.bignum_mod_n256k1_4` | 258 | 219 | 0.848837 | `structural` |
| `x86.bignum_mod_nsm2_4` | 258 | 219 | 0.848837 | `structural` |

`research/receipts/xcii22-provenance-audit.json` grows 266 → 272
(byte-preserving for the prior 266; before `1352f846…`, after `f2307991…`).

### 4.5 Ledger, summary, identity

`coverage.csv` gained six `official_accepted` rows
(`solver-free`, measured provenance, `generated:research/receipts/xcii591-disclosed-dev.md`;
0 occurrences of `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC`).
`coverage-summary.json` regenerated (sha256
`55bc65590ebbe7cab4e8fb7f504603c2b7877bcb830ac4733d3f8da8b56b35d8`):

```json
{"total": 898, "arm": 463, "x86": 435,
 "official_accepted": 272, "official_failure": 0, "superseded": 0, "unsupported": 626,
 "by_arch": {"arm": {"accepted": 128, "unsupported": 335},
             "x86": {"accepted": 144, "unsupported": 291}},
 "provenance": {"structural": 123, "ported": 78, "mixed": 71},
 "construction": {"generated": 228, "transplanted": 44}}
```

`python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json`:

```console
BASE_ROWS 272
EVENTS_APPLIED 158
REJECTIONS 0
ACCEPTED_TASKS 272
RESOLVED_IDENTITIES 272
MISSING 0
ledger_sha256 f10f6514bed865a6779d72c2168336f16b14e1f7e4fe39fd7a6d0e63388d6ad1
```

### 4.6 Emission census and bound observations

`tools/emission_census.py … --spent-manifest research/axis-a/disclosed-development-allowlist.json`
re-emits all six byte-identically (`matches=yes`), writes
`research/axis-a/current-emission.csv rows=272`, compiler revision
`7597895e…`, emitter source `73faf5b4…`.

The six `bound-observation/v1` records were rebuilt forensically with
`tools/bound_observation_from_capture.py … --exposure development-exposed
--exposure-record research/axis-a/disclosed-development-allowlist.json
--record-name bound-observation.json --also-observation-json`; each reports
`audit_identity_same True`. Dirs:
`research/axis-a/observations/{arm,x86}__bignum_mod_{m25519,n256k1,nsm2}_4__…/`.

### 4.7 Canonical fold, dimension check, completeness

```console
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
rows 272
observation_denominator 239 admitted, 33 refused, of 272 (benchmark 239/272, extra 0/0)
historically_accepted: yes=272 no=0 unknown=0
valid_proof: yes=272 no=0 unknown=0
currently_reproducible: yes=226 no=46 unknown=0
dependency_closed: yes=272 no=0 unknown=0
artifact_bound: yes=272 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=227
statement_bound: yes=272 no=0 unknown=0
revoked: yes=0 no=272 unknown=0
currently_admissible: yes=272 no=0 unknown=0
bound_observations: used=239 unavailable=0 current_artifact_superseded=31
bindings: statement=272/272 executable=272/272 certificate=257/272 semantics=272/272 dependencies=272/272 target_manifest=272/272 kernel=239/272 engine=239/272 configuration=239/272 ledger=272/272 observation=272/272 transcript=239/272 verdict=272/272
freeze_authenticity: no

$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 272
dimensions_checked 2448
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0

$ python3 tools/dependency_closure.py --audit
rows 272
components 17
evidence_record_complete 239/272
gaps 246
gap_rows 33
class recoverable-from-stored-bytes 0
class permanently-unrecorded 231
class policy-superseded 15
```

`freeze_authenticity: no` is **pre-existing and unchanged** (the frozen release
digests `9416aa43…`/`75bd01f2…` differ from the tracked release binaries
`a2b43fa5…`/`7fbbeb00…`, as recorded in XCII.523/566/567); this cycle introduces
no new freeze drift. The gap profile is unchanged (the six new rows are
complete: 0 gap rows). No cap fired.

## 5. Tests — verbatim

```console
$ tools/cap.sh --timeout 2400 8G -- cargo test --offline --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle --test xcii218_sealed_targets
admissibility_guard     2 passed; 0 failed
axis_a_ledger           7 passed; 0 failed
evidence_lifecycle     25 passed; 0 failed
xcii218_sealed_targets  5 passed; 0 failed

$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test xcii30_identity
2 passed; 0 failed

$ python3 -m unittest tests.test_dependency_closure
Ran 10 tests in 0.917s
OK
```

All **41** Rust tests and **10** Python tests pass.

## 6. Coverage count

- **272 / 898 accepted** (ARM 128 / 463; x86 144 / 435), **0 failures**,
  **0 superseded**, **626 unsupported**; **30.29%**.
- Provenance **123 structural / 78 ported / 71 mixed**; construction **228
  generated / 44 transplanted**; solver **203 solver-free / 69 solver-assisted**.
- Generated text-structural headline **121 / 898**.

## 7. Exposure disclosure

All seven targets are **development-exposed**
(`exposure = development-exposed`;
identity `sealed-capture-adjudication/dev-exposed`). XCII.591 disclosed these
benchmark rows for a development-only re-emission; this cycle supplies their
missing moduli locally and evaluates the six that close against the frozen
benchmark and in the genuine stamped session. It is **not** a sealed evaluation
and makes no sealed claim. The six admitted answers are **generated**,
solver-free closes (`construction = generated:…`).

**Environment distinction:** `tools/x25_moduli_extra.ml` exists only to make the
local capture and local replay load the group moduli. The official evaluator
uses the benchmark environment, which defines these constants already.

## 8. What was touched and reproduction

Touched: `README.md`; `tools/x25_moduli_extra.ml` (new),
`tools/{evidence_dimensions,dependency_closure}.py`;
`research/axis-a/{artifact-bindings,coverage-summary,coverage,current-emission,
evidence-dimensions,evidence-keys,evidence-record-completeness.{csv,json,md},
expected-statements}`; `research/axis-a/observations/{arm,x86}__bignum_mod_*`;
`research/receipts/{xcii22-provenance-audit,xcii25-dependency-closed-replay,
xcii329-accepted-identity-audit}`, `xcii594-*` (new);
`research/experiments/xcii594/`; `tests/{axis_a_ledger,evidence_lifecycle,
xcii218_sealed_targets}.rs`, `tests/test_dependency_closure.py`.
`.bench/xcii594/**` is git-ignored scratch. `src/`, `TODO.md`,
`research/sealed/**`, `.bench/s2n-bignum/**` (read only), `.bench/ml_files/**`
and `setup.ml` were **not** touched; no commit, branch switch, or tag was
created.

```sh
cd /mnt/1tb_kingston/Tekmerion
free -g
python3 .bench/xcii594/derive_module.py                 # writes tools/x25_moduli_extra.ml
bash .bench/xcii594/build_gen.sh                        # scratch library + compiled helper
python3 .bench/xcii594/run_capture.py                   # 7 captures, 3G / 900 s each
python3 .bench/xcii594/make_eval_work.py
cd .bench/s2n-bignum-bench
../../tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii594 1
../../tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_173037 1
cd /mnt/1tb_kingston/Tekmerion
python3 .bench/xcii594/write_eval_receipts.py
python3 .bench/xcii594/gen_x594.py
bash .bench/xcii594/run_chunk.sh x594m255194  arm 3600 X594_t_000
bash .bench/xcii594/run_chunk.sh x594n256k14  arm 3600 X594_t_001
bash .bench/xcii594/run_chunk.sh x594nsm24    arm 3600 X594_t_002
bash .bench/xcii594/run_chunk.sh x594xm255194 x86 3600 X594_t_003
bash .bench/xcii594/run_chunk.sh x594xn256k14 x86 3600 X594_t_004
bash .bench/xcii594/run_chunk.sh x594xnsm24   x86 3600 X594_t_005
python3 .bench/xcii594/append_bindings.py
python3 .bench/xcii594/append_replay.py
python3 .bench/xcii594/write_replay_receipts.py
python3 .bench/xcii594/append_provenance.py
python3 .bench/xcii594/flip_coverage.py
python3 .bench/xcii594/gen_summary.py
python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
python3 tools/emission_census.py --task <six> --spent-manifest research/axis-a/disclosed-development-allowlist.json
python3 .bench/xcii594/rebuild_observations.py
tools/cap.sh 8G -- python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
python3 tools/dependency_closure.py --audit
tools/cap.sh --timeout 2400 8G -- cargo test --offline --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle --test xcii218_sealed_targets
tools/cap.sh --timeout 1200 8G -- cargo test --offline --test xcii30_identity
python3 -m unittest tests.test_dependency_closure
```
