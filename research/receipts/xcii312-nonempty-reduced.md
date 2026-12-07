# XCII.312 — test the route-support-aware reduced assembly on the NonEmpty tasks

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `9b6e55d` (HEAD at start)
- **Flag:** `TEKMERION_DEPENDENCY_NONEMPTY=1` — experimental, **off by default**, not a default change.
- **Result in one line:** the corrected kept set (39/47 phrases) is **not solver-free**. Widening the
  reachability seed to `route_support_sources` drags in the general failure-classification stack
  (`BRIDGE_FINISH_KEEP_TAC → BRIDGE_CSAT_TAC → bridge_slice_retry → bridge_failure_class →
  bridge_math_failure_shape`, phrase 60), whose code contains the literals `CSAT`/`cadical`. The
  solver-free selector therefore refuses on **all 25** tasks and the flag falls back to the full
  bridge: flagged output is **byte-identical** to the flagless default for **25/25**. The 25 answers
  pass the syntactic check (25/25) and the official judge (25/25 `OK`). The default is unchanged;
  coverage stays **254/898**.

## 1. The change

### 1.1 `src/tools/emit.rs`

`inlined_answer_solver_free` is unchanged in behaviour: it now delegates to a private helper with
the reachability seed equal to the raw tactic (exactly as before).

```rust
pub fn inlined_answer_solver_free(tactic: &str, repo: &Path) -> Result<String> {
    inlined_answer_solver_free_with_seed(tactic, tactic, repo)
}

/// XCII.312: the solver-free answer whose `bridge.ml` reachability seed is the
/// raw tactic **and** the text of every [`route_support_sources`] file — the
/// same seed [`dependency_selection`] uses.  Identical to
/// [`inlined_answer_solver_free`] in every other respect.  The experimental
/// `TEKMERION_DEPENDENCY_NONEMPTY` path uses it to assemble a `NonEmpty`
/// selection from the corrected kept set; the default path never does.
pub fn inlined_answer_solver_free_with_route_support(tactic: &str, repo: &Path) -> Result<String> {
    let mut seed = tactic.to_string();
    for rel in route_support_sources(tactic) {
        let support = repo.join(rel);
        let text =
            fs::read_to_string(&support).map_err(|e| format!("{}: {e}", support.display()))?;
        seed.push('\n');
        seed.push_str(&text);
    }
    inlined_answer_solver_free_with_seed(tactic, &seed, repo)
}

fn inlined_answer_solver_free_with_seed(tactic: &str, seed: &str, repo: &Path) -> Result<String> {
    // ... the previous body, with `solver_free_bridge_phrases(seed, &phrases)`
}
```

The rest of the body (`bridge.ml` phrase selection, `csat_mark_enabled` →
`bridge_notes_enabled` rename, ARM supersede source, route-support sources, madd library) is
unchanged; only the argument to `solver_free_bridge_phrases` differs.

### 1.2 `assemble_judged_answer` — experimental branch only for `NonEmpty`

```rust
Ok(DependencySelection::NonEmpty { kept, total }) => {
    if dependency_nonempty_requested() {
        match inlined_answer_solver_free_with_route_support(tactic, repo) {
            Ok(text) => return Ok(text),
            Err(e) => println!(
                "ROUTE_REASON reason=dependency-assembly-nonempty-reduced-fallback kept={kept} total={total} detail={e}"
            ),
        }
    }
    println!(
        "ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept={kept} total={total}"
    )
}
```

The `Empty`, `Refused`, `tactic_is_algebraic`, and `Err` arms are untouched. The SAT/fallback
behaviour is preserved: a widened closure that reaches a SAT definition still falls back to the
full bridge.

### 1.3 `src/tools/config.rs`

`TEKMERION_DEPENDENCY_NONEMPTY` registered in `ENV_VARS`, `ALL_ENV_VARS`, and the config test
sample. `dependency_nonempty_requested()` reads `== Some("1")`, the same shape as
`dependency_assembly_requested()`.

## 2. Why the 25 cannot take the reduced path

`dependency_selection` seeds `bridge_reachability` from the tactic **and** its route-support files
and deliberately does **not** apply the SAT guard (its doc comment says a support file can reach the
general failure-classification phrase while needing only algebraic lemmas). The reduced assembler
must apply the guard. On the `half` route the support files reference `BRIDGE_FINISH_KEEP_TAC`,
whose closure is:

```
seed → phrase 67 BRIDGE_FINISH_KEEP_TAC
     → phrase 64 BRIDGE_CSAT_TAC
     → phrase 63 bridge_slice_retry
     → phrase 61 bridge_failure_class
     → phrase 60 bridge_math_failure_shape
```

Phrase 60's code (comments stripped) contains:

```ocaml
let bridge_math_failure_shape s =
  if bridge_failure_has_prefix "CSAT: cadical did not report UNSAT, exit 10" s
  ...
```

which trips the `["CSAT", "cadical", "BRIDGE_CSAT"]` guard. The same chain is present on the
`triple` route. Hence every one of the 25 flagged emissions prints:

```
ROUTE_REASON reason=dependency-assembly-nonempty-reduced-fallback kept=39 total=346 detail=solver-free bridge reached a SAT definition in phrase 60:
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=39 total=346
```

(`kept=47` for the `triple` tasks.) The flag therefore never emits a reduced answer for a
`NonEmpty` selection in this tree; it falls back to the existing full-bridge artefact.

## 3. Emission — 25 tasks, flag vs no flag

Recipe (arch-appropriate release binary; the 10 held-out rows carry
`--spent --spent-manifest research/telos032-heldout-spent.json`; `TEKMERION_DEPENDENCY_ASSEMBLY`
is unset in both runs):

```
<emit> --task <task> [--spent --spent-manifest <path>] --mode answer --out <file>
TEKMERION_DEPENDENCY_NONEMPTY=1 <emit> --task <task> [--spent ...] --mode answer --out <file>
```

All **50/50** emissions returned `rc=0`, non-zero bytes. `flag == no flag` is a byte comparison.

