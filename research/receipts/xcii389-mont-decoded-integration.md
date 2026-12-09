# XCII.389 — Feeding the decoded ARM `montredc` relation into the prologue fold

Task: **T11.65.11 (P0)**. Commit subject:
`T11.65.11: feed the decoded ARM montredc relation into the prologue fold`.
Files: `src/tools/arith_derive/montgomery.rs`, `tests/xcii364_mont_discovery.rs`,
`TODO.md`.

## 1. What was disconnected

`tests/xcii364_mont_discovery.rs::the_factoring_and_ratio_b_outer_sum_yield_the_candidate`
already ran on the decoded ARM `montredc` stream, but its first-limb composition
was built with fresh names (`Z_entry`, `Y_entry`, `Z_entry_hi`), and it never
called the absorption. `PrologueFold` certified `B*Z' = Z + q*N` on those fresh
symbolic quantities. The achievement was algebraic, not executable on the
decoded relation.

## 2. The general input boundary added

`montgomery.rs` now exposes the fold input as data:

- `PrologueOrigins` is public (four degree-1 relations: accumulator split,
  scaled modulus split, prologue limb, shifted accumulator, plus the product
  atom `q*N`), with `PrologueOrigins::from_roles(...)` building it from role
  quantities.
- `PrologueFold::from_origins(current, successor, multiplier, entry_carry,
  origins)` replays *the caller's* origins and promotes only when the checked
  substitution reproduces `origins.absorbed = B*Z' - Z - q*N = 0`.
- `PrologueFold::without_prologue_limb()` rebuilds from the same origins with
  the prologue limb zeroed — the negative control.
- `PrologueFold::build` (the construction rule used by
  `FirstLimbComposition::absorb_prologue`) is now a thin wrapper over
  `from_origins`. The fresh-symbolic unit tests are unchanged and still pass.

No routine or register is a branch in the code: the roles are quantities, and
the same functions serve the symbolic unit test and the decoded stream.

## 3. Quantities fed to the fold, and where each came from

The decoded test feeds `cancellation.first_limb_composition(...)` with the
quantities below, then calls `absorb_prologue()`.

| Fold input | Value fed | Provenance (decoded relation / object) |
|---|---|---|
| accumulator `Z` | `T_x1` | Combined accumulator `T = Z_x1 + R_X0*x14@0`, `CombinedAccumulator::new` over the decoded shift frame value `Z_x1`, the decoded outer carry load `x14@0` (0x7c/0x80) and the scoped power `R_X0` |
| successor `Z'` | `T_x1_succ` | Shifted accumulator `T' = Z_x1_succ + R_X0*x14@2`, over the decoded loop-carried successor `Z_x1_succ` and the outer carry exit `x14@2` |
| modulus `N` | `nsum {k\|k<X0} (\k. 2 EXP (64*k) * x13 k)` | `factor_positional_products` on the decoded inner fold; the modulus limb load `ldr x13, [x4]` (0x88) |
| modulus limb `n0` | `x13@0` | the modulus limb load at the inner head (0x88) |
| accumulator limb `z0` | `x11@0` | the destination limb load `ldr x11, [x1]` (0x80) |
| multiplier `q` | `x9` | the decoded low word of `mul x9, x11, x6` (0x84), `plan.multiplier`; invariant across the inner loop (1 definition before, 0 writes inside) |
| entry carry `e` | `e_entry = c0 + x10@0` | `EntryCancellation` (MONT_ENTRY_CARRY): `c0` is the low-add carry (`adds x11, x11, x12`, 0x94), `x10@0` the high word of `q*n0` (`umulh x10, x9, x13`, 0x90); `carry_definition` states `c0 + x10@0 = e` |
| accumulator high `Z_hi` | general structural `T_hi` | no decoded register atom: a positional sum has no tail operation; general fold field, not a register |
| modulus high `n_hi` | general structural `n_hi` | same |

The four origins are therefore:

