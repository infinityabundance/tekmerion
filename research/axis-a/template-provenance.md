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
- row origin resolution: `classified-from-construction-receipt`=171, `matched-template`=113, `unresolved`=8
- exposure classes: `consulted-proof-derived`=44, `post-lock-no-human-proof-recorded`=3, `pre-lock-local-source`=3, `pre-lock-unknown`=31
- legacy exposure classes: `candidate-clean`=3, `development-exposed`=44, `unknown`=34
- template rows with proof-local helper names: 21

## Complete template table

| id | file | lines | bytes | introducing commit | date | exposure | legacy | proof-local helpers |
|---|---|---|---:|---|---|---|---|---|
| `src/tools/arith_derive/exit_frame.rs::PRODUCT_BRIDGE_LEMMA` | `src/tools/arith_derive/exit_frame.rs` | 362-374 | 476 | `d788c13bf4075d87021ec2164811fd425650a297` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC` | `src/tools/arith_derive/mont_unguarded_primitives.rs` | 1353-1413 | 1861 | `9241fb96483aff99da95ffb7f768991c7efb1937` | 2026-12-16 | `post-lock-no-human-proof-recorded` | `candidate-clean` | none |
| `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_CONDITIONAL_TACTIC` | `src/tools/arith_derive/mont_unguarded_primitives.rs` | 1417-1444 | 859 | `9241fb96483aff99da95ffb7f768991c7efb1937` | 2026-12-16 | `post-lock-no-human-proof-recorded` | `candidate-clean` | none |
| `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC` | `src/tools/arith_derive/pass_close.rs` | 476-476 | 66 | `a34713e0d7f1f7b95d6b4c250b50dc5f1274707e` | 2026-12-10 | `pre-lock-local-source` | `unknown` | none |
| `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC_DIAGNOSTIC` | `src/tools/arith_derive/pass_close.rs` | 487-490 | 219 | `03af7ff0bd6eedaf172a659692795a6358a86758` | 2026-12-11 | `pre-lock-local-source` | `unknown` | none |
| `src/tools/arith_derive/pass_conservation.rs::PASS_TRANSPORT_LEMMA` | `src/tools/arith_derive/pass_conservation.rs` | 294-314 | 921 | `03d6fcab5cbb3ce8adefe2c4fe8a14c5fcc24f67` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/arith_derive/pass_conservation.rs::PASS_STEP_LEMMA` | `src/tools/arith_derive/pass_conservation.rs` | 319-337 | 843 | `03d6fcab5cbb3ce8adefe2c4fe8a14c5fcc24f67` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS` | `src/tools/emit.rs` | 4791-4835 | 2074 | `de86d5fba48f1a280dd3979985e15b114fef319c` | 2026-12-16 | `consulted-proof-derived` | `development-exposed` | mmlemma,mmlemma_comm,swlemma,trivsublemma |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION` | `src/tools/emit.rs` | 4842-4879 | 1777 | `de86d5fba48f1a280dd3979985e15b114fef319c` | 2026-12-16 | `consulted-proof-derived` | `development-exposed` | mmlemma,mmlemma_comm,swlemma,trivsublemma |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE` | `src/tools/emit.rs` | 4976-4990 | 632 | `de86d5fba48f1a280dd3979985e15b114fef319c` | 2026-12-16 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::dynamic::MONT_UNGUARDED_CLOSE` | `src/tools/emit.rs` | 5001-5026 | 1112 | `9241fb96483aff99da95ffb7f768991c7efb1937` | 2026-12-16 | `post-lock-no-human-proof-recorded` | `candidate-clean` | none |
| `emit.rs::NEG_CF_REWRITE` | `src/tools/emit.rs` | 5897-5897 | 61 | `d19388d196b580c6da33badd54080a214fb9b545` | 2026-11-24 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::PHASE_PREFIX` | `src/tools/emit.rs` | 5984-5984 | 65 | `17544cbddd56d71d814e4174df54b9b2987f601b` | 2026-11-24 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::INIT_MARK` | `src/tools/emit.rs` | 5986-5986 | 35 | `17544cbddd56d71d814e4174df54b9b2987f601b` | 2026-11-24 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::TEKMERION_ARM_SIMULATION` | `src/tools/emit.rs` | 6334-6334 | 26 | `7546ac20cfeb798f8f9d1fde17b80180ce8b0b87` | 2026-11-28 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MEASURE_PREAMBLE_PORTABLE` | `src/tools/emit.rs` | 6351-6352 | 95 | `afec547c59b3d909fd8c122866c62d68a52ecd4a` | 2026-11-29 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MEASURE_PREAMBLE_INSTRUMENTED` | `src/tools/emit.rs` | 6356-6357 | 96 | `afec547c59b3d909fd8c122866c62d68a52ecd4a` | 2026-11-29 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::TEKMERION_ARM_TACTIC` | `src/tools/emit.rs` | 6391-7113 | 31982 | `7546ac20cfeb798f8f9d1fde17b80180ce8b0b87` | 2026-11-28 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::WORD_BYTE_REVERSE_ARM_CLOSE` | `src/tools/emit.rs` | 8221-8226 | 353 | `fa75ab10d3ec10b4f7992b2124b37a46f5f1053f` | 2026-12-03 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::WORD_BYTE_REVERSE_X86_CLOSE` | `src/tools/emit.rs` | 8229-8233 | 273 | `fa75ab10d3ec10b4f7992b2124b37a46f5f1053f` | 2026-12-03 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MULADD_FOLD_N_HELPER` | `src/tools/emit.rs` | 17809-17821 | 565 | `6b8aa7caff0b408311e32992d81a74ba0c708bae` | 2026-12-07 | `pre-lock-local-source` | `unknown` | none |
| `emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE` | `src/tools/emit.rs` | 18588-18667 | 12858 | `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::TAIL#break_p3_chain` | `src/tools/emit.rs` | 19372-19372 | 17 | `7944435f1147bc644fd5701878bc73a446a78086` | 2026-12-06 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::TAIL#break_accumulator_chain` | `src/tools/emit.rs` | 19652-19652 | 38 | `1fc86929da1e3cea4e2834a1a752bd63dfa56846` | 2026-12-06 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MADD_PROLOGUE_BRANCH_HELPERS` | `src/tools/emit.rs` | 19734-19758 | 1441 | `8864a7f53a5bb41c746a7789e26a5185f70bd5a5` | 2026-12-06 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MADD_ACC_CLOSE_HELPERS` | `src/tools/emit.rs` | 19769-19800 | 1569 | `fdb8e31c301807348079e8cf7f5d7ff6e5e3c023` | 2026-12-06 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MADD_ZERO_TRIP_HELPERS` | `src/tools/emit.rs` | 19811-19857 | 2502 | `4787af9004c5c1d6d3251fb27b5432d63d9fab8f` | 2026-12-07 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MADD_ZERO_TRIP_CLOSE_TEMPLATE` | `src/tools/emit.rs` | 19870-19911 | 13908 | `4787af9004c5c1d6d3251fb27b5432d63d9fab8f` | 2026-12-07 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE` | `src/tools/emit.rs` | 19935-20096 | 11620 | `aca7b89a25fdf6abe877331e58a9dc181af68f7c` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_BITVAL_CONG_LEMMA` | `src/tools/emit.rs` | 20122-20126 | 201 | `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_STORE_CARRY_LEMMA` | `src/tools/emit.rs` | 20129-20144 | 978 | `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_SHIFT_CARRY_LEMMA` | `src/tools/emit.rs` | 20147-20164 | 1086 | `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_SHIFT_NO_TOP_LEMMA` | `src/tools/emit.rs` | 20167-20182 | 864 | `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_TOP_BOUND_LEMMA` | `src/tools/emit.rs` | 20185-20203 | 1072 | `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::EXIT_SUM_BOUND_LEMMA` | `src/tools/emit.rs` | 20206-20237 | 1724 | `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::TAIL#break_zero_trip_close` | `src/tools/emit.rs` | 20492-20492 | 17 | `4787af9004c5c1d6d3251fb27b5432d63d9fab8f` | 2026-12-07 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::MADD_X86_INIT_HELPERS` | `src/tools/emit.rs` | 20754-20843 | 4948 | `07e92f2db5f38436c9ce14732d26dd5413d7dd7f` | 2026-12-10 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::X86_PADOWN_BRANCH_HELPERS` | `src/tools/emit.rs` | 20846-20909 | 3508 | `60141a79cc022dbec65d60c06323b9c93b0a57b8` | 2026-12-09 | `pre-lock-unknown` | `unknown` | none |
| `emit.rs::KARATSUBA_MUL_6_12_CLOSE` | `src/tools/emit.rs` | 31077-31275 | 8340 | `03242f27f090ec57d9a74f0da54ff3ca97692592` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | ADK_36_TAC |
| `emit.rs::MODMUL_P256K1_MUL_CLOSE` | `src/tools/emit.rs` | 31679-31774 | 4794 | `8ad18b5bce54f7f568b97dd925bc919caf3f7386` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | p256k1redlemma |
| `emit.rs::MODMUL_P256K1_SQR_CLOSE` | `src/tools/emit.rs` | 31782-31876 | 4761 | `8ad18b5bce54f7f568b97dd925bc919caf3f7386` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | p256k1redlemma |
| `emit.rs::MODMUL_P521_MUL_CLOSE` | `src/tools/emit.rs` | 31884-32044 | 7318 | `8ad18b5bce54f7f568b97dd925bc919caf3f7386` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MODMUL_P521_SQR_CLOSE` | `src/tools/emit.rs` | 32052-32235 | 8311 | `8ad18b5bce54f7f568b97dd925bc919caf3f7386` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_P256_MUL_CLOSE` | `src/tools/emit.rs` | 32252-32332 | 3759 | `8c05be4fff0e012021e4432d9111e61ca76086d4` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_P256_SQR_CLOSE` | `src/tools/emit.rs` | 32335-32412 | 3666 | `8c05be4fff0e012021e4432d9111e61ca76086d4` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_P384_MUL_CLOSE` | `src/tools/emit.rs` | 32415-32517 | 4889 | `8c05be4fff0e012021e4432d9111e61ca76086d4` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | mmlemma |
| `emit.rs::MONT_P384_SQR_CLOSE` | `src/tools/emit.rs` | 32520-32621 | 4796 | `8c05be4fff0e012021e4432d9111e61ca76086d4` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | mmlemma |
| `emit.rs::MONT_P521_MUL_CLOSE` | `src/tools/emit.rs` | 32624-32848 | 9972 | `8c05be4fff0e012021e4432d9111e61ca76086d4` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | BIGNUM_FROM_MEMORY_LT_P521 |
| `emit.rs::MONT_P521_SQR_CLOSE` | `src/tools/emit.rs` | 32851-33082 | 10275 | `8c05be4fff0e012021e4432d9111e61ca76086d4` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | BIGNUM_FROM_MEMORY_LT_P521 |
| `emit.rs::MONT_AMONTMUL_P256_ALT_CLOSE` | `src/tools/emit.rs` | 33089-33169 | 3827 | `3e1b113858c8a7514a06a68bb9fb07dd25403175` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_AMONTMUL_P384_ALT_CLOSE` | `src/tools/emit.rs` | 33174-33277 | 4959 | `3e1b113858c8a7514a06a68bb9fb07dd25403175` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | mmlemma |
| `emit.rs::MONT_AMONTSQR_P256_ALT_CLOSE` | `src/tools/emit.rs` | 33280-33357 | 3737 | `3827a048faa864635e49ad2ab1612ce8257bef85` | 2026-12-17 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_AMONTSQR_P384_ALT_CLOSE` | `src/tools/emit.rs` | 33361-33462 | 4866 | `3827a048faa864635e49ad2ab1612ce8257bef85` | 2026-12-17 | `consulted-proof-derived` | `development-exposed` | mmlemma |
| `emit.rs::MONT_X86_P256_MUL_CLOSE` | `src/tools/emit.rs` | 33483-33563 | 3703 | `c91ba8fb8911bd953bd6333cc1927d1f4157235a` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_P256_SQR_CLOSE` | `src/tools/emit.rs` | 33566-33646 | 3731 | `c91ba8fb8911bd953bd6333cc1927d1f4157235a` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_P384_MUL_CLOSE` | `src/tools/emit.rs` | 33649-33778 | 6016 | `c91ba8fb8911bd953bd6333cc1927d1f4157235a` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | mmlemma,swlemma |
| `emit.rs::MONT_X86_P384_SQR_CLOSE` | `src/tools/emit.rs` | 33781-33901 | 5639 | `c91ba8fb8911bd953bd6333cc1927d1f4157235a` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | mmlemma,swlemma |
| `emit.rs::MONT_X86_P521_MUL_CLOSE` | `src/tools/emit.rs` | 33904-34176 | 12290 | `c91ba8fb8911bd953bd6333cc1927d1f4157235a` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | BIGNUM_FROM_MEMORY_LT_P521 |
| `emit.rs::MONT_X86_P521_SQR_CLOSE` | `src/tools/emit.rs` | 34179-34444 | 12092 | `c91ba8fb8911bd953bd6333cc1927d1f4157235a` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | BIGNUM_FROM_MEMORY_LT_P521 |
| `emit.rs::MONT_X86_AMONTMUL_P256_ALT_CLOSE` | `src/tools/emit.rs` | 34449-34529 | 3747 | `c34b235ad144b83d84768ae5a91f72f38e0e4f52` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_AMONTMUL_P384_ALT_CLOSE` | `src/tools/emit.rs` | 34535-34664 | 6070 | `c34b235ad144b83d84768ae5a91f72f38e0e4f52` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | mmlemma,swlemma |
| `emit.rs::MONT_X86_AMONTSQR_P256_ALT_CLOSE` | `src/tools/emit.rs` | 34667-34747 | 3777 | `3827a048faa864635e49ad2ab1612ce8257bef85` | 2026-12-17 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_AMONTSQR_P384_ALT_CLOSE` | `src/tools/emit.rs` | 34751-34871 | 5685 | `3827a048faa864635e49ad2ab1612ce8257bef85` | 2026-12-17 | `consulted-proof-derived` | `development-exposed` | mmlemma,swlemma |
| `emit.rs::MONT_X86_MULX_P256_MONTMUL_CLOSE` | `src/tools/emit.rs` | 34877-34952 | 3543 | `c34b235ad144b83d84768ae5a91f72f38e0e4f52` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_MULX_P256_MONTSQR_CLOSE` | `src/tools/emit.rs` | 34958-35030 | 3445 | `c34b235ad144b83d84768ae5a91f72f38e0e4f52` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | none |
| `emit.rs::MONT_X86_MULX_P384_MONTMUL_CLOSE` | `src/tools/emit.rs` | 35036-35173 | 6266 | `c34b235ad144b83d84768ae5a91f72f38e0e4f52` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | mmlemma,swlemma |
| `emit.rs::MONT_X86_MULX_P384_MONTSQR_CLOSE` | `src/tools/emit.rs` | 35179-35306 | 5820 | `c34b235ad144b83d84768ae5a91f72f38e0e4f52` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | mmlemma,swlemma |
| `emit.rs::MONT_X86_MULX_P521_MONTMUL_CLOSE` | `src/tools/emit.rs` | 35312-35571 | 12213 | `c34b235ad144b83d84768ae5a91f72f38e0e4f52` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | BIGNUM_FROM_MEMORY_LT_P521 |
| `emit.rs::MONT_X86_MULX_P521_MONTSQR_CLOSE` | `src/tools/emit.rs` | 35577-35866 | 13351 | `c34b235ad144b83d84768ae5a91f72f38e0e4f52` | 2026-12-02 | `consulted-proof-derived` | `development-exposed` | BIGNUM_FROM_MEMORY_LT_P521 |
| `src/tools/inline_answer.rs::TACTIC_ADD_REF` | `src/tools/inline_answer.rs` | 48-60 | 846 | `f9a2e6525e51614f034e9ccccbe50492a8c9b1c9` | 2026-11-24 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/inline_answer.rs::TACTIC_SUB` | `src/tools/inline_answer.rs` | 63-84 | 1322 | `f9a2e6525e51614f034e9ccccbe50492a8c9b1c9` | 2026-11-24 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/inline_answer.rs::TACTIC_NEG` | `src/tools/inline_answer.rs` | 87-97 | 678 | `f9a2e6525e51614f034e9ccccbe50492a8c9b1c9` | 2026-11-24 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/inline_answer.rs::TACTIC_ADD_P384` | `src/tools/inline_answer.rs` | 100-121 | 1218 | `f9a2e6525e51614f034e9ccccbe50492a8c9b1c9` | 2026-11-24 | `pre-lock-unknown` | `unknown` | none |
| `src/tools/mod_loop_templates.rs::ARM_MODADD` | `src/tools/mod_loop_templates.rs` | 10-249 | 11956 | `d50857f34d10b53c2da52dc944fed8164b4ba485` | 2026-12-04 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::ARM_MODSUB` | `src/tools/mod_loop_templates.rs` | 252-443 | 9496 | `d50857f34d10b53c2da52dc944fed8164b4ba485` | 2026-12-04 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::ARM_MODDOUBLE` | `src/tools/mod_loop_templates.rs` | 446-714 | 13627 | `d50857f34d10b53c2da52dc944fed8164b4ba485` | 2026-12-04 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::ARM_MODOPTNEG` | `src/tools/mod_loop_templates.rs` | 717-843 | 6084 | `d50857f34d10b53c2da52dc944fed8164b4ba485` | 2026-12-04 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::X86_MODADD` | `src/tools/mod_loop_templates.rs` | 846-1090 | 12242 | `d50857f34d10b53c2da52dc944fed8164b4ba485` | 2026-12-04 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::X86_MODSUB` | `src/tools/mod_loop_templates.rs` | 1093-1288 | 9640 | `d50857f34d10b53c2da52dc944fed8164b4ba485` | 2026-12-04 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::X86_MODDOUBLE` | `src/tools/mod_loop_templates.rs` | 1291-1570 | 14301 | `d50857f34d10b53c2da52dc944fed8164b4ba485` | 2026-12-04 | `consulted-proof-derived` | `development-exposed` | none |
| `src/tools/mod_loop_templates.rs::X86_MODOPTNEG` | `src/tools/mod_loop_templates.rs` | 1573-1709 | 6607 | `d50857f34d10b53c2da52dc944fed8164b4ba485` | 2026-12-04 | `consulted-proof-derived` | `development-exposed` | none |

