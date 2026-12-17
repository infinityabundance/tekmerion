# XCII.715 — private forward-Montgomery-conversion (`tomont`) constructor and witness

T11.114.1.  This receipt records the private synthetic `tomont` development
corpus, the typed generic emitter constructor for the
`bignum_from_memory (z,L) s = (2 EXP N * a) MOD p` query shape, and the three
kernel-checked private witnesses.  No benchmark proof file was read or listed
(`research/axis-a/proof-consultations.jsonl` remains 0 lines); the captures
replayed the kernel library rather than the development preloaded image.  The
preloaded `Mont_help` trust fence is the separate pending T11.114.3 item.

## 1. Private corpus

Generator: `tools/dev_corpus_tomont.py` (deterministic, Python stdlib).
Committed artifacts: `research/dev-corpus/tomont/` (`manifest.json`,
`sealed-manifest.json`, `dev_moduli_tomont.ml`, ARM/x86 `.S` and `.o` sources
and objects, and public-style HOL queries).

The synthetic odd modulus family is

    p_tomont_dev_n = 2^(64 n) - 3          (n = 6, 9)

so `R = 2^(64 n) = p + 3` and the forward Montgomery conversion equals
`(3 * a) MOD p`.  The routine is a genuine forward-conversion implementation:
it normalises the input (`x + 3` with carry select) and composes the reference
modular addition twice (`ref_fwd_iter 2`), matching the generic route's
`ref_add`/`ref_fwd_norm` specification.  ARM routines are generated for widths
6 and 9; the x86 routine is generated for width 6 (the reserve x86 query's
width).  Numeric self-checks of the assembled objects passed for all 26
boundary/random cases per routine (`tomont arm n=6 ... ok=26`,
`tomont arm n=9 ... ok=26`, `tomont x86 n=6 ... ok=all`).

## 2. Generic decoded constructor

`src/tools/emit.rs` now parses the forward shape as
`Conclusion::NatForwardMont { operand, exponent, modulus }` (requiring
`first == "2"`, `EXP <u64>`, `* <identifier>`, and validating
`exponent == 64 * result_limbs`).  It is routed from the conclusion alone
(`ROUTE_SELECTION basis=conclusion class=forward-mont`), with no task-id,
modulus-literal, or register-name branch.

The close lives in `tools/bridge_fwd_mont.ml` (inlined through
`route_support_sources` after `tools/bridge.ml`): it defines
`ref_fwd_norm`, `ref_fwd_iter`, proves
`REF_FWD_ITER_VAL_WORD`, computes the reduction constant from the modulus
definition by kernel numeric reduction, rewrites the factor via
`FWD_MOD_EQ` (`((p + c) * b) MOD p = (c * b) MOD p`), and leaves the pure
word equality to `BRIDGE_FINISH_KEEP_TAC`.  The route refuses a non-numeral
modulus, a non-`2 EXP N` factor, a factor below the modulus, or a reduction
constant above the route's structural limit (4096 steps).

## 3. Kernel captures (sequential, capped)

Each run was performed alone under `tools/cap.sh --timeout 900 8G`, with
`free -g` / `tools/mem_guard.sh capture --cap 8G` checked beforehand.  No cap
fired.

### ARM width 6

```
tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
  --task arm.bignum_tomont_dev_n6.P_TOMONT_DEV_N6_CORRECT --arch arm \
  --statement research/dev-corpus/tomont/query_tomont_dev_n6.txt \
  --library-dir .bench/t111141/lib --extra-module dev_moduli_tomont \
  --answer .bench/t111141/arm_n6.answer \
  --object research/dev-corpus/tomont/bignum_tomont_dev_n6.o \
  --mc-name bignum_tomont_dev_n6_mc --exec-name P_TOMONT_DEV_N6_EXEC \
  --sealed-manifest research/dev-corpus/tomont/sealed-manifest.json \
  --cap 8G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111141/work_arm_n6
```

Actual verdict line:

```
===VERDICT=== status=checked theorem=P_TOMONT_DEV_N6_CORRECT conclusion_sha256=05f0145393c4ef37b18e4b15f825094bfb935312a1b3b171715547613740a646 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=04b3571a737780fe0444be83bfad979d9503186c6c91f2c290ccbb6477e42a4e
```

`answer_sha256=1eb6e9f5f7299b06d81829f0676773e088904ea6567c3d4d650b80aadb766aaf`;
`helper_library dev_moduli_tomont.cmx sha256=3d171bac68173701982bf051a9c74806e63a475903ee941d64b4335b6b090636`;
capture elapsed `413.699 s`; residual closed.

### x86 width 6

```
tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
  --task x86.bignum_tomont_x86_n6.P_TOMONT_X86_N6_CORRECT --arch x86 \
  --statement research/dev-corpus/tomont/query_x86_tomont_n6.txt \
  --library-dir .bench/t111141/lib --extra-module dev_moduli_tomont \
  --answer .bench/t111141/x86_n6.answer \
  --object research/dev-corpus/tomont/bignum_tomont_x86_n6.o \
  --mc-name bignum_tomont_x86_n6_mc --exec-name P_TOMONT_X86_N6_EXEC \
  --sealed-manifest research/dev-corpus/tomont/sealed-manifest.json \
  --cap 8G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111141/work_x86_n6
```

