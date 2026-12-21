# Template provenance map (T11.119.6)

Deterministic output of `tools/template_provenance.py --write`; do not hand-edit.

Exposure classes are origin-exposure classes over the emitter template text. They
are separate from answer self-containment and from any independent-synthesis
claim: `independently_built` is `false` for every template and every row.

## Scope and definition

- Scanned files: `src/tools/emit.rs`, `src/tools/arith_derive/exit_frame.rs`, `src/tools/arith_derive/pass_conservation.rs`, `src/tools/arith_derive/pass_close.rs`, `src/tools/arith_derive/mont_unguarded_primitives.rs`, `src/tools/mod_loop_templates.rs`, `src/tools/inline_answer.rs`
- Tagged Rust files: `src/tools/emit.rs`, `src/tools/arith_derive/exit_frame.rs`, `src/tools/arith_derive/pass_conservation.rs`, `src/tools/arith_derive/pass_close.rs`, `src/tools/arith_derive/mont_unguarded_primitives.rs`, `src/tools/mod_loop_templates.rs`, `src/tools/inline_answer.rs`
- every const &str in the scanned files that is a multiline raw proof/template string, a proof/tactic-bearing string, or a known explicit template macro/concat constant; plus the dynamic template functions in src/tools/emit.rs; queries/statements and plain config strings are excluded
- text_sha256 is the SHA-256 of the decoded literal text for literal constants and of the declaration/function source span for macro/concat/dynamic templates; bytes is the decoded literal length or the source-span length

## Counts

- templates: **81**
- constants: **77**; dynamic template functions: **4**
- related lemma/template source groups: **8**
- unknown-needs-review templates: **0**; pre-lock-unknown templates: **31**
- row origin resolution: `classified-from-construction-receipt`=1, `matched-template`=2, `unresolved`=1
- exposure classes: `consulted-proof-derived`=44, `post-lock-no-human-proof-recorded`=3, `pre-lock-local-source`=3, `pre-lock-unknown`=31
- legacy exposure classes: `candidate-clean`=3, `development-exposed`=44, `unknown`=34
- template rows with proof-local helper names: 1

## Complete template table

