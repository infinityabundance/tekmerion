# XCII.90 — artifact binding, evidence dimensions, README reconciliation

**Commit base:** `7b0dd83` (`staging`).
**Scope:** bind each accepted Axis A proof to the exact compiled object it is about; regenerate the
six-dimension evidence table; reconcile the README to the 249-row ledger; extend the README guard.
**Not touched:** `src/**`, `coverage.csv`, `coverage-summary.json`, `coverage-by-op.csv`,
`coverage-by-family.csv`, `REPORT.md` counts, `.bench/**` contents (read only), evaluator/setup/objects,
tags. No `.o` file is committed.

## 0. Resource state

`free -g` before the work:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          17           5           0         102         108
Swap:            125           0         125
```

`available = 108 GB`, so the cap is `min(12G, 108/3) = 12G`; every `cargo` command below ran through
`tools/cap.sh`. No proof build was run; no network was used.

## 1. Row counts, before and after

| File | Before (HEAD) | After |
| --- | ---: | ---: |
| `research/axis-a/evidence-dimensions.csv` data rows | 248 | **249** |
| `research/axis-a/evidence-dimensions.csv`, `artifact_bound` | 248 × `unknown` | **249 × `yes`** |
| `research/axis-a/artifact-bindings.csv` data rows | absent | **249** |

Before, from `git show HEAD:research/axis-a/evidence-dimensions.csv`:

```
249   # lines = header + 248 data rows
    248 unknown   # every artifact_bound cell
```

After, from the generator:

```
$ python3 tools/evidence_dimensions.py
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
rows 249
historically_accepted: yes=249 no=0 unknown=0
currently_reproducible: yes=249 no=0 unknown=0
dependency_closed: yes=249 no=0 unknown=0
artifact_bound: yes=249 no=0 unknown=0
independently_constructed: yes=205 no=44 unknown=0
currently_admissible: yes=249 no=0 unknown=0
```

`independently_constructed` is `yes` for the 205 `construction=generated:*` rows and `no` for the 44
`construction=transplanted:*` rows (no `unrecorded` row). It is derived from `coverage.csv`, not
hand-edited.

## 2. Object resolution (source of truth)

The bench layout is `.bench/s2n-bignum/<arch>/<family>/<op>.o`. A task's proof file comes from
`.bench/problems.json` (`json.filename`, e.g. `arm/proofs/bignum_add.ml`). Each accepted proof contains
**exactly one** `define_assert_from_elf "<name>" "<arch>/<family>/<op>.o"` directive, which names the
object the statement is about. That directive was checked, not assumed:

- all 249 accepted tasks are keys in `.bench/problems.json`;
- every proof contains exactly one `define_assert_from_elf` object reference (0 tasks with 0, 0 with >1);
- the reference's first path component equals the ledger `arch` for all 249;
- all 249 referenced objects exist on disk;
- the 249 tasks resolve to **225 unique objects**: 16 objects are shared by 2–3 tasks (e.g.
  `arm/p256/bignum_bigendian_4.o` serves 3 theorem variants), which is expected — one compiled op can
  back several `*_CORRECT` statements.

Generation command (verbatim; `.bench/` is read only):

```sh
python3 - <<'PY'
import json,csv,os,re,hashlib
d=json.load(open('.bench/problems.json'))
rows=[r for r in csv.DictReader(open('research/axis-a/coverage.csv')) if r['status']=='official_accepted']
rows.sort(key=lambda r:r['task'])
pat=re.compile(r'define_assert_from_elf\s+"[^"]*"\s+"([^"]+\.o)"')
out=[]
for r in rows:
    t=r['task']
    fn=d[t]['json']['filename']
    ref=pat.findall(open(fn).read())[0]
    rel=os.path.join('.bench','s2n-bignum',ref)
    h=hashlib.sha256(open(rel,'rb').read()).hexdigest()
    out.append([t, rel, h, f"sha256sum {rel}"])
with open('research/axis-a/artifact-bindings.csv','w',newline='',encoding='utf-8') as f:
    w=csv.writer(f)
    w.writerow(['task','object_path','object_sha256','derivation'])
    w.writerows(out)
