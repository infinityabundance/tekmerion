# RV.27 — Stage-by-stage diagnostic harness

Scope: one certificate file at a time, every acceptance stage reported
independently (`ok` / `refused` / `not attempted`), so compatibility gaps are
discovered by execution. The diagnostic is **not** on the verdict path; the
oracle remains `native::check`.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch `staging`, base commit `c874dec`
- Rust 2021, `cargo --offline`, no new dependencies
- Harness: `src/tools/refcheck.rs` (library, `pub fn diagnose(&Path) -> Report`),
  `src/bin/refcheck.rs` (`refcheck <cert> [--rehash]`),
  `tests/refcheck.rs`
- Host: `free -g` before the runs: 125 GB total, 53 GB free, 68 GB available
  (cap 12 G per process; no proof build was run).

Stages, in order: `read`, `parse`, `digests`, `cnf`, `encoding`,
`lrat_grammar`, `lrat_accept`, `root`, `result`.

## 1. Fixtures — verbatim

```
$ tools/cap.sh 12G -- cargo run --offline --bin refcheck -- tests/fixtures/native/add_comm_8.cert
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.01s
     Running `target/debug/refcheck tests/fixtures/native/add_comm_8.cert`
refcheck: tests/fixtures/native/add_comm_8.cert
stage        | outcome | detail                                                                                                                                          | ms
------------ | ------- | ----------------------------------------------------------------------------------------------------------------------------------------------- | -----
read         | ok      | 27209 bytes sha256=5588fc0294cdb346fffb477b70c955518eee3cc1a9e5ada6c5ff2afa471ed2fe                                                             | 0.445
parse        | ok      | theorem step 0, 1 step(s), 2 blob(s)                                                                                                            | 1.056
digests      | ok      | 2 blob(s) match their declared digest and length                                                                                                | 0.469
cnf          | ok      | num_vars=121 clause_count=370                                                                                                                   | 0.236
encoding     | ok      | re-encoded canonical DIMACS matches the blob byte for byte (121 variables, 370 clauses)                                                         | 0.166
lrat_grammar | ok      | grammar accepted; 25 annotated deletion record(s); 183 addition(s)                                                                              | 1.039
lrat_accept  | ok      | RUP refutation accepted: 183 addition(s), 29 deletion(s), 1454 hint(s), max clause id 553                                                       | 0.001
root         | ok      | theorem step 0 returns its own conclusion                                                                                                       | 1.285
result       | ok      | (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x))) [41f6be858771cacfc227a079c45c28fff5cb273c1211bc087e123323f39f89fb] | 0.003

blobs:
  cnf declared=6ce66dc51f9ac345e1cbdb15fef3acca33a039af2b7c608a45a7b09d9208980e computed=6ce66dc51f9ac345e1cbdb15fef3acca33a039af2b7c608a45a7b09d9208980e length=4247/4247 ok
  lrat declared=d0d808b2bcc9faff5c493fdcf526f3173ef26d4bbc5ae08299d287969b372ce6 computed=d0d808b2bcc9faff5c493fdcf526f3173ef26d4bbc5ae08299d287969b372ce6 length=9146/9146 ok
annotated_deletions: 25
verdict: ACCEPTED
cap.sh: group=3661520 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

```
$ tools/cap.sh 12G -- cargo run --offline --bin refcheck -- tests/fixtures/native/sub_add_64.cert
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
     Running `target/debug/refcheck tests/fixtures/native/sub_add_64.cert`
refcheck: tests/fixtures/native/sub_add_64.cert
stage        | outcome | detail                                                                                                                                                 | ms
------------ | ------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ | ------
read         | ok      | 231932 bytes sha256=cd107618ddc32644c074f23ed7cfd1d0eba28ef2c348a45f63ca5519cad136c5                                                                   | 3.435
parse        | ok      | theorem step 0, 1 step(s), 2 blob(s)                                                                                                                   | 7.834
digests      | ok      | 2 blob(s) match their declared digest and length                                                                                                       | 4.019
cnf          | ok      | num_vars=1018 clause_count=3117                                                                                                                        | 2.183
encoding     | ok      | re-encoded canonical DIMACS matches the blob byte for byte (1018 variables, 3117 clauses)                                                              | 1.266
lrat_grammar | ok      | grammar accepted; 196 annotated deletion record(s); 1055 addition(s)                                                                                   | 7.529
lrat_accept  | ok      | RUP refutation accepted: 1055 addition(s), 199 deletion(s), 9549 hint(s), max clause id 4172                                                           | 0.001
root         | ok      | theorem step 0 returns its own conclusion                                                                                                              | 10.562
result       | ok      | (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x)) [7c4653d3e3b63525644ca8d1e01688058c63f338b982769fb1a67ff297113854] | 0.005

