# XCII.362 — the certified range-aware arithmetic composition engine (T11.62.1)

**Date:** 2026-12-08 (UTC)
**Repo:** `/mnt/1tb_kingston/Tekmerion`
**Branch:** `staging`, HEAD `1b8cc8a`
**Scope:** T11.62.1 only. `TODO.md`, sealed targets and `research/axis-a/**`
were not edited. No commit, no push. `TODO.md` was already modified in the
working tree before this task and is left untouched.

---

## 1. The API

The new module is `src/tools/arith_derive/range_engine.rs` (public as
`tekmerion::tools::arith_derive::range_engine`, with selected names re-exported
from `arith_derive`).  It represents exactly the record the task names:

```rust
pub struct RangeObligation {
    pub quantity: Quantity,
    pub bound: RangeBound,
    pub source: BoundSource,
    pub certificate: CertificateState,
}

pub enum BoundSource {
    /// A decoded operand width: `quantity` spans `limbs` base-`B` limbs.
    DecodedWidth { operand: u64, limbs: u64 },
    /// An arithmetic combination (products and sums of the decoded operands).
    Arithmetic { expression: Poly, premise: String, lemma: Option<&'static str> },
    /// A conservation identity `total = B^window * carry + residue`.
    Conservation(ConservationIdentity),
}

pub enum RangeBound {
    AtMost(Poly),          // quantity <= P
    LessThan(Poly),        // quantity <  P
    LessThanBasePower(usize), // quantity < B^e
}

pub enum RangeCertificate {
    Arith { derived: Poly, goal: String },
    RadixFold { corollary: &'static str, derived: Poly, goal: String },
    KernelLemma { lemma: &'static str, derived: Poly, goal: String },
}

pub enum RangeAnswer {
    Certified(RangeCertificate),
    Refused(EngineRefusal),
}
```

`Poly` is an exact nonnegative integer polynomial over symbol ids; `RangeEngine`
stores each symbol's interval `[0, upper]` and substitutes upper bounds by
monotone polynomial arithmetic.  The derivation is exact (no wrapping, no
`u64`), and an unrecorded symbol refuses rather than defaulting.

Entry points:

```rust
// The pipeline entry point: request a bound, receive a certificate or a
// typed refusal with the exact goal.
pub fn derive_range_bound(engine: &RangeEngine, obligation: &RangeObligation) -> RangeAnswer;
impl RangeEngine {
    pub fn close(&mut self, obligation: &mut RangeObligation) -> RangeAnswer;
    pub fn derive(&self, obligation: &RangeObligation) -> RangeAnswer;
    /// Bridge from the older range-fact layer: adopt a concrete
    /// `range::Bound` (`Const`/`Between`) as an engine upper bound.
    pub fn adopt_upper(&mut self, id: u64, bound: &range::Bound) -> Result<(), EngineRefusal>;
}
```

Closing rules:

* `Arith` — the bound follows from the decoded widths and nonnegative
  polynomial monotonicity.
* `RadixFold` — the bound follows from the conservation identity
  `total = B^w * carry + residue` with `0 <= residue` and `total <= U`:
  `carry <= U DIV B^w`.  The certificate names the bounded corollary
  `RADIX_FOLD_BOUNDED`.
* `KernelLemma` — the same goal is a named theorem in
  `tools/conservation_check.ml`.  The engine records the lemma name and the
  exact goal; it does not run the kernel.

A successful `RangeAnswer::Certified` is a **derivation witness**, not a
`DischargedObligation`.  Only the latter is a kernel-checked discharge; no such
claim is made here.

No routine name, target name or curve constant is consulted.  The only inputs
are the decoded operand widths, the stated conservation identity and the
arithmetic expression.

---

## 2. The four blocked bounds

### 2.1 Go generic — **closed**

`go_generic_bounds(64)` declares `0 <= x_i, z_i, y < B` as one-limb decoded
widths and `0 <= c_i <= y` as the incoming-carry premise.  The derived maximum is

