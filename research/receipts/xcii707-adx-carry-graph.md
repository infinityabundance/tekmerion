# XCII.707 — `lg`/`adx` independent carry-chain dependency graph (T11.112.8)

- **Task:** T11.112.8 (P1), `lg`/`adx` independent carry-chain dependency graph.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Outcome in one line:** a new architecture-neutral certified dependency graph in
  `src/tools/arith_derive/carry_graph.rs` models word/product nodes, per-flag
  reaching-definition versions, instruction provenance, explicit chain
  certification/obligations and exact combine via `compose_flag_pair`; the x86
  adapter lifts decoded steps through `lift_flag_chains` + `x86_flag_model`, the
  ARM adapter feeds the same certificate layer through
  `derive::default_semantics`, and the concrete decoded p256 de-Montgomery
  object certifies its dual CF/OF chains and combines the first-block pair into
  four exact compositions while the generated `adx`/`lg` objects record named
  route blockers. Release engine/refreeze/identity evidence was refreshed per
  XCII.702; no coverage or kernel-proof claim is made.

No human proof or locked proof file was read. The proof lock status and the
zero-line exposure log are recorded in §8. All `.bench/**` scratch is
git-ignored.

## 1. Resource record

Before the heavy runs (`.bench/xcii707` scratch; `free -g` and `mem_guard`
recorded before build/freeze/census):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          36          69           0          20          89
Swap:            125          29          95
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  112G  92% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=89 full_avg10=2.09 class=custom class_cap_gb=6 recommended_gb=29 chosen_gb=6 verdict=allow reason=ok
```

Every cargo/proof-like heavy command ran through `tools/cap.sh` or
`tools/cap_cargo.sh` with a 6G cap, one process at a time, with
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii707/sessions.jsonl`.
All preflight lines printed `verdict=allow` and no cap fired. The ledger has 39
sessions; its two nonzero entries (rc=101, 223.512 s and 53.624 s) are the two
pre-census full-suite runs whose only failure was the expected stale
`emitter_source_sha256` in the evidence-lifecycle reproducibility test; the
post-census full suite returned rc=0. No proof build was run; disk stayed well
above 3 GB free.

## 2. Deliverable 1 — shared certified carry-chain dependency graph

New module `src/tools/arith_derive/carry_graph.rs` (exported through
`src/tools/arith_derive/mod.rs` via `mod carry_graph;` and `pub use
carry_graph::*;`). It contains no routine id, register literal, modulus or
mnemonic-to-flag decision.

Typed model:

- `InstructionProvenance` — decoded instruction index, mnemonic, width, carry
  flag read with reaching version, and per-flag writes with `FlagEffect` and
  reaching version.
- `ValueNode`/`ValueKind` — word and product-low/product-high nodes, defining
  instruction and using segments/products, built deterministically by symbol.
- `ProductNode` — decoded widening product (`mulx` on x86): low/high/left/right
  and instruction provenance.
- `CarrySegment` — one lifted equation with `CarryFlag` (`Cf`, `Of`, or ARM
  `C`), `flag_in`/`flag_out` reaching versions, `flag_in_is_zero`, result/left/
  right operands and owning chain id.
- `CarryChain` + `ChainState::{Uncertified, Certified(Box<ChainCertificate>)}` —
  maximal continuous runs split at a flag-version mismatch/zeroing clobber;
  `FlagClobber` records every unaccounted write of a carry flag.

Adapters:

- `CarryGraph::from_x86_steps(&[Step])` calls the existing
  `multiflag::lift_flag_chains` and walks the same body through the authoritative
  `flags::x86_flag_model`, cross-checking the lift's read/write versions against
  provenance.  An unmodelled instruction is refused (`CarryGraphRefusal`), not
  skipped.  `movabs` and `not` were added to the authoritative flag model as the
  genuine flag-neutral x86 forms they are (`flags.rs`), and `multiflag` now
  routes `movabs` through its move arm; this allows real decoded objects with
  those instructions to lift without weakening any refusal.
- `CarryGraph::from_arm_steps(&[Step])` uses `derive::default_semantics` and
  `derive::instruction_effects` to build the same `CarrySegment`/value/chain
  nodes and proceeds through the same assembly, certification and obligation
  renderer.  There is no ARM-specific certificate or obligation copy.

