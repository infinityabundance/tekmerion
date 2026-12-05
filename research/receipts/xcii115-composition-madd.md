# XCII.115 — composition, elimination certificate, multi-channel form, `madd` attempt

**Task.** T11.20.3, T11.20.4, T11.6.3, T11.20.6. XCII.112 refused a repeated
destination. That was the interim step. This receipt records the composition
engine, its checkable certificate, the typed multi-channel view, and the
honest outcome of both `bignum_madd` attempts.

**Outcome in one line.** Composition is implemented and certified; the six new
tests pass; the multi-channel form reads `m` and the weights from the composed
system. Both `bignum_madd` targets were attempted with the shared mechanism and
**refuse**: ARM at the widening product / unsummed inner recurrence, x86 at the
trimmed-constant exit offset. The rows stay `superseded`; no judge `OK` is
claimed and the ledger is untouched at 253 accepted.

---

## 1. Environment

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          45           4           1          74          79
Swap:            125           0         125
```

`free -g` after:

```
               total        used        free      shared  buff/cache   available
Mem:             125          59           3           1          61          65
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 79/3 G) = 12G`. Every build, test and
clippy run went through `tools/cap.sh 12G --`; every emit through
`tools/cap.sh --timeout 300 4G --`. One at a time, no network. Disk:

```
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  163G  88% /mnt/1tb_kingston
```

No HOL rebuild. No proof ran; the emitted `madd` answers are refusals.

---

## 2. T11.20.3 — exact linear elimination

### 2.1 The algebra

A single `InvariantTerm` is one non-negative conservation relation. Composing
two consecutive writes needs subtraction and a shareable coefficient, so the new
layer is a signed linear system over typed quantities with coefficients in
`Z[B]`, where `B = 2^64`:

```
t + B*c1 = x + y + c0
z + B*c2 = t + w + c1
```

Each `StepEquation` becomes a linear form (`linear_over_labels`, or `linear`
with decoded carry encodings):

```
first  :  +t + B*c1 - x - y - c0 = 0
second :  +z + B*c2 - t - w - c1 = 0
```

The intermediate `t` has coefficient `+1` in the first and `-1` in the second.
`compose` chooses polynomial multipliers `m1, m2` with
`m1*c1(t) + m2*c2(t) = 0` (here `m1 = m2 = 1` after content removal and sign
normalisation), then forms `m1*first + m2*second`. `t` cancels. The shared carry
`c1` is **not** eliminated: its `+B` from the first equation and `-1` from the
second combine in `Z[B]` to `B-1`. The result is

```
z + B*c2 + (B-1)*c1 = x + y + w + c0
```

Implementation (`src/tools/arith_derive.rs`):

| type / function | role |
|---|---|
| `BasePoly` | coefficient polynomial in `B`, add/neg/scale/mul/content |
| `Quantity` | typed symbol: `Value(ValueTerm)`, decoded `Carry`, or `CarryLabel` |
| `LinearEquation` | insertion-ordered signed terms; `canonical()` for equality |
| `ComposeSpec` / `compose` | exact elimination, multiplier normalisation, result order |
| `compose_steps` | bridge two `StepEquation`s; checks the first result is consumed |
| `Composition` | relation + presentation order + certificate |

No rendered string is parsed and no fixed template is used: the multiplier and
the `B-1` coefficient are computed by polynomial arithmetic, and rendering is a
last step.

### 2.2 Test

`tests/tools_arith_derive.rs::composing_two_writes_eliminates_the_intermediate_and_keeps_the_weighted_carry`
builds the two synthetic 64-bit writes, asserts the rendered relation equals

```
z + B*c2 + (B-1)*c1 = x + y + w + c0
```

asserts `t` does not appear, and checks the identity exactly in `u128` on a case
where `x = B-10`, `y = B-20`, `c0 = 5`, `w = 100` give `c1 = c2 = 1` and both
sides equal `2*B + 75`.

---

## 3. T11.20.4 — checkable elimination certificate

Every `compose` returns an `EliminationCertificate`:

```rust
pub struct EliminationCertificate {
    pub base_bits: u32,
    pub equations: Vec<CertificateEquation>, // ordered substituted equations
    pub multipliers: Vec<BasePoly>,          // the coefficient vector, in Z[B]
    pub eliminated: Vec<Quantity>,           // the symbols removed
    pub result: CertificateEquation,         // the resulting identity
    pub side_conditions: Vec<SideCondition>, // limb base, widths, initial carry
}
```

`EliminationCertificate::check()` replays the certificate from its own data:

1. `equations` and `multipliers` have the same nonzero length;
2. `Σ multipliers[i] * equations[i]` is recomputed exactly;
3. every `eliminated` quantity appears in at least two equations and its
   combined coefficient is zero;
4. it is absent from `result`;
5. `result` equals the recomputed combination as a canonical quantity map;
6. each side condition holds: the limb base matches, every operand width equals
   the base width, and the initial carry is present iff it is **not**
   established zero.

The search is untrusted; `check` is the boundary. The constructor also checks
its own certificate before returning.

### 3.1 Tests

- `a_certificate_replays_to_the_same_identity` asserts `check()` is `Ok`,
  that the multiplier vector is `[1, 1]`, that `t` is the only eliminated
  quantity, and that the rendered identity is the boxed form.
- `a_tampered_certificate_is_refused` mutates four independent fields and
  requires a typed error each time:
  - changed result coefficient → `ResultMismatch`;
  - changed multiplier → `EliminatedNotCancelled { t }`;
  - removed equation term → `ResultMismatch`;
  - an elimination claimed on an operand present in only one equation →
    `EliminatedNotShared { x }`.
- `the_certificate_checks_its_side_conditions` falsifies the limb base and
  claims an unproved initial carry is zero; both are refused with
  `SideCondition`.

---

## 4. T11.6.3 — multi-channel conservation

`MultiChannelInvariant::read_from(&LinearEquation, residual)` reads `m` and every
weight from the composed relation, not from a routine name:

- the residual's coefficient must be `+1` or `-1`;
- every other term becomes a channel `(weight, quantity)`, where the weight is
  the term's coefficient polynomial after moving the residual to the left.

For a 64×64→128 accumulate the low word is the `B^0` channel and the high word
the `B^1` channel. Test
`multi_channel_reads_the_weights_from_the_composed_system`:

- reads `R = low + B*high` as `m = 2`, weights `[1, B]`;
- reads the composed two-write relation with residual `z` as `m = 6`
  (four operand channels plus the two weighted carries), showing the channel
  count is a property of the system.

The form is typed; it is **not** yet bound to an emitted `madd` proof (see §5).

---

## 5. T11.20.6 / T11.7.1 — both `madd` targets attempted

Each target was retrieved and emitted twice (ARM via `emit`, x86 via
`emit_x86`), each run capped. The two route logs per target are identical apart
from the `cap.sh` process-group line; no `answer.txt` is produced because the
emitter refuses.

### 5.1 ARM `arm.bignum_madd.BIGNUM_MADD_CORRECT`

Reached the shared composition path. Route log (6-line body):

```
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90
ROUTE_REASON reason=principal-loop principal=1 head=0x10 tail=0x88 test=0x84 counter=X9 direction=up carry=X7:adcs(["X6", "X7"]) nested=[1:X8:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x50 tail=0x70 test=0x70 counter=X10 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
REFUSED at close: "arm.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd (phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90); the composed multi-channel mechanism cannot express it: the widening product `mul x13 x11 x12` has no typed channel: the linear system composes add/sub-with-carry transitions only, and the 64x64->128 low/high words are not quantities in it; the inner recurrence (counter X10) is not summed over its own bound; the missing composed facts are a typed 64x64->128 product channel (low/high words), the inner-loop recurrence summed over its own bound, and the register-carried words as channels. Target rows stay superseded (T11.7.1, T11.20.6).
```

Refusal-body SHA-256 (lines 1–6): `79f4471de062314ec78c0bc52c6db19619631972e3ff6a4388d01ca5a272d085`.
Full log is 1316 bytes (including the `cap.sh` line). No `answer.txt` was
written, so `combine-answer-and-setup.py` / `run-answers.sh` were not run; there
is no judge `PROFILE` line for a task with no answer. The exact missing fact is
the typed refusal above.

### 5.2 x86 `x86.bignum_madd.BIGNUM_MADD_CORRECT`

Refused before composition at the trimmed-constant exit offset:

```
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e
ROUTE_REASON reason=principal-loop principal=1 head=0x1e tail=0x7f test=0x7c counter=R10 direction=up carry=R14:adc(["R15", "R13", "R14"]) nested=[1:R15:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x4c tail=0x65 test=0x65 counter=RBX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x1e tail=0x7f test=0x7c counter=R10 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x84 decoded=0x8e
ROUTE_REASON reason=short-exit-mismatch decoded=0x8e stated=0x84
REFUSED by structure: "x86.bignum_madd.BIGNUM_MADD_CORRECT" returns at offset 0x8e but the postcondition names pc + 0x84
```

Refusal-body SHA-256 (lines 1–7): `90fdbb7bee02b06edbd378ade6247a89ba998157b9bf0ab8e9c9f4e60c2ee27d`.
Full log is 823 bytes. The query names the trimmed constant `bignum_madd_tmc`
and enters at `pc + 0xa`; the emitter's exit check compares the raw object
offset `0x8e` with the statement's trimmed `pc + 0x84`. This is a
trimmed-constant/entry fact, not a composition fact; it must be resolved before
the shared path can even see the product.

### 5.3 The missing composed facts (exact)

The mechanism composes flat add/sub-with-carry transitions. `bignum_madd` needs
three things it does not have:

1. **A typed product channel.** `MUL`/`UMULH` (ARM) and `MUL2`/`IMUL2` (x86)
   produce a low and a high word. The linear system has no `ProductChannel`
   quantity, so the 64×64→128 product cannot enter a conservation relation.
   `compose_body` returns
   `CompositionRefusal::WideningProductUnchanneled { mnemonic, operands }`
   (test `a_widening_product_is_a_typed_refusal`).
2. **The inner recurrence summed over its own bound.** The ARM inner loop
   (`X10`) accumulates over `j`; the flat composer sees its body once, not
   `Σ_j B^j f(j)`.
3. **Register-carried words as channels.** The outer loop carries `X6/X7`
   (ARM) and `R13/R14` (x86) across the back edge as values, not only through
   the flag; a multi-channel invariant must name those channels.

No answer was produced and no judge `OK` is claimed. Both rows stay
`superseded`.

---

## 6. Non-regression

### 6.1 Six anchors (hard)

Re-emitted with the live identity guard restricted to the six tasks; each
SHA-256 and byte count matches the committed identities:

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt          (376129)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt          (376644)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt          (372319)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt          (376452)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt  (373177)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt  (377206)
```

### 6.2 Tests

`cargo test --offline` ended `rc = 0`. The aggregate over the 100 test binaries
is **1124 passed, 0 failed**, with no `FAILED` or `panicked at` line. The
derived-invariant binary:

```
running 19 tests
test a_certificate_replays_to_the_same_identity ... ok
test a_tampered_certificate_is_refused ... ok
test a_widening_product_is_a_typed_refusal ... ok
test composing_two_writes_eliminates_the_intermediate_and_keeps_the_weighted_carry ... ok
test multi_channel_reads_the_weights_from_the_composed_system ... ok
test the_certificate_checks_its_side_conditions ... ok
...
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The ledger test (`accepted_count_matches_the_verdict_csvs`) passed; the ledger
was not modified.

### 6.3 Clippy

```
$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.02s
cap.sh: group=1157356 rc=0 …
```

`rc = 0`, no warning.

---

## 7. Diff

```
 CHANGELOG.md                |   27 ++
 TODO.md                     |   46 ++-
 src/tools/arith_derive.rs   | 1058 +++++++++++++++++++++++++++++++++++++++++-
 src/tools/emit.rs           |   47 +++
 src/tools/proof_ir.rs       |    2 +-
 tests/tools_arith_derive.rs |  222 +++++++++++++-
 6 files changed, 1393 insertions(+), 9 deletions(-)
```

plus this receipt. `src/tools/emit.rs` is the single new `VarArith::Madd` arm
that calls the shared `compose_body` and reports the typed refusal; no renderer,
offset or other family changed. `proof_ir.rs` adds `Ord` to `CarryEncoding` so a
typed `Quantity` can be a map key. The ledger/aggregates, `REPORT.md`, the
evaluator and setup files, the bench tree, `xcii58-madd-shifts.md`, README and
tags were not touched.

---

## 8. What remains

- **T11.17.2 — the operand→array link.** `compose_steps` still receives decoded
  operands by name; the SSA link from the decoded loads/stores to the statement's
  arrays is not built. A swapped operand mapping is still not refused.
- **T11.17.5 — the recurrence certificate.** This receipt certifies a *single
  elimination step*. It does not yet certify the step→recurrence implication, the
  weighted sum, the interior cancellation over the symbolic bounds, or the final
  specification link. Those remain constructed, not independently checked.
- **T11.20.6 — `madd`.** Blocked on the three composed facts in §5.3 and on the
  x86 trimmed-constant exit offset. The rows stay `superseded`.
- **T11.6.3** is done as a typed view; binding it to an emitted multi-channel
  proof is the remaining use, not a new data model.
