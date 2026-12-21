# XCII.557 — pooled reordering rate and exit-region tag stratification

Generated deterministically by `research/experiments/xcii557/pool.py` from the
recorded manifests and decoded objects. No HOL run, no emitter rebuild.

## Population and deduplication

Operator: `schedule_reordering`. XCII.548 contributes only its pre-drift rows.

| seed | rows | unique objects | duplicates removed |
| ---: | ---: | ---: | ---: |
| 5332 | 2 | 2 | 0 |
| 5334 | 2 | 2 | 0 |
| 5335 | 3 | 3 | 0 |
| **pooled** | 7 | 7 | 0 |

Deduplicated by `object_sha256`. Status conflicts across duplicates: 0.

## Exit boundary (decoded baseline)

Principal loop back-edge: `jne <loop>`. Test instruction at `0x8` (index 2); function ends at `0x14`.

Decoded exit-region window:

```
   8: cmp rax, rdx
   c: jne <loop>
  10: pop rbx
  14: ret
```

## Pooled pass rate (Wilson 95%)

The all-seed pooled rate mixes populations (three seeds, two of them blended or
partially frozen) and four engine identities. It is not a single-engine number.

| pool | checked/total | rate [95% CI] |
| --- | ---: | --- |
| all seeds pooled | 5/7 = 0.7143 [0.3589, 0.9178] |
| engine 5332-phase1 (seed 5332) | 1/1 = 1.0000 [0.2065, 1.0000] |
| engine 5332-phase2 (seed 5332) | 0/1 = 0.0000 [0.0000, 0.7935] |
| engine 5334 (seed 5334) | 1/2 = 0.5000 [0.0945, 0.9055] |
| engine 5335 (seed 5335) | 3/3 = 1.0000 [0.4385, 1.0000] |

Per seed (for reconciliation; not the pooled estimate):

| seed | checked/total | rate [95% CI] |
| ---: | ---: | --- |
| 5332 | 1/2 = 0.5000 [0.0945, 0.9055] |
| 5334 | 1/2 = 0.5000 [0.0945, 0.9055] |
| 5335 | 3/3 = 1.0000 [0.4385, 1.0000] |

## Tag stratification

Tags are assigned from the decoded object against the fixed baseline exit
boundary. `undecodable` is retained in every denominator.

Pooled:

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 2 | 0 | 2 | 1.0000 |
| moved-into-exit | 0 | 1 | 1 | 0.0000 |
| moved-out-of-exit | 1 | 0 | 1 | 1.0000 |
| within-exit | 0 | 1 | 1 | 0.0000 |
| mixed | 1 | 0 | 1 | 1.0000 |
| undecodable | 1 | 0 | 1 | 1.0000 |

Seed 5332:

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 1 | 0 | 1 | 1.0000 |
| moved-into-exit | 0 | 0 | 0 | 0.0000 |
| moved-out-of-exit | 0 | 0 | 0 | 0.0000 |
| within-exit | 0 | 1 | 1 | 0.0000 |
| mixed | 0 | 0 | 0 | 0.0000 |
| undecodable | 0 | 0 | 0 | 0.0000 |

Seed 5334:

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 0 | 0 | 0 | 0.0000 |
| moved-into-exit | 0 | 1 | 1 | 0.0000 |
| moved-out-of-exit | 1 | 0 | 1 | 1.0000 |
| within-exit | 0 | 0 | 0 | 0.0000 |
| mixed | 0 | 0 | 0 | 0.0000 |
| undecodable | 0 | 0 | 0 | 0.0000 |

Seed 5335:

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 1 | 0 | 1 | 1.0000 |
| moved-into-exit | 0 | 0 | 0 | 0.0000 |
| moved-out-of-exit | 0 | 0 | 0 | 0.0000 |
| within-exit | 0 | 0 | 0 | 0.0000 |
| mixed | 1 | 0 | 1 | 1.0000 |
| undecodable | 1 | 0 | 1 | 1.0000 |

## Predictive statement

- Total failures: 2.
- Failures by tag: `exit-unchanged` 0, `moved-into-exit` 1, `moved-out-of-exit` 0, `within-exit` 1, `mixed` 0, `undecodable` 0.
- Dominant failure tag: `within-exit` (0.5000 of all failures).
- Failures in crossing-only tags (`moved-into-exit`, `moved-out-of-exit`, `within-exit`): 2.
- Tags with zero variants: none.

Failures are not concentrated in one tag (largest share 50.0% in `within-exit`).

Some variants fall in a crossing-only tag.

But `within-exit` is also 14.3% of the population and has the lower pass rate (0.0%); `exit-unchanged` 2 objects, 100.0% pass; `moved-into-exit` 1 objects, 0.0% pass; `moved-out-of-exit` 1 objects, 100.0% pass; `mixed` 1 objects, 100.0% pass; `undecodable` 1 objects, 100.0% pass. The failures are therefore not produced by a reordering that crosses the decoded exit boundary: they occur predominantly where the exit instructions are byte-identical to the baseline. The tag does not explain the failures as an exit-crossing event.