## Related lemma/template source groups

| id | bytes | sha256 | introducing commit | date | exposure | legacy | tagging |
|---|---:|---|---|---|---|---|---|
| `src/tools/arith_derive/cmadd.rs` | 72743 | `1c6c4bf336a329ad01dfbc461d56065ee104ecd4f316e5df9561336efce107f0` | `32823469cf28bbc68a71316a4094b93609e25b90` | 2026-12-15 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |
| `src/tools/arith_derive/cmadd_primitives.rs` | 28876 | `8cc21ef5a9c440f4d419484478bd6fd581f35db09138a5768d79d9dc3ab3bbd0` | `ebf2cc3e89ba966c3c9005c1fef40b45fed2a3f5` | 2026-12-16 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |
| `src/tools/arith_derive/mont_unguarded_primitives.rs` | 117021 | `d48c9f2e8972981e38808cf1500f227940bb7e59583d3a236bba03bf8ddef757` | `77ea4d088dbeaec8c2e89ef0a254b542a4760ee9` | 2026-12-17 | `post-lock-no-human-proof-recorded` | `candidate-clean` | not-tagged-content-addressed |
| `src/tools/arith_derive/pass_close_primitives.rs` | 24932 | `753bd7ec21252e74fdc25771f59131759288041c99746c2cbd86ae3cb58d4c1c` | `39985de0b0c788e2decbdb52ae9b95558cb3f72a` | 2026-12-15 | `pre-lock-local-source` | `unknown` | not-tagged-content-addressed |
| `src/tools/arith_derive/structured_answer.rs` | 19595 | `0cbf8944287d0108e93fa071768830f11e6970d7c304e18368e58975a7648f09` | `ebf2cc3e89ba966c3c9005c1fef40b45fed2a3f5` | 2026-12-16 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |
| `tools/cmadd_library_check.ml` | 25548 | `c62331f5474270c33f814cc6db6d0174edb9de152ee84155490ef5df6787acd8` | `32823469cf28bbc68a71316a4094b93609e25b90` | 2026-12-15 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |
| `tools/cmadd_m1_library_check.ml` | 554 | `b42e34b899451a6e6d5fbbe1d208decc04a7ecd91558242b64713bee9657cc52` | `32823469cf28bbc68a71316a4094b93609e25b90` | 2026-12-15 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |
| `tools/cmadd_tactic_template.ml` | 249030 | `72bed238b36daeae5dd2ebd879bb304359904801c11e34e4e12104e750ad35ed` | `32823469cf28bbc68a71316a4094b93609e25b90` | 2026-12-15 | `pre-lock-unknown` | `unknown` | not-tagged-content-addressed |

