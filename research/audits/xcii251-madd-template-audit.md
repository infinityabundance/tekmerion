# XCII.251 (T11.46.5.3) — audit of the madd-specific proof-construction constructs

**Status: pre-freeze, read-only emission audit.** No emitted tactic changed. No
source, sealed artifact, HOL source or prelude was modified. This document
records what the emitter *constructs*, which of those constructs are generic,
which are already derived from the decoded `KernelPlan`/steps/roles, and which
are madd-shaped and still need a fence before the sealed engine is re-frozen and
called "the general one".

Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `77e98a4`
(`XCII.250: pre-register the pilot primary endpoint; reframe the ablation claim`).
All line numbers below were checked against that tree.

The queue item is `T11.46.5.3` in `TODO.md:15245`:

> Audit madd-specific constructs (`MADD_VAL_CSEL_MIN`, `MADD_VAL_CSEL_SUB`,
> `MADD_LS_PURE`, literal step ranges) into general / derivable /
> madd-only-fenced (T11.43.8).

The claim wording this protects is `research/experiments/ablation-aligned.md`
§4a (`T11.46.7.1`): the result is about **expressibility and solvability** of
the position-weighted target in one representation, not mathematical necessity.
This audit does not touch that claim; it only fixes what the emitter may emit.

## 1. Method

1. Read the four inline helper blocks and the four close functions in
   `src/tools/emit.rs` (line ranges in §2).
2. Read the two gates that restrict the decoded prologue/zero-trip closes:
   `src/tools/emit.rs:13370` and `src/tools/emit.rs:14192`.
3. Read the test scaffolding (`tests/xcii245_zero_trip.rs`) and the two
   different-`accumulate` fixtures (`tests/xcii175_remainder.rs`,
   `tests/xcii205_pointwise_run.rs`).
4. Read the freeze surface: `research/sealed/frozen.json` and
   `tools/freeze_sealed_engine.py`.
5. For each construct, classify it as exactly one of:
   - **general** — routine-independent lemma/tactic any plan may use; keep.
   - **derivable** — an expression that should come from the decoded plan; state
     the decoded fact it comes from.
   - **madd-only** — tied to this routine's shape; must be fenced so it cannot
     fire on another target.
6. Add a guard (`tests/xcii251_madd_fence.rs`) that demonstrates the fence
   without changing emission (§5, D2).

## 2. The decoded-prologue / zero-trip surface

| name | current `emit.rs` range |
|---|---|
| `MADD_PROLOGUE_BRANCH_HELPERS` | 12340–12364 |
| `MADD_ACC_CLOSE_HELPERS` | 12374–12405 |
| `MADD_ZERO_TRIP_HELPERS` | 12416–12462 |
| `MADD_ZERO_TRIP_CLOSE_TEMPLATE` | 12474–12515 |
| `zero_trip_conservation_close` | 12528–12561 |
| `prologue_branch_decision` | 12583–12630 |
| `prologue_accumulator_close` | 12642–12747 |
| `prologue_pointer_close` | 12793–12902 |
| `inner_padown_close_checked` | 12944–14353 |
| prologue split | 13318–13342 |
| prologue-accumulate gate | 13354–13370 |
| pointer close use | 13389–13418 |
| zero-trip attempt | 14129–14272 |
| zero-trip gate | 14176–14193 |

The **only** gate that selects the accumulator/pointer/zero-trip closes is, at
`13370`:

```rust
let acc_close = if prologue_accumulated == vec![2, 3] && prologue_len >= 4 {
```

and, at `14192`:

```rust
let zero_close_available = prologue_accumulated == vec![2, 3] && prologue_len >= 4;
let zero_tail = if zero_close_available {
```

`prologue_accumulated` is computed from the decoded steps and the decoded
`BodyDecomposition::accumulate` set (13354–13369 and 14176–14191); the
per-step test is `prologue_acc_steps.contains(&k) && !plain_adc`, where
`plain_adc` is a decoded `adc` whose remaining operands are all `xzr`. On the
real `bignum_madd` slice this filters to `[2, 3]` (steps 2=`adds x6,x6,x8`,
3=`adcs x7,x7,xzr`; step 4 is the plain `adc x8,xzr,xzr`), with
`prologue_len = body.inner.0 − body.prologue.0 = 21 − 5 = 16`.

