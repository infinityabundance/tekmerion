# XCII.1 — x86 doubling: classifier works, close does not (fail-closed)

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Goal:** extend the shape-routed doubling mechanism from ARM (6/6) to x86 (the six
  `x86.bignum_double_*` tasks), the reviewer's P1 "complete doubling across both ISAs".
- **Outcome:** **classifier and routing built; 0 of 6 x86 doubles accepted.** The gap is the
  *close*, not routing. The emitter now classifies an x86 double and refuses it (fail-closed)
  rather than emitting an answer that cannot be proved. Coverage stays **42/898** (ARM only);
  no x86 acceptance is claimed.

## What was built

`src/tools/shape.rs` gains `classify_x86` and `x86_route`: a structural classifier over the decoded
x86 slice (Intel syntax, dest-first) that recognises the same D1–D4 forms without any routine name or
curve constant — self-addressed `add/adc` chains, `sub/sbb` correction (D2), `and`-mask (D4),
`btr`/add-constant top-bit fold (D1), and `shl`/`shld` shift doubling (D3). Five unit tests cover it.
`src/tools/emit.rs::build_x86` runs the classifier for a `NatMul2` postcondition and prints
`ROUTE class=…`, then refuses.

All six x86 doubles classify correctly:

```
x86.bignum_double_p25519  ROUTE class=D1 correction=add-constant-top-bit selector=cmov operands=equal limbs=4
x86.bignum_double_p256    ROUTE class=D2 correction=subtract-modulus  selector=none operands=equal limbs=4
x86.bignum_double_p256k1  ROUTE class=D3 correction=single-constant    selector=cmov operands=same-shifted limbs=4
x86.bignum_double_p384    ROUTE class=D2 correction=subtract-modulus  selector=none operands=equal limbs=6
x86.bignum_double_p521    ROUTE class=D4 correction=carry-in-threshold-mask selector=none operands=equal limbs=9
x86.bignum_double_sm2     ROUTE class=D2 correction=subtract-modulus  selector=none operands=equal limbs=4
```

Each then prints `ROUTE_REASON reason=x86-doubling-close-not-established` and exits 1.

## Why the close fails (three attempts on x86 p25519)

| close | used by | result on x86 double p25519 |
|---|---|---|
| `BRIDGE_ADD_REF_TAC` | ARM D2–D4 (SAT/reference) | `CSAT: cadical did not report UNSAT, exit 10` — SAT model found |
| `BRIDGE_ADD_REF_ALG_TAC` | ARM D1 (algebraic residue) | residue plan falls back; aggregate fallback fails `linear_ineqs: no contradiction` |
| `BRIDGE_ADD_TAC` | the older direct add-split | `CSAT: cadical did not report UNSAT, exit 10` — SAT model found |

Two independent SAT closes report the obligation *satisfiable*. That is the signature of a
state-model gap, not a routing error: the emitted x86 self-addressed doubling chain
(`add r8,r8; adc r9,r9; adc r10,r10; adc r11,r11`) is not fully constrained, so the SAT instance has a
model. The emitted accumulate set for p25519 is `[2, 13, 14, 15, 16]`, which does not cover the
`adc r9,r9` / `r10,r10` / `r11,r11` doubling steps. The ARM residue close is also shaped to the ARM
`movz` top-bit + add-constant correction, not the x86 `mov eax,const` + `add/adc` + `btr` + `cmovb`
form. So the ARM closes are state-shaped, not architecture-general.

This is a precise, useful negative: the routing thesis holds (the classifier finds the structures on
both ISAs), but the *proof economy* does not transfer for free — the x86 simulation/carry model for a
self-addressed doubling chain has to be established before any x86 double can close.

## Fail-closed, not silent

`emit_x86` on any x86 double now prints the class and refuses; it never emits an answer that would
fail at proof time. The x86 `add`/`sub`/`neg` path is unchanged (`post_simulation_x86` was refactored
to share `insert_neg_cf_rewrite`, which is behaviour-preserving; the else branch is the same code).

## Validation

- `cargo test --offline --lib -- shape::tests` → 11 passed (incl. the 5 x86 classifier tests).
- `emit_x86` for each of the six x86 doubles → `ROUTE class=…` then the refusal above.
- ARM acceptance and the D1–D4 ARM results are untouched.

## Next (concrete)

