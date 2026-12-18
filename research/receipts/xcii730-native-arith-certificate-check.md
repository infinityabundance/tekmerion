# XCII.730 — T11.116.8 native exact checking for scaled linear arithmetic certificates

Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, verified dispatch
HEAD `2af8bf8e` (`2af8bf8e6aaff3d939b420252495d7da3a85753a`).  Task
**T11.116.8 (P0)**: for pure-arithmetic obligations (linear/telescoping) add an
independently checked native/certificate path with a canonical format, exact
verification and no authority bypass, positive/negative/adversarial tests, and
a comparison to the existing path on a real committed instance.

- Implementation commit: `9a899dde`
  (`9a899dded0c26b304b52cb1e33355155f23ffba2`)
- Branch: `staging`
- Task: T11.116.8 (P0), under decision 0010 (`16G` heavy cap)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.8,
  `src/tools/arith_derive/linear_certificate.rs`,
  `src/tools/arith_derive/compact_certificate.rs`, `tools/bridge.ml`,
  `tools/bridge_fwd_mont.ml`, `tools/bridge_cmul.ml`, XCII.600/708/729.

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=9a899dded0c26b304b52cb1e33355155f23ffba2 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added a standalone Rust exact checker prototype
(`tools/native_arith_check.rs`, 9 built-in Rust tests) for the scaled linear
identity form `D * target = sum_i mu_i * fact_i` already produced by
`linear_certificate.rs` and rendered into HOL, with a strict canonical ASCII
format, payload SHA-256 binding, canonical round-trip validation and exact
rational replay over arbitrary-precision integers: the committed real instance
`research/fixtures/native-arith/montmul_n4.cert` (124 facts, 116 nonzero
coefficients, 224 atoms, `scale=1`, 21,944 payload bytes) verifies in median
1.9064 ms per CLI subprocess (n=200) versus the existing Rust find certificate
search at median 18.0287 ms (n=30) on the same committed fixture; 10 new Python
tests (plus 9 Rust unit tests) pass, covering wrong coefficient, missing
term/fact, wrong scale, tampered digest/format, malformed input and
digest-resealed false identities; no `src/**` change, so no refreeze/identity
protocol applies; no human proof access (exposure log 0); no coverage,
reserve, kernel-speedup or G3-proved-checker claim.

## 2. Files added/changed (implementation commit `9a899dde`)

Digests are `sha256sum` outputs on the committed implementation tree:

| path | role | sha256 |
|---|---|---|
| `tools/native_arith_check.rs` | standalone exact checker prototype, canonical format, SHA-256, parser, verifier, CLI and 9 Rust tests (includes `src/tools/arith_derive/exact_int.rs` read-only via `#[path]`) | `b5e8bf77ee295706dfceb859a30d8bef08909f3ea6ee1499a7fee562307562fe` |
| `tests/test_native_arith_check.py` | 10 deterministic tests: compile/run Rust tests and CLI positive/negative/adversarial checks on the committed fixture | `328dfc0d27aa78249c51377c616baaf2bb912a2b40f775c907a8437e9aa26493` |
| `research/fixtures/native-arith/montmul_n4.cert` | committed canonical certificate for the width-4 Montgomery-multiply linear system fixture, 22,023 B | `33e004aff18a04e61dcae6198c2be7cd9e2a5b569094b969ca5a2c1f51f1932e` |
| `research/fixtures/native-arith/README.md` | fixture provenance and canonical grammar note | `a42a5bbf6d7053e729ffbc91a8722fe02701aed797ceea4442cde0e2f3c1a63d` |

No `src/**` file changed (no refreeze/identity protocol triggered):

```text
$ git --no-pager diff --name-only 2af8bf8e 9a899dde -- src | wc -l
0
$ git --no-pager diff --name-only 2af8bf8e 9a899dde -- src research/sealed/frozen.json research/sealed/sealed-clean | wc -l
0
```

Frozen sealed-clean manifests/metas and `research/sealed/frozen.json` were
verified unchanged without rebuilding:

```text
arm: manifest_sha256=6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e freeze_digest=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01 recorded=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01 freeze_ok=True meta_pins_ok=yes
x86: manifest_sha256=e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e freeze_digest=df2c5b8a42039e0a98bb7ee074ff074329daf5ed8916293989973ebb40e740bc recorded=df2c5b8a42039e0a98bb7ee074ff074329daf5ed8916293989973ebb40e740bc freeze_ok=True meta_pins_ok=yes
sealed/frozen.json manifest_sha256=4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
```

`src/tools/arith_derive/exact_int.rs` (`2f28da17d4d21756b79b346a5a4577b09f0de3965364b1811cd1d8bd8ccce761`)
and `src/tools/arith_derive/linear_certificate.rs`
(`f52c40a8f434c95c6dbc0cb4edd78129197d6718b78cf8c8f57866d31cfa6e0f`) were
read only; neither changed.

## 3. Certificate format, checker and trust boundary

The certificate is canonical LF-only ASCII with a final newline and exactly
this order:

```text
tekmerion-native-arith-cert/v1
claim=scaled-linear-identity
scale=<positive decimal integer, no leading sign/zero>
target <const-rat> [<atom>=<rat> ...]
fact=f0 <const-rat> [<atom>=<rat> ...]
fact=f1 ...
coeff=f0 <signed decimal integer>
coeff=f1 ...
digest=sha256:<64 lowercase hex>
```

Rules enforced by the strict parser: no CR, blank lines, tabs, double spaces or
extra lines; fact ids must be contiguous `f0..f{n-1}` with at least one fact;
coefficient lines must name every fact in order; atoms must match
`[A-Za-z_][A-Za-z0-9_]*` (length ≤ 128), be strictly ascending with no
duplicates and carry no zero terms; every rational token must be reduced
`num/den` with positive denominator and canonical spelling (`0/1` for zero, no
leading zeros, no `+`, no `-0`); integers must be canonical decimal.  The
payload is everything before the `digest` line including its trailing newline;
the declared SHA-256 must equal the recomputed digest, and the parsed fields
must round-trip byte-for-byte to the canonical payload.

Verification then replays the identity exactly, with no floating point, width
limit, solver call or HOL tactic replay: parse each form to a rational constant
plus sorted nonzero atom terms; compute `lhs = scale * target` and
`rhs = sum_i coeff_i * fact_i`; require exact rational equality of the constant
and every atom coefficient (the first difference is reported with
`identity_mismatch: term <name>: lhs=<...> rhs=<...>`).  Typed refusals are
`unsupported_header`, `unsupported_claim`, `malformed`, `non_canonical`,
`digest_mismatch`, `identity_mismatch` and `io_error`.  A valid digest is never
sufficient: a resealed wrong coefficient, missing term/fact, wrong scale or
false identity still fails the exact replay.

**Trust boundary.**  This is a standalone prototype under `tools/`, not a
G3-proved checker and not wired onto the kernel verdict path.  Its parser,
canonicalization, digest and identity replay are independent of
`linear_certificate.rs` search and of HOL, but exact integer arithmetic uses
the repository's `exact_int.rs` read-only at compile time (331 lines, arbitrary
precision, no wrapping path).  A bug in that arithmetic module or in this
checker would affect acceptance; no soundness beyond exact verification of a
supplied canonical certificate is claimed.  SHA-256 binds bytes against
corruption/tampering; it is not a signature, so a writer able to rewrite a
certificate and reseal it still faces the exact replay.

## 4. Real committed instance and comparison to the existing path

The committed certificate is for the width-4 Montgomery-multiply linear system
fixture `montmul_system(4)` in `src/tools/arith_derive/linear_certificate.rs`
(same fixture as
`the_montmul_product_reduction_telescope_is_an_integer_certificate`).  A
temporary `rustc` harness (kept outside the tree under `.bench/t1111168/`,
including the committed `exact_int.rs` and `linear_certificate.rs` read-only)
reproduced that fixture, called `find_certificate`, and serialized the returned
denominator/lambda; the payload was sealed with SHA-256 and committed.

