# Receipt — v4 protocol notes (V4.1–V4.3, C4/C5, D2/D4/D8)

- **Date:** 2026-11-30
- **Purpose:** record the protocol/trust decisions in Part VI that need no model and no new
  measurement. Each is a decision or a correction, stated so it can be checked against the tree.

## V4.1 — the nine ARM R2 tasks are development data (adopted)

Fixes motivated by the R2 failure traces are **development**, not held-out evidence, even if the
files are later hidden. This is recorded here and applies to `add_p25519`, `add_p256k1`,
`neg_p25519`, `sub_p25519`, `sub_p256k1` (the R2 failures) and the four R2 accepted tasks once
they inform a fix. A held-out claim may use only fresh splits (V4.2).

## V4.2 — fresh splits (defined)

- The nine x86 counterparts: never evaluated; ARM-only pipeline at present.
- Operation families on untouched curves.
- `openssl-rs` objects: blocked, because there is no rustc→object→proof pipeline.

## V4.3 — freeze hygiene (partly implemented)

Freeze tags exist in the repository:

```
$ git tag --list
freeze-rust-closure-v5
freeze-rust-closure-v6
freeze-x86-sealed-v1
freeze-x86-sealed-v2
freeze-x86-sealed-v3
freeze-x86-sealed-v4
v0.1.0 … v0.3.1
```

The isolation half of V4.3 is now implemented by `tools/isolate_heldout.sh`
(`research/receipts/r3-structural-isolation.md`). What is not yet demonstrated is a tagged freeze
followed by a **single** run in a filesystem containing only ELF objects and `problems.json`.
Hashes recorded after the fact are not a freeze.

## C4 — trust difference (recorded)

`tools/csat_lib.ml` states the kernel-trust position: *"every SAT refutation is replayed by
`LRAT_REFUTE_GEN` inside"* the LCF kernel, and CaDiCaL emits LRAT text directly. So the SAT solver
and the trimming pass are outside the trusted base; only the kernel's replay of the LRAT steps is
inside it. This differs from `bv_decide`, which verifies by reflection. **No compiler enters the
trusted base on this route.**

Scope: this is the trust argument for the C-SAT reference route. It is not a claim that the
route is currently runnable here — `cadical` is absent on this host.

## C5 — scope (recorded)

C-SAT is scoped to linear families: `add`, `sub`, `neg`, `double`, `half`, `optneg`, `triple`,
small-constant `cmul`. Multiplicative families need W4's algebraic closer and are out of scope
for the C-SAT route as stated.

## D2 — the witness `invariant` field is a final-state condition (correction)

In `research/receipts/w2-witnesses.md` the field named `invariant` is, in every row, a statement
about the **final** state, e.g.

```
invariant: `bignum_from_memory (z,4) s = (m + n) MOD p_256`
```

That is the postcondition instantiated at the end state, **not** an inductive loop invariant.
No loop verification is advertised until L-FIT synthesises a real one (L1–L4 remain open). The
field name is retained for compatibility; its meaning is this note.

## D4 — two held-out protocols (adopted)

1. **LOCO within a class** — leave one curve out inside a modulus class.
2. **Leave-one-class-out** — the stronger protocol; this is the one a reviewer should respect.

Both are registered here; neither has been run, because the clean isolated run (R5) and the
model arms do not exist yet.

## D8 — axiom closure (recorded)

Two different results, never merged:

- **benchmark `OK`**: valid under benchmark rules, but the setup inlines preceding theorems with
  `CHEAT_TAC`, so the inherited axiom list is not the three core axioms;
- **full-dependency replay**: the generated proof replayed in a complete, genuinely proved
  s2n-bignum context.

Only the second supports a security claim. `research/receipts/w2-witnesses.md` already records
that the invariant that matters for the benchmark is *"the proof adds no axiom"*, which is what
the judge checks — not that the axiom list is small.
