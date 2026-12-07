# XCII.274 — object-driven construction for the x86 emitter (T11.50.1.5)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, working tree based on `fc4e5ea` (changes uncommitted; not pushed).
- **Deliverable:** thread the object-driven flags through `emit_x86` so it constructs
  from `--object`/`--query`/`--theorem`/`--op` with no `--task`, exactly as `emit_arm`
  does (XCII.272). No proof is claimed and no target is run through HOL.
- **Result in one line:** the x86 CLI gap recorded in XCII.273 §3 is closed. The
  object-driven x86 add reproduces the 372319-byte anchor, the other three add/sub
  anchors are unchanged on the `--task` path, and five of the six x86 sealed targets now
  refuse **structurally at the spec/region parser** (the sixth parses and falls through
  to the reference fallback, which emits a tactic that refuses at HOL time).

## 1. Change

`src/tools/emit.rs` only (96 insertions, 21 deletions):

- `build_x86_with_spec` now mirrors `build_arm_with_spec`: it computes
  `synthetic_task = object_driven && task.is_empty()`, skips `policy.check_task` only
  for that synthetic label, loads `problems.json` only for fallbacks, takes `query` /
  `theorem` / `op` from the `SpecOverride`, and labels the build with the theorem name
  (then the object stem), never a fabricated benchmark task id.
- The bignum path now parses the specification *before* resolving the family/object
  (matching ARM). With an explicit object it derives the family via
  `family_from_object`, uses the object directly, and still runs `policy.check_object`.
  The caller-supplied `--task` path keeps the pre-existing `x86_family`/`object_for`
  resolution unchanged.
- `emit_x86` now derives `op` from `--op`, else `op_of(--task)`, else the object stem,
  and calls `build_x86_with_spec` with `args.task.as_deref().unwrap_or("")`.

No coverage, kernel, benchmark, or sealed artefact was modified. `.bench/` was read
only. New hermetic fixtures were added under `tests/fixtures/` (see §4).

## 2. Anchor evidence (verbatim)

Environment before the runs: `free -g` reported `available 81`; every command ran
under `tools/cap.sh 12G` and one process at a time.

### 2.1 Object-driven x86 add (no `--task`)

```
target/debug/emit_x86 \
  --object .bench/s2n-bignum/x86/generic/bignum_add.o \
  --query .bench/xcii96/wd/x86.bignum_add.BIGNUM_ADD_CORRECT/query.txt \
  --theorem BIGNUM_ADD_CORRECT --op add --mode answer --out /tmp/x86_obj.tactic
```

- rc `0`; last line
  `wrote /tmp/x86_obj.tactic mode=answer task=BIGNUM_ADD_CORRECT entry=0 last=29 neg=false accumulate=[] bytes=372319`
- `sha256sum` = `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479`
  (372319 B) — the pinned anchor.
- The label is `BIGNUM_ADD_CORRECT`, not `x86.bignum_add.BIGNUM_ADD_CORRECT`.

### 2.2 Default-path anchors (unchanged)

All four were produced through the normal `--task` path; the first is also reproduced
by the object-driven path above.

| task | bytes | sha256 |
|---|---:|---|
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | 372319 | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | 376452 | `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355` |
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | 373177 | `9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc` |
| `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | 377206 | `035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc` |

The three non-add outputs were also compared byte-for-byte against the pre-change
baselines (`cmp`): identical.

## 3. Object-driven probe of the six x86 sealed targets

Command template (no `--task`; object/query/theorem from `research/sealed/`, `--op`
from the manifest):

```
target/debug/emit_x86 --object <object> \
  --query research/sealed/queries/<task>.txt \
  --theorem <THEOREM> --op <op> --mode answer --out /tmp/probe_x86_<op>.tactic
