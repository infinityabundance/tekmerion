# XCII.325 — strict-certificate boundary census: the ledger flag is fail-open on 204 accepted routes

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `aac25ff`
- **Tickets:** the general form of T11.53.3.2 / T11.53.9.3 (strict emission a property of every
  certificate-driven subproof), filed as **T11.53.12**.
- **Method:** read-only. Every accepted task was emitted twice with the already-built emitter
  (`target/debug/emit` for ARM, `target/debug/emit_x86` for x86): once plain, once with
  `TEKMERION_STRICT_CERT=1 --certificates-out`. No build, no capture, no sealed target.
- **Data:** `research/receipts/xcii325-strict-boundary-audit.csv` (one row per audited task).

## 0. Scope and resource note

`free -g` before the run: **available 32 GB**, below the AGENTS §7a 3 × 12 G gate. This is why the
XCII.325 x86-backend build/capture was deferred; this census is CPU-only and allocates nothing
near the cap. 255 accepted rows; **212 emitted successfully**; **43 held-out rows**
(`25519`/`p256k1`/`sm2`/`p384` families) refuse without `--spent --spent-manifest` and are **not
audited here**. The 43 are a known omission, not a result.

## 1. Result

| quantity | count |
| --- | ---: |
| accepted rows audited | 212 |
| strict-on artifact **byte-identical** to strict-off | **205** |
| strict-on artifact differs (actually wrapped) | **7** |
| ledger declares `strict:true` while artifact is unwrapped | **204** |
| audited rows with any wrapped task | 8 (the 7 differing + `arm.madd`, see §3) |

So on **204 of 212** audited accepted answers, setting `TEKMERION_STRICT_CERT=1` changes neither a
byte of the proof nor the proof's strict status, yet every ledger record is written `"strict":true`
with adjudication `pending`. The only routes that actually wrap are the ARM/x86 add and sub
closes, the decoded `muladd_const` close (XCII.323), and the `madd` close (which carries its own
tail).

Representative rows (full data in the CSV):

```
arch | task                     | op        | identical | bytes  | records | strict | wrapped
arm  | bignum_modsub            | modsub    | True      | 9739   | 1       | 1      | False
arm  | bignum_shl_small         | shl       | True      | 10444  | 1       | 1      | False
arm  | bignum_montmul_p256_alt  | montmul   | True      | 3918   | 1       | 1      | False
x86  | bignum_shr_small         | shr       | True      | 9400   | 1       | 1      | False
x86  | bignum_mux               | mux       | True      | 3717   | 1       | 1      | False
x86  | word_bytereverse         | word      | True      | 581    | 1       | 1      | False
...
arm  | bignum_add               | add       | False     | 29487  | 1       | 1      | True
arm  | bignum_sub               | sub       | False     | 30003  | 1       | 1      | True
x86  | bignum_add               | add       | False     | 25677  | 1       | 1      | True
x86  | bignum_muladd10          | muladd10  | False     | 5774   | 6       | 6      | True
```

The strict-on add/sub byte counts differ from the default goldens because the wrapper adds the
`(…) THEN NO_TAC` tail; that is the intended behaviour.

## 2. Why the endpoint itself is not fooled (inference, not observation)

`tools/strict_endpoint.py` accepts a target's count only when its **noop-control ledger** contains
at least one `strict-failed` record, otherwise it exits 3 `CONTROL_DID_NOT_FIRE`. For an unwrapped
route, `TEKMERION_BREAK_CERT=noop` has no wrapper to replace, so the control artifact is
byte-identical to the primary and would close wherever the primary closes. The control ledger
would then be `strict-closed`, never `strict-failed`, and the endpoint would refuse to count the
target. `tools/strict_endpoint.py --self-test` exercises exactly that rule.

So the pilot endpoint cannot report a false positive from these routes. The defect is in the
**ledger**, which any other consumer may read as an assurance record. This is an inference from
the byte identity and the endpoint rule; it was not re-observed on a live capture in this session
(captures need the memory-gated HOL run).

## 3. Why content-sniffing is not the fix

`arm.bignum_madd`'s *default* artifact already contains a `THEN NO_TAC` (the zero-trip template),
so its strict-on and strict-off bytes are identical while a substring test for `THEN NO_TAC`
reports `wrapped=True`. A content check would therefore reintroduce a misclassification: the
ledger must record **whether the route applied the wrapper**, not whether the text happens to
contain the token.

## 4. Corrective change (filed as T11.53.12, not applied here)

Thread an explicit `strict_applied: bool` from the construction site to
`write_certificate_ledger`/`build_answer_ledger`:

- `strict_cert_wrap` returns the tactic **and** whether it wrapped; only the arithmetic-close
  call sites and the `muladd_const` call site set it true.
- `build_answer_ledger(..., strict_applied)` writes `strict: true` only when the request was made
  **and** the wrapper was applied. Otherwise it writes `strict: false` and `adjudication:
  not-run`, and prints `STRICT_CERT_NOT_APPLIED route=<reason>` so the omission is observable.
- No emitted proof byte changes when the flag is unset (the goldens are unaffected).

This is the reviewer's general requirement: strict emission is a property of a certificate-driven
subproof, not an ambient environment variable.

## 5. Reproduction

```python
# for each row of research/axis-a/coverage.csv with status == official_accepted:
#   emit --task T --mode answer --out off
#   TEKMERION_STRICT_CERT=1 emit --task T --mode answer --out on --certificates-out led.json
#   record bytes/equal, and every ledger record's "strict"
```

The exact script and full per-task output are the basis of
`research/receipts/xcii325-strict-boundary-audit.csv`; it performs no build and no capture.

## 6. Follow-up applied (XCII.326)

The corrective change described in §4 was applied by **XCII.326** (T11.53.12.2). The ledger's
`strict` flag is now the route's explicit `strict_applied` decision, so under
`TEKMERION_STRICT_CERT=1` alone the 205 byte-identical rows are `strict:false` / `not-run`; only
the 7 routes that actually wrap carry strict records (12 in total; `madd` needs its route-local
flags). Re-census: `research/receipts/xcii326-strict-ledger-census.csv`; full receipt:
`research/receipts/xcii326-strict-ledger-honest.md`. Note that §1's "204" excludes `arm.madd`
because the old census counted it as wrapped via a `THEN NO_TAC` substring; the raw number of
strict-true-while-identical rows in the XCII.325 data is 205, and XCII.326 makes all 205 false.
