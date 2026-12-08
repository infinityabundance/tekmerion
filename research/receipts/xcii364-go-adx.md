# XCII.364 follow-up 3 — Go ADX distributed carry: discovery run

Date: 2026-12-08
Repo: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (no commit, no push).
Tasks: T11.60.7.4 / T11.59.6.5.

Scope: run the straight-line derivation/discovery calculus on the decoded Go
`addMulVVW1024` generic and ADX paths, and test whether the ADX distributed carry is
recovered rather than hand-encoded. This is a **candidate relation**, not a
machine-code proof and not an engine closure. No sealed target was touched.

## 1. Step-stream construction

The 902-byte body is the byte-identical upstream body from
`research/receipts/xcii364-go-assembly.md` (SHA-256
`e34e3cc9a7456f281f56adbb6ba1059d58fc5109122434539da942faf1e428e7`). Its GNU
`objdump` listing was converted once into
`tests/fixtures/go_addmulvvw1024.steps.tsv` (209 rows, relative offsets, engine operand
order: destination first; memory as `qword ptr [reg+disp]`; `MULX` as
`high, low, source`). The test parses that fixture into `crate::tools::derive::Step`.

The selector is resolved structurally, not by name:

```
$ cargo test --offline --test go_adx_streams -- --nocapture
GENERIC_STEPS 133
ADX_STEPS 72
BRANCH fallthrough=0xd target=0x1f2 ret_generic=0x1f1 ret_adx=0x385
```

The `JE` at offset `0x7` has target `0x1f2`; its fallthrough is `0xd`. The generic
stream is `[0xd, 0x1f1)` and the ADX stream is `[0x1f2, 0x385)`; the selector
instructions themselves are excluded from both arithmetic streams. No symbol or
routine name selects operands.

## 2. Generic path (existing single-carry pipeline)

```
GENERIC_LIFT_REFUSED the decoded body writes RDX from 32 carry-threading steps, so the earlier equations cannot be dropped in favour of the last
GENERIC_COMPOSE_REFUSED instruction 10 overwrites rdi between two equations that read it, so elimination would join two different values
GENERIC_ONE_ITER B^2*c2 + rax@3 + B*rdx@3 + B^2*c4 = rax@1 + qword ptr [rcx] + B*rdx@1 + rdi@0
```

- `lift_step` refuses the unrolled body: 16 iterations give 32 carry-threading
  `ADCQ` writers of `RDX`, and collapsing them to one recurrence would drop equations.
- `compose_body_general` refuses the full stream at instruction 10 (`rdi` is
  overwritten between equations that read it).
- On one iteration alone (the most favourable slice) the pipeline composes
  `B^2*c2 + rax@3 + B*rdx@3 + B^2*c4 = rax@1 + qword ptr [rcx] + B*rdx@1 + rdi@0`.
  Here `rax@1 + B*rdx@1` is the product, `rax@3` is the stored low word and
  `rdx@3` is the high word. The `B^2*c2` / `B^2*c4` terms are the carries out of
  the two 64-bit `ADCQ`s, i.e. the overflow beyond 128 bits.

**Answer for the generic path: the one-limb recurrence does not emerge verbatim.**
It emerges only after discharging `c2 = c4 = 0` from the limb bound
(`x_i, y, z_i < B` makes the 128-bit sum `< B^2`). The engine has no rule that
discharges those top-word carries, and it cannot span the unrolled copies as a
loop-carried recurrence. Missing capability: top-carry discharge (or a bound-aware
per-iteration slice), not the recurrence formula.

## 3. ADX path (new two-flag capability)

The engine's existing single-flag semantics cannot represent two independent flag
chains: it conflates `OF` with the carry flag and refuses repeated destination
writes. The minimal generic capability added is
`src/tools/arith_derive/multiflag.rs`:

- decoded flag identities only: `ADC`/`ADCX` read/write `CF`, `ADOX` reads/writes
  `OF`, `ADD`/`SUB` write `CF`, register-zeroing `XOR` clears both;
- separate reaching definitions per flag and per register (straight-line SSA);
- `compose_flag_pair` eliminates the shared value with the existing exact
  `compose`, and refuses `FlagClobbered` when the consumer reads a different
  version of a flag the producer wrote.

Focused tests (all pass): two chains compose into one carry; one chain has no `OF`
term; a flag clobbered while live is refused.

