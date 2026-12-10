# XCII.449 — does the x86 `madd` closing transfer to a non-sealed multiply-accumulate sibling?

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` and `main` both at `7cf89eae54d9837a268431a425cdc682b136340b`
  (observed branch `main`; no branch created or switched).
- **Task:** T11.77.2. Determine whether the x86 `Madd` closing
  (`arith_derive::pass_close::PASS_CLOSE_TACTIC`, XCII.438) generalises to a **non-sealed**
  multiply-accumulate sibling **without new hand-written text**.
- **Status:** **does not generalise from this probe.** No tested sibling reaches the
  `PASS_CLOSE_TACTIC` splice. The one sibling that decodes `form=madd` (`x86.bignum_cmadd`)
  is refused earlier, at the composed-mechanism / versioned-lift stage. `x86.bignum_muladd10`
  is closed by a different route (`form=muladd_const`) and does not exercise the `Madd`
  closing. The generality of `pass_close.rs` therefore **remains untested**.
- **Constraints honoured:** no target `proofs/<base>.ml` read; no `.bench/ml_files/**` proof
  file read; no blind-holdout (`math/big` `mulAddVWW`) access; no `src/**`, kernel,
  `TODO.md`, `CLAIMS.md`, or `pass_close.rs` edit. No new hand-written proof text was
  authored. Working tree clean after the runs.

---

## 1. Candidate siblings and admissible statement sources

An admissible statement source is a query/frozen-statement file **or benchmark statement
metadata**, never the target's own proof file. The relevant metadata is
`.bench/problems.json`: each task is an object with a `"query"` field holding the exact
Hoare-triple statement. (`toplevel-thms/**.json` is **not** admissible as a statement: it
contains only theorem/line locations — keys `theorem_name`, `filename`, `goal_linenum_*`,
`proof_linenum_*` — and no statement text; verified by
`grep -c -E 'ensures|QUERY|C_ARGUMENTS' .bench/toplevel-thms/x86/bignum_madd_n25519.json` = `0`.)

| candidate | theorem | admissible statement source | dedicated `.query`? | sealed? |
| --- | --- | --- | --- | --- |
| `x86.bignum_madd_n25519` | `BIGNUM_MADD_N25519_CORRECT` | `.bench/problems.json` `["x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT"]["query"]` | no | **no** — absent from `research/sealed/targets.json` `targets` (12) and `exclusions` |
| `x86.bignum_madd_n25519_alt` | `BIGNUM_MADD_N25519_ALT_CORRECT` | `.bench/problems.json` `["x86.bignum_madd_n25519_alt.BIGNUM_MADD_N25519_ALT_CORRECT"]["query"]` | no | **no** — absent from `targets`/`exclusions` |
| `x86.bignum_muladd10` | `BIGNUM_MULADD10_CORRECT` | `.bench/xcii339/muladd10.query` (also `.bench/problems.json`; also `research/axis-a/observations/x86__bignum_muladd10__BIGNUM_MULADD10_CORRECT/statement.txt`) | **yes** | **no** — x86 `muladd10` not in `targets`; only the **arm** `muladd10` is sealed |
| `x86.bignum_cmadd` | `BIGNUM_CMADD_CORRECT` | `.bench/problems.json` `["x86.bignum_cmadd.BIGNUM_CMADD_CORRECT"]["query"]` | no | **no** — in `targets.json` `exclusions` only (`excluded_reason: arch_quota_full`) |

All four candidates therefore have an **admissible** statement source; none required the
forbidden proof file. I did **not** read any `proofs/<base>.ml` or `.bench/ml_files/**`.

Verbatim selector check (`research/sealed/targets.json` `targets` = 12 entries; the only
`cmadd`/`madd_n25519` mentions are the `arch_quota_full` exclusions):

```
$ grep -o -E '"[^"]*(madd_n25519|cmadd)[^"]*"' research/sealed/targets.json | sort -u
"arm.bignum_cmadd.BIGNUM_CMADD_CORRECT"
"cmadd"
"x86.bignum_cmadd.BIGNUM_CMADD_CORRECT"
```

### Why the object-driven form, not `--task`

The `--task` form resolves each task's object through `object_for_declared`, which reads the
problem's `inlined_locations` — for these tasks that is
`ml_files/x86/bignum_madd_n25519.ml` / `..._alt.ml` / `..._cmadd.ml`. Those are the forbidden
`.bench/ml_files/**` proof files, so the `--task` form was **not** used. Instead the query was
copied **verbatim** (mechanical, no editing) from the admissible `problems.json` `"query"`
field into `.bench/xcii449/<name>.query` and the emitter was run object-driven with the real
`.o` and `--theorem`/`--op` identifiers, exactly the `--object/--query/--theorem/--op` form of
`research/receipts/xcii321-muladd-route.md`.

Extraction was validated against the known-good file: the `problems.json` muladd10 `"query"`
(with the surrounding backticks stripped) equals `.bench/xcii339/muladd10.query` modulo the
trailing newline.

```
$ python3 - (extract to .bench/xcii449/*.query; strip backticks, add newline)
madd_n25519 x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT bytes 744 sha256 a6ae9351683530e54aacef094f9babb1221a84d6790a6228e763407c7c0793b5
madd_n25519_alt x86.bignum_madd_n25519_alt.BIGNUM_MADD_N25519_ALT_CORRECT bytes 748 sha256 65d2176db28f9b4ddac3c792c58656cf766f74017c0e4a35949ad386bf0875c9
muladd10 x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT bytes 714 sha256 91cd9f5d31248259da7362b70a2ef8491fb3d70252eaa6216f0f03657ae6be74
cmadd x86.bignum_cmadd.BIGNUM_CMADD_CORRECT bytes 890 sha256 080b3d2ebe19d1dae836d92e506ebead50be7f4b01a49271852a90907aafde25
```

Object digests actually disassembled:

```
$ sha256sum <objects>
3aabf52e2aaf304d9da54e8ad6553f91c91cc726669287381d51a038d28c6dd5  .bench/s2n-bignum/x86/curve25519/bignum_madd_n25519.o
fdc595c34171247b512c4e113a049665f2bac9b1fb2db522d099d752ad8be3b2  .bench/s2n-bignum/x86/curve25519/bignum_madd_n25519_alt.o
df6094493414a2d1326d48a9fbd98054c72a3a987f83191dacadf6c4b419b117  .bench/s2n-bignum/x86/generic/bignum_muladd10.o
88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1  .bench/s2n-bignum/x86/generic/bignum_cmadd.o
```

(`df609449…` matches the muladd10 object binding recorded in
`research/receipts/xcii321-muladd-route.md`.)

---

## 2. Emitter runs (verbatim)

Environment before the runs — `free -g` available `68` (cap `8G`; `68 ≥ 3×8`), disk free on
the project volume `101G` (`> 3G`). Emitter binary under test:
`sha256 62cb1cf57ce7ba7f41b165545e988c135507aca2c2711e87f0d9dd74590327a4`, `108503176` bytes.
Every run went through `tools/cap.sh 8G`; each was a single process, well under the cap
(`sampled_group_peak_rss_kb=0`, `max_process_vmhwm_kb=0` — sub-sample emitter runs).

### 2.1 `x86.bignum_madd_n25519` (preferred sibling) — REFUSED

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/curve25519/bignum_madd_n25519.o \
    --query .bench/xcii449/madd_n25519.query \
    --theorem BIGNUM_MADD_N25519_CORRECT --op madd \
    --mode answer --out .bench/xcii449/madd_n25519.answer
# STDOUT: (empty)
# STDERR:
unrecognised postcondition equality shape
cap.sh: group=2160524 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
# rc=1
```

The statement postcondition is modular
(`bignum_from_memory (z,4) s = (m * n + r) MOD n_25519`); the emitter's postcondition parser
does not recognise that equality shape. It never decodes a `VarArith`, never reaches the
`Madd` closing, and writes no answer.

### 2.2 `x86.bignum_madd_n25519_alt` — REFUSED

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/curve25519/bignum_madd_n25519_alt.o \
    --query .bench/xcii449/madd_n25519_alt.query \
    --theorem BIGNUM_MADD_N25519_ALT_CORRECT --op madd \
    --mode answer --out .bench/xcii449/madd_n25519_alt.answer
# STDOUT: (empty)
# STDERR:
unrecognised postcondition equality shape
cap.sh: group=2160546 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
# rc=1
```

Same shape refusal.

### 2.3 `x86.bignum_cmadd` — decodes `form=madd`, REFUSED at close

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --query .bench/xcii449/cmadd.query \
    --theorem BIGNUM_CMADD_CORRECT --op cmadd \
    --mode answer --out .bench/xcii449/cmadd.answer
# STDOUT:
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=down counter=RCX head=0x2d test=0x4e ret=0x7f
ROUTE_REASON reason=principal-loop principal=0 head=0x2d tail=0x4e test=0x4e counter=RCX direction=down carry=RDX:sub(["R11", "RBX", "RDX"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x2d tail=0x4e test=0x4e counter=RCX dir=down loads=2 base=Some(1)
ROUTE_REASON reason=phase-detail idx=1 head=0x6b tail=0x75 test=0x75 counter=RDI dir=down loads=0 base=Some(1)
ROUTE_REASON reason=multitail-exits form=madd stated=0x7e decoded=0x7f
ROUTE_REASON reason=x86-exit-epilogue exit=0x7e ret=0x7f len=0x1 steps=2
# STDERR:
REFUSED at close: "BIGNUM_CMADD_CORRECT" parses as variable-length madd (phases=2 direction=down counter=RCX head=0x2d test=0x4e ret=0x7f); the typed product channel is established (T11.21.6), but the composed mechanism still cannot express the whole routine: the versioned lift refused the body: the decoded body contains 2 add/sub-with-carry steps with conflicting forms; no inner phase is decoded. The missing composed facts are the inner-loop recurrence summed over its own bound (T11.21.7) and the register-carried accumulator words as channels across the two loops; the 64x64->128 product is no longer the blocker. Target rows stay superseded (T11.7.1, T11.20.6).
cap.sh: group=2160567 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
# rc=1
```

`cmadd` is the **only** candidate that decodes the true variable-arith form `form=madd`
(`VarArith::Madd`, `phases=2`). It is refused **before** the closing: the versioned lift
cannot express the two-loop body and no inner phase is decoded. The `Madd` pass-carries
closing is never applied; no answer is written.

### 2.4 `x86.bignum_muladd10` — DIFFERENT ROUTE (`form=muladd_const`)

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o \
    --query .bench/xcii449/muladd10.query \
    --theorem BIGNUM_MULADD10_CORRECT --op muladd10 \
    --mode answer --out .bench/xcii449/muladd10.answer
# STDOUT:
ROUTE_REASON reason=variable-arith form=muladd_const phases=1 direction=up counter=R8 head=0x11 test=0x29 ret=0x31
ROUTE_REASON reason=principal-loop principal=0 head=0x11 tail=0x2c test=0x29 counter=R8 direction=up carry=RDX:adc(["RCX", "RDX"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x11 tail=0x2c test=0x29 counter=R8 dir=up loads=1 base=None
ROUTE_REASON reason=multitail-exits form=muladd_const stated=0x31 decoded=0x31
ROUTE_REASON reason=muladd_const-partial counter=R8 base=RSI stride=8 multiplier=10 mult_reg=R9 carry=RCX addend=RDX result_reg=RAX exit=0x31 head=0x11 test=0x29 invariant=\i s. read RDI s = word k /\ read RSI s = z /\ read R9 s = word 10 /\ read R8 s = word i /\ 2 EXP (64 * i) * val(read RCX s) + bignum_from_memory(z,i) s = 10 * lowdigits n i + d /\ bignum_from_memory(word_add z (word (8 * i)),k - i) s = highdigits n i
PARTIAL_CLOSED form=muladd_const markers=[forward-step: ghosted prefix/tail memory frames + per-limb digit/carry congruence] reason=the ghosted prefix and tail byte reads are carried through the store as orthogonal components, so the forward step closes and the emitted partial tactic has no residual; zero-trip, entry, backward, forward and exit are rendered
ANSWER_CLOSED form=muladd_const counter=R8 base=RSI stride=8 multiplier=10 mult_reg=R9 carry=RCX addend=RDX result_reg=RAX writes=1
wrote .bench/xcii449/muladd10.answer mode=answer task=BIGNUM_MULADD10_CORRECT entry=0 last=15 neg=false accumulate=[] bytes=5760
# STDERR:
cap.sh: group=2160643 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
# rc=0
```

---

## 3. Answers produced

| candidate | emitted? | decoded `VarArith` form | `PASS_CLOSE_TACTIC` in answer? | answer bytes | answer sha256 |
| --- | --- | --- | --- | ---: | --- |
| `x86.bignum_madd_n25519` | no (rc=1) | none (parser refused the postcondition) | — (no answer) | — | — |
| `x86.bignum_madd_n25519_alt` | no (rc=1) | none (parser refused the postcondition) | — (no answer) | — | — |
| `x86.bignum_cmadd` | no (rc=1) | `Madd` (`form=madd`, phases=2) | — (no answer) | — | — |
| `x86.bignum_muladd10` | **yes** (rc=0) | `MulAddConst` (`form=muladd_const`) | **no** (`grep -c -E 'PASS_CLOSE\|MADD_PASS_CARRIES\|TOTAL_TAC_FAILED\|CS6_FAILED'` = `0`) | **5760** | `9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8` |

The muladd10 answer is **byte-identical** to the artifact admitted in XCII.321
(`5760` bytes, `9c605873…`), i.e. the emitter is unchanged and reproduces its sealed-by-receipt
output. It is a `MulAddConst` proof, not a `Madd` proof.

Only `.bench/xcii449/muladd10.answer` exists; the refused runs wrote no `.answer` file
(confirmed by `ls -la .bench/xcii449/`).

### Evaluator / kernel

**Not run.** There is no new sibling answer to evaluate: the three `Madd`/modular siblings
were refused at emit time, and the sole emitted answer (`muladd10`) is byte-identical to the
XCII.321 artifact already judged `OK` by the official judge and dependency-closed replayed
(`research/receipts/xcii321-muladd-route.md` §3–§4:
`x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT,OK`, replay `PASS [1,2,3]`, `nhyps=0`). Burning
an evaluator run on an identical artifact would add nothing; `0` of the `2` allowed
sealed/evaluator runs were spent.

---

## 4. New hand-written text

**None.** No tactic, lemma, or template was authored. The only text created before emitting is
the verbatim copy of each benchmark statement from `.bench/problems.json` into
`.bench/xcii449/*.query`; `--theorem`/`--op` supply identifiers, not proof text. No
`src/**` file (including `pass_close.rs`) was edited.

A template **would be needed** to close `cmadd` (the missing two-loop composed facts named in
the §2.3 refusal), but none was authored here — authoring one is a production edit, which this
task forbids — so **no template size can be recorded**.

---

## 5. Conclusion (honest)

- **Overall outcome: `refused` (named reason) — the closing does not generalise from this
  probe.** The per-sibling labels are:
  - `x86.bignum_madd_n25519` → **`refused`** — `unrecognised postcondition equality shape`
    (modular statement, not a recognised arith equality).
  - `x86.bignum_madd_n25519_alt` → **`refused`** — same named reason.
  - `x86.bignum_cmadd` → **`refused`** — decodes `form=madd` (`VarArith::Madd`) but the
    versioned lift refuses the two-loop body ("no inner phase is decoded"); the closing is
    never reached. Closing it needs new composed-mechanism/lift work, **not** the existing
    `PASS_CLOSE_TACTIC`.
  - `x86.bignum_muladd10` → **`different-route`** — closed by `form=muladd_const`
    (`ANSWER_CLOSED`), which does **not** exercise the `Madd` closing.
- **`x86.bignum_muladd10` is closed by a different route and does not test the `Madd`
  closing.** It must not be presented as evidence that `pass_close.rs` generalises.
- **The generality of `pass_close.rs` remains untested.** No tested non-sealed sibling reaches
  the `PASS_CLOSE_TACTIC` splice, so the claim "the closing is routine-independent" is neither
  confirmed nor refuted by this probe — it is simply not exercised.

### Recommended next admissible sibling source (blocker)

The blocker is not statement admissibility: all four statements are available from
`problems.json`. The blocker is that the only plain (non-modular) multiply-accumulate sibling,
`cmadd`, is refused by the composed-mechanism/lift *before* the closing. To test the closing's
generality honestly, the next step is one of:

1. **Construct a synthetic non-modular `Madd` sibling from the generic `bignum_madd` shape**
   (e.g. a recompiled small-limb variant, or the `bignum_madd` target itself with a generated
   query) so a `Madd` answer is actually emitted and the splice is exercised; or
2. **Extend the composed mechanism to `cmadd`** (the inner-loop recurrence summed over its own
   bound, T11.21.7, and the register-carried accumulator channels) — this is new template work
   whose size must be recorded when it is authored.

Neither step was performed here; both are production decisions for the orchestrator. Note also
that `x86.bignum_madd.BIGNUM_MADD_CORRECT` (the closing's own target, captured in
`.bench/xcii339/x86madd-answer/`) is the **base**, not a sibling, and is out of scope for this
transfer test.

---

## 6. Acceptance

- **Named sibling outcome:** `refused` (named reason) for the true `Madd` sibling
  `x86.bignum_cmadd`; `refused` (`unrecognised postcondition equality shape`) for
  `madd_n25519`/`madd_n25519_alt`; `different-route` for `muladd10`.
- **No forbidden read:** no `proofs/<base>.ml`, no `.bench/ml_files/**` (the `--task` form was
  deliberately avoided because it reads `ml_files`); no `math/big` `mulAddVWW`.
- **No production edit:** `src/**`, kernel, `TODO.md`, `CLAIMS.md`, `pass_close.rs` untouched;
  `git --no-optional-locks status --short` is empty.
- **Receipt:** this file, with the commands and their verbatim stdout/stderr.