```
accumulator split : T_x1 = x11@0 + B*T_hi
modulus split     : x9*N = x9*x13@0 + B*(x9*n_hi)
prologue limb     : x11@0 + x9*x13@0 = B*e_entry   (cancellation.vanishing, q*n0 as the product atom)
shifted accumulator: T_x1_succ = e_entry + T_hi + x9*n_hi
```

The prologue limb is the decoded `EntryCancellation::vanishing`
(`x11@0 + x13@0*x9 = B*e_entry`) with the degree-2 monomial carried as the
product atom the elimination checker can see. The two high parts are the only
inputs without a decoded register atom; they are general structural fields, and
no target-specific rule was added for them.

## 4. The promoted relation

From the decoded stream (`--nocapture`, verbatim):

```
first-limb composition (fed from the decoded relation): T_x1 + x9*nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k) = B*T_x1_succ
decoded prologue absorption: relation=B*T_x1_succ = T_x1 + x9*nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k) ; derivation=Discovered ; level=certified-derivation
```

So the residual-free per-pass relation is exactly `B*T_x1_succ = T_x1 + x9*N`
(the product atom `q*N`), the entry carry `e_entry` does not appear, and the
promotion runs through the elimination checker's witness (derivation
`Discovered`, level `certified-derivation`).

The decoded combined pass still carries the entry pair and the outer source:

```
combined per-pass target: B*T_x1_succ = R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + T_x1
recovered combined target with the corrected carry: B*T_x1_succ = R_X0*x13@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + T_x1 + e_entry
```

The absorbed front is that relation with the outer source `R_X0*x13@0` set
aside (by the T11.64.2 rule the source is placed by the outer weighted sum, not
by the absorbed pass) and `e` absorbed into the shifted accumulator. The test
asserts both facts: `recovered.contribution` mentions `e_entry` and `x13@0`;
`absorbed.pass.relation` mentions neither.

## 5. The old unabsorbed form fails

The old form `B*T' = T + q*N + e` is built from the same decoded roles. It
differs from the absorbed pass, is only a `DerivedCandidate`, and the same
decoded origins cannot reproduce it (verbatim):

```
old unabsorbed form refused: the eliminated e_entry still appears in the result
```

## 6. Negative control on the decoded path

`absorbed.without_prologue_limb()` keeps every other origin and zeroes the
prologue limb. The substitution no longer reproduces the absorbed relation
(verbatim):

```
decoded prologue removed: relation=B*T_x1_succ = T_x1 + x9*nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k) ; derivation=Unchecked("the substitution did not replay: e_entry is claimed eliminated but appears in fewer than two equations") ; level=derived-candidate
decoded prologue removal refused: the substitution did not replay: e_entry is claimed eliminated but appears in fewer than two equations
```

The result is `Derivation::Unchecked`, `CertificationLevel::DerivedCandidate`,
and `counts_as_certified_discovery()` is false: the decoded path refuses, it is
not silently promoted.

## 7. Test counts

Run through `tools/cap.sh` (8G):

```
cargo test --offline --lib                      797 passed; 0 failed
cargo test --offline --test xcii364_mont_discovery  15 passed; 0 failed
cargo test --offline --test tools_arith_derive      152 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings  clean (rc=0)
```

`rustfmt --edition 2021 --check` on the two written Rust files: clean (rc=0).
The repository-wide `cargo fmt --check` still lists pre-existing diffs in
`src/bin/proof_dag.rs`, `tests/assurance_closure.rs`, `tests/structure_dispatch.rs`,
`tests/tools_derive.rs`, `tests/tools_emit.rs`, `tests/xcii210_body.rs`; neither
file written here is in that list, and those files were not touched.

## 8. Honest scope

The absorption is now executable on the decoded relation: the accumulator,
successor, modulus, multiplier, first limbs, entry carry and memory boundaries
are decoded, and the certificate replays against them. The two positional high
parts remain general structural quantities because the project has no decoded
"tail of a positional sum" atom. The machine-semantic rung
(`MachineSemanticCertified`) is not claimed here; the combined transition
`B*T' = T + N*q + R*a` over real machine states is the next step (T11.65.12).
