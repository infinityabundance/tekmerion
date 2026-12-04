# XCII.83 — cross-architecture, chain-scoped arithmetic coefficient (T8.10.1–T8.10.5)

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `4f37d78`.
- **Resources:** `free -g` before the runs: total 125, **available 24 GB**;
  project volume 173 GB free. The cap was `min(12 G, 24/3 G)` = **8 G**. Every
  test, clippy, build and gate ran through `tools/cap.sh --timeout <s> 8G --`,
  one at a time, with `CARGO_PROFILE_{TEST,DEV}_DEBUG=0`.

## 1. The defect (T8.10.1/T8.10.2)

`arith_b_coefficient` in `src/tools/emit.rs` decided the sign of the second
operand with two independent mnemonic scans over the **whole** decoded slice:

```rust
let subtracts = steps.iter().any(|s| matches!(s.mnemonic.as_str(), "sbcs" | "sbc"));
let accumulates = steps.iter().any(|s| matches!(s.mnemonic.as_str(), "adcs" | "adc"));
```

Two defects:

1. **Not cross-architecture.** x86-64 subtraction uses `sbb`, which
   `derive::x86_semantics` and `shape.rs` already model; the mnemonic list only
   knew ARM `sbcs`/`sbc` (and the non-mnemonic `sbc`), so an ordinary x86
   subtraction chain could never satisfy `(Sub, true, false)`.
2. **Not scoped.** `any()` over all decoded steps lets loop-control arithmetic
   and an unrelated carry chain elsewhere in the slice decide the sign.

## 2. The semantic source used

The decision now calls the existing instruction-semantic tables and the same
carry-chain machinery, via a new helper `derive::arith_chain_form` placed next
to `derive_accumulate_with` in `src/tools/derive.rs`. It consumes
`derive::default_semantics()` for AArch64 and `derive::x86_semantics()` for
x86-64. Both tables already map `adcs`/`adc` → `Form::Add` and
`sbcs`/`sbc` (ARM) / `sbb` (x86) → `Form::Sub`; no second mnemonic classifier
was added.

`arith_b_coefficient` is now:

```rust
fn arith_b_coefficient(arch, form, body, dest) -> Result<i64, &'static str> {
    let semantics = if arch == "x86" { derive::x86_semantics() } else { derive::default_semantics() };
    match (form, derive::arith_chain_form(body, &semantics, arch, dest)) {
        (VarArith::Add, Some(derive::Form::Add)) => Ok(1),
        (VarArith::Sub, Some(derive::Form::Sub)) => Ok(-1),
        _ => Err("arithmetic form disagrees with the decoded carry chain"),
    }
}
```

`Some(Form::Add)`/`Some(Form::Sub)` requires every classified step on the chain
to have that one form; an empty chain or two disagreeing forms yields `None`,
which is the same fail-closed refusal as before.

## 3. The scoping rule

`lower_arith_close` passes the decoded body of the plan's **principal phase**
(`plan.phases[plan.principal]`, the loop the plan already identifies as writing
the destination region) and the destination pointer register
(`regs[z]` from `C_ARGUMENTS`).

Inside `arith_chain_form`:

1. The chain is anchored at the **last store into the destination region**
   (`store_target(step) == dest`). The register that store writes is the
   destination-limb value.
2. Steps are walked backwards. A step is followed only if its semantic
   destination is a register still required by the chain; its real-register
   sources then become required too. A read-modify-write step keeps its own
   register required, so the previous definition is followed.
3. An add/sub form is classified only when it is on that chain, has a real
   register source, and is not carry materialisation
   (`is_self_carry_materialisation`, e.g. x86 `SBB r,r`, or `ADC Xd,XZR,XZR`).

Consequences: loop-control `subs`/`sub`/`cmp`/`dec` write registers that the
destination does not depend on, so they are not walked; carry materialisation is
excluded by the semantic flag; and an add/sub in a branch that stores to another
region is not on the chain. An ARM `sbcs`/x86 `sbb` on an unrelated path
therefore cannot flip the sign of an addition that writes the destination.

## 4. Tests

In `src/tools/emit.rs` (`backend_tests`):