| task | held-out | kept | bytes (no flag) | sha256 (no flag) | bytes (flag) | sha256 (flag) | flag == no flag |
| --- | :---: | ---: | ---: | --- | ---: | --- | :---: |
| `arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` |  | 39 | 404895 | `de7ba1d1e51cabb180a114a97b86a60b06735b91acf7ad9a96f991cd9a768e52` | 404895 | `de7ba1d1e51cabb180a114a97b86a60b06735b91acf7ad9a96f991cd9a768e52` | OK |
| `arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | yes | 39 | 404903 | `6df0e9abbae2c1e28992111616418e9bb18ec2f7e88b1abbc52219221e29fbc0` | 404903 | `6df0e9abbae2c1e28992111616418e9bb18ec2f7e88b1abbc52219221e29fbc0` | OK |
| `arm.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` |  | 39 | 404902 | `c9423981ae6d09186ac8c015035f19cd84a16d29da613f416ea5722867bd7100` | 404902 | `c9423981ae6d09186ac8c015035f19cd84a16d29da613f416ea5722867bd7100` | OK |
| `arm.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` |  | 39 | 372788 | `106cc2c9f5307ba79438a0c1b1cc06627db5a0ee66bacd028b43ba1e7be4305a` | 372788 | `106cc2c9f5307ba79438a0c1b1cc06627db5a0ee66bacd028b43ba1e7be4305a` | OK |
| `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | yes | 39 | 404894 | `a49d25106d6bf9f804afdf116e67f6824c3715049a468d1635442cdc06f2ac55` | 404894 | `a49d25106d6bf9f804afdf116e67f6824c3715049a468d1635442cdc06f2ac55` | OK |
| `arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` |  | 47 | 402629 | `6bd9979f9e895e672d7daf71b7adbfb37acf48201a0706fa1ff537af472403c1` | 402629 | `6bd9979f9e895e672d7daf71b7adbfb37acf48201a0706fa1ff537af472403c1` | OK |
| `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | yes | 47 | 402623 | `89ade39de3d28dbf72eda6a2a6039fb02c55ad30a90d37bc4119c25fcac63f88` | 402623 | `89ade39de3d28dbf72eda6a2a6039fb02c55ad30a90d37bc4119c25fcac63f88` | OK |
| `arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` |  | 47 | 402644 | `469ed25815d8adacf3d6e251f0ca774095e963dd44294b1d9b5427ef2a914ab0` | 402644 | `469ed25815d8adacf3d6e251f0ca774095e963dd44294b1d9b5427ef2a914ab0` | OK |
| `arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` |  | 47 | 402656 | `728d8a4594e2a892e73b968a66269fa3d6b2a7b7a84a36a3bc874842ea9d8a5d` | 402656 | `728d8a4594e2a892e73b968a66269fa3d6b2a7b7a84a36a3bc874842ea9d8a5d` | OK |
| `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | yes | 47 | 402619 | `0352f1bd35d818458933ed6e44f71ab3254902b594f38e5e5f2a2469c4136edf` | 402619 | `0352f1bd35d818458933ed6e44f71ab3254902b594f38e5e5f2a2469c4136edf` | OK |
| `x86.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` |  | 39 | 372874 | `c7491d5f8fe5787906d883962f935c681e328868819767ea70b1450f7f8f4503` | 372874 | `c7491d5f8fe5787906d883962f935c681e328868819767ea70b1450f7f8f4503` | OK |
| `x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | yes | 39 | 372811 | `94fc5268e664a42531e9dc452deb16e4a1818f42015453e2dbaab226c952c7bd` | 372811 | `94fc5268e664a42531e9dc452deb16e4a1818f42015453e2dbaab226c952c7bd` | OK |
| `x86.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` |  | 39 | 372881 | `c073c06990802340a90a214d7bfcad9e3ca8b6baf507bd25102f5d5e9378b445` | 372881 | `c073c06990802340a90a214d7bfcad9e3ca8b6baf507bd25102f5d5e9378b445` | OK |
| `x86.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` |  | 39 | 372788 | `2b66d14827ab3e05f050348acaf94beab7fb8f4b808fa69f1dd19387e13281c7` | 372788 | `2b66d14827ab3e05f050348acaf94beab7fb8f4b808fa69f1dd19387e13281c7` | OK |
| `x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | yes | 39 | 372871 | `5eb9d1dfde34aea943d60ce2b45c31b05b40e0527f45921650891e33c1779fe0` | 372871 | `5eb9d1dfde34aea943d60ce2b45c31b05b40e0527f45921650891e33c1779fe0` | OK |
| `x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` |  | 47 | 370553 | `0d69e93e6d9d93ebf9bd7848eb29a3f7ffe6cd07daadb2c58f3e8709ec7bc314` | 370553 | `0d69e93e6d9d93ebf9bd7848eb29a3f7ffe6cd07daadb2c58f3e8709ec7bc314` | OK |
| `x86.bignum_triple_p256_alt.BIGNUM_TRIPLE_P256_ALT_CORRECT` |  | 47 | 370545 | `5bd8eec08e70bede528499aee8dc742bb3fca507c78134961dfb10aee349d89c` | 370545 | `5bd8eec08e70bede528499aee8dc742bb3fca507c78134961dfb10aee349d89c` | OK |
| `x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | yes | 47 | 370545 | `6c56d6ade259121bbcfb41d5e601bc7b43f0dfd5a8d228348825827fbe6ca30a` | 370545 | `6c56d6ade259121bbcfb41d5e601bc7b43f0dfd5a8d228348825827fbe6ca30a` | OK |
| `x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT` | yes | 47 | 370540 | `f25d1f62d7ca68215653e69aa25d4005b1375200c7879f269d6800580626acaf` | 370540 | `f25d1f62d7ca68215653e69aa25d4005b1375200c7879f269d6800580626acaf` | OK |
| `x86.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` |  | 47 | 370641 | `825a02c087ceb602ebe6c8c16ee345598e1bf7fcd985fac84722f58403c850e9` | 370641 | `825a02c087ceb602ebe6c8c16ee345598e1bf7fcd985fac84722f58403c850e9` | OK |
| `x86.bignum_triple_p384_alt.BIGNUM_TRIPLE_P384_ALT_CORRECT` |  | 47 | 370636 | `b0bdf9ed8ca5c723faa21698ceca5a270e89d8c49d228cee61d5a45c5db2374f` | 370636 | `b0bdf9ed8ca5c723faa21698ceca5a270e89d8c49d228cee61d5a45c5db2374f` | OK |
| `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` |  | 47 | 370602 | `4aac84532b1bd76fd503214d555ca34bde02a36275837c9d17607129a7666404` | 370602 | `4aac84532b1bd76fd503214d555ca34bde02a36275837c9d17607129a7666404` | OK |
| `x86.bignum_triple_p521_alt.BIGNUM_TRIPLE_P521_ALT_CORRECT` |  | 47 | 370602 | `7908ea3475c195bfa9878ae61f7ce0f95c73e125cdaf6393b41eb9a62ff46906` | 370602 | `7908ea3475c195bfa9878ae61f7ce0f95c73e125cdaf6393b41eb9a62ff46906` | OK |
| `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | yes | 47 | 370543 | `ce0646d1ffca05a551342495971a18c876d62cf2b52d24769b5fbb958f02c61c` | 370543 | `ce0646d1ffca05a551342495971a18c876d62cf2b52d24769b5fbb958f02c61c` | OK |
| `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | yes | 47 | 370538 | `5ceb42c628ce69c36798091d079b75b428f84a5e1e8e5f1675160d4a1ac40510` | 370538 | `5ceb42c628ce69c36798091d079b75b428f84a5e1e8e5f1675160d4a1ac40510` | OK |

The 25 flagless sizes/hashes reproduce the XCII.303 table exactly (full-bridge default).

## 4. Syntactic check

The 25 flagged answers were copied to `/tmp/nonempty/judge/<task>/answer.txt` and checked with
`combine-answer-and-setup.py`. Verbatim tail:

```
Loaded per-problem timeouts for 2622 problems from timeout-map.json
... 25 x "<task>: syntactic check PASSED" ...
eval-20261207_141623
cap.sh: group=4090554 rc=0 sampled_group_peak_rss_kb=388292 max_process_vmhwm_kb=204672
```

**25 PASSED, 0 FAILED.** Stamp **`eval-20261207_141623`**. No failure list (empty).

## 5. Official judge

Memory immediately before the run:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          58          52           0          15          67
Swap:            125          71          54
```

