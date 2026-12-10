# XCII.464 register-mutation receipt (T11.77.20 / P0.1, emission-only)

Date: 2026-12-10. Branch: `staging` (HEAD `07a84e9`).
Scope: **emission-level only**. No HOL process was run; no kernel verdict is
claimed for any variant. The close (`pass_close.rs`) was not edited.

## Environment

```
=== free -g ===
               total        used        free      shared  buff/cache   available
Mem:             125         122           1           0           3           3
Swap:            125         102          22
```

(The same host showed `available 2` GB on an earlier check during the sweep.
Either way the 11G/12G proof rule is not met, so no proof build was attempted.
The emitter uses ~140 MB RSS and `tools/cap.sh` is not required for it.)

## Provenance (sha256)

```
731e447230bccb2bdcb5c914cd89917d7245a99858d7c09cb9950c657c345a4e  .bench/s2n-bignum/x86/generic/bignum_madd.S
2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18  .bench/xcii339/x86madd/query.txt
2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80  .bench/s2n-bignum/x86/generic/bignum_madd.o   (1456 B)
```

## Generator command

```
python3 research/experiments/xcii464/generate_variants.py
```

The generator refuses (exit 2) if any input or tool is absent and never fetches
anything. It rewrites only the eight role `#define` lines (asserted), assembles
with `gcc -E -I.bench/s2n-bignum/include <v>.S | as -o <v>.o -`, copies each
object to a new `.bench/s2n-bignum/x86/generic/bignum_madd_xcii464_NNN.o`, and
runs the unmodified `./target/debug/emit_x86` (same query/theorem/op/mode).

## Verbatim generator stdout

```
variant 000: rc=1 exit-offset-mismatch c=r12 h=rbx l=rbp x=r14 y=r11 i=r10 k=r13 m=r15
variant 001: rc=1 exit-offset-mismatch c=r12 h=r11 l=r15 x=r13 y=rbp i=r10 k=rbx m=r14
variant 002: rc=0 emitted c=rbp h=r14 l=r11 x=r15 y=r13 i=r12 k=r10 m=rbx
variant 003: rc=1 exit-offset-mismatch c=rbp h=r14 l=r10 x=r15 y=r12 i=r13 k=r11 m=rbx
variant 004: rc=0 emitted c=r11 h=rbp l=rbx x=r13 y=r15 i=r14 k=r12 m=r10
variant 005: rc=1 exit-offset-mismatch c=r11 h=r14 l=rbp x=r15 y=r12 i=r13 k=rbx m=r10
variant 006: rc=0 emitted c=r14 h=r11 l=rbx x=r12 y=r10 i=r13 k=r15 m=rbp
variant 007: rc=1 exit-offset-mismatch c=r10 h=r13 l=rbp x=r15 y=r12 i=r14 k=r11 m=rbx
variant 008: rc=0 emitted c=r10 h=rbx l=r11 x=rbp y=r15 i=r12 k=r14 m=r13
variant 009: rc=0 emitted c=rbp h=r12 l=r14 x=r13 y=rbx i=r10 k=r15 m=r11
variant 010: rc=1 exit-offset-mismatch c=r10 h=rbp l=rbx x=r14 y=r12 i=r11 k=r15 m=r13
variant 011: rc=1 exit-offset-mismatch c=r12 h=r14 l=rbp x=rbx y=r10 i=r15 k=r11 m=r13
variant 012: rc=1 exit-offset-mismatch c=r14 h=r11 l=r15 x=rbp y=r13 i=r10 k=r12 m=rbx
variant 013: rc=1 exit-offset-mismatch c=rbp h=r10 l=r11 x=r14 y=r12 i=r13 k=r15 m=rbx
variant 014: rc=1 exit-offset-mismatch c=rbx h=rbp l=r11 x=r14 y=r10 i=r12 k=r13 m=r15
variant 015: rc=0 emitted c=r10 h=rbp l=r12 x=r13 y=r14 i=r15 k=r11 m=rbx
variant 016: rc=1 exit-offset-mismatch c=r11 h=r14 l=r15 x=rbp y=r13 i=rbx k=r10 m=r12
variant 017: rc=0 emitted c=r14 h=r10 l=rbp x=rbx y=r13 i=r15 k=r11 m=r12
variant 018: rc=1 exit-offset-mismatch c=r10 h=rbx l=r13 x=r15 y=r11 i=rbp k=r14 m=r12
variant 019: rc=0 emitted c=r14 h=r11 l=r12 x=rbp y=rbx i=r15 k=r13 m=r10
variant 020: rc=1 exit-offset-mismatch c=rbx h=r15 l=r13 x=r14 y=r11 i=r10 k=rbp m=r12
variant 021: rc=0 emitted c=r12 h=rbp l=r14 x=r10 y=r13 i=r11 k=rbx m=r15
variant 022: rc=0 emitted c=r13 h=r15 l=r14 x=rbp y=r12 i=r11 k=r10 m=rbx
variant 023: rc=0 emitted c=r15 h=r10 l=rbp x=r12 y=r14 i=r13 k=r11 m=rbx
variant 024: rc=1 exit-offset-mismatch c=r13 h=r10 l=rbp x=r11 y=r12 i=r14 k=r15 m=rbx
variant 025: rc=0 emitted c=r14 h=r12 l=r11 x=r15 y=rbp i=r10 k=r13 m=rbx
variant 026: rc=1 exit-offset-mismatch c=rbx h=r12 l=r14 x=r10 y=r11 i=rbp k=r15 m=r13
variant 027: rc=1 exit-offset-mismatch c=r14 h=r12 l=r10 x=r15 y=r11 i=r13 k=rbx m=rbp
variant 028: rc=0 emitted c=rbp h=r12 l=rbx x=r14 y=r13 i=r15 k=r11 m=r10
variant 029: rc=0 emitted c=r14 h=r11 l=rbx x=r12 y=r15 i=rbp k=r10 m=r13
variant 030: rc=1 exit-offset-mismatch c=r14 h=r13 l=rbp x=rbx y=r10 i=r11 k=r15 m=r12
variant 031: rc=0 emitted c=r12 h=r13 l=rbx x=rbp y=r14 i=r11 k=r15 m=r10
variant 032: rc=0 emitted c=r10 h=r12 l=r15 x=r14 y=r13 i=rbx k=r11 m=rbp
variant 033: rc=1 exit-offset-mismatch c=r12 h=rbp l=r11 x=r14 y=r10 i=rbx k=r15 m=r13
variant 034: rc=1 exit-offset-mismatch c=r13 h=r14 l=rbp x=r10 y=r12 i=r15 k=rbx m=r11
variant 035: rc=1 exit-offset-mismatch c=r10 h=r13 l=rbp x=r14 y=rbx i=r11 k=r12 m=r15
variant 036: rc=0 emitted c=rbx h=r11 l=r15 x=r13 y=r12 i=r10 k=rbp m=r14
variant 037: rc=1 exit-offset-mismatch c=r12 h=rbp l=r11 x=r14 y=rbx i=r15 k=r13 m=r10
variant 038: rc=1 exit-offset-mismatch c=r10 h=r12 l=rbp x=rbx y=r14 i=r13 k=r15 m=r11
variant 039: rc=1 exit-offset-mismatch c=r13 h=rbp l=r14 x=r11 y=r15 i=r10 k=r12 m=rbx
variant 040: rc=0 emitted c=rbx h=r11 l=r13 x=r12 y=r10 i=r14 k=rbp m=r15
variant 041: rc=1 exit-offset-mismatch c=rbx h=r15 l=r13 x=r11 y=r14 i=r12 k=rbp m=r10
variant 042: rc=1 exit-offset-mismatch c=rbp h=r13 l=r15 x=r10 y=r12 i=r14 k=rbx m=r11
variant 043: rc=0 emitted c=r15 h=rbx l=r10 x=r13 y=r14 i=r12 k=r11 m=rbp
variant 044: rc=0 emitted c=rbx h=r10 l=r14 x=r12 y=r15 i=r13 k=rbp m=r11
variant 045: rc=0 emitted c=rbp h=r10 l=r15 x=r12 y=r11 i=r14 k=r13 m=rbx
variant 046: rc=1 exit-offset-mismatch c=rbx h=r13 l=rbp x=r14 y=r10 i=r12 k=r15 m=r11
variant 047: rc=0 emitted c=r13 h=rbx l=r14 x=r10 y=rbp i=r15 k=r11 m=r12
variant 048: rc=1 exit-offset-mismatch c=r12 h=r15 l=rbx x=rbp y=r13 i=r14 k=r10 m=r11
variant 049: rc=0 emitted c=r11 h=r12 l=r10 x=rbx y=r13 i=r15 k=rbp m=r14
semantics variant 002: PASS ['SEMANTICS_PASS']
semantics variant 000: PASS ['SEMANTICS_PASS']
semantics variant 001: PASS ['SEMANTICS_PASS']
semantics variant 003: PASS ['SEMANTICS_PASS']
semantics variant 004: PASS ['SEMANTICS_PASS']

attempts_total=50 assembled=50 emitted=23 refused=27
refusal_classes={'exit-offset-mismatch': 27}
assemble_failures=0
distinct_answer_hashes=23
manifest=research/experiments/xcii464/manifest.json
```