Certification and combine:

- `CarryGraph::certify_chain(id)` and the standalone
  `certify_chain_segments(flag, width, &[FlagEquation])` are the only
  constructors of `ChainCertificate` (private fields).  They check segment
  width agreement, non-empty operands, equation coefficient orientation,
  matching carry-in/carry-out terms and labels, strictly ordered versions, and
  adjacent flag-version continuity (refusing `FlagClobbered`), then build an
  `EliminationCertificate` whose equations are the exact per-segment linear
  relations and whose result is their exact sum, and replay it with
  `EliminationCertificate::check()`.
- `CarryGraph::combine`/`combine_cf_of` require both chains independently
  `Certified`, equal widths, distinct flags, a shared producer-result/consumer-
  left destination, and no intervening unaccounted write of either chain's carry
  flag in the producer→consumer interval.  Each shared link composes with
  `multiflag::compose_flag_pair`, returning the existing `Composition`.
  Refusals are typed (`UncertifiedChain`, `WidthMismatch`,
  `InterveningClobber`, `DestinationNotShared`, `ReusedDestination`,
  `Composition`, etc.).
- `CarryGraph::render_obligations` and
  `ChainCertificate::render_obligations` / `CombinedContribution::render_obligations`
  give deterministic structured text (width check, per-segment equation,
  flag-link versions, certificate replay, exact relations) suitable for
  proof-producing integration.  No axiom is added.

Unit tests in the module (`carry_graph::tests`):

1. `two_independent_chains_certify_and_combine`
2. `combine_refuses_when_one_chain_is_uncertified`
3. `certifier_refuses_cf_and_of_clobbers`
4. `combine_refuses_intervening_flag_clobber`
5. `width_mismatch_and_32_vs_64_are_distinguished`
6. `combine_refuses_missing_and_reused_destination`
7. `ordering_is_deterministic_and_combine_reports_obligations`
8. `flag_identity_comes_from_the_model_not_the_mnemonic`
9. `concrete_p256_demont_decoded_graph`
10. `concrete_dev_adx_and_lg_are_single_chain_or_legacy`
11. `arm_shared_adapter_certifies_decoded_demont_chain`

Focused command and summary (the two extra names matched by the filter are
existing unrelated `carry_graph` tests):

```console
$ tools/cap_cargo.sh --timeout 900 6G -- cargo test --offline --lib carry_graph -- --nocapture
cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=88 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
running 13 tests
test tools::arith_derive::carry_graph::tests::arm_shared_adapter_certifies_decoded_demont_chain ... ok
test tools::arith_derive::carry_graph::tests::certifier_refuses_cf_and_of_clobbers ... ok
test tools::arith_derive::carry_graph::tests::combine_refuses_intervening_flag_clobber ... ok
test tools::arith_derive::carry_graph::tests::combine_refuses_missing_and_reused_destination ... ok
test tools::arith_derive::carry_graph::tests::combine_refuses_when_one_chain_is_uncertified ... ok
test tools::arith_derive::carry_graph::tests::concrete_dev_adx_and_lg_are_single_chain_or_legacy ... ok
test tools::arith_derive::carry_graph::tests::concrete_p256_demont_decoded_graph ... ok
test tools::arith_derive::carry_graph::tests::flag_identity_comes_from_the_model_not_the_mnemonic ... ok
test tools::arith_derive::carry_graph::tests::ordering_is_deterministic_and_combine_reports_obligations ... ok
test tools::arith_derive::carry_graph::tests::two_independent_chains_certify_and_combine ... ok
test tools::arith_derive::carry_graph::tests::width_mismatch_and_32_vs_64_are_distinguished ... ok
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 1090 filtered out; finished in 0.00s
cap.sh: group=1059148 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.035
```

## 3. Deliverable 2 — concrete decoded development application

Committed fixtures (decoded listings only; no proof files) are under
`tests/fixtures/xcii707/` and were parsed by `disasm::parse_disassembly`
(x86 through `trim_x86_prefix`, as in the emitter).  Source/fixture digests are
in `research/experiments/xcii707/object-sha256.txt`:

```text
16e211b5f27780a7cdfb321a50af2730453d7f8ab079851129b7285c5fbfb47d  .bench/s2n-bignum/x86/p256/bignum_demont_p256.o
db42ed9ed5026a996ee140b4f461b2fff7633e20fea092e24bdd703f753e24ac  research/dev-corpus/mont/bignum_demont_x86_adx_n4.o
f89c485f7550d4ff98f09b85f5bfcec53502dc349c0a1314029e3d408a68b928  research/dev-corpus/mont/bignum_demont_x86_lg_n4.o
cb096323781707c52fa6eecf6bdfd36d031e495a5a73efb42d3aa25fc3baaa6a  research/dev-corpus/mont/bignum_demont_dev_n4.o
```

`research/experiments/xcii707/decoded-report.txt` is produced deterministically
by `examples/xcii707_carry_graph.rs`:

```console
$ tools/cap_cargo.sh --timeout 900 6G -- cargo run --offline --example xcii707_carry_graph
cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=88 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized] target(s) in 13.44s
     Running `target/debug/examples/xcii707_carry_graph`
cap.sh: group=993149 rc=0 sampled_group_peak_rss_kb=2995340 max_process_vmhwm_kb=3123364 elapsed_s=13.466
```

Verbatim report excerpts (`research/experiments/xcii707/decoded-report.txt`,
sha256 `21a43cf7ce7cf3968650a0787d0e8170a9e571958fcc5d4bb1a0afeba16192db`):

```text
P256 instructions=46 mulx=8 adcx=10 adox=8 products=8 segments=18 chains=4 clobbers=6
P256 cf_chains=[0, 2] of_chains=[1, 3]
P256 certified chain=0 flag=CF width=64 segments=5 relation=r10@2 + r11@2 + r9@1 + rbx@2 + rsi@2 + (B-1)*CF@3 + (B-1)*CF@4 + (B-1)*CF@5 + (B-1)*CF@6 + B*CF@7 = lo@0 + lo@1 + lo@2 + lo@3 + qword ptr [rsi+0x8] + qword ptr [rsi] + r10@1 + r11@1 + rbx@1 + rsi@1
P256 certified chain=2 flag=CF width=64 segments=5 relation=r11@3 + r8@2 + r9@3 + rbx@4 + rsi@4 + (B-1)*CF@10 + (B-1)*CF@11 + (B-1)*CF@12 + B*CF@13 + (B-1)*CF@9 = lo@4 + lo@5 + lo@6 + lo@7 + r10@2 + r11@2 + r8@1 + r9@2 + rbx@3 + rsi@3
P256 certified chain=1 flag=OF width=64 segments=4 relation=r10@1 + r11@1 + rbx@1 + rsi@1 + (B-1)*OF@3 + (B-1)*OF@4 + (B-1)*OF@5 + B*OF@6 = hi@0 + hi@1 + hi@2 + hi@3 + qword ptr [rsi+0x10] + qword ptr [rsi+0x18]
P256 certified chain=3 flag=OF width=64 segments=4 relation=r8@1 + r9@2 + rbx@3 + rsi@3 + (B-1)*OF@10 + B*OF@11 + (B-1)*OF@8 + (B-1)*OF@9 = hi@4 + hi@5 + hi@6 + hi@7 + qword ptr [rsi] + rbx@2 + rsi@2
P256_COMBINED
combined chains=0,1 flags=CF,OF width=64 links=4
combine-obligation kind=BothChainsCertified satisfied=true detail=chain 0 (CF) and chain 1 (OF) are certified
combine-obligation kind=WidthAgreement satisfied=true detail=both chains are 64-bit
combine-obligation kind=NoInterveningClobber satisfied=true detail=no unaccounted carry-flag write in 10->12,13->16,17->19,20->22
combine-obligation kind=SharedDestination satisfied=true detail=4 shared destination link(s)
combine-obligation kind=ExactComposition satisfied=true detail=4 exact elimination(s) replayed via compose_flag_pair
link producer_chain=1 producer_segment=1 consumer_chain=0 consumer_segment=2 instructions=10->12 shared=r10@1 relation=r10@2 + B*OF@3 + B*CF@4 = qword ptr [rsi+0x10] + hi@0 + lo@1 + CF@3
link producer_chain=1 producer_segment=3 consumer_chain=0 consumer_segment=4 instructions=13->16 shared=r11@1 relation=r11@2 + B*OF@4 + B*CF@5 = qword ptr [rsi+0x18] + hi@1 + lo@2 + OF@3 + CF@4
link producer_chain=1 producer_segment=5 consumer_chain=0 consumer_segment=6 instructions=17->19 shared=rbx@1 relation=rbx@2 + B*OF@5 + B*CF@6 = hi@2 + lo@3 + OF@4 + CF@5
link producer_chain=1 producer_segment=7 consumer_chain=0 consumer_segment=8 instructions=20->22 shared=rsi@1 relation=rsi@2 + B*OF@6 + B*CF@7 = hi@3 + qword ptr [rsi] + OF@5 + CF@6
```

