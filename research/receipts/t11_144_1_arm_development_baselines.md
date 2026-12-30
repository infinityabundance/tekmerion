# T11.144.1 — ARM development baselines on four permitted candidates, guard eligibility, and general task-id recognition

- **Task:** T11.144.1 (ARM development baselines on the four permitted candidates and general transfer).
- **Repository/branch:** `/mnt/1tb_kingston/Tekmerion`, `staging` at HEAD `c132345273e0c0154574b9d565e9f8cb34ebe3cc`.
- **Scope:** read-only eligibility verification; unchanged-engine baselines; one bounded general mechanism fix in `src/tools/emit.rs`; new regression tests; post-fix re-run and sanctioned captures of the four development targets. No commit, push, branch change, protected-reserve/spent access, locked-proof read, official-evaluator run, or Python invocation occurred. The two pre-existing untracked files were left untouched.
- **Measurements directory:** `research/receipts/t11_144_1_measurements/` (largest blob 891,950 bytes, under 8,388,608; list and digests in `sha256s.txt`).

**Abbreviations:** HEAD means the commit above; RC means return code; s means seconds; KB means kilobytes as reported by `cap.sh`; SHA-256 means Secure Hash Algorithm 256-bit; T11.144.1 is the task identifier; CMUL means constant-multiply-modulo; FWD means forward-Montgomery; `p256`/`p384`/`p521` denote the NIST prime families.

---

## 0. Memory preflight and cap discipline

`free -g` before the first heavy step reported `Mem: 125 total, 67 used, 21 free, 57 available`. Every compile, emit, capture, and bridge selftest ran one at a time through `tools/cap.sh` or `tools/cap_cargo.sh`. Cargo runs used `CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8`. No cap fired; no run was retried. Captures used the driver's `--cap 4G --timeout 900` plus an outer `tools/cap.sh --timeout 1100 4G`. The 3× preflight (`available >= 3 × cap`) reported `verdict=allow` on every cap line quoted below.

---

## 1. Eligibility and authoritative-guard evidence

Exact evidence in `research/receipts/t11_144_1_measurements/guard_evidence.txt`.

### 1.1 Coverage status and theorem names

`grep -n` on `research/axis-a/coverage.csv` returned exactly these four `unsupported` rows:

```
43:"arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT","arm","cmul","p256","unsupported","","",""
45:"arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT","arm","cmul","p384","unsupported","","",""
46:"arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT","arm","cmul","p521","unsupported","","",""
446:"arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT","arm","tomont","p256","unsupported","","",""
```

### 1.2 Absence from active reserve and spent set

`grep -n "arm.bignum_cmul_p256\|arm.bignum_cmul_p384\|arm.bignum_cmul_p521\|arm.bignum_tomont_p256"` over both files returned no match (`ABSENT (exit 1)` in `guard_evidence.txt`):

- `research/axis-a/sealed-reserve.json` — absent.
- `research/axis-a/sealed-reserve-spent.json` — absent.

### 1.3 Default held-out markers

`src/tools/guard.rs:43` defines `DEFAULT_HELD_OUT = &["25519", "secp256k1", "p256k1", "sm2"]`; `target/release/guard --develop --list` printed exactly:

```
25519
secp256k1
p256k1
sm2
```

Each of the four task ids was matched against `25519|secp256k1|p256k1|sm2`; all four printed `no default marker` (full task ids are in §1.1; `p256`, `p384`, `p521` are not default held-out markers).

### 1.4 Authoritative guard rules and observed allowance

- `src/tools/guard.rs:5` and `:1669`/`:2142-2164`: `develop` is the default mode; `--develop` parses to `Mode::Develop`; `policy_from_args` constructs a develop policy when no sealed/spent flag is set.
- `src/tools/guard.rs:1831-1856` (`reserve_check`): an id in `sealed-reserve.json` is refused in every mode (fail closed); a missing reserve is permitted deliberately in `develop` mode.
- `src/tools/guard.rs:1864-1899` (`check_task_opt`): `reserve_check` runs first; then the held-out marker check refuses any marker when not admitted; otherwise no marker and not reserved is allowed.
- `src/tools/emit.rs` `run_arm`/`emit_arm` (around L41807) builds the policy with `policy_from_args_for_arch`, and `build_arm_with_spec_mode` (`src/tools/emit.rs:37044-37047`) calls `policy.check_task(task)?` before query/object resolution, then `policy.check_object(&obj, Some(&s2n(repo)))?` at L37304.
- Observed `target/release/guard --develop --root .bench/s2n-bignum` on the four public objects (exact stdout in `guard_evidence.txt`):