blobs:
  cnf declared=16e801a06bed58daa5c56cb1c650757b3ca2beb096483fbafbdef6b89af46917 computed=16e801a06bed58daa5c56cb1c650757b3ca2beb096483fbafbdef6b89af46917 length=42928/42928 ok
  lrat declared=533cf103beca2d46919412a24bb54ab7271c62aa85f06c7c5205f9b1e04bd881 computed=533cf103beca2d46919412a24bb54ab7271c62aa85f06c7c5205f9b1e04bd881 length=72822/72822 ok
annotated_deletions: 196
verdict: ACCEPTED
cap.sh: group=3661580 rc=0 sampled_group_peak_rss_kb=4392 max_process_vmhwm_kb=4752
```

Both exit 0. **Every stage is `ok` on both fixtures in the Rust pipeline**, so
there is no compatibility gap to record for the production checker on these
fixtures. The CNF is the Rust encoder's output by construction and stage 5
confirms it byte for byte, independently of the certificate's claim.

Measured annotated-deletion counts (`<id> d <ids> 0` records, counted in the
decoded LRAT payload): **25** in `add_comm_8` and **196** in `sub_add_64`. This
matches the review's numbers. The `lrat_accept` deletion totals (29 and 199) are
deleted **clause ids**, not records; one annotated record may delete several ids.

## 2. Control A — `--rehash` (valid digests, logical refusal)

The tool changes one antecedent of the empty-clause derivation to clause id 1
(a ternary clause, hence not unit under the empty assignment), recomputes the
LRAT blob digest and the step's declared digest, and re-renders the certificate.

```
$ tools/cap.sh 12G -- cargo run --offline --bin refcheck -- --rehash tests/fixtures/native/add_comm_8.cert
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.01s
     Running `target/debug/refcheck --rehash tests/fixtures/native/add_comm_8.cert`
refcheck --rehash: tests/fixtures/native/add_comm_8.cert (LRAT antecedent changed; blob and declared digests recomputed)
control file: /tmp/tekmerion-refcheck-3661724-1796076196653813335.cert
stage        | outcome       | detail                                                                                                     | ms
------------ | ------------- | ---------------------------------------------------------------------------------------------------------- | -----
read         | ok            | 27205 bytes sha256=9080e1225173349658f205ec0a8d54fd89cc68264e53a8fcc6bfe7d432d32962                        | 0.409
parse        | ok            | theorem step 0, 1 step(s), 2 blob(s)                                                                       | 1.722
digests      | ok            | 2 blob(s) match their declared digest and length                                                           | 0.743
cnf          | ok            | num_vars=121 clause_count=370                                                                              | 0.424
encoding     | ok            | re-encoded canonical DIMACS matches the blob byte for byte (121 variables, 370 clauses)                    | 0.291
lrat_grammar | ok            | grammar accepted; 25 annotated deletion record(s); refusal is logical: R-L09: line 208: hint 1 is not unit | 1.513
lrat_accept  | refused       | logical refusal: R-L09: line 208: hint 1 is not unit                                                       | 0.001
root         | not attempted | not attempted: lrat_accept refused                                                                         | 0.000
result       | not attempted | not attempted: lrat_accept refused                                                                         | 0.000

blobs:
  cnf declared=6ce66dc51f9ac345e1cbdb15fef3acca33a039af2b7c608a45a7b09d9208980e computed=6ce66dc51f9ac345e1cbdb15fef3acca33a039af2b7c608a45a7b09d9208980e length=4247/4247 ok
  lrat declared=5fa0a078f22839f3d7106bc4ff8361ff3626dc38549f8f486309f44f08b897c4 computed=5fa0a078f22839f3d7106bc4ff8361ff3626dc38549f8f486309f44f08b897c4 length=9144/9144 ok
annotated_deletions: 25
verdict: REFUSED AT lrat_accept
control: digests=ok lrat_accept=refused (the refusal is logical, not a hash mismatch)
cap.sh: group=3661724 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Exit 1, as specified: the diagnosed certificate is refused. The control itself
passes: **`digests` is `ok`** (declared = recomputed for both blobs) and the
refusal lands at `lrat_accept` with a logical reason, so it cannot be explained
away as a hash mismatch.

## 3. Control B — truncated certificate

Created outside the repository and not committed:

```
head -c 13604 tests/fixtures/native/add_comm_8.cert > /tmp/rv27-truncated.cert
```

