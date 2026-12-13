# XCII.591 — Disclosed development allow-list: how many of the 82 held-out-marker rows actually emit

**Status: development measurement, not a sealed claim.** No `src/` change, no
change to `tools/`, `coverage.csv`, `research/sealed/**`, or any evidence
binding. No row below is claimed as accepted coverage.

- Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `68a7f63`.
- Input population: the 82 rows of
  `research/experiments/xcii578/emission-census.csv` whose
  `reason_bucket`/`last_line` contains `held-out marker`.
- Emitters: `target/debug/emit` (ARM), `target/debug/emit_x86` (x86), the same
  binaries XCII.578 used; no rebuild.
- Allow-list: `research/axis-a/disclosed-development-allowlist.json`
  (sha256 `0bf9f2b91413b1c89dc93e4ce172508635ba4e9371fe7566469766406df1eefc`).

## 0. Environment (recorded before the runs)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          27          84           0          14          98
$ df -h /mnt/1tb_kingston/Tekmerion
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T   40G  97% /mnt/1tb_kingston
```

84 G free (well above the 3 G floor). The emission batch ran through
`tools/cap.sh --timeout 1800 8G`; every kernel capture ran through
`tools/cap.sh --timeout 900 3G`, one process at a time, sequentially.

## 1. Why this allow-list exists, and what it is not

XCII.578 measured 82 of 197 unsupported rows as refused by the held-out-marker
guard in **develop** mode, not by the structural emitter. This experiment asks
the counterfactual: if the marker were disclosed for development, how many of
those 82 would emit, and of a bounded sample, how many would close under the
kernel?

The 82 ids are unsupported benchmark rows, every one in an op family that
already has accepted coverage. The manifest discloses them for a
**development-only** re-emission and capture. It is a spent-style scope decision
whose `decision` cites this receipt; it grants no sealed status, and every proof
text remains unreadable.

### 1.1 Exclusion checks (required)

Checked against `research/sealed/population3/targets.json` and
`.bench/problems.json`:

- **None** of the 82 is a population-3 selected task
  (`mark ∩ selected = ∅`, and also `∅` against all population-3 target rows).
- **None** of the 82 is a `…_CORE_CORRECT` task.

Nothing was removed for either reason.

### 1.2 The spent grammar cannot represent 13 of the 82

`src/tools/guard.rs::parse_task_id` accepts a spent id only when
`theorem == uppercase(base) + "_CORRECT"`. Thirteen of the 82 are `BIGNUM_A…`
variants or x86 `_WINDOWS` variants and fail that shape. Listing any one of
them makes the **whole** manifest fail to load, e.g.:

```
refused: spent id is not in the declared format: "arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT"
```

So the tracked manifest lists the **69** representable ids. The 13 are recorded
in `.bench/xcii591/nonrepresentable.json` and were measured a second way:
object-driven (`--object --query --theorem`, no `--task`), which skips
`check_task` and lets `check_object` admit the canonical id that
`task_id_for_object` derives. Every canonical id needed is already among the 69.

The 13:

```
arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT
arm.bignum_montmul_sm2_alt.BIGNUM_AMONTMUL_SM2_ALT_CORRECT
arm.bignum_montsqr_sm2.BIGNUM_AMONTSQR_SM2_CORRECT
arm.bignum_montsqr_sm2_alt.BIGNUM_AMONTSQR_SM2_ALT_CORRECT
x86.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT
x86.bignum_montmul_sm2_alt.BIGNUM_AMONTMUL_SM2_ALT_CORRECT
x86.bignum_montsqr_sm2.BIGNUM_AMONTSQR_SM2_CORRECT
x86.bignum_montsqr_sm2_alt.BIGNUM_AMONTSQR_SM2_ALT_CORRECT
x86.bignum_mod_n256k1.BIGNUM_MOD_N256K1_WINDOWS_CORRECT
x86.bignum_mod_nsm2.BIGNUM_MOD_NSM2_WINDOWS_CORRECT
x86.bignum_mod_nsm2_alt.BIGNUM_MOD_NSM2_ALT_WINDOWS_CORRECT
x86.bignum_mod_p256k1.BIGNUM_MOD_P256K1_WINDOWS_CORRECT
x86.bignum_mod_sm2.BIGNUM_MOD_SM2_WINDOWS_CORRECT
```

One nuance: `x86.bignum_mod_n256k1.BIGNUM_MOD_N256K1_WINDOWS_CORRECT` contains
no default marker in its **id** (`n256k1` is not `p256k1`/`secp256k1`), so the
primary `--task` pass admits it through the marker on its **object** path
(`…/x86/secp256k1/…`) and refuses it structurally. The other 12 refuse on the
id grammar.

## 2. Emission method

Resolution mirrors `tools/emission_census.py`:

- **query**: `research/sealed/population2/queries/<task>.txt` if present, else
  `.bench/problems.json[task]["query"]` written to
  `.bench/xcii591/queries/<task>.txt`. Measured: 0 sealed, 82 problems, 0
  missing.
- **object**: `research/axis-a/artifact-bindings.csv` `object_path` if present,
  else a unique `<arch>/**/<basename>.o` search under `.bench/s2n-bignum` (the
  XCII.578 fallback). Measured: 0 in the binding CSV; 82 resolve uniquely.
- **flag**: `--spent --spent-manifest research/axis-a/disclosed-development-allowlist.json`
  for every row, `--mode answer`.

Every attempt was one capped emitter run. 95 measurements were recorded: 82
`--task` passes plus 13 object-driven passes of the non-canonical ids. The CSV
is `research/experiments/xcii591/emission-census.csv`
(sha256 `b643436d490d52fac2e779b2c64ae766413780a5b2ffabfd33247c62005bf06a`).
The emission batch used `tools/cap.sh --timeout 1800 8G`; measured group peak
`sampled_group_peak_rss_kb=323924`, highest process `VmHWM=186944` KB.

## 3. Emission outcome (the 82, primary `--task` pass)

**15 of the 82 emit** (all previously refused by the marker guard). 67 refuse.

| op | emit | refuse | total |
|---|---:|---:|---:|
| demont | 2 | 0 | 2 |
| madd | 0 | 4 | 4 |
| mod | 8 | 24 | 32 |
| montmul | 0 | 12 | 12 |
| montsqr | 0 | 12 | 12 |
| mul | 0 | 7 | 7 |
| optneg | 3 | 3 | 6 |
| sqr | 2 | 5 | 7 |
| **total** | **15** | **67** | **82** |

The 15 emitting rows (answer sha256 prefix, bytes):

| arch | op | family | task | sha256 | bytes |
|---|---|---|---|---:|---:|
| arm | mod | m25519 | `arm.bignum_mod_m25519.BIGNUM_MOD_M25519_CORRECT` | `9878dca8a8b0` | 34432 |
| arm | mod | m25519_4 | `arm.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT` | `ef7a04150e84` | 34396 |
| arm | mod | n256k1_4 | `arm.bignum_mod_n256k1_4.BIGNUM_MOD_N256K1_4_CORRECT` | `cdebb941f853` | 34403 |
| arm | mod | nsm2_4 | `arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT` | `4d431c584c45` | 34386 |
| arm | optneg | sm2 | `arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | `be8a69448688` | 2386 |
| arm | sqr | p25519 | `arm.bignum_sqr_p25519.BIGNUM_SQR_P25519_CORRECT` | `793a50daa5e7` | 50252 |
| arm | sqr | p256k1 | `arm.bignum_sqr_p256k1.BIGNUM_SQR_P256K1_CORRECT` | `515e18ba237a` | 50307 |
| x86 | demont | p256k1 | `x86.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | `aae749209ee9` | 2076 |
| x86 | demont | sm2 | `x86.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | `cd7e26b005ea` | 1969 |
| x86 | mod | m25519_4 | `x86.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT` | `0d35c1fd6a3d` | 2459 |
| x86 | mod | n256k1_4 | `x86.bignum_mod_n256k1_4.BIGNUM_MOD_N256K1_4_CORRECT` | `b091b1c62f64` | 2488 |
| x86 | mod | nsm2_4 | `x86.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT` | `baf7f6d8bd26` | 2474 |
| x86 | mod | sm2_4 | `x86.bignum_mod_sm2_4.BIGNUM_MOD_SM2_4_CORRECT` | `dfc1956a89f5` | 2446 |
| x86 | optneg | p25519 | `x86.bignum_optneg_p25519.BIGNUM_OPTNEG_P25519_CORRECT` | `57caaac93294` | 2690 |
| x86 | optneg | sm2 | `x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT` | `7263155c835c` | 2668 |

