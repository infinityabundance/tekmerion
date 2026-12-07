# XCII.280 — first-class certificate adjudication record

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `5885e68`, `XCII.279b`). Change staged, then committed as
  XCII.280 (this receipt is part of that commit).
- **Working tree:** `src/tools/certificate.rs` added (638 lines), and
  `src/tools/emit.rs` (+47), `src/bin/capture_outcome.rs` (+56), `src/tools/mod.rs` (+1)
  modified. Every code change is additive: no existing line is deleted.
- **Deliverable (T11.50.2.1):** replace the informal “strict flag + separate JSON file”
  arrangement with a typed certificate record that travels with a generated answer. The
  record carries an obligation identity, construction provenance, the certificate name,
  an artifact digest, whether strict adjudication was requested, and the observed
  adjudication outcome. It is general (one record per obligation) and additive: with the
  new CLI flag absent, every emitted tactic is byte-identical to before.
- **Result in one line:** a `CertificateLedger` is emitted only when `--certificates-out`
  is passed; a known `madd` answer carries the four obligations from
  `research/axis-a/madd-obligations.json`; `capture_outcome` maps its existing outcome to
  the ledger; and **no proof is run**, so coverage is unchanged at **254/898**.

## 1. Type design (`src/tools/certificate.rs`)

```rust
pub const SCHEMA: &str = "tekmerion.certificate-ledger.v1";

pub enum Provenance {
    Discovered,
    CertifiedTemplate,
    TemplatedWithDiscoveredGhost,
    Templated,
    Unknown,
}

pub enum Adjudication {
    Pending,
    NotRun,
    StrictClosed,
    StrictFailed,
    Unobservable,
}

pub struct CertificateRecord {
    pub obligation: String,      // stable id, e.g. "arm.madd.inner-conservation"
    pub task: String,
    pub op: String,
    pub arch: String,
    pub provenance: Provenance,
    pub certificate: String,     // the constructor/theorem that discharged it
    pub artifact_digest: String, // sha256 of the emitted tactic bytes
    pub strict: bool,
    pub adjudication: Adjudication,
}

pub struct CertificateLedger {
    pub schema: String,          // fixed: "tekmerion.certificate-ledger.v1"
    pub records: Vec<CertificateRecord>,
}

pub enum Observed {
    Closed,
    TacticFailed,
    Residual,
    ProcessFailed,
    Unobservable,
}
```

`CertificateRecord` also carries a private `declared_strict: bool`. The emitter always
writes `strict`, so the private flag is `true` for every emitted record; it exists only so
`adjudicate_ledger` can apply `strict_default` to a **hand-written** ledger that omits the
`strict` key. It is not part of the serialised record.

Public API:

- `Provenance::token()` / `Provenance::from_token()` and the same pair on `Adjudication`.
- `CertificateRecord::new(...)` — constructs a record with the strict flag declared.
- `CertificateLedger::{new,to_json,render,parse}`.
- `build_answer_ledger(arch, task, op, tactic, strict) -> CertificateLedger` — the pure
  record-construction function used by both emitters; unit-tested without files.
- `adjudicate_ledger(&mut ledger, observed, strict_default)`.

## 2. Provenance table

| Obligation suffix (`{arch}.{op}.<suffix>`) | `provenance` | `certificate` |
|---|---|---|
| `arithmetic-close` | `certified-template` | `arithmetic-close` |
| `inner-conservation` (madd only) | `discovered` | `P3` |
| `accumulator` (madd only) | `certified-template` | `MADD_ACC_FOLD_STATEFREE` |
| `zero-trip-conservation` (madd only) | `template-with-discovered-ghost` | `inner_padown_close_checked` |

The three `madd` rows match `research/axis-a/madd-obligations.json` exactly: its
`discovered`, `certified-template` and `template-with-discovered-ghost` constructions map
to `Provenance::{Discovered, CertifiedTemplate, TemplatedWithDiscoveredGhost}`. No fourth
obligation is invented. Every other operation emits only the `arithmetic-close` record;
full per-obligation provenance for all tasks is T11.50.5.1, not this task.

