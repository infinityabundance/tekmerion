# XCII.326 — the certificate ledger's `strict` flag now records the route's decision

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `7cb3974` (the change is committed on `staging`; no branch created).
- **Ticket:** T11.53.12.2 (the corrective change filed by XCII.325 / T11.53.12).
- **Method:** source change plus a read-only re-run of the XCII.325 census. No sealed target was
  constructed, read or probed; no capture and no proof build ran. The only builds were the debug
  and release engine builds and the Rust test suite.
- **Data:** `research/receipts/xcii326-strict-ledger-census.csv` (one row per audited task).

## 0. Scope and resource note

`free -g` before the first run: **available 40 GB** (above the AGENTS §7a 3 × 12 G gate). The
full `cargo test` group peak was **9.6 GB** and the capped builds peaked at **1.4 GB**; no cap
fired. One later re-check immediately before the release build read **available 34 GB** (the host
was under external pressure), slightly below the 36 GB gate; that build was small (peak 1.4 GB)
and completed `rc=0`, and the freeze and test runs that followed also completed under the 12 G
cap. This is recorded rather than hidden.

The census is CPU-only and allocates nothing near the cap. As in XCII.325, **255 accepted rows**
were attempted; **212 emitted successfully** and the **43 held-out rows** (`25519`/`p256k1`/`sm2`
families plus a few `ACCSTEPS_TAC` refusals) are not audited here. T11.53.12.3 remains open.

## 1. The defect being closed

XCII.325 showed that `write_certificate_ledger` passed `strict_cert_requested()` straight to
`build_answer_ledger`, so every ledger record written while `TEKMERION_STRICT_CERT=1` was
`"strict":true` even on the 204 routes that never applied a wrapper. Under the old census,
**220 of 220 ledger records** were `strict:true`; **205 rows** were byte-identical with and
without the flag, and only 7 rows actually changed bytes. (`arm.madd` was additionally
misreported as "wrapped" by a `THEN NO_TAC` substring test, which XCII.325 §3 already ruled out
as the fix.)

## 2. The change

`strict` in a ledger record now means **the route actually applied a strict contract to this
artifact**. The decision is made where the route is selected, never inferred from bytes.

- `build_short` returns `(Spec, PathBuf, String, usize, bool)`: the trailing bool is
  `strict_applied`, set at each returning arm.
- `ArmInfo` and `X86Info` carry `strict_applied`; the non-short routes set it `false`.
- `write_certificate_ledger` takes `strict_applied` and passes it to
  `build_answer_ledger(..., strict_applied)`; it no longer reads the environment for the ledger
  flag. When the flag was requested but the route applied no contract it prints
  `STRICT_CERT_NOT_APPLIED route=<op> task=<task>` to stderr.
- `src/tools/certificate.rs`: the parameter is renamed `strict_applied` and documented as a route
  decision. A record is `strict:true`/`pending` only when `strict_applied`; otherwise
  `strict:false`/`not-run`.

Route table:

| route | `strict_applied` |
| --- | --- |
| ARM `arith_close_arm`, x86 `arith_close_x86` / `arith_close_x86_sub` | `strict_cert_requested()` (the wrapper is applied whenever the flag is on) |
| decoded `muladd_const` (`muladd_const_answer_tactic` / partial) | `strict_cert_requested()` |
| `madd` (`VarArith::Madd`) | `strict_p3_requested() \|\| strict_acc_requested() \|\| strict_zt_requested()`; `STRICT_CERT` alone does not mark it strict |
| every other route (word, mod, montmul, shl/shr, optneg, mux, …) | `false` |

No content sniff of `THEN NO_TAC` is used. With the flag unset the default bytes are unchanged
and no ledger is written unless `--certificates-out` is supplied.

## 3. Strict-off goldens (verbatim)

```
arm_add       bytes=29473  sha256=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14
arm_madd      bytes=123653 sha256=f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05
x86_add       bytes=25663  sha256=2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d
x86_muladd10  bytes=5760   sha256=9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8
```

All four match the acceptance goldens.

## 4. A non-strict route: `arm.bignum_modsub` (verbatim)