The `p256` object is a concrete dual-chain decoded instance: 46 trimmed
instructions (the fixture listing has 47 lines including the trimmed
`endbr64`), 8 `mulx`, 10 `adcx`, 8 `adox`, 8 product nodes, 18 segment nodes,
four chains split into two CF runs of 5 and two OF runs of 4 by the zeroing
`xor` clobber, 6 recorded clobbers, all chains independently certified, and the
first-block CF+OF combine succeeds with four exact `compose_flag_pair`
compositions.  The `combine` order `chains=0,1` is deterministic.

Remaining x86 `lg`/`adx` family (same report, verbatim lines):

```text
ADX instructions=46 mulx=8 adcx=4 adox=0 products=8 segments=7 chains=2 cf_chains=2 of_chains=0 clobbers=5
LG instructions=44 mulx=0 adcx=0 adox=0 imul=4 mul=4 sub=0 sbb=10 products=0 segments=14 chains=4 cf_chains=4 of_chains=0 clobbers=32
```

- **`adx` named blocker:** the decoded generated object has 4 `adcx` and **0**
  `adox`: its carry structure is a single CF chain (4 `adcx` segments) plus a
  second CF run of three `sbb` segments after the `cmc` clobber, with no OF
  chain.  The existing `shape::classify_mulx_dual_carry` requires both `adcx`
  and `adox` and therefore still refuses with `dual-carry-missing-chain`.
  The graph now supplies the exact per-chain certificate/obligation record and
  the clobber provenance; it does not claim a dual-chain shape or alter the
  recogniser.
- **`lg` named blocker:** the decoded generated object has 4 `imul`, 4 `mul`,
  10 `sbb`/`sub` borrow instructions, no `mulx`, no `adcx` and no `adox`
  (products=0); it is the legacy `imul`/one-operand-`mul`/borrow-chain fold, not
  an ADX chain.  The graph records its 14 CF segments in 4 continuous chains
  and 32 clobbers (including the `imul`/`mul` CF/OF writes), with no OF chain.
- XCII.642 already recorded both n=4 kernel captures refused with
  `Failure("NO_TAC")`.  No generic proof-producing route was integrated here
  because the structural shapes do not match the dual-chain recogniser and no
  new close is proved; refusing rather than weakening the recogniser is the
  sound outcome.  No coverage claim is made.

## 4. Deliverable 3 — ARM constructor transfer

The certificate/obligation/combine layer is shared with ARM rather than
copied: `CarryGraph::from_arm_steps` consumes decoded AArch64 `Step`s through
`derive::default_semantics` and builds the same typed nodes; the ARM decoded
dev-corpus demont fixture (`26` instructions) yields `7` segments, one
continuous `C` chain, and certifies through the same
`certify_chain`/`EliminationCertificate::check` path (report verbatim):

```text
ARM instructions=26 segments=7 chains=1 chain=0 flag=C width=64 segments_in_chain=7
...
  segment instruction=10 mnemonic=subs width=64 flag_in=- flag_out=C@1 result=x3@2 left=x3@1 right=x6@1 relation=x3@1 + B*C@1 = x3@2 + x6@1
  segment instruction=13 mnemonic=sbcs width=64 flag_in=C@1 flag_out=C@2 result=x4@2 left=x4@1 right=x6@2 relation=x4@1 + B*C@2 = x4@2 + x6@2 + C@1
  ...
  segment instruction=22 mnemonic=sbc width=64 flag_in=C@6 flag_out=- result=x5@4 left=x5@3 right=xzr relation=x5@3 = x5@4 + C@6
  composed=x2@2 + x3@1 + x3@3 + x4@1 + x4@3 + x5@1 + x5@3 + (B-1)*C@1 + (B-1)*C@2 + (B-1)*C@3 + (B-1)*C@4 + (B-1)*C@5 + (B-1)*C@6 = x2@3 + x3@2 + x3@4 + x4@2 + x4@4 + x5@2 + x5@4 + x6@1 + x6@2 + x6@3 + x6@4
  check certificate-replayed
```

