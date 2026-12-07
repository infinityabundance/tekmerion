# XCII.327 — read-only implementation map for the x86 `madd` answer backend

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `db4120f`).
- **Task:** T11.53.2 — remove the discovery cost for making the `madd` answer
  assembly architecture-parametric.
- **Scope:** **read-only map.** No `src/` change, no build, no HOL capture, no
  sealed probe. This receipt is the deliverable; the implementer works directly
  from it.
- **Result in one line:** the emitted `madd` candidate is ARM-shaped in two
  layers — a tactical layer (ARM `*_SIM_TAC` / `*_KEEP_TAC` names and the
  `armstate` type) and a decoded-role layer (hard-coded bound registers
  `X0`/`X2`/`X4` and entry ghosts `x6`/`x7`/`x8` in the role map, plus ARM step
  indices in the accumulator block). Every site, its x86 replacement, and the
  x86 proof block it corresponds to is listed below.

> **Reference only.** `.bench/s2n-bignum/x86/proofs/bignum_madd.ml` and
> `/x86/generic/bignum_madd.S` are the upstream derivation of the *same routine*,
> read here to name the block structure. They are **not** the answer and must not
> be copied into the emitter. The emitter's obligations are derived from the
> typed relation and the decoded plan (XCII.324); this map only aligns them with
> the upstream blocks.

## 0. Resource record

`free -g` at task start (available memory below the AGENTS §7a gate of
3 × 12 G = 36 GB, so no build was started):

```
              total        used        free      shared  buff/cache   available
Mem:             125          98          13           0          13          27
Swap:            125         111          13
```

All work was `git`, `grep`, `sed`, `awk`, `read_file` against the tree. Nothing
was built, captured, or judged.

## 1. Where the `madd` answer is assembled

The answer route is `VarArith::Madd` → `assemble_madd_candidate`
(`src/tools/emit.rs:16023`), reached from the dispatch branch at
`src/tools/emit.rs:18923` (call at `19507`). `assemble_madd_candidate` emits:

| obligation | emitted at | source |
| --- | --- | --- |
| statement intro + `C_ARGUMENTS`/`C_RETURN` open | `16152-16166` | `generalise_short` (`6933`) |
| zero-trip arm (`p = 0`) | `16136-16151` | `ARM_SIM_TAC {exec} [1]` (`16140`) |
| `initial` (preamble → outer head) | `16059` | `PositionalRelation::outer_initial_obligation` (`positional.rs:3075`) |
| `body` (inner PADOWN close) | `16075` → `inner_padown_close_checked` (`14391`) | decoded body |
| `back` (outer back edge) | `16084-16085` | `ARM_SIM_TAC {exec} (1--{back_len})` |
| `exit` (outer exit + terminal stitch) | `16131-16135` | `ARM_SIM_TAC` + `terminal_exit_stitch` (`12576`) wrapped by `render_discovered_invariant_exit` (`15904`) |

The x86 refusal is a single guard at `16045-16054` (`if arch == "x86" { return
Err(...) }`); removing it exposes the ARM skeleton described below.

**Exec rule.** The candidate references the exec theorem by bare name
(`fst {exec}` at `16155`). The `X86_MK_CORE_EXEC_RULE` selection is therefore
**outside `emit.rs`**: the setup/harness binds `BIGNUM_MADD_EXEC`. This mirrors
the upstream `let BIGNUM_MADD_EXEC = X86_MK_CORE_EXEC_RULE bignum_madd_tmc`
(`bignum_madd.ml:75`). `X86_MK_EXEC_RULE` returns the pair `(execth, decode_arr)`
(`x86.ml:2784`), so `fst BIGNUM_MADD_EXEC` is the theorem exactly as on ARM.

## A. Tactic vocabulary table

The ARM tactics/suffixes the `madd` close emits, with their exact x86
replacements. Signatures are quoted from the loaded HOL environments
(`.bench/s2n-bignum/{arm,x86}/proofs/{arm,x86}.ml`).