## Template-to-accepted-row counts

| template | accepted rows | rows sample |
|---|---:|---|
| `src/tools/arith_derive/exit_frame.rs::PRODUCT_BRIDGE_LEMMA` | 0 | — |
| `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC` | 2 | x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT, x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT |
| `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_CONDITIONAL_TACTIC` | 1 | x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT |
| `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC_DIAGNOSTIC` | 0 | — |
| `src/tools/arith_derive/pass_conservation.rs::PASS_TRANSPORT_LEMMA` | 0 | — |
| `src/tools/arith_derive/pass_conservation.rs::PASS_STEP_LEMMA` | 0 | — |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS` | 4 | x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT, x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT, x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT, x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION` | 4 | x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT, x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT, x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT, x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT |
| `emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE` | 2 | x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT, x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT |
| `emit.rs::dynamic::MONT_UNGUARDED_CLOSE` | 3 | x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT, x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT, x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT |
| `emit.rs::NEG_CF_REWRITE` | 17 | x86.bignum_add_p384.BIGNUM_ADD_P384_CORRECT, x86.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT, x86.bignum_half_p256.BIGNUM_HALF_P256_CORRECT, x86.bignum_half_p384.BIGNUM_HALF_P384_CORRECT … |
| `emit.rs::PHASE_PREFIX` | 0 | — |
| `emit.rs::INIT_MARK` | 0 | — |
| `emit.rs::TEKMERION_ARM_SIMULATION` | 51 | arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT, arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT, arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT, arm.bignum_add_p384.BIGNUM_ADD_P384_CORRECT … |
| `emit.rs::MEASURE_PREAMBLE_PORTABLE` | 0 | — |
| `emit.rs::MEASURE_PREAMBLE_INSTRUMENTED` | 0 | — |
| `emit.rs::TEKMERION_ARM_TACTIC` | 51 | arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT, arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT, arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT, arm.bignum_add_p384.BIGNUM_ADD_P384_CORRECT … |
| `emit.rs::WORD_BYTE_REVERSE_ARM_CLOSE` | 1 | arm.word_bytereverse.WORD_BYTEREVERSE_CORRECT |
| `emit.rs::WORD_BYTE_REVERSE_X86_CLOSE` | 1 | x86.word_bytereverse.WORD_BYTEREVERSE_CORRECT |
| `emit.rs::MULADD_FOLD_N_HELPER` | 1 | x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT |
| `emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::TAIL#break_p3_chain` | 0 | — |
| `emit.rs::TAIL#break_accumulator_chain` | 0 | — |
| `emit.rs::MADD_PROLOGUE_BRANCH_HELPERS` | 2 | arm.bignum_madd.BIGNUM_MADD_CORRECT, x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::MADD_ACC_CLOSE_HELPERS` | 1 | arm.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::MADD_ZERO_TRIP_HELPERS` | 2 | arm.bignum_madd.BIGNUM_MADD_CORRECT, x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::MADD_ZERO_TRIP_CLOSE_TEMPLATE` | 1 | arm.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::EXIT_BITVAL_CONG_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::EXIT_STORE_CARRY_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::EXIT_SHIFT_CARRY_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::EXIT_SHIFT_NO_TOP_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::EXIT_TOP_BOUND_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::EXIT_SUM_BOUND_LEMMA` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::TAIL#break_zero_trip_close` | 0 | — |
| `emit.rs::MADD_X86_INIT_HELPERS` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::X86_PADOWN_BRANCH_HELPERS` | 1 | x86.bignum_madd.BIGNUM_MADD_CORRECT |
| `emit.rs::KARATSUBA_MUL_6_12_CLOSE` | 2 | arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT, arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT |
| `emit.rs::MODMUL_P256K1_MUL_CLOSE` | 1 | arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT |
| `emit.rs::MODMUL_P256K1_SQR_CLOSE` | 1 | arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT |
| `emit.rs::MODMUL_P521_MUL_CLOSE` | 1 | arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT |
| `emit.rs::MODMUL_P521_SQR_CLOSE` | 1 | arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT |
| `emit.rs::MONT_P256_MUL_CLOSE` | 1 | arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT |
| `emit.rs::MONT_P256_SQR_CLOSE` | 1 | arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT |
| `emit.rs::MONT_P384_MUL_CLOSE` | 1 | arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT |
| `emit.rs::MONT_P384_SQR_CLOSE` | 1 | arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT |
| `emit.rs::MONT_P521_MUL_CLOSE` | 1 | arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT |
| `emit.rs::MONT_P521_SQR_CLOSE` | 1 | arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT |
| `emit.rs::MONT_AMONTMUL_P256_ALT_CLOSE` | 1 | arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT |
| `emit.rs::MONT_AMONTMUL_P384_ALT_CLOSE` | 1 | arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT |
| `emit.rs::MONT_AMONTSQR_P256_ALT_CLOSE` | 1 | arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT |
| `emit.rs::MONT_AMONTSQR_P384_ALT_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_P256_MUL_CLOSE` | 1 | x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT |
| `emit.rs::MONT_X86_P256_SQR_CLOSE` | 1 | x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT |
| `emit.rs::MONT_X86_P384_MUL_CLOSE` | 1 | x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT |
| `emit.rs::MONT_X86_P384_SQR_CLOSE` | 1 | x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT |
| `emit.rs::MONT_X86_P521_MUL_CLOSE` | 1 | x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT |
| `emit.rs::MONT_X86_P521_SQR_CLOSE` | 1 | x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT |
| `emit.rs::MONT_X86_AMONTMUL_P256_ALT_CLOSE` | 1 | x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT |
| `emit.rs::MONT_X86_AMONTMUL_P384_ALT_CLOSE` | 1 | x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT |
| `emit.rs::MONT_X86_AMONTSQR_P256_ALT_CLOSE` | 1 | x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT |
| `emit.rs::MONT_X86_AMONTSQR_P384_ALT_CLOSE` | 0 | — |
| `emit.rs::MONT_X86_MULX_P256_MONTMUL_CLOSE` | 1 | x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT |
| `emit.rs::MONT_X86_MULX_P256_MONTSQR_CLOSE` | 1 | x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT |
| `emit.rs::MONT_X86_MULX_P384_MONTMUL_CLOSE` | 1 | x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT |
| `emit.rs::MONT_X86_MULX_P384_MONTSQR_CLOSE` | 1 | x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT |
| `emit.rs::MONT_X86_MULX_P521_MONTMUL_CLOSE` | 1 | x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT |
| `emit.rs::MONT_X86_MULX_P521_MONTSQR_CLOSE` | 1 | x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT |
| `src/tools/inline_answer.rs::TACTIC_ADD_REF` | 0 | — |
| `src/tools/inline_answer.rs::TACTIC_SUB` | 0 | — |
| `src/tools/inline_answer.rs::TACTIC_NEG` | 0 | — |
| `src/tools/inline_answer.rs::TACTIC_ADD_P384` | 0 | — |
| `src/tools/mod_loop_templates.rs::ARM_MODADD` | 1 | arm.bignum_modadd.BIGNUM_MODADD_CORRECT |
| `src/tools/mod_loop_templates.rs::ARM_MODSUB` | 1 | arm.bignum_modsub.BIGNUM_MODSUB_CORRECT |
| `src/tools/mod_loop_templates.rs::ARM_MODDOUBLE` | 1 | arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT |
| `src/tools/mod_loop_templates.rs::ARM_MODOPTNEG` | 1 | arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT |
| `src/tools/mod_loop_templates.rs::X86_MODADD` | 1 | x86.bignum_modadd.BIGNUM_MODADD_CORRECT |
| `src/tools/mod_loop_templates.rs::X86_MODSUB` | 1 | x86.bignum_modsub.BIGNUM_MODSUB_CORRECT |
| `src/tools/mod_loop_templates.rs::X86_MODDOUBLE` | 1 | x86.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT |
| `src/tools/mod_loop_templates.rs::X86_MODOPTNEG` | 1 | x86.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT |

## Provenance evidence and notes

### `src/tools/arith_derive/exit_frame.rs::PRODUCT_BRIDGE_LEMMA`

- introducing commit: `d788c13bf4075d87021ec2164811fd425650a297` (2026-12-10): T11.71.3b: arm the exit frame and bridge the product
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PRODUCT_BRIDGE_LEMMA' -- src/tools/arith_derive/exit_frame.rs` in src/tools/arith_derive/exit_frame.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii429-nested-conservation.md` (NESTED_PRODUCT_BRIDGE from the nested conservation work); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: General product-bridge lemma (T11.71.3b); pre-lock unknown exposure.

### `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC`

- introducing commit: `9241fb96483aff99da95ffb7f768991c7efb1937` (2026-12-16): T11.109.9 done: unguarded x86 montgomery-reduction construction for deamont
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S MONT_UNGUARDED_MASK_TACTIC -- src/tools/emit.rs src/tools/arith_derive/mont_unguarded_primitives.rs` in src/tools/arith_derive/mont_unguarded_primitives.rs
- origin exposure: `post-lock-no-human-proof-recorded` (legacy `candidate-clean`); human_proof_consulted: no
- proof-local helpers: none
- evidence: `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` (§10: no human proof file was opened or read during the XCII.681 unguarded construction); `research/receipts/xcii700-mont-unguarded-primitives.md` (T11.112.2 extracted the closes into typed primitives; no human proof read); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Post-lock unguarded close templates; XCII.681 introduced the text, XCII.700 moved it into typed primitives. No human proof consultation recorded; not an independence claim.