## Summary (from `manifest.json`)

```
attempts_total = 50
assembled      = 50        (no assembly failures)
emitted        = 23        (23/50 = 46.0%)
refused        = 27        (27/50 = 54.0%)
refusal classes= { exit-offset-mismatch: 27 }
distinct answer hashes = 23 (no two variants emit the same answer)
kernel verdict = NOT RUN — no HOL; emission-level test only
```

Refusal offsets decoded from the route lines:

```
REFUSED decoded=0x8d stated=0x84 : 23   (sealed layout decodes return at 0x8e)
REFUSED decoded=0x8f stated=0x84 :  4
emitted  decoded=0x8e stated=0x84 : 23   (0x84 remains an instruction boundary)
```

Verbatim refusal message (one of the 23 `0x8d` cases; the four `0x8f` cases
read `0x8f` in the first offset):

```
REFUSED by structure: "BIGNUM_MADD_CORRECT" returns at offset 0x8d but the postcondition names pc + 0x84 (stated exit 0x84 is not an instruction boundary in the decoded slice)
```

This is a byte-layout mismatch, not an arithmetic disagreement. Register
renaming changes REX-prefix bytes, so the `.text` grows or shrinks by one byte:

```
bignum_madd.o                    offset=0x000040 size=0x000093
bignum_madd_xcii464_000.o        offset=0x000040 size=0x000092   (ret 0x8d, refused)
bignum_madd_xcii464_001.o        offset=0x000040 size=0x000094   (ret 0x8f, refused)
bignum_madd_xcii464_002.o        offset=0x000040 size=0x000093   (ret 0x8e, emitted)
```