(Report line is `right=xzr`; the abbreviated `...` above replaces unchanged
obligation/check lines only.)

Remaining ARM integration blocker: the production ARM Montgomery constructor
still uses the guarded close (`mont_reduction_close` gating is
`unguarded && arch == "x86"`); there is no unguarded ARM Montgomery development
instance or byte-identical proof validation for switching that constructor to
the shared scope layer yet.  Therefore no production ARM route was changed
(the 30/30 regression includes all ARM demont answers and is `diff=0` below),
and no separate ARM-only library was added.

## 5. Refreeze, artifacts, baseline and 30/30 regression

Before rebuild:

```text
04f3aac95a6333fc807150b04dd975b718ee6a6c286ea381409eca8229ee1feb  target/release/emit
7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
6136960 target/release/emit
6282952 target/release/emit_x86
2392 Cargo.lock
```

Release build (capped 6G, `CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`):

```console
$ ... tools/cap.sh --timeout 3600 6G -- cargo build --release --offline
cap.sh: preflight memory available_gb=88 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 1m 13s
cap.sh: group=1028038 rc=0 sampled_group_peak_rss_kb=2858544 max_process_vmhwm_kb=2314500 elapsed_s=73.829
```

After rebuild:

```text
609aa2dd9224e95be1d58baad90df78b243d0fa1fe8eb1742792d06607f5fe4a  target/release/emit
fe00cd88eea0dff72343e271e680edbf09136dd0fad8d7e9ca5fea1c04803362  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
6143208 target/release/emit
6289184 target/release/emit_x86
2392 Cargo.lock
```

Deterministic refreeze twice (byte-identical) and update
`research/sealed/frozen.json`:

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii707/frozen_run1.json
cap.sh: preflight memory available_gb=88 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: wrote .bench/xcii707/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1031227 rc=0 sampled_group_peak_rss_kb=29460 max_process_vmhwm_kb=37192 elapsed_s=0.069
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii707/frozen_run2.json
cap.sh: preflight memory available_gb=88 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: wrote .bench/xcii707/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=1031295 rc=0 sampled_group_peak_rss_kb=29316 max_process_vmhwm_kb=37048 elapsed_s=0.069
byte_identical=yes
25b4bad1e38a69bf8691c6780e8d997e4372a5c20d72275a8248035f774cd62a  .bench/xcii707/frozen_run1.json
25b4bad1e38a69bf8691c6780e8d997e4372a5c20d72275a8248035f774cd62a  .bench/xcii707/frozen_run2.json
25b4bad1e38a69bf8691c6780e8d997e4372a5c20d72275a8248035f774cd62a  research/sealed/frozen.json
```

Artifact store/verify (new additive blobs, mode 644 after store):

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
cap.sh: preflight memory available_gb=88 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
store: emit digest=609aa2dd9224e95be1d58baad90df78b243d0fa1fe8eb1742792d06607f5fe4a uncompressed=6143208 stored=1771144 path=research/sealed/artifacts/sha256/609aa2dd9224e95be1d58baad90df78b243d0fa1fe8eb1742792d06607f5fe4a.xz
store: emit_x86 digest=fe00cd88eea0dff72343e271e680edbf09136dd0fad8d7e9ca5fea1c04803362 uncompressed=6289184 stored=1799272 path=research/sealed/artifacts/sha256/fe00cd88eea0dff72343e271e680edbf09136dd0fad8d7e9ca5fea1c04803362.xz
store=ok stored=2 total_store_bytes=52329188 budget_bytes=20971520
cap.sh: group=1031405 rc=0 sampled_group_peak_rss_kb=145340 max_process_vmhwm_kb=161780 elapsed_s=2.044
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
cap.sh: preflight memory available_gb=88 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
verify: emit ok digest=609aa2dd9224e95be1d58baad90df78b243d0fa1fe8eb1742792d06607f5fe4a bytes=6143208 stored=1771144 path=research/sealed/artifacts/sha256/609aa2dd9224e95be1d58baad90df78b243d0fa1fe8eb1742792d06607f5fe4a.xz
verify: emit_x86 ok digest=fe00cd88eea0dff72343e271e680edbf09136dd0fad8d7e9ca5fea1c04803362 bytes=6289184 stored=1799272 path=research/sealed/artifacts/sha256/fe00cd88eea0dff72343e271e680edbf09136dd0fad8d7e9ca5fea1c04803362.xz
verify=ok artifacts=2 store=research/sealed/artifacts
cap.sh: group=1031545 rc=0 sampled_group_peak_rss_kb=65200 max_process_vmhwm_kb=64896 elapsed_s=1.373
-rw-r--r-- 1 one one 1771144 Dec 17 05:29 research/sealed/artifacts/sha256/609aa2dd9224e95be1d58baad90df78b243d0fa1fe8eb1742792d06607f5fe4a.xz
-rw-r--r-- 1 one one 1799272 Dec 17 05:29 research/sealed/artifacts/sha256/fe00cd88eea0dff72343e271e680edbf09136dd0fad8d7e9ca5fea1c04803362.xz
```