| id | file | lines | bytes | introducing commit | date | exposure | legacy | proof-local helpers |
|---|---|---|---:|---|---|---|---|---|
| `src/tools/arith_derive/exit_frame.rs::PRODUCT_BRIDGE_LEMMA` | `src/tools/arith_derive/exit_frame.rs` | 4-4 | 44 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_CONDITIONAL_TACTIC` | `src/tools/arith_derive/mont_unguarded_primitives.rs` | 4-4 | 57 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `post-lock-no-human-proof-recorded` | `candidate-clean` | none |
| `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC` | `src/tools/arith_derive/mont_unguarded_primitives.rs` | 7-7 | 50 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `post-lock-no-human-proof-recorded` | `candidate-clean` | none |
| `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC` | `src/tools/arith_derive/pass_close.rs` | 4-4 | 41 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-local-source` | `unknown` | none |
| `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC_DIAGNOSTIC` | `src/tools/arith_derive/pass_close.rs` | 7-7 | 52 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-local-source` | `unknown` | none |
| `src/tools/arith_derive/pass_conservation.rs::PASS_STEP_LEMMA` | `src/tools/arith_derive/pass_conservation.rs` | 4-4 | 39 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/arith_derive/pass_conservation.rs::PASS_TRANSPORT_LEMMA` | `src/tools/arith_derive/pass_conservation.rs` | 7-7 | 44 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_BITVAL_CONG_LEMMA` | `src/tools/emit.rs` | 5-5 | 46 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_SHIFT_CARRY_LEMMA` | `src/tools/emit.rs` | 8-8 | 46 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_SHIFT_NO_TOP_LEMMA` | `src/tools/emit.rs` | 11-11 | 47 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_STORE_CARRY_LEMMA` | `src/tools/emit.rs` | 14-14 | 46 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_SUM_BOUND_LEMMA` | `src/tools/emit.rs` | 17-17 | 44 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_TOP_BOUND_LEMMA` | `src/tools/emit.rs` | 20-20 | 44 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::INIT_MARK` | `src/tools/emit.rs` | 23-23 | 33 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::KARATSUBA_MUL_6_12_CLOSE` | `src/tools/emit.rs` | 26-26 | 48 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MADD_ACC_CLOSE_HELPERS` | `src/tools/emit.rs` | 29-29 | 46 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MADD_PROLOGUE_BRANCH_HELPERS` | `src/tools/emit.rs` | 32-32 | 52 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MADD_X86_INIT_HELPERS` | `src/tools/emit.rs` | 35-35 | 45 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MADD_ZERO_TRIP_CLOSE_TEMPLATE` | `src/tools/emit.rs` | 38-38 | 53 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MADD_ZERO_TRIP_HELPERS` | `src/tools/emit.rs` | 41-41 | 46 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE` | `src/tools/emit.rs` | 44-44 | 57 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MEASURE_PREAMBLE_INSTRUMENTED` | `src/tools/emit.rs` | 47-47 | 53 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MEASURE_PREAMBLE_PORTABLE` | `src/tools/emit.rs` | 50-50 | 49 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MODMUL_P256K1_MUL_CLOSE` | `src/tools/emit.rs` | 53-53 | 47 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MODMUL_P256K1_SQR_CLOSE` | `src/tools/emit.rs` | 56-56 | 47 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MODMUL_P521_MUL_CLOSE` | `src/tools/emit.rs` | 59-59 | 45 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MODMUL_P521_SQR_CLOSE` | `src/tools/emit.rs` | 62-62 | 45 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_AMONTMUL_P256_ALT_CLOSE` | `src/tools/emit.rs` | 65-65 | 52 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_AMONTMUL_P384_ALT_CLOSE` | `src/tools/emit.rs` | 68-68 | 52 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_AMONTSQR_P256_ALT_CLOSE` | `src/tools/emit.rs` | 71-71 | 52 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_AMONTSQR_P384_ALT_CLOSE` | `src/tools/emit.rs` | 74-74 | 52 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_P256_MUL_CLOSE` | `src/tools/emit.rs` | 77-77 | 43 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_P256_SQR_CLOSE` | `src/tools/emit.rs` | 80-80 | 43 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_P384_MUL_CLOSE` | `src/tools/emit.rs` | 83-83 | 43 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_P384_SQR_CLOSE` | `src/tools/emit.rs` | 86-86 | 43 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_P521_MUL_CLOSE` | `src/tools/emit.rs` | 89-89 | 43 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_P521_SQR_CLOSE` | `src/tools/emit.rs` | 92-92 | 43 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_AMONTMUL_P256_ALT_CLOSE` | `src/tools/emit.rs` | 95-95 | 56 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_AMONTMUL_P384_ALT_CLOSE` | `src/tools/emit.rs` | 98-98 | 56 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_AMONTSQR_P256_ALT_CLOSE` | `src/tools/emit.rs` | 101-101 | 56 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_AMONTSQR_P384_ALT_CLOSE` | `src/tools/emit.rs` | 104-104 | 56 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_MULX_P256_MONTMUL_CLOSE` | `src/tools/emit.rs` | 107-107 | 56 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_MULX_P256_MONTSQR_CLOSE` | `src/tools/emit.rs` | 110-110 | 56 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_MULX_P384_MONTMUL_CLOSE` | `src/tools/emit.rs` | 113-113 | 56 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_MULX_P384_MONTSQR_CLOSE` | `src/tools/emit.rs` | 116-116 | 56 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_MULX_P521_MONTMUL_CLOSE` | `src/tools/emit.rs` | 119-119 | 56 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_MULX_P521_MONTSQR_CLOSE` | `src/tools/emit.rs` | 122-122 | 56 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_P256_MUL_CLOSE` | `src/tools/emit.rs` | 125-125 | 47 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_P256_SQR_CLOSE` | `src/tools/emit.rs` | 128-128 | 47 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_P384_MUL_CLOSE` | `src/tools/emit.rs` | 131-131 | 47 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_P384_SQR_CLOSE` | `src/tools/emit.rs` | 134-134 | 47 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_P521_MUL_CLOSE` | `src/tools/emit.rs` | 137-137 | 47 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_P521_SQR_CLOSE` | `src/tools/emit.rs` | 140-140 | 47 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MULADD_FOLD_N_HELPER` | `src/tools/emit.rs` | 143-143 | 44 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-local-source` | `unknown` | none |
| `emit.rs::NEG_CF_REWRITE` | `src/tools/emit.rs` | 146-146 | 38 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::PHASE_PREFIX` | `src/tools/emit.rs` | 149-149 | 36 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::TAIL#break_accumulator_chain` | `src/tools/emit.rs` | 153-153 | 28 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::TAIL#break_p3_chain` | `src/tools/emit.rs` | 158-158 | 28 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::TAIL#break_zero_trip_close` | `src/tools/emit.rs` | 163-163 | 28 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::TEKMERION_ARM_SIMULATION` | `src/tools/emit.rs` | 167-167 | 48 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::TEKMERION_ARM_TACTIC` | `src/tools/emit.rs` | 170-170 | 44 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::WORD_BYTE_REVERSE_ARM_CLOSE` | `src/tools/emit.rs` | 173-173 | 51 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::WORD_BYTE_REVERSE_X86_CLOSE` | `src/tools/emit.rs` | 176-176 | 51 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE` | `src/tools/emit.rs` | 179-179 | 60 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::X86_PADOWN_BRANCH_HELPERS` | `src/tools/emit.rs` | 182-182 | 49 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE` | `src/tools/emit.rs` | 185-187 | 63 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS` | `src/tools/emit.rs` | 190-192 | 64 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION` | `src/tools/emit.rs` | 195-198 | 99 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | trivsublemma |
| `emit.rs::dynamic::MONT_UNGUARDED_CLOSE` | `src/tools/emit.rs` | 201-203 | 70 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `post-lock-no-human-proof-recorded` | `candidate-clean` | none |
| `src/tools/inline_answer.rs::TACTIC_ADD_P384` | `src/tools/inline_answer.rs` | 4-4 | 39 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/inline_answer.rs::TACTIC_ADD_REF` | `src/tools/inline_answer.rs` | 7-7 | 38 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/inline_answer.rs::TACTIC_NEG` | `src/tools/inline_answer.rs` | 10-10 | 34 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/inline_answer.rs::TACTIC_SUB` | `src/tools/inline_answer.rs` | 13-13 | 34 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/mod_loop_templates.rs::ARM_MODADD` | `src/tools/mod_loop_templates.rs` | 4-4 | 34 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::ARM_MODDOUBLE` | `src/tools/mod_loop_templates.rs` | 7-7 | 37 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::ARM_MODOPTNEG` | `src/tools/mod_loop_templates.rs` | 10-10 | 37 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::ARM_MODSUB` | `src/tools/mod_loop_templates.rs` | 13-13 | 34 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::X86_MODADD` | `src/tools/mod_loop_templates.rs` | 16-16 | 34 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::X86_MODDOUBLE` | `src/tools/mod_loop_templates.rs` | 19-19 | 37 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::X86_MODOPTNEG` | `src/tools/mod_loop_templates.rs` | 22-22 | 37 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::X86_MODSUB` | `src/tools/mod_loop_templates.rs` | 25-25 | 34 | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `consulted-proof-derived` | `development-exposed` | none |

## Related lemma/template source groups

| id | bytes | sha256 | introducing commit | date | exposure | legacy | tagging |
|---|---:|---|---|---|---|---|---|
| `src/tools/arith_derive/cmadd.rs` | 45 | `09d1f25bc8e579d066d8be181bf757f8d6ace398b8cf55920970c6a39c8af65c` | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |
| `src/tools/arith_derive/cmadd_primitives.rs` | 33 | `f6cfc7699d267177e721f32efcacf8c7cb5152a0a39b2efd952422ba6bf2e0b8` | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |
| `src/tools/arith_derive/mont_unguarded_primitives.rs` | 854 | `bea0c291e0ce98166d9b77b62922d6bbb118ac394d065f289a49a68d873b1544` | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `post-lock-no-human-proof-recorded` | `candidate-clean` | not-tagged-content-addressed |
| `src/tools/arith_derive/pass_close_primitives.rs` | 34 | `a5f3d7ba91a4f5ef4cff506d968402b40e858593cd8c43e03a0dc45b662c13f9` | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-local-source` | `unknown` | not-tagged-content-addressed |
| `src/tools/arith_derive/structured_answer.rs` | 33 | `7c5e3004139dcf22f11f2fb5ca150c396a2721df8d1ae4afe4bcafb2e4d770c0` | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |
| `tools/cmadd_library_check.ml` | 16 | `c0032d24171e1b7be336e0e9098e87dfaf9de74c99e2bb4fc534e41f7afbb388` | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |
| `tools/cmadd_m1_library_check.ml` | 16 | `c0032d24171e1b7be336e0e9098e87dfaf9de74c99e2bb4fc534e41f7afbb388` | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |
| `tools/cmadd_tactic_template.ml` | 41 | `a92cf4735179c64ce7653f46c556565c499563c286781b0f31f8c7b2238539f8` | `ac69f3b74d38434779f6456512ce3800d6a250e8` | 2000-01-01 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |

## Template-to-accepted-row counts

| template | accepted rows | rows sample |
|---|---:|---|
| `src/tools/arith_derive/exit_frame.rs::PRODUCT_BRIDGE_LEMMA` | 0 | — |
| `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_CONDITIONAL_TACTIC` | 0 | — |
| `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC` | 0 | — |
| `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC_DIAGNOSTIC` | 0 | — |
| `src/tools/arith_derive/pass_conservation.rs::PASS_STEP_LEMMA` | 0 | — |
| `src/tools/arith_derive/pass_conservation.rs::PASS_TRANSPORT_LEMMA` | 0 | — |
| `emit.rs::EXIT_BITVAL_CONG_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::EXIT_SHIFT_CARRY_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::EXIT_SHIFT_NO_TOP_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::EXIT_STORE_CARRY_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::EXIT_SUM_BOUND_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::EXIT_TOP_BOUND_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::INIT_MARK` | 0 | — |
| `emit.rs::KARATSUBA_MUL_6_12_CLOSE` | 0 | — |
| `emit.rs::MADD_ACC_CLOSE_HELPERS` | 0 | — |
| `emit.rs::MADD_PROLOGUE_BRANCH_HELPERS` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::MADD_X86_INIT_HELPERS` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::MADD_ZERO_TRIP_CLOSE_TEMPLATE` | 0 | — |
| `emit.rs::MADD_ZERO_TRIP_HELPERS` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::MEASURE_PREAMBLE_INSTRUMENTED` | 0 | — |
| `emit.rs::MEASURE_PREAMBLE_PORTABLE` | 0 | — |
| `emit.rs::MODMUL_P256K1_MUL_CLOSE` | 0 | — |
| `emit.rs::MODMUL_P256K1_SQR_CLOSE` | 0 | — |
| `emit.rs::MODMUL_P521_MUL_CLOSE` | 0 | — |
| `emit.rs::MODMUL_P521_SQR_CLOSE` | 0 | — |
| `emit.rs::MONT_AMONTMUL_P256_ALT_CLOSE` | 0 | — |
| `emit.rs::MONT_AMONTMUL_P384_ALT_CLOSE` | 0 | — |
| `emit.rs::MONT_AMONTSQR_P256_ALT_CLOSE` | 0 | — |
| `emit.rs::MONT_AMONTSQR_P384_ALT_CLOSE` | 0 | — |
| `emit.rs::MONT_P256_MUL_CLOSE` | 1 | arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT |
| `emit.rs::MONT_P256_SQR_CLOSE` | 0 | — |
| `emit.rs::MONT_P384_MUL_CLOSE` | 0 | — |
| `emit.rs::MONT_P384_SQR_CLOSE` | 0 | — |
| `emit.rs::MONT_P521_MUL_CLOSE` | 0 | — |
| `emit.rs::MONT_P521_SQR_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_AMONTMUL_P256_ALT_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_AMONTMUL_P384_ALT_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_AMONTSQR_P256_ALT_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_AMONTSQR_P384_ALT_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_MULX_P256_MONTMUL_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_MULX_P256_MONTSQR_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_MULX_P384_MONTMUL_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_MULX_P384_MONTSQR_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_MULX_P521_MONTMUL_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_MULX_P521_MONTSQR_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_P256_MUL_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_P256_SQR_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_P384_MUL_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_P384_SQR_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_P521_MUL_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_P521_SQR_CLOSE` | 0 | — |
| `emit.rs::MULADD_FOLD_N_HELPER` | 0 | — |
| `emit.rs::NEG_CF_REWRITE` | 0 | — |
| `emit.rs::PHASE_PREFIX` | 0 | — |
| `emit.rs::TAIL#break_accumulator_chain` | 0 | — |
| `emit.rs::TAIL#break_p3_chain` | 0 | — |
| `emit.rs::TAIL#break_zero_trip_close` | 0 | — |
| `emit.rs::TEKMERION_ARM_SIMULATION` | 0 | — |
| `emit.rs::TEKMERION_ARM_TACTIC` | 0 | — |
| `emit.rs::WORD_BYTE_REVERSE_ARM_CLOSE` | 0 | — |
| `emit.rs::WORD_BYTE_REVERSE_X86_CLOSE` | 0 | — |
| `emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::X86_PADOWN_BRANCH_HELPERS` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE` | 0 | — |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS` | 0 | — |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION` | 0 | — |
| `emit.rs::dynamic::MONT_UNGUARDED_CLOSE` | 0 | — |
| `src/tools/inline_answer.rs::TACTIC_ADD_P384` | 0 | — |
| `src/tools/inline_answer.rs::TACTIC_ADD_REF` | 0 | — |
| `src/tools/inline_answer.rs::TACTIC_NEG` | 0 | — |
| `src/tools/inline_answer.rs::TACTIC_SUB` | 0 | — |
| `src/tools/mod_loop_templates.rs::ARM_MODADD` | 0 | — |
| `src/tools/mod_loop_templates.rs::ARM_MODDOUBLE` | 0 | — |
| `src/tools/mod_loop_templates.rs::ARM_MODOPTNEG` | 0 | — |
| `src/tools/mod_loop_templates.rs::ARM_MODSUB` | 0 | — |
| `src/tools/mod_loop_templates.rs::X86_MODADD` | 0 | — |
| `src/tools/mod_loop_templates.rs::X86_MODDOUBLE` | 0 | — |
| `src/tools/mod_loop_templates.rs::X86_MODOPTNEG` | 0 | — |
| `src/tools/mod_loop_templates.rs::X86_MODSUB` | 0 | — |

## Provenance evidence and notes

### `src/tools/arith_derive/exit_frame.rs::PRODUCT_BRIDGE_LEMMA`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PRODUCT_BRIDGE_LEMMA' -- src/tools/arith_derive/exit_frame.rs` in src/tools/arith_derive/exit_frame.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii429-nested-conservation.md` (NESTED_PRODUCT_BRIDGE from the nested conservation work); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: General product-bridge lemma (T11.71.3b); pre-lock unknown exposure.

### `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_CONDITIONAL_TACTIC`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S MONT_UNGUARDED_MASK_TACTIC -- src/tools/emit.rs src/tools/arith_derive/mont_unguarded_primitives.rs` in src/tools/arith_derive/mont_unguarded_primitives.rs
- origin exposure: `post-lock-no-human-proof-recorded` (legacy `candidate-clean`); human_proof_consulted: no
- proof-local helpers: none
- evidence: `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` (§10: no human proof file was opened or read during the XCII.681 unguarded construction); `research/receipts/xcii700-mont-unguarded-primitives.md` (T11.112.2 extracted the closes into typed primitives; no human proof read); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Post-lock unguarded close templates; XCII.681 introduced the text, XCII.700 moved it into typed primitives. No human proof consultation recorded; not an independence claim.

