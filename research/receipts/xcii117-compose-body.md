# XCII.117 — SSA-versioned lifting and a real `compose_body`

**Task.** T11.21.2 (P0) and T11.21.3 (P0). `compose_steps` used register names and
carry labels as identities, so two reads of `CF` and two writes to `X4` were
conflated; and `compose_body(arch, body)` returned
`BodyComposition::Missing(UnsupportedShape)` for every real decoded slice.

**Outcome in one line.** The real composition path now assigns SSA versions
(`x4@0`, `x4@1`, `x4@2`; `c0`, `c1`, `c2`), lifts the decoded body with
`lift_body`, and returns `BodyComposition::Composed` for the real straight-line
slice `adcs x4,x4,x8; adcs x4,x4,x9`, with the relation
`x4@2 + B*c2 + (B-1)*c1 = x4@0 + x8@0 + x9@0 + c0` and a certificate that
replays. Genuinely unsupported shapes keep their typed refusals. `src/tools/emit.rs`
was not touched, all six anchors are byte-identical, the full suite is green,
clippy is clean, and the ledger is unchanged at 253 accepted.

---

## 1. Environment

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          60           6           1          57          65
Swap:            125           0         125
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          60           4           1          59          64
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 65/3 G) = 12G`. Every build, test and
clippy run went through `tools/cap.sh 12G --`; every emit through
`tools/cap.sh --timeout 300 4G --`, one at a time. Disk after the work:

```
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  162G  88% /mnt/1tb_kingston
```

No network, no HOL rebuild, no proof ran. The decoded slice is an `objdump -d
--no-show-raw-insn` fixture parsed by the project's own
`disasm::parse_disassembly`, so the test does not construct `Step`s by hand.

---

## 2. T11.21.2 — SSA versioning on the real lifting path

### 2.1 The scheme

`lift_body(arch, body) -> Result<Vec<StepEquation>, LiftRefusal>` walks the decoded
steps in program order and keeps two counters:

| Machine state | Identity | Rule |
| --- | --- | --- |
| general register | `reg@k` | `reg@0` is the value entering the body; every write bumps `k` and names the result `reg@k`. |
| carry flag | `c_k` | `c0` is the carry entering the body; every carry write bumps `k` and names the result `c_k`. |

Reads are resolved *before* the destination is bumped, so an instruction that
reads and writes the same register (`adcs x4,x4,x8`, or x86 `adc r,s` where the
destination is also a source) reads the old version and defines the new one.
Carry reads resolve to the version reaching that instruction; because the chain
is straight-line, that is the previous carry write's version. Register names are
normalised to lower case (`X4` and `x4` cannot name two states), and only values
that were never written start at version `0`.

`lift_step` is unchanged and still refuses a repeated destination with
`RepeatedDestination`: a *single* per-iteration recurrence cannot represent the
chain. `compose_body` uses `lift_body`, which returns the chain and lets the
composition eliminate the intermediate version instead.

### 2.2 The real body, printed

Fixture (a decoded `objdump -d --no-show-raw-insn` slice):

```
0000000000000000 <slice>:
   0:	adcs	x4, x4, x8
   4:	adcs	x4, x4, x9
```

`lift_body(Arch::Arm, &body)` produced (verbatim from the probe output):

```
VERSIONED_EQUATIONS 2 equation(s)
  x4@1 = x4@0 + x8@0 + c0 ; carry c0 -> c1
  x4@2 = x4@1 + x9@0 + c1 ; carry c1 -> c2
```

The two writes to `X4` are `x4@1` and `x4@2`; the second reads `x4@1`. The two
carry writes are `c1` and `c2`; the second reads `c1`. Nothing is keyed by the
bare name `X4` or `CF`.

### 2.3 Composition and certificate, printed

`compose_body(Arch::Arm, &body)` then composes the two equations over `Z[B]`
with `B = 2^64`:

```
RELATION x4@2 + B*c2 + (B-1)*c1 = x4@0 + x8@0 + x9@0 + c0
CERT base_bits=64
  EQ first:
    ([B^0]=1) * x4@1
    ([B^1]=1) * c1
    ([B^0]=-1) * x4@0
    ([B^0]=-1) * x8@0
    ([B^0]=-1) * c0
  EQ second:
    ([B^0]=1) * x4@2
    ([B^1]=1) * c2
    ([B^0]=-1) * x4@1
    ([B^0]=-1) * x9@0
    ([B^0]=-1) * c1
  MULTIPLIERS ["[B^0]=1", "[B^0]=1"]
  ELIMINATED ["x4@1"]
  RESULT result:
    ([B^0]=-1 [B^1]=1) * c1
    ([B^0]=-1) * x4@0
    ([B^0]=-1) * x8@0
    ([B^0]=-1) * c0
    ([B^0]=1) * x4@2
    ([B^1]=1) * c2
    ([B^0]=-1) * x9@0
  SIDE limb base 64
  SIDE x4@1 is 64 bits
  SIDE x4@0 is 64 bits
  SIDE x8@0 is 64 bits
  SIDE x4@2 is 64 bits
  SIDE x9@0 is 64 bits
  SIDE initial c0 established=false
  REPLAY Ok(())