Verbatim checker output on the committed fixture:

```text
$ .bench/t1111168/native_arith_check verify research/fixtures/native-arith/montmul_n4.cert
VERIFIED kind=scaled-linear-identity facts=124 nonzero_coeffs=116 atoms=224 scale=1 payload_bytes=21944 digest=91d1a1b3dcebce31f5d17b010b1a90f247dcc5ec75e3b28defaff359c4da8ec0
cap.sh: group=1230321 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
```

The existing path is: `linear_certificate::find_certificate` performs sparse
exact rational elimination to find `lambda`, scales by `D`, and
`render_scaled_certificate` / `render_conclusion_step` render the ring identity
and `EQ_MULT_LCANCEL` step that the HOL bridge replays
(`tools/bridge.ml` linear certificate route uses its proof constructors plus
`INT_POLY_CONV'`; other bridges use `REAL_RING`).  The native checker instead
accepts a supplied certificate and replays only the exact identity.

Measured on the same committed width-4 fixture (`.bench/t1111168/measure.json`,
all commands under `tools/cap.sh`):

| measurement | n | min ms | median ms | mean ms | p95 ms | max ms |
|---|---:|---:|---:|---:|---:|---:|
| native checker CLI `verify` subprocess | 200 | 1.8295 | 1.9064 | 1.9161 | 2.0223 | 2.2876 |
| existing `find_certificate` in process | 30 | 17.5517 | 18.0287 | 18.1137 | 18.7136 | 19.0276 |
| existing exact reconstruction check in process | 30 | 1.6790 | 1.7371 | 1.7748 | 1.9165 | 2.0955 |

Scope of comparison: the existing finder performs the search (18.0 ms median)
and the reconstruction table is its own replay check; the native checker skips
the search and verifies the committed certificate in 1.91 ms including process
launch.  The canonical certificate (22,023 B; payload 21,944 B) is larger than
the rendered ring term (10,080 B) measured in the same harness — an explicit
size cost of listing the forms.  No HOL process or kernel replay was run for
this task, so these are isolated tool timings, not a HOL/kernel speedup claim.

## 5. Tests and negative/adversarial evidence

Rust built-in tests (`rustc --test`, 9 passed) cover SHA-256 NIST vectors,
positive scaled certificates (including the XCII.600 two-fact `D=2, mu=(1,0)`
fixture), wrong coefficient/scale/term with recomputed digest, missing
coefficient line, tampered digest/body, and 20 malformed/non-canonical cases.

Python tests (10 passed) compile the tool, run the Rust tests, verify the
committed fixture and cross-check its digest with Python `hashlib`, exercise
canonicalize round-trip/refusal, and run CLI adversarial cases: wrong
coefficient, wrong scale, zero scale, dropped fact term, dropped coefficient
line, tampered digest, body tamper, wrong header/claim, CRLF, missing trailing
newline, blank line, extra line, uppercase digest, unsorted atoms,
non-sequential fact, unknown coefficient fact, leading-zero/negative-zero/plus
coefficient, unreduced rational, zero term, double space/tab, resealed false
identities (constant, coefficient, target term), and missing file.  Every
negative case asserts non-zero exit and a named `REFUSED` reason.

Actual test outputs:

```text
$ python3 -m unittest tests.test_native_arith_check -v
test_canonicalize_roundtrip ... ok
test_committed_montmul_fixture_verifies ... ok
test_malformed_and_adversarial_format_refused ... ok
test_missing_fact_or_term_refused ... ok
test_missing_file_refused ... ok
test_no_identity_bypass_with_valid_digest ... ok
test_rust_unit_tests_pass ... ok
test_tampered_digest_and_body_refused ... ok
test_wrong_coefficient_refused_after_digest_reseal ... ok
test_wrong_scale_refused_after_digest_reseal ... ok
----------------------------------------------------------------------
Ran 10 tests in 0.823s

OK
cap.sh: group=1234183 rc=0 sampled_group_peak_rss_kb=266160 max_process_vmhwm_kb=255688 elapsed_s=0.863

$ python3 -m unittest discover -s tests -p 'test_*.py'
Ran 270 tests in 27.436s

OK (skipped=1)
cap.sh: group=1234392 rc=0 sampled_group_peak_rss_kb=266816 max_process_vmhwm_kb=255948 elapsed_s=27.505
```

