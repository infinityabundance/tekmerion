# XCII.30 — re-binding the dependency-closed replay to the current answer identities

- **Date:** 2026-12-03
- **Repo:** `staging` at `7a41f2a` (no branch, commit or push).
- **Base:** XCII.25 (`research/receipts/xcii25-dependency-closed-replay.md`) replayed the historical XCII.21 answer bytes; XCII.22 (`research/receipts/xcii22-provenance-audit.json`) is the current answer-identity ledger.
- **Question:** after the de-ports, do the two ledgers still name the same artefacts, and does every *current* artefact close down to `{ETA_AX, SELECT_AX, INFINITY_AX}` under the genuine library?
- **Answer:** the ledgers disagreed on **20 of 121** `answer_sha256`. Those 20 were re-run by the XCII.25 method against the **current** audited artefact. **20/20 passed**, mask `[1,2,3]`, 0 hypotheses, registry/axioms 3. **Current-artefact foundational closure: 121/121** (101 byte-identical rows reused + 20 re-run).

---

## 1. The 20 drifting identities

Join of `xcii25-dependency-closed-replay.json` (historical replay) with
`xcii22-provenance-audit.json` (current audit) on task id. The `previous`
column is what XCII.25 recorded; the `current` column is the audit value and
what this replay inserted.

| task | category | previous (XCII.25) | current (XCII.22 audit) |
|---|---|---|---|
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | add/sub/neg p25519 | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` | `6a111aeca4bd365d87da6e24ae904732f0ae1cb87f762ad0e64b77a3372f93f6` |
| `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | doubling | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` | `3523564a9b84717cbf943dbe17e6ef58e46c8bfccf4dd10015f6d62a96339ff0` |
| `arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | doubling | `723f8081a722ca62d343652c9b3a618ab2262595ae2eb942896136364f64e17b` | `502ec75155ef524c8b556ecabf62c0b9575c60938a236548f91adbaff7ee4a07` |
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | Karatsuba multiply | `609208e30e6f1853b0d4c44cc5871761087bedf4f6d000e60bc96e55d3394795` | `b6b40f58cb969e0b13ea9510f01165c3cff1f1a6412e89f0b7202fc9be8aaa3c` |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | add/sub/neg p25519 | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` | `c726f93a51aa49f073557b56a81dedf351c2918eaccf94d61a84a40feb4b9eb8` |
| `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | Karatsuba square | `d51d98cf13731f6e6d62d17d1417530352e48b79a5adef398612ff65fef37291` | `963e8e89be0ea7f2f6de82d2540d40d78f0042e93ebc6b09ac5227415dc06f27` |
| `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | add/sub/neg p25519 | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` | `04025ca8e3600a7a7deb42efa388b391af687cf2b42171a5ca8bf8980ed92926` |
| `arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | tripling | `ac603309a4057f7c75a7f6c6ff5c0e7a443647c3e211a53ba401e9b925e4a460` | `6bd9979f9e895e672d7daf71b7adbfb37acf48201a0706fa1ff537af472403c1` |
| `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | tripling | `4828b13d6a7181a851718f34f8d3699c19e9c5ae72e73c4c17ecc1004ada7f4b` | `89ade39de3d28dbf72eda6a2a6039fb02c55ad30a90d37bc4119c25fcac63f88` |
| `arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | tripling | `756892e443935ec416ae03583c22906faa1d4fd340d4424134ce974bfdc08814` | `469ed25815d8adacf3d6e251f0ca774095e963dd44294b1d9b5427ef2a914ab0` |
| `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | tripling | `604b8aa850e9500f443b538a984344828e7e84b9ebc0d0c1b7d84da1fd2415e2` | `0352f1bd35d818458933ed6e44f71ab3254902b594f38e5e5f2a2469c4136edf` |
| `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | Montgomery multiply | `4ca713571f7e2a1811b7c04895385425a4df9e2622d043a13ecffac1841b6176` | `69feb8d424597a35e3dec2fe9290fd95f5a2040f6499f764ac3a5c6937e11e3f` |
| `x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | tripling | `0941707817a2832ccca3b21191acd847cc0c68a3cf89bb60fa8271703edeab24` | `0d69e93e6d9d93ebf9bd7848eb29a3f7ffe6cd07daadb2c58f3e8709ec7bc314` |
| `x86.bignum_triple_p256_alt.BIGNUM_TRIPLE_P256_ALT_CORRECT` | tripling | `a74e08ef32a2bc639045c7f96ce0035b5af66e41f7c38678f11ce2b1ed57442e` | `5bd8eec08e70bede528499aee8dc742bb3fca507c78134961dfb10aee349d89c` |
| `x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | tripling | `db289ada482843d477a9aeed5fed3f7bbdf72e525de3839e4cb9f09dcfdc4afc` | `6c56d6ade259121bbcfb41d5e601bc7b43f0dfd5a8d228348825827fbe6ca30a` |
| `x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT` | tripling | `8685912b305c34f328f10c39b59062a4a524223df767b05f709d851ef7b0c8ea` | `f25d1f62d7ca68215653e69aa25d4005b1375200c7879f269d6800580626acaf` |
| `x86.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | tripling | `20f974966a178674818327af4483b4c13b074dfcb8682c4985fc8ca0682e03ae` | `825a02c087ceb602ebe6c8c16ee345598e1bf7fcd985fac84722f58403c850e9` |
| `x86.bignum_triple_p384_alt.BIGNUM_TRIPLE_P384_ALT_CORRECT` | tripling | `385c88366504073e5aa685007cb5879d2c5777657e9b5e296657b96850cd25a8` | `b0bdf9ed8ca5c723faa21698ceca5a270e89d8c49d228cee61d5a45c5db2374f` |
| `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | tripling | `1e8ea64c09c55440d339d9765fa0aa277960b93f6178bbe47c34ba22b4fa167b` | `ce0646d1ffca05a551342495971a18c876d62cf2b52d24769b5fbb958f02c61c` |
| `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | tripling | `dbd0567b6ea8ce1c728c1eb295d9c57d4d1bf93af6d88d68bef2fdd6a08587c3` | `5ceb42c628ce69c36798091d079b75b428f84a5e1e8e5f1675160d4a1ac40510` |

