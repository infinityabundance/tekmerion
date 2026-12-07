# XCII.271 — External specification input for the emitters (T11.50.1, first milestone)

- **Date:** 2026-12-07
- **Branch:** `staging` (working tree only; **not committed or pushed**)
- **Base:** `42baeb3` (`git status` clean before the work)
- **Scope:** `src/tools/emit.rs`, new `tests/xcii271_external_spec.rs`, this
  receipt. No change to the madd answer, the freeze, coverage, kernel files, or
  sealed artifacts.
- **Cap:** every build and test run below went through `tools/cap.sh 12G --`.
  Before the runs `free -g` reported `125 total / 81 available`, i.e. 6.75× the
  12 G cap (the 3× floor is 36 G).

## What changed

### New CLI flags

`parse_emit_args` (shared by `run_arm` and `run_x86`) now accepts:

| Flag | Stored as | Meaning |
|---|---|---|
| `--query <path>` | `EmitArgs::query_file: Option<PathBuf>` | file whose **entire contents** are the formal query text |
| `--theorem <name>` | `EmitArgs::theorem: Option<String>` | the HOL theorem name directly |

`--task` remains required (guard policy, `op_of`, family parsing, messages).
When both external inputs are supplied, the query and theorem are taken **only**
from the files: `query_of`/`theorem_of` are never called for that build.

### Override plumbing

`src/tools/emit.rs`:

```rust
#[derive(Default, Clone, Debug)]
pub struct SpecOverride {
    pub query: Option<String>,
    pub theorem: Option<String>,
}

pub fn build_arm(op, task, policy, repo) -> Result<ArmInfo> {
    build_arm_with_spec(op, task, policy, repo, &SpecOverride::default())
}
pub fn build_arm_with_spec(op, task, policy, repo, spec_override: &SpecOverride) -> Result<ArmInfo>;

pub fn build_x86(op, task, policy, repo) -> Result<X86Info> {
    build_x86_with_spec(op, task, policy, repo, &SpecOverride::default())
}
pub fn build_x86_with_spec(op, task, policy, repo, spec_override: &SpecOverride) -> Result<X86Info>;
```

Inside each `*_with_spec`, only the query/theorem source changes:

```rust
let query = match &spec_override.query {
    Some(q) => q.clone(),
    None => query_of(&problems, task)?.to_string(),
};
let theorem = match &spec_override.theorem {
    Some(t) => t.clone(),
    None => theorem_of(&problems, task)?.to_string(),
};
```

`emit_arm`/`emit_x86` build the override with `spec_override_from_args`, which
reads the `--query` file (`fs::read_to_string`; an unreadable/missing file is an
error, never a fallback) and clones `--theorem`.

`object_for_declared` now takes the resolved `query: &str` instead of calling
`query_of` itself, so the external text is the one used to resolve the declared
MC program. The existing four-argument `build_arm`/`build_x86` are thin wrappers
over the default (`SpecOverride::default()`), so every existing caller and test
is unchanged.

The first `edit_file` attempt on the huge `emit.rs` triggered a whole-file
rustfmt-style reflow (the documented pitfall). The file was restored with
`git checkout` and the change was spliced by exact-match replacement. Final
diff: **87 insertions, 8 deletions** in `src/tools/emit.rs`.

## Byte-identity evidence

Baseline (before the change, same binary path) already produced the two target
hashes; after the change the external path reproduces them.

### 1. ARM add from external files (required hash)

Verbatim command and output:

```text
$ Q=.bench/xcii91/reemit/arm.bignum_add.BIGNUM_ADD_CORRECT/query.txt
$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT \
      --query "$Q" --theorem BIGNUM_ADD_CORRECT --mode answer \
      --out /tmp/add_ext.tactic
...
wrote /tmp/add_ext.tactic mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376129
$ sha256sum /tmp/add_ext.tactic
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/add_ext.tactic
$ wc -c /tmp/add_ext.tactic
376129 /tmp/add_ext.tactic
```

Required: `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5`,
376129 B. **Match.** The query file used is byte-equal to the problem-set query
(checked with a JSON read: 1086 bytes, `equal=True`).

### 2. ARM madd, default path (required hash)

```text
$ TEKMERION_STRICT_ZT=1 target/debug/emit \
      --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
      --out /tmp/x245h.tactic
...
wrote /tmp/x245h.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313
$ sha256sum /tmp/x245h.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/x245h.tactic
$ wc -c /tmp/x245h.tactic
470313 /tmp/x245h.tactic
```