- `the_second_operand_sign_is_read_from_the_decoded_carry_chain` — ARM
  `adcs`/`sbcs`, x86 `adc`/`sbb`; `+1` for Add, `-1` for Sub.
- `an_unrelated_carry_chain_does_not_set_the_sign` — an ARM body with an
  unrelated `sbcs` storing elsewhere plus loop-control `subs`, and an x86 body
  with an unrelated `sbb` plus `dec`, both still read `+1` for Add.
- `a_form_that_disagrees_with_its_carry_chain_is_refused` — statement/chain
  disagreement, both forms on one chain, an empty body, and a body with no store
  into the destination all refuse.

Observed:

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo test --offline --lib backend_tests::
running 25 tests
test tools::emit::backend_tests::an_unrelated_carry_chain_does_not_set_the_sign ... ok
test tools::emit::backend_tests::a_form_that_disagrees_with_its_carry_chain_is_refused ... ok
test tools::emit::backend_tests::the_second_operand_sign_is_read_from_the_decoded_carry_chain ... ok
...
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 364 filtered out
cap.sh: group=3875054 rc=0 sampled_group_peak_rss_kb=572804 max_process_vmhwm_kb=667596
```

## 5. Changelog correction (T8.10.3)

The sentence "Demonstrated with three and six consecutive refinements on
`iszero` and `mux`" is in the **`[0.4.0]`** entry (`CHANGELOG.md`); the `[0.4.1]`
entry does not contain it. It is corrected there to:

> Demonstrated with two consecutive refinements on `iszero` and five on `mux`
> (three and six refinement attempts respectively; receipt
> `xcii69-real-kernel-loop.md`).

Grounding: `research/receipts/xcii69-real-kernel-loop.md` records
`arm.bignum_iszero` in **3 attempts (2 consecutive refinements)** and
`arm.bignum_mux` in **6 attempts (5 consecutive refinements)**. Nothing else in
released history was altered. The `[0.4.1]` correctness note still describes the
published 0.4.1 code (the unscoped mnemonic scan); XCII.83 supersedes it and the
published crate is unchanged.

## 6. Published-crate build gate (T8.10.4)

A throwaway crate outside the repository was built against the live registry.
Its only dependency is `tekmerion = "=0.4.1"`; `main.rs` references the public
`Digest::of_label` API and prints its hex digest.

```
$ cat /tmp/tekmerion-published-check/Cargo.toml
[package]
name = "tekmerion-published-check"
version = "0.0.0"
edition = "2021"

[dependencies]
tekmerion = "=0.4.1"

$ cat /tmp/tekmerion-published-check/src/main.rs
fn main() {
    let digest = tekmerion::Digest::of_label("release-check");
    assert_eq!(digest.hex().len(), 64);
    println!("{}", digest.hex());
}

$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 1200 8G -- \
    cargo build --manifest-path /tmp/tekmerion-published-check/Cargo.toml
Updating crates.io index
     Locking 11 packages to latest compatible versions
  Downloaded tekmerion v0.4.1
  Downloaded 1 crate (6.2MiB) in 1.86s
   Compiling version_check v0.9.5
   ...
   Compiling sha2 v0.10.9
   Compiling tekmerion v0.4.1
   Compiling tekmerion-published-check v0.0.0 (/tmp/tekmerion-published-check)
    Finished `dev` profile [unoptimized] target(s) in 9.71s
cap.sh: group=3860258 rc=0 sampled_group_peak_rss_kb=962468 max_process_vmhwm_kb=981540

$ tools/cap.sh --timeout 120 2G -- /tmp/tekmerion-published-check/target/debug/tekmerion-published-check
ccfb5292560fb0230b250592d33fa3e845b0d3e0a5c2bbcf62106c45156b6fda
cap.sh: group=3860692 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

The registry resolved and the downloaded artifact built and ran. The lockfile
records

```
name = "tekmerion"
version = "0.4.1"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "2fe8abff24a67fd0e3a35d08dbbccbb10ad223b28c57e751e6fe47f8afed617e"
```

**Result: the published 0.4.1 artifact compiles and links as a dependency.**
This gate is added to `research/receipts/xcii79-release-0.4.0.md`. The 0.4.0 and
0.4.1 publishes were performed with `cargo publish --no-verify` and therefore
did **not** run this check at publication time; this receipt is its first run.