| # | Current token (as emitted) | `emit.rs` line(s) | ARM definition | x86 replacement (signature) | x86 definition | Arity / behaviour difference | Local helper needed |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `ARM_SIM_TAC {exec} (a--b)` / `[1]` | `15036`, `16085`, `16132`, `16140`; `positional.rs:3097` | `ARM_SIM_TAC ?preprocess_tac ?canonicalize_pc_diff execth snums` (`arm.ml:651`) | `X86_SIM_TAC ?preprocess_tac ?canonicalize_pc_diff execth snums` | `x86.ml:5182` | none — same shape and same discarding semantics | no |
| 2 | `ARM_ACCSIM_TAC {exec} [{acc}] (1--{n})` | `14943`, `14960` | `ARM_ACCSIM_TAC execth anums snums` (`arm.ml:662`) | `X86_ACCSIM_TAC execth anums snums` | `x86.ml:5194` | none | no |
| 3 | `ARM_VSTEPS_TAC {exec} (1--{n})` | `15252` | `ARM_VSTEPS_TAC th snums` (`arm.ml:603`) | `X86_VSTEPS_TAC th snums` | `x86.ml:5133` | none (both non-discarding verbose steppers) | no |
| 4 | `ARM_VACCSTEP_KEEP_TAC {exec} {aflag} "s{k}" {regs}` | emissions `14623`, `14665`, `14993`; definition `15205` | inlined `let ARM_VACCSTEP_KEEP_TAC = fun th aflag s regs -> ARM_STEP_KEEP_TAC th s regs THEN (if aflag then TRY(ACCUMULATE_ARITH_TAC s THEN CLARIFY_TAC) else ALL_TAC)` (`15205-15207`), built on `ARM_STEP_TAC` (`arm.ml:498`) | `X86_VACCSTEP_TAC th aflag s` | `x86.ml:5114` | **differs:** `X86_VACCSTEP_TAC` takes **no `regs`** and is *already non-discarding* (uses `X86_VERBOSE_STEP_TAC`). It carries no read-stability nomination. | **yes** — emit a local `X86_VACCSTEP_KEEP_TAC th aflag s regs` |
| 5 | `ARM_VSTEPS_KEEP_TAC {exec} {regs} (a--b)` | emissions `15238`, `15239`; definition `15203` | inlined `let ARM_VSTEPS_KEEP_TAC = fun th regs snums -> MAP_EVERY (fun n -> ARM_STEP_KEEP_TAC th ("s"^string_of_int n) regs) snums` (`15203-15204`) | `X86_VSTEPS_TAC th snums` drops `regs` | `x86.ml:5133` | **differs:** no `regs` nomination. | **yes** — emit a local `X86_VSTEPS_KEEP_TAC` if the stability facts are kept |
| 6 | `ARM_STEP_KEEP_TAC {exec} {s} {regs}` | definition `15194-15202` (used by 4 and 5) | inlined on `ARM_STEP_TAC th [] sname None` (`arm.ml:498`), appends `COMPONENT_READ_OVER_WRITE_CONV` read-stability facts | local `X86_STEP_KEEP_TAC` on `X86_STEP_TAC (mc_length_th,decode_ths) subths sname store_inst_term_to strip_component_tac` | `x86.ml:5027` | argument shape **identical** (`th [] sname None (fun st -> …)`) | **yes** |
| 7 | `ARM_ACCSTEPS_TAC {exec} [{acc}] (a--b)` | not emitted on the `madd` answer path; appears in `positional.rs` obligation/message text (`3197`, `3267`, `3288`, `3572`, `3614`) | `ARM_ACCSTEPS_TAC th anums snums` (`arm.ml:627`) | `X86_ACCSTEPS_TAC th anums snums` | `x86.ml:5157` | none (both discarding) — relevant only if the message-only obligation text is ever emitted as an answer | no |

Notes:

- The three inline helpers (`ARM_STEP_KEEP_TAC`, `ARM_VSTEPS_KEEP_TAC`,
  `ARM_VACCSTEP_KEEP_TAC`) are produced by the `keep_helper` string at
  `15194-15207` and prepended to the close at `15852-15853`. An x86 variant
  changes only the base tactic name `ARM_STEP_TAC` → `X86_STEP_TAC`; the body
  (`ASSUME_TAC st`, `COMPONENT_READ_OVER_WRITE_CONV`, `STRIP_TAC`) is
  architecture-neutral.
- The reference upstream proof does **not** use the `*_KEEP_TAC` helpers at all:
  it uses `X86_SIM_TAC`, `X86_ACCSTEPS_TAC`, `X86_ACCSIM_TAC`, `X86_STEPS_TAC`
  and `X86_VERBOSE_STEP_TAC`. The emitter added the keep-helpers (XCII.203/221/238)
  to retain step equations and read-stability across the store, so the x86 backend
  must keep an equivalent (local) helper rather than calling `X86_VACCSTEP_TAC`
  bare, if the conservation close is to attach.
