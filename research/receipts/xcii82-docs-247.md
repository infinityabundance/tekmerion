# XCII.82 — reconcile public documents to 247 accepted + 2 superseded

- **Receipt:** XCII.82
- **Date:** 2026-12-04
- **Repo / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging`
- **Repo head:** `18126ff` (`XCII.81: mark the two unreproducible bignum_madd rows superseded (T8.8.1)`)
- **Scope:** documentation and bookkeeping only. No source-code changes, no ledger changes
  (`research/axis-a/coverage.csv` and the aggregates were already correct), no `.o`, nothing added
  under `.bench/`.

## 1. Derived values

Every value below is derived from a committed file; none is hand-counted. The commands were run at
`18126ff` with the outputs shown.

```
$ git --no-pager log --oneline -1
18126ff (HEAD -> staging, origin/staging) XCII.81: mark the two unreproducible bignum_madd rows superseded (T8.8.1)

$ jq '{total,arm,x86,official_accepted,official_failure,superseded,unsupported,by_arch,provenance,construction}' \
    research/axis-a/coverage-summary.json
{
  "total": 898, "arm": 463, "x86": 435,
  "official_accepted": 247, "official_failure": 0, "superseded": 2, "unsupported": 649,
  "by_arch": { "arm": {"accepted":117,"official_failure":0,"superseded":1,"unsupported":345},
               "x86": {"accepted":130,"official_failure":0,"superseded":1,"unsupported":304} },
  "provenance": { "structural": 114, "ported": 71, "mixed": 62 },
  "construction": { "generated": 203, "transplanted": 44 }
}

$ awk -F, 'NR>1{gsub(/"/,"",$2);gsub(/"/,"",$5);gsub(/"/,"",$6);gsub(/"/,"",$7);gsub(/"/,"",$8);
    if($5=="official_accepted"){sol[$6]++;prov[$7]++;con[$8]++;arch[$2]++} st[$5]++}
    END{for(k in st)print st[k],k; for(k in arch)print arch[k],k;
        for(k in sol)print sol[k],k; for(k in prov)print prov[k],k}' research/axis-a/coverage.csv
649 unsupported
2 superseded
247 official_accepted
117 arm
130 x86
178 solver-free
69 solver-assisted
71 ported
62 mixed
114 structural

$ awk -F, 'NR>1{gsub(/"/,"",$5);gsub(/"/,"",$8);
    if($5=="official_accepted"){if($8 ~ /^generated:/)g++; else if($8 ~ /^transplanted:/)t++; else u++}}
    END{printf "generated=%d transplanted=%d unrecorded=%d\n",g,t,u}' research/axis-a/coverage.csv
generated=203 transplanted=44 unrecorded=0

$ awk 'BEGIN{printf "247/898 = %.4f%%\n", 247/898*100}'
247/898 = 27.5056%
```

The two `bignum_madd` rows are the only `superseded` entries:

```
$ grep 'bignum_madd' research/axis-a/coverage.csv
"arm.bignum_madd.BIGNUM_MADD_CORRECT","arm","madd","","superseded","","",""
"x86.bignum_madd.BIGNUM_MADD_CORRECT","x86","madd","","superseded","","",""
(the four other bignum_madd* rows are `unsupported`)
```

`research/receipts/xcii22-provenance-audit.json` records the historical audit (`ported: 73`, over the
249-row snapshot that still included the two `madd` ports). It is a receipt and is left unchanged; the
current ledger's `provenance` column yields the 71/62/114 split over the 247 accepted rows, which is what
`coverage-summary.json` reports. `research/receipts/xcii25-dependency-closed-replay.json` likewise records
the historical `249/249` replay closure; the 247 accepted tasks are a subset of that replayed set, so the
current accepted set is `247/247` closed.

| Quantity | Derived value | Source |
| --- | ---: | --- |
| Corpus total | 898 (ARM 463, x86 435) | `coverage-summary.json` |
| Accepted | 247 (ARM 117, x86 130) | `coverage-summary.json` / `coverage.csv` |
| Superseded | 2 (`arm`/`x86` `bignum_madd`) | `coverage-summary.json` / `coverage.csv` |
| Unsupported | 649 | `coverage-summary.json` / `coverage.csv` |
| Coverage | 247/898 = 27.51% | derivation above |
| Solver-free / assisted | 178 / 69 | `coverage.csv` accepted rows |
| Provenance | 114 structural / 71 ported / 62 mixed | `coverage.csv` accepted rows |
| Construction | 203 generated / 44 transplanted / 0 unrecorded | `coverage.csv` accepted rows |
| Autonomous text-structural | 113 / 247 (114 measured, one disclosed port) | 247 − 1 disclosed port |

## 2. Files touched

- `README.md` — all current-state coverage claims reconciled (see §3).
- `CHANGELOG.md` — new `## [Unreleased]` section added above `## [0.4.0]`; the released `[0.4.0]` entry
  is **not** rewritten.
