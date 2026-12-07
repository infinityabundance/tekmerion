# XCII.328 — the evidence-dimension table is bound to a pre-XCII.304 emitter snapshot

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `084412b`
- **Tickets:** T11.53.13 (found here; corrective work in `.2/.3`).
- **Method:** read-only. The emitter binaries were already built; this receipt runs no build, no
  capture and no sealed target.

## 0. Why this matters

`research/axis-a/evidence-dimensions.csv` is the assurance table: it is the source for the
per-task `currently_reproducible`, `statement_bound` and `currently_admissible` claims. The
dependency-closure ledger was reconciled to the current artefacts in XCII.314 (255/255 at current
identities). The evidence table was **not**. It still records `currently_reproducible = yes` for
253 rows while being bound to the emitter digest recorded before XCII.304 replaced the default
assemblies with the reduced ones.

## 1. The binding is stale

`research/axis-a/current-emission.csv` records this emitter identity on every row:

```
emitter_sha256       = f680284ca63e22abd4ee4363d6f04d80829516b154a9344d8d981fc2f45c34bc
emitter_bytes_sha256 = 8b6632cefc04b39ba0e6d57683add2d41bb022567cdda120fc419728e5dddab7
```

The emitters built now are:

```
05508ee5f266234f0da08a92f754e2a72e44ddd6e064c4abe0f93e3d41ac4e5b  target/debug/emit
c5b2a213c73d49598f41b466f7471d37b8b76a0cf5c57415e040d312468346b4  target/debug/emit_x86
91c72a2b7c9dd74f4cc953dfde3920c363ee1ac88b64863eaa80e63cefbc6e59  target/release/emit
0b867ff4e8979b18c9f410a03186d373483a9b62b886162f83d298cbbf9784cb  target/release/emit_x86
```

`tools/evidence_dimensions.py` (`current_emission_dimension`) returns `unknown,
stale-emitter-digest…` whenever the row's digest differs from the built binary. So a regeneration
today would turn the 253 `yes` into `unknown`, not confirm them.

## 2. The audit identities are historical, not current

`current-emission.csv` compares against `research/receipts/xcii22-provenance-audit.json`
(256 entries, the historical full-bridge corpus). XCII.304 reduced the defaults for 141 rows, so
the audit identity no longer equals the current emission:

| task | XCII.22 audit `answer_sha256` | current emission |
| --- | --- | --- |
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | `fec6d538c58359c0…` | `8daa51554c10c44e…` |
| `arm.bignum_madd.BIGNUM_MADD_CORRECT` | `9b72b5a0d89dcb6a…` | `f6397ed422416415…` |
| `x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | `9c605873b86f4622…` | `9c605873b86f4622…` |

The first two are the exact examples the XCII.306 review called out. XCII.314 rebound the
**dependency-closure** ledger for these (`xcii314_extension`), but the evidence table and the
emission census were left on the old identity. The two ledgers therefore disagree about what "the
current artefact" is.

## 3. `x86.bignum_muladd10` is not yet admissible

Its row is:

```
currently_reproducible = unknown   reason: no-current-emission-row
dependency_closed      = yes       (XCII.321 xcii321_extension, PASS, mask [1,2,3], nhyps 0)
artifact_bound         = yes
statement_bound        = unknown   reason: no-expected-statement-row
currently_admissible   = unknown
```

Its audit identity already equals the current emission (`9c605873…`), so the remaining gaps are
bookkeeping:

- no row in `current-emission.csv`;
- no row in `expected-statements.csv`. The expected conclusion digest was derived independently
  from the specification in XCII.323 §5: `3a8adf1b03d4ec5abac4f0aeef9fb793f4535d1647fad1c94ffa1382499327e3`.
  `.bench/problems.json` carries the same query (`x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT.query`),
  so the canonical `--statement-from-problems … --derive-expected` command can be run and recorded
  once HOL memory allows.
- with the statement row present, `currently_admissible` becomes `yes`, matching `arm.madd`
  (which is `yes` today despite `currently_reproducible = unknown`; admissibility does not
  conjunct reproducibility).

## 4. Corrective plan (T11.53.13.2/.3)

1. **Append** a current-identity audit rather than rewriting the XCII.22 file: one
   `answer_sha256` per accepted task = the current emission (or the replay ledger's current
   `answer_sha256` where the emission is the same artifact), with the emitter digests and the
   command that produced it. Keep the XCII.22 audit as the historical record.
2. **Regenerate** `current-emission.csv` with the current emitters for all 255 accepted rows
   (held-out rows through their existing manifests). Then regenerate
   `evidence-dimensions.csv`; expect `currently_reproducible = yes` for every re-emitted row, and
   name any row that cannot be re-emitted.
3. **Add** the `x86.bignum_muladd10` expected-statement row with the canonical derivation and the
   digest above; then `statement_bound` and `currently_admissible` become `yes`.
4. Record the identity rebinding as a supersession event (append-only), not as a silent table
   rewrite.

## 5. Reproduction

```console
$ sha256sum target/debug/emit target/debug/emit_x86
05508ee5…  target/debug/emit
c5b2a213…  target/debug/emit_x86
$ tail -1 research/axis-a/current-emission.csv | cut -d, -f7-9
73cf2b81…,f680284ca63e22abd4ee4363d6f04d80829516b154a9344d8d981fc2f45c34bc,8b6632ce…
$ python3 - <<'PY'
# emit arm.add / arm.madd / x86.muladd10 with target/debug/* and compare to
# research/receipts/xcii22-provenance-audit.json
PY
bignum_add      audit fec6d538c58359c0 current 8daa51554c10c44e match False
bignum_madd     audit 9b72b5a0d89dcb6a current f6397ed422416415 match False
bignum_muladd10 audit 9c605873b86f4622 current 9c605873b86f4622 match True
```