### `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S MONT_UNGUARDED_MASK_TACTIC -- src/tools/emit.rs src/tools/arith_derive/mont_unguarded_primitives.rs` in src/tools/arith_derive/mont_unguarded_primitives.rs
- origin exposure: `post-lock-no-human-proof-recorded` (legacy `candidate-clean`); human_proof_consulted: no
- proof-local helpers: none
- evidence: `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` (§10: no human proof file was opened or read during the XCII.681 unguarded construction); `research/receipts/xcii700-mont-unguarded-primitives.md` (T11.112.2 extracted the closes into typed primitives; no human proof read); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Post-lock unguarded close templates; XCII.681 introduced the text, XCII.700 moved it into typed primitives. No human proof consultation recorded; not an independence claim.

### `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PASS_CLOSE_TACTIC' -- src/tools/arith_derive/pass_close.rs` in src/tools/arith_derive/pass_close.rs
- origin exposure: `pre-lock-local-source` (legacy `unknown`); human_proof_consulted: no: ported verbatim from the programme's own verified .bench/xcii437/closing_v6.ml; upstream proof read=no
- proof-local helpers: none
- evidence: `research/receipts/xcii437-pass-contribution.md` (§16: local closing_v6.ml verified closing); `research/receipts/xcii438-emitter-closing.md` (§3 lines 50-96: PASS_CLOSE_TACTIC embedded verbatim from closing_v6.ml; line 340 upstream proof was not read); `research/receipts/xcii442-hand-authored-texts.md` (PASS_CLOSE_TACTIC recorded as hand-authored closing template); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Local programme closing, not a human proof; pre-decision-0002 so no withholding record. PASS_CLOSE_TACTIC_DIAGNOSTIC is the same closing with diagnostic wrapping.