```text
z_i + x_i*y + c_i
  <= (B-1) + (B-1)*y + y
   = B*(y+1) - 1
  <= B^2 - 1,
```

and the carry `c_{i+1} = (z+x*y+c) DIV B` satisfies `c_{i+1} <= y < B`; no
third limb is needed.  The engine's canonical polynomial is `B*y + (B-1)`; the
kernel lemma states the equal `B*(y+1)-1` and proves the equality inside its
proof.

Kernel receipts (verbatim, from the capped run):

```text
GO_GENERIC_LIMB_BOUND hyps=0 stamp=[1; 2; 3]
GO_GENERIC_CARRY_BOUND hyps=0 stamp=[1; 2; 3]
===GO_GENERIC_RANGE_OK===
GO_GENERIC_TWO_LIMB_BOUND hyps=0 stamp=[1; 2; 3]
GO_GENERIC_CARRY_BELOW_B hyps=0 stamp=[1; 2; 3]
===GO_GENERIC_COROLLARIES_OK===
```

The obligations cite `GO_GENERIC_LIMB_BOUND`, `GO_GENERIC_TWO_LIMB_BOUND`,
`GO_GENERIC_CARRY_BOUND` and `GO_GENERIC_CARRY_BELOW_B` respectively.

### 2.2 Go ADX final flags — **closed under the stated premise**

The decoded closing reconciliation is

```text
rbx@2 + B*(CF@19 + OF@19) = hi@15 + CF@18 + OF@18 =: c_16.
```

**Exact premise:** `c_16 < B`.  This is the Go generic carry bound applied to
the closing carry (`c <= y < B`); it is **not** implied by the per-operand limb
bounds alone (those give `hi@15 + CF@18 + OF@18 <= B+1`).  Under it the engine
closes `CF@19 = 0` from the identity `c_16 = B*CF@19 + (rbx@2 + B*OF@19)`, then
`OF@19 = 0` from the same identity with `CF@19 = 0`.  Both residues are
nonnegative.  Certificate: `RadixFold` / `RADIX_FOLD_BOUNDED`.

Negative control (in `tests/range_engine.rs`): raising the closing-carry fact to
`B+1` makes `CF@19` refuse with `RefusalKind::NotDerivable` and the exact goal
`... ==> CF@19 <= 0`.

### 2.3 x86 `madd` `c4 = 0` — **closed**

The engine recomputes the three-word bound from the digit bounds
`C <= B^2-1`, `z <= B-1`, `N <= B-1`:

```text
C + z + N*(B-1)^2 <= B^3 - 2*B^2 + 4*B - 3 < B^3.
```

`x86_madd_bounds(64).accumulator_bound` is that exact value (derived, not passed
in).  The conservation identity `accumulator = B^3*c4 + low_three_words` then
gives `c4 = 0`.  Certificate: `RadixFold` / `RADIX_FOLD_BOUNDED`, derived `0`.

### 2.4 Montgomery top carry — **refused with the exact goal**

`montgomery_top_carry(64)` instantiates the named unclosed goal from the
discovery pipeline:

```text
B*R*x14@2 = R*x14@0 + R*x13@0 + c0 + x10@0
```

The engine refuses it with `RefusalKind::MissingConservationPremise` and the
exact goal above (the rendered goal is the identity plus `0 <= residue` and the
`top_carry <= 0` conclusion).  The missing premise is precisely the
**destination-array loop-carried frame `Z_p' = Z_(p+1)` and the outer boundary
`Z + W*C = X`**; the per-pass shift frame `B*Z' = Z + d*N + top-carry` is not
sufficient.

This refusal is marked `depends_on_inverse_precondition = false`.  The
Montgomery inverse precondition `n0*m0 = -1 (mod B)` is what T11.62.4.1 admits
to cancel the **entry** carries; it is not what closes this top carry.  No
closure is invented.

---

## 3. Kernel check