```
$ tools/cap.sh 12G -- cargo run --offline --bin refcheck -- /tmp/rv27-truncated.cert
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
     Running `target/debug/refcheck /tmp/rv27-truncated.cert`
refcheck: /tmp/rv27-truncated.cert
stage        | outcome       | detail                                                                              | ms
------------ | ------------- | ----------------------------------------------------------------------------------- | -----
read         | ok            | 13604 bytes sha256=2a27b311f0e4fde629799c7e3d45a5ca5aba72322dd82fa2afec32b1eedfbafe | 0.222
parse        | refused       | R-N22: certificate is truncated                                                     | 0.003
digests      | not attempted | not attempted: parse refused                                                        | 0.000
cnf          | not attempted | not attempted: parse refused                                                        | 0.000
encoding     | not attempted | not attempted: parse refused                                                        | 0.000
lrat_grammar | not attempted | not attempted: parse refused                                                        | 0.000
lrat_accept  | not attempted | not attempted: parse refused                                                        | 0.000
root         | not attempted | not attempted: parse refused                                                        | 0.000
result       | not attempted | not attempted: parse refused                                                        | 0.000

blobs: none
annotated_deletions: n/a
verdict: REFUSED AT parse
cap.sh: group=3661792 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

## 4. Control C — one flipped hex digit in a declared digest

Created outside the repository: the `blob cnf` record's declared digest had its
first digit changed from `6` to `7`, leaving every other byte untouched.

```
$ tools/cap.sh 12G -- cargo run --offline --bin refcheck -- /tmp/rv27-flip.cert
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
     Running `target/debug/refcheck /tmp/rv27-flip.cert`
refcheck: /tmp/rv27-flip.cert
stage        | outcome       | detail                                                                                                                                                                      | ms
------------ | ------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -----
read         | ok            | 27209 bytes sha256=ad1bf9828dd846ec11d6d27fafaf90f3265f1502653aaa16a140c6ff308f0d48                                                                                         | 0.442
parse        | ok            | container grammar accepted; blob identity is judged at the digests stage (R-N33: blob digest mismatch for 7ce66dc51f9ac345e1cbdb15fef3acca33a039af2b7c608a45a7b09d9208980e) | 1.599
digests      | refused       | blob cnf: declared digest 7ce66dc51f9ac345e1cbdb15fef3acca33a039af2b7c608a45a7b09d9208980e but recomputed 6ce66dc51f9ac345e1cbdb15fef3acca33a039af2b7c608a45a7b09d9208980e  | 0.458
cnf          | not attempted | not attempted: digests refused                                                                                                                                              | 0.000
encoding     | not attempted | not attempted: digests refused                                                                                                                                              | 0.000
lrat_grammar | not attempted | not attempted: digests refused                                                                                                                                              | 0.000
lrat_accept  | not attempted | not attempted: digests refused                                                                                                                                              | 0.000
root         | not attempted | not attempted: digests refused                                                                                                                                              | 0.000
result       | not attempted | not attempted: digests refused                                                                                                                                              | 0.000

blobs:
  cnf declared=7ce66dc51f9ac345e1cbdb15fef3acca33a039af2b7c608a45a7b09d9208980e computed=6ce66dc51f9ac345e1cbdb15fef3acca33a039af2b7c608a45a7b09d9208980e length=4247/4247 REFUSED
  lrat declared=d0d808b2bcc9faff5c493fdcf526f3173ef26d4bbc5ae08299d287969b372ce6 computed=d0d808b2bcc9faff5c493fdcf526f3173ef26d4bbc5ae08299d287969b372ce6 length=9146/9146 ok
annotated_deletions: n/a
verdict: REFUSED AT digests
cap.sh: group=3661828 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

The `parse` row is `ok` by the one deliberate re-attribution documented in the
module: `Certificate::parse` verifies blob identity inline and refuses with
`R-N33`, so the harness re-parses with the declared digests/lengths normalised to
the recomputed values; only if *that* text parses is the grammar reported `ok`.
The refusal is then reported where it belongs, at `digests`. No stage is
weakened: the certificate is still refused, and the per-blob row carries the
exact declared and recomputed digest.

## 5. Tests — verbatim

`tests/refcheck.rs` asserts the current stage outcomes so the gap list cannot
regress silently.

```
$ tools/cap.sh 12G -- cargo test --offline --test refcheck
   Compiling tekmerion v0.3.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 9.66s
     Running tests/refcheck.rs (target/debug/deps/refcheck-1f74e7f4786cccc4)

running 5 tests
test truncated_certificate_refuses_at_parse ... ok
test flipped_declared_digest_refuses_at_digests ... ok
test rehash_control_refuses_at_lrat_accept_with_matching_digests ... ok
test both_fixtures_are_accepted_at_every_stage ... ok
test annotated_deletion_counts_are_measured_not_assumed ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=3657270 rc=0 sampled_group_peak_rss_kb=2954616 max_process_vmhwm_kb=1658844
```