```
allowed: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o sha256=6ffda0c362814c672d6112a4451283e746acd8a9ddb036d2e7201a33f1300488 lines=6  (rc=0)
allowed: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p384/bignum_cmul_p384.o sha256=dcb54dd26f5beb67ebe35a2fcf2104edc78eb4ecd3178675c9e76bc61c27ca4e lines=5  (rc=0)
allowed: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p521/bignum_cmul_p521.o sha256=4b92fda4c04af836dccf73d3f092014452fa40ba93a63ec5d4e43a14a7c8923f lines=5  (rc=0)
allowed: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_tomont_p256.o sha256=848d07884c965c37c1bdcf7c9f0857c0e44052bda42ad1d7b72c13310f10b484 lines=2  (rc=0)
```

- All four `--develop` emissions below passed `policy.check_task` and `policy.check_object` and reached the build path (no guard refusal). Conclusion: **all four targets are eligible development routines; no reserve/spent/default-marker exclusion applies.**

---

## 2. Unchanged-engine baselines (before the code change)

The HEAD source `src/tools/emit.rs` had SHA-256
`78563963e5b2dc239ed482901a88092c4944642c83d81ce0adb085be60c507ba`
(`git show HEAD:src/tools/emit.rs | sha256sum`). The pre-change `target/release/emit` binary was not hashed before it was rebuilt; that is an honest measurement limit.

Command (run sequentially, one target at a time, each through `tools/cap.sh --timeout 180 4G`):

```
tools/cap.sh --timeout 180 4G -- target/release/emit --task <TASK> --mode answer --develop --out .bench/t11_144_1/emit/<n>.tactic
```

All four exited **RC=1**, wrote **no tactic** (no capture was attempted), and stdout was empty. Exact stderr (saved per target in `baseline_*.stderr`):

