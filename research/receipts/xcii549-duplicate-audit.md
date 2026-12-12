# XCII.549 — duplicate audit of the earlier held-out sets

Date: 2026-12-12
Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (not switched)
Scope: T11.94.13. Does the seed-5333 population (register 5331, schedule 5332,
substitution 5333) contain executable objects byte-identical to the development
population (XCII.464)?

## Method

Object digests are read from the recorded manifests and compared as sets. No
proof is run and no `.ml` file is read.

```
$ python3 - <<'EOF'
import json
def rows(p):
    d=json.load(open(p)); return d.get('variants') or d.get('entries') or []
dev=rows('research/experiments/xcii464/variant-manifest.json')
known={r['object_sha256'] for r in dev}
for p in ('research/experiments/xcii533/variant-manifest.json',
          'research/experiments/xcii548/variant-manifest.json'):
    rs=rows(p)
    for op in sorted({r['operator'] for r in rs}):
        sub=[r for r in rs if r['operator']==op]
        newobj=[r for r in sub if r['object_sha256'] not in known]
        print(p.split('/')[-2], op, len(sub), 'new-object', len(newobj),
              'repeat', len(sub)-len(newobj))
EOF
```

## Result (verbatim)

```
dev objects 150
xcii533 instruction_substitution 50 new-object 29 repeat 21
xcii533 register_permutation 50 new-object 50 repeat 0
xcii533 schedule_reordering 50 new-object 34 repeat 16
xcii548 instruction_substitution 48 new-object 48 repeat 0
xcii548 register_permutation 50 new-object 50 repeat 0
xcii548 schedule_reordering 50 new-object 50 repeat 0
```

## What it does and does not change

| Operator | Objects | New vs XCII.464 | Repeats | Checked (XCII.533) | Checked among new objects |
|---|---:|---:|---:|---:|---:|
| register permutation | 50 | 50 | 0 | 50 | **50/50 (100%)** |
| instruction substitution | 50 | 29 | 21 | 50 | **29/29 (100%)** |
| schedule reordering | 50 | 34 | 16 | 25 | **15/34 (44.1%)** |

* The **register 50/50 and substitution 50/50 stand over unique objects**: every
  new object was checked. The repeated substitution objects are also checked, but
  they are not independent evidence and are not counted in the unique-object
  figure.
* Only the **schedule** figure shrinks under deduplication, from 25/50 to
  **15/34**, consistent with XCII.545's deduplicated reading.
* The XCII.548 population was generated with deduplication enforced; its
  schedule arm (seed 5335) is 29/50 checked on 50 new objects, which is the
  current single-engine held-out number. The substitution arm is partially run
  (18/18 attempted checked) and the register arm is not run.

**Boundary.** This is a digest-level audit of recorded manifests. It does not
re-run any proof and does not establish that two objects with different digests
have different semantics. Coverage stays 256/898.
