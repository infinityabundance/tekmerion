# XCII.168 — silent capture failure, manifest closure, and obligation identity by role (T11.33.1–T11.33.3)

**Status: three measurement-honesty defects are closed. An extraction failure is
now `Unobservable` with its exception text, never an empty zero-goal residual; an
environment manifest records `closure=complete|open` (and a missing expected
file is an error that carries its path); and an obligation has an
`ObligationRole` derived from the goal's shape, so the same goal keeps its
identity at a different stack position. No proof, ledger, anchor or `emit`
template was touched; the six published anchors are byte-identical and the
ledger is untouched at 253.**

Branch `staging`, one commit (the commit that adds this receipt; see
`git log -1 --format=%H`). No branch was created.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before any run:

```
              total        used        free      shared  buff/cache   available
Mem:             125          99          21           0           5          25
Swap:            125         125           0
```

Available was **25 GB**, so the brief's formula gives `min(12G, 25/3) = 8G`.
Every build and test ran through `tools/cap.sh … 8G`, one at a time. The full
suite peaked at `sampled_group_peak_rss_kb=264684` (0.26 GB); the anchor
re-emission peaked at `sampled_group_peak_rss_kb=221320`. No HOL proof was
rebuilt; the stamped image and prelude were reused. `free -g` at the end:

```
              total        used        free      shared  buff/cache   available
Mem:             125         100          14           0           9          24
Swap:            125         124           0
```

## 2. What changed

```
 src/bin/capture_outcome.rs | 749 +++++++++++++++++++++++++++++++++++++++++++++++--
 tests/capture_outcome.rs   | 220 +++++++++++++++++++++++++++++++++++++++++++++
 tools/capture_emitted.sh   | 111 ++++++++++++++++++++++++++++++++++++++++------
 3 files changed, 1040 insertions(+), 40 deletions(-)
```

(before the receipt/TODO/CHANGELOG; no file outside the brief's write set was
modified.)

## 3. T11.33.1 — a silent extraction failure is `Unobservable`

### 3.1 The defect

`tools/capture_emitted.sh` generated:

```ocaml
(try let (_,gl,_) = hd (p()) in
     if gl = [] then print_string "===CLOSED===\n" else print_goalstack (p())
 with _ -> ());;
```

If `hd (p())` (or `print_goalstack`) raised, the handler printed **nothing**, so
the `===RESIDUAL=== … ===END===` block was empty. `capture_outcome` reads an
empty block as `Residual { subgoals: 0 }` — an unverified zero-goal residual that
looks like a measurement. The exception was invisible in the transcript.

### 3.2 The fix

The handler now propagates the exception *into the block*:

```ocaml
(try let (_,gl,_) = hd (p()) in
     if gl = [] then print_string "===CLOSED===\n" else print_goalstack (p())
 with exn ->
   (print_string "===EXTRACTION FAILURE===\n";
    print_string (Printexc.to_string exn);
    print_string "\n"));;
```

`capture_outcome` checks the marker immediately after the tactic-exception
check (a non-zero exit still wins as `ProcessFailed`), and returns
`Outcome::Unobservable { reason: "goal-stack extraction failed: <exn>" }`. The
exception text is preserved verbatim.

A transcript where extraction raises is therefore:

```
$ capture_outcome classify --transcript extraction.txt --exit-code 0 --problem … --attempt …
{"outcome":"Unobservable","problem":"…","attempt":"…","reason":"goal-stack extraction failed: Failure(\"hd: empty goal stack\")"}
$ echo $?
23
```

### 3.3 Tests

* `tests::a_goal_stack_extraction_failure_is_unobservable` — reason contains
  `extraction failed` **and** the exception text.
* `tests::an_extraction_failure_is_never_a_zero_residual` — not `Residual`,
  exit 23, tag `Unobservable`.
* `tests::an_extraction_failure_is_unobservable_not_a_zero_residual` (binary
  driver) — exit 23, no `"subgoals"` field.
* `tests::the_capture_driver_propagates_an_extraction_failure` — reads
  `tools/capture_emitted.sh`, asserts `===EXTRACTION FAILURE===` is emitted and
  that `with _ -> ()` no longer occurs.

## 4. T11.33.2 — closure status per manifest

### 4.1 The defect

The three manifests were built with

```bash
[ -z "$f" ] || [ ! -f "$f" ] || sha256sum "$f"
```

so a missing file was silently skipped, and nothing said whether the hashed set
was the whole native closure. It was not: `hol_lib.a`, the prelude `.o` files,
`libasmrun.a`, `libzarith.a`, and the findlib stdlib root were never hashed, and
the compiler that actually links (`ocamlfind ocamlopt`) was not the compiler the
manifest hashed (`ocamlopt.byte`).