The 4 `arm` `add`/`double`/`neg`/`sub` `p25519` rows moved because XCII.21's
evaluated bytes were the **solver-free** answer, while the audit hashes the full
`inlined_answer`. The `mul_4_8`/`sqr_4_8` rows are the de-ported Karatsuba
answers (XCII.24 / XCII.23); the 12 tripling, 2 doubling and Montgomery rows
moved with the T5 emitter series.

## 2. Re-run method

Identical to XCII.25 §1: pinned `.bench/s2n-bignum` at `5e0fc782`; genuine
inlined `base.ml` + `consttime.ml` + `subroutine_signatures.ml` prelude
(`x25_prelude_arm/x86.cmx`); **no `ml_files`**, no `CHEAT_TAC` call after comment
stripping; the accepted answer inserted into its **defining** upstream file; the
stamped kernel `.bench/hol-light-stamp3` reports the theorem's own axiom-id set.

One thing changed: the inserted answer is the **current audited artefact**, not
the XCII.21 work file. Its SHA-256 equals the `xcii22` `answer_sha256`, and the
generator refuses to build a module on a mismatch. The 20 answers were produced
by the current emitter (`inlined_answer`, exactly what the XCII.22 detector
hashed) and each hash was re-checked before the build.

Scratch lived in `/tmp/xcii30`; `.bench` was read only. Each chunk ran alone
under `tools/cap.sh 12G` with a per-chunk timeout; no two proof builds ran at
once.

## 3. Per-task result

Mask is the final theorem's own axiom-id set; `registry`/`axioms` are the session
counters after the proof; `wall` is task-local wall inside the genuine session.