The frozen statement pins the exit label `pc+0x84` and the 143-byte trimmed
span `(word pc,0x8f)`; the ±1-byte shift moves the instruction boundaries, so
`pc+0x84` is no longer an instruction boundary and the gate refuses before the
close is entered.

## Only the eight `#define` lines changed

`diff .bench/s2n-bignum/x86/generic/bignum_madd.S .bench/xcii464/src/variant_000.S`:

```
36,39c36,39
< #define c r15
< #define h r14
< #define l r13
< #define x r12
---
> #define c r12
> #define h rbx
> #define l rbp
> #define x r14
41,43c41,43
< #define i rbx
< #define k r10
< #define m rbp
---
> #define i r10
> #define k r13
> #define m r15
```

(`y` was unchanged in this variant, so only seven defines differ here; the
generator still rewrites all eight and asserts no other line moved.)

## Baseline (unmodified emitter on the sealed original)

```
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e
...
ROUTE_REASON reason=multitail-exits form=madd stated=0x84 decoded=0x8e
...
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=98139 outer_composed=true summed=["RBX"]
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii464/answer/original.answer mode=answer task=BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
```

Baseline answer sha256 = `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`,
169177 B (the published golden). Every emitted variant answer is 169177 B and
byte-distinct from every other variant and from this baseline.

The emitted answers carry the spliced closing body (marker `MADD_PASS_CARRIES`):
23/23. The literal token `PASS_CLOSE_TACTIC` is the Rust constant name and does
not appear in the emitted text: 0/23.

## Semantic harness (5 variants)

Reused `research/experiments/xcii460/madd_harness.c` unchanged: it links the
sealed original object and a symbol-renamed variant (`bignum_madd_variant`),
calls both on identical inputs, and independently computes `a*b+c` with 128-bit
schoolbook arithmetic. Selected deterministically: first emit (002), first
refuse (000), then 001, 003, 004 (two emitted, three refused).

```
=== harness 002 (emitted) ===
cases=1455 failures=0
SEMANTICS_PASS
=== harness 000 (refused) ===
cases=1455 failures=0
SEMANTICS_PASS
=== harness 001 (refused) ===
cases=1455 failures=0
SEMANTICS_PASS
=== harness 003 (refused) ===
cases=1455 failures=0
SEMANTICS_PASS
=== harness 004 (emitted) ===
cases=1455 failures=0
SEMANTICS_PASS
```

So assembly success is not treated as semantic evidence, and the three refused
variants are semantically correct as well: the refusals are shape/offset
refusals, not arithmetic failures.

## Unmodified close

```
27ffd799febab34826874b6f5cfecb294f1dd37a62b46f785ad77ec28a651272  src/tools/arith_derive/pass_close.rs
```

Identical to before the experiment; `pass_close.rs` was not edited.

## Determinism

Two consecutive generator runs produced the same manifest bytes:

```
before=24c8dcd3991473b6821d1b0f255a183dd7f63b678ce203688bb0d6c2c656c0d0
after =24c8dcd3991473b6821d1b0f255a183dd7f63b678ce203688bb0d6c2c656c0d0
DETERMINISTIC_MANIFEST=yes
```

## `git status --short`

```
?? research/experiments/xcii464/
?? research/receipts/xcii464-register-mutations.md
```

## Honest limits

- **No kernel verdict.** No HOL was run; the 23 emitted answers are candidates,
  not checked theorems. Kernel adjudication of these variants remains pending
  on memory (available 2–3 GB, below the 3× cap rule for a 12G proof).
- **The pass rate is not a semantic-generalisation rate.** It is dominated by
  the frozen statement's byte-offset pin: 27/50 permutations change the x86
  encoding length by ±1 byte and are refused at `short-exit-mismatch` before
  the close is entered. The 23 that preserve the length take the normal `madd`
  route and splice the same unmodified close.
- **No cherry-picking.** The sequence is `random.Random(464).shuffle` over all
  8! bijections; the first 50 that assemble are used unchanged. All 50
  assembled, so no permutation was skipped. The sealed role map itself is not
  among the 50; the baseline original run is recorded separately.
- No network access; no query, object, golden or proof file was edited; no
  `.bench/ml_files/**` and no `math/big mulAddVWW` was touched.

---

# Follow-up: generated-query arm (layout-only re-test)

Date: 2026-12-10. Branch: `staging` (HEAD `07a84e9`).
Scope: **emission-level only**. No HOL process was run; no kernel verdict is
claimed. `pass_close.rs` is unchanged. The frozen query remains untouched.

This arm re-tests the 27 layout-only refusals under a mechanically generated
query. It is kept strictly separate from the frozen-query arm above; the two
rates are never mixed. The generated-query arm is a specification-layout
adaptation for a generality test, **not** an official benchmark pass@1 result.

After the manifest schema extension, the frozen-arm numbers from the earlier
section live under `arms.frozen_query`; they are unchanged (23 emitted, 27
refused, all `exit-offset-mismatch`).

## Environment

```
=== free -g ===
               total        used        free      shared  buff/cache   available
Mem:             125         119           4           0           3           6
Swap:            125          97          28
```

## Generator command

```
python3 research/experiments/xcii464/generate_variants.py
```

The same script now runs both arms over the same 50 assembled objects. For each
object it reads the single `ret` from `objdump -d`, subtracts the 4-byte
`endbr64` strip, derives `span = ret + 1` and `exit = ret - 10`, and writes a
per-variant query under `.bench/xcii464/query/` that changes only
`(word pc,0x8f)` and `pc + 0x84`. The unmodified `emit_x86` is run with the
frozen query and with the generated query.