Actual verdict line:

```
===VERDICT=== status=checked theorem=P_TOMONT_X86_N6_CORRECT conclusion_sha256=3004f3dab6d68fb4629171827467d0e4de0a13d68aff007b0f443db180474d65 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=778f3beec6d2afcbea69ac9e9bf34231fa360b8b5d77f774cadd93b301a266ff
```

`answer_sha256=347e4226c1751011b63659e644d0c4a116557f28f1ea7f7ca3faa66e8611f092`;
`helper_library dev_moduli_tomont.cmx sha256=3d171bac68173701982bf051a9c74806e63a475903ee941d64b4335b6b090636`;
capture elapsed `490.477 s`; residual closed.  The capture
used the sealed script's documented constructor retry
(`exec_ctor=X86_MK_CORE_EXEC_RULE`, `exec_ctor_mode=retry-after-bytes-loaded-mismatch`).

### ARM width 9

```
tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
  --task arm.bignum_tomont_dev_n9.P_TOMONT_DEV_N9_CORRECT --arch arm \
  --statement research/dev-corpus/tomont/query_tomont_dev_n9.txt \
  --library-dir .bench/t111141/lib --extra-module dev_moduli_tomont \
  --answer .bench/t111141/arm_n9.answer \
  --object research/dev-corpus/tomont/bignum_tomont_dev_n9.o \
  --mc-name bignum_tomont_dev_n9_mc --exec-name P_TOMONT_DEV_N9_EXEC \
  --sealed-manifest research/dev-corpus/tomont/sealed-manifest.json \
  --cap 8G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111141/work_arm_n9
```

Actual verdict line:

```
===VERDICT=== status=checked theorem=P_TOMONT_DEV_N9_CORRECT conclusion_sha256=9993e1bdc7c0233e74b58cfcd9e62d75ee20af770cfa965282b9f3fea49a32e6 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=56e97e635f5ffd38e963d5210331d1c408347997080e669b7487593a77ef8d70
```

`answer_sha256=8dc24bc2778da31fc258b497654c821b2bacdb060cf18d11bcc6c76bf5d4f476`;
`helper_library dev_moduli_tomont.cmx sha256=3d171bac68173701982bf051a9c74806e63a475903ee941d64b4335b6b090636`;
capture elapsed `679.343 s`; residual closed.

All three verdicts are `status=checked`, `hyp=0`, `frees=0`,
`axiom_mask=1,2,3`.

## 4. Scope and honesty notes

This is a private synthetic-corpus witness, not a benchmark coverage or
admission claim.  The modulus family makes `R = 3 (mod p)` so the private
routine's forward conversion is a tripling; the generic route derives the
reduction constant from the modulus definition rather than hard-coding it, but
the decoded constructor is matched to the private routine's two `ref_add`
steps.  No reserve target was spent, no benchmark proof was consulted, and
`research/sealed/reserve-populations.json` (v1) was not modified.

## 5. Reserve population v2 (witness-backed, no spend)

v1 (`research/sealed/reserve-populations.json`, SHA-256
`3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329`) is
frozen and byte-identical.  Its recorded witness source is preserved as the
committed byte snapshot
`research/sealed/reserve-populations-v1-witnesses.json` (SHA-256
`bc4579d12b08f58bfeec26bc5b272c743c15deb5abad86e60356050ddabc1ebb`), so
`--check` still verifies the historical v1 artifact after the live witness
table grew; fixture registries without the snapshot still verify against the
live witness table and reject witness drift.

The new deterministic versioned preregistration is
`research/sealed/reserve-populations-v2.json` (`schema`
`tekmerion.reserve-populations/v2`, `protocol_version`
`reserve-populations/v2`).  Tool changes are additive in
`tools/reserve_populations.py` (`SCHEMA_V2`, `build_registry_v2`,
schema-dispatched `verify_registry`, `--schema-version`; v1 write/check path
preserved).  v2 applies the same witness-backed assignment rule at its own
registration time: the three `forward_montgomery_conversion` reserve ids are
assigned Population A, the remaining 30 stay B.

Actual tool output (no spend; `spend_permitted true` is selection-mode
eligibility, `spended false` is the spend state, and the spent record is
untouched):

```text
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v2.json --check
schema tekmerion.reserve-populations/v2
check: OK total=33 assigned_A=3 assigned_B=30 eligible_A=3 eligible_B=0 spendable_total=3 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v2.json --select A
population A
cap 4 max_targets 4
assigned_ids_sorted arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT,arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
eligible_ids_sorted arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT,arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
selected_task_ids arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT,arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
spend_permitted true
spended false
spend_statement 3 witness-backed Population A id(s) selected; no spend occurs in select mode and a preregistered run is still required
$ python3 tools/reserve_populations.py --check
check: OK total=33 assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0 reserve_spent_this_operation=0
```

`research/axis-a/sealed-reserve-spent.json` was not modified and no reserve
id was marked spent.  The ARM witness covers both ARM reserve widths through
its arch and same typed shape; the x86 witness covers the x86 reserve query.