- The `acc_preproc` machinery (`X86_GEN_ACCSTEP_TAC`, `x86.ml:5126`) is available
  if the x86 `ACCUMULATE_ARITH_TAC` needs pre-rewrites.

## B. Register / role table

The hard-coded ARM registers and roles in the `madd` close, the x86 value each
must become, and the decoded source of that value.

| Role (as used) | Current literal | `emit.rs` line | x86 value | Decoded source of the x86 value |
| --- | --- | --- | --- | --- |
| Bound `p` | `"x0"` / `"X0"` | `19296`, `19298` | `rdi` / `RDI` | `C_ARGUMENTS [p; z; m; x; n; y]` (`bignum_madd.ml:88`) zipped with `abi_arg_registers("x86") = ["RDI","RSI","RDX","RCX","R8","R9"]` (`emit.rs:6896`); `p` is argument 0 → RDI |
| Bound `m` | `"x2"` / `"X2"` | `19303`, `19305` | `rdx` / `RDX` | argument 2 → RDX (also `MOV rbp,rdx` clones `m` at `.S:75`) |
| Bound `n` | `"x4"` / `"X4"` | `19310`, `19312` | `r8` / `R8` | argument 4 → R8 |
| Destination `z` | *derived*, not hard-coded | `19239-19249` (`dest_array`), `19262` (`word {result}`) | `rsi` / `RSI` | destination role; confirms the decoded `x86-rmw-footprint base=rsi` (`eliminate.rs:1388`, printed at `emit.rs:18951-18961`) |
| Entry ghost low | `"x6"` → ghost `l0` | `19320` | `carry.low` = `r13` | `outer.propagated_carry().low` (`eliminate.rs:3026`); XCII.324 decoded the chain `r13`/`r14`/`r15`, propagated carry `V_k = B*r14 + r13` |
| Entry ghost mid | `"x7"` → ghost `h0` | `19321` | `carry.high` = `r14` | `propagated_carry().high` (promoted from `r15`) |
| Entry ghost top | `"x8"` → ghost `c0` | `19322` | `carry.top` = `r15` | `propagated_carry().top`; `r15` is the top word zeroed at the outer head (`xor c,c`) |
| Accumulator `Word` roles | *derived* from `propagated_carry()` | `19323-19334` | `r13`/`r14`/`r15` | **already architecture-derived** ✓ (XCII.324) |
| Return endpoint | *derived* (`transition.endpoint`) | `16101-16104` (`derive_return_transition`) | `R13` | terminal move `mov rax,r13` (`bignum_madd.ml:63`; `.S:147`); `returned.rs:82` |
| Carried high word | *derived* (`transition.endpoint_high`) | `16103-16105` | `R14` | the `mov r13,r14` in the epilogue rotation (`bignum_madd.ml:58`; `.S:138`) |
| Counter | *derived* (`plan.counter`) | `19285-19290` | `r10` (`R10`) | XCII.324 route log `counter=R10`; `inc k` (`bignum_madd.ml:33`; `.S:102`) |
| State type | `:armstate` | `12599-12656` (16 literals in the stitch), `13642`, `15732`; `positional.rs:3104,3107,3110,3452`; `remainder.rs:1115` | `:x86state` | x86 HOL state type is `:x86state` (`x86.ml:4990` `x86_ty = :x86state`; ARM uses `:armstate`) |
| Accumulator ghost names + step states | `carry_s2`…`carry_s7`, `sum_s2`…`sum_s3`, states `s4`…`s7` | `14004-14037` (prologue close), `14721-14767` (`final_arith` template) | `sum_sK`/`carry_sK` are shared `ACCUMULATE_ARITH_TAC` names, but the **step indices and the top-carry ghost `carry_s7` are ARM-shaped**; the x86 body has a different instruction count | hard-coded, not decoded |
| Clamp / branch idiom | `word_sub`, `MIN`, `csel lo/hs`, `b.ls` | `prologue_branch_decision` `13931`; `prologue_pointer_close` `14141`; gate `decoded_padown_idiom` `13890`; `branch_target_index(..., "arm")` `15669` | x86 clamp is `sub a,n; cmovc a,c` (setb) and `jbe` — no `csel`/`b.ls` | not reached on x86 today (`decoded_padown_idiom` returns false because the prologue is not `cmp;csel;subs;csel;subs;b.ls`) |