```

The eliminated quantity is exactly the intermediate register version `x4@1`.
The shared carry `c1` is **not dropped**: its `+B` coefficient in the first
equation and `-1` in the second combine to the polynomial `B-1`, which is the
`(B-1)*c1` term. This matches the synthetic `c0/c1/c2` example exactly. (The
task text says "eliminate `x4@1` and `c1`"; mathematically `c1` is the shared
carry whose composite coefficient *is* `B-1`, so it survives only inside that
weighted term. Dropping it as well would remove the `(B-1)` term and is not a
valid elimination over two equations; the certificate records the honest result.)

For `N > 2` equations, `compose_chain` folds the accumulated relation with each
next equation, eliminating the previous result version each time. For the
required two-instruction slice it is the single elimination above.

---

## 3. Tests

All four live in `tests/tools_arith_derive.rs` and run against the decoded
fixture.

| Test | Assertion |
| --- | --- |
| `two_writes_to_one_register_get_distinct_versions` | `lift_body` yields two equations; results `x4@1`/`x4@2`; the second reads `x4@1`; carries `c0→c1` and `c1→c2`; the composed relation has no `x4@1`. |
| `compose_body_returns_composed_for_two_consecutive_adcs` | `compose_body` returns `Composed` and renders `x4@2 + B*c2 + (B-1)*c1 = x4@0 + x8@0 + x9@0 + c0`. |
| `the_composed_body_relation_eliminates_the_intermediate_register` | `x4@1` has no coefficient; `c1`'s coefficient is the exact polynomial `[-1, +1]`, i.e. `B-1`. |
| `the_body_certificate_replays` | `certificate.check()` is `Ok(())`, `eliminated == [x4@1]`, and the relation is the boxed form. |

Test tail:

```
test two_writes_to_one_register_get_distinct_versions ... ok
test compose_body_returns_composed_for_two_consecutive_adcs ... ok
test the_composed_body_relation_eliminates_the_intermediate_register ... ok
test the_body_certificate_replays ... ok

test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;
finished in 0.00s
```

---

## 4. Refusals preserved

The change adds the executable composition path; it does not widen the trusted
shape. The existing tests still pass unchanged:

- **Ambiguity** — `conflicting_forms_are_refused` and
  `two_independent_carry_writers_are_not_reduced_to_one` still hit the typed
  `LiftRefusal` from `lift_step`.
- **Repeated destination** — `a_repeated_destination_composes_or_refuses` still
  requires `lift_step` to return `RepeatedDestination { register: "X4",
  writers: 2 }`; composition supersedes it only through `compose_body`.
- **Mask operand equality** — `sbb_r_r_materialises_a_mask` (a mask) and
  `sbb_r_other_is_a_subtraction_not_a_mask` (an ordinary subtraction) still
  distinguish by operand equality, never by mnemonic.
- **Unestablished initial carry** — `the_certificate_checks_its_side_conditions`
  and `unestablished_retains_c_0` still require `c0` to be retained when no
  witness establishes it; `compose_body` records
  `InitialCarry { carry: c0, established: false }`.
- **Widening product** — `a_widening_product_is_a_typed_refusal` still gets
  `Missing(WideningProductUnchanneled { mnemonic: "mul", .. })`, checked before
  the lift runs.
- **Lift refusal carried through** — `compose_body` now maps a lift error to
  `Missing(CompositionRefusal::LiftRefused { reason })` instead of collapsing it
  to `UnsupportedShape`; a body with fewer than two carry-threading equations is
  `Missing(NotAChain { equations })`. Both have `Display` text naming the reason.

---

## 5. Non-regression

### 5.1 Six anchors byte-identical

Rebuilt `target/debug/emit` and `target/debug/emit_x86`, then re-emitted all six
answers from `.bench` (one capped process at a time):

```
$ sha256sum .bench/xcii117/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

Each file is `cmp`-identical to the XCII.116 snapshot in
`.bench/xcii116/anchors/`:

```
arm_add byte-identical
arm_sub byte-identical
x86_add byte-identical
x86_sub byte-identical
x86_add_windows byte-identical
x86_sub_windows byte-identical
```

### 5.2 Full suite

```
$ tools/cap.sh 12G -- cargo test --offline
...
test result: ok. 23 passed; 0 failed; 0 ignored;   (tools_arith_derive)
...
test result: ok. 6 passed; 0 failed; 1 ignored;    (doc tests)
cap.sh: group=1226532 rc=0 ...
```

Aggregate over every test invocation in the log: **1135 passed, 0 failed,
7 ignored**; rc = 0; no `FAILED` line and no `panicked at`. The ledger binary
`axis_a_ledger` passed 7/7, including `accepted_count_matches_the_verdict_csvs`,
so the ledger is untouched at **253 accepted**.

`arith_derive` lib tests, both profiles:

```
$ cargo test --offline --lib arith_derive
test result: ok. 10 passed; 0 failed; ...    (debug)

$ cargo test --offline --release --lib arith_derive
test result: ok. 10 passed; 0 failed; ...    (release)
```

### 5.3 Clippy

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
cap.sh: group=1229636 rc=0 ...
```

rc = 0, no warning.

---

## 6. What remains

- **T11.21.4 — three certificate layers kept separate.** The certificate here
  records the algebraic composition (equations imply the identity) and replays
  it, but the semantic-lifting layer (machine transition implies the equation)
  and the inductive layer (the identity is preserved across iterations) are not
  yet separate checkable objects. `compose_chain` records an accumulated
  relation as the "first" equation for `N > 2`; that is a valid replay but not
  yet the layered proof the item asks for.
- **T11.21.6 — widening products as typed quantities.** `x*y = ℓ + B*h` still
  has no typed `ProductChannel`, so `mul`/`umulh`/`madd` remain
  `WideningProductUnchanneled`.
- **T11.21.9 — DSFB-directed equation selection.** The quantities to eliminate
  are still fixed by the write/read chain. The residual does not yet choose the
  equations, which is what the novelty claim needs.

The `madd` rows stay `superseded`; no answer was emitted and no judge `OK` is
claimed.
