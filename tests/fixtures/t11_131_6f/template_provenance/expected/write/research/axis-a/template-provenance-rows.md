# Template provenance by accepted row (T11.119.6)

Deterministic output of `tools/template_provenance.py --write`; do not hand-edit.

Self-containment and template-origin exposure are separate questions. No row is
claimed independently constructed (`independently_constructed_claim=false`).

## Counts

- accepted rows: **4**
- rows with a scanned-template match: **2**
- rows without a scanned-template match: **2**
- rows by origin resolution: `classified-from-construction-receipt`=1, `matched-template`=2, `unresolved`=1
- rows by construction-receipt lock relation: `pre-lock`=3, `unknown`=1
- unmatched rows by origin exposure: `consulted-proof-derived`=1, `unknown-needs-review`=1
- rows by template-origin exposure summary: `consulted-proof-derived`=2, `mixed`=1, `unknown-needs-review`=1
- rows by template-origin exposure class: `consulted-proof-derived`=2, `pre-lock-local-source`=1, `pre-lock-unknown`=1
- rows by row construction exposure class: `development-exposed`=3, `unknown`=1
- rows by self-containment status: `self_contained`=3, `unbound`=1

## Post-lock rule boundary

- lock decision: `research/decisions/0002-constructor-development-without-human-proofs.md` at commit `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01T00:00:00Z)
- Decision 0002 standing rule: constructors are developed without human-proof consultation; XCII.667 is the last consulted case; a consulted constructor is permanently development-exposed. Pre-lock rows have no withholding record. The lock boundary used here is the decision-record commit timestamp.

## Per-row table

| task | origin exposure | classes | construction exposure | self-contained | resolution | route / templates | route commit | build date | lock |
|---|---|---|---|---|---|---|---|---|---|
| `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `unbound` | `matched-template` | `emit.rs::MONT_P256_MUL_CLOSE` | — | `2000-01-01` | `pre-lock` |
| `arm.demo.UNRESOLVED_CORRECT` | `unknown-needs-review` | — | `development-exposed` | `self_contained` | `unresolved` | no route mapping for receipt 'research/receipts/unknown-receipt.md' | — | `unknown` | `unknown` |
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | `consulted-proof-derived` | `consulted-proof-derived` | `development-exposed` | `self_contained` | `classified-from-construction-receipt` | `src/tools/emit.rs::arith_add_close_arm` | `ac69f3b74d38434779f6456512ce3800d6a250e8` | `2000-01-01` | `pre-lock` |
| `x86.bignum_madd.BIGNUM_MADD_CORRECT` | `mixed` | `pre-lock-local-source`, `pre-lock-unknown` | `unknown` | `self_contained` | `matched-template` | `emit.rs::EXIT_BITVAL_CONG_LEMMA`, `emit.rs::EXIT_SHIFT_CARRY_LEMMA`, `emit.rs::EXIT_SHIFT_NO_TOP_LEMMA`, `emit.rs::EXIT_STORE_CARRY_LEMMA`, `emit.rs::EXIT_SUM_BOUND_LEMMA`, `emit.rs::EXIT_TOP_BOUND_LEMMA`, `emit.rs::MADD_PROLOGUE_BRANCH_HELPERS`, `emit.rs::MADD_X86_INIT_HELPERS`, `emit.rs::MADD_ZERO_TRIP_HELPERS`, `emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE`, `emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE`, `emit.rs::X86_PADOWN_BRANCH_HELPERS`, `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC`, `src/tools/arith_derive/pass_close_primitives.rs` | — | `2000-01-01` | `pre-lock` |

## Unmatched-row classification detail

| task | route | source files | route introducing commit | route date | build receipt | build date | lock | exposure | human proof consulted | evidence |
|---|---|---|---|---|---|---|---|---|---|---|
| `arm.demo.UNRESOLVED_CORRECT` | `unresolved` | — | `unknown` | `unknown` | `research/receipts/unknown-receipt.md` | `unknown` | `unknown` | `unknown-needs-review` | unknown | `research/axis-a/construction-exposure.json` |
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | `src/tools/emit.rs::arith_add_close_arm` | `src/tools/emit.rs` | `ac69f3b74d38434779f6456512ce3800d6a250e8` | `2000-01-01` | `research/receipts/xcii85-add-close.md` | `2000-01-01` | `pre-lock` | `consulted-proof-derived` | yes: receipt §5.2 states the ARM generic slice bignum_add.ml was read to cross-check loop counts and flag conventions | `research/receipts/xcii85-add-close.md`; `research/decisions/0002-constructor-development-without-human-proofs.md` |