```
$ (cd .bench && ../tools/cap.sh --timeout 3600 12G -- bash run-answers.sh eval-20261207_141623 1)
... 25 x "Compiling" / 25 x "Running" ...
cap.sh: group=4093263 rc=0 sampled_group_peak_rss_kb=1467756 max_process_vmhwm_kb=1449704
```

**rc=0; no timeout.** `collect-verdicts.py eval-20261207_141623 /tmp/nonempty/verdicts.csv`:

```
SUMMARY,
OK,25
```

All 25 `<task>.judge.txt` files are the two bytes `OK` (this evaluator run writes `OK`, not the
spaced `O K` seen in XCII.302). **25 judged, 25 OK, 0 fail, 0 missing.**

## 6. Golden confirmation (default unchanged)

Flagless emission, `TEKMERION_DEPENDENCY_NONEMPTY` and `TEKMERION_DEPENDENCY_ASSEMBLY` unset:

| calibration | bytes | sha256 | expected |
| --- | ---: | --- | --- |
| ARM madd `arm.bignum_madd.BIGNUM_MADD_CORRECT` | 123653 | `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05` | OK |
| ARM add `arm.bignum_add.BIGNUM_ADD_CORRECT` | 29473 | `8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14` | OK |
| x86 add `x86.bignum_add.BIGNUM_ADD_CORRECT` | 25663 | `2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d` | OK |
| solver-free `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` (`--spent --spent-manifest research/receipts/spent-r4-arm.json`) | 178827 | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` | OK |

The last row exercises the untouched `inlined_answer_solver_free` path; its bytes match the frozen
held-out re-emission digest, so the helper refactor did not change established solver-free answers.
`inlined_answer_solver_free` and `solver_free_close_default` are unchanged in behaviour.

## 7. Validation

```
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.86s
cap.sh: group=7854 rc=0 sampled_group_peak_rss_kb=4938644 max_process_vmhwm_kb=1488884