- `research/receipts/xcii82-docs-247.md` — this receipt.

`research/axis-a/REPORT.md` was checked and found **already consistent** with the ledger
(`247` accepted, `superseded 2`, `649` unsupported, `27.51%`, `117`/`130`, `44` transplanted, `71` ported,
`114`/`62`); it was **not** modified.

## 3. README before → after

| Location | Before | After |
| --- | ---: | ---: |
| Results headline row: accepted text-ports | 73 | **71** |
| Results headline row: accepted total | 249 | **247** |
| Results headline row: transplanted | 46 | **44** |
| Machine-code paragraph: text-ports / total | 73 / 249 | **71 / 247** |
| Machine-code paragraph: transplanted | 46 | **44** |
| Machine-code paragraph: `madd` rows | "disclosed ports" | **superseded** (stated once, plainly) |
| Machine-code paragraph: evaluator `OK` | "All 249 received `OK`" | "All 249 answers (the current 247 plus the two now-superseded `madd` rows) received `OK`" |
| Architecture table: ARM / x86 / total | 118 / 131 / 249 | **117 / 130 / 247** |
| Coverage sentence | 27.73% | **27.51% (247/898)** |
| Solver split | 180 of 249 solver-free (included 2 `madd`) | **178 of 247 solver-free** (the two `madd` rows removed from the solver-free list) |
| Coverage-is-not-one-number | 249/249, 249/249, 0/249 | **247/247, 247/247, 0/247** |
| Token-detector sentence | 73 text-ports | **71 text-ports** |
| Provenance block | 73 ported / 46 transplanted | **71 ported / 44 transplanted** |
| Four-axis block items 1–3 | 249/249 | **247/247** |
| Four-axis block item 4 | 113/249; other 136 are 73 text-ports | **113/247; other 134 are 71 text-ports** |
| Cheated `ml_files` | 0/249 | **0/247** |

The plain superseded statement added to the machine-code paragraph:

> Two XCII.58 `madd` answers are **superseded**: they were accepted as disclosed ports of the upstream
> tactic bodies, but the current tree cannot re-emit them, so they are no longer counted as accepted
> coverage;

The only remaining `249` in `README.md` is the historical clause in that same paragraph
("All 249 answers (the current 247 plus the two now-superseded `madd` rows) received `OK`"), which is
stated as history and explicitly reconciled to the current 247.

## 4. Stale-figure sweep

```
$ git --no-optional-locks grep -n -I -E \
  '249 ?/ ?898|249/898|249 accepted|249 in total|249 received|249/249|180 of 249|113/249|0/249|27\.73|46 transplanted|73 accepted text-ports|73 text-ports|118 \| 463|131 \| 435' \
  -- . ':!research/receipts/*' ':!TODO.md' ':!tests/fixtures/*' ':!research/obligations.json' ':!.bench/*'
```

Only `README.md` (current-state claims, all fixed above) and `CHANGELOG.md:12` (the released
`[0.4.0]` entry, intentionally preserved as the historical record for the published crate) matched.
`TODO.md` hits were unrelated numeric substrings (`19,973,249`, `674,249`); `research/obligations.json`
and `tests/fixtures/*` hits were digest/counter substrings, not coverage claims.

## 5. CHANGELOG `[Unreleased]` content

Added above `## [0.4.0] — 2026-12-04`, recording:

- (a) the subtraction-coefficient defect and its fix — sign derived from the decoded `adcs`/`sbcs`
  (x86 `adc`/`sbc`) chain in `arith_b_coefficient` (`src/tools/emit.rs`); tests
  `the_second_operand_sign_is_read_from_the_decoded_carry_chain` and
  `a_form_that_disagrees_with_its_carry_chain_is_refused`.
- (b) `tests/provenance_independence.rs` — executable construction paths must not read provenance
  metrics (`the_construction_path_does_not_read_provenance_metrics`).
- (c) the typed `CapturedResidual::Unobservable` residual in `src/bin/residual_loop.rs` — an unparsable
  capture is never a zero residual (`an_unparsable_capture_is_unobservable_and_not_zero`).
- (d) the two `bignum_madd` rows moved to `superseded`, so the working accepted count is 247
  (2 superseded, 649 unsupported of 898; 247/898 = 27.51%).
- (e) the published 0.4.0 crate remains the earlier snapshot; the `[0.4.0]` entry is not rewritten.

## 6. Guards (actual output)

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 900 4G -- \
    cargo test --offline --test axis_a_ledger
running 7 tests
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=3845925 rc=0 sampled_group_peak_rss_kb=25408 max_process_vmhwm_kb=0

$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 900 4G -- \
    cargo test --offline --test provenance_span
running 11 tests
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
cap.sh: group=3845987 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

$ bash tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
    --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit --require-count 6
ROUTE_CONTRACT_OK
EXIT=0
```

The full suite was not run (the two target guards plus the routing contract are the specified gates and
all pass).