### 4.2 The fix

`capture_outcome manifest` writes a typed manifest and exits with one of three
codes:

| status | meaning | exit |
|---|---|---|
| `complete` | every expected component hashed; nothing declared unhashed | 0 |
| `open` | one or more components declared unhashed (out of scope) | 4 |
| `open` | an expected component could not be read; `missing=<path>` recorded | 5 |

The format is self-describing:

```
manifest=<kind> closure=complete|open
unhashed=<component the manifest does not cover>
missing=<expected component that could not be read>
note=<resolved toolchain fact>
<sha256>  <abs path>
```

`tools/capture_emitted.sh` defines `write_manifest`, which:

* **refuses the capture** (exit 1, manifest printed to stderr) when the tool
  returns 5 — a missing expected component is an error, not a skip;
* prints `MANIFEST_<kind>=open` and the `unhashed=` lines when the tool returns
  4, and proceeds (the attempt identity binds the openness);
* prints `MANIFEST_<kind>=complete` on 0.

The manifest tool is invoked before the compiler environment is consumed, and
the exports were moved above it so `ocamlfind ocamlopt -where` is read from the
toolchain the capture links with.

### 4.3 What each manifest now declares

| manifest | hashed | unhashed |
|---|---|---|
| library | prelude and defs `.cmx`, `.cmi`, `.o`, then every lemma in load order | none — `complete` |
| kernel | `hol.sh`, `hol_lib.cmxa`, `hol_lib.cmi`, `hol_lib.a` | none — `complete` |
| execution | emitter, `ocamlopt.byte`, `ocamlopt`, `hol_lib.cmxa`, `hol_lib.a`, prelude/defs `.cmx`/`.cmi`/`.o`, `libasmrun.a`, `libzarith.a` | findlib stdlib interfaces, system linker, system libc — `open` |

The execution closure is honestly **open**. The library and kernel closures are
**complete over their declared components**; cross-manifest dependencies are
covered by the execution manifest. The comparison is scoped accordingly.

### 4.4 A real run against the sealed image

```
manifest=library closure=complete hashed=6 unhashed=0 missing=0          rc=0
manifest=kernel closure=complete hashed=4 unhashed=0 missing=0           rc=0
manifest=execution closure=open hashed=13 unhashed=3 missing=0           rc=4
```

The execution manifest, verbatim (abridged hash lines):

```
manifest=execution closure=open
unhashed=findlib-stdlib-interfaces:/mnt/…/.bench/hol-light/_opam/lib/ocaml
unhashed=system-linker:/usr/bin/ld
unhashed=system-libc
note=compiler_version=5.4.0
note=findlib_stdlib=/mnt/…/.bench/hol-light/_opam/lib/ocaml
…
7bfecf6f…  /mnt/…/.bench/hol-light/_opam/lib/ocaml/libasmrun.a
526067f6…  /mnt/…/.bench/hol-light-stamp3/_opam/lib/zarith/libzarith.a
```

**A finding worth recording.** `ocamlfind`'s compiled-in findlib configuration
resolves `-where` to the *base* image `.bench/hol-light/_opam/lib/ocaml`, not
`.bench/hol-light-stamp3`. The two images' `libasmrun.a` and `libzarith.a` are
byte-identical (`sha256sum` matches), and the capture links the stamp3
`hol_lib.*` through absolute `-I` paths, so the current link is consistent — but
the manifest now records the resolved stdlib root rather than assuming the
stamp3 prefix. That is exactly the class of "selected files, no closure"
defect T11.33.2 names.

### 4.5 Tests

* `tests::a_fully_hashed_manifest_is_complete` — `closure=complete`, exit 0, the
  digest and path are present.
* `tests::a_missing_expected_file_is_open_with_its_path` — `closure=open`,
  `missing=<path>`, exit 5.
* `tests::a_declared_unhashed_component_makes_the_manifest_open` — `closure=open`,
  `unhashed=…`, `note=…`, exit 4.
* Binary-driver equivalents:
  `a_missing_expected_manifest_component_is_open_with_its_path_and_is_an_error`,
  `a_fully_hashed_manifest_is_recorded_complete`,
  `a_declared_unhashed_component_is_recorded_open_without_being_an_error`.

## 5. T11.33.3 — obligation identity by semantic role

### 5.1 The types

```rust
pub enum ObligationRole {
    EntryEstablishesInvariant,
    TransitionPreservesInvariant,
    InnerResultEstablishesOuterRecurrence,
    EmptyDomainPreservesConservation,
}

pub struct ResidualObservation {
    pub problem: ProblemContextId,
    pub attempt: AttemptId,
    pub role: ObligationRole,
    pub context: SemanticContextId,
    pub residual: SymbolicResidual,
}
```

