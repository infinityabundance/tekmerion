# XCII.276 — admit the `ALLPAIRS nonoverlapping [..] [..]` precondition form

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `1c58899` (`1c58899a12a8c5eca78f922ad073704c2ee8059e`)
- **Working tree:** `src/tools/emit.rs` modified (186 insertions, 0 deletions) and this
  receipt added. Not committed, not pushed.
- **Deliverable:** teach `parse_nonoverlapping` the `ALLPAIRS nonoverlapping [listA]
  [listB]` shape, add a unit test over the exact sealed query texts, re-run the
  object-driven probes for `arm.bignum_ksqr_16_32` and `x86.bignum_kmul_16_32`, and
  record byte-preservation for the ARM `add`/`madd` anchors.
- **Result in one line:** the ARM `ksqr_16_32` premise now parses and the probe gets past
  "cannot find nonoverlapping shape"; both probes still refuse (fail-closed
  unknown-operation guard), `kmul`'s query did not need the new branch, and the two
  anchors are byte-identical. **This admits the shape only; whether a route closes is a
  separate question and nothing here claims a proof.**

## 1. The actual texts

`research/sealed/queries/arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT.txt`:

```
nonoverlapping (z,8 * 32) (t,8 * 24) /\
ALLPAIRS nonoverlapping
 [(z,8 * 32); (t,8 * 24)]
 [(word pc,2164); (x,8 * 16)]
```

`research/sealed/queries/x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT.txt`:

```
ALL (nonoverlapping (z,8 * 32))
    [(word pc,0x1430); (x,8 * 16); (y,8 * 16)]
```

**The x86 `kmul` query does not use `ALLPAIRS`.** It uses the `ALL (nonoverlapping
...) [ ... ]` list form, which `parse_nonoverlapping_list_at` already handled (and
which is exercised by the XCII.274 probe). So only the ARM `ksqr` query needs the new
branch. The task's "inspect the file for its exact ALLPAIRS lists" resolves to: there
are none in the x86 file. This is recorded here rather than guessed at.

## 2. Parser rule (`src/tools/emit.rs`)

`parse_nonoverlapping` now tries, after the existing `(word pc,...)` form, a new
`parse_nonoverlapping_allpairs_at`. That function returns `None` unless the first
non-whitespace token after `nonoverlapping` is `[`, so every existing form is tried in
the same order and parses exactly as before.

Grammar accepted:

```
ALLPAIRS nonoverlapping
  '[' ws* span (ws* ';' ws* span)* ws* ']'
  '[' ws* span (ws* ';' ws* span)* ws* ']'

span := '(' ws* 'word' ws+ pc_reg ',' ws* code ws* ')'
      | '(' ws* ptr ',' ws* L '*' ws* extent ws* ')'

code   := '0x' HEX | 'LENGTH' ws+ ident | DECIMAL
extent := DECIMAL | 'val' ws+ ident | ident
```

- `result_ptr` / `limb_factor` / `digits` come from the **first data span in reading
  order** (the first span that is not `word pc`). For the ARM query that is
  `(z,8 * 32)` → `z`, `8`, `32`.
- `code_bytes` comes from the **first `word pc` span**. It accepts `0x` hex, the
  symbolic `LENGTH <symbol>` form (recorded as `0`, as the existing parsers do), and a
  plain decimal count. The decimal case is required because the ARM premise writes
  `(word pc,2164)`, not `0x874`.
- Whitespace and newlines between tokens are accepted; members are `;`-separated.
- The parser does not depend on which list holds which span: it takes the first data
  span and the first code span in reading order.

New helpers: `AllPairsSpan`, `parse_nonoverlapping_allpairs_at`, `parse_allpairs_list`,
`parse_allpairs_span`, `parse_allpairs_code_bytes`. No existing parser branch, coverage
table, kernel file, or sealed artefact was touched.

## 3. Tests

Added `the_allpairs_nonoverlapping_form_is_admitted` to the `mul_slice_grammar_tests`
module. It embeds the two sealed query files with `include_str!` (compile-time, exact
bytes) and asserts:

- `parse_nonoverlapping(ksqr)` → `result_ptr = "z"`, `limb_factor = 8`, `digits = 32`,
  `code_bytes = 2164`.
- `parse_nonoverlapping(kmul)` → `result_ptr = "z"`, `limb_factor = 8`, `digits = 32`,
  `code_bytes = 0x1430`.
- `parse_spec(ksqr)` → `NatSquare { operand: "a" }`, `digits = 32`, inputs `["x"]`.
- `parse_spec(kmul)` → `NatProduct { left: "a", right: "b" }`, `digits = 32`, inputs
  `["x", "y"]`.

Verbatim:

```
$ tools/cap.sh 12G -- cargo test --offline --lib the_allpairs_nonoverlapping_form_is_admitted
running 1 test
test tools::emit::mul_slice_grammar_tests::the_allpairs_nonoverlapping_form_is_admitted ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 464 filtered out; finished in 0.00s
cap.sh: group=2485032 rc=0 sampled_group_peak_rss_kb=2001668 max_process_vmhwm_kb=2038960
```

## 4. Object-driven re-probe (no `--task`)

Memory before the runs: `free -g` reported `available 75` GiB. Every command ran under
`tools/cap.sh 12G`, one process at a time.

Command template:

```
target/debug/emit[_x86] --object <o> \
  --query research/sealed/queries/<task>.txt \
  --theorem <THEOREM> --op <op> --mode answer --out /tmp/<x>.tactic
```

| target | when | rc | wrote | last line |
|---|---|---:|---|---|
| `arm.bignum_ksqr_16_32` | before | 1 | no | `cannot find nonoverlapping shape in query` |
| `arm.bignum_ksqr_16_32` | after | 1 | no | `REFUSED: the emitted tactic contains an unknown-operation placeholder (unknown operation)` |
| `x86.bignum_kmul_16_32` | before | 1 | no | `REFUSED: the emitted tactic contains an unknown-operation placeholder (unknown operation)` |
| `x86.bignum_kmul_16_32` | after | 1 | no | `REFUSED: the emitted tactic contains an unknown-operation placeholder (unknown operation)` |

Verbatim after-change runs:

```
$ tools/cap.sh 12G -- target/debug/emit \
    --object .bench/s2n-bignum/arm/fastmul/bignum_ksqr_16_32.o \
    --query research/sealed/queries/arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT.txt \
    --theorem BIGNUM_KSQR_16_32_CORRECT --op ksqr --mode answer --out /tmp/xcii276_ksqr.tactic
REFUSED: the emitted tactic contains an unknown-operation placeholder (unknown operation)
cap.sh: group=2485944 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
rc=1; /tmp/xcii276_ksqr.tactic does not exist

$ tools/cap.sh 12G -- target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/fastmul/bignum_kmul_16_32.o \
    --query research/sealed/queries/x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT.txt \
    --theorem BIGNUM_KMUL_16_32_CORRECT --op kmul --mode answer --out /tmp/xcii276_kmul.tactic
REFUSED: the emitted tactic contains an unknown-operation placeholder (unknown operation)
cap.sh: group=2485971 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
rc=1; /tmp/xcii276_kmul.tactic does not exist
```

Reading:

- The ARM probe no longer fails in the nonoverlapping parser. It now parses the
  specification and falls through to the reference close, which the XCII.275 fail-closed
  guard rejects as `kmul: unknown operation`. **This is a refusal, not a proof.**
- The x86 probe is unchanged: it already passed the list parser before this change and
  already refused at the same guard. The unknown-operation refusal remains a refusal.
- Neither probe wrote an output file. No tactic was run through HOL.

## 5. Byte-identity anchors

Verbatim (`TEKMERION_STRICT_ZT=1` for `madd`):

```
$ tools/cap.sh 12G -- target/debug/emit \
    --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/xcii276_add.tactic
wrote /tmp/xcii276_add.tactic mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376129
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/xcii276_add.tactic
376129

$ TEKMERION_STRICT_ZT=1 tools/cap.sh 12G -- target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/xcii276_madd.tactic
wrote /tmp/xcii276_madd.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/xcii276_madd.tactic
470313
```

Required ARM `add` `fec6d538…` (376129 B) and ARM `madd` `9b72b5a0…` (470313 B):
**both match.**

## 6. Full suite, clippy, diff

```
$ tools/cap.sh 12G -- cargo test --offline
cap_rc=0; 181 test-result lines; passed=1671 failed=0; no "FAILED" mention

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets
Finished `dev` profile ... ; warnings=0 errors=0; cap rc=0

$ git --no-pager diff --stat
 src/tools/emit.rs | 186 ++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 186 insertions(+)
```

The first edit-tool write reformatted the whole file (the known pitfall:
`git diff --stat` showed 1265 insertions / 783 deletions across 234 hunks). The file was
restored with `git checkout -- src/tools/emit.rs` and the three intended blocks
(one branch, five helpers, one test) were spliced in as bytes. The final diff is purely
additive in three hunks and changes no existing line.

## 7. Scope

- This only **admits the `ALLPAIRS` shape**. It does not register a route for `ksqr`
  or any other op, and it does not change `op_of`. Whether a route closes for
  `bignum_ksqr_16_32` is separate and remains open.
- No coverage, kernel, benchmark, or sealed artefact was modified. No proof is claimed
  and no target was run through HOL.
- The trusted base changed (`src/tools/emit.rs`), so a re-freeze is still required
  before any pilot run. Nothing was committed or pushed.