## Layout derivation, verified on the original before applying

```json
{
  "endbr64_bytes_stripped": 4,
  "original_ret_full_offset": "0x92",
  "original_ret_stripped_offset": "0x8e",
  "original_text_size": "0x93",
  "span_delta": "span = ret_stripped + 1",
  "exit_delta": "exit = ret_stripped - 10 (six fixed pops)",
  "frozen_span": "0x8f",
  "frozen_exit": "0x84",
  "verified_on_original": true,
  "original_generated_query_equals_frozen": true
}
```

The generator refuses if the original does not satisfy the deltas, if the
original `.text` size minus `endbr64` is not the frozen span, or if the
generated original query is not byte-identical to the frozen query.

## Verbatim generator stdout (two arms)

```
variant 000: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r12 h=rbx l=rbp x=r14 y=r11 i=r10 k=r13 m=r15
variant 001: ret=0x8f span=0x90 exit=0x85 | frozen exit-offset-mismatch | generated emitted | c=r12 h=r11 l=r15 x=r13 y=rbp i=r10 k=rbx m=r14
variant 002: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=rbp h=r14 l=r11 x=r15 y=r13 i=r12 k=r10 m=rbx
variant 003: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=rbp h=r14 l=r10 x=r15 y=r12 i=r13 k=r11 m=rbx
variant 004: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r11 h=rbp l=rbx x=r13 y=r15 i=r14 k=r12 m=r10
variant 005: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r11 h=r14 l=rbp x=r15 y=r12 i=r13 k=rbx m=r10
variant 006: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r14 h=r11 l=rbx x=r12 y=r10 i=r13 k=r15 m=rbp
variant 007: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r10 h=r13 l=rbp x=r15 y=r12 i=r14 k=r11 m=rbx
variant 008: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r10 h=rbx l=r11 x=rbp y=r15 i=r12 k=r14 m=r13
variant 009: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=rbp h=r12 l=r14 x=r13 y=rbx i=r10 k=r15 m=r11
variant 010: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r10 h=rbp l=rbx x=r14 y=r12 i=r11 k=r15 m=r13
variant 011: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r12 h=r14 l=rbp x=rbx y=r10 i=r15 k=r11 m=r13
variant 012: ret=0x8f span=0x90 exit=0x85 | frozen exit-offset-mismatch | generated emitted | c=r14 h=r11 l=r15 x=rbp y=r13 i=r10 k=r12 m=rbx
variant 013: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=rbp h=r10 l=r11 x=r14 y=r12 i=r13 k=r15 m=rbx
variant 014: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=rbx h=rbp l=r11 x=r14 y=r10 i=r12 k=r13 m=r15
variant 015: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r10 h=rbp l=r12 x=r13 y=r14 i=r15 k=r11 m=rbx
variant 016: ret=0x8f span=0x90 exit=0x85 | frozen exit-offset-mismatch | generated emitted | c=r11 h=r14 l=r15 x=rbp y=r13 i=rbx k=r10 m=r12
variant 017: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r14 h=r10 l=rbp x=rbx y=r13 i=r15 k=r11 m=r12
variant 018: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r10 h=rbx l=r13 x=r15 y=r11 i=rbp k=r14 m=r12
variant 019: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r14 h=r11 l=r12 x=rbp y=rbx i=r15 k=r13 m=r10
variant 020: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=rbx h=r15 l=r13 x=r14 y=r11 i=r10 k=rbp m=r12
variant 021: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r12 h=rbp l=r14 x=r10 y=r13 i=r11 k=rbx m=r15
variant 022: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r13 h=r15 l=r14 x=rbp y=r12 i=r11 k=r10 m=rbx
variant 023: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r15 h=r10 l=rbp x=r12 y=r14 i=r13 k=r11 m=rbx
variant 024: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r13 h=r10 l=rbp x=r11 y=r12 i=r14 k=r15 m=rbx
variant 025: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r14 h=r12 l=r11 x=r15 y=rbp i=r10 k=r13 m=rbx
variant 026: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=rbx h=r12 l=r14 x=r10 y=r11 i=rbp k=r15 m=r13
variant 027: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r14 h=r12 l=r10 x=r15 y=r11 i=r13 k=rbx m=rbp
variant 028: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=rbp h=r12 l=rbx x=r14 y=r13 i=r15 k=r11 m=r10
variant 029: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r14 h=r11 l=rbx x=r12 y=r15 i=rbp k=r10 m=r13
variant 030: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r14 h=r13 l=rbp x=rbx y=r10 i=r11 k=r15 m=r12
variant 031: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r12 h=r13 l=rbx x=rbp y=r14 i=r11 k=r15 m=r10
variant 032: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r10 h=r12 l=r15 x=r14 y=r13 i=rbx k=r11 m=rbp
variant 033: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r12 h=rbp l=r11 x=r14 y=r10 i=rbx k=r15 m=r13
variant 034: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r13 h=r14 l=rbp x=r10 y=r12 i=r15 k=rbx m=r11
variant 035: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r10 h=r13 l=rbp x=r14 y=rbx i=r11 k=r12 m=r15
variant 036: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=rbx h=r11 l=r15 x=r13 y=r12 i=r10 k=rbp m=r14
variant 037: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r12 h=rbp l=r11 x=r14 y=rbx i=r15 k=r13 m=r10
variant 038: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r10 h=r12 l=rbp x=rbx y=r14 i=r13 k=r15 m=r11
variant 039: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=r13 h=rbp l=r14 x=r11 y=r15 i=r10 k=r12 m=rbx
variant 040: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=rbx h=r11 l=r13 x=r12 y=r10 i=r14 k=rbp m=r15
variant 041: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=rbx h=r15 l=r13 x=r11 y=r14 i=r12 k=rbp m=r10
variant 042: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=rbp h=r13 l=r15 x=r10 y=r12 i=r14 k=rbx m=r11
variant 043: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r15 h=rbx l=r10 x=r13 y=r14 i=r12 k=r11 m=rbp
variant 044: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=rbx h=r10 l=r14 x=r12 y=r15 i=r13 k=rbp m=r11
variant 045: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=rbp h=r10 l=r15 x=r12 y=r11 i=r14 k=r13 m=rbx
variant 046: ret=0x8d span=0x8e exit=0x83 | frozen exit-offset-mismatch | generated emitted | c=rbx h=r13 l=rbp x=r14 y=r10 i=r12 k=r15 m=r11
variant 047: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r13 h=rbx l=r14 x=r10 y=rbp i=r15 k=r11 m=r12
variant 048: ret=0x8f span=0x90 exit=0x85 | frozen exit-offset-mismatch | generated emitted | c=r12 h=r15 l=rbx x=rbp y=r13 i=r14 k=r10 m=r11
variant 049: ret=0x8e span=0x8f exit=0x84 | frozen emitted | generated emitted | c=r11 h=r12 l=r10 x=rbx y=r13 i=r15 k=rbp m=r14
semantics [frozen_query] variant 002: PASS ['SEMANTICS_PASS']
semantics [frozen_query] variant 000: PASS ['SEMANTICS_PASS']
semantics [frozen_query] variant 001: PASS ['SEMANTICS_PASS']
semantics [frozen_query] variant 003: PASS ['SEMANTICS_PASS']
semantics [frozen_query] variant 004: PASS ['SEMANTICS_PASS']
semantics [generated_query] variant 000: PASS ['SEMANTICS_PASS']
semantics [generated_query] variant 001: PASS ['SEMANTICS_PASS']
semantics [generated_query] variant 002: PASS ['SEMANTICS_PASS']
semantics [generated_query] variant 003: PASS ['SEMANTICS_PASS']
semantics [generated_query] variant 004: PASS ['SEMANTICS_PASS']

frozen_query:    assembled=50 emitted=23 refused=27 classes={'exit-offset-mismatch': 27}
generated_query: assembled=50 emitted=50 refused=0 classes={}
newly_emitted_vs_frozen=[0, 1, 3, 5, 7, 10, 11, 12, 13, 14, 16, 18, 20, 24, 26, 27, 30, 33, 34, 35, 37, 38, 39, 41, 42, 46, 48]
assemble_failures=0
manifest=research/experiments/xcii464/manifest.json
```