## 3. Deterministic serialisation

- `to_json` builds a `BTreeMap<String, Json>` for every object, so **object keys are
  sorted**; the canonical encoder (`crate::tools::json::encode`) walks the `BTreeMap`.
- `records` is a `Vec`, so **record insertion order is preserved**.
- No floats, no timestamps, no hash-map iteration order. The only numeric-looking field is
  `strict`, a JSON boolean.
- `render` = `encode(to_json)` plus a single trailing `\n`.
- `parse` refuses: an unknown `schema`, a `records` value that is not an array, an unknown
  `provenance`/`adjudication` token, a duplicate `obligation` id, a non-boolean `strict`,
  and an `artifact_digest` that is not exactly 64 lowercase hex characters. The underlying
  JSON reader already refuses duplicate object keys and trailing bytes.
- Round-trip guarantee: `parse(render())` re-renders **byte-identically**.

## 4. Adjudication table (`adjudicate_ledger`)

For each record, with `strict` = the declared flag, or `strict_default` when the flag was
absent:

| strict | observed | adjudication |
|---|---|---|
| false | any | `not-run` |
| true | `Closed` | `strict-closed` |
| true | `TacticFailed` | `strict-failed` |
| true | `Residual` | `strict-failed` |
| true | `ProcessFailed` | `unobservable` |
| true | `Unobservable` | `unobservable` |

No unobserved outcome is ever turned into a closed one. These six rows are the
`adjudication_table` unit test.

## 5. Emit side — verbatim

```console
$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/a.tactic --certificates-out /tmp/a.certs.json
wrote /tmp/a.tactic mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376129
$ cat /tmp/a.certs.json
{"records":[{"adjudication":"not-run","arch":"arm","artifact_digest":"fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5","certificate":"arithmetic-close","obligation":"arm.add.arithmetic-close","op":"add","provenance":"certified-template","strict":false,"task":"arm.bignum_add.BIGNUM_ADD_CORRECT"}],"schema":"tekmerion.certificate-ledger.v1"}
```

```console
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/m.tactic --certificates-out /tmp/m.certs.json
wrote /tmp/m.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470309
$ cat /tmp/m.certs.json
{"records":[{"adjudication":"not-run","arch":"arm","artifact_digest":"1500113b898a13a43e0d0c33d1ad86e0cc43165031bcb7a6cd2b2e49dcc64fdb","certificate":"arithmetic-close","obligation":"arm.madd.arithmetic-close","op":"madd","provenance":"certified-template","strict":false,"task":"arm.bignum_madd.BIGNUM_MADD_CORRECT"},{"adjudication":"not-run","arch":"arm","artifact_digest":"1500113b898a13a43e0d0c33d1ad86e0cc43165031bcb7a6cd2b2e49dcc64fdb","certificate":"P3","obligation":"arm.madd.inner-conservation","op":"madd","provenance":"discovered","strict":false,"task":"arm.bignum_madd.BIGNUM_MADD_CORRECT"},{"adjudication":"not-run","arch":"arm","artifact_digest":"1500113b898a13a43e0d0c33d1ad86e0cc43165031bcb7a6cd2b2e49dcc64fdb","certificate":"MADD_ACC_FOLD_STATEFREE","obligation":"arm.madd.accumulator","op":"madd","provenance":"certified-template","strict":false,"task":"arm.bignum_madd.BIGNUM_MADD_CORRECT"},{"adjudication":"not-run","arch":"arm","artifact_digest":"1500113b898a13a43e0d0c33d1ad86e0cc43165031bcb7a6cd2b2e49dcc64fdb","certificate":"inner_padown_close_checked","obligation":"arm.madd.zero-trip-conservation","op":"madd","provenance":"template-with-discovered-ghost","strict":false,"task":"arm.bignum_madd.BIGNUM_MADD_CORRECT"}],"schema":"tekmerion.certificate-ledger.v1"}
```

The `madd` run above is the **non-strict** build (470309 bytes). Under
`TEKMERION_STRICT_ZT=1` the artifact is the golden 470313-byte file and the ledger records
that exact digest:

```console
$ TEKMERION_STRICT_CERT=1 TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/madd.strict.tactic --certificates-out /tmp/madd.strict.certs.json
$ cat /tmp/madd.strict.certs.json
{"records":[{"adjudication":"pending","arch":"arm","artifact_digest":"9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0","certificate":"arithmetic-close","obligation":"arm.madd.arithmetic-close","op":"madd","provenance":"certified-template","strict":true,"task":"arm.bignum_madd.BIGNUM_MADD_CORRECT"},{"adjudication":"pending","arch":"arm","artifact_digest":"9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0","certificate":"P3","obligation":"arm.madd.inner-conservation","op":"madd","provenance":"discovered","strict":true,"task":"arm.bignum_madd.BIGNUM_MADD_CORRECT"},{"adjudication":"pending","arch":"arm","artifact_digest":"9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0","certificate":"MADD_ACC_FOLD_STATEFREE","obligation":"arm.madd.accumulator","op":"madd","provenance":"certified-template","strict":true,"task":"arm.bignum_madd.BIGNUM_MADD_CORRECT"},{"adjudication":"pending","arch":"arm","artifact_digest":"9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0","certificate":"inner_padown_close_checked","obligation":"arm.madd.zero-trip-conservation","op":"madd","provenance":"template-with-discovered-ghost","strict":true,"task":"arm.bignum_madd.BIGNUM_MADD_CORRECT"}],"schema":"tekmerion.certificate-ledger.v1"}
$ sha256sum /tmp/madd.strict.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/madd.strict.tactic
$ wc -c /tmp/madd.strict.tactic
470313 /tmp/madd.strict.tactic
```

The four records are written only after `write_outputs` succeeds. With `--certificates-out`
absent, `write_certificate_ledger` is never called and the tactic bytes are untouched.

## 6. Capture side — synthetic adjudication

These are **synthetic** log fixtures: no HOL was invoked. First a strict ledger is emitted
(strict records start `pending`), then `capture_outcome` applies the observed outcome.

`TacticFailed` → `strict-failed`:

```console
$ TEKMERION_STRICT_CERT=1 target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/strict.tactic --certificates-out /tmp/strict.certs.json
$ cat /tmp/strict.certs.json
{"records":[{"adjudication":"pending","arch":"arm","artifact_digest":"28e531b525fda6ae759d7ac904544b1a098bae288c30f2ae67eca5bea7577d72","certificate":"arithmetic-close","obligation":"arm.add.arithmetic-close","op":"add","provenance":"certified-template","strict":true,"task":"arm.bignum_add.BIGNUM_ADD_CORRECT"}],"schema":"tekmerion.certificate-ledger.v1"}
$ printf '===TACTIC EXCEPTION===\nFailure "NO_TAC"\n===END===\n' > /tmp/tac.log
$ target/debug/capture_outcome classify --transcript /tmp/tac.log --exit-code 0 --problem aaaa… --attempt bbbb… --ledger-in /tmp/strict.certs.json --observed-out /tmp/strict.observed.json
{"outcome":"TacticFailed","problem":"aaaa…","attempt":"bbbb…","reason":"Failure \"NO_TAC\""}
CERTIFICATE_LEDGER records=1 strict_closed=0 strict_failed=1
capture rc=21
$ cat /tmp/strict.observed.json
{"records":[{"adjudication":"strict-failed","arch":"arm","artifact_digest":"28e531b525fda6ae759d7ac904544b1a098bae288c30f2ae67eca5bea7577d72","certificate":"arithmetic-close","obligation":"arm.add.arithmetic-close","op":"add","provenance":"certified-template","strict":true,"task":"arm.bignum_add.BIGNUM_ADD_CORRECT"}],"schema":"tekmerion.certificate-ledger.v1"}
```

`Closed` → `strict-closed` (using an admitted adjudicator fixture):