## 7. XCII.78 stash assessment (T8.10.5)

`git stash list`:

```
stash@{0}: On staging: XCII.78 WIP: principal-body emission (untested, from interrupted run)
```

`git stash show --stat stash@{0}`: one file, `src/tools/emit.rs`, **+705 lines,
0 deletions**, in three hunks:

1. a new 686-line `arith_add_close_arm` that renders the five-phase generic ARM
   addition close (two common walks, two one-source tails, one zero-fill pad)
   from the decoded `LoopPlan` and the statement;
2. a diagnostic `ROUTE_REASON reason=phase-detail …` loop in `build_short`;
3. an `arch == "arm" && form == VarArith::Add` branch in `build_short` that
   routes to `arith_add_close_arm` before the existing lowering.

Assessment: the patch is syntactically coherent and still applies cleanly to
the current tree (`git apply --check` succeeds at offsets 48, 48, 48), but it is
**not salvageable in this cycle**:

- it adds **no tests** and has never been run;
- its only target, the generic `arm.bignum_add`, **is** a registered benchmark
  task (`arm.bignum_add.BIGNUM_ADD_CORRECT`; see the correction note below);
- validating it means emitting the close and replaying the generic multi-exit
  addition in a real HOL Light kernel session — the exact obligation
  `xcii69-real-kernel-loop.md` records as still open ("the multi-phase/multi-exit
  close is not yet emitted"). That is a proof-build cycle, not a review item.

It was **not popped and not deleted**; it remains at `stash@{0}`.

**Correction (4 December 2026, XCII.87 / T9.5.5).** The original version of this
section said that "the generic `arm.bignum_add` ... is not among the 898 registered
tasks (`.bench`/`problems.json` has no `generic/bignum_add` entry)". That was wrong:
it conflated an **object-file path** (`generic/bignum_add`, which indeed has no
`.bench` entry) with the **benchmark task id**, which is registered. The ledger row
is (quoted verbatim from `research/axis-a/coverage.csv`):

```
"arm.bignum_add.BIGNUM_ADD_CORRECT","arm","add","","official_accepted","solver-free","structural","generated:research/receipts/xcii85-add-close.md"
```

`arm.bignum_add.BIGNUM_ADD_CORRECT` was the target of the XCII.75/76 work and is the
XCII.85 close. The assessment that the *stash* was not salvageable in that cycle
stands, for the reasons that remain true: it added no tests, had never been run, and
needs a real kernel replay. The missing task id was not one of those reasons.

## 8. Gates

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- cargo test --offline
running 389 tests (lib) ... test result: ok. 0 failed
all integration suites 0 failed; Doc-tests: 4 passed, 1 ignored
cap.sh: group=3876371 rc=0 sampled_group_peak_rss_kb=1129052 max_process_vmhwm_kb=844200
```

This is the final run on the committed tree (an earlier run at group=3870346 was
before the last store-form narrowing; the targeted `backend_tests::` and clippy
were re-run after that narrowing and are quoted below).

$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 1200 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized] target(s) in 2.73s
cap.sh: group=3875360 rc=0 sampled_group_peak_rss_kb=1004692 max_process_vmhwm_kb=488652

$ tools/cap.sh --timeout 600 4G -- bash tests/ix89/structure_routing_contract.sh \
    --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
    --shape-src src/tools/shape.rs --binary target/debug/emit --require-count 6
ROUTE_CONTRACT_OK
cap.sh: group=3874656 rc=0 sampled_group_peak_rss_kb=15732 max_process_vmhwm_kb=5920
EXIT=0
```

## 9. Scope of the change

- `src/tools/derive.rs`: `arith_chain_form` and its two store/register helpers.
- `src/tools/emit.rs`: `arith_b_coefficient` signature and body, the principal
  body passed from `lower_arith_close`, and three tests.
- `CHANGELOG.md`: one sentence in `[0.4.0]`.
- `TODO.md`: T8.10 items marked after these gates.
- No proof was rebuilt; no `.bench/` artifact, `.o` file or opam switch is
  committed.