## Both arm summaries (kept separate)

```
frozen_query:    assembled=50 emitted=23 refused=27 classes={'exit-offset-mismatch': 27}
generated_query: assembled=50 emitted=50 refused=0  classes={}
newly_emitted_vs_frozen=27
newly_refused_vs_frozen=[]
```

- **Frozen-query arm:** 23/50 emitted (46.0%), 27/50 refused (54.0%), all
  `exit-offset-mismatch` (23 at `ret=0x8d`, 4 at `ret=0x8f`).
- **Generated-query arm:** 50/50 emitted (100.0%), 0/50 refused, no refusal
  classes. 50 distinct answer hashes; all answers 169177 B and carrying the
  spliced closing body; none equals the golden `ac6c4c0e…`.

## Generated-query behaviour

The generated query changes only two lines. For `variant_000`
(`ret=0x8d`, `span=0x8e`, `exit=0x83`):

```
3c3
<          [(word pc,0x8f); (x,8 * val m); (y,8 * val n)]
---
>          [(word pc,0x8e); (x,8 * val m); (y,8 * val n)]
11c11
<           (\s. read RIP s = word (pc + 0x84) /\
---
>           (\s. read RIP s = word (pc + 0x83) /\
```

For the 23 variants with `ret=0x8e`, the generated query is byte-identical to
the frozen query (`diff` reports `IDENTICAL` for `variant_002`), and their
answers are identical across the two arms. For the 27 variants with
`ret=0x8d`/`0x8f`, the two numerals differ and the answers differ.

## Semantic harness — generated-query arm (5 variants)

Same unchanged `research/experiments/xcii460/madd_harness.c`. Selection includes
newly-emitted variants (0, 1, 3) and the first emitted variant (2, 4).

```
=== generated variant 000 ===
cases=1455 failures=0
SEMANTICS_PASS
=== generated variant 001 ===
cases=1455 failures=0
SEMANTICS_PASS
=== generated variant 002 ===
cases=1455 failures=0
SEMANTICS_PASS
=== generated variant 003 ===
cases=1455 failures=0
SEMANTICS_PASS
=== generated variant 004 ===
cases=1455 failures=0
SEMANTICS_PASS
```

(The frozen-arm selection — 2, 0, 1, 3, 4 — is unchanged and all
`SEMANTICS_PASS`; the earlier section records those outputs.)

## Unmodified close

```
27ffd799febab34826874b6f5cfecb294f1dd37a62b46f785ad77ec28a651272  src/tools/arith_derive/pass_close.rs
```

Identical to before the experiment; `pass_close.rs` was not edited.

## Determinism

Two consecutive two-arm generator runs produced the same manifest bytes:

```
manifest sha256 before = f86846d38e1dbfdac260e74237fa13dda3f5728c24466ae0629f4507412162d5
manifest sha256 after  = f86846d38e1dbfdac260e74237fa13dda3f5728c24466ae0629f4507412162d5
DETERMINISTIC_MANIFEST=yes
```

## `git status --short`

```
?? research/experiments/xcii464/
?? research/receipts/xcii464-register-mutations.md
```

## Honest interpretation

- **The 27 layout-only refusals are re-tested and all 27 now emit** under a
  mechanically generated query that changes only the two layout numerals. No
  variant that emitted under the frozen query regresses.
- **This is not an official benchmark pass@1 result.** The generated-query arm
  is a specification-layout adaptation for a generality test: it re-derives
  `(word pc,span)` and `pc+exit` from the same object the emitter consumes,
  leaving the theorem, ABI, memory and arithmetic postcondition byte-identical.
  It does not itself prove anything.
- **The refusals were layout-only, and the arithmetic is unchanged.** All 27
  newly-emitted variants were refused solely at `short-exit-mismatch` under the
  frozen query; five harness checks (including newly-emitted variants) are all
  `SEMANTICS_PASS`.
- **No kernel verdict.** No HOL was run; the 50 generated-query answers are
  candidates, not checked theorems. Adjudication remains pending on memory
  (available 6 GB at the time of this run, still below the 3× cap rule for a
  12G proof).
- No cherry-picking: the same seeded 50-variant set as the frozen arm; no
  query, object, golden or proof file was edited; the frozen query remains
  byte-identical (`2d220a28…`).

---

# Follow-up: schedule-reordering and instruction-substitution operators

Date: 2026-12-10. Branch: `staging` (HEAD `4febaa4`).
Scope: **emission-level only**. No HOL process was run and no kernel verdict is
claimed. `pass_close.rs` is unchanged; the frozen query, original object and
golden were not edited. No `cargo` was run.

## Environment

```
               total        used        free      shared  buff/cache   available
Mem:             125          63          60           0           2          62
Swap:            125          55          69
```

## Generator command

```
python3 research/experiments/xcii464/generate_variants.py
```

The generator runs all three operators. The two new operators mutate clean
preprocessed Intel assembly (the cleaned original assembles byte-identically to
the sealed object) and run the unmodified emitter under both query arms.

## Verbatim generator stdout

