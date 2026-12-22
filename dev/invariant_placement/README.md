# Residual-directed invariant placement (development prototype)

**Task:** T11.90.6, P0 research prototype. **Status:** development-only, under
`dev/`. It is not a proof constructor, it does not run the HOL kernel, and it
changes no coverage.

This directory answers one narrow question raised by the XCII.483 / XCII.492
receipts:

> At the old proof cut the reordered `madd` has two *equal* carried words
> (`a13b = a14b`), so `NESTED_PASS_TRANSPORT` cannot match. The promotion
> (`mov r14,r15`, and in 041 `mov r13,r14`) happens after that cut. **At which
> cut point does the required property (two distinct carried words) hold?**

The answer is computed on a hand-built abstract model, not proved.

## 1. The abstract machine

`placement.Program` is a tiny CFG of instruction nodes over *accumulator words*
(register names such as `R13`, `R14`, `R15`). The supported opcodes are:

| opcode | effect on the symbolic state |
| --- | --- |
| `mov dst, src` | `dst := src` (copy; `src` is a register or an immediate) |
| `add dst, src` | `dst := dst + src`; flags become a fresh opaque carry symbol |
| `adc dst, src` | `dst := dst + src + CF`; flags become a fresh opaque carry |
| `sub dst, src` | `dst := dst - src`; flags become a fresh opaque carry |
| `sbb dst, src` | `dst := dst - src - CF`; flags become a fresh opaque carry |
| `mul lo, hi, a, b` | `lo := mulLo_<uid>`, `hi := mulHi_<uid>` (opaque product words) |
| `cmp a, b` | no accumulator write; flags become a fresh opaque carry |
| `jb target` | conditional branch; taken edge first, then fall-through |
| `jmp target` | unconditional branch |
| `halt` | end; a single edge to the `END` sentinel |

Any other opcode raises `UnknownInstruction`. The interpreter **refuses rather
than guesses**: an unsupported instruction is a hard error, never an assumed
identity.

The class-A model in the native port (`src/tools/dev_invariant_placement_placement.rs`; the retired Python prototype was `demo.py`, recorded in `research/rust-port-deletions.json`) follows the emitted order recorded in XCII.483
§5.2:

```
... mov r13,r14; add rsi,8; cmp r10,rdi; mov r14,r15; jb <outer_head>
```

The **old cut** is at the outer test, i.e. after `cmp r10,rdi` and before the
promotion `mov r14,r15`. The **later cut** is after the promotion, before `jb`.

## 2. The symbolic-affine abstraction `alpha_j`

`alpha_j` maps a program point `j` to a symbolic affine form for every
accumulator word, computed by `placement.symbolic_state`. It starts at the loop
entry with each loop-carried register seeded by a fresh opaque symbol
(`R13 -> L13`, `R14 -> L14`, `R15 -> L15`), then interprets the forward simple
path to `j`. Carries, product low/high words and loop-entry words are opaque
monomials; only `mov`/`add`/`adc`/`sub`/`sbb` combination is tracked.

Given the invariant `I` (a `placement.Invariant`), the abstraction is evaluated
as:

* `a13b = alpha_j(R13)` — the carried low word,
* `a14b = alpha_j(R14)` — the carried high word,
* `I_expected = alpha_j(R15)` — the promotion source the carried window expects.

## 3. The residual `R(j)`

`placement.residual(program, cut, invariant)` returns a `Residual` with:

```
difference          = a14b - I_expected          (= alpha_j(R14) - alpha_j(R15))
monomials           = number of non-zero terms in `difference`
contributions_equal = (a13b == a14b)             (structurally, not per-assignment)
low, high, expected = the three forms above
```

The full carried-window residual is `RADIX * difference` (`RADIX = 2**64`);
the factor is a positive constant, so it does not change the monomial support
and is factored out of the score.

A residual with `contributions_equal = True` is a *proof* (inside the abstract
model) that the two carried words can never be distinguished at that cut: the
transport premise `a14 + d1 = a13b + Radix*d2`, `a15 + d2 = a14b` cannot be
instantiated with distinct `a13b`, `a14b`.

## 4. Candidate cuts and path interception

A **cut** is a program point *before* a node (plus the `END` sentinel after
`halt`). `placement.select_cut` enumerates either every program point or an
explicit candidate list, and applies three gates in order:

1. **Path interception.** The cut must lie on *every* entry-to-exit path. This
   is an explicit path check: the cut must be reachable from the entry, the exit
   must be reachable from the cut, and the exit must **not** be reachable from
   the entry once the cut is removed (`Program.intercepts_all`). A cut before
   the loop is unreachable from the loop entry; a cut at `END` cannot reach the
   exit; both are refused.
2. **Transport distinctness.** A cut whose residual proves `a13b == a14b` is
   refused, however small its monomial count.
3. **Simplicity.** Among admissible cuts, the one with the fewest residual
   monomials wins; ties are broken by program order (lowest uid first), which is
   deterministic.

If no candidate survives, `select_cut` raises `SelectionRefused` carrying the
per-candidate reasons.

## 5. The four obligations

`placement.check_obligations` reports four structural checks on the selected
cut. They are checks on the abstract model, not a proof:

| obligation | what is checked |
| --- | --- |
| **initialisation** | at loop entry the two carried words are distinct, independent entry symbols |
| **preservation** | at the selected cut the residual is zero and the two carried words are distinct |
| **exit** | at the loop exit the same conditions hold |
| **termination** | structural only: a positive counter advance (`add rsi,8`) feeding the loop test (`cmp`/`jb`) |

## 6. What the demo shows

`target/debug/dev_invariant_placement_demo` prints:

* the class-A residual at the old cut (`a13b = a14b`, non-zero residual, 5
  monomials) and at the later cut (`a13b != a14b`, zero residual);
* the full cut-evaluation table (start-block cuts and `END` refused; the three
  equal-word cuts n9–n11 refused; the later cut selected);
* the four obligations;
* a negative control in which two disjoint exit branches admit no cut that
  intercepts both, and the selection is refused.

## 7. Honest boundary

* This is a **hand-built abstract model derived from the receipt**, not the real
  x86 instruction stream and not a production proof constructor.
* It **does not construct a proof**, **does not run the kernel**, and **does not
  change coverage**. It does not decide whether the later cut actually closes
  the nine reordered variants; it only shows, on the abstract model, that the
  required distinctness of the two carried words holds there and fails at the
  old cut.
* The symbolic interpreter covers the opcodes needed for the `madd` inner/outer
  epilogue shape. If a real instruction outside that set is needed, the model
  must be extended or the tool refuses; it never guesses.
* The obligations are structural checks. `termination` is not a termination
  proof, and `preservation` is evaluated at the selected cut rather than as a
  full fixpoint over arbitrary iteration counts.
* Native Rust only; no network, HOL or Python runtime.

Receipt: `research/receipts/xcii509-invariant-placement.md`.