```
$ target/debug/emit --task arm.bignum_modsub.BIGNUM_MODSUB_CORRECT --mode answer --out …/modsub.off
$ TEKMERION_STRICT_CERT=1 target/debug/emit --task arm.bignum_modsub.BIGNUM_MODSUB_CORRECT \
    --mode answer --out …/modsub.on --certificates-out …/modsub.on.json
cmp: IDENTICAL
off sha256 197def0d81d22734610d25a21466996a968ac266b3c3413f3f7d42bb27acfbfe
on  sha256 197def0d81d22734610d25a21466996a968ac266b3c3413f3f7d42bb27acfbfe
stderr: STRICT_CERT_NOT_APPLIED route=modsub task=arm.bignum_modsub.BIGNUM_MODSUB_CORRECT
modsub.on      records=1 strict_true=0 adjudications=['not-run']
```

The artifact is byte-identical to strict-off, the single ledger record is `strict:false` /
`not-run`, and the omission is printed.

## 5. A wrapped route: `x86.bignum_muladd10` (verbatim)

```
$ TEKMERION_STRICT_CERT=1 target/debug/emit_x86 --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o \
    --query …/muladd10.query --theorem BIGNUM_MULADD10_CORRECT --op muladd10 --mode answer \
    --out …/muladd.strict --certificates-out …/muladd.strict.json
muladd strict artifact THEN NO_TAC lines: 1
muladd.strict  records=6 strict_true=6 adjudications=['pending']
```

The artifact contains the wrapper and all **6** records are `strict:true` / `pending`.

## 6. `arm.bignum_madd`: route-local contract (verbatim)

```
$ TEKMERION_STRICT_CERT=1 TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out …/madd.zt --certificates-out …/madd.zt.json
$ TEKMERION_STRICT_CERT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out …/madd.certonly --certificates-out …/madd.certonly.json
madd.zt        records=4 strict_true=4 adjudications=['pending']
madd.certonly  records=4 strict_true=0 adjudications=['not-run']
madd certonly stderr: STRICT_CERT_NOT_APPLIED route=madd task=arm.bignum_madd.BIGNUM_MADD_CORRECT
```

With `STRICT_ZT=1` (a route-local flag read inside `inner_padown_close_checked`) the ledger is
strict; with `STRICT_CERT=1` alone it is not, because the generic wrapper is not applied to the
`madd` route. Ledgers previously produced with `STRICT_CERT=1 STRICT_ZT=1` remain `strict:true`.

## 7. Re-run of the census

All `official_accepted` rows were emitted twice with the new engine: plain, then
`TEKMERION_STRICT_CERT=1 --certificates-out`. Full data:
`research/receipts/xcii326-strict-ledger-census.csv`.

| quantity | XCII.325 (old) | XCII.326 (new) |
| --- | ---: | ---: |
| accepted rows attempted | 255 | 255 |
| emitted successfully | 212 | 212 |
| held-out / refused | 43 | 43 |
| ledger records, total | 220 | 220 |
| ledger records `strict:true` | **220** | **12** |
| rows `strict:true` while bytes identical | 205 | **0** |
| rows whose strict-on artifact differs | 7 | 7 |
| rows with any `strict:true` record | 212 | **7** |

The 7 routes that apply a contract under `STRICT_CERT=1` (12 records: five 1-record add/sub rows
plus the 6-record `muladd10`):

```
strict: arm  arm.bignum_add.BIGNUM_ADD_CORRECT            op=add        strict=1 records=1 differs=True
strict: arm  arm.bignum_sub.BIGNUM_SUB_CORRECT            op=sub        strict=1 records=1 differs=True
strict: x86  x86.bignum_add.BIGNUM_ADD_CORRECT            op=add        strict=1 records=1 differs=True
strict: x86  x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT    op=add        strict=1 records=1 differs=True
strict: x86  x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT  op=muladd10   strict=6 records=6 differs=True
strict: x86  x86.bignum_sub.BIGNUM_SUB_CORRECT            op=sub        strict=1 records=1 differs=True
strict: x86  x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT    op=sub        strict=1 records=1 differs=True
```

`arm.bignum_madd` is **not** in the list under `STRICT_CERT=1` alone: it is `strict:false` /
`not-run` until a route-local flag is set (§6). Every one of the 205 byte-identical rows is now
`strict:false` / `not-run`; zero records claim a contract that was not applied.

## 8. Endpoint