### `src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_CONDITIONAL_TACTIC`

- introducing commit: `9241fb96483aff99da95ffb7f768991c7efb1937` (2026-12-16): T11.109.9 done: unguarded x86 montgomery-reduction construction for deamont
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S MONT_UNGUARDED_MASK_TACTIC -- src/tools/emit.rs src/tools/arith_derive/mont_unguarded_primitives.rs` in src/tools/arith_derive/mont_unguarded_primitives.rs
- origin exposure: `post-lock-no-human-proof-recorded` (legacy `candidate-clean`); human_proof_consulted: no
- proof-local helpers: none
- evidence: `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` (§10: no human proof file was opened or read during the XCII.681 unguarded construction); `research/receipts/xcii700-mont-unguarded-primitives.md` (T11.112.2 extracted the closes into typed primitives; no human proof read); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Post-lock unguarded close templates; XCII.681 introduced the text, XCII.700 moved it into typed primitives. No human proof consultation recorded; not an independence claim.

### `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC`

- introducing commit: `a34713e0d7f1f7b95d6b4c250b50dc5f1274707e` (2026-12-10): T11.66.3b: emit the verified closing; the emitter-only x86 madd answer is admitted
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PASS_CLOSE_TACTIC' -- src/tools/arith_derive/pass_close.rs` in src/tools/arith_derive/pass_close.rs
- origin exposure: `pre-lock-local-source` (legacy `unknown`); human_proof_consulted: no: ported verbatim from the programme's own verified .bench/xcii437/closing_v6.ml; upstream proof read=no
- proof-local helpers: none
- evidence: `research/receipts/xcii437-pass-contribution.md` (§16: local closing_v6.ml verified closing); `research/receipts/xcii438-emitter-closing.md` (§3 lines 50-96: PASS_CLOSE_TACTIC embedded verbatim from closing_v6.ml; line 340 upstream proof was not read); `research/receipts/xcii442-hand-authored-texts.md` (PASS_CLOSE_TACTIC recorded as hand-authored closing template); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Local programme closing, not a human proof; pre-decision-0002 so no withholding record. PASS_CLOSE_TACTIC_DIAGNOSTIC is the same closing with diagnostic wrapping.

### `src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC_DIAGNOSTIC`

- introducing commit: `03af7ff0bd6eedaf172a659692795a6358a86758` (2026-12-11): T11.90: separate evidence dimensions and restore the accepted madd answer
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PASS_CLOSE_TACTIC_DIAGNOSTIC' -- src/tools/arith_derive/pass_close.rs` in src/tools/arith_derive/pass_close.rs
- origin exposure: `pre-lock-local-source` (legacy `unknown`); human_proof_consulted: no: ported verbatim from the programme's own verified .bench/xcii437/closing_v6.ml; upstream proof read=no
- proof-local helpers: none
- evidence: `research/receipts/xcii437-pass-contribution.md` (§16: local closing_v6.ml verified closing); `research/receipts/xcii438-emitter-closing.md` (§3 lines 50-96: PASS_CLOSE_TACTIC embedded verbatim from closing_v6.ml; line 340 upstream proof was not read); `research/receipts/xcii442-hand-authored-texts.md` (PASS_CLOSE_TACTIC recorded as hand-authored closing template); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Local programme closing, not a human proof; pre-decision-0002 so no withholding record. PASS_CLOSE_TACTIC_DIAGNOSTIC is the same closing with diagnostic wrapping.

### `src/tools/arith_derive/pass_conservation.rs::PASS_TRANSPORT_LEMMA`

- introducing commit: `03d6fcab5cbb3ce8adefe2c4fe8a14c5fcc24f67` (2026-12-10): T11.71.3: compose the non-zero pass contribution
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PASS_TRANSPORT_LEMMA' -- src/tools/arith_derive/pass_conservation.rs` in src/tools/arith_derive/pass_conservation.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii429-nested-conservation.md` (nested pass-transport/step lemmas (T11.71.3)); `research/receipts/xcii435-exit-carrier.md` (exit carrier consumes the nested pass transport); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Nested pass conservation lemmas (T11.71.3); pre-lock unknown exposure.

### `src/tools/arith_derive/pass_conservation.rs::PASS_STEP_LEMMA`

- introducing commit: `03d6fcab5cbb3ce8adefe2c4fe8a14c5fcc24f67` (2026-12-10): T11.71.3: compose the non-zero pass contribution
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PASS_STEP_LEMMA' -- src/tools/arith_derive/pass_conservation.rs` in src/tools/arith_derive/pass_conservation.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii429-nested-conservation.md` (nested pass-transport/step lemmas (T11.71.3)); `research/receipts/xcii435-exit-carrier.md` (exit carrier consumes the nested pass transport); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Nested pass conservation lemmas (T11.71.3); pre-lock unknown exposure.

### `emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS`

