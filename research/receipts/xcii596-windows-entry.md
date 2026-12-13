# XCII.596 — the `_WINDOWS` `mod` entry offset and the object whose frame it names

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `8eb0035` (not switched; no commit, push, or tag)
- **Deliverable:** eight `x86.bignum_mod_{n256,n256_alt,n384,n384_alt,p256,p256_alt,p384,p384_alt}_WINDOWS_CORRECT`
  rows refused at decode with `disasm_steps: entry N is not an instruction boundary`.
  Diagnose and fix the entry-boundary resolution at its root, re-emit, kernel-check
  whatever closes, and integrate exactly as XCII.594 did.
- **Result in one line:** the entry offsets are **correct for the Windows object the
  proofs bind**; the census paired each Windows query with the System V `.o` sibling
  instead of the `.obj`. The fix resolves the object from the query's declared
  `_windows_tmc` constant, so the offset is read in the frame it names. The
  boundary test itself was already sound (it never rounds) and is unchanged. All
  eight now decode and reach the mod classifier, where they refuse for a
  **separate, pre-existing** reason (`mod-condsub-x86-chain-form`, the same
  residual as their System V siblings); **none closes**, so **0 captures, 0
  integrations, coverage unchanged at 272 / 898 (30.29 %)**.

## 0. Resource record

`free -g` before any build/capture: **125 total / 75 free / 92 available** GB
(≫ 3 × the 3 G capture cap; no capture was run). Every build/test/scan ran under
`tools/cap.sh` (12 G for `cargo`, 8 G otherwise), `-j1`, one process at a time.
No cap fired. The release builds peaked at `max_process_vmhwm_kb=2110168`
(POST) and `2110168` (PRE). **0 / 12 captures used**; well under the 150-minute
budget.

## 1. Diagnosis — the entry is right; the object was wrong

The eight queries each declare a Windows-ABI execution constant and a nonzero
entry, e.g. `x86.bignum_mod_n256.BIGNUM_MOD_N256_WINDOWS_CORRECT`:

```
bytes_loaded s (word pc) bignum_mod_n256_windows_tmc /\
read RIP s = word(pc + 0xe) /\
...
read RIP s = word (pc + 0x138)
```

In the s2n-bignum proof `bignum_mod_n256.ml` the Windows theorem is built from

```
let bignum_mod_n256_windows_mc  = define_from_elf "…" "x86/p256/bignum_mod_n256.obj";;
let bignum_mod_n256_windows_tmc = define_trimmed "…" bignum_mod_n256_windows_mc;;
```

`define_trimmed` is `TRIM_LIST(4,0)` (drops the leading `endbr64`). So the entry
`0xe` is a **trimmed offset in the `.obj`**, not in the System V `.o`.

`disasm::trim_x86_prefix` reproduces that trim: it drops the `endbr64` at raw
address 0 and subtracts `X86_TRIM_BYTES = 4` from every address, preserving the
offset mapping. `disasm::enter_at` then keeps instructions with
`address >= entry` and requires the first kept address to equal `entry` exactly —
so an entry inside an instruction is **refused, never rounded**. The boundary
test and the trim are both correct.

The census (`resolve.py` / `object_for`) resolved the object by the task's
`bignum_<op>_<family>` stem, which is `.o`, so the Windows query's trimmed entry
was compared against the **System V** object's trimmed frame. There the entry
falls inside the variable-length prologue's length adjust.

### 1.1 Boundary evidence (machine-derived from `objdump -d -M intel`)

Raw instruction starts are trimmed by dropping the `endbr64` at 0 and subtracting
4; `entry` is the query's `pc + N`. "inside @X" is the instruction whose bytes
contain `entry`; `next` is the following boundary in the `.o`.