### `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC_DIAGNOSTIC`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PASS_CLOSE_TACTIC_DIAGNOSTIC' -- src/tools/arith_derive/pass_close.rs` in src/tools/arith_derive/pass_close.rs
- origin exposure: `pre-lock-local-source` (legacy `unknown`); human_proof_consulted: no: ported verbatim from the programme's own verified .bench/xcii437/closing_v6.ml; upstream proof read=no
- proof-local helpers: none
- evidence: `research/receipts/xcii437-pass-contribution.md` (§16: local closing_v6.ml verified closing); `research/receipts/xcii438-emitter-closing.md` (§3 lines 50-96: PASS_CLOSE_TACTIC embedded verbatim from closing_v6.ml; line 340 upstream proof was not read); `research/receipts/xcii442-hand-authored-texts.md` (PASS_CLOSE_TACTIC recorded as hand-authored closing template); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Local programme closing, not a human proof; pre-decision-0002 so no withholding record. PASS_CLOSE_TACTIC_DIAGNOSTIC is the same closing with diagnostic wrapping.

### `src/tools/arith_derive/pass_conservation.rs::PASS_STEP_LEMMA`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PASS_STEP_LEMMA' -- src/tools/arith_derive/pass_conservation.rs` in src/tools/arith_derive/pass_conservation.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii429-nested-conservation.md` (nested pass-transport/step lemmas (T11.71.3)); `research/receipts/xcii435-exit-carrier.md` (exit carrier consumes the nested pass transport); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Nested pass conservation lemmas (T11.71.3); pre-lock unknown exposure.

### `src/tools/arith_derive/pass_conservation.rs::PASS_TRANSPORT_LEMMA`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PASS_TRANSPORT_LEMMA' -- src/tools/arith_derive/pass_conservation.rs` in src/tools/arith_derive/pass_conservation.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii429-nested-conservation.md` (nested pass-transport/step lemmas (T11.71.3)); `research/receipts/xcii435-exit-carrier.md` (exit carrier consumes the nested pass transport); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Nested pass conservation lemmas (T11.71.3); pre-lock unknown exposure.

### `emit.rs::EXIT_BITVAL_CONG_LEMMA`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_BITVAL_CONG_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::EXIT_SHIFT_CARRY_LEMMA`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_SHIFT_CARRY_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::EXIT_SHIFT_NO_TOP_LEMMA`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_SHIFT_NO_TOP_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::EXIT_STORE_CARRY_LEMMA`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_STORE_CARRY_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::EXIT_SUM_BOUND_LEMMA`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_SUM_BOUND_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::EXIT_TOP_BOUND_LEMMA`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_TOP_BOUND_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::INIT_MARK`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const INIT_MARK' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/ix65-same-obligation-and-phases.md` (IX.65 measurement phase markers; instrumentation text, no proof lemma content); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Measurement-mode csat_mark instrumentation; pre-lock with no withholding record.

### `emit.rs::KARATSUBA_MUL_6_12_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const KARATSUBA_MUL_6_12_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii14-karatsuba-3limb.md` (§intro lines 9-12 and §2/§4: mul_6_12 is the ported upstream staged proof, not a from-scratch derivation); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Ported upstream staged Karatsuba mul_6_12 close (XCII.14).

### `emit.rs::MADD_ACC_CLOSE_HELPERS`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_ACC_CLOSE_HELPERS' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii239-close.md` (§2/§3: MADD_ADC_CARRY and MADD_ACC_FOLD added from the prologue residual; proved in the local probe); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Residual-derived madd accumulator helpers (XCII.239); pre-lock unknown exposure.

### `emit.rs::MADD_PROLOGUE_BRANCH_HELPERS`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_PROLOGUE_BRANCH_HELPERS' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii224-ensures.md` (§2: generic inline lemmas (MADD_VAL_CSEL_MIN/SUB/LS_PURE) added for the decoded b.ls residual; no human proof cited); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Residual/decoded-derivation helpers (XCII.224); pre-decision-0002, no withholding record, exposure unknown.

### `emit.rs::MADD_X86_INIT_HELPERS`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_X86_INIT_HELPERS' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii427-zero-trip-routing.md` (§2/§3: INNER_INIT_WORD_ADD/RBX etc. derived from the zero-trip initialisation residual); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Zero-trip routing helpers derived from the residual (XCII.427); pre-lock unknown exposure.

### `emit.rs::MADD_ZERO_TRIP_CLOSE_TEMPLATE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_ZERO_TRIP_CLOSE_TEMPLATE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii245-zero-trip.md` (§1/§2: verified probe proofs MADD_ACC_FOLD/ZT_FOLD/NSUM_APPEND_I and the goal-1 close template); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Zero-trip probe/residual close (XCII.245); pre-lock unknown exposure.

### `emit.rs::MADD_ZERO_TRIP_HELPERS`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_ZERO_TRIP_HELPERS' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii245-zero-trip.md` (§1/§2: verified probe proofs MADD_ACC_FOLD/ZT_FOLD/NSUM_APPEND_I and the goal-1 close template); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Zero-trip probe/residual close (XCII.245); pre-lock unknown exposure.

### `emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii428-store-frame.md` (§2/§3: general STORE_FRAME_CONSERVATION lemma and register-only store-frame instantiation derived from decoded operations); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Register-only store-frame close derived from the decoded operations (XCII.428); pre-lock unknown exposure.