```
[register_permutation] variant 000: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 001: ret=0x8f text=0x94 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 002: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 003: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 004: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 005: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 006: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 007: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 008: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 009: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 010: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 011: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 012: ret=0x8f text=0x94 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 013: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 014: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 015: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 016: ret=0x8f text=0x94 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 017: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 018: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 019: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 020: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 021: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 022: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 023: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 024: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 025: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 026: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 027: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 028: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 029: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 030: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 031: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 032: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 033: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 034: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 035: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 036: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 037: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 038: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 039: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 040: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 041: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 042: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 043: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 044: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 045: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 046: ret=0x8d text=0x92 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 047: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] variant 048: ret=0x8f text=0x94 | frozen exit-offset-mismatch | generated emitted
[register_permutation] variant 049: ret=0x8e text=0x93 | frozen emitted | generated emitted
[register_permutation] semantics [frozen_query] variant 002: PASS
[register_permutation] semantics [frozen_query] variant 000: PASS
[register_permutation] semantics [frozen_query] variant 001: PASS
[register_permutation] semantics [frozen_query] variant 003: PASS
[register_permutation] semantics [frozen_query] variant 004: PASS
[register_permutation] semantics [generated_query] variant 000: PASS
[register_permutation] semantics [generated_query] variant 001: PASS
[register_permutation] semantics [generated_query] variant 002: PASS
[register_permutation] semantics [generated_query] variant 003: PASS
[register_permutation] semantics [generated_query] variant 004: PASS
[schedule_reordering] variant 000: ret=0x8e text=0x93 | frozen outer-composition-refused | generated outer-composition-refused
[schedule_reordering] variant 001: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 002: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 003: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 004: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 005: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 006: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 007: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 008: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 009: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 010: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 011: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 012: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 013: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 014: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 015: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 016: ret=0x8e text=0x93 | frozen outer-composition-refused | generated outer-composition-refused
[schedule_reordering] variant 017: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 018: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 019: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 020: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 021: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 022: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 023: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 024: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 025: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 026: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 027: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 028: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 029: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 030: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 031: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 032: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 033: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 034: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 035: ret=0x8e text=0x93 | frozen outer-composition-refused | generated outer-composition-refused
[schedule_reordering] variant 036: ret=0x8e text=0x93 | frozen outer-composition-refused | generated outer-composition-refused
[schedule_reordering] variant 037: ret=0x8e text=0x93 | frozen outer-composition-refused | generated outer-composition-refused
[schedule_reordering] variant 038: ret=0x8e text=0x93 | frozen outer-composition-refused | generated outer-composition-refused
[schedule_reordering] variant 039: ret=0x8e text=0x93 | frozen outer-composition-refused | generated outer-composition-refused
[schedule_reordering] variant 040: ret=0x8e text=0x93 | frozen outer-composition-refused | generated outer-composition-refused
[schedule_reordering] variant 041: ret=0x8e text=0x93 | frozen outer-composition-refused | generated outer-composition-refused
[schedule_reordering] variant 042: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 043: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 044: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 045: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 046: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 047: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 048: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] variant 049: ret=0x8e text=0x93 | frozen emitted | generated emitted
[schedule_reordering] semantics [frozen_query] variant 001: PASS
[schedule_reordering] semantics [frozen_query] variant 000: PASS
[schedule_reordering] semantics [frozen_query] variant 002: PASS
[schedule_reordering] semantics [frozen_query] variant 003: PASS
[schedule_reordering] semantics [frozen_query] variant 004: PASS
[schedule_reordering] semantics [generated_query] variant 001: PASS
[schedule_reordering] semantics [generated_query] variant 000: PASS
[schedule_reordering] semantics [generated_query] variant 002: PASS
[schedule_reordering] semantics [generated_query] variant 003: PASS
[schedule_reordering] semantics [generated_query] variant 004: PASS
[instruction_substitution] variant 000: ret=0xb7 text=0xbc | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 001: ret=0xb7 text=0xbc | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 002: ret=0xb3 text=0xb8 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 003: ret=0xa4 text=0xa9 | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 004: ret=0x99 text=0x9e | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 005: ret=0xa8 text=0xad | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 006: ret=0x96 text=0x9b | frozen refused-by-structure | generated emitted
[instruction_substitution] variant 007: ret=0x9e text=0xa3 | frozen exit-offset-mismatch | generated emitted
[instruction_substitution] variant 008: ret=0x96 text=0x9b | frozen refused-by-structure | generated emitted
[instruction_substitution] variant 009: ret=0xb3 text=0xb8 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 010: ret=0xb3 text=0xb8 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 011: ret=0xb3 text=0xb8 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 012: ret=0xa8 text=0xad | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 013: ret=0x9a text=0x9f | frozen refused-by-structure | generated emitted
[instruction_substitution] variant 014: ret=0xa9 text=0xae | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 015: ret=0x96 text=0x9b | frozen refused-by-structure | generated emitted
[instruction_substitution] variant 016: ret=0xad text=0xb2 | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 017: ret=0xac text=0xb1 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 018: ret=0xa8 text=0xad | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 019: ret=0xa8 text=0xad | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 020: ret=0x9c text=0xa1 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 021: ret=0x92 text=0x97 | frozen exit-offset-mismatch | generated emitted
[instruction_substitution] variant 022: ret=0xa8 text=0xad | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 023: ret=0xac text=0xb1 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 024: ret=0xb7 text=0xbc | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 025: ret=0xa0 text=0xa5 | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 026: ret=0xa1 text=0xa6 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 027: ret=0xb3 text=0xb8 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 028: ret=0xb0 text=0xb5 | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 029: ret=0x96 text=0x9b | frozen refused-by-structure | generated emitted
[instruction_substitution] variant 030: ret=0x9a text=0x9f | frozen refused-by-structure | generated emitted
[instruction_substitution] variant 031: ret=0x96 text=0x9b | frozen refused-by-structure | generated emitted
[instruction_substitution] variant 032: ret=0xa1 text=0xa6 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 033: ret=0xa4 text=0xa9 | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 034: ret=0x9a text=0x9f | frozen refused-by-structure | generated emitted
[instruction_substitution] variant 035: ret=0xac text=0xb1 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 036: ret=0x9e text=0xa3 | frozen exit-offset-mismatch | generated emitted
[instruction_substitution] variant 037: ret=0xb0 text=0xb5 | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 038: ret=0xa8 text=0xad | frozen refused-by-structure | generated outer-composition-refused
[instruction_substitution] variant 039: ret=0xa5 text=0xaa | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 040: ret=0xaf text=0xb4 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 041: ret=0xa5 text=0xaa | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 042: ret=0xbb text=0xc0 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 043: ret=0x9a text=0x9f | frozen refused-by-structure | generated emitted
[instruction_substitution] variant 044: ret=0xa1 text=0xa6 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 045: ret=0xa9 text=0xae | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 046: ret=0xa1 text=0xa6 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 047: ret=0xa5 text=0xaa | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 048: ret=0xa5 text=0xaa | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] variant 049: ret=0xb3 text=0xb8 | frozen exit-offset-mismatch | generated outer-composition-refused
[instruction_substitution] semantics [frozen_query] variant 000: PASS
[instruction_substitution] semantics [frozen_query] variant 001: PASS
[instruction_substitution] semantics [frozen_query] variant 002: PASS
[instruction_substitution] semantics [frozen_query] variant 003: PASS
[instruction_substitution] semantics [frozen_query] variant 004: PASS
[instruction_substitution] semantics [generated_query] variant 006: PASS
[instruction_substitution] semantics [generated_query] variant 000: PASS
[instruction_substitution] semantics [generated_query] variant 001: PASS
[instruction_substitution] semantics [generated_query] variant 002: PASS
[instruction_substitution] semantics [generated_query] variant 003: PASS

register_permutation       frozen_query     assembled=50 emitted=23 refused=27 classes={'exit-offset-mismatch': 27}
register_permutation       generated_query  assembled=50 emitted=50 refused=0 classes={}
schedule_reordering        frozen_query     assembled=50 emitted=41 refused=9 classes={'outer-composition-refused': 9}
schedule_reordering        generated_query  assembled=50 emitted=41 refused=9 classes={'outer-composition-refused': 9}
instruction_substitution   frozen_query     assembled=50 emitted=0 refused=50 classes={'refused-by-structure': 24, 'exit-offset-mismatch': 26}
instruction_substitution   generated_query  assembled=50 emitted=12 refused=38 classes={'outer-composition-refused': 38}
manifest=research/experiments/xcii464/manifest.json
```

## Per-operator summary (from `manifest.json`)