## 6. Resource record, proof access, lint and dashboard

`free -g` before the work: total 125, free 10, buff/cache 52, available 64 GiB
(≥ 3 × 16 GiB = 48 GiB); `df -BG /mnt/1tb_kingston` available 101 GiB.  Every
compile, fixture generation, measurement, test and full discovery ran through
`tools/cap.sh ... 16G`, one heavy process at a time; no cap fired.  The final
ledger (`.bench/t1111168/sessions.jsonl`) recorded 3 capped sessions
(measurement 1.052 s, targeted tests 0.863 s, full discovery 27.505 s), all
`rc=0`.

Proof access/exposure (§4/§7):

```text
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ python3 tools/proof_access.py status
{"content_read": false, "counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
```

No file under `.bench/s2n-bignum/*/proofs`, `.bench/ml_files` or
`.bench/toplevel-*` was read, listed or used; no HOL run was performed.

Pre-commit checks (actual; receipt_lint and dashboard check on the staged
receipt/TODO/dashboard tree):

```text
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  ...
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=49 measured_kernel_sessions=2646 measured_elapsed_s=104538.838 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
```

As in XCII.724/XCII.725, the marginal-cost refresh is a separate follow-up
commit after this receipt/TODO commit: `tools/marginal_cost.py` rewrites
`research/axis-a/marginal-cost.{json,md}` from committed `HEAD`, then
`tools/marginal_cost.py --check` is re-run and the working tree left clean.

Blob-size check over the implementation, fixture, receipt and TODO paths
(all below the 8,388,608-byte limit; the largest is `TODO.md`):

```text
$ { git diff --name-only 2af8bf8e 9a899dde; git diff --cached --name-only; } | sort -u > /tmp/t1111168_paths.txt
$ git ls-files -s -- $(cat /tmp/t1111168_paths.txt) | while read mode sha stage path; do printf '%s %s\n' "$(git cat-file -s "$sha")" "$path"; done | sort -rn | head -15
1964095 TODO.md
67223 research/dashboard.json
41143 research/DASHBOARD.md
36964 tools/native_arith_check.rs
22023 research/fixtures/native-arith/montmul_n4.cert
16066 research/receipts/xcii730-native-arith-certificate-check.md
11585 tests/test_native_arith_check.py
1494 research/fixtures/native-arith/README.md
```

Max blob size 1,964,095 bytes (`TODO.md`) < 8,388,608 bytes limit (the
receipt size grows slightly by this appended verbatim output and remains far
below the limit).

## 7. Honest limits and follow-ups

- **Prototype, not G3-proved and not on the verdict path.**  The checker is
  standalone under `tools/`, uses `exact_int.rs` read-only for big integers,
  and is not wired into `sealed_clean_capture.py`, the fork server, the Rust
  emitter or HOL.  No G3 soundness proof of the checker or `exact_int.rs` is
  claimed.
- **Only scaled linear identities are covered.**  Range/bound and LRAT-shaped
  obligations are not implemented here; the existing
  `compact_certificate.rs`/`lrat_trim.rs` paths were not replaced or modified.
- **Timing scope.**  Measured timings are isolated tool/subprocess timings on
  one committed fixture; no HOL kernel replay was run and no wall-time speedup
  over the HOL bridge is claimed.  The certificate is larger in bytes than the
  rendered ring term.
- **Digest boundary.**  SHA-256 detects tampering/corruption of certificate
  bytes, not authentication; a writer who rewrites a certificate and reseals it
  is still checked by exact replay.
- **No coverage/reserve/soundness claim.**  No coverage cell, admission,
  reserve population, trusted base, frozen manifest or kernel semantics
  changed; proof exposure log remains 0 lines.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=3 elapsed_s=29.420 max_session_s=27.505 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