$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 16.74s
cap.sh: group=11067 rc=0 sampled_group_peak_rss_kb=3082812 max_process_vmhwm_kb=1888692

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3600 12G -- cargo test --offline
test result: ok. ...   (183 `test result:` blocks, 1737 passed, 0 failed)
cap.sh: group=13120 rc=0 sampled_group_peak_rss_kb=2738368 max_process_vmhwm_kb=1527268

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.20s
cap.sh: group=27362 rc=0 sampled_group_peak_rss_kb=2464460 max_process_vmhwm_kb=818588
```

`cargo test`: **183 blocks, 1737 passed, 0 failed**, rc=0 (the trailing doc-test block has 1
ignored). Clippy **rc=0, 0 warnings**.

### 7.1 Re-freeze

The release binary changed, so `research/sealed/frozen.json` was stale and
`xcii228_sealed_freeze::the_freeze_is_deterministic` failed on first run. The previous freeze is
preserved as `research/sealed/frozen-superseded-9b6e55d.json`; re-frozen and verified byte-identical
across two runs:

```
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/nonempty/frozen_check.json
$ cmp research/sealed/frozen.json /tmp/nonempty/frozen_check.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

New pins: `emit` 5346904 B `4787030171f8ae0529bd1e52ae15127af9070f8dab819095a768db0500d65f73`,
`emit_x86` 5198344 B `9665235773a2e71601243381b77740c0385773cabcef4bbb3ddd53184167d541`.
`manifest_sha256` unchanged (`4437f90f…`). This is a byte pin only, not an egress guarantee;
no sealed target ran under it.

## 8. Scope and decision

- **Negative result, reported as such.** The corrected kept set (39/47) is **not** a solver-free
  set: it necessarily includes the general failure-classification stack, whose code names CSAT.
  The route-support-aware reduced assembler therefore refuses on all 25 and falls back to the full
  bridge. Flagged bytes equal flagless bytes for 25/25. After the final (minimal-source) rebuild the
  25 emissions were re-emitted and compared with the exact files the judge saw: **25/25 identical**,
  so the syntactic and judge verdicts stand for the committed binary.
- **Default unchanged.** `TEKMERION_DEPENDENCY_NONEMPTY` is off by default; with it unset,
  `NonEmpty` → full bridge, `Empty` → reduced, `Refused` → full bridge, exactly as at `9b6e55d`.
  The published goldens above are unchanged.
- **Coverage stays 254/898.** The 25 tasks already count as covered via the full bridge; this
  experiment changes no coverage.
- **Follow-up (proposed XCII.313):** to actually reduce these 25, the failure-classification
  subgraph (`bridge_failure_*`, `bridge_slice_retry`, `BRIDGE_CSAT_TAC`) would have to be pruned
  or made name-neutral in the reduced answer, or the selector would have to prove that phrase 60 is
  unreachable at run time on the `half`/`triple` routes. That is a library change, not a switch.

## 9. Reproduce

```
$ tools/cap.sh 12G -- cargo build --release --offline
$ <emit> --task <task> [--spent --spent-manifest research/telos032-heldout-spent.json] --mode answer --out /tmp/nonempty/default/<task>.answer
$ TEKMERION_DEPENDENCY_NONEMPTY=1 <emit> --task <task> [--spent ...] --mode answer --out /tmp/nonempty/flagged/<task>.answer
    # -> ROUTE_REASON reason=dependency-assembly-nonempty-reduced-fallback ... phrase 60
    #    ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=39|47 total=346
$ cp /tmp/nonempty/flagged/<task>.answer /tmp/nonempty/judge/<task>/answer.txt
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/nonempty/judge 1)
    # stamp eval-20261207_141623, 25 PASSED
$ (cd .bench && ../tools/cap.sh --timeout 3600 12G -- bash run-answers.sh eval-20261207_141623 1)
$ (cd .bench && python3 collect-verdicts.py eval-20261207_141623 /tmp/nonempty/verdicts.csv)
    # SUMMARY, OK,25
```

## 10. Artefacts

- `src/tools/emit.rs` — `inlined_answer_solver_free_with_route_support`, helper,
  `DEPENDENCY_NONEMPTY_ENV`, `dependency_nonempty_requested`, `assemble_judged_answer` branch.
- `src/tools/config.rs` — env registration.
- `research/sealed/frozen.json` — re-freeze; `research/sealed/frozen-superseded-9b6e55d.json`.
- `research/receipts/xcii312-nonempty-reduced.md` — this receipt.
