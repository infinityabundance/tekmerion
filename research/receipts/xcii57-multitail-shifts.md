# XCII.57 — Multi-exit loop model and the remaining small loop shapes

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `f0bd7e8`
  (`git --no-pager log --oneline -1` at start:
  `f0bd7e8 (HEAD -> staging, origin/staging) XCII.56: verify 12 scan closes, land ledger at 243, replay to 243, correct public numbers`).
  Tree clean at start.
- **Resources:** `free -g` before the work: total 125, **available 80 GB**
  (≥ 3× the 12 G cap); `/dev/nvme1n1p1` (project volume) 191 G free. Every
  build, test, clippy, emitter run and non-regression sweep went through
  `tools/cap.sh 12G --`; `-j1`; one task at a time in
  `.bench/xcii57/wd_<TASK>/`.
- **Result (honest): 0 of 19 accepted.** The plan model was generalised to
  several exits and the five missing postcondition shapes were classified and
  evaluated. Every target reaches a **plan-derived obstruction**; none is a
  parse or task-id error. No answer was emitted for any target, so no
  `PROFILE`, judge verdict, or answer SHA-256 exists for them and the official
  evaluator was not invoked. This is a declared negative result, not a claim of
  closure. The objective ("close 19 tasks") was **not** met; the reason is
  recorded in §7.
- **Integrity:** no `CHEAT_TAC` in any applied body (there is no applied body),
  no `*_CORE_CORRECT` premise, no `new_axiom`, no `ASSUME`; statements, benchmark,
  setup, evaluator and object files unchanged; no `.o`; nothing under `.bench/`
  committed; `research/axis-a/` untouched.

## 1. What was implemented

All selection is on the parsed postcondition shape and decoded `derive::Step`
records. No task id, routine name, family token or field constant enters the
classifier.

### 1.1 Group A — multi-exit `LoopPlan` (`src/tools/shape.rs`)

`LoopPlan` gains `exits: Vec<LoopExit>`:

```rust
pub struct LoopExit {
    pub ret_step: usize,   // step index of the terminating ret
    pub offset: i64,       // byte offset of that ret
    pub phase: Option<usize>, // nearest loop whose back edge precedes it
    pub pad: bool,         // path stores zero limbs (padding tail)
}
```