### 3.1 The 13 object-driven passes

All 13 refuse for a **structural** reason, not policy:

| op | rows | outcome | representative reason |
|---|---:|---|---|
| mod (x86 `_WINDOWS`) | 5 | 0 emit / 5 refuse | `disasm_steps: entry N is not an instruction boundary` |
| montmul | 4 | 0 emit / 4 refuse | `montgomery-karatsuba-almost-unregistered` / `montgomery-word-no-nprime-multiply` / `montgomery-x86-almost-unregistered` |
| montsqr | 4 | 0 emit / 4 refuse | `unrecognised postcondition equality shape` |

So allowing for the grammar restriction does not recover any of the 13.

### 3.2 Why the 67 primary refusals happen (normalised)

| count | reason |
|---:|---|
| 12 | guard grammar: held-out task id not in declared format |
| 9 | `reason=mod-condsub-structure` |
| 9 | `reason=mod-condsub-x86-structure` |
| 8 | `reason=montgomery-x86-structure` |
| 8 | `reason=not-mulx-dual-carry` |
| 4 | `reason=montgomery-karatsuba-no-vector-product` |
| 4 | `reason=montgomery-word-no-nprime-multiply` |
| 3 | `reason=not-schoolbook-for-mul` |
| 3 | `reason=fixed-width-shape` |
| 2 | no ARM close constructor (madd) |
| 2 | `reason=modular-arithmetic` |
| 1 | `reason=not-schoolbook-for-sqr` |
| 1 | x86 read-RIP clause count |
| 1 | `disasm_steps: entry not an instruction boundary` |
| **67** | |