```console
$ printf '===VERDICT=== status=checked theorem=TEKDEMO\n===RESIDUAL===\n===END===\n' > /tmp/closed.log
$ printf 'CheckedVerdict theorem=TEKDEMO adjudicated=true\n' > /tmp/adj.log
$ target/debug/capture_outcome classify --transcript /tmp/closed.log --exit-code 0 --problem aaaa… --attempt bbbb… --adjudicate-exit 0 --adjudicator-log /tmp/adj.log --ledger-in /tmp/strict.certs.json --observed-out /tmp/strict.closed.json
{"outcome":"Closed","problem":"aaaa…","attempt":"bbbb…","theorem":"TEKDEMO","adjudicated":true}
CERTIFICATE_LEDGER records=1 strict_closed=1 strict_failed=0
capture rc=0
$ cat /tmp/strict.closed.json
{"records":[{"adjudication":"strict-closed","arch":"arm","artifact_digest":"28e531b525fda6ae759d7ac904544b1a098bae288c30f2ae67eca5bea7577d72","certificate":"arithmetic-close","obligation":"arm.add.arithmetic-close","op":"add","provenance":"certified-template","strict":true,"task":"arm.bignum_add.BIGNUM_ADD_CORRECT"}],"schema":"tekmerion.certificate-ledger.v1"}
```

A malformed ledger is refused and no output is written:

```console
$ printf '{"schema":"wrong","records":[]}\n' > /tmp/bad.ledger.json
$ target/debug/capture_outcome classify --transcript /tmp/tac.log --exit-code 0 --problem aaaa… --attempt bbbb… --ledger-in /tmp/bad.ledger.json --observed-out /tmp/should_not_exist.json
{"outcome":"TacticFailed","problem":"aaaa…","attempt":"bbbb…","reason":"Failure \"NO_TAC\""}
CERTIFICATE_LEDGER_INVALID unknown schema "wrong" (expected "tekmerion.certificate-ledger.v1")
capture rc=2
$ test -e /tmp/should_not_exist.json && echo written || echo absent
absent
```

`capture_outcome`’s own outcome semantics and exit codes are unchanged when the two new
flags are absent; the ledger write happens only after the JSON outcome line is printed.

## 7. Byte-identity goldens (unchanged)

```console
$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/g_madd.tactic
$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/g_add.tactic
$ target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/g_xadd.tactic
$ sha256sum /tmp/g_madd.tactic /tmp/g_add.tactic /tmp/g_xadd.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/g_madd.tactic
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/g_add.tactic
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  /tmp/g_xadd.tactic
$ wc -c /tmp/g_madd.tactic /tmp/g_add.tactic /tmp/g_xadd.tactic
 470313 /tmp/g_madd.tactic
 376129 /tmp/g_add.tactic
 372319 /tmp/g_xadd.tactic
1218761 total
```

All three match the anchors exactly.

## 8. Build, tests, clippy

```console
$ tools/cap.sh 12G -- cargo build --offline
Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.54s
cap.sh: group=2680059 rc=0 sampled_group_peak_rss_kb=5722896 max_process_vmhwm_kb=1962980

$ tools/cap.sh 12G -- cargo test --offline
rc=0
test result: ok. blocks = 181
FAILED lines   = 0
```

`tools/check_claims.sh src/tools/certificate.rs 11` →
`check_claims: OK src/tools/certificate.rs: cited 11, actual 11` (the module adds 11
`#[test]` functions to the existing lib test binary; the `test result: ok` **block** count
is therefore unchanged at 181).

```console
$ tools/cap.sh 12G -- cargo clippy --offline -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.91s
cap.sh: rc=0

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.85s
cap.sh: rc=0
```

## 9. Scope — no proof, coverage unchanged

**No proof was run.** This task compiles, serialises and adjudicates records only; it does
not invoke HOL, a kernel, or the s2n bench. It is the foundation of the sealed pilot’s
`strict_certified_invariant_count` and does not itself claim any close. The `strict-closed`
shown in §6 is a synthetic fixture over an admitted adjudicator log, not a real HOL close.
The sealed ledger is unchanged: **coverage is 254/898** (arm 120, x86 134), exactly as at
the base commit `5885e68`.