print('wrote',len(out),'rows')
PY
```

Each row's `derivation` is the literal command that reproduces its hash:
`sha256sum <object_path>`.

Table hash: `sha256sum research/axis-a/artifact-bindings.csv` =
`4b290b478c76cb81b55775f755e3b9e470b219b348191240cbdabf531d5be853`.

## 3. Generator rule (`tools/evidence_dimensions.py`)

`artifact_bound` for a task is:

- `yes` — a row exists, `object_path` exists on disk, and the current SHA-256 equals `object_sha256`;
- `no` — the row and object exist but the hashes differ (reason records both hashes);
- `unknown` — no row (`no-binding-row`) or the object cannot be located (`object-missing:<path>`).

The reason for every row is written to the added `artifact_bound_reason` column
(`sha256-match` for all 249 live rows); no non-`yes` cell exists in the committed table. The reason
column is an annotation, not a seventh dimension.

Determinism — generated twice, identical bytes:

```
$ sha256sum research/axis-a/evidence-dimensions.csv
66dd32d0657094be02abbef1fc3789fe7d93aa7a9288798eefb455bcaa4970d7
$ python3 tools/evidence_dimensions.py >/dev/null
$ sha256sum research/axis-a/evidence-dimensions.csv
66dd32d0657094be02abbef1fc3789fe7d93aa7a9288798eefb455bcaa4970d7
$ cmp /tmp/ev1.csv research/axis-a/evidence-dimensions.csv && echo DETERMINISTIC
DETERMINISTIC
```

## 4. Three spot checks (recorded vs direct `sha256sum`)

```
$ grep -E '^arm\.bignum_add\.BIGNUM_ADD_CORRECT,|^arm\.bignum_sub\.BIGNUM_SUB_CORRECT,|^x86\.bignum_add_p256k1\.BIGNUM_ADD_P256K1_CORRECT,' research/axis-a/artifact-bindings.csv
arm.bignum_add.BIGNUM_ADD_CORRECT,.bench/s2n-bignum/arm/generic/bignum_add.o,69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1,sha256sum .bench/s2n-bignum/arm/generic/bignum_add.o
arm.bignum_sub.BIGNUM_SUB_CORRECT,.bench/s2n-bignum/arm/generic/bignum_sub.o,4a6e0750fd867e404f910285a7d8db75ae150221bf5d9338f357cf34a78a2e33,sha256sum .bench/s2n-bignum/arm/generic/bignum_sub.o
x86.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT,.bench/s2n-bignum/x86/secp256k1/bignum_add_p256k1.o,9df9d83fb1fb306f1601e2417241dd272082255ee49b8422b0c1e995ab8ff417,sha256sum .bench/s2n-bignum/x86/secp256k1/bignum_add_p256k1.o