**Values that cannot be derived today (explicit gaps):**

1. **Entry ghosts** are inserted at `19320-19322` *before* `outer.propagated_carry()`
   is evaluated (the `with_register` loop at `19323`). Deriving them from the
   carry requires reordering (compute `propagated_carry()` first). If it is
   `None`, the present ARM defaults `x6/x7/x8` remain — but the XCII.324 route
   does produce a carry (`r13/r14/r15`), so the reorder is sufficient.
   If the ghosts stay `x6/x7/x8` on x86, `entry_ghost_intros`
   (`positional.rs:2283`) falls back to the uppercase spelling `X6`/`X7`/`X8`
   (there is no `register` role for those tokens on x86), emitting
   `GHOST_INTRO_TAC \`l0:num\` \`\s. val (read X6 s)\`` against an `:x86state`,
   which is not a valid x86 component.
2. **The x86 clamp predicate.** There is no analogue of `decoded_padown_idiom`
   (`13890`) for `sub`/`cmovc`/`jbe`, so the prologue split and the zero-trip
   split are skipped for x86 (`prologue_split = None` at `14873`, `zero_attempt =
   None` at `15490`). The generic `ARM_ACCSIM_TAC` initial arm is used instead.
   Without an x86 predicate the zero-trip inner premise stays `ALL_TAC`
   (observable) — the candidate type-checks but does not close.
3. **The inner accumulator final block.** `accumulator_template`
   (`14685-14770`) hard-codes the ARM states `s4`…`s7`, the top ghost `carry_s7`,
   and the `mu`/`mh` names of the ARM `mul`/`umulh` pair. Only `X6`/`X7`/`X8` are
   textually substituted (`14808-14810`). There is **no decoded field** for
   "the x86 top-carry ghost name / final inner-state index" — this block needs an
   x86 rendering (or to be gated off) and is the hardest single site.
4. **The state type is not threaded.** `terminal_exit_stitch`, `canonical_complement`
   (`remainder.rs:1113`), `outer_initial_obligation` and the `:armstate` strip at
   `15732` have no `arch`/state-type parameter. `assemble_madd_candidate` already
   computes `backend: arith_derive::Arch` at `16096-16100`; that value, or a
   derived `"armstate"/"x86state"` string, must be passed down.

## C. Obligation map (upstream blocks ↔ emitter obligations)

Upstream is `.bench/s2n-bignum/x86/proofs/bignum_madd.ml`; byte positions are
`bignum_madd_tmc` (trimmed at the ENDBR64, so `tmc offset = mc offset − 4`).
The .S source is `x86/generic/bignum_madd.S`. This is **reference only**.

| Upstream block | Upstream lines (`.ml` / `.S`) | Address | Emitter obligation |
| --- | --- | --- | --- |
| Statement / entry precondition | `.ml:81-100` (`read RIP s = word(pc+0xa)` at `:87`) | `pc+0xa` (`mov rbp,rdx`) | intro + `C_ARGUMENTS` (`16152-16166`) |
| Degenerate `p = 0` (zero trip) | `.ml:113-119` (`X86_SIM_TAC (1--4)`) | `pc+0xa`…`pc+0x1e` | zero-trip arm (`16140`) |
| Outer head (`xor c,c`; `inc k`) | `.ml:135` head `pc+0x1e`; `.ml:32` `XOR r15`; `.S:101-102` | `pc+0x1e` | `kernel.outer_head`; **the zeroed top word `r15` enters here, every pass** |
| Outer prologue / pass setup | `.ml:135-151`; `.ml:280-305` (`ENSURES_SEQUENCE_TAC pc+0x38`, `X86_SIM_TAC (1--8)`); `.S:104-121` | `pc+0x1e`…`pc+0x4c` | inner-initial premise (prologue) inside `inner_padown_close_checked` |
| `initial` obligation (preamble → head) | `.ml:153` `X86_SIM_TAC (1--7)` | `pc+0xa`…`pc+0x1e` | `outer_initial_obligation` (`16059` → `positional.rs:3097`) |
| Inner head / inner loop body | `.ml:394` head `pc+0x4c`, test `pc+0x65`; `.ml:438-538`; `.S:123-131` | `pc+0x4c`…`pc+0x65` | `inner` recursion (`positional.rs:1034`) + body premise (`inner_padown_close_checked`) |
| Inner base/step/back-edge/exit simulation | `.ml:419-436` (`X86_STEPS_TAC (1--4)`, `(5--6)`, then `X86_SIM_TAC [1]; X86_SIM_TAC [1]`); inner-accumulator sim `.ml:478` `X86_ACCSTEPS_TAC … [2;4;5;6] (1--7)` | `pc+0x4c`…`pc+0x65` | `body_step`, `back_step` (`15012-15037`) |
| RMW store (`add [z],l; adc h,0; adc c,0`) | `.ml:55-57`; `.S:135-137` | `pc+0x67`…`pc+0x6d` | inner-exit store / conservation (`zero_trip_conservation_close`, `store_conservation_close`) |
| **Rotation** (`mov l,h; mov h,c` = `mov r13,r14; mov r14,r15`) | `.ml:58-59`; `.S:138-139` | `pc+0x6e`…`pc+0x70` | `stability_regs`/`mov_steps` (`15144-15167`); the next pass's carried pair `(r13,r14)` |
| Outer back edge (`cmp k,p; jc`) | `.ml:61-62`; `.ml:162` `X86_SIM_TAC (1--2)`; `.S:142-143` | `pc+0x7c` | `back` (`16084-16085`) |
| Outer exit (`mov rax,l`; pops; ret) | `.ml:63`; `.ml:92` `read RIP s = pc+0x84`; `.ml:163-230` (`GHOST_INTRO_TAC cout read R13`, `X86_SIM_TAC (1--3)`); `.S:147` | `pc+0x84` | `exit` (`16131-16135`) + `terminal_exit_stitch` |

