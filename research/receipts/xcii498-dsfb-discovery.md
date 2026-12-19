# XCII.498 — DSFB (residual-directed discovery): discovery/transfer prototype (T11.89.20, P1)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created or switched; nothing committed, pushed
  or tagged).
- **Task:** build a development-only prototype of the failure-driven discovery
  loop: recorded failure -> higher-order residual -> candidate reusable
  mechanism -> certification obligation -> held-out transfer evaluation, and be
  explicit about what is automated and what was guided engineering.
- **Result in one line:** the prototype reads the 10 failure-store events and
  the 150-variant XCII.464 manifest, classifies the events across R0–R4
  (R0=1, R1=2, R2=3, R3=2, R4=2), selects `two_operand_address_build` (with
  prerequisite `lea_as_address_add`) for the lea/two-operand R2 residual,
  reports 20/20 development and 18/18 held-out coverage, refuses an uncertified
  rule, and rejects a held-out failure at the selector boundary. **No proof,
  object or held-out outcome is read, and no kernel verdict is claimed.**

## 0. Honest boundary (read first)

- This is a **specification-level discovery/transfer demo over a known variant
  population**, not a blind proof-construction result. It does not synthesise a
  proof, an emitter, or a new assembly program; it replays the bookkeeping of a
  loop a human engineer already closed.
- The mechanisms in the rule library were **implemented by guided engineering**
  (XCII.482/483/489/490/491/492/495). The prototype encodes their specification
  (predicate, obligations, certificate reference) so selection and transfer can
  be exercised mechanically. It does **not** prove that automated proof
  construction is possible.
- **Coverage is unchanged.** The prototype adds no verified target. The
  substitution arm's current manifest status is `emitted-unchecked` for all 50
  variants; the R2 labels used here are the receipted *pre-XCII.490* refusal
  state, not a claim that the variants now close.
- **No kernel verdict is claimed.** Nothing here emits, replays, checks, admits
  or seals a proof. Naming `ADD_ASSOC` / `WORD_ADD_ASSOC` is a reference to a
  trivial identity, not a checked application.
- **No proof, object, or held-out outcome is read.** The loader reads
  `research/failures/**` and the XCII.464 manifest. Receipt paths are checked
  with `is_file()` only. The selector refuses any failure whose split is not
  `development`.

## 1. What was added

Only new files under `dev/dsfb_discovery/` plus this receipt:

```
dev/dsfb_discovery/README.md
dev/dsfb_discovery/discovery.py
dev/dsfb_discovery/demo.py
dev/dsfb_discovery/test_discovery.py
research/receipts/xcii498-dsfb-discovery.md
```

`dev/` is outside the crate package: `Cargo.toml`'s `include` list has no
`dev/**`. No production code, `Cargo.toml`, `TODO.md`, `README.md`,
`CHANGELOG.md`, evidence table or failure-store record was modified.

## 2. The model

- **Residual hierarchy R0–R4:** obligation, structural, derivation,
  representation, capability. The classifier combines an operational-outcome
  check, a current-diagnosis override, and a text-marker priority
  (R4 > R1 > R3 > R2); the exact mapping is documented in
  `dev/dsfb_discovery/README.md`.
- **Rule library:** `cfg_nested_loop`, `flag_preserving_scan`,
  `lea_as_address_add`, `two_operand_address_build`,
  `shape_selected_conjuncts`, plus `significance_ordered_window` (R3). Each
  rule declares its R-level, predicate, obligations, certificate and
  prerequisites. A certificate is a registered `ADD_ASSOC`-class identity or an
  existing receipt path; an unresolved certificate, missing evidence receipt,
  or uncertified prerequisite is refused.
- **Selection:** deterministic greedy set cover over *development* failures,
  then certified-prerequisite expansion. Ties prefer the larger total coverage
  and then the smaller name. A rule that adds no new coverage is not selected.
- **Split:** substitution variants with **even index are development**, **odd
  index held out**. The selector receives only development failures.
- **Leakage control:** `select_rules` raises `LeakageError` for any
  non-development failure. A test mutates every held-out outcome and confirms
  the selected set is unchanged.

## 3. Classification of the 10 store events

The classifier produced (level counts R0=1, R1=2, R2=3, R3=2, R4=2):

| level | event (prefix) | reason |
| --- | --- | --- |
| R3 representation | `05e23172d22c` | diagnosis `assurance_refusal` (audited answer identity) |
| R1 structural | `0de24003b469` | `nested phase` (disjoint sequential phases) |
| R2 derivation | `2f147c56a505` | `carry recurrence` (stored-limb address) |
| R3 representation | `317fe20b63c4` | current diagnosis `representation_mismatch` overrides the tactic text |
| R1 structural | `5020694644ce` | diagnosis `abstraction_gap` (`InnerNotNested` symptom) |
| R4 capability | `742c3fc71843` | `kernel instantiation` |
| R2 derivation | `90ad1a7542b5` | `NatMulAddMod` structural close |
| R0 obligation | `b893cbf384ff` | `resource_exhausted` |
| R4 capability | `c39def44e61a` | diagnosis `tactic_failure` (`Failure("hd")`) |
| R2 derivation | `fec891158671` | `modular-reduction` / `REDUCE_STEP_ARITH` |

## 4. Rules, certificates and transfer