```
$ cargo test --offline --lib tools::arith_derive::multiflag -- --nocapture
TWO_CHAIN rax@2 + B*CF@2 + B*OF@2 = lo@0 + hi@0 + rsi@0
ONE_CHAIN rax@1 + B*CF@2 = lo@0 + rbx@0
CLOBBER CF was clobbered: producer version 2 but consumer reads version 3
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 708 filtered out
```

On the decoded Go ADX stream the lift finds 16 products and 34 flag equations
(17 `ADCX`, 17 `ADOX`). Composing the two equations of an iteration:

```
ADX_I0   r8@2 + B*CF@3 + B*OF@3 = lo@0 + qword ptr [rax]
ADX_I1   r8@4 + B*CF@4 + B*OF@4 = lo@1 + hi@0 + qword ptr [rax+0x8] + CF@3 + OF@3
ADX_RECON rbx@2 + B*CF@19 + B*OF@19 = hi@15 + CF@18 + OF@18
```

For iteration `i` these read, with the structural names derived by the lift:

```
r_i = r8@(2i+2)     F_i = CF@(i+3)     O_i = OF@(i+3)
l_i = lo@i          h_{i-1} = hi@(i-1)  z_i = qword ptr [rax+8i]
```

so `ADX_I1` is exactly

```text
r_i + B*(F_i + O_i) = l_i + h_{i-1} + z_i + F_{i-1} + O_{i-1} .
```

The initial iteration `ADX_I0` omits `CF@0`, `OF@0` and `hi@-1`: the two
`XOR` prologue instructions are decoded as zero definitions of both flags and of
the high-word register, so `c_0 = 0` is established structurally.

**Effective carry.** Reading the next iteration's relation, the incoming terms from
iteration `i` are exactly `hi@i`, `CF@(i+3)` and `OF@(i+3)`; hence
`c_{i+1} = h_i + F_i + O_i`. The closing reconciliation consumes both flags:

```text
rbx@2 + B*(CF@19 + OF@19) = hi@15 + CF@18 + OF@18
```

i.e. `c = h_15 + F_15 + O_15` up to the final residual carries `CF@19`/`OF@19`,
which are zero under the limb bound. That final discharge is *not* done by the
engine here.

**Answer for the ADX path: yes.** The combined relation and the effective carry
emerge from the decoded stream by exact elimination; the formula is not supplied as
a template.

## 4. Range `0 <= c <= y < B`

Exact premise: `0 <= x_i, z_i, y < B` for all `i < N`, `c_0 = 0`, and the per-limb
conservation `r_i + B*c_{i+1} = z_i + x_i*y + c_i` for all `i < N`. Summing the
per-limb relations over `i < N` telescopes the carries to

```text
Z' + B^N c = Z + X*y ,   X, Z, Z' in [0, B^N),  y in [0, B).
```

Then `c = (Z + X*y - Z') / B^N >= 0`, and since `Z <= B^N - 1`,
`X <= B^N - 1` and `Z' >= 0`,

```text
c <= ((B^N - 1) + (B^N - 1)*y) / B^N < y + 1 ,
```

so `c <= y` as an integer, and `y < B`. This is an arithmetic consequence of the
prefix conservation, **not an engine derivation**. The range layer's accumulator
rule is `A_{k+1} = A_k + P_k`; the ADX carry is a telescoping per-limb carry and no
`RangeObligation` was constructed. **Obstruction:** the discovered relation is not
wired into `range.rs`, and the engine did not derive the N-fold prefix conservation
on this target. No range result is claimed as engine-derived.

## 5. Certification status

The relations are construction-site candidates only. The label is
`DiscoveryLabel::derived_candidate()`:

```
ADX_LABEL DerivedCandidate certified=false accepted=false
```

No checker replay, kernel verdict, closure, axiom mask or sealed result is claimed.
The generic path is the published source path, so this is not blind synthesis; the
ADX path is the discovery test.

## 6. Commands

```
$ cargo test --offline --lib tools::arith_derive::multiflag -- --nocapture
$ cargo test --offline --test go_adx_streams -- --nocapture
$ tools/cap.sh --timeout 900 12G -- cargo clippy --offline --lib --tests -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.40s
    cap.sh: group=609149 rc=0 sampled_group_peak_rss_kb=3171740 max_process_vmhwm_kb=1302516
```

Targeted tests: 3 unit tests + 1 integration test pass. Clippy is clean with
`-D warnings`. ARM64 remains statically bound only; aliasing remains unresolved.