**Rotation / top-word facts to preserve:**

- The rotation `mov r13,r14; mov r14,r15` (`.ml:58-59`, `.S:138-139`) is what
  promotes `r14` from `r15`; the emitter's `mov_steps` scan (`15144-15154`)
  finds these two `mov`s and computes `stability_regs = [carry_regs[1],
  carry_regs[2]]` = `[r14, r15]` (`15155-15159`).
- The zeroed top word enters at the **outer loop head** `xor c,c` (`r15 = 0`),
  offset `pc+0x1e` (`.ml:32` at tmc +0x1e; `.S:101`), re-zeroed on every outer
  pass. `r15` is also the destination of the two top `adc r15,0` (`r14`/`r15`
  fold) at `.ml:52,57`.
- Blocks that assume the rotation: the inner-exit invariant stated at `pc+0x67`
  (`.ml:322-326`) names `R15,R14,R13`; the outer invariant (`.ml:147-148`) names
  only the carried pair `R14,R13`; the ghost captures at `.ml:329-331` and
  `.ml:441-443` read `R15,R14,R13`.

## D. Ordered change plan (minimal sequence)

Every step below must be **conditional on `arch == "x86"`** (or produce
byte-identical text for `arm`). The ARM goldens are the guard.

1. **Tactic-name selection.** Add an `arch`-aware selector (in
   `assemble_madd_candidate` / `inner_padown_close_checked`) and replace the
   four `ARM_SIM_TAC` emissions: `15036`, `16085`, `16132`, `16140`. Do not touch
   `positional.rs:3097` yet.
   *Expected first failure:* the syntactic gate advances past `ARM_SIM_TAC` and
   stops at the next unbound ARM identifier — `ARM_ACCSIM_TAC` (`14943`/`14960`)
   or `ARM_VACCSTEP_KEEP_TAC` (`14623`/`14665`/`14993`).
2. **`ARM_ACCSIM_TAC` → `X86_ACCSIM_TAC`** at `14943`, `14960`.
   *Expected first failure:* `ARM_VACCSTEP_KEEP_TAC`.
3. **x86 keep-helpers.** Extend `keep_helper` (`15194-15207`) to emit
   `X86_STEP_KEEP_TAC` / `X86_VSTEPS_KEEP_TAC` / `X86_VACCSTEP_KEEP_TAC` on the
   `X86_STEP_TAC` base, and switch the five emissions (`14623`, `14665`, `14993`,
   `15238`, `15239`, `15252`).
   *Expected first failure:* `:armstate` in `terminal_exit_stitch` (type error
   once the identifiers resolve) or an unbound `carry_s7` in the accumulator
   block.