```
register_permutation       frozen_query     assembled=50 emitted=23 refused=27 distinct=23 classes={'exit-offset-mismatch': 27}
register_permutation       generated_query  assembled=50 emitted=50 refused=0 distinct=50 classes={}
schedule_reordering        frozen_query     assembled=50 emitted=41 refused=9 distinct=2 classes={'outer-composition-refused': 9}
schedule_reordering        generated_query  assembled=50 emitted=41 refused=9 distinct=2 classes={'outer-composition-refused': 9}
instruction_substitution   frozen_query     assembled=50 emitted=0 refused=50 distinct=0 classes={'refused-by-structure': 24, 'exit-offset-mismatch': 26}
instruction_substitution   generated_query  assembled=50 emitted=12 refused=38 distinct=7 classes={'outer-composition-refused': 38}
```

## Refusal classes and samples

- `register_permutation`: frozen 27 `exit-offset-mismatch`; generated none.
- `schedule_reordering`: 9 `outer-composition-refused` in both arms. Sample:
  `REFUSED at close: "BIGNUM_MADD_CORRECT" parses as variable-length madd
  (phases=2 direction=down counter=RBX head=0x1e test=0x7f ret=0x8e); …`
  (the emitter re-identifies the loop after a tail reorder).
- `instruction_substitution`: frozen 26 `exit-offset-mismatch` and 24
  `refused-by-structure`; generated 38 `outer-composition-refused`. Samples:
  `REFUSED by structure: "BIGNUM_MADD_CORRECT" returns at offset 0xb3 but the
  postcondition names pc + 0x84 (stated exit 0x84 is not an instruction
  boundary in the decoded slice)` and
  `… (stated exit 0x84 is not the epilogue entry: 0xaa is "mov", not a pop)`.
  The generated-arm close refusal states: `the outer contract refuses: the two
  inner operand indices do not have a constant sum: expected two inner operand
  loads, decoded 1`.

## Duplicate emitted answers

```
schedule_reordering: group ac6c4c0ed89f… n=27 bytes=[169177] indices=[1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 22, 23, 24, 25, 28, 42, 43, 44, 45, 46, 47, 48, 49]
schedule_reordering: group 2e636a1e8eb4… n=14 bytes=[148434] indices=[2, 17, 18, 19, 20, 21, 26, 27, 29, 30, 31, 32, 33, 34]
instruction_substitution: group d00e6156cac6… n=5 bytes=[169234] indices=[6, 8, 15, 29, 31]
instruction_substitution: group 4d4f39df332a… n=2 bytes=[168962] indices=[30, 43]
```

For `schedule_reordering` there are two answer groups (27 golden `169177 B`, 14
alternate `148434 B`) and no singletons. For `instruction_substitution` there
are 7 distinct answers among 12 emissions (two duplicate groups and five
singletons).

## Semantic harness (5 variants per operator, generated-query selections)

`cases=1455 failures=0` / `SEMANTICS_PASS` for every run:

```
--- register_permutation (generated-query arm selection) ---
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
--- schedule_reordering (generated-query arm selection) ---
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
--- instruction_substitution (generated-query arm selection) ---
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
cases=1455 failures=0
SEMANTICS_PASS
```

The frozen-arm selections also pass (recorded in `manifest.json`), including
refused variants, so the refusals are shape/route refusals, not arithmetic
failures.

## Unmodified close

```
27ffd799febab34826874b6f5cfecb294f1dd37a62b46f785ad77ec28a651272  src/tools/arith_derive/pass_close.rs
```

## Determinism

Two consecutive three-operator generator runs produced the same manifest bytes:

```
manifest sha256 before = f8c191f745cd86725412d350fc89d9bb03b51dfac0f2667b52dd7489bc5548c2
manifest sha256 after  = f8c191f745cd86725412d350fc89d9bb03b51dfac0f2667b52dd7489bc5548c2
DETERMINISTIC_MANIFEST=yes
```

## `git status --short`

```
 M research/experiments/xcii464/README.md
 M research/experiments/xcii464/generate_variants.py
 M research/experiments/xcii464/manifest.json
 M research/receipts/xcii464-register-mutations.md
?? research/experiments/xcii464/asm_mutations.py
```

## Honest interpretation

- **Schedule reordering:** 50/50 assembled, 41/50 emitted, 9/50 refused
  (`outer-composition-refused`) in both arms. The generated query equals the
  frozen query because instruction lengths are unchanged. The emitted answers
  collapse to two byte-identical groups (golden 27, alternate 14); no emitted
  answer is unique. The 9 refusals are order-sensitivity of the emitter's loop
  recognition, not arithmetic failures (all five harness checks pass, including
  refused variants).
- **Instruction substitution:** 50/50 assembled, frozen 0/50 emitted, generated
  12/50 emitted and 38/50 refused (`outer-composition-refused`). All 12
  emissions are xor-only; all 38 lea-containing variants refuse at close
  because the inserted `add`s change the decoded outer/inner operand structure.
  The substituted objects are semantically correct (harness passes).
- **No kernel verdict.** No HOL was run; every emitted answer is a candidate,
  not a checked theorem. Adjudication remains pending on memory.
- **The generated-query arm is not an official pass@1.** It changes only the two
  layout numerals derived from the object's decoded `ret`, leaving the theorem,
  ABI, memory and arithmetic postcondition byte-identical. It proves nothing.
- **No weakening.** Reordering used only proved-independent moves; substitution
  used only proved-dead-flag sites. There were zero assembly failures and zero
  label/target changes in either operator.