- introducing commit: `de86d5fba48f1a280dd3979985e15b114fef319c` (2026-12-16): T11.108.1 done: decoded shift-cancel construction for x86 demont_p384 and p384_alt
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn mont_shift_cancel_lemmas' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: mmlemma, mmlemma_comm, swlemma, trivsublemma
- evidence: `research/receipts/xcii667-x86-demont-p384.md` (§2 lines 126-142: both p384 human proof files were read read-only during the decoded shift-cancel construction; the identities match swlemma/trivsublemma/mmlemma); `research/receipts/xcii747-answer-self-containment-audit.md` (provenance trace; shift-cancel generator added in de86d5fb (T11.108.1)); `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` (§2 records the dynamic generator as the shift-cancel source for the deamont rows); `research/decisions/0002-constructor-development-without-human-proofs.md` (XCII.667 is the last consulted case; consulted construction is development-exposed)
- notes: Dynamic template (format! in mont_shift_cancel_lemmas); emits local swlemma/trivsublemma/mmlemma/mmlemma_comm definitions. Origin is the consulted XCII.667 shift-cancel work.

### `emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION`

- introducing commit: `de86d5fba48f1a280dd3979985e15b114fef319c` (2026-12-16): T11.108.1 done: decoded shift-cancel construction for x86 demont_p384 and p384_alt
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'REWRITE_RULE[trivsublemma]' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: mmlemma, mmlemma_comm, swlemma, trivsublemma
- evidence: `research/receipts/xcii667-x86-demont-p384.md` (§3 shift-cancel simulation branch added in de86d5fb; §2 records the read-only human-proof inspection); `research/receipts/xcii747-answer-self-containment-audit.md` (provenance trace of swlemma/mmlemma in the p384 templates and the XCII.667 generator)
- notes: Dynamic shift-cancel branch inside mont_reduction_simulation; emitted only when plan.shift_cancel is Some.

### `emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE`

- introducing commit: `de86d5fba48f1a280dd3979985e15b114fef319c` (2026-12-16): T11.108.1 done: decoded shift-cancel construction for x86 demont_p384 and p384_alt
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn mont_shift_cancel_close' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii667-x86-demont-p384.md` (§3 the decoded shift-cancel close added in de86d5fb; §2 records the read-only human-proof inspection); `research/receipts/xcii747-answer-self-containment-audit.md` (provenance trace of the p384 close templates)
- notes: Dynamic close for the decoded shift-cancel route; selected when plan.shift_cancel is Some.

### `emit.rs::dynamic::MONT_UNGUARDED_CLOSE`

- introducing commit: `9241fb96483aff99da95ffb7f768991c7efb1937` (2026-12-16): T11.109.9 done: unguarded x86 montgomery-reduction construction for deamont
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn mont_reduction_close_unguarded' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `post-lock-no-human-proof-recorded` (legacy `candidate-clean`); human_proof_consulted: no
- proof-local helpers: none
- evidence: `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` (§1/§10: no human proof file was opened or read during the XCII.681 unguarded construction (decision 0002)); `research/receipts/xcii700-mont-unguarded-primitives.md` (T11.112.2 extracted the unguarded closes into typed primitives; no human proof was read); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule after XCII.667)
- notes: Dynamic dispatch/close function; delegates to the typed primitives in src/tools/arith_derive/mont_unguarded_primitives.rs. Post-lock with no human-proof consultation recorded; not an independence claim.

### `emit.rs::NEG_CF_REWRITE`

- introducing commit: `d19388d196b580c6da33badd54080a214fb9b545` (2026-11-24): tooling: eliminate production Python — Rust guard, emitters, derive/disasm and mutation harnesses; 27/27 answers byte-identical; 11 .py files deleted
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const NEG_CF_REWRITE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/slice-b-rust-emitters.md` (Rust emitter port of the Python proof-production chain (27/27 byte-identical); no human proof consultation recorded for this fragment); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Pre-lock tactic fragment introduced in the Rust emitter port (d19388d1); no committed receipt decides human-proof exposure.

### `emit.rs::PHASE_PREFIX`

- introducing commit: `17544cbddd56d71d814e4174df54b9b2987f601b` (2026-11-24): IX.65: same-obligation ratio (median 60.20x) and phase split of the non-replay work
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const PHASE_PREFIX' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/ix65-same-obligation-and-phases.md` (IX.65 measurement phase markers; instrumentation text, no proof lemma content); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Measurement-mode csat_mark instrumentation; pre-lock with no withholding record.

### `emit.rs::INIT_MARK`

- introducing commit: `17544cbddd56d71d814e4174df54b9b2987f601b` (2026-11-24): IX.65: same-obligation ratio (median 60.20x) and phase split of the non-replay work
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const INIT_MARK' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/ix65-same-obligation-and-phases.md` (IX.65 measurement phase markers; instrumentation text, no proof lemma content); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Measurement-mode csat_mark instrumentation; pre-lock with no withholding record.

### `emit.rs::TEKMERION_ARM_SIMULATION`

- introducing commit: `7546ac20cfeb798f8f9d1fde17b80180ce8b0b87` (2026-11-28): IX.103: Tekmerion-owned supersede state update (baseline untouched) - add 3,840,774, sub 4,787,318, neg 2,345,824; sim -44.7K/-43.8K/-34.9K
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TEKMERION_ARM_SIMULATION' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `src/tools/emit.rs` (TEKMERION_ARM_TACTIC doc comment: copy of arm/proofs/arm.ml:ARM_STEP_TAC with two substitutions); `research/receipts/ix103-supersede-state-update.md` (lines 15-19: TEKMERION_ARM_STEP_TAC mirrors the framework's ARM_STEP_TAC; TEKMERION_ARM_ACCSTEPS_TAC mirrors ARM_ACCSTEPS_TAC); `research/receipts/xxx-state-propagation-feasibility.md` (framework-derived state propagation feasibility record); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Tekmerion-owned ARM simulation tactic copied/mirrored from the upstream framework proof file arm/proofs/arm.ml (IX.103).

### `emit.rs::MEASURE_PREAMBLE_PORTABLE`

- introducing commit: `afec547c59b3d909fd8c122866c62d68a52ecd4a` (2026-11-29): wip(XXXVIII.1): portable measurement hooks (TEKMERION_MEASURE/TEKMERION_INF), x86 p25519 in ALG list; pending re-record + evaluator run
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MEASURE_PREAMBLE_PORTABLE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xxx-state-propagation-feasibility.md` (portable measurement hooks discussion; instrumentation preamble, not proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Measurement-hook OCaml preamble; pre-lock with no withholding record.

### `emit.rs::MEASURE_PREAMBLE_INSTRUMENTED`

- introducing commit: `afec547c59b3d909fd8c122866c62d68a52ecd4a` (2026-11-29): wip(XXXVIII.1): portable measurement hooks (TEKMERION_MEASURE/TEKMERION_INF), x86 p25519 in ALG list; pending re-record + evaluator run
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MEASURE_PREAMBLE_INSTRUMENTED' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xxx-state-propagation-feasibility.md` (portable measurement hooks discussion; instrumentation preamble, not proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Measurement-hook OCaml preamble; pre-lock with no withholding record.

### `emit.rs::TEKMERION_ARM_TACTIC`

- introducing commit: `7546ac20cfeb798f8f9d1fde17b80180ce8b0b87` (2026-11-28): IX.103: Tekmerion-owned supersede state update (baseline untouched) - add 3,840,774, sub 4,787,318, neg 2,345,824; sim -44.7K/-43.8K/-34.9K
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TEKMERION_ARM_TACTIC' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `src/tools/emit.rs` (TEKMERION_ARM_TACTIC doc comment: copy of arm/proofs/arm.ml:ARM_STEP_TAC with two substitutions); `research/receipts/ix103-supersede-state-update.md` (lines 15-19: TEKMERION_ARM_STEP_TAC mirrors the framework's ARM_STEP_TAC; TEKMERION_ARM_ACCSTEPS_TAC mirrors ARM_ACCSTEPS_TAC); `research/receipts/xxx-state-propagation-feasibility.md` (framework-derived state propagation feasibility record); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Tekmerion-owned ARM simulation tactic copied/mirrored from the upstream framework proof file arm/proofs/arm.ml (IX.103).

### `emit.rs::WORD_BYTE_REVERSE_ARM_CLOSE`