4. **State type.** Thread the state-type string (`"x86state"` vs `"armstate"`)
   into `terminal_exit_stitch` (`12576`), `canonical_complement`
   (`remainder.rs:1113`), `outer_initial_obligation` (`positional.rs:3075`), the
   strip at `15732`, and `MADD_ZERO_TRIP_CLOSE_TEMPLATE` (`13642`).
   *Expected first failure:* `ARM_SIM_TAC` from `outer_initial_obligation`
   (`positional.rs:3097`) embedded as `initial`.
5. **`positional.rs` initial.** Parameterize `outer_initial_obligation`'s
   `ARM_SIM_TAC` (`3097`) and `:armstate` (`3104`/`3107`/`3110`).
   *Expected first failure:* the role map (`read X0`/`read X2`/`read X4` or the
   entry ghosts `read X6`).
6. **Role map.** Replace the hard-coded `x0`/`x2`/`x4` (`19295-19315`) with
   `argument_registers(arch, &query)` (`emit.rs:6917`) indexed by the statement
   order, and reorder so the entry ghosts (`19320-19322`) are derived from
   `outer.propagated_carry()` (`eliminate.rs:3026`).
   *Expected first failure:* the accumulator `final_arith` block (`carry_s7`,
   `s4`…`s7`) if it is still ARM-shaped.
7. **Inner accumulator final block.** Give `accumulator_template`
   (`14685-14770`) an x86 rendering (or gate it off for x86 and emit an
   x86-shaped accumulator conjunct). This is the largest single change and may be
   deferred behind an explicit residual.
   *Expected first failure after the swap:* none at parse; the syntactic gate
   passes and the candidate reaches the judge (still a residual, not `OK`).

**Validation once builds are allowed** (all under `tools/cap.sh`, one target at a
time, `free -g` recorded first):

```
free -g                                              # require available >= 36
tools/cap.sh 12G -- cargo build --offline
tools/cap.sh --timeout 2400 12G -- cargo test --offline --no-fail-fast
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

Then re-emit the x86 candidate and run the syntactic gate (the decisive check):

```
tools/cap.sh 12G -- target/debug/emit_x86 \
  --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/x327.tactic
tools/cap.sh 12G -- ocamlc -pp "…/hol.sh -pp" -I …/hol-light -i \
  x86.bignum_madd.BIGNUM_MADD_CORRECT.manual.synchk.ml
