# XLI — lemma provenance and the add/neg per-call tables

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `effa722`
- **Purpose:** close the provenance question before the next crate (`XXXVI.0.3`), and measure
  Harrison's add and neg arithmetic per call before designing their certificates (`XXXVI.1`).
- **Verdict:** the four lemmas are **Tekmerion's own**, general and chain-length independent, and cost
  **7,695** inferences in L7 — not in the 4,050 task count. The 64× is therefore honest under
  matched-session accounting, with `task + lemma cost = 691,292` reported as a second number. Add's
  characterisation is dominated by `DECARRY` (427,124); neg's is only **1,586**, so its 126K
  same-engine gap is **not** in the characterisation.

## 1. Lemma provenance (`XXXVI.0.3`)

File `tools/bridge.ml`, all `prove` at load (inside the stamped window, before any task tactic):

| lemma | line | inferences |
|---|---:|---:|
| `SUB_FLAG_ARITH` | 5160 | **5,432** |
| `SUB_CHAIN_FLAG` | 5167 | **253** |
| `BIGNUM_BOUND` | 5181 | **80** |
| `FLAG_LE` | 5188 | **1,930** |
| **sum** | | **7,695** |

Statements (verbatim):

```
SUB_FLAG_ARITH:
  !A B S E:num (cf:bool). A + E * bitval cf = B + S /\ S < E ==> (cf <=> A < B)

SUB_CHAIN_FLAG:
  !(xs:int64 list) (ys:int64 list) (ss:int64 list) (cf:bool).
    bignum_of_wordlist xs + 2 EXP (64 * LENGTH xs) * bitval cf =
      bignum_of_wordlist ys + bignum_of_wordlist ss /\
    LENGTH ss = LENGTH xs /\
    bignum_of_wordlist ss < 2 EXP (64 * LENGTH xs)
    ==> (cf <=> bignum_of_wordlist xs < bignum_of_wordlist ys)

BIGNUM_BOUND:
  !l:int64 list k. LENGTH l = k ==> bignum_of_wordlist l < 2 EXP (64 * k)

FLAG_LE:
  !b:bool A B:num. (~b <=> A < B) ==> (b <=> B <= A)
```

**Chain-length independence:** `SUB_FLAG_ARITH` is quantified over an arbitrary weight `E`;
`SUB_CHAIN_FLAG` over arbitrary `xs/ys/ss` and reaches width only through `LENGTH xs`;
`BIGNUM_BOUND` over any `k`; `FLAG_LE` is pure propositional arithmetic on any `A,B`. None mentions
64, 4, 256, 19 or `p_25519`.

**Charged once:** all four are top-level `let … = prove`, evaluated once while the answer term is
constructed; the theorems are then used as kernel lemmas (`ISPECL`/`MP`/`MATCH_MP`), not re-proved per
limb or per use, and they do not grow with chain length. Exactly four evaluations per build.

**Accounting:** the wrappers are inference-neutral (the instrumented build still prints
`STAMP_INFERENCES 2180194` and `STATEMENT_OK …`, delta 0). Second same-engine number:
**task + lemma cost = 683,597 + 7,695 = 691,292** (derived L7 less the lemmas: 1,488,902).

## 2. Harrison's add arithmetic, per call (`XXXVI.1.1`)

`HUMAN_CORRECT_INF 1848494` verified; `parse_human.awk` reconciles exactly.
Phases: PRE 4,978 · A 1,791 · B 786,151 · **C 490,962** · **D 49,680** · E 514,932.

| call / segment | inferences |
|---|---:|
| carry-characterisation block C | **490,962** |
| — `SUBGOAL_THEN`/`THENL` entry | 679 |
| — `FLAG_FROM_CARRY_LE` setup | 581 |
| — DECARRY + rewrite | **427,124** |
| — `BOUNDER_TAC` | **62,568** |
| — `NUM_REDUCE_CONV` (in C) | 10 |
| `MOD_ADD_CASES` | 105 |
| `NUM_REDUCE_CONV` (all calls) | 349 |
| `REAL_ARITH_TAC` | **49,670** |
| `ARITH_TAC` (`E:pb1`) | 15,058 |
| `INT_ARITH_TAC` | 0 (not called) |
| **add arithmetic `C+D`** | **540,642** |