```
$ python3 tools/strict_endpoint.py --self-test
self-test ok: 10 cases
# rc=0
$ python3 tools/strict_endpoint.py --target x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT \
    --ledger research/sealed/dryrun/x86.bignum_muladd10.strict.observed.json \
    --control-ledger research/sealed/dryrun/x86.bignum_muladd10.noop.observed.json
TARGET x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT
STRICT_CERTIFIED_INVARIANTS 6
CONTROL_FIRES yes
# rc=0
```

The ledger format is unchanged, so the committed XCII.323 observed ledgers still parse and the
endpoint still exits 0 with count 6.

## 9. Tests and lint

```
$ tools/cap.sh 12G -- cargo test --offline
# rc=0; 183 `test result: ok` blocks; first block: 529 passed; 0 failed
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
# rc=0, clean
$ tools/cap.sh 12G -- cargo test --offline --test xcii228_sealed_freeze
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The certificate module runs 14 tests, including the new
`strict_applied_drives_both_the_record_flag_and_adjudication` (a non-strict route writes
`strict:false`/`not-run`; an add route with the flag writes `strict:true`/`pending`) and the
strengthened `non_madd_answer_has_only_the_arithmetic_close`.

## 10. Re-freeze

Both release engine binaries changed, so the XCII.323 freeze was superseded. The old
`frozen.json` (sha256 `c78af15e81a1fabd62defea5b2234cb4a0be2ba7e998c539d2ea824d18ce5fc9`) is
preserved as `research/sealed/frozen-superseded-774c141.json`. Two fresh freeze runs were
byte-identical:

```
$ tools/cap.sh 12G -- cargo build --release --offline --bin emit --bin emit_x86
    Finished `release` profile [optimized] target(s) in 59.75s
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
$ tools/cap.sh 12G -- python3 tools/freeze_sealed_engine.py --out /tmp/t326/frozen2.json
$ cmp research/sealed/frozen.json /tmp/t326/frozen2.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.323) | new (XCII.326) |
| --- | --- | --- |
| `emit` | `433456bfec94…` | `91c72a2b7c9d…` |
| `emit_x86` | `056adc35c2dc…` | `0b867ff4e897…` |

Full new digests: `emit` `91c72a2b7c9dd74f4cc953dfde3920c363ee1ac88b64863eaa80e63cefbc6e59`
(5,399,760 B), `emit_x86` `0b867ff4e8979b18c9f410a03186d373483a9b62b886162f83d298cbbf9784cb`
(5,256,496 B). `frozen.json` sha256 is
`65a935fce521d607c4ba2ca508677672c3be297b94934c7b38de5c087059f080`; `manifest_sha256` remains
`4437f90f…`; `egress: unverified`. No sealed target ran under this freeze and no sealed target
was probed.

## 11. Unresolved

- **T11.53.12.3** (43 held-out rows via `--spent --spent-manifest`) was **extended after this
  commit**; see §12.
- `research/sealed/endpoint.json` is unchanged: this ticket corrects the assurance record, not
  the endpoint's accepted count.

## 12. Extension — the held-out rows (post-commit, append-only)

Seven of the 43 rows skipped in §7 have no `--spent` allow-list anywhere under `research/**/*.json`;
the remaining **36** are named by an existing manifest. Each of the 36 was emitted twice (plain,
then `TEKMERION_STRICT_CERT=1 --certificates-out`) with its own authorised manifest:

| quantity | count |
| --- | ---: |
| held-out rows with an existing allow-list | 36 |
| emitted successfully | 36 |
| strict-on artifact byte-identical to strict-off | **36** |
| ledger records | 36 (one each) |
| records with `strict:true` | **0** |
| records with `adjudication:not-run` | 36 |

So the honest flag holds on the held-out half too: with `STRICT_CERT` alone these routes write
`strict:false` / `not-run`, exactly as a route with no strict contract should. Data:
`research/receipts/xcii326-strict-ledger-census-heldout.csv`.

The **7 unaudited** rows are:

- `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT`
- `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT`
- `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT`
- `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT`
- `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT`
- `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT`
- `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT`

They are not named by any existing `spent` allow-list. Widening an allow-list is a decision
record, not a convenience, so they are left unaudited rather than bypassed. The census therefore
covers **248 / 255** accepted rows: 212 in §7 + 36 here; **7** await an authorised manifest.

Combined result over the 248: **7 rows / 12 records** are `strict:true` (the routes that apply a
contract: ARM x86 add, sub, and `muladd10`), and **241 rows** are `strict:false` / `not-run`.