On the public production path `inner_padown_close_checked` is reached only from
`assemble_madd_candidate` (`emit.rs:14506`, called at `17928`), whose route is
`reason=madd-answer` (`17944`). The renderer is also `pub`, so the unit tests
exercise it directly with arbitrary plans; the gate above is what protects those
call sites.

## 3. Classification table

Legend: **G** general, **D** derivable, **M** madd-only (fence).

| # | Construct | symbol / file:line | emitted by | current restricting condition | class | recommended action |
|---|---|---|---|---|---|---|
| 1 | `MADD_VAL_CSEL_MIN` | `emit.rs:12340` (def); applied `12624`, `12820` | `prologue_branch_decision`, `prologue_pointer_close` | branch-decision: a decoded control branch before the inner head (`prologue_split`, `13318–13342`); pointer close: the `[2,3] && len>=4` gate (`13370`) | **G** | keep the lemma. The *application* is madd-shaped (row 14); fence that, not the lemma. |
| 2 | `MADD_VAL_CSEL_SUB` | `emit.rs:12350` (def); applied `12626`, `12825` | same | same | **G** | keep the lemma; fence the application (row 14). |
| 3 | `MADD_LS_PURE` | `emit.rs:12358` (def); applied `12595`, `12603` | `prologue_branch_decision` | decoded control branch before inner head | **G** | keep the lemma; fence the `b.ls` idiom (row 15). |
| 4 | `MADD_ADC_CARRY` | `emit.rs:12374` (def) | `MADD_ACC_CLOSE_HELPERS` (inlined text) | only inlined when the prologue close is selected (`13370`) | **G** | keep; note it is currently defined but not applied (dead text, harmless). |
| 5 | `MADD_ACC_FOLD` | `emit.rs:12381` and `12416` (defs); applied `12688` | `prologue_accumulator_close`; also used inside `ZT_FOLD` (`12451`) | `[2,3] && len>=4` (`13370`) | **G** | keep. |
| 6 | `ZT_FOLD` | `emit.rs:12440` (def); applied `12506` | `MADD_ZERO_TRIP_CLOSE_TEMPLATE` | `[2,3] && len>=4` (`14192`) | **G** | keep. |
| 7 | `NSUM_APPEND_I` | `emit.rs:12459` (def); applied `12507` | `MADD_ZERO_TRIP_CLOSE_TEMPLATE` | `[2,3] && len>=4` (`14192`) | **G** | keep. |
| 8 | `MADD_ZERO_TRIP_CLOSE_TEMPLATE` | `emit.rs:12474` | `zero_trip_conservation_close` (`12528`), called at `14217` | `[2,3] && len>=4` (`14192`) | **D** (still madd-shaped) | keep gated pre-freeze. The identifiers are decoded, but the store-frame/diagonal/accumulator *structure* is the madd zero-trip write footprint; move to a store-conservation constructor selected from the decoded write footprint (T11.46.3.1) before calling it general. |
| 9 | `@…@` placeholder substitution | `emit.rs:12546–12560` | `zero_trip_conservation_close` | none beyond the gate | **D** | keep. `@ZP@`←`kernel.result`; `@XP@`/`@YP@`←the matching `ArrayRole::pointer`; `@P@`/`@M@`/`@N@`/`@I@`/`@C@`←`KernelPlan` (`len_p`/`len_m`/`len_n`/`body_index`/`operand_c`); `@LOW@`/`@MID@`←decoded `RegisterRole::Word`; `@PRE@`/`@POST@`←computed simulation states; `@GHOST@`←`RemainderGhost`. Only `@ENTRY@` is a literal simulator state name, `"z0"` (`14222`). |
| 10 | `keep_range` / `prologue_keep` | `emit.rs:13097`, `13114` | `inner_padown_close_checked` | none (ranges are decoded) | **D** | keep. `lo..=hi` and `body.prologue.0 + k − 1` come from `BodyDecomposition` + decoded `steps`; per-step accumulate is the decoded set; register nomination is the decoded `word_writes`. The `X6`/`X7`/`X8` fallbacks (row 16) are the only literals. |
| 11 | prologue accumulate set `[2,3]` | `emit.rs:13354–13370`, `14176–14192` | the two gates | — (it *is* the gate) | **M** | replace the literal `vec![2,3]`/`>=4` with a decoded predicate: "the accumulating prologue steps are a consecutive `adds`/`adcs` pair". Until then it is the fence and must stay. |
| 12 | literal step ranges | `emit.rs:12971–12974` (lengths), `13428`/`13445` (`1--prologue_len`), `13723–13724` (`1--1`, `2--exit_len`), `13737` (`1--exit_len`), `13116` (`1..=hi`), `13099` (`lo..=hi`) | `inner_padown_close_checked` | — | **D** for the computed ranges; **M** for the `vec![2,3]`/`>=4` step-shape constants | keep the computed ranges (they are decoded lengths, not offsets). Replace the `[2,3]`/`4` constants as in row 11. |
| 13 | decoded states `s11` / `s15` | `emit.rs:14168–14169`, substituted `12557–12558`, used `14221–14226` | `zero_trip_conservation_close` | gate `14192` | **D** | keep. `pre_state = s{post_start}` and `post_state = s{zero_len}` are computed from the decoded branch/target indices (`post_start=11`, `zero_len=15` on the real chain), not literals. |
| 14 | `csel` min/sub idiom | `prologue_branch_decision` `12583–12630` (`ta/ae/be` at `12588–12591`); `prologue_pointer_close` `12793–12902` (`ta/ae/be` at `12798–12801`) | `inner_padown_close_checked` (`13431`, `13389`) | branch decision: any decoded control branch before the inner head; pointer close: `[2,3] && len>=4` | **M** | fence: require the decoded `cmp; csel lo; subs; csel hs; subs; b.ls` sequence (or refuse when the operands/flags differ) instead of "any control branch". The pointer close is already behind the `[2,3]` gate; the branch decision is not. |
| 15 | `b.ls` split | `prologue_split` `13318–13342`; `zero_attempt` `14129–14272`; `MADD_LS_PURE` tail `12595–12605` | `inner_padown_close_checked` | `is_control_branch` (`8121`) + `branch_target_index` (`8172`); `pre == 0 \|\| pre >= prologue_len → None` (`13338`); `target < branch \|\| test < target \|\| start > branch → None` (`14148`) | **M** | fence to the decoded `b.ls` on the `subs` flags, not any `b*`/`cbz`/`j*`. |
| 16 | `X6`/`X7`/`X8` register fallbacks | `emit.rs:13062–13073` | `inner_padown_close_checked` | `roles.registers` has fewer than three `RegisterRole::Word` entries | **M** | refuse (typed error) instead of defaulting to madd's registers; a non-madd plan would otherwise emit madd register names. |
| 17 | `Rghost` / `RemainderGhost` | `arith_derive/remainder.rs:1047`, `1054`, `1072`, `1120`; used `emit.rs:13694–13712`, `14200–14216` | exit simulation; zero-trip close (`@GHOST@`) | exit: `exit_len >= 3`; zero: gate `14192` | **D** | keep. The complement is instantiated from `discover_madd_remainder(...).remainder_term()` (`emit.rs:13604`), with `RemainderGhost::from_decoded` as the recorded fallback. |