```

| target | object | rc | last-line outcome |
|---|---|---:|---|
| `x86.bignum_cdiv` | `x86/generic/bignum_cdiv.o` | 1 | `unrecognised postcondition equality shape` |
| `x86.bignum_cmnegadd` | `x86/generic/bignum_cmnegadd.o` | 1 | `unrecognised postcondition equality shape` |
| `x86.bignum_cmod` | `x86/generic/bignum_cmod.o` | 1 | `cannot find nonoverlapping shape in query` |
| `x86.bignum_kmul_16_32` | `x86/fastmul/bignum_kmul_16_32.o` | 0 | wrote 349446 B; tactic tail `kmul: unknown operation` |
| `x86.bignum_modexp` | `x86/generic/bignum_modexp.o` | 1 | `cannot find nonoverlapping shape in query` |
| `x86.bignum_montredc` | `x86/generic/bignum_montredc.o` | 1 | `REFUSED by structure: "BIGNUM_MONTREDC_CORRECT" returns at offset 0x17c but the postcondition names pc + 0x16e (stated exit 0x16e is not the epilogue entry: 0x16e is "add", not a pop)` |

Notes, stated plainly:

- **No target says `--task is required` any more.** All six reach the spec/region
  parser.
- `cdiv`, `cmnegadd`, `cmod`, `modexp` refuse in the same two spec-shape classes the
  ARM probes hit (XCII.273 §3). `montredc` reaches `build_short` and refuses on the
  declared exit offset: the sealed query names `pc + 0x16e`, while the object's `ret`
  is at `0x17c` (the object SHA matches the manifest, so this is a query/route
  structural mismatch, not drift).
- `kmul_16_32` is the exception: its fixed-size product postcondition parses and the
  build falls through to the reference close, which emits a tactic whose body ends in
  `kmul: unknown operation`. **This is not a proof and no result is claimed.** It is
  reachable only because `--op kmul` bypasses `op_of`, which does not admit `kmul`.
- No tactic was run through HOL; these are emitter-level outcomes only.

## 4. Tests and validation

New hermetic test `tests/xcii274_object_driven_x86.rs` (mirrors XCII.272) with pinned
fixtures:

- `tests/fixtures/bench/s2n-bignum/x86/generic/bignum_add.o`
  (`b43f124749a231d992a08ca9f770cf166ff86f10d409d57a832a08091ee24490`, 1656 B)
- `tests/fixtures/xcii274/x86_generic_add_query.txt`
  (`62a5550b0ed0116e252b3bb57eb5e7c889acb5b26483bc8a1aef14ccf1a53351`, 1084 B)

The test asserts: object-driven add equals the pinned anchor and the default `--task`
output; a non-existent `--object` is an error with no output; a `--task`-less
invocation missing `--object` or `--theorem` is rejected by argument parsing.

Commands (all under `tools/cap.sh`, offline):

```
tools/cap.sh 12G -- cargo test --offline --test xcii274_object_driven_x86 \
    --test xcii272_object_driven --test tools_emit --test xcii245_zero_trip
# 1 + 2 + 15 + 5 passed, 0 failed (cap rc=0)

tools/cap.sh 12G -- cargo test --offline       # full suite: 1668 passed, 0 failed (181 test-result lines; cap rc=0)
tools/cap.sh 12G -- cargo clippy --offline --all-targets   # clean, no warnings
```

`git diff --stat` for the source change: `src/tools/emit.rs | 117 +++++---`
(96 insertions, 21 deletions); the test and fixtures are new untracked files.

## 5. Scope and freeze

- No sealed target was proved; no `proved`/`refused` pilot row is claimed.
- **The XCII.269 freeze is superseded** by XCII.271/272 (and this milestone): the
  trusted base changed, so **a re-freeze must be taken before any pilot run.** This
  task did not re-freeze and does not authorise a pilot.
- Follow-on (unchanged from XCII.273): teach `parse_spec` the four unrecognised
  postcondition shapes and the missing `nonoverlapping` form, and register a route for
  `kmul`/the montredc exit convention.