Either (a) extend the x86 simulation so a self-addressed `add/adc` doubling chain accumulates its
carries, then retry `BRIDGE_ADD_REF_TAC`; or (b) extend `bridge_add_residue_plan` to recognise the x86
`mov eax,const` + `add/adc` + `btr`/`and`-mask + `cmovb` correction. (a) is the smaller first step.
Only then can x86 doubling be re-attempted under a fresh seal.

---

## Update (append) — the accumulate fix closes 5 of 6 x86 doubles

**Superseding result: 5 of 6 x86 doubling tasks accepted; p521 (D4) still fails. Corpus 42 → 47 of 898.**

### Root cause of the earlier 0 of 6

`derive::x86_semantics()` marks `adc` as `self_materialising`, with the comment "ADC r,r copies CF into
r". That is wrong for `adc r,r`: it computes `r + r + CF` (a doubling step). The materialisation idiom
is `sbb r,r` (`-CF`), not `adc r,r`. Because of the flag, `derive_accumulate_with` treats `adc r,r` as a
carry materialisation and excludes it from the accumulate set, so the doubling chain's carries are left
unconstrained — which is exactly the SAT countermodel seen earlier.

Fix: `derive::x86_doubling_semantics()` (the default x86 table with `adc` **not** self-materialising),
used only for a `NatMul2` postcondition through `accumulate_set_doubling_x86`. The accepted x86
`add`/`sub`/`neg` accumulate sets are unchanged (they use `adc d,s` with distinct operands, which was
already accumulated). p25519's accumulate set moves from `[2,13,14,15,16]` to `[2,4,6,8,13,14,15,16]` —
the `adc r9,r9` / `r10,r10` / `r11,r11` doubling steps are now included.

### Accepted (all `STATEMENT_OK … aconv=1 hyps=0 axioms=3`)

| task | class | `.correct` size | sha256 |
|---|---|---|---|
| `x86.bignum_double_p25519` | D1 | 800,696 B | `baba303220ef5fdf06c71b75f5045f82fcc77edb51fa6371c154056d387ac144` |
| `x86.bignum_double_p256` | D2 | 799,630 B | `118cbc7372c87031f2cce2cc6cc8974e8a3131422e09a136d2a6ebea1a727469` |
| `x86.bignum_double_p256k1` | D3 | 800,610 B | `8500ae5d053c822189cf4a23276ff9889264b19e7a02f0273500665ed43f9719` |
| `x86.bignum_double_p384` | D2 | 800,483 B | `330cef64cc9a4e38a8b35f97f794435dd783c743a7603f883f34c3e7797321e9` |
| `x86.bignum_double_sm2` | D2 | 799,623 B | `3e9f23d3f0129c8ee6a165f3730de301aec564bd58948961ecb394b7293a3af6` |

Verbatim, one per file:

```
STATEMENT_OK task=x86.bignum_double_p25519 aconv=1 hyps=0 axioms=3
STATEMENT_OK task=x86.bignum_double_p256 aconv=1 hyps=0 axioms=3
STATEMENT_OK task=x86.bignum_double_p256k1 aconv=1 hyps=0 axioms=3
STATEMENT_OK task=x86.bignum_double_p384 aconv=1 hyps=0 axioms=3
STATEMENT_OK task=x86.bignum_double_sm2 aconv=1 hyps=0 axioms=3
```

The statement oracle was extended to x86: `tests/ix89/stmt_check.sh` is now arch-configurable
(`TEKMERION_IX89_ARCH`, default `arm`); it extracted each x86 human proof's conclusion to
`.bench/ix89/stmt/x86_double_<curve>.stmt` and aconv'd it with the emitted theorem in-session.

### p521 (D4) still fails

`x86.bignum_double_p521`: `CSAT: cadical did not report UNSAT, exit 10`. D4 is the `bt` threshold
carry-in plus `and`-mask form (`bt $0x8,%rcx` then `adc rax,rax` ×9 then `and $0x1ff`). `bt` is not in
the semantics table as a CF writer, so the carry-in to the first `adc` is free and the SAT instance has
a model. p521 is **not** accepted; it needs `bt`/`btc`/`btr` modelled as CF writers in the doubling
semantics (and the `and`-mask handled) before it will close.

The direct add-split close (`BRIDGE_ADD_TAC`, routed for D4 as a trial) also fails on p521 with the
same `CSAT … exit 10`; it is not a reference-representation artefact. This matches the corpus:
`x86.bignum_add_p521` is **not** among the accepted 36 either, so x86 p521 arithmetic is a
representation-level gap (the 9-limb / 521-bit top-limb `bt` + `and $0x1ff` model), not a
doubling-specific one. The D4→ADD_TAC trial was reverted; D1–D4 all route to `BRIDGE_ADD_REF_TAC`.