| target | entry | `.o` (System V) frame | `.obj` (Windows) frame |
|---|---:|---|---|
| `n256` | `0xe` (14) | inside `sub rsi,0x4` @`0xd`; next `0x11` (+3) | **boundary** `cmp rsi,0x4` @`0xe` |
| `n256_alt` | `0xe` (14) | inside `sub rsi,0x4` @`0xd`; next `0x11` (+3) | **boundary** `cmp rsi,0x4` @`0xe` |
| `n384` | `0x12` (18) | inside `sub rsi,0x6` @`0x11`; next `0x15` (+3) | **boundary** `cmp rsi,0x6` @`0x12` |
| `n384_alt` | `0x13` (19) | inside `sub rsi,0x6` @`0x12`; next `0x16` (+3) | **boundary** `cmp rsi,0x6` @`0x13` |
| `p256` | `0xe` (14) | inside `sub rsi,0x4` @`0xd`; next `0x11` (+3) | **boundary** `cmp rsi,0x4` @`0xe` |
| `p256_alt` | `0xe` (14) | inside `sub rsi,0x4` @`0xd`; next `0x11` (+3) | **boundary** `cmp rsi,0x4` @`0xe` |
| `p384` | `0x12` (18) | inside `sub rsi,0x6` @`0x11`; next `0x15` (+3) | **boundary** `cmp rsi,0x6` @`0x12` |
| `p384_alt` | `0x12` (18) | inside `sub rsi,0x6` @`0x11`; next `0x15` (+3) | **boundary** `cmp rsi,0x6` @`0x12` |

Representative frames (trimmed addresses in comments):

```
$ objdump -d -M intel .bench/s2n-bignum/x86/p256/bignum_mod_n256.o | sed -n '8,13p'
   0: f3 0f 1e fa          endbr64              # trimmed -   (dropped)
   4: 53                   push   rbx           # trimmed 0
   5: 41 54                push   r12           # trimmed 1
   7: 48 83 fe 04          cmp    rsi,0x4       # trimmed 3
   b: 0f 82 24 01 00 00    jb     135           # trimmed 7
  11: 48 83 ee 04          sub    rsi,0x4       # trimmed 13 = 0xd   <-- entry 14 is 1 byte in
  15: 4c 8b 5c f2 18       mov    r11,[rdx+rsi*8+0x18]   # trimmed 17 = 0x11  <-- next boundary

$ objdump -d -M intel .bench/s2n-bignum/x86/p256/bignum_mod_n256.obj | sed -n '8,19p'
   0: f3 0f 1e fa          endbr64                # trimmed -   (dropped)
   4: 57                   push   rdi             # trimmed 0
   5: 56                   push   rsi             # trimmed 1
   6: 48 89 cf             mov    rdi,rcx         # trimmed 2
   9: 48 89 d6             mov    rsi,rdx         # trimmed 5
   c: 4c 89 c2             mov    rdx,r8          # trimmed 8     (Win64 arg shuffle)
   f: 53                   push   rbx             # trimmed 0xb
  10: 41 54                push   r12             # trimmed 0xc
  12: 48 83 fe 04          cmp    rsi,0x4         # trimmed 0xe = 14  <-- entry = boundary
  16: 0f 82 26 01 00 00    jb     142             # trimmed 0x12
  1c: 48 83 ee 04          sub    rsi,0x4         # trimmed 0x18
```

**Exact off-by:** in the `.o` the entry is **1 byte into the 4-byte
`sub rsi,0x4` / `sub rsi,0x6` length-adjust** (so it is 3 bytes short of the
next boundary, `+3`). In the `.obj` it is **exactly on the `cmp` boundary (0
off)**. The trim and the boundary test are both correct; the *object* was wrong.
Rounding the `.o` entry to `0x11`/`0x15` would have silently dropped the
`sub rsi` length adjust and is unsound, so it was not done.

## 2. The fix (structural)

`src/tools/emit.rs`:

- `declared_windows_base(query)` — scan the query for the first token ending
  `_tmc`/`_mc` that also ends `_windows`; return its base (`<stem>_windows`).
- `build_x86_with_spec` object resolution — when the query declares such a
  constant, resolve `<stem>.obj` via the existing `word_object` helper
  (`<stem>_windows` → `<stem>.obj`), so the disassembler decodes the object the
  proof binds and the entry offset is read in that object's trimmed frame. An
  explicitly supplied Windows `.obj` is never overridden (the six accepted
  Windows rows and the mutation sweep pass one); a supplied System V `.o` for a
  Windows query is redirected and a `ROUTE_REASON reason=windows-object` line is
  printed.

The boundary test (`disasm::enter_at`) and the trim (`disasm::trim_x86_prefix`)
are unchanged: the entry must still be exactly an instruction start, and an
entry inside an instruction is refused. This change only chooses the frame.

Per-run redirect (verbatim, one line each):