Required: `9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0`,
470313 B. **Match.**

### 3. madd from external files also equals the default

```text
$ Q=.bench/xcii146/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt
$ TEKMERION_STRICT_ZT=1 target/debug/emit \
      --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
      --query "$Q" --theorem BIGNUM_MADD_CORRECT --mode answer \
      --out /tmp/x245h_ext.tactic
...
wrote /tmp/x245h_ext.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313
$ sha256sum /tmp/x245h_ext.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/x245h_ext.tactic
$ cmp /tmp/x245h_ext.tactic /tmp/x245h.tactic && echo 'madd_ext == madd_default'
madd_ext == madd_default
$ cmp /tmp/add_ext.tactic /tmp/add_base.tactic && echo 'add_ext == add_default'
add_ext == add_default
```

(`/tmp/add_base.tactic` was the pre-change default build, same
`fec6…51e5` hash.)

## Test: `tests/xcii271_external_spec.rs`

The test file exercises the flags two ways and states which is which:

1. **ARM, real CLI.** A hermetic temp repository is materialised from
   `tests/fixtures/bench` + `tests/fixtures/problems.json` + `tools/*.ml` (with a
   stub `Cargo.toml` so `guard::repo_root()` stops there). The test writes the
   query to `query.txt` and runs `CARGO_BIN_EXE_emit` twice — default vs
   `--query`/`--theorem` — then asserts the two answer files are byte-equal and
   equal to `tests/fixtures/answers/arm/bignum_add_p256.answer.txt`.
2. **x86, public builder.** `build_x86` vs `build_x86_with_spec` on
   `x86.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT`, comparing
   `inlined_answer` output and the tracked x86 answer. The fixture x86 tasks all
   carry the default held-out marker `25519`, so the default Develop guard
   refuses them before the emitter runs; the test pins an explicit non-matching
   held-out marker (`secp256k1`) and isolates the override plumbing. The ARM
   CLI test above is the one that runs under the default guard.
3. **Load-bearing control (both).** The same build with a query file containing
   `this is not a formal specification` must fail; a silent fall-back to the
   problem-set query would make it succeed.

Results:

```text
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii271_external_spec
running 2 tests
test x86_external_query_and_theorem_reproduce_the_answer ... ok
test arm_external_query_and_theorem_reproduce_the_answer ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Required trio (acceptance 4):

```text
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline \
      --test xcii271_external_spec --test tools_emit --test xcii245_zero_trip
     Running tests/tools_emit.rs
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/xcii245_zero_trip.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/xcii271_external_spec.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=2176595 rc=0 ...
```

Full suite and clippy:

```text
$ tools/cap.sh --timeout 3600 12G -- cargo test --offline
# 179 test binaries reported "test result: ok"; 0 lines contain FAILED; rc=0.

$ tools/cap.sh --timeout 3600 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.67s
cap.sh: group=2209268 rc=0 ...
# 0 warning/error lines.
```

Final tree state:

```text
$ git --no-pager diff --stat
 src/tools/emit.rs | 95 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-------
 1 file changed, 87 insertions(+), 8 deletions(-)
$ git --no-optional-locks status --short
 M src/tools/emit.rs
?? tests/xcii271_external_spec.rs
```

## Scope note — what this milestone does and does not remove

This milestone removes the dependency on `problems.json` **for the formal query
and the theorem name**: when `--query` and `--theorem` are supplied, the
construction reads exactly those files and does not call `query_of` or
`theorem_of` for them. Emission is unchanged when the file contents equal the
problem-set values (proved by the two byte-identical acceptance runs above).

Still using the benchmark problem set / task id, deliberately, pending the next
milestone (T11.50.1):

- `--task` is still required and still drives the guard policy, messages,
  `op_of(task)`, and `arm_family`/`x86_family`.
- The **object** is still resolved through the problem set's
  `inlined_locations` (`object_for_declared`) with the `object_for` search as
  the fallback; `problems.json` is still loaded for this. Resolving the object
  from an explicit path, and deriving `op` from the structure (no `--task`), is
  the next milestone.
- x86 `build_x86_with_spec` still loads `problems.json` at entry (existing
  behaviour) even though it no longer takes query/theorem from it; it does not
  use the loaded values when both overrides are present.

The guard was not bypassed or weakened for the acceptance commands: both run
under the default Develop policy and are not held out. The only explicit
held-out override is inside the x86 unit-style test, where the fixture tasks are
held out by default; that is stated in the test itself.