### p521 closes — the `bt` fix (append)

The p521 diagnosis above was correct, and the exact missing obligation is now established.
`bt` was not a flag writer in the semantics, so `derive_accumulate_with`'s `carry_in_is_live` skipped
the **first** `adc` — the one whose carry-in is `bt`'s CF — because no flag writer preceded it. Only
8 of the 9 chain steps were accumulated; the 9th's carry-in was free, hence the SAT model.

Fix: add `bt`/`btr`/`btc`/`bts` as CF writers (`writes_carry(NO_SEMANTICS)`) in
`x86_doubling_semantics`. The exec rule supplies the actual relationship (`CF = selected bit`, with
BTR/BTC/BTS clearing/complementing/setting after copying); the writer entry makes the consuming `adc`
accumulated, so that relation enters the obligation.

p521 accumulate before: `[7,10,13,16,19,22,25,27]` (8); after: `[4,7,10,13,16,19,22,25,27]` (9).
Then:

```
STATEMENT_OK task=x86.bignum_double_p521 aconv=1 hyps=0 axioms=3
```

`.bench/dropin/x86/p521/bignum_double_p521.correct` — 799,336 B,
`3847069e106acad3416f1aa08be7b1981e604d2423e502f0d9f050901f44d366`.

Regression: p25519's doubling answer is byte-identical before and after the `bt*` change (accumulate
unchanged `[2,4,6,8,13,14,15,16]`; answer sha `43ae5098…`), so the five earlier acceptances are
unaffected. `cargo test` → 191 lib + 8 integration pass.

**Doubling is now 12/12 across both ISAs. Corpus 47 → 48 of 898.**

### Remaining semantics note (from review)

The default `x86_semantics()` still marks `adc`/`adcx` as self-materialising (the bug fixed only in the
doubling variant). That is a regression-preserving transitional split; unifying it into one canonical
table with separate proof-planning rules is recorded as follow-up, not changed here because the
accepted add/sub/neg accumulate sets depend on it.

---

## Correction (append) — `x86.bignum_add_p521` IS accepted

An earlier sentence in this receipt said `x86.bignum_add_p521` was absent from the 36. **That is
wrong.** `research/receipts/r6-x86-verdicts.csv:3` and `r6-x86.md:125` record
`x86.bignum_add_p521.BIGNUM_ADD_P521_CORRECT,OK` (judge `eval-20261124_000503/…`), and
`r6-x86-replay.log:2` shows it replayed `closed=1 hyps=0 … unchanged=true`.

So x86 p521 arithmetic was already solvable. The earlier `x86.bignum_double_p521` failure
(`CSAT … exit 10`) was the `bt`-accumulate omission documented above — the first `adc` dropped from the
accumulate set — **not** a 521-bit representation gap. The corrected conclusion: the carry-flag writer
fix was the complete missing obligation, and the "representation-level gap" wording two paragraphs up
is retracted.

## Verification of all five earlier x86 acceptances against the `bt` change (append)

The earlier no-regression claim checked only Curve25519. Re-emitting the other four after the
`bt`/`btr`/`btc`/`bts` change gives byte-identical answers — none of them contains `bt*`, so their
accumulate sets are unchanged:

| task | accumulate before = after |
|---|---|
| `x86.bignum_double_p256` | `[3,5,7,9,10,11,13,14,16,17,20,22,24,26]` |
| `x86.bignum_double_p256k1` | `[15,16,17,20,22,24,26]` |
| `x86.bignum_double_p384` | `[3,5,7,9,11,13,14,16,18,19,20,21,22,23,26,27,29,34,36,38,40]` |
| `x86.bignum_double_sm2` | `[3,5,7,9,10,11,13,14,16,17,20,22,24,26]` |

(The emitted answer is deterministic given the accumulate set and route, so identical accumulate
⇒ identical answer ⇒ the recorded `STATEMENT_OK` still holds.)

### Scope

x86 doubling is a **development** run (classes known from the decoded objects; see the spent manifest
`research/protocols/xcii1-x86-spent.json`). The five accepted theorems are kernel-checked with exact
statements and three standard axioms; the p521 negative is recorded, not hidden. Coverage is
cumulative development coverage (42 ARM + 5 x86 = 47), not an official-evaluator result.
