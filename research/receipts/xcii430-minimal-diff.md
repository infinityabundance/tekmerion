# XCII.430 — the `03d6fca` logic as a minimal diff (T11.72.9)

**Status. Done.** `src/tools/emit.rs` is reconstructed as `aca7b89`'s file plus
exactly the six semantic edits of `03d6fca`. The reviewer-facing diff against
`aca7b89` is **69 insertions / 6 deletions** instead of the commit's **1,170 /
806**. The tree is semantically identical to the previous `HEAD` (`62dad74`):
the significant-token stream (every identifier, numeric literal, string and
char literal, in order) is `60,695 = 60,695` with **zero** differing opcodes, the
emitted ARM and x86 answers are byte-identical to the previous build, and the
sealed x86 run still leaves the same five residuals.

## 1. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          33          33           0          59          91
Swap:            125           1         124
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  107G  92% /mnt/1tb_kingston
```

Cargo and the emitter ran under `tools/cap.sh 8G`; the kernel library and the
sealed unit under `tools/cap.sh 12G`, one HOL process at a time. No cap fired.
Available memory (91 GB) stayed above `3 × 12G`.

## 2. The reconstruction

Base: `git show aca7b89:src/tools/emit.rs`. The `03d6fca` diff is mostly a
text-editor reflow (re-indentation, re-wrapping, rustfmt trailing commas and
single-expression block braces). A line-based `git diff -w` cannot collapse a
re-wrap (§4b), so the semantic edits were isolated with a whitespace-insensitive
**token** comparison: tokenize each file into identifiers, numbers, string/char
literals and single punctuation characters, dropping whitespace and comments,
then diff the token streams. Applied to the base verbatim, preserving the base's
formatting everywhere the logic does not touch:

1. **Module reorder** — `#[path = "mod_loop_templates.rs"] mod mod_loop_templates;`
   before `#[path = "shape.rs"] pub mod shape;` (the `git diff -w` view of
   `03d6fca`; `reorder_modules`, semantically inert).
2. **`pass_transport` / `pass_prelude`** — the `arith_derive::derive_pass_transport`
   match and the `arith_derive::pass_conservation_prelude()` binding, inserted
   after the first `let x86 = arch == "x86";`.
3. **`body_accumulator` wrapper** — `TRY (MATCH_MP_TAC NESTED_PASS_STEP)` around
   the accumulator when `x86 && pass_transport.is_some()`.
4. **`body_conjuncts` arms** — the x86 arm order `[modulo; word_sub; bound; c4;
   accumulator]` (each `TRY`-guarded) beside the unchanged ARM arm.
5. **`carrier` wrapper** — `TRY (MATCH_MP_TAC NESTED_PASS_TRANSPORT)` before the
   ARM-shaped carrier, before `let exit_arith`.
6. **`{pass_prelude}`** — prepended to the emitted prelude string
   `"({pass_prelude}{keep_helper}{premises}\`.

The diff of the result against `aca7b89` is exactly these edits (see §3); no other
line changed.

## 3. Diff size, before and after

Before (`03d6fca`'s change, `aca7b89..HEAD`):

```
$ git --no-pager diff --shortstat aca7b89 HEAD -- src/tools/emit.rs
 1 file changed, 1170 insertions(+), 806 deletions(-)
```

After (reconstructed working tree vs `aca7b89`):

```
$ git --no-pager diff --shortstat aca7b89 -- src/tools/emit.rs
 1 file changed, 69 insertions(+), 6 deletions(-)
```

The reviewer diff is now proportional to the logic: five semantic blocks plus the
one-line prelude-string change. The 6 deletions are the replaced
`body_conjuncts` `format!` block and the reordered module pair.

## 4. Equivalence with the previous `HEAD`

### 4a. Token-level (the whitespace-insensitive check)

```
$ git show HEAD:src/tools/emit.rs > /tmp/head_emit.rs
$ python3 - <<'PY'
import re, difflib
def toks(p):
    s=open(p,encoding='utf-8').read()
    pat=re.compile(r'''(?P<w>\s+)|(?P<lc>//[^\n]*)|(?P<bc>/\*.*?\*/)|(?P<rs>r\#*"[^"]*"\#*)|(?P<s>"(?:\\.|[^"\\])*")|(?P<c>'(?:\\.|[^'\\])')|(?P<i>[A-Za-z_][A-Za-z0-9_]*)|(?P<n>[0-9][A-Za-z0-9_.]*)|(?P<p>.)''',re.VERBOSE|re.DOTALL)
    return [m.group() for m in pat.finditer(s) if m.lastgroup not in ('w','lc','bc')]