## 3. Harrison's neg arithmetic, per call (`XXXVI.1.2`)

`HUMAN_CORRECT_INF 721473` verified; reconciliation diff 0.
Phases: PRE 1,951 · A 1,074 · B 528,166 · **C 0** · **D 44,425** · E 145,857. **Neg has no carry
characterisation block at all.**

| call / segment | inferences |
|---|---:|
| zero-test rewrite chain (`E:final:rewrite1`) | **1,586** |
| `BOUNDER_TAC` | **13,180** |
| `ARITH_TAC` (two calls) | 701 |
| `NUM_REDUCE_CONV` + `REAL_RAT_REDUCE_CONV` | 3,038 |
| `REAL_INTEGER_TAC` | **16,290** |
| `ASM_ARITH_TAC` | **11,216** |
| **close arithmetic D** | **44,425** |

The marks do not separate the four rewrites from one another, nor the two reduce conversions; no split
is invented.

**Where neg's 126,005 same-engine gap sits:** on the human body, characterisation + close = **46,011**,
2.7× smaller than the gap. The characterisation is therefore **excluded** as the location. This table
cannot split the remainder between close and finalisation, and it contains no generated-side body; the
positive location remains `xxxiv-2x2.md` §2 (≈125,657 downstream of simulation), not a direct
measurement here.

## 4. Consequences for `XXXV.4.4`/`4.5`

- **Add:** the target is the `DECARRY` characterisation (**427,124**) and the final `DECARRY`
  (**307,097**), not `BOUNDER_TAC` (62,568). The two-sided certificate route is directly applicable to
  `FLAG_FROM_CARRY_LE`; the same-engine add gap is 267,663, so removing even the first DECARRY covers
  it. A separate add-residue close may not be needed before that.
- **Neg:** do **not** build a characterisation certificate; it would target 1,586. The gap is in the
  generated close (aggregate/residue), so neg needs the same residue-engine treatment as sub, or a
  cheaper final arithmetic — not a flag characterisation.

## 5. Integrity

- `.bench/human-baseline/**` (3,033 files) sha256 manifest identical before/after; scratch proofs
  restored (`add 27b5e3f1…`, `neg 338ad4b0…`).
- `framework_check.sh hashes` → `UPSTREAM_UNCHANGED 1`; `git status --short` empty.
- Three capped builds, `-j1`, sequential, cap never fired; 67 GB available before.

## 6. One-line verdict

```
LEMMAS: Tekmerion's own (bridge.ml 5160/5167/5181/5188), general and chain-length independent, L7 cost 7,695 (SUB_FLAG_ARITH 5,432, FLAG_LE 1,930, SUB_CHAIN_FLAG 253, BIGNUM_BOUND 80); task+lemma 691,292. ADD: C 490,962 = DECARRY 427,124 + BOUNDER 62,568; final DECARRY 307,097. NEG: no carry block; rewrite chain 1,586, close D 44,425 -> the 126K gap is NOT the characterisation.
```

## 7. Correction appended 2026-11-29 (`XLI.0.2`) — append-only, nothing above is edited

§1 says "None mentions 64, 4, 256, 19 or `p_25519`." That is **not accurate as written**.
`SUB_CHAIN_FLAG`'s statement contains

```
bignum_of_wordlist xs + 2 EXP (64 * LENGTH xs) * bitval cf = ...
```

and its type is `int64 list`. The correct claim, which the 64× does not need to overstate:

- **chain-length independent**: the limb count is symbolic (`LENGTH xs`); no chain length is built in,
  and there is no `4`, `19`, `256` or `p_25519` length literal;
- **not yet limb-width independent**: the words are `int64` and the radix is the literal `64`.

Charging all four lemmas once remains correct: they are top-level `prove` values evaluated while the
answer term is constructed, used thereafter as kernel lemmas. The published numbers stand:
**task-only 683,597; task + four lemma costs 691,292 (0.5387×)**. This is the same per-instance versus
per-width distinction `SUB_FLAG_ARITH` was already understood to draw.