`tools/conservation_check.ml` was appended only.  The existing theorems and
their markers are unchanged.  The new definitions are the three helpers
`GO_CARRY_IDENTITY`, `GO_CARRY_STEP1`, `GO_CARRY_STEP2`, the two main lemmas
`GO_GENERIC_LIMB_BOUND` and `GO_GENERIC_CARRY_BOUND`, and the two corollaries
`GO_GENERIC_TWO_LIMB_BOUND` and `GO_GENERIC_CARRY_BELOW_B`.

Command (one process, capped, stamped image; no rebuild):

```text
$ free -g | head -2
              total        used        free      shared  buff/cache   available
Mem:             125          52          55           0          15          73

$ tools/cap.sh --timeout 1800 12G -- sh -c \
    'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
```

Verbatim tail:

```text
GO_GENERIC_LIMB_BOUND hyps=0 stamp=[1; 2; 3]
GO_GENERIC_CARRY_BOUND hyps=0 stamp=[1; 2; 3]
===GO_GENERIC_RANGE_OK===
GO_GENERIC_TWO_LIMB_BOUND hyps=0 stamp=[1; 2; 3]
GO_GENERIC_CARRY_BELOW_B hyps=0 stamp=[1; 2; 3]
===GO_GENERIC_COROLLARIES_OK===
```

The pre-existing markers still fire:

```text
===CONSERVATION_FOLD_OK===
===WEIGHTED_RECURRENCE_OK===
```

Cap summary from the run (`rc=0`):

```text
cap.sh: group=1152611 rc=0 sampled_group_peak_rss_kb=248548 max_process_vmhwm_kb=236756
```

Script SHA-256 after the append:

```text
c3105d8349431e44dbb8b9409baae6911e331ebefbcfe532c196b90e8cf30e0a  tools/conservation_check.ml
```

---

## 4. Tests

`tests/range_engine.rs` (new) has ten focused tests:

| Test | What it fixes |
|---|---|
| `a_decoded_one_limb_operand_is_below_the_base` | a digit bound from a decoded width |
| `a_decoded_two_limb_operand_is_below_b_squared` | a width-derived `B^2` bound |
| `the_go_generic_carry_is_at_most_the_multiplier` | a carry from the conservation identity |
| `an_aggregate_conservation_carry_is_below_the_base` | the task's `Z + X*y < B^(N+1) => c < B` form |
| `the_go_generic_sum_stays_inside_two_limbs` | the task's `B(y+1)-1` / `B^2-1` / `c<B` chain |
| `the_x86_madd_top_carry_is_zero` | `c4=0` from the three-word bound |
| `the_go_adx_final_flags_are_zero_under_the_limb_bound` | `CF@19 = OF@19 = 0` |
| `the_adx_flags_do_not_close_without_the_limb_bound_on_the_closing_carry` | the exact premise is load-bearing |
| `the_montgomery_top_carry_is_refused_with_its_exact_goal` | the refusal is typed, not a closure |
| `a_product_outside_the_requested_bound_is_refused_with_its_goal` | a genuinely underivable bound is refused |

`tests/tools_arith_derive.rs` gained
`the_range_engine_adopts_the_existing_range_fact_layer`, which adopts an
existing `RangeFact::limb` through `RangeEngine::adopt_upper` and closes `x < B`.
`tests/xcii364_mont_discovery.rs` gained
`the_range_engine_refuses_the_montgomery_top_carry_with_its_exact_goal`, tying
the refusal to the discovery pipeline.

Commands and results (all capped, `free -g` before the batch:
`Mem: 125 54 54 0 15 71`):

```text
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
test result: ok. 173 passed; 0 failed; 0 ignored; 0 measured; 550 filtered out
cap.sh: group=1198740 rc=0 sampled_group_peak_rss_kb=1181852 max_process_vmhwm_kb=1213916

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 149 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1199318 rc=0 sampled_group_peak_rss_kb=172728 max_process_vmhwm_kb=156348

$ tools/cap.sh 8G -- cargo test --offline --test range_engine
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1199642 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.03s
cap.sh: group=1199682 rc=0 sampled_group_peak_rss_kb=76336 max_process_vmhwm_kb=50628

$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1199736 rc=0 sampled_group_peak_rss_kb=27360 max_process_vmhwm_kb=140160
```