### `emit.rs::MEASURE_PREAMBLE_INSTRUMENTED`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MEASURE_PREAMBLE_INSTRUMENTED' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xxx-state-propagation-feasibility.md` (portable measurement hooks discussion; instrumentation preamble, not proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Measurement-hook OCaml preamble; pre-lock with no withholding record.

### `emit.rs::MEASURE_PREAMBLE_PORTABLE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MEASURE_PREAMBLE_PORTABLE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xxx-state-propagation-feasibility.md` (portable measurement hooks discussion; instrumentation preamble, not proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Measurement-hook OCaml preamble; pre-lock with no withholding record.

### `emit.rs::MODMUL_P256K1_MUL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MODMUL_P256K1_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii16-compositional-modp.md` (§4 lines 179-204: the arithmetic tail is ported from the upstream staged proof; lines 347-348 state the port); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Ported upstream staged MOD p close (XCII.16); recogniser-gated port.

### `emit.rs::MODMUL_P256K1_SQR_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MODMUL_P256K1_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii16-compositional-modp.md` (§4 lines 179-204: the arithmetic tail is ported from the upstream staged proof; lines 347-348 state the port); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Ported upstream staged MOD p close (XCII.16); recogniser-gated port.

### `emit.rs::MODMUL_P521_MUL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MODMUL_P521_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii16-compositional-modp.md` (§4 lines 179-204: the arithmetic tail is ported from the upstream staged proof; lines 347-348 state the port); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Ported upstream staged MOD p close (XCII.16); recogniser-gated port.

### `emit.rs::MODMUL_P521_SQR_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MODMUL_P521_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii16-compositional-modp.md` (§4 lines 179-204: the arithmetic tail is ported from the upstream staged proof; lines 347-348 state the port); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Ported upstream staged MOD p close (XCII.16); recogniser-gated port.

### `emit.rs::MONT_AMONTMUL_P256_ALT_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_AMONTMUL_P256_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii18-montgomery-nonalt.md` (§intro lines 19-27 and §3 lines 174-196: full port of the upstream almost-Montgomery script; regions/route structural); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM almost-Montgomery staged close, full port of the upstream script (XCII.18).

### `emit.rs::MONT_AMONTMUL_P384_ALT_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_AMONTMUL_P384_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii18-montgomery-nonalt.md` (§intro lines 19-27 and §3 lines 174-196: full port of the upstream almost-Montgomery script; regions/route structural); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM almost-Montgomery staged close, full port of the upstream script (XCII.18).