```
$ cargo fmt --check
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.3.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.05s
cap.sh: group=3660044 rc=0 sampled_group_peak_rss_kb=2207380 max_process_vmhwm_kb=553696
```

Both exit 0.

## 6. Stage status of the Lean model

This section is about the **model** (`verification/tnps/Ale04.lean:checkStr`),
not about the Rust pipeline above. The two are never conflated: the Rust
pipeline accepts both fixtures today (section 1), and the model does not.
**The Lean development was not built or executed in this task**; what follows is
read from the source and is not an executed transcript.

`checkStr s = (parseCert s).bind buildSteps |>.bind theoremStep |>.map …`, with
acceptance decided by `checkedB` (`Ale04.lean:1586–1592`). Its stages map onto
the harness as follows:

| harness stage | model analogue | status today |
| --- | --- | --- |
| `read` | none — input is `G2.Str`, a list of characters; no file I/O in the model | n/a |
| `parse` (container) | `G2More.parseCert`; same magic line and canonical rendering (`G2More.lean:1439`, `renderCert`/`parseCert`) | the container grammar is modelled; but `checkStr` also calls `buildSteps`, which decodes both blobs |
| `digests` | blob identity in the container parser; production hashing implemented in RV.21 (`Sha256.lean`, `G2More.digestBytes`) | previous evidence (`TODO.md` §LXXIX.1, `research/receipts/rv21-sha256.md`) records that all four fixture digests match by execution; not re-run here |
| `cnf` | `decCnfBlob` / `G2More.parseCnf` on canonical DIMACS (`Ale04.lean:857–858`) | modelled; not exercised in this task |
| `encoding` | `bitblastB` requires `cnf = Cert.blast concl` (`Ale04.lean:1448–1452`) | **fails**: the fixture CNF is `src/native/bitblast.rs`'s output (interning, sequential fresh numbering, constant folding, clause order), not `Cert.blast`'s. RV.24 is open (`TODO.md:8955–8958`, `TODO.md:8979–8981`) |
| `lrat_grammar` | `buildSteps` → `decLratBlob` → `G2.parseFile` (`Ale04.lean:851–886`); `G2.parseRecord` dispatches only on a leading `d` (`G2.lean:57–63`) | **fails first, in practice**: `<id> d <ids> 0` is parsed as an addition and refused. The payloads contain 25 and 196 such records. RV.25 is open (`TODO.md:8997–9003`) |
| `lrat_accept` | `runHA` / `HAccepted`, reached only after `buildSteps` | not reached |
| `root` | `theoremStep`; `checkStr_bound` binds the returned term to the theorem step (`Ale04.lean:1609–1625`) | not reached |
| `result` | `conclOf ts` | not reached |

Ordering of the two gaps matters for scheduling but not for the conclusion:

- As written, `checkStr` returns `none` inside `buildSteps` because
  `decLratBlob` fails on the first annotated deletion; that is the model's
  analogue of harness stage 6 (`lrat_grammar`).
- Fixing only RV.25 (annotated deletions) does not make the fixtures accepted:
  `bitblastB` would then compare the attached CNF with `Cert.blast concl` and
  fail, which is harness stage 5 (`encoding`) and is RV.24.
- RV.20 ("accept a real committed certificate") therefore still needs **both**
  RV.25 and RV.24 (or RV.32 translation validation), and its acceptance criterion
  must be checked at every harness stage, not just "`checkStr` returns some".

For contrast, the production pipeline's stage 6 accepts annotated deletions by
construction (`src/native/lrat.rs:188–196`), which is why the fixtures reach
`lrat_accept` and `ACCEPTED` in section 1.

## 7. Files

- `src/tools/refcheck.rs` — `diagnose`, `Report`, `Stage`, `Outcome`,
  `BlobCheck`, `rehash_lrat`, `count_annotated_deletions`; two unit tests.
- `src/tools/mod.rs` — `pub mod refcheck;`.
- `src/bin/refcheck.rs` — the fixed-width table, `--rehash` control driver.
- `tests/refcheck.rs` — five assertions on the current outcomes.
- `research/receipts/rv27-stage-diagnostic.md` — this receipt.

No file under `src/native/**`, `Cargo.*`, `tools/`, `.bench/`, `TODO.md` or the
Lean tree was modified.