Two decoded helpers used by the split are routine-independent decoders and are
**G**: `is_control_branch` (`emit.rs:8121`) and `branch_target_index`
(`emit.rs:8172`). They read the mnemonic and the branch operand; they name no
routine.

## 4. Generic HOL facts *used* vs. pieces *constructed*

The close **uses** prelude/derived facts; it does not invent them:

| fact | use site(s) |
|---|---|
| `CONSERV_ZERO` | `emit.rs:12513`; zero-trip tail `14106`, `14116` |
| `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` | `emit.rs:12491`; exit fallback `14054` |
| `MOD_UNIQ` | `emit.rs:12504`, `12505`, `12676`, `12683` |
| `VAL_WORD_BITVAL` | `emit.rs:12499`, `12686`, `12689` |
| `GSYM EXP_MULT` | `emit.rs:12511`, `12512`, `12514`, `13946` |

These are general — any plan may use them. The pieces the emitter **constructs**
are the inline `let … = prove` blocks in §2 rows 1–8 and the `@…@`-templated
tactic in row 8; rows 1–7 are also general *facts*, but they are constructed
inline rather than added to the prelude, so the answer gains no new library
root.

## 5. Answers

### 5.1 Which constructs can currently fire on a non-madd target, and are they safe?

- **In production, none.** `inner_padown_close_checked` is called only by
  `assemble_madd_candidate` (`emit.rs:14506`, `17928`), on the `reason=madd-answer`
  route (`17944`).
