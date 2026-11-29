# XLVI — EPI.04 retrieval, and the addition-experiment brief it assembles

- **Date:** 2026-11-29
- **Branch:** `staging`
- **Scope:** `src/episteme/query.rs`, `src/bin/episteme_query.rs`, `tests/episteme_query.rs`,
  `src/episteme/import.rs` (the add profile record), `research/evidence/historical.json`.
- **Result:** the archive is now queryable (`comparable`, `negatives`, `hypothesis`, `environment`,
  `latest`, `mechanisms`), and the addition experiment can be briefed from stored evidence. **5 query
  tests + 1 decomposition test; the importer caught a real arithmetic error in the receipt's own
  decomposition.**

## 1. The importer caught an arithmetic slip

`xli-provenance.md` says `ADD: C 490,962 = DECARRY 427,124 + BOUNDER 62,568`. The importer refuses to
type a derived number, so it computed the sum: **427,124 + 62,568 = 489,692**, which is **1,270 short**
of 490,962. The missing 1,270 is the non-DECARRY material in the same block (`C:flag` 679 +
`C:flag:pre` 581 + `NUM_REDUCE_CONV` 10, from `ix89-human-phases.json`).

The record now stores the headline (490,962), the two major items, the **residual 1,270**, and the
total DECARRY 734,221 — four numbers that do not pretend to be two. This is the failure mode the
structural-derivation rule was added for (`XL.1.1`).

## 2. Retrieval, verbatim

```
$ cargo run --offline --quiet --bin episteme_query -- research/evidence/historical.json comparable benchmark/arm.bignum_sub_p25519
QUERY comparable records=6
```
The six are: `early-borrow-alone` (disconfirmed), `library-diet` (disconfirmed), `p384-p521-crash`
(resource), `direct-residue`, `borrow-certificate-probe`, `borrow-certificate-shipped`. The negatives
come back **with** the positives, in append order.

```
$ ... negatives
QUERY negatives records=6
RECORD exp/sub/early-borrow-alone verdict=HypothesisDisconfirmed ...
RECORD exp/l7/library-diet verdict=HypothesisDisconfirmed ...
RECORD exp/frame/deferred-merge verdict=Regression ...
RECORD exp/liveness/trailing-ret verdict=Regression ...
RECORD exp/fallback/p384-p521-crash verdict=ResourceExhaustion ...
RECORD exp/accounting/2x2-distinction verdict=HypothesisDisconfirmed ...
QUERY_OK command=negatives
```

```
$ ... mechanisms
MECHANISMS 2
MECHANISM BRIDGE_BORROW_FLAG_TAC
  PREMISE a connected subtraction-with-borrow (SBC) chain; ...
  ...
  LIMITATION the transitive closure beyond the four measured lemmas ... is not yet charged (XLI.0.3)
MECHANISM BRIDGE_SUB_RESIDUE_ALG_TAC
  ...
QUERY_OK command=mechanisms
```

Archive: **11 records, 2 mechanisms**, `head 00ea052f71bfd836513ec328f73a1f2822563680bc85ffc9c53b6e081eec0237`,
`sha256 6791db1f171a5bec881d526c1e6b97b4c984c50d22a8bd2216e60f49872827cc`; a second import appends 0.

## 3. The addition brief, assembled from the archive

This is the `XL.3.1`/`XLI.6.5.1` deliverable: what the stored evidence says to check **before** writing
the additive certificate.

**The measured denominator** (`exp/add/human-per-call`, reported from `xli-provenance.md`):

| item | inferences | share of the human proof (1,848,494) |
|---|---:|---:|
| characterisation block C | 490,962 | 26.56 % |
| — DECARRY in C | 427,124 | 23.11 % |
| — BOUNDER in C | 62,568 | 3.38 % |
| — other in C (residual) | 1,270 | 0.07 % |
| final DECARRY | 307,097 | 16.61 % |
| **DECARRY total** | **734,221** | **39.72 %** |

**The gap to close** (`xxxiv-2x2.json`, verified against the artifact): generated **1,844,583** vs
human on the same engine **1,576,920** → **267,663** (ratio 1.16973×). The DECARRY total is 2.74× that
gap, which is why this is the largest single saving on any task.

**What the subtraction history says to expect.** `exp/sub/early-borrow-alone` is the negative that
matters: a cheap characterisation saved **167,922** and left all 24 leaves, because the general path
still ran. The lesson recorded in the archive is not "the fact was wrong" but *"a mathematical fact the
remaining architecture cannot consume delivers little"*. For addition the analogue is that replacing
one DECARRY region is unlikely to be enough; both must be replaced, and the residue/close must be able
to consume the flag.

**The additive identity.** `M + N + b = S + R·c`, `b, c ∈ {0,1}`, `0 ≤ S < R` ⟹
`c = 1 ⇔ R ≤ M + N + b`. Structurally this is `SUB_FLAG_ARITH` with the subtraction replaced by
addition and the comparison reversed; the chain lemma is the additive counterpart of
`SUB_CHAIN_FLAG`. **That is a design proposal, not a stated theorem.** The one difference the archive
already flags: the human add has *two* DECARRY regions (characterisation and final), while sub had one
characterisation and a separate D block.

**Pre-registered target.** `≤ 1,150,000` task-only on `arm.bignum_add_p25519`, with add's route
unchanged if the recogniser does not apply. A rough projection from sub's certificate cost (~4,050)
puts matched add near 1.11 M; the projection is labelled a projection.

**What must be measured before relying on it.** The generated add proof's per-call split. The archive
has Harrison's, not ours (`xli` is explicit). This is the same mistake `XXXVII.3` identified for
negation: the human per-call table is a *size estimate*, not our ledger.

## 4. Does retrieval reduce research effort?

**Not yet measured.** The retrieval above was performed and is reproducible; whether it saves time on
the addition experiment is `XLI.6.5.2`, and it can only be answered by running the experiment with and
without the archive. Claiming a saving now would be exactly the kind of upgrade the four-status rule
forbids.

## 5. Verification

```
$ cargo test --offline --test episteme_query
test result: ok. 5 passed; 0 failed
$ cargo test --offline --test episteme_import
test result: ok. 17 passed; 0 failed
```

## 6. Not established

- No proof was rebuilt.
- The addition certificate does not exist; §3 is a brief with a measured denominator and a proposed
  identity.
- The generated-side add and neg per-call splits remain unmeasured (`XLI.4.2`).

## 7. Correction appended 2026-11-29 (append-only; nothing above is edited)

§3's headline recommendation — build the additive carry certificate to replace Harrison's two
`DECARRY` regions — **does not transfer to our route**. The measured generated-side ledger
(`xlix-add-generated-ledger.md`) shows `C = 0` for `arm.bignum_add_p25519`: the emitted proof runs no
`DECARRY`/`BOUNDER` at all. The real cost is `INT_RING` 545,616 and the `bridge:algebra-arith` blocks
(≈341,768), in `E` (1,251,096) and `D` (85,882).

The retrieval itself worked: it surfaced the human denominator and the subtraction lesson correctly.
What it got wrong was the **transfer** from the human proof's structure to ours, which only a
generated-side measurement could settle. This is the first entry in Episteme's prospective evaluation,
and it is a miss, recorded as one.