| Target | RC | Exact stderr refusal (plus cap lines) | Tactic |
|---|---:|---|---|
| `arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | 1 | `not an ARM bignum task id: "arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT"` | none |
| `arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` | 1 | `not an ARM bignum task id: "arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT"` | none |
| `arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT` | 1 | `not an ARM bignum task id: "arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT"` | none |
| `arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` | 1 | `not an ARM bignum task id: "arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT"` | none |

Verbatim cap lines (all preflights `available_gb=56 ... verdict=allow`):

- `cmul_p256`: `cap.sh: group=1492670 rc=1 sampled_group_peak_rss_kb=67516 max_process_vmhwm_kb=70740 elapsed_s=0.228`
- `cmul_p384`: `cap.sh: group=1492874 rc=1 sampled_group_peak_rss_kb=70736 max_process_vmhwm_kb=73700 elapsed_s=0.250`
- `cmul_p521`: `cap.sh: group=1492932 rc=1 sampled_group_peak_rss_kb=70604 max_process_vmhwm_kb=73704 elapsed_s=0.222`
- `tomont_p256`: `cap.sh: group=1492988 rc=1 sampled_group_peak_rss_kb=71564 max_process_vmhwm_kb=74448 elapsed_s=0.209`

**Baseline classification:** all four were a **recognition** refusal: `op_of` already admitted the shared `BIGNUM_OPS` tokens `cmul` and `tomont`, and `parse_spec` already typed `NatConstantMulMod` / `NatForwardMont`, but `arm_family` (`src/tools/emit.rs:29810`) omitted `cmul` and `tomont` from its ARM operation whitelist. The ARM build path already had both routes (`NatForwardMont` at L37558 and `NatConstantMulMod` at L37581).

---

## 3. General mechanism change (bounded, non-routine-specific)

**Change:** add the two shared `BIGNUM_OPS` tokens `cmul` and `tomont` to the ARM task-id family parser in `src/tools/emit.rs` (`arm_family`), and add a regression unit test. No modulus, limb count, register, object name, or task id appears in the mechanism. No check was weakened; no new acceptance authority was added.

Diff (2 mechanism lines + 45 test lines):

```
@@ -29823,6 +29823,8 @@ fn arm_family(task: &str) -> Option<String> {
             | "mul"
             | "montmul"
             | "montsqr"
+            | "cmul"
+            | "tomont"
             | "mod"
```

- Changed file: `src/tools/emit.rs` SHA-256 `e44f267011f8775e9765e67dc149130b0592022379443107f8acd7eb6ccb5983` (was `78563963…` at HEAD).
- New test file: `tests/t11_144_1_arm_family.rs` SHA-256 `51c1f6a02c1bd53751c2e19971e3a55e9b927d93eef16d685aa121bae3e1ce29`.
- Rebuilt release emitter: `target/release/emit` SHA-256 `1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879` (`cargo build --release --offline --bin emit`, 6 m 40 s, peak 11.50 GB under the 16G cap).
- **Required ripple (orchestrator-owned):** the emitter source/binary digest and freeze closure change, so a refreeze is required by the orchestrator. No accepted-row tactic bytes should change: the edit only admits two previously refused operation tokens; every previously admitted ARM family takes the identical code path. Bridge sources were not edited.

**Verification that bridge sources are read at emit time (no bridge rebuild needed):** the emitted tactics inline the bridge source; e.g. `after_emit_cmul_p256.tactic` contains 26 occurrences of `CMR_REAL` and 1 `CMQ_QUOTIENT_RESIDUAL_DECOMP`, and `after_emit_tomont_p256.tactic` contains 5 occurrences of `FWD_SPLIT_LIMIT` (from `tools/bridge_cmul.ml` and `tools/bridge_fwd_mont.ml`).

### 3.1 Tests and selftests run (all sequentially, capped)

| Command | Cap / timeout | Result line | Cap line |
|---|---|---|---|
| `cargo test --offline --test t11_144_1_arm_family` | 16G / 1800s | `test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` | `cap.sh: group=1515057 rc=0 sampled_group_peak_rss_kb=5771036 max_process_vmhwm_kb=5790964 elapsed_s=371.475` (includes build) |
| `cargo test --offline --lib arm_family_admits_the_shared_cmul_and_tomont_tokens` | 16G / 1800s | `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1404 filtered out` | `cap.sh: group=1536595 rc=0 sampled_group_peak_rss_kb=3872384 max_process_vmhwm_kb=3881256 elapsed_s=109.206` |
| `cargo test --offline --lib constant_multiply_mod` | 8G / 600s | `test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 1400 filtered out` | `group=1540188 rc=0 ... elapsed_s=0.028` |
| `cargo test --offline --lib forward_montgomery` | 8G / 600s | `test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 1400 filtered out` | `group=1540243 rc=0 ... elapsed_s=0.027` |
| `cargo test --offline --lib admitted_generically` | 8G / 600s | `test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 1403 filtered out` | `group=1540315 rc=0 ... elapsed_s=0.027` |
| `cargo test --offline --test t111_118_3_tomont_routing` | 8G / 900s | `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` | `group=1591790 rc=0 ... elapsed_s=0.157` |
| `cargo test --offline --lib arm_registry_coverage_tests` | 8G / 900s | `test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 1394 filtered out` | `group=1591911 rc=0 ... elapsed_s=0.027` |
| `tools/cap.sh --timeout 900 4G -- bash tests/bridge_cmul_quot_selftest.sh` | 4G / 900s | `OK: bridge_cmul_quot_selftest (# BRIDGE_CMUL_QUOT_OK checks=170 failures=0)` | `group=1574671 rc=0 sampled_group_peak_rss_kb=264652 max_process_vmhwm_kb=239844 elapsed_s=66.093` |
| `tools/cap.sh --timeout 900 4G -- bash tests/bridge_cmul_cert_selftest.sh` | 4G / 900s | `OK: bridge_cmul_cert_selftest (# # BRIDGE_CMUL_CERT_OK checks=79 failures=0)` | `group=1580264 rc=0 sampled_group_peak_rss_kb=252860 max_process_vmhwm_kb=228200 elapsed_s=63.377` |
| `tools/cap.sh --timeout 900 4G -- bash tests/bridge_fwd_cert_selftest.sh` | 4G / 900s | `OK: bridge_fwd_cert_selftest (# BRIDGE_FWD_CERT_OK checks=448 failures=0)` | `group=1585603 rc=0 sampled_group_peak_rss_kb=343300 max_process_vmhwm_kb=321448 elapsed_s=73.377` |

The new integration test builds a temp repository-shaped tree with `--task ... --plan-only --develop` and verifies the task-id path reaches `class=const-mul-mod` (`arm.bignum_cmul_devfam`) and `class=forward-mont` (`arm.bignum_tomont_devfam`), while unknown tokens still refuse at the registry.

---

## 4. Post-change baselines and captures (rebuilt release emitter)

### 4.1 Emission (all RC=0; tactics preserved in measurements)

Command per target: `tools/cap.sh --timeout 180 4G -- target/release/emit --task <TASK> --mode answer --develop --out <tactic>`.

| Target | Route selection / reason | Tactic bytes | Tactic SHA-256 | Emit cap line |
|---|---|---:|---|---|
| `arm.bignum_cmul_p256…` | `ROUTE_SELECTION basis=conclusion class=const-mul-mod`; `ROUTE_REASON reason=const-mul-mod limbs=4 last=41` | 659,094 | `0bc84ce0f46a587982661616dee16ab95d8d9c6d90bd11fabbd9405f8d5b99e6` | `group=1553444 rc=0 peak=70772 vmhwm=73368 elapsed_s=0.234` |
| `arm.bignum_cmul_p384…` | `class=const-mul-mod`; `limbs=6 last=51` | 659,119 | `12d1c6b756c2ef52bb176b6533c878fa4e3e19462b2b22afaa94645987914c2f` | `group=1553504 rc=0 peak=70292 vmhwm=73028 elapsed_s=0.227` |
| `arm.bignum_cmul_p521…` | `class=const-mul-mod`; `limbs=9 last=59` | 659,130 | `7237c2da8652211f0a9215ddb8d2be77b6103cf210747756f25361967d3fe22e` | `group=1553567 rc=0 peak=71328 vmhwm=74052 elapsed_s=0.221` |
| `arm.bignum_tomont_p256…` | `class=forward-mont`; `limbs=4 last=123` | 891,950 | `1991538be1c2f49e6f697232b098b980f7a11000a31203d3bb07cc9d820cd309` | `group=1553627 rc=0 peak=71784 vmhwm=74468 elapsed_s=0.222` |

All four stdout/stderr are saved verbatim in `after_emit_*.stdout` / `after_emit_*.stderr`.

### 4.2 Sanctioned captures

Query statements were extracted from the public `.bench/problems.json` (query SHA-256s: cmul_p256 `015c8fc9…`, cmul_p384 `7c94aef1…`, cmul_p521 `41a7dc63…`, tomont_p256 `4dd11652…`). Each capture was run sequentially:

```
tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh \
  --task <TASK> --arch arm --object <public .o> --query <query.txt> \
  --mode answer --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
  --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
  --cap 4G --timeout 900 --workdir <scratch>
```

No official evaluator, expected-statement digest, artifact binding, or adjudication was supplied. Captures re-emitted the same tactic bytes/hashes as §4.1.

| Target | Driver RC | Capture outcome | Kernel / failure | Inner run elapsed / peak | Compile elapsed / peak | Outer elapsed / peak |
|---|---:|---|---|---|---|---|
| `cmul_p256` | 21 | `TacticFailed` | `CMR_REAL: cannot force residual quotient atoms count=16 … rows=29` | 34.005 s / 216,092 KB | 21.618 s / 685,752 KB | 56.282 s / 704,540 KB |
| `cmul_p384` | 21 | `TacticFailed` | `CMR_REAL: cannot force residual quotient atoms count=6 … rows=43` | 33.741 s / 217,620 KB | 21.704 s / 713,324 KB | 56.064 s / 706,476 KB |
| `cmul_p521` | 20 | `Residual` (`verified_close=false`, `subgoals=0`) | `===CLOSED===` — kernel closed with 0 residual subgoals, **not** a `CheckedVerdict` | 71.309 s / 318,124 KB | 21.412 s / 688,612 KB | 93.342 s / 704,392 KB |
| `tomont_p256` | 21 | `TacticFailed` | `FWD_SPLIT_LIMIT: refusing to split 32 residual binary atoms (limit 4) …` | 39.173 s / 248,356 KB | 23.720 s / 957,988 KB | 63.503 s / 926,036 KB |

Outer cap lines verbatim:

- `cmul_p256`: `cap.sh: group=1553741 rc=21 sampled_group_peak_rss_kb=704540 max_process_vmhwm_kb=687256 elapsed_s=56.282`
- `cmul_p384`: `cap.sh: group=1558271 rc=21 sampled_group_peak_rss_kb=706476 max_process_vmhwm_kb=689064 elapsed_s=56.064`
- `cmul_p521`: `cap.sh: group=1562662 rc=20 sampled_group_peak_rss_kb=704392 max_process_vmhwm_kb=687012 elapsed_s=93.342`
- `tomont_p256`: `cap.sh: group=1569712 rc=21 sampled_group_peak_rss_kb=926036 max_process_vmhwm_kb=896348 elapsed_s=63.503`

Inner run cap lines (from `emitted.console`, gzipped in measurements):

- `cmul_p256`: `group=1555688 rc=0 sampled_group_peak_rss_kb=216092 max_process_vmhwm_kb=216096 elapsed_s=34.005`
- `cmul_p384`: `group=1560064 rc=0 sampled_group_peak_rss_kb=217620 max_process_vmhwm_kb=217620 elapsed_s=33.741`
- `cmul_p521`: `group=1564414 rc=0 sampled_group_peak_rss_kb=318124 max_process_vmhwm_kb=318124 elapsed_s=71.309`
- `tomont_p256`: `group=1571635 rc=0 sampled_group_peak_rss_kb=248356 max_process_vmhwm_kb=248356 elapsed_s=39.173`

All preflights were `verdict=allow`; no cap fired; no timeout fired.

---

## 5. Exact refusal strings and classification per target

### 5.1 `arm.bignum_cmul_p256`

Decoded public query: `a < p_256 ==> bignum_from_memory (z,4) s = (val c * a) MOD p_256`, 4 limbs; decoded object: 42 instructions (`last=41`), word multiply by `c` with `mul`/`umulh`, carry/borrow chain and a conditional fold. Route selected: `const-mul-mod`; simulation accumulation built (27 accumulate steps).

Exact kernel failure (`capture_cmul_p256.out`):

```
Failure("CMR_REAL: cannot force residual quotient atoms count=16 bad=[&(val mulhi_s6) coeff=115792089237316195429848086744074588617105774088848230455559939452377164152832; &(bitval carry_s39) coeff=115792089237316195423570985008687907853269984665640564039457584007913129639936; &(val (word_and (word 18446744069414584321) sum_s31)) coeff=-6277101735386680763835789423207666416102355444464034512896; &(bitval carry_s31) coeff=-340282366920938463481821351505477763072; &(bitval carry_s30) coeff=-115792089237316195423570985008687907853269984665640564039439137263839420088319; &(val (word_sub (word 0) sum_s19)) coeff=1; &(bitval carry_s26) coeff=6277101735386680763835789423207666416102355444464034512896; &(val (word_ushr sum_s19 32)) coeff=340282366920938463444927863358058659839; &(val (word_shl sum_s19 32)) coeff=-6277101735386680763835789423207666416083908700390324961280; &(bitval carry_s23) coeff=340282366920938463481821351505477763072; &(bitval carry_s22) coeff=115792089237316195423570985008687907853269984665640564039439137263839420088319; &(bitval carry_s19) coeff=-115792089237316195423570985008687907853610267032561502502939405359418607403008; &(val (word_ushr sum_s14 32)) coeff=6277101735386680763835789423207666416120802188537744064513; &(bitval carry_s17) coeff=6277101735386680763835789423207666416120802188537744064513; &(bitval carry_s13) coeff=115792089237316195429848086744074588617105774088848230455559939452377164152832; &(val (word_ushr sum_s31 32)) coeff=79228162514264337593543950336] free=[&(val a_0), &(val a_1), &(val a_2), &(val a_3)] rows=29")
```


**Classification:** recognition — fixed; decoded semantics — succeeded (`const-mul-mod`, `NatConstantMulMod`); **mathematical relationship recovery / certificate construction** — `CMR_REAL` at `tools/bridge_cmul.ml:5466` cannot force 16 residual quotient atoms to values and cannot eliminate them modulo `p`; the linear rows built (`rows=29`) leave non-linear word atoms (`&(val mulhi_s6)`, carry bits, `word_and`/`word_shl`/`word_ushr`/`word_sub` expressions) with nonzero coefficients over free input limbs `a_0..a_3`. **Not** a timeout (34 s inner; cap not fired) and **not** a routing failure.

### 5.2 `arm.bignum_cmul_p384`

Decoded public query: same CMUL form over 6 limbs (`a < p_384 ==> z = (val c * a) MOD p_384`); decoded object: 52 instructions (`last=51`); route `const-mul-mod` with 35 accumulate steps.

Exact kernel failure:

```
Failure("CMR_REAL: cannot force residual quotient atoms count=6 bad=[&(val mulhi_s9) coeff=39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861602678145023; &(val (word_and (word 18446744073709551614) (word 0))) coeff=-340282366920938463463374607431768211456; &(val (word_xor (word_and (word 4294967295) (word 0)) (word 0))) coeff=-18446744073709551616; &(val (word_shl (word_not sum_s21) 32)) coeff=-1; &(val (word_ushr (word_not sum_s21) 32)) coeff=-18446744073709551616; &(val (word_subword (word 0) (0,32))) coeff=-1] free=[&(val a_0), &(val a_1), &(val a_2), &(val a_3), &(val a_4), &(val a_5)] rows=43")
```

**Classification:** recognition — fixed; decoded semantics — succeeded; **mathematical relationship recovery / certificate construction** — `CMR_REAL` leaves 6 residual quotient atoms (`mulhi_s9` and word/bitwise operations on `sum_s21`/constant-zero expressions) non-eliminable over free `a_0..a_5` (`rows=43`). No timeout, no cap, no routing failure.

### 5.3 `arm.bignum_cmul_p521`

Decoded public query: CMUL over 9 limbs (`a < p_521 ==> z = (val c * a) MOD p_521`); decoded object: 60 instructions (`last=59`); route `const-mul-mod` with 39 accumulate steps. Capture transcript reached `===RESIDUAL===` then `===CLOSED===`; classifier output:

```
CAPTURE_OUTCOME={"outcome":"Residual","problem":"4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5","attempt":"90c441fb98debb12381f2d61b9517211af522d27e66a5c090fae0c4752418dde","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
```

**Classification:** recognition — fixed; decoded semantics and certificate construction — the existing CMUL quotient-error bridge **closed the kernel goal** (0 residual subgoals) in 71.3 s inner. Classified `Residual`/`verified_close=false` only because this unsupported row has no independent expected-statement digest, artifact binding, or adjudication; no `CheckedVerdict` and no admission are claimed, and coverage is unchanged. This is a candidate for future admission once sanctioned bindings exist.

### 5.4 `arm.bignum_tomont_p256`

Decoded public query: unguarded `(2 EXP 256 * a) MOD p_256` over 4 limbs; decoded object: 124 instructions (`last=123`) with conditional subtraction and word-fold correction; route `forward-mont` with 60 accumulate steps; no `FWD_MISSING_EQUATION` (every product/add/sub row has an accumulator equation).

Exact kernel failure:

```
Failure("FWD_SPLIT_LIMIT: refusing to split 32 residual binary atoms (limit 4) [wc caps: wc_quot_empty=0,fwd_wc_lookahead_max_atoms=56,wc_sim_eval:FWD_WC_SIM_UNASSIGNED=1,wc_sim_eval:FWD_WC_SIM_ATOM=1,fwd_wc_sim_min_valid=0]")
```

Source site: `tools/bridge_fwd_mont.ml:7822-7826` (bounded split at `fwd_split_limit=4`; the bounded word-condition lookahead (`max_atoms=56`) and the exact rational linear-contradiction fallback both missed).

**Classification:** recognition — fixed; decoded semantics — succeeded (`forward-mont`, equations complete); **mathematical relationship recovery / certificate construction** — 32 residual binary condition atoms remain after the bounded case-split search, exceeding the fail-closed split limit 4; the word-condition lookahead (`fwd_wc_lookahead_max_atoms=56`) and linear-contradiction fallback did not produce a certificate. **Not** a timeout (39.2 s inner; cap not fired) and **not** a routing failure.

### 5.5 Summary classification

| Target | Pre-fix | Post-fix emit | Post-fix capture | Primary obstruction class |
|---|---|---|---|---|
| `arm.bignum_cmul_p256` | recognition (`not an ARM bignum task id`) | route `const-mul-mod` | `TacticFailed` (`CMR_REAL`, 16 atoms) | mathematical relationship recovery / certificate construction |
| `arm.bignum_cmul_p384` | recognition | route `const-mul-mod` | `TacticFailed` (`CMR_REAL`, 6 atoms) | mathematical relationship recovery / certificate construction |
| `arm.bignum_cmul_p521` | recognition | route `const-mul-mod` | kernel closed (`Residual`, no admission binding) | none mathematical; missing sanctioned admission bindings |
| `arm.bignum_tomont_p256` | recognition | route `forward-mont` | `TacticFailed` (`FWD_SPLIT_LIMIT`, 32 atoms) | mathematical relationship recovery / certificate construction |

No target was a computational timeout, cap failure, or unroutable candidate after the recognition fix.

---

## 6. Honest limits and next mathematical steps

- **Limits:** (1) the pre-change release binary digest was not recorded before rebuilding; the HEAD source digest is recorded instead. (2) The captures use `tools/capture_emitted.sh` (non-admission driver) because these unsupported rows have no row in `expected-statements.csv`/`artifact-bindings.csv`; therefore even the kernel-closed `cmul_p521` result is `Residual`/`verified_close=false`, not a `CheckedVerdict` and not an admission. (3) The two remaining `CMR_REAL` failures and the `FWD_SPLIT_LIMIT` failure were not repaired in this bounded task: no clear general mechanism fix within bounded effort was established beyond the family-recognition fix; no split limit was raised and no target-specific recipe was added. (4) `target/release/emit` was rebuilt with the changed source; the orchestrator must refreeze/refresh any emitter-digest manifests.
- **Next mathematical step for CMUL p256/p384:** derive a general elimination rule for the residual quotient atoms reported by `CMR_REAL` — product high-word atoms (`&(val mulhi_s*)`), carry bits, and word-operation atoms (`word_and`/`word_shl`/`word_ushr`/`word_sub`/`word_xor` on zero-masked or `word_not` sums) — so `cmr_try_force_atom`/the quotient-error calculus can express them linearly from the decoded instruction equations rather than leaving them with nonzero coefficients over free input limbs. `cmul_p521` already closes on the same bridge, so the mechanism is not family-specific.
- **Next mathematical step for forward-Montgomery p256:** reduce the 32 residual binary condition atoms to a bounded linear certificate or general invariant before the fail-closed split limit 4; the existing bounded lookahead (56 atoms) and exact rational fallback both miss. Raising `fwd_split_limit` blindly is not proposed.
- **Evidence inventory:** `research/receipts/t11_144_1_measurements/` contains `guard_evidence.txt`, all four baseline stdout/stderr, all four post-fix stdout/stderr/tactics, all capture `.out`/`.err`/compile logs/gzipped console transcripts, the three bridge selftest logs, and `sha256s.txt` (40 hashed files plus the manifest, 41 total; max 891,950 bytes).