## 4. Kernel sample (8 of the 15 emitting rows; ≤2 per op)

Sample rule: at most two rows per emitting op (demont, mod, optneg, sqr),
mixed arch where possible. Each capture: `tools/sealed_capture.sh` under
`tools/cap.sh --timeout 900 3G`, absolute `--workdir`, matching
`--exec-ctor` (`ARM_MK_EXEC_RULE` for ARM, `X86_MK_CORE_EXEC_RULE` for x86),
`--cap 3G --timeout 900`, one process. No target was retried.

A scratch sealed manifest `.bench/xcii591/capture-manifest.json`
(sha256 `86b2d29850f561d3d93c3e52fb976960e0f3854b0bdfc768caebb2916b2fea69`)
supplies the object and query digests and lets the capture derive the conclusion
digest in-process — the same binding route xcii581 used for a fresh object. The
recorded `expected_statement_source` is
`sealed-manifest (conclusion derived in capture)`; this is disclosed. It is not
an independently sealed digest and not an accepted-coverage claim.

| op | task | outcome | verdict / residual | cap peak (KB) |
|---|---|---|---|---:|
| demont | `x86.bignum_demont_p256k1…` | tactic exception `NO_TAC` | adjudicator rejected; rc 5 | 307892 |
| demont | `x86.bignum_demont_sm2…` | **checked** | `status=checked … conclusion_sha256=b15a7907998708064b4c0b10bdf79546c69f5a3cdaffe9ef960bfd1b9ab6a903 hyp=0` | 312180 |
| mod | `arm.bignum_mod_m25519…` | compile failed | answer does not parse: lone `THEN` after `ENSURES_INIT_TAC "s0"` | 19160 |
| mod | `x86.bignum_mod_sm2_4…` | **checked** | `status=checked … conclusion_sha256=1b88277a3fd62348ed0944dd8668c47648dac4a25abb214479794056c31476a4 hyp=0` | 306852 |
| optneg | `arm.bignum_optneg_sm2…` | **checked** | `status=checked … conclusion_sha256=94545c3398164a4e313b6bc0d9af65b1ce1b02c1102b1c62c802911a6fda98ab hyp=0` | 174736 |
| optneg | `x86.bignum_optneg_p25519…` | **checked** | `status=checked … conclusion_sha256=a9e1b64fec0b04aea5db3faeb0979db86e7cd1e267bf8e3be156dbfad8e26ba2 hyp=0` | 307684 |
| sqr | `arm.bignum_sqr_p25519…` | tactic exception `ACCEPT_TAC` | 1 subgoal residual; rc 5 | 226276 |
| sqr | `arm.bignum_sqr_p256k1…` | tactic exception `ACCEPT_TAC` | 1 subgoal residual; rc 5 | 226624 |

