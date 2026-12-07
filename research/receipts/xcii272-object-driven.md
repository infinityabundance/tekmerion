# XCII.272 — Object-driven construction for the ARM arithmetic family (T11.50.1, second milestone)

- **Date:** 2026-12-07
- **Branch:** `staging` (working tree only; **not committed or pushed**)
- **Base:** `0054443` (`git status` clean before the work)
- **Scope:** `src/tools/emit.rs`, `tests/xcii271_external_spec.rs` (two
  initialiser fields only), new `tests/xcii272_object_driven.rs`, new reviewed
  inputs under `tests/fixtures/`, this receipt. No change to the madd answer,
  coverage, kernel files, or sealed artifacts.
- **Cap:** every build/test run below went through `tools/cap.sh 12G --` (or
  `tools/cap.sh --timeout … 12G --`). Before the runs `free -g` reported
  `125 total / 82 available`, i.e. 6.8× the 12 G cap (the 3× floor is 36 G).

## What changed

### New CLI flags

`parse_emit_args` (shared by `run_arm` and `run_x86`) now accepts:

| Flag | Stored as | Meaning |
|---|---|---|
| `--object <path>` | `EmitArgs::object: Option<PathBuf>` | the ELF object to disassemble |
| `--op <name>` | `EmitArgs::op: Option<String>` | the operation token directly |

`--task` is now optional, **only** when `--object`, `--query` and `--theorem`
are all supplied. The parser enforces exactly that:

```text
ERROR --task is required unless --object, --query and --theorem are all supplied
```

A partial external specification (`--object` + `--query` but no `--theorem`, for
example) is rejected before construction.

`SpecOverride` gained:

```rust
pub struct SpecOverride {
    pub query: Option<String>,
    pub theorem: Option<String>,
    pub object: Option<PathBuf>,   // new
    pub op: Option<String>,        // new
}
```

### Resolution rules

- **Query / theorem:** external `--query`/`--theorem` when present; otherwise the
  problem set (which therefore still requires a task id). When all three of
  object + query + theorem are present, `problems.json` is **not loaded at all**.
- **Operation:** `spec_override.op` (`--op`) when set; otherwise the caller's
  token (`op_of(--task)` when a task exists); otherwise derived from the object
  stem (`bignum_<op>_…`). The operation used inside the base case is the override
  throughout.
- **Object:** explicit `--object` when set; otherwise the unchanged
  `object_for_declared` → `object_for` fallback.
- **Family:** derived from the object stem (`bignum_<op>_<family>.o`), falling
  back to the query's declared execution constant (`bignum_<op>_<family>_mc`).
  `arm_family(task)` is not consulted on the object-driven path.
- **Label:** when the object drives construction and no task id was supplied, a
  stable non-benchmark label is the theorem name (then the object stem). It is
  used for messages and `ArmInfo.task`; no benchmark task id is fabricated. When
  a caller *does* supply `--task`, that id is used as the label.