- introducing commit: `fa75ab10d3ec10b4f7992b2124b37a46f5f1053f` (2026-12-03): XCII.35: single-word functional specifications (core 14)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const WORD_BYTE_REVERSE_ARM_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii35-word-functional.md` (§3.3 and §6 lines 243-272: the byte-reverse closes share at most a simulation line with upstream; structural classification, no human-proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Structural word-byte-reverse close (XCII.35); pre-lock, no committed statement that the human proof was not read, so exposure remains unknown.

### `emit.rs::WORD_BYTE_REVERSE_X86_CLOSE`

- introducing commit: `fa75ab10d3ec10b4f7992b2124b37a46f5f1053f` (2026-12-03): XCII.35: single-word functional specifications (core 14)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const WORD_BYTE_REVERSE_X86_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii35-word-functional.md` (§3.3 and §6 lines 243-272: the byte-reverse closes share at most a simulation line with upstream; structural classification, no human-proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Structural word-byte-reverse close (XCII.35); pre-lock, no committed statement that the human proof was not read, so exposure remains unknown.

### `emit.rs::MULADD_FOLD_N_HELPER`

- introducing commit: `6b8aa7caff0b408311e32992d81a74ba0c708bae` (2026-12-07): XCII.318: typed muladd_const partial route on the exposed x86 analogue
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MULADD_FOLD_N_HELPER' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-local-source` (legacy `unknown`); human_proof_consulted: no: copied verbatim from the local kernel-checked tools/muladd_check.ml
- proof-local helpers: none
- evidence: `research/receipts/xcii318-muladd-partial.md` (lines 109-112: MULADD_FOLD_N and its proof are copied verbatim from tools/muladd_check.ml into a HOL comment); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Copied from the local kernel-checked lemma script (XCII.317/318), not a human proof; pre-decision-0002 so no withholding record.

### `emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE`

- introducing commit: `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` (2026-12-10): T11.71.3f: close the x86 exit conservation at the sealed unit
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_EXIT_CONSERVATION_CLOSE_TEMPLATE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::TAIL#break_p3_chain`

- introducing commit: `7944435f1147bc644fd5701878bc73a446a78086` (2026-12-06): XCII.236b: strict ACC now fails closed — both noop controls produce TacticFailed(Failure NO_TAC)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn break_p3_chain' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii236-strict-controls.md` (negative-control tail strings for the strict tests; no proof lemma content); `research/receipts/xcii245-zero-trip.md` (break_zero_trip_close negative control); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Local negative-control literal used by strict/break controls; pre-lock unknown exposure.

### `emit.rs::TAIL#break_accumulator_chain`

- introducing commit: `1fc86929da1e3cea4e2834a1a752bd63dfa56846` (2026-12-06): XCII.236: strict positive controls — P3 confirmed, ACC FALSIFIED; strict now refuses instead of falling back
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn break_accumulator_chain' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii236-strict-controls.md` (negative-control tail strings for the strict tests; no proof lemma content); `research/receipts/xcii245-zero-trip.md` (break_zero_trip_close negative control); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Local negative-control literal used by strict/break controls; pre-lock unknown exposure.

### `emit.rs::MADD_PROLOGUE_BRANCH_HELPERS`

- introducing commit: `8864a7f53a5bb41c746a7789e26a5185f70bd5a5` (2026-12-06): XCII.224: the ensures split at the decoded b.ls; both survivors are now pure arithmetic
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_PROLOGUE_BRANCH_HELPERS' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii224-ensures.md` (§2: generic inline lemmas (MADD_VAL_CSEL_MIN/SUB/LS_PURE) added for the decoded b.ls residual; no human proof cited); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Residual/decoded-derivation helpers (XCII.224); pre-decision-0002, no withholding record, exposure unknown.

### `emit.rs::MADD_ACC_CLOSE_HELPERS`

- introducing commit: `fdb8e31c301807348079e8cf7f5d7ff6e5e3c023` (2026-12-06): XCII.239: the prologue accumulator recovery is emitted but reverts; both goals remain at 2
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_ACC_CLOSE_HELPERS' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii239-close.md` (§2/§3: MADD_ADC_CARRY and MADD_ACC_FOLD added from the prologue residual; proved in the local probe); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Residual-derived madd accumulator helpers (XCII.239); pre-lock unknown exposure.

### `emit.rs::MADD_ZERO_TRIP_HELPERS`

- introducing commit: `4787af9004c5c1d6d3251fb27b5432d63d9fab8f` (2026-12-07): XCII.245: the ARM bignum_madd proof closes — evaluator judge OK
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_ZERO_TRIP_HELPERS' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii245-zero-trip.md` (§1/§2: verified probe proofs MADD_ACC_FOLD/ZT_FOLD/NSUM_APPEND_I and the goal-1 close template); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Zero-trip probe/residual close (XCII.245); pre-lock unknown exposure.

### `emit.rs::MADD_ZERO_TRIP_CLOSE_TEMPLATE`

- introducing commit: `4787af9004c5c1d6d3251fb27b5432d63d9fab8f` (2026-12-07): XCII.245: the ARM bignum_madd proof closes — evaluator judge OK
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_ZERO_TRIP_CLOSE_TEMPLATE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii245-zero-trip.md` (§1/§2: verified probe proofs MADD_ACC_FOLD/ZT_FOLD/NSUM_APPEND_I and the goal-1 close template); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Zero-trip probe/residual close (XCII.245); pre-lock unknown exposure.

### `emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE`

- introducing commit: `aca7b89a25fdf6abe877331e58a9dc181af68f7c` (2026-12-10): T11.72.3b: derive the register-only store-frame instantiation
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii428-store-frame.md` (§2/§3: general STORE_FRAME_CONSERVATION lemma and register-only store-frame instantiation derived from decoded operations); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Register-only store-frame close derived from the decoded operations (XCII.428); pre-lock unknown exposure.

### `emit.rs::EXIT_BITVAL_CONG_LEMMA`

- introducing commit: `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` (2026-12-10): T11.71.3f: close the x86 exit conservation at the sealed unit
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_BITVAL_CONG_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::EXIT_STORE_CARRY_LEMMA`

- introducing commit: `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` (2026-12-10): T11.71.3f: close the x86 exit conservation at the sealed unit
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_STORE_CARRY_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::EXIT_SHIFT_CARRY_LEMMA`

- introducing commit: `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` (2026-12-10): T11.71.3f: close the x86 exit conservation at the sealed unit
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_SHIFT_CARRY_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::EXIT_SHIFT_NO_TOP_LEMMA`

- introducing commit: `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` (2026-12-10): T11.71.3f: close the x86 exit conservation at the sealed unit
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_SHIFT_NO_TOP_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::EXIT_TOP_BOUND_LEMMA`

- introducing commit: `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` (2026-12-10): T11.71.3f: close the x86 exit conservation at the sealed unit
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_TOP_BOUND_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::EXIT_SUM_BOUND_LEMMA`

- introducing commit: `6dac22ea4ddb893d61073f2e7912ac3c0fc6bb56` (2026-12-10): T11.71.3f: close the x86 exit conservation at the sealed unit
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const EXIT_SUM_BOUND_LEMMA' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii435-exit-carrier.md` (§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.

### `emit.rs::TAIL#break_zero_trip_close`

- introducing commit: `4787af9004c5c1d6d3251fb27b5432d63d9fab8f` (2026-12-07): XCII.245: the ARM bignum_madd proof closes — evaluator judge OK
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'fn break_zero_trip_close' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii236-strict-controls.md` (negative-control tail strings for the strict tests; no proof lemma content); `research/receipts/xcii245-zero-trip.md` (break_zero_trip_close negative control); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Local negative-control literal used by strict/break controls; pre-lock unknown exposure.

### `emit.rs::MADD_X86_INIT_HELPERS`

- introducing commit: `07e92f2db5f38436c9ce14732d26dd5413d7dd7f` (2026-12-10): T11.72.3: route the zero-trip goals through normalisation and the pointer identity
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MADD_X86_INIT_HELPERS' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii427-zero-trip-routing.md` (§2/§3: INNER_INIT_WORD_ADD/RBX etc. derived from the zero-trip initialisation residual); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Zero-trip routing helpers derived from the residual (XCII.427); pre-lock unknown exposure.

### `emit.rs::X86_PADOWN_BRANCH_HELPERS`

- introducing commit: `60141a79cc022dbec65d60c06323b9c93b0a57b8` (2026-12-09): T11.63.5: add a generic x86 branch-resolution obligation and resolve madd s13
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_PADOWN_BRANCH_HELPERS' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/xcii364-x86-madd.md` (T11.63.5 generic x86 branch-resolution obligation (INNER_JBE_WORD/TAKEN_*)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Generic x86 branch-resolution helpers (XCII.364); pre-lock unknown exposure.

### `emit.rs::KARATSUBA_MUL_6_12_CLOSE`

- introducing commit: `03242f27f090ec57d9a74f0da54ff3ca97692592` (2026-12-02): T3.3: 3-limb Karatsuba recognisers; sqr_6_12 structural, mul_6_12 ported (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const KARATSUBA_MUL_6_12_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: ADK_36_TAC
- evidence: `research/receipts/xcii14-karatsuba-3limb.md` (§intro lines 9-12 and §2/§4: mul_6_12 is the ported upstream staged proof, not a from-scratch derivation); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Ported upstream staged Karatsuba mul_6_12 close (XCII.14).

### `emit.rs::MODMUL_P256K1_MUL_CLOSE`

- introducing commit: `8ad18b5bce54f7f568b97dd925bc919caf3f7386` (2026-12-02): T3.5: compositional MOD p recogniser; p256k1/p521 mul/sqr staged closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MODMUL_P256K1_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: p256k1redlemma
- evidence: `research/receipts/xcii16-compositional-modp.md` (§4 lines 179-204: the arithmetic tail is ported from the upstream staged proof; lines 347-348 state the port); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Ported upstream staged MOD p close (XCII.16); recogniser-gated port.

### `emit.rs::MODMUL_P256K1_SQR_CLOSE`

- introducing commit: `8ad18b5bce54f7f568b97dd925bc919caf3f7386` (2026-12-02): T3.5: compositional MOD p recogniser; p256k1/p521 mul/sqr staged closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MODMUL_P256K1_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: p256k1redlemma
- evidence: `research/receipts/xcii16-compositional-modp.md` (§4 lines 179-204: the arithmetic tail is ported from the upstream staged proof; lines 347-348 state the port); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Ported upstream staged MOD p close (XCII.16); recogniser-gated port.

### `emit.rs::MODMUL_P521_MUL_CLOSE`

- introducing commit: `8ad18b5bce54f7f568b97dd925bc919caf3f7386` (2026-12-02): T3.5: compositional MOD p recogniser; p256k1/p521 mul/sqr staged closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MODMUL_P521_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii16-compositional-modp.md` (§4 lines 179-204: the arithmetic tail is ported from the upstream staged proof; lines 347-348 state the port); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Ported upstream staged MOD p close (XCII.16); recogniser-gated port.

### `emit.rs::MODMUL_P521_SQR_CLOSE`

- introducing commit: `8ad18b5bce54f7f568b97dd925bc919caf3f7386` (2026-12-02): T3.5: compositional MOD p recogniser; p256k1/p521 mul/sqr staged closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MODMUL_P521_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii16-compositional-modp.md` (§4 lines 179-204: the arithmetic tail is ported from the upstream staged proof; lines 347-348 state the port); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Ported upstream staged MOD p close (XCII.16); recogniser-gated port.

### `emit.rs::MONT_P256_MUL_CLOSE`

- introducing commit: `8c05be4fff0e012021e4432d9111e61ca76086d4` (2026-12-02): T4.1: Montgomery region recogniser; six ARM _alt pairs staged (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P256_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_P256_SQR_CLOSE`

- introducing commit: `8c05be4fff0e012021e4432d9111e61ca76086d4` (2026-12-02): T4.1: Montgomery region recogniser; six ARM _alt pairs staged (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P256_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_P384_MUL_CLOSE`

- introducing commit: `8c05be4fff0e012021e4432d9111e61ca76086d4` (2026-12-02): T4.1: Montgomery region recogniser; six ARM _alt pairs staged (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P384_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: mmlemma
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_P384_SQR_CLOSE`

- introducing commit: `8c05be4fff0e012021e4432d9111e61ca76086d4` (2026-12-02): T4.1: Montgomery region recogniser; six ARM _alt pairs staged (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P384_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: mmlemma
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_P521_MUL_CLOSE`

- introducing commit: `8c05be4fff0e012021e4432d9111e61ca76086d4` (2026-12-02): T4.1: Montgomery region recogniser; six ARM _alt pairs staged (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P521_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: BIGNUM_FROM_MEMORY_LT_P521
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_P521_SQR_CLOSE`

- introducing commit: `8c05be4fff0e012021e4432d9111e61ca76086d4` (2026-12-02): T4.1: Montgomery region recogniser; six ARM _alt pairs staged (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_P521_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: BIGNUM_FROM_MEMORY_LT_P521
- evidence: `research/receipts/xcii17-montgomery.md` (§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.

### `emit.rs::MONT_AMONTMUL_P256_ALT_CLOSE`

- introducing commit: `3e1b113858c8a7514a06a68bb9fb07dd25403175` (2026-12-02): T4.2: non-alt Montgomery + AMONTMUL region routes; eight closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_AMONTMUL_P256_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii18-montgomery-nonalt.md` (§intro lines 19-27 and §3 lines 174-196: full port of the upstream almost-Montgomery script; regions/route structural); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM almost-Montgomery staged close, full port of the upstream script (XCII.18).

### `emit.rs::MONT_AMONTMUL_P384_ALT_CLOSE`

- introducing commit: `3e1b113858c8a7514a06a68bb9fb07dd25403175` (2026-12-02): T4.2: non-alt Montgomery + AMONTMUL region routes; eight closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_AMONTMUL_P384_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: mmlemma
- evidence: `research/receipts/xcii18-montgomery-nonalt.md` (§intro lines 19-27 and §3 lines 174-196: full port of the upstream almost-Montgomery script; regions/route structural); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: ARM almost-Montgomery staged close, full port of the upstream script (XCII.18).

### `emit.rs::MONT_AMONTSQR_P256_ALT_CLOSE`

- introducing commit: `3827a048faa864635e49ad2ab1612ce8257bef85` (2026-12-17): T11.113.4: typed almost-Montgomery square constructor generalisation
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_AMONTSQR_P256_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: inherited: XCII.712 records no new human proof file opened or read; the templates are ported closes reusing the consulted-proof-derived p384 mmlemma/swlemma convention
- proof-local helpers: none
- evidence: `research/receipts/xcii712-amontsqr-production-generalisation.md` (§1 line 104: four ported closes added; §7 lines 474-480: no new human proof text was read or copied, reusing the mmlemma/swlemma convention); `research/receipts/xcii747-answer-self-containment-audit.md` (line 66: XCII.712 reuses the consulted-proof p384 mmlemma/swlemma convention without new human-proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: XCII.712 almost-Montgomery square close; post-lock port reusing the consulted-proof-derived template family/convention. Exposure is inherited; not an independence claim.

### `emit.rs::MONT_AMONTSQR_P384_ALT_CLOSE`

- introducing commit: `3827a048faa864635e49ad2ab1612ce8257bef85` (2026-12-17): T11.113.4: typed almost-Montgomery square constructor generalisation
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_AMONTSQR_P384_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: inherited: XCII.712 records no new human proof file opened or read; the templates are ported closes reusing the consulted-proof-derived p384 mmlemma/swlemma convention
- proof-local helpers: mmlemma
- evidence: `research/receipts/xcii712-amontsqr-production-generalisation.md` (§1 line 104: four ported closes added; §7 lines 474-480: no new human proof text was read or copied, reusing the mmlemma/swlemma convention); `research/receipts/xcii747-answer-self-containment-audit.md` (line 66: XCII.712 reuses the consulted-proof p384 mmlemma/swlemma convention without new human-proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: XCII.712 almost-Montgomery square close; post-lock port reusing the consulted-proof-derived template family/convention. Exposure is inherited; not an independence claim.

### `emit.rs::MONT_X86_P256_MUL_CLOSE`

- introducing commit: `c91ba8fb8911bd953bd6333cc1927d1f4157235a` (2026-12-02): T4.3: x86 Montgomery _alt recogniser; six closes, no target-specific core (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P256_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MONT_X86_P256_SQR_CLOSE`

- introducing commit: `c91ba8fb8911bd953bd6333cc1927d1f4157235a` (2026-12-02): T4.3: x86 Montgomery _alt recogniser; six closes, no target-specific core (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P256_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MONT_X86_P384_MUL_CLOSE`

- introducing commit: `c91ba8fb8911bd953bd6333cc1927d1f4157235a` (2026-12-02): T4.3: x86 Montgomery _alt recogniser; six closes, no target-specific core (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P384_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: mmlemma, swlemma
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MONT_X86_P384_SQR_CLOSE`

- introducing commit: `c91ba8fb8911bd953bd6333cc1927d1f4157235a` (2026-12-02): T4.3: x86 Montgomery _alt recogniser; six closes, no target-specific core (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P384_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: mmlemma, swlemma
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MONT_X86_P521_MUL_CLOSE`

- introducing commit: `c91ba8fb8911bd953bd6333cc1927d1f4157235a` (2026-12-02): T4.3: x86 Montgomery _alt recogniser; six closes, no target-specific core (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P521_MUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: BIGNUM_FROM_MEMORY_LT_P521
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MONT_X86_P521_SQR_CLOSE`

- introducing commit: `c91ba8fb8911bd953bd6333cc1927d1f4157235a` (2026-12-02): T4.3: x86 Montgomery _alt recogniser; six closes, no target-specific core (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_P521_SQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: BIGNUM_FROM_MEMORY_LT_P521
- evidence: `research/receipts/xcii19-x86-montgomery.md` (§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof); `research/receipts/xcii747-answer-self-containment-audit.md` (line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.

### `emit.rs::MONT_X86_AMONTMUL_P256_ALT_CLOSE`

- introducing commit: `c34b235ad144b83d84768ae5a91f72f38e0e4f52` (2026-12-02): T4.4: x86 AMONTMUL + non-alt Montgomery (genuine, no target cheat); eight closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_AMONTMUL_P256_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_AMONTMUL_P384_ALT_CLOSE`

- introducing commit: `c34b235ad144b83d84768ae5a91f72f38e0e4f52` (2026-12-02): T4.4: x86 AMONTMUL + non-alt Montgomery (genuine, no target cheat); eight closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_AMONTMUL_P384_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: mmlemma, swlemma
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_AMONTSQR_P256_ALT_CLOSE`

- introducing commit: `3827a048faa864635e49ad2ab1612ce8257bef85` (2026-12-17): T11.113.4: typed almost-Montgomery square constructor generalisation
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_AMONTSQR_P256_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: inherited: XCII.712 records no new human proof file opened or read; the templates are ported closes reusing the consulted-proof-derived p384 mmlemma/swlemma convention
- proof-local helpers: none
- evidence: `research/receipts/xcii712-amontsqr-production-generalisation.md` (§1 line 104: four ported closes added; §7 lines 474-480: no new human proof text was read or copied, reusing the mmlemma/swlemma convention); `research/receipts/xcii747-answer-self-containment-audit.md` (line 66: XCII.712 reuses the consulted-proof p384 mmlemma/swlemma convention without new human-proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: XCII.712 almost-Montgomery square close; post-lock port reusing the consulted-proof-derived template family/convention. Exposure is inherited; not an independence claim.

### `emit.rs::MONT_X86_AMONTSQR_P384_ALT_CLOSE`

- introducing commit: `3827a048faa864635e49ad2ab1612ce8257bef85` (2026-12-17): T11.113.4: typed almost-Montgomery square constructor generalisation
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_AMONTSQR_P384_ALT_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: inherited: XCII.712 records no new human proof file opened or read; the templates are ported closes reusing the consulted-proof-derived p384 mmlemma/swlemma convention
- proof-local helpers: mmlemma, swlemma
- evidence: `research/receipts/xcii712-amontsqr-production-generalisation.md` (§1 line 104: four ported closes added; §7 lines 474-480: no new human proof text was read or copied, reusing the mmlemma/swlemma convention); `research/receipts/xcii747-answer-self-containment-audit.md` (line 66: XCII.712 reuses the consulted-proof p384 mmlemma/swlemma convention without new human-proof text); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: XCII.712 almost-Montgomery square close; post-lock port reusing the consulted-proof-derived template family/convention. Exposure is inherited; not an independence claim.

### `emit.rs::MONT_X86_MULX_P256_MONTMUL_CLOSE`

- introducing commit: `c34b235ad144b83d84768ae5a91f72f38e0e4f52` (2026-12-02): T4.4: x86 AMONTMUL + non-alt Montgomery (genuine, no target cheat); eight closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P256_MONTMUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_MULX_P256_MONTSQR_CLOSE`

- introducing commit: `c34b235ad144b83d84768ae5a91f72f38e0e4f52` (2026-12-02): T4.4: x86 AMONTMUL + non-alt Montgomery (genuine, no target cheat); eight closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P256_MONTSQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_MULX_P384_MONTMUL_CLOSE`

- introducing commit: `c34b235ad144b83d84768ae5a91f72f38e0e4f52` (2026-12-02): T4.4: x86 AMONTMUL + non-alt Montgomery (genuine, no target cheat); eight closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P384_MONTMUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: mmlemma, swlemma
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_MULX_P384_MONTSQR_CLOSE`

- introducing commit: `c34b235ad144b83d84768ae5a91f72f38e0e4f52` (2026-12-02): T4.4: x86 AMONTMUL + non-alt Montgomery (genuine, no target cheat); eight closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P384_MONTSQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: mmlemma, swlemma
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_MULX_P521_MONTMUL_CLOSE`

- introducing commit: `c34b235ad144b83d84768ae5a91f72f38e0e4f52` (2026-12-02): T4.4: x86 AMONTMUL + non-alt Montgomery (genuine, no target cheat); eight closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P521_MONTMUL_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: BIGNUM_FROM_MEMORY_LT_P521
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `emit.rs::MONT_X86_MULX_P521_MONTSQR_CLOSE`

- introducing commit: `c34b235ad144b83d84768ae5a91f72f38e0e4f52` (2026-12-02): T4.4: x86 AMONTMUL + non-alt Montgomery (genuine, no target cheat); eight closes (unverified)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const MONT_X86_MULX_P521_MONTSQR_CLOSE' -- src/tools/emit.rs` in src/tools/emit.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: BIGNUM_FROM_MEMORY_LT_P521
- evidence: `research/receipts/xcii20-x86-amontmul.md` (§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).

### `src/tools/inline_answer.rs::TACTIC_ADD_REF`

- introducing commit: `f9a2e6525e51614f034e9ccccbe50492a8c9b1c9` (2026-11-24): Slice D: port the last five research Python files to Rust (byte-identical)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TACTIC_ADD_REF' -- src/tools/inline_answer.rs` in src/tools/inline_answer.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/slice-b-rust-emitters.md` (Slice D Rust port of the research Python files; no human proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Inline-answer phrase tactics ported in Slice D; not emitted by the current accepted route templates (scanned related source).

### `src/tools/inline_answer.rs::TACTIC_SUB`

- introducing commit: `f9a2e6525e51614f034e9ccccbe50492a8c9b1c9` (2026-11-24): Slice D: port the last five research Python files to Rust (byte-identical)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TACTIC_SUB' -- src/tools/inline_answer.rs` in src/tools/inline_answer.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/slice-b-rust-emitters.md` (Slice D Rust port of the research Python files; no human proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Inline-answer phrase tactics ported in Slice D; not emitted by the current accepted route templates (scanned related source).

### `src/tools/inline_answer.rs::TACTIC_NEG`

- introducing commit: `f9a2e6525e51614f034e9ccccbe50492a8c9b1c9` (2026-11-24): Slice D: port the last five research Python files to Rust (byte-identical)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TACTIC_NEG' -- src/tools/inline_answer.rs` in src/tools/inline_answer.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/slice-b-rust-emitters.md` (Slice D Rust port of the research Python files; no human proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Inline-answer phrase tactics ported in Slice D; not emitted by the current accepted route templates (scanned related source).

### `src/tools/inline_answer.rs::TACTIC_ADD_P384`

- introducing commit: `f9a2e6525e51614f034e9ccccbe50492a8c9b1c9` (2026-11-24): Slice D: port the last five research Python files to Rust (byte-identical)
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const TACTIC_ADD_P384' -- src/tools/inline_answer.rs` in src/tools/inline_answer.rs
- origin exposure: `pre-lock-unknown` (legacy `unknown`); human_proof_consulted: unknown
- proof-local helpers: none
- evidence: `research/receipts/slice-b-rust-emitters.md` (Slice D Rust port of the research Python files; no human proof consultation recorded); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Inline-answer phrase tactics ported in Slice D; not emitted by the current accepted route templates (scanned related source).

### `src/tools/mod_loop_templates.rs::ARM_MODADD`

- introducing commit: `d50857f34d10b53c2da52dc944fed8164b4ba485` (2026-12-04): XCII.53: modular-correction family accepted (8/8, disclosed port); scan sub-family obstructed
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const ARM_MODADD' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::ARM_MODSUB`

- introducing commit: `d50857f34d10b53c2da52dc944fed8164b4ba485` (2026-12-04): XCII.53: modular-correction family accepted (8/8, disclosed port); scan sub-family obstructed
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const ARM_MODSUB' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::ARM_MODDOUBLE`

- introducing commit: `d50857f34d10b53c2da52dc944fed8164b4ba485` (2026-12-04): XCII.53: modular-correction family accepted (8/8, disclosed port); scan sub-family obstructed
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const ARM_MODDOUBLE' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::ARM_MODOPTNEG`

- introducing commit: `d50857f34d10b53c2da52dc944fed8164b4ba485` (2026-12-04): XCII.53: modular-correction family accepted (8/8, disclosed port); scan sub-family obstructed
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const ARM_MODOPTNEG' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::X86_MODADD`

- introducing commit: `d50857f34d10b53c2da52dc944fed8164b4ba485` (2026-12-04): XCII.53: modular-correction family accepted (8/8, disclosed port); scan sub-family obstructed
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_MODADD' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::X86_MODSUB`

- introducing commit: `d50857f34d10b53c2da52dc944fed8164b4ba485` (2026-12-04): XCII.53: modular-correction family accepted (8/8, disclosed port); scan sub-family obstructed
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_MODSUB' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::X86_MODDOUBLE`

- introducing commit: `d50857f34d10b53c2da52dc944fed8164b4ba485` (2026-12-04): XCII.53: modular-correction family accepted (8/8, disclosed port); scan sub-family obstructed
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_MODDOUBLE' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

### `src/tools/mod_loop_templates.rs::X86_MODOPTNEG`

- introducing commit: `d50857f34d10b53c2da52dc944fed8164b4ba485` (2026-12-04): XCII.53: modular-correction family accepted (8/8, disclosed port); scan sub-family obstructed
- discovery: `git --no-pager log --reverse '--format=%H|%ad|%s' --date=short -S 'const X86_MODOPTNEG' -- src/tools/mod_loop_templates.rs` in src/tools/mod_loop_templates.rs
- origin exposure: `consulted-proof-derived` (legacy `development-exposed`); human_proof_consulted: yes
- proof-local helpers: none
- evidence: `research/receipts/xcii53-modular-loops.md` (§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)); `research/decisions/0002-constructor-development-without-human-proofs.md` (standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case)
- notes: Disclosed port of the pinned upstream modular-correction tactic (XCII.53).