`ProblemContextId` and `AttemptId` are digest-validated newtypes; `context` is
the existing `arith_derive::SemanticContextId`; `SymbolicResidual` keeps the
residual text, its goal count and its digest.

### 5.2 The derivation

`ObligationRole::of_goal(&Goal)` reads only the goal's hypotheses and
conclusion. The stack index is not an argument, so it cannot influence the
result. `GoalShape::of_goal` computes:

```
empty_domain     = a hypothesis asserts the loop extent is 0
                   (`<extent>:num = 0`, or a `MIN`-shaped extent `= 0`)
has_bigdigit     = `bigdigit` appears as a whole identifier
has_highdigits   = `highdigits` appears as a whole identifier
has_lowdigits    = `lowdigits` appears as a whole identifier
has_pc           = `PC` appears as a whole identifier
states_invariant = bigdigit / highdigits / lowdigits / `bignum_from_memory`
body_transition  = conclusion contains `j + 1` and a limb/carried word
inner_to_outer   = body_transition and highdigits and lowdigits and
                   `bignum_from_memory`
phase            = Exit     if PC and a two-branch conditional equality
                   Back     if bigdigit
                   Init     if empty_domain or states_invariant
                   Unknown  otherwise
```

Roles are then assigned most-specific first:

```
empty_domain                    -> EmptyDomainPreservesConservation
inner_to_outer                  -> InnerResultEstablishesOuterRecurrence
body_transition & Back/Inductive/Unknown
                                -> TransitionPreservesInvariant
states_invariant & Init/Unknown -> EntryEstablishesInvariant
otherwise                       -> None  (unclassified; never guessed)
```

`None` is deliberate: an unrecognised goal is recorded as `unclassified`, not
forced into one of the four roles.

### 5.3 The test the brief names

The body goal is placed at index 2 and index 5 of a six-goal stack:

```
$ capture_outcome role --transcript six-goals.txt
GOAL index=0 role=entry-establishes-invariant
GOAL index=1 role=entry-establishes-invariant
GOAL index=2 role=transition-preserves-invariant
GOAL index=3 role=entry-establishes-invariant
GOAL index=4 role=entry-establishes-invariant
GOAL index=5 role=transition-preserves-invariant
```

The same goal has the same role at positions 2 and 5; two different goals
(entry vs transition, and the four-shape test) do not collide. Additional
tests: `different_goal_shapes_get_different_roles` (all four roles, distinct),
`the_zero_trip_hypothesis_is_recognised_by_its_extent`, and
`an_unrecognised_shape_is_unclassified_not_guessed`.

`ResidualObservation` is exercised by `an_observation_carries_the_role_the_context_and_both_identities`
and the binary `observation` subcommand. Its `context` is minted through the
existing `SemanticContextId::of_initialisation`; other contexts come from the
arithmetic-derivation pipeline.

### 5.4 Scope

The role is exposed by `capture_outcome role` and `capture_outcome observation`.
It is **not yet attached to the evaluator's stored residuals**; aligning stored
residuals under one `ProblemContextId` and subtracting only after role
correspondence is T11.33.4, which this commit does not claim.

## 6. The six anchors byte-identical

Live identity guard restricted to the six published tasks
(`TEKMERION_XCII30_LIVE=1`, `TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii168/anchors`):

```
$ sha256sum .bench/xcii168/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt          376129 B
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt          376644 B
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt          372319 B
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt          376452 B
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt  373177 B
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt  377206 B
```

All six match exactly, byte counts included. The change is confined to
`capture_outcome`, its tests and the capture driver; no `emit` template, proof
or library file was modified.

## 7. Full suite and clippy

```
$ tools/cap.sh --timeout 3600 8G -- cargo test --offline -- --test-threads=1
106 test-result blocks; 0 `test result: FAILED`; rc=0
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.10s
cap.sh: group=3994745 rc=0 sampled_group_peak_rss_kb=264684 max_process_vmhwm_kb=235232

$ tools/cap.sh --timeout 1800 8G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.13s
cap.sh: group=3994677 rc=0 sampled_group_peak_rss_kb=48116 max_process_vmhwm_kb=27652
```

The two new targets run 23 unit tests and 18 integration tests
(`src/bin/capture_outcome.rs`, `tests/capture_outcome.rs`), all passing.

## 8. Ledger and non-regression

`research/axis-a/evidence-keys.csv` is not modified
(`tail -n +2 research/axis-a/evidence-keys.csv | wc -l` → `253`), and no ledger,
aggregate, `REPORT.md`, `README`, tag, evaluator, setup or object was touched.
The receipt is the only committed artefact besides the three code files, the
TODO and the CHANGELOG entry.
