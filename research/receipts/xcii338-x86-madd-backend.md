# XCII.338 — the `madd` answer backend is architecture-parametric; the x86 candidate type-checks but is blocked by the `:armstate` support library

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `818c869`, `XCII.337`).
- **Tasks:** T11.53.2 / T11.54.8.1 / T11.54.8.2.
- **Scope:** `src/tools/emit.rs`, `src/tools/arith_derive/positional.rs`,
  `src/tools/arith_derive/remainder.rs`, `tests/tools_arith_derive.rs`, this receipt,
  and one progress note in `TODO.md`. No change to `src/tools/bridge.ml`,
  `BIGNUM_OPS`, the sealed set, the kernel scripts, or the release artefacts.
- **Result in one line:** the composed `madd` close now selects the `ARM_*` or `X86_*`
  simulation vocabulary and derives the bound registers and entry ghosts from the
  statement and the decoded carry; the x86 candidate **passes the official evaluator's
  syntactic gate**, but the kernel rejects it with
  `s cannot have type armstate and x86state simultaneously` because the inlined shared
  `madd` support library (`tools/madd_prelude_check.ml`) states its lemmas over
  `:armstate`. The x86 answer is therefore **not promoted**; coverage stays **255/898**
  and every golden is byte-identical.

## 0. Resource record

`free -g` at task start:

```
              total        used        free      shared  buff/cache   available
Mem:             125          77          37           0          10          47
Swap:            125          84          40
```

Available memory stayed at or above 36 GB (3 × 12 G) before every build, capture and
test. Every allocating command ran through `tools/cap.sh 12G`; the captures used
`tools/cap.sh --timeout … 12G`. No HOL proof build was run and the stamp3 kernel was
not rebuilt. Disk: 128 G free on the project volume (≥ 3 G throughout).

## 1. The tactic-vocabulary change (`src/tools/emit.rs`)

`inner_padown_close_checked` already derives the architecture from the decoded register
spelling (`decoded_arch`). It now selects the simulation vocabulary from that value:

| ARM token (unchanged) | x86 token (selected) |
| --- | --- |
| `ARM_SIM_TAC` | `X86_SIM_TAC` |
| `ARM_ACCSIM_TAC` | `X86_ACCSIM_TAC` |
| `ARM_VSTEPS_TAC` | `X86_VSTEPS_TAC` |
| local `ARM_STEP_KEEP_TAC` (on `ARM_STEP_TAC`) | local `X86_STEP_KEEP_TAC` (on `X86_STEP_TAC`) |
| local `ARM_VSTEPS_KEEP_TAC` | local `X86_VSTEPS_KEEP_TAC` |
| local `ARM_VACCSTEP_KEEP_TAC` | local `X86_VACCSTEP_KEEP_TAC` |

The two keep-helpers are emitted as a `let … in` block whose base tactic is selected
with the vocabulary; the body (`ASSUME_TAC st`, `COMPONENT_READ_OVER_WRITE_CONV`,
`STRIP_TAC`) is architecture-neutral. `X86_STEP_TAC` has the same
`(mc_length_th, decode_ths) subths sname None strip` shape as `ARM_STEP_TAC`, and
`X86_VACCSTEP_TAC` is already non-discarding, so the local helper supplies only the
read-stability nomination the conservation close needs. `assemble_madd_candidate`
selects `ARM_SIM_TAC`/`X86_SIM_TAC` for its `back`, `exit` and zero-trip arms the same
way.

**State type.** The shared renderers now take the state type explicitly:

- `terminal_exit_stitch(…, state_type)` renders the recovered terms over it;
- `PositionalRelation::outer_initial_obligation_typed(plan, roles, state_type, sim_tac, sim_len)`
  renders the preamble simulation with the selected tactic/state; the old
  `outer_initial_obligation` delegates with `("armstate", "ARM_SIM_TAC", 4)` and is
  byte-identical;
- `RemainderGhost::from_decoded_in_state(…, state_type)` and
  `from_discovered_in_state(…, state_type)`; the ARM constructors delegate with
  `"armstate"` and are unchanged;
- the zero-trip ghost expression substitutes the selected state type.

The x86 initial preamble length is derived from the decoded step stream: the number of
steps between the statement entry (`pc + 0xa`, parsed from the query) and the decoded
outer head (`pc + 0x1e`). ARM keeps its fixed four-step form.

## 2. The decoded registers and roles

The role map in `build_short` no longer hard-codes the ARM bound registers or entry
ghosts.

| role | ARM (unchanged) | x86 | derived from |
| --- | --- | --- | --- |
| bound `p` | `X0` | `RDI` | `argument_registers(arch, query)` for the count variable `p` (argument position 0) |
| bound `m` | `X2` | `RDX` | same map for `m` (position 2) |
| bound `n` | `X4` | `R8` | same map for `n` (position 4) |
| entry ghost low → `l0` | `x6` | `r13` | `outer.propagated_carry().low` |
| entry ghost mid → `h0` | `x7` | `r14` | `.high` |
| entry ghost top → `c0` | `x8` | `r15` | `.top` |
| accumulator `Word` roles | `x6`/`x7`/`x8` | `r13`/`r14`/`r15` | the same carry words (already derived by XCII.324) |
| counter | `X9` | `r10` | `plan.counter` (already derived) |
| return endpoint / high word | derived | `RAX` / `R14` | `derive_return_transition` (already derived) |