Staged blob sizes are checked before commit; both new `.xz` files are below
8,388,608 B.  The artifact store total remains above the tool's display budget
as before (additive store; no old blobs removed).

Baseline cmadd answer:

```console
$ target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --query .bench/xcii522/cmadd.statement.txt --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o --mode answer --out .bench/xcii707/baseline_original.answer
...
wrote .bench/xcii707/baseline_original.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii707/baseline_original.answer
249701 .bench/xcii707/baseline_original.answer
```

Debug emitter rebuild:

```console
$ ... tools/cap.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
    Finished `dev` profile [unoptimized] target(s) in 0.12s
cap.sh: group=1031627 rc=0 sampled_group_peak_rss_kb=306760 max_process_vmhwm_kb=154324 elapsed_s=0.136
94598bf7417aa55dc3d5ddb036de95cd0432111de94e21d097e1d68676919b56  target/debug/emit
0bd6b0bd771736e0bf25fa68907494e3232d189e4aed1aa104286e7c0fb3c723  target/debug/emit_x86
18760536 target/debug/emit
19157832 target/debug/emit_x86
```

30-case non-regression, `diff=0`:

```console
$ ... tools/cap.sh --timeout 900 6G -- python3 .bench/xcii690/nonreg.py
cap.sh: preflight memory available_gb=88 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
name rc sha bytes MATCH
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 want=f9e95c242bebbfd6 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 want=0dd3a8169b99fd28 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 want=43e574f701658515 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 want=eb8d0c4e6abca7f4 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 want=bd4904baaff7ae9d MATCH
arm_corpus_demont_n4         rc=0 0f873a8de4078e6a   8391 want=0f873a8de4078e6a MATCH
arm_corpus_demont_n5         rc=0 e958d3065c03a230   8959 want=e958d3065c03a230 MATCH
arm_corpus_demont_n6         rc=0 8a7820afc58b5680   9512 want=8a7820afc58b5680 MATCH
arm_corpus_demont_n7         rc=0 0cdda523537122f1  10070 want=0cdda523537122f1 MATCH
arm_corpus_demont_n8         rc=0 afab3a12a03112fc  10633 want=afab3a12a03112fc MATCH
arm_corpus_demont_n9         rc=0 5246160e9df83073  11191 want=5246160e9df83073 MATCH
x86_corpus_lg_n4             rc=0 1ed90f192fd86d71   2091 want=1ed90f192fd86d71 MATCH
x86_corpus_adx_n4            rc=0 c4f22d0660bce57e   2012 want=c4f22d0660bce57e MATCH
x86_corpus_sf_n4             rc=0 450fe53203317522   4077 want=450fe53203317522 MATCH
x86_corpus_lg_n5             rc=0 d270ca8c878e178c   2091 want=d270ca8c878e178c MATCH
x86_corpus_adx_n5            rc=0 c6c3322330baeb40   2012 want=c6c3322330baeb40 MATCH
x86_corpus_sf_n5             rc=0 fc4ab5ae4aad3ebf   4091 want=fc4ab5ae4aad3ebf MATCH
x86_corpus_lg_n6             rc=0 49c3f7e9f5f99df9   2091 want=49c3f7e9f5f99df9 MATCH
x86_corpus_adx_n6            rc=0 68c536dbc0f110e4   2012 want=68c536dbc0f110e4 MATCH
x86_corpus_sf_n6             rc=0 8426154ce5113281   4107 want=8426154ce5113281 MATCH
x86_corpus_lg_n7             rc=0 5aa5ecddf0391008   2091 want=5aa5ecddf0391008 MATCH
x86_corpus_adx_n7            rc=0 b86f3257fe8daf40   2012 want=b86f3257fe8daf40 MATCH
x86_corpus_sf_n7             rc=0 6fb07c202ff415b6   4124 want=6fb07c202ff415b6 MATCH
x86_corpus_lg_n8             rc=0 b2efd8e298b8b5dd   2091 want=b2efd8e298b8b5dd MATCH
x86_corpus_adx_n8            rc=0 583534da5ab248ee   2014 want=583534da5ab248ee MATCH
x86_corpus_sf_n8             rc=0 616961f3a1556c38   4139 want=616961f3a1556c38 MATCH
x86_corpus_lg_n9             rc=0 7310beca1acba622   2091 want=7310beca1acba622 MATCH
x86_corpus_adx_n9            rc=0 c960cedb3992e5df   2014 want=c960cedb3992e5df MATCH
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
cap.sh: group=1031802 rc=0 sampled_group_peak_rss_kb=209564 max_process_vmhwm_kb=189680 elapsed_s=5.756
```