Selected on the 20 development R2 failures:

- addressing rule `two_operand_address_build` (R2), certificate
  `ADD_ASSOC` (identity), obligations `(base + 8*index) + disp =
  base + (8*index + disp) (mod 2^64)`, three doublings -> scale 8, whole-limb
  displacement; evidence `xcii490`, `xcii491`;
- prerequisite `lea_as_address_add` (R2), certificate `WORD_ADD_ASSOC`
  (identity), obligations `dst = base + index*scale + disp (mod 2^64)`, no
  carry/flag/memory; evidence `xcii489`.

Coverage: development 20/20 (100.0%), held out 18/18 (100.0%). The mechanism
predicate is structural (address shape, not a variant index), which is what the
held-out report checks; it is not blind generalisation to an unseen family.

## 5. Commands and verbatim output

### 5.1 Tests

```
$ python3 -m unittest discover -s dev/dsfb_discovery -p 'test_*.py' 2>&1 | tail -20
........................
----------------------------------------------------------------------
Ran 24 tests in 0.023s

OK
```

Test count: **24**. The suite covers the hierarchy mapping (including
`InnerNotNested` -> R1, `NoIndexedStore` -> R2, `UncertifiedBound` -> R3,
`X_GEN_TAC`/`MISSING_VERDICT` -> R4), deterministic selection, the
certified-rule requirement, the held-out isolation mutation, the selector's
`LeakageError`, the no-proof/bench/receipt read guard, the read-only failure
store, and the demo invariants.

### 5.2 Demo

```
$ python3 dev/dsfb_discovery/demo.py 2>&1 | tail -40
  addressing rule: two_operand_address_build (R2)
    predicate: the in-place Intel sequence `mov d,index; add d,d (x3); add d,base; add d,disp` is the affine address `base + 8*index + disp` (mod 2^64), the lea branch's counterpart
    obligation: (base + 8*index) + disp = base + (8*index + disp) (mod 2^64)
    obligation: three doublings give the scale 8 (k = 3)
    obligation: a whole-limb displacement gives the limb offset disp/8
    certificate: ADD_ASSOC (identity): ((a + b) + c) = (a + (b + c))  [associativity of addition]
    evidence receipt (existence-checked, not read): research/receipts/xcii490-two-operand-address.md
    evidence receipt (existence-checked, not read): research/receipts/xcii491-substitution-close.md

== 4. Split (substitution variants) ==
  even index -> development; odd index -> held out
  development variants: 25; held-out variants: 25
  development failures (lea-substituted): 20
  held-out failures: 18
  xor-only non-failures: 12

== 5. Development coverage (selector input) ==
  covered 20/20 (100.0%)
  indices: 000,002,004,010,012,014,016,018,020,022,024,026,028,032,038,040,042,044,046,048

== 6. Held-out coverage (evaluated after selection) ==
  covered 18/18 (100.0%)
  indices: 001,003,005,009,011,017,019,023,025,027,033,035,037,039,041,045,047,049

== 7. Negative control: uncertified rule ==
  REFUSED heuristic_guess: no certificate registered under 'ADD_MAGIC'
  selected? no

== 8. Leakage control ==
  select_rules received a non-development failure: subst:001 (split=held_out)
  a held-out outcome is not an input to select_rules; mutating it cannot
  change the selected set (also covered by test_heldout_isolation)

== 9. Boundary ==
  - specification-level discovery/transfer demo over a known variant population
  - mechanisms were implemented by guided engineering (XCII.482/483/489/490/491/492/495)
  - coverage is unchanged; no kernel verdict is claimed
  - deterministic trace id: 0bcfa03537842ed79b0126cc34db65192535ea88c6ba119419359d813d27f27e

ALL INVARIANTS HELD
```

The demo exits 0. The trace id is a SHA-256 of canonical JSON over the
classification/selection/coverage payload; a second run prints the same id
(the demo asserts it). No wall-clock value enters the id.

### 5.3 Static compile

```
$ python3 -m py_compile dev/dsfb_discovery/*.py
```

(`py_compile` printed nothing and succeeded. The elapsed time reported by
`unittest` is not part of any claim and varies by run.)

### 5.4 Working tree

```
$ git status --short
?? dev/dsfb_discovery/
?? research/receipts/xcii498-dsfb-discovery.md
```

Only the new development directory and this receipt are untracked. Nothing was
committed or pushed.

## 6. What could not be evaluated (and why)

- The manifest records every substitution variant as `emitted-unchecked` with
  `conclusion_sha256 = null`. The prototype therefore does **not** evaluate a
  kernel-verdict transfer; it evaluates the receipted R2 address-derivation
  residual. Reporting a checked transfer would require reading a proof or a
  held-out verdict, which this task forbids and the prototype does not do.
- The per-variant R2 labels (lea-substituted vs xor-only) are public facts from
  the XCII.464 `instruction_substitution` table and XCII.489 §4, not sealed
  held-out outcomes. The held-out evaluation is a structural-transfer sanity
  check, not blind generalisation.

## 7. Receipt lint

- No number in §3–§5 is hand-typed from memory: the classification counts and
  coverage are printed by `demo.py`; the test count is printed by `unittest`.
- The demo's boundary and the README state the guided-engineering limit and the
  absence of a kernel verdict.
