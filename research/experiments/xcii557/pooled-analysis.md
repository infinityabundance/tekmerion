# XCII.557 — pooled reordering rate and exit-region tag stratification

Generated deterministically by `research/experiments/xcii557/pool.py` from the
recorded manifests and decoded objects. No HOL run, no emitter rebuild.

## Population and deduplication

Operator: `schedule_reordering`. XCII.548 contributes only its pre-drift rows.

| seed | rows | unique objects | duplicates removed |
| ---: | ---: | ---: | ---: |
| 5332 | 50 | 50 | 0 |
| 5334 | 50 | 50 | 0 |
| 5335 | 50 | 50 | 0 |
| **pooled** | 150 | 150 | 0 |

Deduplicated by `object_sha256`. Status conflicts across duplicates: 0.

## Exit boundary (decoded baseline)

Principal loop back-edge: `jb     <Lbignum_madd_outerloop>`. Test instruction at `0x80` (index 42); function ends at `0x92`.

Decoded exit-region window:

```
  80: cmp    %rdi,%r10
  83: jb     <Lbignum_madd_outerloop>
  85: mov    %r13,%rax
  88: pop    %r15
  8a: pop    %r14
  8c: pop    %r13
  8e: pop    %r12
  90: pop    %rbp
  91: pop    %rbx
  92: ret
```

## Pooled pass rate (Wilson 95%)

The all-seed pooled rate mixes populations (three seeds, two of them blended or
partially frozen) and four engine identities. It is not a single-engine number.

| pool | checked/total | rate [95% CI] |
| --- | ---: | --- |
| all seeds pooled | 68/150 = 0.4533 [0.3758, 0.5332] |
| engine 5332-phase1 (seed 5332) | 16/26 = 0.6154 [0.4253, 0.7757] |
| engine 5332-phase2 (seed 5332) | 9/24 = 0.3750 [0.2116, 0.5729] |
| engine 5334 (seed 5334) | 14/50 = 0.2800 [0.1747, 0.4167] |
| engine 5335 (seed 5335) | 29/50 = 0.5800 [0.4423, 0.7062] |

Per seed (for reconciliation; not the pooled estimate):

| seed | checked/total | rate [95% CI] |
| ---: | ---: | --- |
| 5332 | 25/50 = 0.5000 [0.3664, 0.6336] |
| 5334 | 14/50 = 0.2800 [0.1747, 0.4167] |
| 5335 | 29/50 = 0.5800 [0.4423, 0.7062] |

## Tag stratification

Tags are assigned from the decoded object against the fixed baseline exit
boundary. `undecodable` is retained in every denominator.

Pooled:

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 36 | 71 | 107 | 0.3364 |
| moved-into-exit | 0 | 0 | 0 | 0.0000 |
| moved-out-of-exit | 0 | 0 | 0 | 0.0000 |
| within-exit | 0 | 0 | 0 | 0.0000 |
| mixed | 32 | 11 | 43 | 0.7442 |
| undecodable | 0 | 0 | 0 | 0.0000 |

Seed 5332:

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 13 | 24 | 37 | 0.3514 |
| moved-into-exit | 0 | 0 | 0 | 0.0000 |
| moved-out-of-exit | 0 | 0 | 0 | 0.0000 |
| within-exit | 0 | 0 | 0 | 0.0000 |
| mixed | 12 | 1 | 13 | 0.9231 |
| undecodable | 0 | 0 | 0 | 0.0000 |

Seed 5334:

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 7 | 34 | 41 | 0.1707 |
| moved-into-exit | 0 | 0 | 0 | 0.0000 |
| moved-out-of-exit | 0 | 0 | 0 | 0.0000 |
| within-exit | 0 | 0 | 0 | 0.0000 |
| mixed | 7 | 2 | 9 | 0.7778 |
| undecodable | 0 | 0 | 0 | 0.0000 |

Seed 5335:

| tag | checked | failed | total | pass rate |
| --- | ---: | ---: | ---: | ---: |
| exit-unchanged | 16 | 13 | 29 | 0.5517 |
| moved-into-exit | 0 | 0 | 0 | 0.0000 |
| moved-out-of-exit | 0 | 0 | 0 | 0.0000 |
| within-exit | 0 | 0 | 0 | 0.0000 |
| mixed | 13 | 8 | 21 | 0.6190 |
| undecodable | 0 | 0 | 0 | 0.0000 |

## Predictive statement

- Total failures: 82.
- Failures by tag: `exit-unchanged` 71, `moved-into-exit` 0, `moved-out-of-exit` 0, `within-exit` 0, `mixed` 11, `undecodable` 0.
- Dominant failure tag: `exit-unchanged` (0.8659 of all failures).
- Failures in crossing-only tags (`moved-into-exit`, `moved-out-of-exit`, `within-exit`): 0.
- Tags with zero variants: `moved-into-exit`, `moved-out-of-exit`, `within-exit`, `undecodable`.

Nearly all failures (86.6%) are in the `exit-unchanged` tag.

No variant is tagged moved-into-exit, moved-out-of-exit or within-exit alone: every reordering that crosses the boundary moves an instruction in both directions and is tagged mixed.

But `exit-unchanged` is also 71.3% of the population and has the lower pass rate (33.6%); `mixed` 43 objects, 74.4% pass. The failures are therefore not produced by a reordering that crosses the decoded exit boundary: they occur predominantly where the exit instructions are byte-identical to the baseline. The tag does not explain the failures as an exit-crossing event.

