# XCII.349 — emission census refresh and resolver-wired evidence generation (T11.55.1.4)

**Branch:** `staging` (HEAD `7edacbe80b95c8779760ff9eda0aaee83fe088d1` at start, no branch created).
**Scope:** `research/axis-a/current-emission.csv` rebuilt with the current debug
emitters; `tools/evidence_dimensions.py` wired to the `tools/current_evidence.py`
resolver with a `--require-resolver` guard; the evidence tables regenerated.
**No build, no HOL Light, no sealed target read or probe.** Emit-only work.

## 1. Resource gate

`free -g` before any command:

```console
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          97           9           0          17          27
Swap:            125          74          50
```

`available` is **27 GB**, below the AGENTS §7a 36 GB gate. Per the brief this is
fine for emit-only work, so no `cargo`, HOL, `make` or `tools/cap.sh` was run.
Every emitter invocation is a single short-lived process (< 0.3 s, tens of MB);
a sample is in §3. The already-built debug emitters XCII.346 produced were used
unchanged.

## 2. Current emitter digests

```console
$ stat -c '%n %s' target/debug/emit target/debug/emit_x86
target/debug/emit 123584072
target/debug/emit_x86 123410512
$ sha256sum target/debug/emit target/debug/emit_x86
1b7656faa43bdb6810b38b201c991df389f8e9aeb5379b92b3f5c4c8594b5d7d  target/debug/emit
5c4336225353ef35b2b0fc8c967f2f9b35c55c8d16e15233d6169f480224572a  target/debug/emit_x86
```

These are the digests `tools/evidence_dimensions.py` reads from its `EMITTER`
map (`target/debug/emit` for `arm`, `target/debug/emit_x86` for `x86`). Every
census row records the digest of its own architecture in both `emitter_sha256`
and `emitter_bytes_sha256` (both are 64 lowercase hex). `emitter_bytes_sha256`
is the same current debug digest by the XCII.329 §8 convention: the generator
only validates that it is 64-hex, and the historical build-time byte digest is
not reproducible from the current tree. `compiler_revision` keeps the recorded
`73cf2b8155c23f5198460ad5652b8a22d095857f`; the generator neither reads nor
checks it.

## 3. Method — emit all 255 accepted rows

Accepted tasks come from `research/axis-a/coverage.csv` (`status ==
official_accepted`): **255** (120 `arm`, 135 `x86`). Each was emitted with the
arch emitter under `.bench/xcii349/`:

```
target/debug/emit     --task <arm task> --mode answer --out .bench/xcii349/<task>.answer.txt
target/debug/emit_x86 --task <x86 task> --mode answer --out .bench/xcii349/<task>.answer.txt
```

The **60** held-out tasks named by `.bench/xcii39/spent-union.json` add
`--spent --spent-manifest .bench/xcii39/spent-union.json` (an existing
allow-list; no new manifest was created). The other **188** emitted tasks need
no permit. No held-out task outside the union is emitted.

Sample timing:

```console
$ time target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer \
    --out .bench/xcii349/arm.bignum_add.BIGNUM_ADD_CORRECT.answer.txt \
    --spent --spent-manifest .bench/xcii39/spent-union.json
...
real	0m0.262s
```

`audit_sha256` is the **accepted identity** from
`research/receipts/xcii329-accepted-identity-audit.json`, not a fresh emission.
That file's 255 identities are exactly the `tools/current_evidence.py` fold:
cross-checking every accepted task gives **0** mismatches. `matches` is `yes`
iff `emitted_sha256 == audit_sha256`.

Result: **248 emitted / 7 refused** (per-architecture 117 `arm` + 131 `x86`).
The seven refusals are the same `montmul`/`montsqr` `_alt` p384/p521
`transplanted:*` rows XCII.329 could not emit; they are omitted from the census
so the table reports `unknown / no-current-emission-row` rather than a
fabricated hash.

## 4. Before / after

Census (`research/axis-a/current-emission.csv`), same 248 rows, sorted by task:

| quantity | before (HEAD `7edacbe`) | after |
| --- | ---: | ---: |
| rows | 248 | 248 |
| `matches = yes` | 211 | 211 |
| `matches = no` | 37 | 37 |
| accepted tasks with no row | 7 | 7 |
| `emitter_sha256` (arm) | `05508ee5f266…` (117 rows) | `1b7656faa43b…` (117 rows) |
| `emitter_sha256` (x86) | `c5b2a213c73d…` (131 rows) | `5c4336225353…` (131 rows) |
| emitted hashes that changed | — | **0** |

The emitter rebuild (XCII.346) changed the binary but not the emitted answer
bytes: all 248 fresh `emitted_sha256` values equal the XCII.329 census values.
The staleness was purely the emitter digest.

Evidence table (`research/axis-a/evidence-dimensions.csv`):

| dimension | before | after |
| --- | --- | --- |
| `currently_reproducible` | 211 yes / 37 no / 7 unknown | 211 yes / 37 no / 7 unknown |
| `statement_bound` | 254 yes / 1 unknown | 254 yes / 1 unknown |
| `currently_admissible` | 254 yes / 1 unknown | 254 yes / 1 unknown |

The regenerated table is **byte-identical** to the committed XCII.330 table
(`git diff` shows no change). Before this refresh the same generator on the
stale census collapses, which is the defect being fixed:

```console
# stale (HEAD) census + current emitters, written to /tmp only:
current_emission_rows 248
currently_reproducible: yes=0 no=37 unknown=218
```

After the refresh: `yes=211 no=37 unknown=7`, and `grep -c stale-emitter-digest
research/axis-a/evidence-dimensions.csv` returns **0**.

## 5. Rows that were not emitted (7)

All seven fail while parsing `ACCSTEPS_TAC`; all are
`construction = transplanted:*` and none is in the `spent-union` allow-list.
Verbatim `stderr` (last line; return code 1 in every case):

| task | verbatim refusal |
| --- | --- |
| `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | `malformed ACCSTEPS_TAC BIGNUM_MONTMUL_P384_ALT_EXEC: no numeric '(lo--hi)' accumulate range` |
| `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | `malformed ACCSTEPS_TAC BIGNUM_MONTMUL_P384_ALT_EXEC: no numeric '(lo--hi)' accumulate range` |
| `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | `malformed ACCSTEPS_TAC BIGNUM_MONTSQR_P384_ALT_EXEC: no numeric '(lo--hi)' accumulate range` |
| `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | `unrecognised ACCSTEPS_TAC execution constant ""` |
| `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | `unrecognised ACCSTEPS_TAC execution constant ""` |
| `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | `malformed ACCSTEPS_TAC BIGNUM_MONTMUL_P521_ALT_EXEC: no numeric '(lo--hi)' simulation interval after the accumulate set` |
| `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | `malformed ACCSTEPS_TAC BIGNUM_MONTSQR_P521_ALT_EXEC: no numeric '(lo--hi)' simulation interval after the accumulate set` |

These are the same seven reported by XCII.329 §6; the refresh did not widen any
allow-list or invent a hash.

## 6. Resolver-wired evidence generation

`tools/evidence_dimensions.py` now imports `tools/current_evidence.py`, folds
the validated identity-rebinding extensions over the base XCII.25 `rows` before
computing any dimension, and refuses (rc=2, nothing written) when the resolver
rejects a row. `--require-resolver` additionally refuses unless every accepted
task's `--audit` identity equals the resolver fold, so a stale intermediate
audit cannot be consumed.

Documented generation:

```console
$ python3 tools/evidence_dimensions.py \
    --audit research/receipts/xcii329-accepted-identity-audit.json --require-resolver
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 255
current_emission_rows 248
historically_accepted: yes=255 no=0 unknown=0
valid_proof: yes=255 no=0 unknown=0
currently_reproducible: yes=211 no=37 unknown=7
dependency_closed: yes=255 no=0 unknown=0
artifact_bound: yes=255 no=0 unknown=0
independently_constructed: yes=0 no=44 unknown=211
statement_bound: yes=254 no=0 unknown=1
revoked: yes=0 no=255 unknown=0
currently_admissible: yes=254 no=0 unknown=1
evidence_key: available=210 unavailable=45
evidence_key_admitted 210 refused 45
$ echo $?
0
```

Guard control — the historical XCII.22 audit is stale, so `--require-resolver`
refuses and writes nothing:

```console
$ python3 tools/evidence_dimensions.py \
    --audit research/receipts/xcii22-provenance-audit.json --require-resolver