When no carry is decoded the entry ghosts keep the ARM fallback tokens so the previous
behaviour is preserved exactly. The bound-register token is the lower-cased ABI
spelling; ARM therefore still emits the keys `x0`/`x2`/`x4`, so the BTreeMap order and
the emitted bytes are unchanged.

## 3. Capture under `--mode partial`

Command (verbatim; ran under `tools/cap.sh 12G`):

```
$ tools/capture_emitted.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --mode partial --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii338/x86madd/query.txt --emit-bin target/debug/emit_x86 \
    --workdir .bench/xcii338/x86madd-partial
```

The query is the exact exposed statement (`.bench/s2n-bignum/x86/proofs/bignum_madd.ml`
lines 82–100: entry `pc + 0xa`, exit `pc + 0x84`, `C_ARGUMENTS [p; z; m; x; n; y]`).
The capture sets `TEKMERION_PARTIAL=1`.

Emitted artefact:

| artefact | bytes | sha256 |
| --- | ---: | --- |
| `.bench/xcii338/x86madd-partial/emitted.tactic` | **676** | `b05446f31e195ced26ee3ffc48a0b12ef45b109d6ebaf4c53bc9d86efa73b5c6` |

Verbatim classifier line:

```
CAPTURE_OUTCOME={"outcome":"Residual","problem":"2a988e9a5a3b35192174e1c36c922bb7bbb26f03f2960da038364df049f4eb61","attempt":"f4a15f3cb45a6e20cc2baefe9c000d8a4e71baebc59905baf390072119efb49d","subgoals":2,"snapshot_sha256":"444d17edb57490c59a55492f2d1e773fd5d7ff508510a5f32f9b5975249fed64","snapshot_bytes":5029,"verified_close":false}
```

`2 subgoals (2 total)`. This is a typed outcome: **no `Unbound value`, syntax or type
error**. The two residual goal heads are the frame/outer-loop obligations the partial
candidate deliberately leaves:

- subgoal 1 (hypothesis `13 [~(p = 0)]`): `ensures x86 (\s. bytes_loaded s (word pc)
  (BUTLAST bignum_madd_tmc) /\ read RIP s = word (pc + 10) /\ …) …`;
- subgoal 2 (hypothesis `13 [p = 0]`): the same `ensures x86` premise with the
  zero-trip postcondition.

## 4. The composed x86 answer candidate

The default `--mode answer` path still refuses by name (and writes nothing), because no
close exists yet. To test the parametric backend's *candidate*, a scratch `emit_x86`
was built with the refusal temporarily bypassed (one `if false &&` patch, not
committed; source restored immediately):

```
/tmp/emit_x86_xcii338  sha256=d42102cce7929bc7a5630d945b3689e65887b7f33de8ff6bfe44adf5910269b0
```

Scratch emission:

| artefact | bytes | sha256 |
| --- | ---: | --- |
| raw tactic (`ROUTE_REASON reason=madd-answer bytes=45671`) | **45,671** | (embedded in the inlined answer) |
| `.bench/xcii338/x86madd-answer/answer.txt` (inlined) | **80,834** | `c6fa46c0968109575ba587d23f7cc82365398bfa250f0ef743aa43f4274afde6` |

The raw candidate contains **no** `ARM_*` tactic call: the only `ARM_` strings are
inside explanatory comments, and the tactic stream uses `X86_SIM_TAC` (5),
`X86_ACCSIM_TAC` (1), `X86_VACCSTEP_KEEP_TAC` (8), `X86_VSTEPS_KEEP_TAC` (3) and the
local `X86_STEP_KEEP_TAC`/`X86_STEP_TAC` helpers. The accumulator reads are
`read R13`/`read R14`/`read R15` (19/24/16 occurrences); no `read X6`/`X7`/`X8`.

### 4.1 The official syntactic gate — PASSED

```
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/xcii338-judge 1)
x86.bignum_madd.BIGNUM_MADD_CORRECT: syntactic check PASSED
```

This is the check that XCII.324 failed with `Unbound value ARM_SIM_TAC`; the
architecture-parametric backend clears it.

### 4.2 The kernel capture — TacticFailed (state type)

Applying that candidate to the x86 goal in the genuine stamp3 + x86 prelude
environment (`capture_emitted.sh --mode answer`, scratch emitter) gives:

```
===TACTIC EXCEPTION===
Failure("typechecking error (initial type assignment): s cannot have type armstate and x86state simultaneously")
===RESIDUAL===
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"2a988e9a5a3b35192174e1c36c922bb7bbb26f03f2960da038364df049f4eb61","attempt":"ca446948715e082bb41f36c00fb346eed94a1356707bf3f35cdb39db9fecd236","reason":"Failure(\"typechecking error (initial type assignment): s cannot have type armstate and x86state simultaneously\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
```