- **Through the public renderer** (`inner_padown_close_checked` is `pub` and the
  tests call it directly), the gated closes — prologue accumulator close,
  pointer close, zero-trip close — require
  `prologue_accumulated == vec![2, 3] && prologue_len >= 4` (`13370`, `14192`).
  A plan failing it gets neither close. This is demonstrated by
  `tests/xcii251_madd_fence.rs` with two near-miss plans and by the existing
  `tests/xcii205_pointwise_run.rs` fixture, whose `accumulate` is
  `vec![20, 22, 23, 24]` (`xcii205_pointwise_run.rs:121`); its decoded prologue
  accumulation is `[16]`, so the gate is false and its five tests are unchanged.
- **The csel/branch-decision constructs can fire on a non-madd plan** whose
  `prologue_split` (`13318–13342`) finds a control branch in
  `[outer_head, inner_head)` and whose `zero_attempt` (`14140–14151`) finds the
  target. They are **safe**: the lemmas are universally true, and both the split
  arm (`TRY ({initial})` at `14333`) and the zero attempt (`TRY ({zero_body})`
  at `14270`) are guarded, so a shape mismatch leaves the residual instead of
  raising. But they are **not fenced by shape** — the only restriction is "a
  control branch exists". That is the gap rows 14–15 must close.
- **The exact marker substrings `Rghost`, `ZT_FOLD`, `MADD_VAL_CSEL_MIN` are not
  close-only.** The zero arm always splices `MADD_PROLOGUE_BRANCH_HELPERS` and
  `MADD_ZERO_TRIP_HELPERS` into its text (`emit.rs:14242`), and the exit
  simulation always ghosts `Rghost`, so those substrings appear on a near-miss
  plan too. `tests/xcii251_madd_fence.rs` therefore asserts on the *application*
  of the helpers (the `MADD_ZERO_TRIP_CLOSE_TEMPLATE` comment and the
  `ZT_FOLD)`/`MOD_UNIQ` applications), not on the definitions (§6).

### 5.2 Which must be moved/fenced before the frozen engine can be called "the general one"?

Recorded here; **not changed in source** (this audit is read-only):

1. **`csel`/`b.ls` idiom (rows 14–15).** `prologue_branch_decision` and
   `prologue_split`/`zero_attempt` must recognise the decoded
   `cmp; csel lo; subs; csel hs; subs; b.ls` sequence (operands and flags) and
   return `None` when it is absent, instead of accepting any `is_control_branch`
   (`emit.rs:8121`). Proposed site: `prologue_split` (`13318–13342`) and
   `zero_attempt` (`14140–14151`), with the shape check reused by
   `prologue_branch_decision`.
2. **Literal step-shape gate (row 11).** Replace
   `prologue_accumulated == vec![2, 3] && prologue_len >= 4` at `13370` and
   `14192` with a decoded predicate: the accumulating prologue steps are a
   consecutive `adds`/`adcs` pair, with the prologue long enough to contain it
   plus the trailing plain `adc`. No `[2,3]` or `4` literal.
3. **Register fallbacks (row 16).** `low_reg`/`mid_reg`/`high_reg`
   (`13062–13073`) must return a typed refusal when the role map does not expose
   three `RegisterRole::Word` entries, rather than defaulting to `X6`/`X7`/`X8`.
4. **Zero-trip template structure (row 8).** Extract the store-conservation
   constructor from `MADD_ZERO_TRIP_CLOSE_TEMPLATE` and select it from the
   decoded write footprint (`T11.46.3.1`), so the zero-trip branch is chosen by
   the decoded epilogue store rather than by the `[2,3]` shape.

Items 1–3 can be done without changing any emitted byte on the real `madd`
chain (they only refuse shapes that are not `madd`), but this audit does not
make them.

### 5.3 Which are already general or already derived?