```
ROUTE_REASON reason=windows-object supplied=.bench/s2n-bignum/x86/p256/bignum_mod_n256.o declared=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p256/bignum_mod_n256.obj
ROUTE_REASON reason=windows-object supplied=.bench/s2n-bignum/x86/p256/bignum_mod_n256_alt.o declared=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p256/bignum_mod_n256_alt.obj
ROUTE_REASON reason=windows-object supplied=.bench/s2n-bignum/x86/p384/bignum_mod_n384.o declared=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p384/bignum_mod_n384.obj
ROUTE_REASON reason=windows-object supplied=.bench/s2n-bignum/x86/p384/bignum_mod_n384_alt.o declared=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p384/bignum_mod_n384_alt.obj
ROUTE_REASON reason=windows-object supplied=.bench/s2n-bignum/x86/p256/bignum_mod_p256.o declared=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p256/bignum_mod_p256.obj
ROUTE_REASON reason=windows-object supplied=.bench/s2n-bignum/x86/p256/bignum_mod_p256_alt.o declared=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p256/bignum_mod_p256_alt.obj
ROUTE_REASON reason=windows-object supplied=.bench/s2n-bignum/x86/p384/bignum_mod_p384.o declared=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p384/bignum_mod_p384.obj
ROUTE_REASON reason=windows-object supplied=.bench/s2n-bignum/x86/p384/bignum_mod_p384_alt.o declared=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p384/bignum_mod_p384_alt.obj
```

### 2.1 Unit tests (`tests/xcii596_windows_entry.rs`, new)

```console
$ cargo test --offline --test xcii596_windows_entry
test enter_at_accepts_an_exact_boundary_and_renumbers ... ok
test enter_at_refuses_an_entry_inside_an_instruction_without_rounding ... ok
test trim_preserves_the_offset_mapping ... ok
test each_windows_mod_entry_is_the_cmp_boundary_in_its_obj ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

- Synthetic: entry exactly on a boundary is accepted and renumbered from 1.
- Synthetic: entry **inside** an instruction is refused (error names the next
  boundary `8`), **not** rounded — this is the unsoundness guard the brief asks
  for.
- Synthetic: `trim_x86_prefix` drops `endbr64` and shifts addresses so the
  trimmed entry still names the same instruction (mapping preserved).
- Real objects: for each of the eight, the query entry (parsed from
  `.bench/problems.json`, never typed) is **exactly** the `cmp` head of its
  `.obj`, and `entry + 1` (inside the 4-byte `cmp`) is refused.

## 3. Re-emit — per-target verdicts

Command shape (release emitters rebuilt from the changed source):

```
target/release/emit_x86 --task <TASK> --mode answer --out <OUT> \
  --object .bench/s2n-bignum/x86/<dir>/<stem>.o   # census-supplied System V object
  --query <QUERY>
```

| target | rc | entry-boundary error | residual (verbatim) |
|---|---:|---|---|
| `…mod_n256…WINDOWS_CORRECT` | 1 | **gone** | `… (mod) is not an x86 fixed-width reduction with a recognised mask restore (reason=mod-condsub-x86-chain-form)` |
| `…mod_n256_alt…WINDOWS_CORRECT` | 1 | **gone** | same `reason=mod-condsub-x86-chain-form` |
| `…mod_n384…WINDOWS_CORRECT` | 1 | **gone** | same `reason=mod-condsub-x86-chain-form` |
| `…mod_n384_alt…WINDOWS_CORRECT` | 1 | **gone** | same `reason=mod-condsub-x86-chain-form` |
| `…mod_p256…WINDOWS_CORRECT` | 1 | **gone** | same `reason=mod-condsub-x86-chain-form` |
| `…mod_p256_alt…WINDOWS_CORRECT` | 1 | **gone** | same `reason=mod-condsub-x86-chain-form` |
| `…mod_p384…WINDOWS_CORRECT` | 1 | **gone** | same `reason=mod-condsub-x86-chain-form` |
| `…mod_p384_alt…WINDOWS_CORRECT` | 1 | **gone** | same `reason=mod-condsub-x86-chain-form` |

No answer digest/bytes exist: every row is refused before emission.

### 3.1 Why the residual is separate (and out of scope)

`shape::classify_mod_condsub_x86` (in `src/tools/shape.rs`) selects the **first
`limbs` carry-arithmetic steps** as the borrow/carry chain. The accepted
fixed-width siblings `bignum_mod_*_4` start at the constant materialisation
(`movabs`, entry `0`), and their fixtures
(`x86_mod_complement_subtract_slice`, `x86_mod_complement_negate_slice`) have
no leading length adjust, so they classify and emit. The eight variable-length
objects prepend `cmp/jb/sub rsi,0x4|0x6`, and that `sub` is a leading
carry-arithmetic, so the chain head is `sub rsi` rather than the `add/adc`
chain — `mod-condsub-x86-chain-form`. **The System V siblings
(`x86.bignum_mod_{n256,n384,p256,p384}`) refuse at exactly the same token**
(see the XCII.578 census, rows 126/133/145/152): this is a property of the
variable-length `mod` shape, not of the Windows ABI or the entry offset. The
classifier lives in `shape.rs`, which is outside this task's write scope, so it
was not changed; the residual is recorded, not iterated.

## 4. Kernel capture and integration

**None.** No target reached `status=checked` (`hyp=0`, `frees=0`, mask
`1,2,3`), because none emitted an answer. Therefore: no `tools/sealed_capture.sh`
run, no binding rows, no official-evaluator run, no replay, no ledger entry, no
constants/fold/README change, **0 / 12 captures used**. Coverage is unchanged.

## 5. Census and evidence refresh after the `src/` change

`src/tools/emit.rs` changed, so the recorded emitter-source identity moved. All
272 accepted rows were re-emitted with the current debug emitters (metadata
refresh; the change only branches on `_windows` queries, and the six accepted
Windows rows are supplied their `.obj`, so no byte or verdict changes).

```console
$ tools/cap.sh --timeout 3000 12G -- python3 tools/emission_census.py \
    --tasks-file /tmp/xcii596-tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=272