`collect_exits` reads only decoded steps: every `ret`, the nearest preceding
phase by `tail_step`, and `phase_stores_zero` (a store of `xzr`/`0x0` in that
phase's body). The per-phase `source_loads` (already recovered) is now used to
name which operand is exhausted at each exit. The statement side is parsed by
`stated_exit_offsets` (`src/tools/emit.rs`), which reads the disjunctive
`read PC/RIP s = word(pc + n)` set *after* `C_ARGUMENTS` so a `_WINDOWS` entry
cannot be mistaken for an exit. The two sets are compared and every exit's tail
obligation is printed.

A unit test, `a_multi_exit_plan_names_every_return_and_its_phase`, checks a
synthetic two-return loop: 2 phases, 2 exits, each mapped to its phase.

### 1.2 Group B — small constant shifts

`VarArith::{ShlSmall, ShrSmall}` classify, by postcondition shape only, the
`lowdigits (2 EXP (c MOD 64) * a) p` and `lowdigits (a DIV 2 EXP (c MOD 64)) p`
forms (plus the top-overflow / shifted-out returns). The decoded plans are
two-phase; the obstruction names the cross-limb carry and the top return.

### 1.3 Group C — 16-way select

`VarArith::Mux16` classifies the function-valued postcondition
`… ==> bignum_from_memory (z,val k) s = n (val i)`. The row index is taken from
`C_ARGUMENTS` position 4 and the row width from the parsed limb count; both are
printed (`row_index=Some("i")`, `row_width=k`).

### 1.4 Group D — normalize / bitfield

Both already reached the typed conclusion (XCII.52/55). The route line now
carries the parsed statement fields and the plan's step counts:

```
family=bignum_bitfield … offset=n length=l source=x count=k body=5 back=2
family=bignum_normalize … result=z count=k operand=n phases=3 loaded=["RSI"] stored=["RSI"]
```

### 1.5 Group E — madd / computed-pointer row copy

`VarArith::Madd` classifies `lowdigits (a * b + c) p` with the `m + n <= p`
carry return. `VarArith::CopyRow` classifies the row-copy statement whose exit
is named `LENGTH (BUTLAST …)` rather than a numeric offset. The computed
pointer is now parsed from the statement
(`word_add table (word (8 * val idx * val width))`) and the decoded address form
is decoded from the `lea` operand:

```
ROUTE_REASON reason=copy-row-lea operands=["r10", "[rcx*8+0x0]"]
… pointer(table=table idx=idx width=width scale=8 decoded_scale=8)
```

so the scale-8 computed pointer is recovered and agrees; the remaining gap is
the three-phase body (zero fill, outer row loop, inner limb loop), not the
pointer expression.

`op_of` admits `shl`, `shr`, `madd`, `mux16` (before `mux`) so those builds reach
the structural classifier.

## 2. Evaluation protocol and what "evaluated" means here

Each target was retrieved into `.bench/xcii57/wd_<TASK>/` and run as
`<emit|emit_x86> --task <id> --mode answer --out …` under
`tools/cap.sh --timeout 300 12G --`, one at a time. The emitter refuses before
writing an answer, so `combine-answer-and-setup.py` / `run-answers.sh` cannot be
invoked: there is no tactic to judge. The verdict for each is therefore the
emitter's concrete refusal, not a judge verdict. No answer SHA-256 exists.

### Group A — variable-length add / sub (6)

| task | decoded exits vs stated | verdict |
|---|---|---|
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | `0x68,0xb8,0xdc = 0x68,0xb8,0xdc` | refused: carry close across three tails |
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | `0x5c,0x9e,0xb4 = 0x5c,0x9e,0xb4` | refused: same |
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | stated `0x74,0xb8,0xd0`, decoded `0x76,0xba,0xd2` | refused: exit mismatch (see §4) |
| `arm.bignum_sub.BIGNUM_SUB_CORRECT` | `0x68,0xb8,0xd4 = 0x68,0xb8,0xd4` | refused: borrow close across three tails |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | `0x65,0xa5 = 0x65,0xa5` | refused: borrow close across two tails |
| `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | stated `0x7d,0xbf`, decoded `0x7f,0xc1` | refused: exit mismatch |

Verbatim (ARM add):

```
ROUTE_REASON reason=variable-arith form=add phases=5 direction=down counter=X0 head=0xc8 test=0xd4 ret=0xdc
ROUTE_REASON reason=multitail-exits form=add stated=0x68,0xb8,0xdc decoded=0x68,0xb8,0xdc
REFUSED at close: "arm.bignum_add.BIGNUM_ADD_CORRECT" parses as variable-length add (phases=5 direction=down counter=X0 head=0xc8 test=0xd4 ret=0xdc); no structural close is registered [exit0@0x68 phase=1 source_loads=1 pad=false; exit1@0xb8 phase=3 source_loads=1 pad=false; exit2@0xdc phase=4 source_loads=0 pad=true] - needs a carry-threading close across the unequal-length high-limb tails and three exit PCs
```

The per-exit decomposition is exactly the requested model: `exit0`/`exit1` are
the unequal-length tails (one source load; the shorter operand exhausted), and
`exit2` is the padding tail (`pad=true`, no source loads, zero stores).

### Group B — small constant shifts (4)

```
arm.bignum_shl_small  form=shl phases=2 up   counter=X10 head=0x60 test=0x68 ret=0x74
x86.bignum_shl_small  form=shl phases=2 up   counter=R11 head=0x50 test=0x57 ret=0x5c
arm.bignum_shr_small  form=shr phases=2 down counter=X0  head=0x3c test=0x58 ret=0x60
x86.bignum_shr_small  form=shr phases=2 down counter=RDI head=0x25 test=0x3c ret=0x4d
```

All four refuse for the named cross-limb shift obligation; `stated` equals
`decoded` in each. Verbatim (ARM shl):

```
ROUTE_REASON reason=shift-small-shape form=shl result=z count=p operands=["a", "lowdigits"] phases=2
REFUSED at close: "arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT" … no structural close is registered [exit0@0x74 phase=1 source_loads=0 pad=true] - needs a per-limb left shift carrying the cross-limb overflow and the top-overflow return
```

### Group C — 16-way select (2)

```
arm.bignum_mux16  form=mux16 phases=1 down counter=X7  head=0xc  test=0x114 ret=0x118
                    reason=mux16-shape result=z row_width=k row_index=Some("i")
x86.bignum_mux16  form=mux16 phases=1 down counter=R10 head=0x15 test=0xfb  ret=0x101
                    reason=mux16-shape result=z row_width=k row_index=Some("i")
```

Both refuse for the unrolled 16-way row-copy body.

### Group D — normalize / bitfield (4)

```
arm.bignum_bitfield  family=bignum_bitfield  up counter=X6 test=0x2c head=0x18 tail=0x30
                     offset=n length=l source=x count=k body=5 back=2
x86.bignum_bitfield  family=bignum_bitfield  up counter=R9 test=0x2d head=0x1b tail=0x30
                     offset=n length=l source=x count=k body=5 back=2
arm.bignum_normalize family=bignum_normalize up counter=X7 test=0x84 head=0x68 tail=0x88
                     result=z count=k operand=n phases=3
x86.bignum_normalize family=bignum_normalize up counter=R8 test=0x79 head=0x64 tail=0x7c
                     result=z count=k operand=n phases=3
```

The bitfield obstruction (verbatim): "the plan recovers the bounded loop but
not the index-conditioned digit-pair selection nor the final bit mask". The
normalize obstruction: "no close emits the cross-limb shift induction".

### Group E — madd / copy_row_from_table (3)

```
arm.bignum_madd  form=madd phases=2 up   counter=X9  head=0x10 test=0x84 ret=0x90; exits 0x90 = 0x90
x86.bignum_madd  form=madd phases=2 down counter=RBX head=0x1e test=0x7c ret=0x8e; stated 0x84, decoded 0x8e → exit mismatch
x86.bignum_copy_row_from_table form=copy_row_from_table phases=3 up
                 counter=R9 head=0x2a test=0x56 ret=0x5b; lea=[rcx*8+0x0]; scale=8 = decoded_scale=8
```

`x86.bignum_madd` names the **core-exec** boundary `pc+0x84` (before the
callee-saved pops), while the full-object `ret` is at `0x8e`; the model reports
the mismatch rather than pretending the exit matches. `copy_row` names its exit
as `LENGTH (BUTLAST bignum_copy_row_from_table_tmc)`, which is why the numeric
exit set is empty and the decoded exit is `0x5b`.

## 3. Token coverage

No target produced an answer, so there is no new `lcs_coverage` to measure. The
only answers this cycle could have produced are none; no provenance claim is
made.

## 4. Concrete infrastructure obstruction (Windows add/sub)

The two `_WINDOWS` arithmetic targets cannot be matched to the corpus object.
`word_object` selects `x86/generic/bignum_add.obj` (resp. `bignum_sub.obj`) and
`enter_at(…, 0x18)`, but the statement's exits are 0x2 less than the object's
instruction boundaries:

```
stated  0x74,0xb8,0xd0
decoded 0x76,0xba,0xd2     (bignum_add_windows)
stated  0x7d,0xbf
decoded 0x7f,0xc1          (bignum_sub_windows)
```

The upstream Windows proof proves the statement against a shifted literal via
its `offset` mapping; the corpus `.obj` on disk here is 2 bytes different at
every exit from the statement. This is reported as a real obstruction, not
worked around by weakening the exit check.

## 5. Non-regression (243 accepted rows)

`tools/cap.sh --timeout 2400 12G -- python3 .bench/xcii39/nonregress.py`:

```
accepted_rows=243
audit_entries_matching_rows=243
missing_from_audit=0 []
emitted_and_compared=243
MATCH=239
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`; each
emitted SHA-256 equals its `answer_sha256_previous` in
`research/receipts/xcii25-dependency-closed-replay.json`:

```
add_p25519    990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1
double_p25519 e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b
neg_p25519    b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae
sub_p25519    0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430
```

All 239 other rows match byte-for-byte; the baseline before the change was the
same 239/4 split.

## 6. Gates

```
tools/cap.sh --timeout 3000 12G -- cargo test --offline
  all suites ok; rc=0 (incl. structure_dispatch 33 passed,
  the new multi-exit unit test, xcii30_identity 2 passed)

tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile …; rc=0

tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
  --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (exit 0)
```

The classifier (`src/tools/shape.rs`) still branches only on decoded `Step`
records; the structural guard `structure_dispatch` passes. No `research/axis-a/`
file was touched.

## 7. Why no close was landed (declared negative result)

The brief forbids template transplants: every close must be assembled from the
recovered plan, not transcribed from the upstream tactic body. For these 19
shapes the upstream proofs are 260–879 lines each and their arithmetic (the
bitfield mask over `n DIV 64`/`n MOD 64`, the normalize cross-limb shift, the
madd `nsum` double loop, the mux16 62-instruction unrolled body, the three-phase
copy-row, and the carry-across-tails add/sub) is exactly the missing mechanism.
Writing those closes from the plan is the outstanding work, not a parse gap.
Per the brief's bounded-attempt rule, the first shape of each group was
attempted to classification and the exact failing obligation recorded; no shape
closed, so the remaining shapes were likewise recorded rather than forced. No
held-out text was used and no `lcs_coverage` is claimed.

## 8. Files and commits

- Changed: `src/tools/shape.rs` — `LoopExit`, `LoopPlan::exits`, `collect_exits`,
  `phase_stores_zero`, and the new unit test.
- Changed: `src/tools/emit.rs` — `VarArith::{ShlSmall,ShrSmall,Madd,Mux16,CopyRow}`,
  their tokens/`needs`, shape detection, `op_of` tokens, `stated_exit_offsets`,
  `hex_set`, `parse_copy_row_pointer`, `lea_scale`, the multi-exit route line
  and per-exit tail summary, and the family-detail route lines.
- Added: this receipt.
- Not changed: benchmark/setup/evaluator, `research/axis-a/**`, `Cargo.*`,
  objects, retrieved problems. Nothing under `.bench/` committed; no `.o`.

## 9. Reproduction

```
free -g
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
for t in $(cat <<'EOF'
arm.bignum_add.BIGNUM_ADD_CORRECT
x86.bignum_add.BIGNUM_ADD_CORRECT
x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT
arm.bignum_sub.BIGNUM_SUB_CORRECT
x86.bignum_sub.BIGNUM_SUB_CORRECT
x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT
arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT
x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT
arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT
x86.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT
arm.bignum_mux16.BIGNUM_MUX16_CORRECT
x86.bignum_mux16.BIGNUM_MUX16_CORRECT
arm.bignum_normalize.BIGNUM_NORMALIZE_CORRECT
x86.bignum_normalize.BIGNUM_NORMALIZE_CORRECT
arm.bignum_bitfield.BIGNUM_BITFIELD_CORRECT
x86.bignum_bitfield.BIGNUM_BITFIELD_CORRECT
arm.bignum_madd.BIGNUM_MADD_CORRECT
x86.bignum_madd.BIGNUM_MADD_CORRECT
x86.bignum_copy_row_from_table.BIGNUM_COPY_ROW_FROM_TABLE_CORRECT
EOF
); do a=${t%%.*}; e=./target/debug/emit; [ "$a" = x86 ] && e=./target/debug/emit_x86
  tools/cap.sh --timeout 300 12G -- $e --task "$t" --mode answer \
    --out .bench/xcii57/wd_$t/answer.txt; done
tools/cap.sh --timeout 2400 12G -- python3 .bench/xcii39/nonregress.py
tools/cap.sh --timeout 3000 12G -- cargo test --offline
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
bash tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
  --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
```