### `emit.rs::MONT_AMONTSQR_P256_ALT_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_AMONTSQR_P256_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: inherited: XCII.712 records no new human proof file opened or read; the templates are ported closes reusing the consulted-proof-derived p384 mmlemma/swlemma convention
- proof-local helpers: none
- evidence: `research/receipts/xcii712-amontsqr-production-generalisation.md` (§1 line 104: four ported closes added; §7 lines 474-480: no new human proof text was read or copied, reusing the mmlemma/swlemma convention); `research/receipts/xcii747-answer-self-containment-audit.md` (line 66: XCII.712 reuses the consulted-proof p384 mmlemma/swlemma convention without new human-proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: XCII.712 almost-Montgomery square close; post-lock port reusing the consulted-proof-derived template family/convention. Exposure is inherited; not an independence claim.

### `emit.rs::MONT_AMONTSQR_P384_ALT_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_AMONTSQR_P384_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: inherited: XCII.712 records no new human proof file opened or read; the templates are ported closes reusing the consulted-proof-derived p384 mmlemma/swlemma convention
- proof-local helpers: none
- evidence: `research/receipts/xcii712-amontsqr-production-generalisation.md` (§1 line 104: four ported closes added; §7 lines 474-480: no new human proof text was read or copied, reusing the mmlemma/swlemma convention); `research/receipts/xcii747-answer-self-containment-audit.md` (line 66: XCII.712 reuses the consulted-proof p384 mmlemma/swlemma convention without new human-proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: XCII.712 almost-Montgomery square close; post-lock port reusing the consulted-proof-derived template family/convention. Exposure is inherited; not an independence claim.

### `emit.rs::MONT_P256_MUL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P256_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_P256_SQR_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P256_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_P384_MUL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P384_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_P384_SQR_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P384_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_P521_MUL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P521_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_P521_SQR_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P521_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_X86_AMONTMUL_P256_ALT_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_AMONTMUL_P256_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_AMONTMUL_P384_ALT_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_AMONTMUL_P384_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_AMONTSQR_P256_ALT_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_AMONTSQR_P256_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: inherited: XCII.712 records no new human proof file opened or read; the templates are ported closes reusing the consulted-proof-derived p384 mmlemma/swlemma convention
- proof-local helpers: none
- evidence: `research/receipts/xcii712-amontsqr-production-generalisation.md` (§1 line 104: four ported closes added; §7 lines 474-480: no new human proof text was read or copied, reusing the mmlemma/swlemma convention); `research/receipts/xcii747-answer-self-containment-audit.md` (line 66: XCII.712 reuses the consulted-proof p384 mmlemma/swlemma convention without new human-proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: XCII.712 almost-Montgomery square close; post-lock port reusing the consulted-proof-derived template family/convention. Exposure is inherited; not an independence claim.

### `emit.rs::MONT_X86_AMONTSQR_P384_ALT_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_AMONTSQR_P384_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: inherited: XCII.712 records no new human proof file opened or read; the templates are ported closes reusing the consulted-proof-derived p384 mmlemma/swlemma convention
- proof-local helpers: none
- evidence: `research/receipts/xcii712-amontsqr-production-generalisation.md` (§1 line 104: four ported closes added; §7 lines 474-480: no new human proof text was read or copied, reusing the mmlemma/swlemma convention); `research/receipts/xcii747-answer-self-containment-audit.md` (line 66: XCII.712 reuses the consulted-proof p384 mmlemma/swlemma convention without new human-proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: XCII.712 almost-Montgomery square close; post-lock port reusing the consulted-proof-derived template family/convention. Exposure is inherited; not an independence claim.

### `emit.rs::MONT_X86_MULX_P256_MONTMUL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P256_MONTMUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_MULX_P256_MONTSQR_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P256_MONTSQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_MULX_P384_MONTMUL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P384_MONTMUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_MULX_P384_MONTSQR_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P384_MONTSQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_MULX_P521_MONTMUL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P521_MONTMUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_MULX_P521_MONTSQR_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P521_MONTSQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_P256_MUL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P256_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MONT_X86_P256_SQR_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P256_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MONT_X86_P384_MUL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P384_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MONT_X86_P384_SQR_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P384_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MONT_X86_P521_MUL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P521_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MONT_X86_P521_SQR_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P521_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MULADD_FOLD_N_HELPER`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MULADD_FOLD_N_HELPER' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-local-source` (legacy `unknown`); human_proof_consulted: no: copied verbatim from the local kernel-checked tools/muladd_check.ml
- proof-local helpers: none
- evidence: `research/receipts/xcii318-muladd-partial.md` (lines 109-112: MULADD_FOLD_N and its proof are copied verbatim from tools/muladd_check.ml into a HOL comment); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Copied from the local kernel-checked lemma script (XCII.317/318), not a human proof; pre-decision-0002 so no withholding record.

### `emit.rs::NEG_CF_REWRITE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const NEG_CF_REWRITE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/slice-b-rust-emitters.md` (Rust emitter port of the Python proof-production chain (27/27 byte-identical); no human proof consultation recorded for this fragment); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Pre-lock tactic fragment introduced in the Rust emitter port (d19388d1); no committed receipt decides human-proof exposure.

### `emit.rs::PHASE_PREFIX`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PHASE_PREFIX' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/ix65-same-obligation-and-phases.md` (IX.65 measurement phase markers; instrumentation text, no proof lemma content); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Measurement-mode csat_mark instrumentation; pre-lock with no withholding record.

### `emit.rs::TAIL#break_accumulator_chain`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn break_accumulator_chain' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii236-strict-controls.md` (negative-control tail strings for the strict tests; no proof lemma content); `research/receipts/xcii245-zero-trip.md` (break_zero_trip_close negative control); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Local negative-control literal used by strict/break controls; pre-lock unknown exposure.

### `emit.rs::TAIL#break_p3_chain`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn break_p3_chain' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii236-strict-controls.md` (negative-control tail strings for the strict tests; no proof lemma content); `research/receipts/xcii245-zero-trip.md` (break_zero_trip_close negative control); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Local negative-control literal used by strict/break controls; pre-lock unknown exposure.

### `emit.rs::TAIL#break_zero_trip_close`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn break_zero_trip_close' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii236-strict-controls.md` (negative-control tail strings for the strict tests; no proof lemma content); `research/receipts/xcii245-zero-trip.md` (break_zero_trip_close negative control); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Local negative-control literal used by strict/break controls; pre-lock unknown exposure.

### `emit.rs::TEKMERION_ARM_SIMULATION`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TEKMERION_ARM_SIMULATION' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `src/tools/emit.rs` (TEKMERION_ARM_TACTIC doc comment: copy of arm/proofs/arm.ml:ARM_STEP_TAC with two substitutions); `research/receipts/ix103-supersede-state-update.md` (lines 15-19: TEKMERION_ARM_STEP_TAC mirrors the framework's ARM_STEP_TAC; TEKMERION_ARM_ACCSTEPS_TAC mirrors ARM_ACCSTEPS_TAC); `research/receipts/xxx-state-propagation-feasibility.md` (framework-derived state propagation feasibility record); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Tekmerion-owned ARM simulation tactic copied/mirrored from the upstream framework proof file arm/proofs/arm.ml (IX.103).

### `emit.rs::TEKMERION_ARM_TACTIC`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TEKMERION_ARM_TACTIC' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `src/tools/emit.rs` (TEKMERION_ARM_TACTIC doc comment: copy of arm/proofs/arm.ml:ARM_STEP_TAC with two substitutions); `research/receipts/ix103-supersede-state-update.md` (lines 15-19: TEKMERION_ARM_STEP_TAC mirrors the framework's ARM_STEP_TAC; TEKMERION_ARM_ACCSTEPS_TAC mirrors ARM_ACCSTEPS_TAC); `research/receipts/xxx-state-propagation-feasibility.md` (framework-derived state propagation feasibility record); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Tekmerion-owned ARM simulation tactic copied/mirrored from the upstream framework proof file arm/proofs/arm.ml (IX.103).

### `emit.rs::WORD_BYTE_REVERSE_ARM_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const WORD_BYTE_REVERSE_ARM_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii35-word-functional.md` (§3.3 and §6 lines 243-272: the byte-reverse closes share at most a simulation line with upstream; structural classification, no human-proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Structural word-byte-reverse close (XCII.35); pre-lock, no committed statement that the human proof was not read, so exposure remains unknown.

### `emit.rs::WORD_BYTE_REVERSE_X86_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const WORD_BYTE_REVERSE_X86_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii35-word-functional.md` (§3.3 and §6 lines 243-272: the byte-reverse closes share at most a simulation line with upstream; structural classification, no human-proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Structural word-byte-reverse close (XCII.35); pre-lock, no committed statement that the human proof was not read, so exposure remains unknown.

### `emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_EXIT_CONSERVATION_CLOSE_TEMPLATE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::X86_PADOWN_BRANCH_HELPERS`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_PADOWN_BRANCH_HELPERS' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii364-x86-madd.md` (T11.63.5 generic x86 branch-resolution obligation (INNER_JBE_WORD/TAKEN_*)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Generic x86 branch-resolution helpers (XCII.364); pre-lock unknown exposure.

### `emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn mont_shift_cancel_close' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii667-x86-demont-p384.md` (§3 the decoded shift-cancel close added in de86d5fb; §2 records the read-only human-proof inspection); `research/receipts/xcii747-answer-self-containment-audit.md` (provenance trace of the p384 close templates)
- notes: Dynamic close for the decoded shift-cancel route; selected when plan.shift_cancel is Some.

### `emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn mont_shift_cancel_lemmas' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii667-x86-demont-p384.md` (§2 lines 126-142: both p384 human proof files were read read-only during the decoded shift-cancel construction; the identities match swlemma/trivsublemma/mmlemma); `research/receipts/xcii747-answer-self-containment-audit.md` (provenance trace; shift-cancel generator added in de86d5fb (T11.108.1)); `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` (§2 records the dynamic generator as the shift-cancel source for the deamont rows); `research/decisions/0002-constructor-development-without-human-proofs.md` (XCII.667 is the last consulted case; consulted construction is development-exposed)
- notes: Dynamic template (format! in mont_shift_cancel_lemmas); emits local swlemma/trivsublemma/mmlemma/mmlemma_comm definitions. Origin is the consulted XCII.667 shift-cancel work.

### `emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'REWRITE_RULE[trivsublemma]' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: trivsublemma
- evidence: `research/receipts/xcii667-x86-demont-p384.md` (§3 shift-cancel simulation branch added in de86d5fb; §2 records the read-only human-proof inspection); `research/receipts/xcii747-answer-self-containment-audit.md` (provenance trace of swlemma/mmlemma in the p384 templates and the XCII.667 generator)
- notes: Dynamic shift-cancel branch inside mont_reduction_simulation; emitted only when plan.shift_cancel is Some.

### `emit.rs::dynamic::MONT_UNGUARDED_CLOSE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn mont_reduction_close_unguarded' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `post-lock-no-human-proof-recorded` (legacy `candidate-clean`); human_proof_consulted: no
- proof-local helpers: none
- evidence: `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` (§1/§10: no human proof file was opened or read during the XCII.681 unguarded construction (decision 0002)); `research/receipts/xcii700-mont-unguarded-primitives.md` (T11.112.2 extracted the unguarded closes into typed primitives; no human proof was read); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule after XCII.667)
- notes: Dynamic dispatch/close function; delegates to the typed primitives in src/tools/arith_derive/mont_unguarded_primitives.rs. Post-lock with no human-proof consultation recorded; not an independence claim.

### `src/tools/inline_answer.rs::TACTIC_ADD_P384`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TACTIC_ADD_P384' -- src/tools/inline_answer.rs` in src/tools/inline_answer.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/slice-b-rust-emitters.md` (Slice D Rust port of the research Python files; no human proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Inline-answer phrase tactics ported in Slice D; not emitted by the current accepted route templates (scanned related source).

### `src/tools/inline_answer.rs::TACTIC_ADD_REF`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TACTIC_ADD_REF' -- src/tools/inline_answer.rs` in src/tools/inline_answer.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/slice-b-rust-emitters.md` (Slice D Rust port of the research Python files; no human proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Inline-answer phrase tactics ported in Slice D; not emitted by the current accepted route templates (scanned related source).

### `src/tools/inline_answer.rs::TACTIC_NEG`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TACTIC_NEG' -- src/tools/inline_answer.rs` in src/tools/inline_answer.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/slice-b-rust-emitters.md` (Slice D Rust port of the research Python files; no human proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Inline-answer phrase tactics ported in Slice D; not emitted by the current accepted route templates (scanned related source).

### `src/tools/inline_answer.rs::TACTIC_SUB`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TACTIC_SUB' -- src/tools/inline_answer.rs` in src/tools/inline_answer.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/slice-b-rust-emitters.md` (Slice D Rust port of the research Python files; no human proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Inline-answer phrase tactics ported in Slice D; not emitted by the current accepted route templates (scanned related source).

### `src/tools/mod_loop_templates.rs::ARM_MODADD`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const ARM_MODADD' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::ARM_MODDOUBLE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const ARM_MODDOUBLE' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::ARM_MODOPTNEG`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const ARM_MODOPTNEG' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::ARM_MODSUB`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const ARM_MODSUB' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::X86_MODADD`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_MODADD' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::X86_MODDOUBLE`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_MODDOUBLE' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::X86_MODOPTNEG`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_MODOPTNEG' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::X86_MODSUB`

- introducing commit: `ac69f3b74d38434779f6456512ce3800d6a250e8` (2000-01-01): fixture base
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_MODSUB' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