- **Early families:** the generic/variable-length add, the single-word family and
  the fixed-width family resolve their object as before (`word_object`, from the
  query's execution constant); each builder now accepts `Option<&Path>` and uses
  the explicit object when one is given. This is required because
  `arm.bignum_add` takes the short-predicate route, not the base case.

### Guard handling

`policy.check_task` is skipped only for a **synthetic** label, defined precisely
as “object-driven **and** no task id was supplied” (the CLI passes `""` when
`--task` is absent). A caller-supplied task id is still checked, so enabling
object-driven construction cannot weaken an existing guard. The object-driven
path relies on the existing `policy.check_object(&obj, Some(&s2n(repo)))`, which
is applied in every branch, including the early families.

This is safe because the guard is artifact-based: the object path is the thing
that carries a held-out marker. Evidence (default Develop policy, held-out marker
`25519`):

```text
$ target/debug/emit --object .bench/s2n-bignum/arm/curve25519/bignum_add_p25519.o \
      --query /tmp/p25519_query.txt --theorem BIGNUM_ADD_P25519_CORRECT \
      --op add --mode answer --out /tmp/p25519_obj.tactic
refused: held-out marker "25519" in .bench/s2n-bignum/arm/curve25519/bignum_add_p25519.o
rc=1
```

In `--sealed-eval`, `check_object` for a marker-bearing path derives the task id
from the object path (`task_id_for_object`) and requires it to be manifest-listed
before `check_regular` opens it. Skipping `check_task` on a synthetic label does
not bypass that: the held-out object is still refused or manifest-gated. No guard
was weakened or removed.

## Byte-identity evidence

Baseline before the change: the default builds produced the same two anchor
hashes. After the change the no-`--task` path reproduces them.

### 1. ARM generic add, no `--task` (required)

```text
$ Q=.bench/xcii91/reemit/arm.bignum_add.BIGNUM_ADD_CORRECT/query.txt
$ target/debug/emit --object .bench/s2n-bignum/arm/generic/bignum_add.o \
      --query "$Q" --theorem BIGNUM_ADD_CORRECT --op add \
      --mode answer --out /tmp/add_obj.tactic
...
wrote /tmp/add_obj.tactic mode=answer task=BIGNUM_ADD_CORRECT accumulate=[] bytes=376129
$ sha256sum /tmp/add_obj.tactic
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/add_obj.tactic
$ wc -c /tmp/add_obj.tactic
376129 /tmp/add_obj.tactic
$ cmp /tmp/add_obj.tactic /tmp/add_base.tactic && echo 'add_obj == add_default'
add_obj == add_default
```

Required: `fec6d538…51e5`, 376129 B. **Match**, and byte-identical to the default
`--task arm.bignum_add.BIGNUM_ADD_CORRECT` build (`/tmp/add_base.tactic`,
captured before the change). The label is the theorem name, not a task id.

### 2. ARM madd, default path unchanged (required)

```text
$ TEKMERION_STRICT_ZT=1 target/debug/emit \
      --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
      --out /tmp/x245i.tactic
...
wrote /tmp/x245i.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313
$ sha256sum /tmp/x245i.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/x245i.tactic
$ wc -c /tmp/x245i.tactic
470313 /tmp/x245i.tactic
```

Required: `9b72b5a0…f2d0`, 470313 B. **Match** (and `cmp` equal to the
pre-change madd build).

### 3. Fixed-width base case, object-driven equals default

The base case (where `arm_family` and `object_for_declared` used to live) was
also exercised no-`--task`:

```text
$ target/debug/emit --object .bench/s2n-bignum/arm/p256/bignum_add_p256.o \
      --query /tmp/p256_query.txt --theorem BIGNUM_ADD_P256_CORRECT \
      --op add --mode answer --out /tmp/p256_obj.tactic
wrote /tmp/p256_obj.tactic mode=answer task=BIGNUM_ADD_P256_CORRECT accumulate=[3, 4, 7, 8, 10, 12, 13, 15, 16] bytes=379757
$ sha256sum /tmp/p256_obj.tactic /tmp/p256_default.tactic
c1f2a4bcf2aaebc371aa4ba0bcc09851a24b0499bd3bd0d1d545035bbd9c5305  /tmp/p256_obj.tactic
c1f2a4bcf2aaebc371aa4ba0bcc09851a24b0499bd3bd0d1d545035bbd9c5305  /tmp/p256_default.tactic
cmp: p256 object-driven == default
```

### 4. Controls

```text
$ target/debug/emit --object .bench/s2n-bignum/arm/generic/does_not_exist.o \
      --query "$Q" --theorem BIGNUM_ADD_CORRECT --op add --mode answer --out /tmp/nope.tactic
refused: cannot stat .bench/s2n-bignum/arm/generic/does_not_exist.o: No such file or directory (os error 2)
rc=1

$ target/debug/emit --query "$Q" --theorem BIGNUM_ADD_CORRECT --op add \
      --mode answer --out /tmp/nope2.tactic
ERROR --task is required unless --object, --query and --theorem are all supplied
rc=2

$ target/debug/emit --object .bench/s2n-bignum/arm/generic/bignum_add.o \
      --query "$Q" --op add --mode answer --out /tmp/nope3.tactic
ERROR --task is required unless --object, --query and --theorem are all supplied
rc=2
```

A non-existent `--object` is an error, never a fallback; a partial external
specification is refused at argument parsing.

## Test: `tests/xcii272_object_driven.rs`

Two tests drive the real CLI in a hermetic temporary repository root
materialised from `tests/fixtures/` (`corpus::materialise_bench_inputs`, plus
`tools/*.ml` and a stub `Cargo.toml` so `guard::repo_root()` stops there):

1. **Generic `arm.bignum_add`, no `--task`.** Runs
   `--object … --query … --theorem BIGNUM_ADD_CORRECT --op add` and asserts the
   output is exactly the recorded default answer: SHA-256
   `fec6d538…51e5` and length 376129. It also asserts the stdout label is
   `task=BIGNUM_ADD_CORRECT` and is **not** `task=arm.bignum_add.…`.
   Controls: a non-existent `--object` fails and writes nothing; dropping
   `--theorem` (while no `--task` is present) fails with the `--task is required`
   message.
2. **Fixed-width `arm.bignum_add_p256`, no `--task`.** Runs the default
   `--task` build and the object-driven build in the same root and asserts they
   are byte-equal and equal to the tracked
   `tests/fixtures/answers/arm/bignum_add_p256.answer.txt`.

The generic object is committed at
`tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o`
(`sha256 69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1`,
1800 B, byte-identical to the live `.bench` object) and is therefore pinned by
the existing `fixture_inputs_match_the_live_bench_when_present` test. The query
is committed at `tests/fixtures/xcii272/generic_add_query.txt`
(`sha256 96992821f3b15a8578cacf2aaefeab5ebb3083d191f998a08f6d0a3003fa339a`,
1086 B); the new test asserts it is byte-identical to the live
`.bench/xcii91/reemit/arm.bignum_add.BIGNUM_ADD_CORRECT/query.txt` when the live
bench is present.

Results:

```text
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii272_object_driven
running 2 tests
test generic_add_object_driven_reproduces_the_default_answer ... ok
test fixed_width_add_object_driven_matches_the_default_answer ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Required subset (acceptance 4):

```text
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline \
      --test xcii272_object_driven --test xcii271_external_spec \
      --test tools_emit --test xcii245_zero_trip
     Running tests/tools_emit.rs
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/xcii245_zero_trip.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/xcii271_external_spec.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/xcii272_object_driven.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=2276234 rc=0 ...
```

Full suite and clippy:

```text
$ tools/cap.sh --timeout 3600 12G -- cargo test --offline
# 180 binaries reported "test result: ok"; 0 lines contain FAILED; rc=0.

$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 10.17s
cap.sh: group=2279000 rc=0 ...
# 0 warning/error lines.
```

Final tree state:

```text
$ git --no-pager diff --stat
 src/tools/emit.rs              | 391 +++++++++++++++++++++++++++++++++++++++--------------
 tests/xcii271_external_spec.rs |   4 +
 2 files changed, 309 insertions(+), 86 deletions(-)
$ git status --short
 M src/tools/emit.rs
 M tests/xcii271_external_spec.rs
?? tests/fixtures/bench/s2n-bignum/arm/generic/
?? tests/fixtures/xcii272/
?? tests/xcii272_object_driven.rs
```

`tests/xcii271_external_spec.rs` changed only to initialise the two new
`SpecOverride` fields (`object: None, op: None`); its assertions are unchanged.
The `src/tools/emit.rs` change is spliced by exact-match replacement; the diff is
surgical (305 insertions / 86 deletions, the deletions being the relocated
operation-token list and replaced blocks), not a whole-file reflow.

## Scope note — what this milestone does and does not remove

Construction for the **ARM arithmetic family** no longer requires a benchmark
task id: the object, query and theorem are external, the operation comes from
`--op` (or the object stem), and the family comes from the object/query. The
generic `arm.bignum_add` and the fixed-width `arm.bignum_add_p256` both reproduce
their default answers byte for byte with no `--task`.

Deliberately still out of scope, as follow-ons:

- **Other families.** Object-driven construction is demonstrated for the ARM
  arithmetic add (short/variable-length and fixed-width). The x86 emitter still
  requires `--task`; its base case does not consume `--object` yet (the shared
  early-family builders do). Other ARM families (mul/sqr/mod/mont*, byte order)
  have not been re-measured under object-driven construction.
- **Task-keyed close selection.** The p25519 algebraic/seeded entry points are
  keyed by task id (`ALGEBRAIC_CLOSE_TASKS` / `SEEDED_CLOSE_TASKS`), which the
  object-driven path refuses to fabricate. Under the default Develop guard those
  objects are held out by path anyway (see the refusal above), so this milestone
  neither reaches nor changes them. Reproducing the task-keyed gated close
  without a task id is a follow-on.
- **Final re-freeze.** **The XCII.269 freeze is superseded by this source change
  and must be re-taken before the pilot.** The emitted bytes for the measured
  tasks are unchanged (evidenced above), but the freeze covers the engine source
  as well as the answers, so the source edit requires a fresh freeze.