```

Diff against `HEAD`:

```
old rows 272  new rows 272
added []  removed []
emitted_sha256 changed 0
audit_sha256   changed 0
matches        changed 0
emission_path  changed 0
matches dist {'yes': 226, 'no': 46}
compiler_revision 8eb003596b99973177dcf2e280e8cc91c5d2ba19 (272)
emitter_source_sha256 980347881bd2f9bb20233d773a25eda211118e31d0e75e00a560aac320219bce (272)
```

```console
$ tools/cap.sh --timeout 1200 8G -- python3 tools/evidence_dimensions.py \
    --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 272
  changed 0
  emitter_source_sha256 980347881bd2f9bb20233d773a25eda211118e31d0e75e00a560aac320219bce
```

## 6. Canonical fold, dimension check, closure

```console
$ tools/cap.sh --timeout 1200 8G -- python3 tools/evidence_dimensions.py \
    --bound-observations research/axis-a/observations
currently_reproducible: yes=226 no=46 unknown=0
dependency_closed: yes=272 no=0 unknown=0
artifact_bound: yes=272 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=227
statement_bound: yes=272 no=0 unknown=0
revoked: yes=0 no=272 unknown=0
currently_admissible: yes=272 no=0 unknown=0
evidence_key_admitted 239 refused 33
bound_observations: used=239 unavailable=0 current_artifact_superseded=31
freeze_authenticity: no

$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 272
dimensions_checked 2448
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0

