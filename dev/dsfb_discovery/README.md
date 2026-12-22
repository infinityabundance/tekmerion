# DSFB discovery prototype — DEVELOPMENT ONLY (T11.89.20, P1)

This directory is a runnable, standard-library-only prototype of the
failure-driven discovery loop the research programme claims:

```
recorded failure -> higher-order residual -> candidate reusable mechanism
                 -> certification obligation -> held-out transfer evaluation
```

It is **development-only**. It lives under `dev/`, which is not in the crate
package (`Cargo.toml`'s `include` list contains no `dev/**`). It does not
modify production code, the failure store, the manifest, the evidence tables,
`TODO.md`, `README.md` or `CHANGELOG.md`.

## The honest boundary (read first)

- **Specification-level.** This is a discovery/transfer demo over a **known**
  variant population. It does not discover a new theorem, a new proof, or a
  new assembly program. It replays, mechanically, the bookkeeping of a loop
  that a human engineer already closed.
- **Guided engineering, not automated proof construction.** The mechanisms in
  the rule library were implemented by guided engineering in
  XCII.482/483/489/490/491/492/495. This prototype encodes their
  *specification* (predicate, obligations, certificate reference) so that
  selection and transfer can be exercised. It does **not** prove that a
  program can construct a proof automatically.
- **No kernel verdict.** Nothing here emits, replays, checks, admits or seals
  a proof. Naming `ADD_ASSOC` or a receipt is a pointer to an obligation, not
  a checked application. No `status=checked` is claimed for any variant.
- **Coverage is unchanged.** The prototype does not add a verified target.
  The substitution arm's current manifest status is `emitted-unchecked` for
  all 50 variants; the R2 labels used here are the receipted *pre-XCII.490*
  refusal state, not a claim that the variants now close.
- **No proof, object or held-out outcome is read.** The loader reads the
  failure store and the variant manifest; receipt paths are checked for
  existence with `is_file()` only. The selector never receives a held-out
  outcome.

## Files

| file | purpose |
| --- | --- |
| native `src/tools/dev_dsfb_discovery_discovery.rs` | loader, R0–R4 classifier, certificate registry, rule library, deterministic selector, coverage evaluation, `discover()` trace (Python prototype `discovery.py` retired in `research/rust-port-deletions.json`) |
| native `src/bin/dev_dsfb_discovery_demo.rs` / `src/tools/dev_dsfb_discovery_demo.rs` | runnable trace; exits non-zero on an invariant violation (prototype `demo.py` retired) |
| native Rust test suite (`tests/t11_131_8e_batch/dsfb_discovery.rs`) | ported tests |
| `README.md` | this document |

## Inputs

- `research/failures/` — 10 events, 11 diagnoses, 7 links, 3 negative-knowledge
  entries, read through the native failure-store API (`src/tools/failure_store.rs`).
- `research/experiments/xcii464/variant-manifest.json` — 150 variants (50
  register-permutation, 50 schedule-reordering, 50 instruction-substitution).
- `research/receipts/xcii482/483/489/490/491/492/495` (and `xcii460`,
  `xcii481`) — referenced by path; existence-checked, never read.

The two small index sets used to label the substitution population
(`XOR_ONLY_SUBSTITUTION_INDICES`, `BOTH_LEA_SUBSTITUTED_INDICES`) are
transcribed from the public `instruction_substitution` result table in
`research/experiments/xcii464/README.md` and receipted in XCII.489 §4. They
describe *which* public variant is xor-only or both-lea-substituted; they are
not held-out outcomes.

## The residual hierarchy R0–R4

The hierarchy is a *depth* ordering of what a record's residual actually is.

| level | name | what it names | store examples |
| --- | --- | --- | --- |
| **R0** | obligation | a recorded obligation or operational failure with no structural residual yet | `b893cbf3` (resource exhaustion) |
| **R1** | structural | a wrong loop/phase region or a test/bound selected by adjacency | `50206946` (`InnerNotNested`), `0de24003` (disjoint sequential phases) |
| **R2** | derivation | the index/carry/modular derivation does not reach the fact | `2f147c56` (stored-limb carry), `90ad1a75` (`NatMulAddMod`), `fec89115` (`REDUCE_STEP_ARITH`) |
| **R3** | representation | the typed/decoded representation or identity mapping is wrong | `05e23172` (audited answer identity), `317fe20b` (register-token order vs significance) |
| **R4** | capability | the proof script, kernel instantiation or verdict capability is the gap | `c39def44` (`Failure("hd")`), `742c3fc7` (kernel instantiation) |

### Classification mapping

The store records free text and named gaps, not a normative enum, so the
classifier combines three signals:

1. **Operational outcome.** `outcome.type == "resource_exhausted"` -> R0.
2. **Diagnosis kind override.** The *current* diagnosis (a diagnosis another
   diagnosis supersedes is dropped) wins when its kind is specific:
   `abstraction_gap` -> R1, `tactic_failure` -> R4,
   `representation_mismatch` -> R3, `assurance_refusal` -> R3,
   `resource_exhaustion` -> R0. Generic `semantic_gap` and
   `mathematical_residual` fall through to the text.
3. **Text markers.** The first match in the priority order
   **R4 > R1 > R3 > R2** is the current residual; all matches are kept as
   markers. The documented examples are:

   | token | level | why |
   | --- | --- | --- |
   | `InnerNotNested`, `NoOuterLoop`, `NoInnerLoop`, `not contained`, `CFG region`, `nested phase`, `phase pair`, `loop identity`, `loop/test selection`, `adjacency` | **R1** | the wrong region/test was selected |
   | `NoIndexedStore`, `IndexSumNotConstant`, `index relation`, `two inner operand loads`, `carry recurrence`, `stored-limb`, `modular-reduction`, `REDUCE_STEP_ARITH`, `NatMulAddMod` | **R2** | the algebraic derivation is missing |
   | `UncertifiedBound`, `representation`, `significance`, `register-token`, `ObjectMismatch`, `audited answer identity` | **R3** | the representation/identity is wrong |
   | `X_GEN_TAC`, `dest_eq`, `Failure("hd")`, `Failure("tryfind")`, `typechecking`, `tactic exception`, `MISSING_VERDICT`, `proof script`, `kernel instantiation`, `EXIT_CONSERVATION_UNCLOSED` | **R4** | the script/verdict capability is the gap |

The priority is deliberate: a terminal tactic/verdict gap (R4) dominates an
upstream dependency word; a wrong loop (R1) invalidates any downstream
derivation; a representation/identity mismatch (R3) invalidates the algebraic
reading; a derivation gap (R2) is the base algebraic residual. The classifier
produces on the current store: **R0=1, R1=2, R2=3, R3=2, R4=2**.

## The variant population and the split

The transfer evaluation uses the 50 `instruction_substitution` variants.

- **Even index -> development. Odd index -> held out.** The selector sees only
  development failures.
- A variant is an R2 failure when it contains at least one substituted `lea`
  (`mov d,index; add d,d ...; add d,base; add d,disp`). The 12 xor-only
  variants emitted at the R2 stage and are not R2 failures.
- Counts: 38 R2 failures = **20 development + 18 held out**; 12 xor-only
  non-failures (5 development, 7 held out).

The split is evaluated on *failure instances*: the held-out report answers
"would the selected mechanism cover the held-out failures?" It does not read
the held-out outcome while selecting.

## The rule library

Every rule declares the R-level it addresses, a semantic predicate over the
variant/failure description, the algebraic/structural obligations it requires,
a certificate reference, and optional prerequisite mechanisms. A rule whose
certificate does not resolve is rejected before selection.

| rule | R | predicate (abridged) | obligations (abridged) | certificate | prerequisite |
| --- | --- | --- | --- | --- | --- |
| `cfg_nested_loop` | R1 | loop pair selected by strict CFG nesting, not first-update/adjacency | inner ⊂ outer; distinct headers; unique unit-stride outer induction | receipt `xcii482` | `flag_preserving_scan` |
| `flag_preserving_scan` | R1 | scan back over flag-preserving instructions to the last flag writer; stop at unknown | skipped instructions do not write flags; test is the last flag writer | receipt `xcii482` | — |
| `lea_as_address_add` | R2 | direct `lea` is a 64-bit modular address addition | `dst = base + index*scale + disp (mod 2^64)`; no carry/flag/memory | `WORD_ADD_ASSOC` (identity) | — |
| `two_operand_address_build` | R2 | `mov/add(×3)/add base/add disp` is `base + 8*index + disp` | `(base+8*index)+disp = base+(8*index+disp)`; k=3; whole-limb displacement | `ADD_ASSOC` (identity) | `lea_as_address_add` |
| `shape_selected_conjuncts` | R4 | select conjuncts by shape and entry words by decoded identity | shape-matched closers; non-match stays observable; fail closed | receipt `xcii495` | — |
| `significance_ordered_window` | R3 | order the window by base-power significance, not token order | base-power sort; token order is not significance | receipt `xcii460` | — |

Certificates are either a trivial `ADD_ASSOC`-class identity (a reference to
the algebraic obligation, not a checked application) or an existing receipt
file. `validate_certificate` accepts only a registered identity or an
existing receipt path; `is_file()` is a stat, so the receipt is not read. A
rule with an unresolved certificate, a missing evidence receipt, or an
uncertified prerequisite is refused and cannot enter the selection.

## The selection procedure

`select_rules(development_failures, rules)`:

1. **Leakage guard.** Refuse any failure whose `split` is not `development`
   (`LeakageError`). Held-out outcomes are not a parameter.
2. **Certification gate.** Drop uncertified rules, rules with a missing
   evidence receipt, and rules whose prerequisite is not certified; record
   each refusal with its reason.
3. **Rank by development coverage.** For each certified rule, count the
   development failures its predicate matches.
4. **Greedy set cover.** Repeatedly take the rule with the largest *new*
   coverage; ties prefer the larger total coverage and then the smaller name.
   This prefers the smaller rule set: a rule that adds no new coverage is not
   selected.
5. **Prerequisite expansion.** Add the certified prerequisites of the selected
   rules in topological order. Prerequisites are mechanisms, not additional
   covering rules.
6. **Report.** Return the addressing rules, the prerequisites, the selected
   pipeline, the refusals, per-rule coverage, the uncovered failures and the
   development coverage.

On the substitution population the selector picks
`two_operand_address_build` (20/20 development failures) with its prerequisite
`lea_as_address_add` (which alone covers the 14 one-lea development
failures). On the schedule population it picks `cfg_nested_loop` with
prerequisite `flag_preserving_scan`.

## The discovery trace

`discover()` returns a `DiscoveryTrace` with:

- the 10 classified store events and their level counts;
- one concrete recorded failure (substitution variant `000`, development);
- the higher-order residual (the R2 *class* gap, not a single-variant defect);
- the selected rule pipeline and the certificate of each selected rule;
- the split counts;
- development coverage and held-out coverage;
- the uncertified-rule refusal and the leakage-control message;
- a deterministic content-addressed `trace_id` (SHA-256 of canonical JSON; no
  wall-clock, no hash seed, no index-specific input).

`dev_dsfb_discovery_demo` prints all of it and exits non-zero if any invariant fails: a rule is
selected, the addressing rule is the two-operand build, the uncertified control
is refused and not selected, development and held-out coverage are full, every
selected certificate resolves, the leakage control fires, and a second run
produces the same trace id.

## What "held-out transfer" does and does not show

It shows that the selected mechanism's predicate is **structural**: it names
the address shape (two-operand build, base/index/whole-limb displacement), not
a development index or a variant id, and it covers the held-out failures at
the same rate as the development ones. It does **not** show blind
generalisation to an unseen algorithm family, because the mechanism was
developed with knowledge of this family and the R2 labels are receipted public
facts. It also does not show that the held-out variants *close*: the manifest's
current status for every substitution variant is `emitted-unchecked`, and the
later R4/verdict residual is outside this prototype's claim.

## How to run

```sh
cargo test --offline --test t11_131_8e_python_test_batch dsfb_discovery
target/debug/dev_dsfb_discovery_demo
```

## Receipt

The run record is `research/receipts/xcii498-dsfb-discovery.md`.