Census refresh (279 rows) and identity-only compare:

```console
$ ... tools/cap.sh --timeout 3600 6G -- python3 tools/emission_census.py --tasks-file .bench/xcii700/tasks.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
cap.sh: preflight memory available_gb=88 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
wrote research/axis-a/current-emission.csv rows=279
compiler_revision 04a9bed5e7f361adc1ed63548f43817eeca85c94
emitter_source_sha256 a701f1ea76d2ae5e1c9e5df0331284cf53a6a5238517c29c0e07f98eadfbef56
...
cap.sh: group=1032086 rc=0 sampled_group_peak_rss_kb=335640 max_process_vmhwm_kb=190540 elapsed_s=241.609
$ python3 .bench/xcii707/compare_census.py
before_rows 279
after_rows 279
before_tasks_unique 279
after_tasks_unique 279
task_order_identical True
task changed=0
emission_path changed=0
emitted_sha256 changed=0
audit_sha256 changed=0
matches changed=0
command changed=0
compiler_revision changed=279
emitter_sha256 changed=279
emitter_bytes_sha256 changed=279
emitter_source_sha256 changed=279
before_matches {'yes': 233, 'no': 46}
after_matches {'yes': 233, 'no': 46}
...
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 matches=yes
x86.bignum_madd.BIGNUM_MADD_CORRECT emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 audit=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278 matches=no
```

Only the identity columns changed; every emitted/audit digest, matches count
and command stayed identical (`matches` yes=233/no=46).