$ sha256sum .bench/s2n-bignum/arm/generic/bignum_add.o .bench/s2n-bignum/arm/generic/bignum_sub.o .bench/s2n-bignum/x86/secp256k1/bignum_add_p256k1.o
69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1  .bench/s2n-bignum/arm/generic/bignum_add.o
4a6e0750fd867e404f910285a7d8db75ae150221bf5d9338f357cf34a78a2e33  .bench/s2n-bignum/arm/generic/bignum_sub.o
9df9d83fb1fb306f1601e2417241dd272082255ee49b8422b0c1e995ab8ff417  .bench/s2n-bignum/x86/secp256k1/bignum_add_p256k1.o
```

All three are equal. This shows the binding is not vacuous.

## 5. Negative control

The recorded hash for `arm.bignum_add.BIGNUM_ADD_CORRECT` was temporarily replaced with 64 zeros,
the generator re-run, then the table restored:

```
=== generator with altered hash ===
rows 249
...
artifact_bound: yes=248 no=1 unknown=0
=== the affected row ===
arm.bignum_add.BIGNUM_ADD_CORRECT,yes,yes,yes,no,yes,yes,sha256-mismatch:recorded=0000000000000000000000000000000000000000000000000000000000000000:current=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1
=== restore ===
arm.bignum_add.BIGNUM_ADD_CORRECT,yes,yes,yes,yes,yes,yes,sha256-match
66dd32d0657094be02abbef1fc3789fe7d93aa7a9288798eefb455bcaa4970d7  research/axis-a/evidence-dimensions.csv
```

The generator therefore reports `no` on a mismatch and returns to the original CSV hash after restore.

## 6. README reconciliation and guard

`README.md` updated to the ledger:

- accepted **248 → 249**; ARM **118 → 119** (x86 stays 130); total **248 → 249**;
- unsupported **648 → 647**; coverage **27.62% (248/898) → 27.73% (249/898)**; solver-free
  **179 of 248 → 180 of 249**;
- token provenance mixed **62 → 63** (structural 115 and ported 71 unchanged); construction
  **204 → 205 generated** (44 transplanted, 0 unrecorded unchanged);
- the four-axis counts **248/248, 248/248, 248/248, 114/248, 0/248 → 249/249, 249/249, 249/249,
  114/249, 0/249**, and "the other 134 → 135" (71 ports + 63 mixed + 1 disclosed structural port);
- "All 250 answers (the current 248 …)" → **251 (the current 249 …)**;
- `arm.bignum_sub remains open at InductiveStep(main)` → **closed in XCII.88 through the shared
  `arith_close_arm` path, solver-free, admitted in XCII.89**, with the honest qualification that the
  shared refactor moved the `arm.bignum_add` emission bytes and that the identity rebinding is recorded
  in `research/receipts/supersession-events.json`; kernel replay of the new bytes licenses admission.
- every existing caveat was kept; the 114 generated text-structural count and its disclosed-port
  caveat were not changed (the subtraction answer is `provenance=mixed`, so it does not enter that
  count).

`tests/readme_release_identity.rs` now has `readme_ledger_counts_equal_coverage_csv`, which derives
`accepted`, `unsupported`, `superseded` and `total` from `research/axis-a/coverage.csv` and compares
the README's `| **Total** |` row and its `**N** are unsupported` / `**N** accepted in total` statements.
It also asserts `accepted + unsupported + superseded == total`, so a silently dropped row fails.

Both directions were exercised:

```
$ # README Total accepted 249 -> 250
thread 'readme_ledger_counts_equal_coverage_csv' panicked at tests/readme_release_identity.rs:167:5:
assertion `left == right` failed: README Total accepted must equal coverage.csv accepted (249)
  left: 250
 right: 249

$ # README unsupported 647 -> 646
thread 'readme_ledger_counts_equal_coverage_csv' panicked at tests/readme_release_identity.rs:181:5:
assertion `left == right` failed: README unsupported count must equal coverage.csv unsupported (647)
  left: 646
 right: 647
```

Each was restored; the guard then passes:

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 1200 12G -- \
    cargo test --offline --test readme_release_identity
running 2 tests
test readme_names_the_cargo_version_as_the_published_release ... ok
test readme_ledger_counts_equal_coverage_csv ... ok
test result: ok. 2 passed; 0 failed
```

## 7. Scalability metric (for T9.2.3)

Current cycle, as reported in `xcii88-arm-sub-close.md` §8 and `xcii89-verification-sub.md`:
addition renderer **742** added lines; subtraction family **212 added / 206 removed** in
`src/tools/emit.rs` (**net +6**), i.e. 0.29 of the addition figure. Recorded, not re-derived here
(no `src/**` change this cycle).

## 8. What is not verifiable here

1. **`.bench/` is git-ignored.** The binding is checkable only in a checkout that has the bench tree.
   On a clean clone the object is absent; the generator then reports `artifact_bound=unknown` with
   `object-missing:<path>`, not `yes`. The committed table is a record of this checkout's objects, and
   the live check is the generator run in such a checkout.
2. **The hash binds the current bench object.** It establishes that the proof's
   `define_assert_from_elf` target is the object on disk now; it does not independently prove the
   historical evaluator read the same bytes, beyond that directive and the replay receipts already
   recorded in XCII.25/30/34/44/46/54/56/86/89.
3. **No task could not be bound.** All 249 accepted tasks had a row, an existing object and a matching
   hash, so there are zero `unknown` and zero `no` rows in the committed `evidence-dimensions.csv`.
4. **No `src/**` or proof build was run**, so the XCII.88/89 acceptance numbers are cited from their
   receipts rather than re-measured.