- **Already general (keep):** `MADD_VAL_CSEL_MIN`, `MADD_VAL_CSEL_SUB`,
  `MADD_LS_PURE`, `MADD_ADC_CARRY`, `MADD_ACC_FOLD`, `ZT_FOLD`,
  `NSUM_APPEND_I`; the generic facts in §4; `is_control_branch`/
  `branch_target_index`.
- **Already derived (keep):** the `@…@` substitution (row 9); `keep_range` /
  `prologue_keep` (row 10) and the computed `(1--n)` ranges (row 12); the
  decoded states `s11`/`s15` (row 13); the `Rghost` complement through
  `discover_madd_remainder`/`RemainderGhost` (row 17).

## 6. D2 — the fence guard

`tests/xcii251_madd_fence.rs` renders three plans through the public
`inner_padown_close_checked`:

| plan | `prologue` | `accumulate` | `prologue_accumulated` | `prologue_len` | gate |
|---|---|---|---|---|---|
| real `madd` | `(5, 20)` | `[6, 7, 8, 22, 23, 24]` | `[2, 3]` | 16 | **true** |
| non-pair | `(5, 20)` | `[8, 22, 23, 24]` | `[2]` | 16 | false |
| short prologue | `(18, 20)` | `[19, 20, 22, 23, 24]` | `[2, 3]` | 3 | false |

The test asserts the real plan contains the close-only text
(`MADD_ZERO_TRIP_CLOSE_TEMPLATE`'s comment, `prologue_accumulator_close`'s
comment, the `ZT_FOLD)` application, and `MATCH_MP_TAC MOD_UNIQ`), and each
near-miss plan does not. It also asserts the near-miss plan still contains the
gate-independent helper definitions (`let MADD_VAL_CSEL_MIN = prove`,
`let ZT_FOLD = prove`) and the exit-simulation `ABBREV_TAC \`Rghost =`, which
documents why the brief's named substrings are not used as the close marker.

Because the two close functions are the only producers of those strings and
each is selected only on `prologue_accumulated == vec![2, 3] && prologue_len >= 4`
(`13370`, `14192`), deleting either conjunct makes one of the near-miss plans
emit the close, and the corresponding assertion fails. The second near-miss plan
isolates the `prologue_len >= 4` conjunct; the first isolates
`prologue_accumulated == vec![2, 3]`.

The emitted tactic was **not** changed. If the gate cannot be exercised without
an `emit.rs` edit, that edit is recorded in §5.2 and not made.

## 7. Re-freeze surface (for the next step)

`tools/freeze_sealed_engine.py` hashes the engine binaries
`target/release/emit` and `target/release/emit_x86` (or `target/debug` if
release is absent), `Cargo.lock`, the dependency closure, the kernel scripts
`tools/madd_prelude_check.ml`, `tools/mul_forms_check.ml`,
`tools/telescope_check.ml`, the HOL entry/library and prelude objects, and the
toolchain versions. It does **not** hash `src/tools/emit.rs` directly; the
engine binary digest is the effective source pin. Any fence changes in §5.2
therefore require a rebuild and a re-freeze (T11.46.5.4), with the superseded
`frozen.json` digest recorded.

`research/sealed/frozen.json` currently records schema
`sealed-engine-freeze/v1`, manifest prefix `4437f90f`, `emit` sha256
`52b06fb0…d7d85a`, `emit_x86` sha256 `5883dc9e…1d7950f`, rustc
`1.98.0`, ocaml `5.4.0`. This audit does not modify it.

## 8. Conclusion

The arithmetic/append lemmas (`MADD_VAL_CSEL_*`, `MADD_LS_PURE`,
`MADD_ADC_CARRY`, `MADD_ACC_FOLD`, `ZT_FOLD`, `NSUM_APPEND_I`) are **general**
and need no fence. The identifiers, `keep_range`, the decoded states and the
ghost are **already derived** from the decoded plan. What remains madd-shaped is
(a) the csel/`b.ls` idiom emission, (b) the literal `[2,3]`/`>=4` step-shape
gate, (c) the `X6`/`X7`/`X8` fallbacks, and (d) the structural form of the
zero-trip template. These are recorded as required fences in §5.2; none was
applied here.