## 6. Derived identity and checks

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 a701f1ea76d2ae5e1c9e5df0331284cf53a6a5238517c29c0e07f98eadfbef56
cap.sh: group=1038847 rc=0 sampled_group_peak_rss_kb=34976 max_process_vmhwm_kb=35660 elapsed_s=0.102
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
cap.sh: group=1039004 rc=0 sampled_group_peak_rss_kb=34656 max_process_vmhwm_kb=35572 elapsed_s=0.060
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
cap.sh: group=1039066 rc=0 sampled_group_peak_rss_kb=25644 max_process_vmhwm_kb=27200 elapsed_s=0.044
$ ... tools/cap.sh --timeout 600 6G -- sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
cap.sh: group=1039117 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.029
$ ... tools/cap.sh --timeout 600 6G -- python3 .bench/xcii700/refresh_construction_record_hashes.py
updated_records 0
regenerated hand-choices.csv
cap.sh: group=1039286 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.037
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (21750 bytes), research/dashboard.json (37969 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
cap.sh: group=1063322 rc=0 sampled_group_peak_rss_kb=25232 max_process_vmhwm_kb=32952 elapsed_s=0.257
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
cap.sh: group=1063373 rc=0 sampled_group_peak_rss_kb=25268 max_process_vmhwm_kb=34088 elapsed_s=0.255
```

The dashboard/CLAIMS diff is the census identity rows plus the TODO
open-item/blocks summary change for marking T11.112.8 complete (open items
1909→1908, review-intake open 88→87, current P0/P1 blockers 2→1); coverage
stays 279/898 and `research/axis-a/coverage.csv` was not modified.

## 7. Validation

Full Rust suite after the census refresh (single build job/test thread, 6G
cap):

```console
$ ... tools/cap_cargo.sh --timeout 1200 6G -- cargo test --offline --no-fail-fast
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.11s
cap.sh: group=1039540 rc=0 sampled_group_peak_rss_kb=396460 max_process_vmhwm_kb=364428 elapsed_s=54.051
$ python3 -c 'import re; text=open(".bench/xcii707/fulltest2.log").read(); res=re.findall(r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored", text); print("suites", len(res), "passed", sum(int(a) for a,b,c in res), "failed", sum(int(b) for a,b,c in res), "ignored", sum(int(c) for a,b,c in res)); print("failed_results", text.count("test result: FAILED"))'
suites 205 passed 2578 failed 0 ignored 9
failed_results 0
```

(The pre-refresh full-suite run failed only
`evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`
with `currently_reproducible: yes=0 no=46 unknown=233` because the census
source identity was stale; after the census refresh the suite is rc=0.)

Clippy (`-D warnings`, 6G cap):

```console
$ ... tools/cap_cargo.sh --timeout 1200 6G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized] target(s) in 9.92s
cap.sh: group=1057806 rc=0 sampled_group_peak_rss_kb=1171248 max_process_vmhwm_kb=1096636 elapsed_s=9.967
```

Python suite (6G cap):

```console
$ ... tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
...
Ran 146 tests in 25.044s
OK
cap.sh: group=1051026 rc=0 sampled_group_peak_rss_kb=185392 max_process_vmhwm_kb=234540 elapsed_s=25.104
```

Proof lock / exposure status:

```console
$ python3 tools/proof_access.py status
...
  "content_read": false,
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
...
  "state_manifest_used_for_locked": false
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Receipt lint and marginal-cost check:

```console
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=36 measured_kernel_sessions=2283 measured_elapsed_s=98637.398 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
```

## 8. Changed files, evidence and honesty/limits

New:
- `src/tools/arith_derive/carry_graph.rs`
- `examples/xcii707_carry_graph.rs`
- `tests/fixtures/xcii707/bignum_demont_p256.dis`
- `tests/fixtures/xcii707/bignum_demont_x86_adx_n4.dis`
- `tests/fixtures/xcii707/bignum_demont_x86_lg_n4.dis`
- `tests/fixtures/xcii707/bignum_demont_dev_n4.dis`
- `research/experiments/xcii707/README.md`,
  `research/experiments/xcii707/decoded-report.txt`,
  `research/experiments/xcii707/object-sha256.txt`
- `research/sealed/artifacts/sha256/609aa2dd9224e95be1d58baad90df78b243d0fa1fe8eb1742792d06607f5fe4a.xz`
  (1,771,144 B) and
  `research/sealed/artifacts/sha256/fe00cd88eea0dff72343e271e680edbf09136dd0fad8d7e9ca5fea1c04803362.xz`
  (1,799,272 B), both mode 644
- this receipt.

Modified:
- `src/tools/arith_derive/mod.rs` (module/export),
- `src/tools/arith_derive/flags.rs` (`movabs`/`not` flag-neutral model),
- `src/tools/arith_derive/multiflag.rs` (`movabs` move arm),
- `research/sealed/frozen.json`,
- `research/axis-a/current-emission.csv`,
- `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md`,
- `TODO.md` (T11.112.8 marked complete with named blockers; T11.112.9 not
  started).

No coverage/ledger cells, proof files or historical receipts were modified.
The initial full-suite failure before census refresh and the ledger's two
expected nonzero entries are recorded in §1 and §7. No new axioms or kernel
proof claims are made; the certificate is an algebraic replay and the decoded
objects are development fixtures, not held-out/generalisation evidence. No HF
push was attempted; commits and pushes are to `staging` and the two secondary
remotes (`gitea-ssh`, `bitbucket`) only.

```console
$ sh tools/receipt_state.sh
base=04a9bed5e7f361adc1ed63548f43817eeca85c94 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```