---

## 5. Exact refusals

The refusals recorded by the tests, as the engine renders them:

**Montgomery top carry** (`RefusalKind::MissingConservationPremise`).  The
identity's `statement` field is the readable decoded goal; the polynomial fields
render `B = 2^64` numerically:

```text
(B*R*x14@2 = R*x14@0 + R*x13@0 + c0 + x10@0
 /\ 0 <= R * x14@0 + R * x13@0 + c0 + x10@0
 /\ 18446744073709551616 * R * x14@2 <= 18446744073709551616 * R * x14@2)
 ==> top_carry <= 0
```

detail: `the conservation identity still needs: the destination-array
loop-carried frame Z_p' = Z_(p+1) and the outer boundary Z + W*C = X (the
per-pass shift frame B*Z' = Z + d*N + top-carry is not sufficient)`.

**A product outside the requested bound** (`RefusalKind::NotDerivable`):
`x*y <= 64` with `x < B` and `y < B` is refused because the derived upper bound
is `(B-1)^2`, which exceeds `64`.  The refusal carries
`[derived upper bound: (B-1)^2]` (the engine renders the exact integer; it is
`2^128 - 2^65 + 1`).

The ADX negative control refuses `CF@19 <= 0` with `NotDerivable` when the
closing carry is only known to be `<= B+1`.

---

## 6. Diff

```text
$ git --no-pager diff --stat
 TODO.md                         |  84 ++++++++++++++++++++++++++++++++++++++++++
 src/tools/arith_derive/mod.rs   |   8 ++++
 tests/tools_arith_derive.rs     |  27 ++++++++++++++
 tests/xcii364_mont_discovery.rs |  23 ++++++++++++
 tools/conservation_check.ml     | 120 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 5 files changed, 262 insertions(+)
```

`TODO.md` is the pre-existing working-tree change; it was not edited by this
task.  The new files are untracked, so they are absent from `git diff --stat`:

```text
src/tools/arith_derive/range_engine.rs   1538 lines
tests/range_engine.rs                     285 lines
```

Status:

```text
 M TODO.md
 M src/tools/arith_derive/mod.rs
 M tests/tools_arith_derive.rs
 M tests/xcii364_mont_discovery.rs
 M tools/conservation_check.ml
?? research/receipts/xcii362-range-engine.md
?? src/tools/arith_derive/range_engine.rs
?? tests/range_engine.rs
```

File hashes:

```text
9962d6c855be690e6902d141e6fbb16638b779d1653b9fae6e386ba3e909e27d  src/tools/arith_derive/range_engine.rs
dafc83afee77cd45d182898bc3ffde003c19d866fbeeda9f726d17bd566f9e4c  tests/range_engine.rs
c3105d8349431e44dbb8b9409baae6911e331ebefbcfe532c196b90e8cf30e0a  tools/conservation_check.ml
```

No commit and no push were performed.

---

## 7. Honest limitations

- The Rust engine's `Certified` answer is a derivation witness (rule, derived
  polynomial, exact goal).  It is not a kernel discharge.  The Go lemmas are
  kernel-checked (`hyps=0`, mask `[1;2;3]`); the x86/ADX `RadixFold`
  certificates cite `RADIX_FOLD_BOUNDED` by name and rely on the stated
  conservation identity as a premise.
- The ADX final-flag closure depends on the exact premise `c_16 < B`.  The
  per-operand bounds alone give only `c_16 <= B+1`; the negative-control test
  shows the flag closure then fails.  The premise is obtained from the Go
  generic carry bound, not assumed for free.
- The Montgomery top carry is refused.  The destination-array loop-carried
  frame and the outer boundary are not derivable from the per-pass shift frame,
  and the inverse precondition does not close them; T11.62.4.1 handles the
  separate entry carries.
- `RangeEngine` currently keeps exact nonnegative polynomials.  A bound that
  needs a negative coefficient (a genuine subtraction, rather than a decoded
  conservation identity) is outside the model and refuses.