The exact new blocker is **not** the tactic vocabulary and **not** the register roles:
it is the inlined shared `madd` support library. `tools/madd_prelude_check.ml` (read by
`arith_derive::madd_library_from_repo` and inlined into every `TEKMERION_MADD_STITCH`
answer) states `SUM_RECOVER`, `SUBS_LS_STATE`, `BIGNUM_FROM_MEMORY_UPDATE_64`, the
remainder/preservation lemmas and others over `(s:armstate)`. When the x86 answer
applies one of them, the state metavariable is forced to both `armstate` and
`x86state`.

A scratch probe (copy of the capture with `:armstate` → `:x86state` in the inlined
text only; not a tree change) confirms this is the next wall rather than a one-token
fix: the support `prove` blocks re-run further, then the answer fails with
`Failure("Unparsed input following term")`. The fix is to render that library over the
selected state type (or make its lemmas state-polymorphic), which is a separate
structural change; it was not made here because it requires threading the selected
state type through `assemble_judged_answer` / `inlined_answer*` and re-checking every
lemma in the library, and because the brief scopes this task to the backend and forbids
editing `src/tools/bridge.ml`.

## 5. Provenance and scope

- **Cross-ISA transfer, not discovery** (protocol §14). The x86 `madd` is an exposed
  analogue: the sealed set contains `arm.bignum_madd`, not the x86 one. The x86
  statement and object are exposed; no sealed query or proof was read, probed, or
  emitted.
- The derivation is the shared one: the inner defect operator, the propagated carry
  `V_k = B*r14 + r13` (`r14` promoted from `r15`), the accumulator word order and the
  return transition are decoded facts (XCII.324), not copied ARM proof text.
- Construction provenance per obligation on the x86 route, to the extent it is reached:
  the outer relation is the shared positional derivation; the P3 carrier uses the
  framework certificate ledger when available and the template otherwise; the
  zero-trip close is the template with the discovered-ghost substitution (it is not
  reached on x86 because the prologue is not the ARM clamp-and-skip idiom). These are
  the existing shared constructions, not an x86-specific proof.
- **Not claimed:** an x86 `madd` answer, a judge `OK`, a dependency-closed replay
  extension, or coverage 256. The default route refuses and writes no file.

## 6. Goldens — byte-identical

```
29473  8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14  arm.bignum_add
123653 f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05  arm.bignum_madd
25663  2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d  x86.bignum_add
5760   9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8  x86.bignum_muladd10
```

Re-emitted after the change with `--mode answer`; all four match the XCII.324 hashes.

## 7. Validation

```
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile … rc=0

$ tools/cap.sh --timeout 2400 12G -- cargo test --offline --no-fail-fast
rc=0, 183 "test result: ok" blocks, 0 failures

$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile … rc=0
```

New tests in `tests/tools_arith_derive.rs`:

- `the_outer_initial_obligation_selects_the_x86_simulation_vocabulary` — the ARM
  wrapper still emits `ARM_SIM_TAC`/`(s4:armstate)`; the typed form emits
  `X86_SIM_TAC (1--7)`/`(s4:x86state)`.
- `the_remainder_complement_is_state_parametric` — `from_decoded` still emits
  `:armstate`; `from_decoded_in_state(…, "x86state")` emits `:x86state`.

### Sealed freeze

No release artefact, `Cargo.lock`, kernel script or HOL image was rebuilt or edited,
so `tests/xcii228_sealed_freeze` passes inside the 183 blocks. No re-freeze was
performed: the trusted base does not grow on a non-closing candidate.

### Coverage

`research/axis-a/coverage-summary.json` is unchanged: `total = 898`,
`official_accepted = 255`. No ledger row, replay extension or evidence-dimension row is
added, because the candidate does not close.

## 8. Next concrete step

Render the shared `madd` support library over the selected state type:

1. Thread the selected state type from the CLI (`emit_arm`/`emit_x86`) through
   `assemble_judged_answer` → `inlined_answer*` → the `madd_library_from_repo` splice,
   defaulting to `armstate` so the ARM bytes are unchanged.
2. Prefer a state-polymorphic rendering of the library lemmas over a textual
   substitution if the `prove` blocks do not replay over `x86state` (the scratch probe
   reached `Unparsed input following term`, so verify each block).
3. Re-emit, re-run the syntactic gate and the kernel capture; a residual count is then
   the next observable, and only a `Closed` outcome may promote the task.

A separate, non-blocking improvement remains the `derive_pointer_components` x86
address shapes noted in XCII.324; it is not the blocker here.

## 9. Files

- `src/tools/emit.rs` — vocabulary selection, state-type threading, derived role map,
  refusal text naming the measured blocker.
- `src/tools/arith_derive/positional.rs` — `outer_initial_obligation_typed`.
- `src/tools/arith_derive/remainder.rs` — `*_in_state` constructors and the state
  parameter on `canonical_complement`.
- `tests/tools_arith_derive.rs` — the two tests above.
- `TODO.md` — progress note under T11.53.2 (checkboxes unchanged; not closed).