**Checked: 4 / 8 sampled.** The other four fail in three distinct ways, and
none is retried:

- `x86.bignum_demont_p256k1`: the emitted tactic raises `NO_TAC`; the
  adjudicator rejects (rc 5). Emission is not closure.
- `arm.bignum_mod_m25519`: the emitted `answer` contains a dangling
  `THEN` (`… ENSURES_INIT_TAC "s0" THEN` followed by a line containing only
  `THEN`), so the generated unit does not parse. This is an emitter defect on
  the ARM `mod` answer path, caught only by the kernel path.
- `arm.bignum_sqr_p25519` / `arm.bignum_sqr_p256k1`: `ACCEPT_TAC` exception,
  leaving the top-level goal (1 subgoal, rc 5). The emitted square route does
  not close these two objects.

Measured cap peaks never approached the 3 G limit: the largest single capture
group peak was 312180 KB (~305 MiB); the emission batch peaked at 323924 KB
(~316 MiB). `max_process_vmhwm_kb` equalled the group peak in every admitted
capture.

## 5. Potential coverage (not claimed)

The 15 emitting rows are `unsupported` in `coverage.csv` today (current tally:
261 `official_accepted` / 898 rows). **If** every one of the 15 settled under
the kernel, coverage would rise by at most 15 rows to 276 / 898. That is an
upper bound, not a projection: the 8-row sample closed 4, so the observed close
rate is 4 / 8 and three of the four failures are structural, not admission
artifacts. Nothing here is entered into `coverage.csv`; each would still need a
normal admission with its own evidence.

## 6. Reproduction

```
free -g
tools/cap.sh --timeout 1800 8G -- python3 .bench/xcii591/run_emission.py
tools/cap.sh --timeout 7600 3G -- python3 .bench/xcii591/run_capture.py
```

Artifacts: `research/experiments/xcii591/emission-census.csv`;
`.bench/xcii591/{raw.jsonl,captures.json,capture-manifest.json,answers/,captures/,queries/}`;
`research/axis-a/disclosed-development-allowlist.json`. `.bench/` is
git-ignored scratch.

Measured digests:

```
0bf9f2b91413b1c89dc93e4ce172508635ba4e9371fe7566469766406df1eefc  research/axis-a/disclosed-development-allowlist.json
b643436d490d52fac2e779b2c64ae766413780a5b2ffabfd33247c62005bf06a  research/experiments/xcii591/emission-census.csv
86b2d29850f561d3d93c3e52fb976960e0f3854b0bdfc768caebb2916b2fea69  .bench/xcii591/capture-manifest.json
bc8e08c05932de21d19aab626e6895994087b29609611035197a4571dbf80115  .bench/xcii591/captures.json
5059156160ed816229f7bd83ddb7c3a789b9cc3fcbaae7606efd60027e4fe5f5  .bench/xcii591/raw.jsonl
```

## 7. Bottom line

The held-out-marker guard was **hiding a small amount of real capability and
masking a much larger structural frontier**: 15 of the 82 rows emit once the
marker is disclosed, but only 4 of the 8 sampled emit-and-close, while 55 of the
remaining 67 hit genuine structural refusals and 12 are blocked by the guard's
own task-id grammar rather than by policy alone.
