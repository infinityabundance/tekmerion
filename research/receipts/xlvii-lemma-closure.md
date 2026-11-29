# XLVII — the transitive lemma ledger says: 7,695 is not the closure

- **Date:** 2026-11-29
- **Branch:** `staging`
- **Tool:** `src/bin/lemma_closure.rs` (Rust, 2 unit tests), static name reachability over the
  top-level bindings of `tools/bridge.ml`.
- **Result:** the borrow tactic's closure contains **9 proof-constructing bindings**, of which only
  **3** are among the four measured lemmas. `FLAG_LE` is **not in the closure at all**. The residue
  close reaches **40** proof-constructing bindings, **none** of which has a measured cost. The
  published "four lemmas, 7,695" is therefore a lower-bound-style charge, not the closure.

## 1. Method, and the direction of its error

The tool parses top-level `let`/`let rec`/`and` bindings, builds a name-reference graph over the
binding bodies, and walks from the entry. It is **static name reachability**, not a semantic
dependency graph:

- a name reached dynamically (a string, a record field, a higher-order table) is invisible;
- a name that appears in a comment counts.

For a cost ledger that is the safe direction: it can only make a closure look **smaller**, so a
binding it reports as unmeasured really is unmeasured. It cannot invent a dependency.

## 2. The borrow certificate's closure (verbatim)

```
LEMMA_CLOSURE entry=BRIDGE_BORROW_FLAG_TAC bindings=336 reachable=17 lemmas=9 measured=3 unmeasured=6
LEMMA_CLOSURE_MEASURED SUB_FLAG_ARITH,SUB_CHAIN_FLAG,BIGNUM_BOUND
LEMMA_CLOSURE_UNMEASURED EXP64_SUC
LEMMA_CLOSURE_UNMEASURED CARRY_CHAIN_SUB_STEP
LEMMA_CLOSURE_UNMEASURED CARRY_CHAIN_SUB_BASE
LEMMA_CLOSURE_UNMEASURED SBC_ACC_NUM_0
LEMMA_CLOSURE_UNMEASURED SBC_ACC_NUM
LEMMA_CLOSURE_UNMEASURED bridge_borrow_connect
LEMMA_CLOSURE_COST SUB_FLAG_ARITH cost=5432 in_closure=true
LEMMA_CLOSURE_COST SUB_CHAIN_FLAG cost=253 in_closure=true
LEMMA_CLOSURE_COST BIGNUM_BOUND cost=80 in_closure=true
LEMMA_CLOSURE_COST FLAG_LE cost=1930 in_closure=false
```

This is exactly the reviewer's `XLI.0.3` suspicion, confirmed: `CARRY_CHAIN_SUB_STEP`,
`CARRY_CHAIN_SUB_BASE` and `SBC_ACC_NUM` (plus `SBC_ACC_NUM_0` and `EXP64_SUC`) are in the closure and
unmeasured. `bridge_borrow_connect` is a helper that constructs a proof, not a top-level lemma.

**Consequence for the published number.** `691,292 = 683,597 + 7,695` charges four lemmas, but:

- it **over-charges** by `FLAG_LE` (1,930), which this tactic does not reach;
- it **under-charges** by the six unmeasured bindings above.

The net sign is unknown, so `691,292` is neither an upper nor a lower bound on the closure cost. The
conservative claims that remain true are: *task-only 683,597*, and *four measured lemmas cost 7,695*.
The closure claim must be retired until the unmeasured bindings are measured.

## 3. The residue close's closure

```
LEMMA_CLOSURE entry=BRIDGE_SUB_RESIDUE_ALG_TAC bindings=336 reachable=224 lemmas=40 measured=0 unmeasured=40
LEMMA_CLOSURE_COST SUB_FLAG_ARITH cost=5432 in_closure=false
LEMMA_CLOSURE_COST SUB_CHAIN_FLAG cost=253 in_closure=false
LEMMA_CLOSURE_COST BIGNUM_BOUND cost=80 in_closure=false
LEMMA_CLOSURE_COST FLAG_LE cost=1930 in_closure=false
```

Forty proof-constructing bindings, none with a measured construction cost. This does **not** mean 40
new costs appear in the task count: every one is a top-level `let … = prove`, evaluated while the
answer is constructed, and therefore already inside L7 (1,496,597) under matched-session accounting.
It does mean the *marginal* attribution of the residue close is not established, and the per-phrase
ledger proposed in `xxxii-library-diet-probe.md` is the measurement that would settle it.

## 4. What this changes

1. Every published "64×" claim keeps its **task-only** half (683,597 vs 258,897/293,158 characterisation)
   and loses any implication that the construction closure is fully charged.
2. The transitive ledger is now a runnable artefact, not a promise: one command, one hashable output.
3. The next measurement is a per-phrase ledger of `bridge.ml` loading, which yields the construction
   cost of each of the 6 (borrow) and 40 (residue) bindings in a single run.

## 5. Verification

```
$ cargo test --offline --bin lemma_closure
test result: ok. 2 passed; 0 failed
```

Full output retained by re-running:

```
$ cargo run --offline --quiet --bin lemma_closure -- tools/bridge.ml
```

## 6. Not established

- No cost is claimed for any unmeasured binding. The tool reports names, not inferences.
- The closure is a lower bound by construction (dynamic references are invisible).
- `FLAG_LE` being outside the borrow closure does not prove it is unused elsewhere; it only proves
  this entry does not name it.