refusing: audit identity for arm.bignum_add.BIGNUM_ADD_CORRECT does not match the resolver (audit=fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5, resolver=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14)
$ echo $?
2
```

Both the table and the keys file were byte-identical before and after this
control.

## 7. Checks

### 7.1 `tools/current_evidence.py --check`

```console
$ python3 tools/current_evidence.py --check
BASE_ROWS 256
EVENTS_APPLIED 142
REJECTIONS 0
ACCEPTED_TASKS 255
RESOLVED_IDENTITIES 255
MISSING 0
$ echo $?
0
```

### 7.2 `--check-emission research/axis-a/current-emission.csv`

Exits 1 on the 37 transplanted `no` rows, as designed. Summary and the first
five detail lines verbatim:

```console
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
  arm.bignum_modadd.BIGNUM_MODADD_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=d39bf5e153bd5382146f72ca0db38fd5caea1599d8ef30d43c1e683c5d8ab8bd:audit=5a688adad15c7a95391445e2e967aba13e8e44d8d0d2e42a28331ee3850a4453
  arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=20a0ce47872e1671487a78a3dac3767fc4e810bde6a1321a2d56e5b474a8700c:audit=cfd0d47a08727d1a70d9028485448358f9aeafdaa0c9e9501cf3aff75854d308
  arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=157528e5dc4355d8a16b9d48d93edf1377163dbd1530dbe074d5b88fabd57e1e:audit=4b568fa39a85363859196fcde8ac2a60723b37a519853f32abc462a671e3bb37
  arm.bignum_modsub.BIGNUM_MODSUB_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=197def0d81d22734610d25a21466996a968ac266b3c3413f3f7d42bb27acfbfe:audit=f20b4cc0865b6d90f596a2af0959eaf461a37786309e19c7eb76ce80bbccab49
  arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=b34d9e289c5200575cfa3fafe523668edc1a60bb3369f2f4a4053a2c1fab803d:audit=3cb873095288518b2ef1f12c7344f773036dbe5d75a238e999c1883f896f0ecd
rows 248
currently_reproducible_yes 211
currently_reproducible_not_yes 37
$ echo $?
1
```

The remaining 32 detail lines are the other transplanted rows (the full list is
`currently_reproducible = no` in `evidence-dimensions.csv`); **no** line says
`stale-emitter-digest`.

### 7.3 `--check-admission research/axis-a/evidence-keys.csv`

This is the documented form (`research/receipts/xcii145-reemission.md` §6). It
exits 1 with 45 refusals:

```console
$ python3 tools/evidence_dimensions.py --check-admission research/axis-a/evidence-keys.csv
...
observations 255
admitted 210
...
refused 45
  refuse arm.bignum_modadd.BIGNUM_MODADD_CORRECT: name-only-match:evidence-key-unavailable
  refuse arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT: name-only-match:evidence-key-unavailable
  ...
$ echo $?
1
```

`45 = 37` transplanted rows whose emission differs from the accepted identity
(the `certificate` component is unavailable when `currently_reproducible !=
yes`) `+ 7` rows with no census row `+ 1` (`x86.bignum_muladd10`, whose
`statement_bound` is still `unknown`). `admitted 210` is the `211`
reproducible rows minus `x86.bignum_muladd10`. This is the same semantics that
made XCII.145 report `refused 0` only because that run used a fresh-emission
audit (circular, superseded by XCII.330 §14); it is not a regression from this
refresh.

## 8. Files changed

- `research/axis-a/current-emission.csv` — 248 rows rewritten; emitter digests
  refreshed; all emitted hashes unchanged.
- `tools/evidence_dimensions.py` — resolver fold + `--require-resolver` guard
  (usage docstring updated).
- `research/receipts/xcii349-emission-census-refresh.md` — this receipt.
- `TODO.md` — `T11.55.1.4` marked done.

`research/axis-a/evidence-dimensions.csv` and `evidence-keys.csv` were rewritten
by the documented command and are byte-identical to the committed copies, so
they carry no diff. No `src/`, `tools/bridge.ml`, `BIGNUM_OPS` or sealed file was
edited. `.bench/xcii349/` (sweep script, JSON, emitted answers) is git-ignored
and not committed.