sig=re.compile(r'^([A-Za-z_][A-Za-z0-9_]*|[0-9][A-Za-z0-9_.]*|".*"|r\#*".*"\#*|\'(\\.|[^\'\\])\')$',re.DOTALL)
a=[t for t in toks('src/tools/emit.rs') if sig.match(t)]
b=[t for t in toks('/tmp/head_emit.rs') if sig.match(t)]
sm=difflib.SequenceMatcher(None,a,b,autojunk=False)
ops=[o for o in sm.get_opcodes() if o[0]!='equal']
print("working significant tokens:",len(a))
print("HEAD    significant tokens:",len(b))
print("differing opcodes:",len(ops))
PY
working significant tokens: 60695
HEAD    significant tokens: 60695
differing opcodes: 0
```

Every identifier, number and literal — including the generated HOL tactic strings
that carry the changed `{pass_prelude}`/arm order — is identical and in the same
order. The surviving full-token differences are only rustfmt normalizations and
are semantically inert: added trailing commas, `continue` → `continue;`, and
removal of redundant single-expression block braces (`|| { e }` → `|| e`,
`Pat => { e }` → `Pat => e`).

### 4b. Why `git diff -w` is not literally empty

`git diff -w`/`--ignore-all-space` compares **line pairs**; it ignores whitespace
*within* a line only. A re-wrapped statement is a different set of lines, so `-w`
reports it:

```
$ printf 'let x = foo(a,\n    b);\nlet y = 1;\n' > A.rs
$ printf 'let x = foo(a, b);\nlet y = 1;\n'      > B.rs
$ git diff --no-index -w A.rs B.rs
-let x = foo(a,
-    b);
+let x = foo(a, b);
```

The reflow changed line breaks, so any reconstruction that restores the base
formatting necessarily differs from `HEAD` in line structure and cannot make
`git diff -w HEAD` empty. The honest measure of "same logic" is therefore the
token check in §4a, not line alignment:

```
$ git --no-pager diff -w --shortstat HEAD -- src/tools/emit.rs
 1 file changed, 629 insertions(+), 930 deletions(-)   # the reflow, in reverse
$ git --no-pager diff --shortstat HEAD -- src/tools/emit.rs
 1 file changed, 800 insertions(+), 1101 deletions(-)  # reflow + rustfmt tokens
```

Those 629/930 lines are the reflow and nothing else; §4a and §4c show the code is
unchanged.

### 4c. Behavioural equivalence (the changed path is exercised)

The reconstructed binaries were rebuilt and their emitted answers compared with
the answers produced by the previous `HEAD` build (`xcii429`):

```
$ ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii430/arm.answer
wrote ... bytes=123568
$ sha256sum .bench/xcii430/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f

$ ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii430/x86.final.answer
ROUTE_REASON reason=pass-transport accumulator=["R13", "R14", "R15"] store_value=R13 shift_words=["R14", "R15"] product=["RAX", "RDX"] counter=RBX
wrote ... bytes=127312
$ sha256sum .bench/xcii430/x86.final.answer
32e074de7c5b668da54691ec4b21baebf0035b3f0de3d891a0507bb467831f88
```

Both match the pre-reconstruction answers byte-for-byte (ARM `123568 B`,
`3bee1769…`; x86 `127312 B`, `32e074de…`, same pass-transport route line). The
x86 answer is produced by exactly the changed code (the pass-transport route, the
guarded body arms and the carrier), so its byte-identity is a behavioural proof,
not a formatting accident.

## 5. Evidence set

Library tests:

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 851 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1234665 rc=0 sampled_group_peak_rss_kb=2986272 max_process_vmhwm_kb=3067948
```

Derivation tests:

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_derive
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1236374 rc=0 sampled_group_peak_rss_kb=6960056 max_process_vmhwm_kb=3613904
```

Kernel library:

```
$ tools/cap.sh --timeout 1500 12G -- tools/check_kernel_library.sh
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
cap.sh: group=1239550 rc=0 sampled_group_peak_rss_kb=44116 max_process_vmhwm_kb=6208
```

Sealed x86 unit (same inputs as `xcii429`; answer `32e074de…`):

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer .bench/xcii430/x86.final.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir .../.bench/xcii430/sealed
...
NESTED_PASS_TRANSPORT hyps=0 mask=[1,2,3]
NESTED_PASS_STEP hyps=0 mask=[1,2,3]
...
===RESIDUAL===
5 subgoals (5 total)
...
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1245101 rc=0 sampled_group_peak_rss_kb=482768 max_process_vmhwm_kb=482768
cap.sh: group=1244740 rc=5 sampled_group_peak_rss_kb=39760 max_process_vmhwm_kb=6196
```

The residual count is **5**, unchanged: the same two lemmas are proved, the same
`MissingVerdict` refusal holds, and no verdict lands.

## 6. What is claimed

* **Claimed:** `src/tools/emit.rs` is `aca7b89`'s formatting plus only the six
  semantic edits of `03d6fca`; the reviewer diff is 69 insertions / 6 deletions
  rather than 1,970; the significant-token stream is identical to the previous
  `HEAD` (`60,695`, zero differing opcodes); the ARM and x86 answers are
  byte-identical; 851 library tests, 33 derivation tests and the kernel-library
  check pass; the sealed x86 residual count is 5.
* **Not claimed:** that `git diff -w HEAD` is empty. It cannot be, because the
  reflow changed line breaks and `-w` does not cross line boundaries (§4b); the
  whitespace-insensitive equality is the token check in §4a, corroborated by the
  byte-identical emitted answers in §4c.