$ python3 tools/dependency_closure.py --audit
rows 272
components 17
evidence_record_complete 239/272
gaps 246
gap_rows 33
class recoverable-from-stored-bytes 0
class permanently-unrecorded 231
class policy-superseded 15
```

Identical to XCII.594/595. `freeze_authenticity: no` is pre-existing and
unchanged; no new freeze drift.

## 7. Non-regression (verbatim)

Pre-change emitter built from HEAD `8eb0035` in an isolated `git worktree`
(`/tmp/xcii596-pre`, removed afterwards; the working tree was never reverted);
post-change from the shipped release emitters. Driver:
`.bench/xcii596/nonreg_all.py` (adapted from XCII.595).

```console
x86_madd                                 pre=0 post=0 MATCH sha=ac6c4c0ed89f6988 bytes=169177
arm_demont_p256                          pre=0 post=0 MATCH sha=f9e95c242bebbfd6 bytes=1681
arm_demont_p256k1                        pre=0 post=0 MATCH sha=0dd3a8169b99fd28 bytes=5686
arm_demont_sm2                           pre=0 post=0 MATCH sha=43e574f701658515 bytes=1680
arm_demont_p521                          pre=0 post=0 MATCH sha=eb8d0c4e6abca7f4 bytes=6614
x86_p256_alt                             pre=0 post=0 MATCH sha=bd4904baaff7ae9d bytes=2054
corpus_bignum_demont_dev_n4 .. n9        pre=0 post=0 MATCH   (6)
corpus_bignum_demont_sfs15_n5 .. n7      pre=0 post=0 MATCH   (3)
corpus_bignum_demont_sfs32_n5 .. n7      pre=0 post=0 MATCH   (3)
corpus_bignum_demont_x86_{lg,adx,sf}_n4..9 pre=0 post=0 MATCH (18)
corpus_bignum_montmul_dev_n4 .. n9       pre=1 post=1 MATCH refused rc=1 (6)
total=66 diff=0
```

The 24 stored XCII.589 corpus baselines compare equal as well
(`baseline_arm_corpus_demont_n4..9` and `baseline_x86_corpus_*` all MATCH).

100-variant sweep (`.bench/xcii570/sweep_debug.sh .bench/xcii596/sweep
.bench/xcii464/answer`):

```text
schedule_reordering:     assembled=50 emitted=50 identical_compare=50 differ_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0
```

## 8. Tests (verbatim)

```console
$ cargo test --offline --lib arith
test result: ok. 350 passed; 0 failed; 0 ignored; 0 measured; 628 filtered out

$ cargo test --offline --lib constructive_shape_tests
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 957 filtered out

$ cargo test --offline --test evidence_lifecycle
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test tools_arith_derive
test result: ok. 176 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test xcii596_windows_entry
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.16s   rc=0
```

Adjacent suites that exercise the object/exit/dispatch surface (all pass):

```console
$ cargo test --offline --test tools_derive
 test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
$ cargo test --offline --test structure_dispatch
 test result: ok. 33 passed; 0 failed; 5 ignored; 0 measured; 0 filtered out
$ cargo test --offline --test xcii133_exit_mapping
 test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

## 9. Coverage

- **272 / 898 accepted** (ARM 128 / 463; x86 144 / 435), 0 failures, 626
  unsupported — **30.29 %**. **Unchanged**: no row closed.
- The eight targets remain `unsupported`; the entry-boundary defect is fixed,
  and their residual is now the honest classifier gap of §3.1.

## 10. Exposure disclosure

The brief describes the eight as "development-exposed (disclosed allow-list)".
The tree disagrees: none of the eight appears in
`research/axis-a/disclosed-development-allowlist.json` (which lists 69 held-out
`25519`/`secp256k1`/`p256k1`/`sm2` tasks, no `WINDOWS` entry). They are ordinary
benchmark rows, not held-out markers, so no `--develop` is applied. This is
moot for the outcome: no target emitted, no sealed claim is made, and no row was
admitted.

## 11. What was touched and reproduction

Tracked writes:

- `src/tools/emit.rs` — `declared_windows_base` + the `_windows` object
  resolution in `build_x86_with_spec`.
- `tests/xcii596_windows_entry.rs` — new (4 tests).
- `research/axis-a/current-emission.csv` — metadata-only refresh (source id +
  revision across 272 rows; 0 emitted byte or match changes).

Not touched: `TODO.md`, `research/sealed/**`, `.bench/s2n-bignum/**` (read
only), `.bench/ml_files/**`, `setup.ml`; no `README.md`, ledger, constants,
coverage row, or `evidence-dimensions.csv` (refresh was `changed 0`). No commit,
branch switch, or tag.

```sh
cd /mnt/1tb_kingston/Tekmerion
free -g
cargo build --offline --release --bin emit --bin emit_x86        # under tools/cap.sh 12G
cargo test --offline --test xcii596_windows_entry
# re-emit each of the eight (census object is the System V .o; the emitter
# redirects to the declared .obj and refuses at mod-condsub-x86-chain-form):
target/release/emit_x86 --task <TASK> --mode answer --out <OUT> \
  --object <sibling>.o --query <QUERY>
python3 tools/emission_census.py --tasks-file /tmp/xcii596-tasks.txt \
  --spent-manifest .bench/xcii558/spent-arm-demont.json \
  --spent-manifest research/axis-a/disclosed-development-allowlist.json \
  --out research/axis-a/current-emission.csv
python3 .bench/xcii596/nonreg_all.py
bash .bench/xcii570/sweep_debug.sh .bench/xcii596/sweep .bench/xcii464/answer
```