| task | verdict | mask | hyps | registry | axioms | wall s |
|---|---|---|---:|---:|---:|---:|
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 0.8 |
| `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 0.7 |
| `arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 10.9 |
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 4.1 |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 1.0 |
| `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 6.9 |
| `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 0.8 |
| `arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 40.1 |
| `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 66.3 |
| `arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 101.6 |
| `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 57.5 |
| `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 39.3 |
| `x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 73.8 |
| `x86.bignum_triple_p256_alt.BIGNUM_TRIPLE_P256_ALT_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 66.9 |
| `x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 71.5 |
| `x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 68.8 |
| `x86.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 85.4 |
| `x86.bignum_triple_p384_alt.BIGNUM_TRIPLE_P384_ALT_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 77.0 |
| `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 46.7 |
| `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | PASS | `[1,2,3]` | 0 | 3 | 3 | 40.8 |

Aggregate: task-local wall sum **861.0 s**; five sequential chunks
(arm00 256 s, arm01 96 s, x8600 291 s, x8601 309 s, x8602 136 s;
**1088 s** total). Peak sampled process-group RSS 1.66 GiB; every
chunk `rc=0`, none capped.

## 4. Current-artefact foundational closure

**N/121 = 121/121.**

- **101 reused, byte-identical:** their `answer_sha256` is unchanged, so the
  XCII.25 replay result already applies to the current artefact.
- **20 re-run here:** all closed at `[1,2,3]` with 0 hypotheses.
- **0 not run. 0 failed.**

The evidence (`xcii25-dependency-closed-replay.json`) now carries the current
audit `answer_sha256` on every row, with `identity` = `reused` or `re-run`
(and, on the 20, the `answer_sha256_previous`).

## 5. Guards added

1. **`tests/xcii30_identity.rs`** (hermetic) fails if the replay evidence and the
   provenance audit disagree on any `answer_sha256`, if either document has a
   duplicate task id, or if the accepted set is not 121. Verified to fail on a
   deliberately corrupted hash (see §6).
2. **`tests/xcii30_identity.rs` (live, `TEKMERION_XCII30_LIVE=1`)** re-emits each
   task's `inlined_answer` with the current tree and asserts its SHA-256 equals
   the audit's.
3. **`tools/provenance_profiles.sh`** now (a) rejects duplicate task ids in the
   measurement file and in the audit *before* building the lookup, and (b) fails
   if a measurement's `answer_sha256` differs from the provenance record's.

## 6. Reproduction

```
# derive the 20 rebinding task ids (rows marked rerun; the original drift
# was the join of the pre-rebinding xcii25 rows with the xcii22 audit)
python3 - <<'PY'
import json
rep=json.load(open('research/receipts/xcii25-dependency-closed-replay.json'))
print('\n'.join(r['task'] for r in rep['rows'] if r.get('rerun')))
PY

# emit the 20 current audited artefacts (inlined_answer), hash-checked vs xcii22
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=/tmp/xcii30/mismatch_tasks.txt \
  TEKMERION_XCII30_DUMP=/tmp/xcii30/answers \
  cargo test --offline --test xcii30_identity live_answers_match_the_audit_identities -- --nocapture

# build genuine modules (current answers inserted into their defining files)
python3 /tmp/xcii30/gen_current.py
python3 /tmp/xcii30/plan_current.py
# sequential chunks, each under tools/cap.sh 12G
for c in arm00 arm01 x8600 x8601 x8602; do bash /tmp/xcii30/run_chunk.sh ...; done

# guards
cargo test --offline --test xcii30_identity
tools/provenance_profiles.sh --check
```

Negative check actually run: corrupting one replay `answer_sha256` made
`replay_evidence_names_the_current_audit_identities` fail with the exact drift
line, then the file was restored.

## 7. Limits, stated plainly

- The mask is an **axiom** mask (definitional dependencies are not recorded);
  the session is the genuine prelude plus the task's defining file, not the
  whole library — as in XCII.25.
- Reusing the 101 unchanged rows is justified only because their answer bytes
  are **identical** to the current audit (`previous == current`); this receipt
  asserts that equality in the join and the test re-checks it.
- The 4 solver-free → `inlined_answer` changes are a rebinding of the audited
  artefact, not a re-proof of a different theorem; the statement is unchanged
  (the query is byte-identical to `problems.json`).
- No claim here is about the cheated benchmark session; that is XCII.21's
  `0/121` result and remains a different question.