```

**Changes that would alter ARM bytes if done unconditionally** (flag): steps 1,
2, 3 (the helper names), 4 (`:armstate` must stay `armstate` for ARM), 5, and 6
(the entry-ghost reorder must still yield `x6/x7/x8`; the BTreeMap key order is
unchanged, so the ghost intro order is stable). Step 7 must not change the ARM
accumulator text.

**Goldens to re-check after every step** (from `xcii324-x86-madd-rotation.md`,
lines 207-210):

```
29473  8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14  arm.bignum_add
123653 f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05  arm.bignum_madd
25663  2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d  x86.bignum_add
5760   9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8  x86.bignum_muladd10
```

## E. Do-not-change list

- `src/tools/bridge.ml` — the shared CSAT bridge. Never edited to fit a route.
- `BIGNUM_OPS` (`src/tools/emit.rs:29337`) — the operation table; the answer adds
  no operation.
- **Sealed targets** — do not probe; do not read their query/proof files;
  `tests/xcii228_sealed_freeze.rs` must keep passing. No re-freeze on a
  candidate.
- **ARM goldens** — `arm.bignum_add` **29473 B** `8daa5155…`,
  `arm.bignum_madd` **123653 B** `f6397ed4…` (full hashes above). Byte-identical.
- **x86 goldens** — `x86.bignum_add` **25663 B** `2b098f22…`,
  `x86.bignum_muladd10` **5760 B** `9c605873…`. Byte-identical.
- The XCII.324 decode receipt and its provenance (`xcii324-x86-madd-rotation.md`)
  are records, not editable inputs.

## F. Risks / unknowns (cannot be resolved without building)

1. **The x86 keep-helper semantics.** `X86_VACCSTEP_TAC` (`x86.ml:5114`) is the
   non-discarding accumulate stepper but has no `regs` read-stability nomination.
   Whether an `X86_STEP_KEEP_TAC` on `X86_STEP_TAC` reproduces the exact
   `read r sK = read r s1` facts the conservation close needs is not verified
   without running the tactics.
2. **Accumulator ghost naming.** The shared `ACCUMULATE_ARITH_TAC` produces
   `sum_sK`/`carry_sK`; the `final_arith` block hard-codes `carry_s7` and states
   `s4`…`s7`. Whether the x86 body length makes those indices exist, and whether
   the `mul`/`adc` pair yields the same `mu`/`mh` ghost shape, is unverified.
3. **The exact first syntactic failure after the tactic swap.** The gate is a
   whole-file `ocamlc -i`; it stops at the first unbound identifier. The ordering
   of remaining failures in D is inferred from emitted order, not observed.
4. **The exec-rule binding.** The map assumes the official x86 setup binds
   `BIGNUM_MADD_EXEC = X86_MK_CORE_EXEC_RULE bignum_madd_tmc` (so
   `fst BIGNUM_MADD_EXEC` is the exec theorem, as `x86.ml:2784` guarantees the
   pair). The sealed setup was **not** read, so this is assumed, not verified.
5. **The x86 zero-trip / prologue split.** No x86 analogue of
   `decoded_padown_idiom` exists (`sub`/`cmovc`/`jbe`, not `cmp`/`csel`/`subs`/
   `b.ls`). Without it the zero-trip inner premise stays `ALL_TAC`; the candidate
   would type-check but not close. This is a completeness gap, not a gate blocker.
6. **`read CF`.** The accumulator block's `read CF s5/s6` (`14767`) is valid on
   x86 (x86 has a `CF` component), so only the state indices/ghost names are
   wrong there — but this is untested.

**Exact first command for the implementer when memory clears:**

```
free -g                                              # require available >= 36 GB (3 x 12 G)
tools/cap.sh 12G -- cargo build --offline
```

Do not start a proof build; the first decisive check is the re-emit + syntactic
gate in section D, which is cheap and reveals the exact next unbound token.

## Provenance / source list

- `src/tools/emit.rs`: `inner_padown_close_checked` (`14391`), the helper strings
  (`15194-15207`), the ARM-only refusal (`16039-16054`), `assemble_madd_candidate`
  (`16023`), `terminal_exit_stitch` (`12576`), the role-map construction
  (`19252-19334`), the `VarArith::Madd` dispatch (`18923`), the `MADD_*_HELPERS`
  (`13490-13612`), the zero-trip template (`13624-13665`).
- `src/tools/arith_derive/`: `carried_state` (`eliminate.rs:2493`),
  `is_x86_carry_chain_low_word` (`eliminate.rs:2450`), `is_x86_zeroing_idiom`
  (`eliminate.rs:2435`), `PropagatedCarry`/`propagated_carry`
  (`eliminate.rs:2996/3026`), `decode_x86_rmw_footprint` (`eliminate.rs:1410`),
  `Arch` (`lift.rs:18`), `is_zero_operand` (`lift.rs:974`),
  `derive_return_transition` (`returned.rs:82`), `canonical_complement`
  (`remainder.rs:1113`), `outer_initial_obligation`/`inner_recursion_lowered`
  (`positional.rs:3075/1034`), `carry_chain_order` (`derive.rs:1028`).
- `.bench/s2n-bignum/x86/proofs/x86.ml`: `X86_STEP_TAC` (`5027`),
  `X86_VERBOSE_STEP_TAC` (`5062`), `X86_VACCSTEP_TAC` (`5114`),
  `X86_VSTEPS_TAC` (`5133`), `X86_VACCSTEPS_TAC` (`5139`),
  `X86_ACCSTEPS_TAC` (`5157`), `X86_SIM_TAC` (`5182`), `X86_ACCSIM_TAC` (`5194`),
  `X86_MK_EXEC_RULE` (`2769`), `X86_MK_CORE_EXEC_RULE` (`5750`).
- `.bench/s2n-bignum/arm/proofs/arm.ml`: `ARM_STEP_TAC` (`498`),
  `ARM_VACCSTEP_TAC` (`584`), `ARM_VSTEPS_TAC` (`603`),
  `ARM_ACCSTEPS_TAC` (`627`), `ARM_SIM_TAC` (`651`), `ARM_ACCSIM_TAC` (`662`).
- `.bench/s2n-bignum/x86/proofs/bignum_madd.ml` (reference only) and
  `.bench/s2n-bignum/x86/generic/bignum_madd.S` (source of record).
- `research/receipts/xcii324-x86-madd-rotation.md` (what is already fixed:
  the literal-zero drop, the declared top carry, the three word roles, the
  zeroing idiom, the propagated carry).