## 6. Refreeze / identity protocol (src/tools/emit.rs changed)

Release build (6G cap; before/after):

```text
before: f5ea0e98d8c980418b81a04cc8bdf3bc8ac384417a7b7dd5363fa78d4a1408b4 target/release/emit
        e439ca652fa1d71f4ba1a976a57e1da630d2f7970990b3fe4b77262777d897c8 target/release/emit_x86
after:  aea052ba1f921e587fd419219fd2a093e26d87e2d067cb6d8d977895d10079ed target/release/emit
        021c623bdb0823cb85a8d2378c9471f28057ad4eaa29885e87c5a3a599d5e0bf target/release/emit_x86
Cargo.lock 1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1 (unchanged)
```

Double freeze was byte-identical, and `research/sealed/frozen.json` was
refreshed to the same bytes:

```text
$ python3 tools/freeze_sealed_engine.py --out .bench/t111141/frozen_run1.json
freeze_sealed_engine: wrote .bench/t111141/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out .bench/t111141/frozen_run2.json
freeze_sealed_engine: wrote .bench/t111141/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
byte_identical=yes
d8e77f7d6fe1e5c81af35d0274e00427ac74408fe6616ec81ee9c330f07279b4  .bench/t111141/frozen_run1.json
d8e77f7d6fe1e5c81af35d0274e00427ac74408fe6616ec81ee9c330f07279b4  .bench/t111141/frozen_run2.json
d8e77f7d6fe1e5c81af35d0274e00427ac74408fe6616ec81ee9c330f07279b4  research/sealed/frozen.json
$ python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
cap.sh: preflight memory available_gb=68 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
store: emit digest=aea052ba1f921e587fd419219fd2a093e26d87e2d067cb6d8d977895d10079ed uncompressed=6162280 stored=1774504 path=research/sealed/artifacts/sha256/aea052ba1f921e587fd419219fd2a093e26d87e2d067cb6d8d977895d10079ed.xz
store=ok stored=2 total_store_bytes=70203028 budget_bytes=20971520
$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
cap.sh: preflight memory available_gb=68 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
verify: emit ok digest=aea052ba1f921e587fd419219fd2a093e26d87e2d067cb6d8d977895d10079ed bytes=6162280 stored=1774504 path=research/sealed/artifacts/sha256/aea052ba1f921e587fd419219fd2a093e26d87e2d067cb6d8d977895d10079ed.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

Baseline cmadd answer unchanged (`316f7887...`, 249701 B) and the
non-regression suite reported `total=30 diff=0` (all 30 rows MATCH).
Debug emitters were rebuilt (`target/debug/emit`
`6c76f3b7e2b70db5a88c6cf8275cb1fd542dd86929ca575bc81fa43a816f02c3`,
`target/debug/emit_x86`
`8787f10f976c420ba0bedd9b8bdc696aa148ec4a20dfc051463ba5a2f748913c`), and the
identity-only 279-row census refresh reported:
`before_rows 279`, `after_rows 279`, `task_order_identical True`,
`task changed=0`, `emission_path changed=0`, `emitted_sha256 changed=0`,
`audit_sha256 changed=0`, `matches changed=0`, `command changed=0`;
`before_matches {'yes': 233, 'no': 46}`,
`after_matches {'yes': 233, 'no': 46}`.

Derived checks (all under 6G cap):

```text
evidence_dimensions --refresh-emission: rows 279 changed 0 emitter_source_sha256 21ef014a94999271e48b2f1904657a60a29d710f8eba6bb6f22ba89b1ec2db69
evidence_dimensions --check-dimensions: rows 279 dimensions_checked 2511 policy_differences_recorded 0 allowed_transitions 0 policy_regressions 0
current_evidence --check: BASE_ROWS 279 EVENTS_APPLIED 165 REJECTIONS 0 ACCEPTED_TASKS 279 RESOLVED_IDENTITIES 279 MISSING 0
provenance_profiles.sh --check: OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
refresh_construction_record_hashes.py: updated_records 5 (emit.rs sha -> 33fdc3a7d92e25942fb93294e36701d8f2fbc10c04323f519f53ec5f4dd30c4f), regenerated hand-choices.csv
research_dashboard.py: wrote research/DASHBOARD.md (30735 bytes), research/dashboard.json (50788 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
research_dashboard.py --check: OK (accepted=279/898, unsupported=619)
tools/arith_boundary.py --check: baseline proof_string_blocks=82 proof_string_bytes=385893 emit_lines=44357 emit_bytes=2017370 delta_lines=157 delta_bytes=6347; refusals=0; check=ok
research/experiments/xcii708/report.py: report: OK
```

Tests: full Rust suite `cargo test --offline --no-fail-fast` passed
206 suites, 2605 passed, 0 failed, 9 ignored (cap 6G, rc=0); clippy
`--all-targets -- -D warnings` rc=0; Python suite `python3 -m unittest
discover -s tests -p 'test_*.py'` ran 204 tests, OK (skipped=1), including the
new v2 and scope expectations.  Focused forward-route Rust tests: 3 passed
(`forward_montgomery_*`).
