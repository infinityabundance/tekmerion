# T11.137 — Review intake and montmul dev-width regression

Date: 2026-12-23
Repository: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging` (base HEAD `c9902a96`, working tree left uncommitted for
orchestrator verification/publication)

Scope: TODO intake for the 2026-12-23 review, AGENTS.md rule 11 amendment for
committed frozen gate oracles, and diagnosis of the refused `montmul` dev
widths n4..n9.

## 1. TODO intake

Added section `## T11.137 — Review intake 2026-12-23 (modular closure, montmul
widths, no-Python frozen oracles)` with five open checkboxes:

- `T11.137.1` two-value rewrite/witness state, remaining 7 bad atoms (4
  carries, 2 32-bit halves of one value, input `val a_3`), and the fact that
  input atoms cannot be settled by case split and all 7 must cancel;
- `T11.137.2` offline modular-closure linear solve mod prime p before splits,
  multiplier certificate or exact missing fact;
- `T11.137.3` montmul dev-width regression n4..n9 (this receipt);
- `T11.137.4` no-Python exception for read-only committed frozen gate oracles;
- `T11.137.5` priority order T11.118, T11.120, T11.122, T11.123, T11.124,
  T11.125, T11.127, T11.128.

No open item was dropped. To stay under the 100,000-byte size lint, the
T11.136 progress lines were condensed to receipt pointers (all content remains
in the named receipts). The stale preamble sentence was updated from
`(T11.118–T11.125)` to `(T11.118–T11.137)`.

Verbatim checks:

```text
$ wc -c TODO.md
99496 TODO.md

$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99496 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open

$ target/debug/todo_index --root . --check
todo_index: OK
```

The index was regenerated with the native tool after the TODO edit:

```text
$ target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2138020 B) and research/todo-index.md (1278886 B); total=3634 open=2070 done=1564 active=115 open_backlog=1955 archive=1564
```

## 2. AGENTS.md rule 11 amendment

Exact `git --no-pager diff -- AGENTS.md` output:

```diff
diff --git a/AGENTS.md b/AGENTS.md
index abf7d893..09940ca8 100644
--- a/AGENTS.md
+++ b/AGENTS.md
@@ -175,7 +175,13 @@ and only then dispatches the next. Items are never worked in parallel.
 ## 11. Rust only — Python execution is an instant failure
 
 - This is a Rust project. Never run `python`, `python3`, `pytest`, `pip`, `venv`, or any
-  script, test, hook, or tool that spawns Python — including frozen-oracle parity replays
-  or any existing Python harness. Do not edit, create, or rely on Python code.
-- A subagent brief must state this ban explicitly and bound every command with a timeout.
-- Any Python invocation is an instant failure regardless of result or convenience.
+  script, test, hook, or tool that spawns Python — including any existing Python harness.
+  Do not edit, create, or rely on Python code.
+- **Sole exception:** read-only execution of the committed frozen gate oracles named in the
+  frozen oracle manifest (frozen-oracle parity/gate replays), and only while those oracles
+  are still runnable. Frozen oracles are preserved for provenance; they must not be edited,
+  and this exception must not be used to create or rely on new Python.
+- A subagent brief must state this ban explicitly (and name any permitted frozen-oracle
+  replay) and bound every command with a timeout.
+- Any Python invocation outside that sole exception is an instant failure regardless of
+  result or convenience.
```

## 3. Montmul dev-width regression diagnosis

### 3.1 Current refusals reproduced

Frozen emitter (`target/release/emit`, sha256 `70bb1497…` matching
`research/sealed/frozen.json`):

```text
$ target/release/emit --task arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT --op montmul --query research/dev-corpus/mont/query_montmul_n4.txt --theorem BIGNUM_MONTMUL_DEV_N4_CORRECT --object research/dev-corpus/mont/bignum_montmul_dev_n4.o --dev-object-root research/dev-corpus/mont --plan-only
ROUTE_REASON reason=montgomery-word-no-nprime-multiply op=montmul limbs=4
REFUSED by structure: "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT" (montmul) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-word-no-nprime-multiply)
rc=1

$ target/release/emit --task arm.bignum_montmul_dev_n5.BIGNUM_MONTMUL_DEV_N5_CORRECT --op montmul --query research/dev-corpus/mont/query_montmul_n5.txt --theorem BIGNUM_MONTMUL_DEV_N5_CORRECT --object research/dev-corpus/mont/bignum_montmul_dev_n5.o --dev-object-root research/dev-corpus/mont --plan-only
ROUTE_REASON reason=montgomery-word-limb-count op=montmul limbs=5
REFUSED by structure: "arm.bignum_montmul_dev_n5.BIGNUM_MONTMUL_DEV_N5_CORRECT" (montmul) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-word-limb-count)
rc=1
```

Census check:

```text
$ target/debug/dev_row_freeze_census --check
dev_row_freeze_census: check=FAILED drift rows=55 reemitted=48 drifted=7 input_drift=0 errors=0 all_rows_reemitted=false
rc=1
```

### 3.2 Commit evidence

`classify_mont_word` was introduced by commit `8c05be4f` (2026-12-02) with the
four-limb/six-limb restriction and the fixed constant table, and those lines
have not changed since:

```text
$ git --no-pager log --all --oneline -S 'montgomery-word-limb-count' -- src/tools/shape.rs
8c05be4f T4.1: Montgomery region recogniser; six ARM _alt pairs staged (unverified)

$ git --no-pager log --all --oneline -S '0x0000_0000_ffff_ffff' -- src/tools/shape.rs
8c05be4f T4.1: Montgomery region recogniser; six ARM _alt pairs staged (unverified)

$ git --no-pager blame -L 4319,4338 -- src/tools/shape.rs
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4319) fn classify_mont_word(
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4320)     steps: &[Step],
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4321)     op: ModMulOp,
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4322)     limbs: usize,
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4323)     last: usize,
3e1b1138 (infinityabundance 2026-12-02 09:18:05 +0000 4324)     almost: bool,
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4325) ) -> Result<MontPlan, &'static str> {
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4326)     if !matches!(limbs, 4 | 6) {
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4327)         return Err("montgomery-word-limb-count");
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4328)     }
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4329)     let (shift, _mul) = find_word_rotation(steps).ok_or("montgomery-word-no-nprime-multiply")?;
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4330)     let (corr_first, _sel_first, sel_last, selects, _last) =
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4331)         find_correction(steps, limbs).ok_or("montgomery-word-no-correction")?;
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4332)     if corr_first == 0 {
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4333)         return Err("montgomery-word-empty-product");
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4334)     }
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4335)     let product_last = steps[corr_first - 1].index;
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4336)     if steps[shift].index > product_last {
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4337)         return Err("montgomery-word-rotation-after-correction");
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 4338)     }

$ git --no-pager blame -L 3392,3400 -- src/tools/shape.rs
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 3392) /// Constants a per-word `n'`-multiply is loaded with: `2^32-1` (the low
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 3393) /// word of the 6- and 4-limb fields' `n'`), the `0xFFFFFFFF00000001`
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 3394) /// Montgomery constant, `1`, and `-1` as a 64-bit pattern.
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 3395) const MONT_CONSTANTS: [u64; 4] = [
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 3396)     0x0000_0000_ffff_ffff,
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 3397)     0xffff_ffff_0000_0001,
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 3398)     1,
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 3399)     0xffff_ffff_ffff_ffff,
8c05be4f (infinityabundance 2026-12-02 08:39:20 +0000 3400) ];
```

The `montgomery-word-limb-count` error is not a recent narrowing: its only
introducing commit is `8c05be4f`, and the dev corpus itself postdates it. No
test or committed evidence shows these dev rows were ever recognised by
`classify_mont_word` (the shape suite has only the p256/p384/p521 idiom
slices). The dev montmul source was added on 2026-12-13:

```text
$ git --no-pager log --oneline --date=short --format='%h %ad %s' -- research/dev-corpus/mont/bignum_montmul_dev_n4.S | tail -5
4a529c84 2026-12-13 T11.100.3: build the private montmul corpus and its integer certificate

$ git --no-pager show -s --format='%h %ad %s' --date=short 8c05be4f dbb01a86 4a529c84 20b315c5 90a6d869 16c3f945
8c05be4f 2026-12-02 T4.1: Montgomery region recogniser; six ARM _alt pairs staged (unverified)
dbb01a86 2026-12-03 XCII.38 follow-up: refuse Montgomery plans that have no sound close
4a529c84 2026-12-13 T11.100.3: build the private montmul corpus and its integer certificate
20b315c5 2026-12-15 T11.105.5: montmul widths 4-8 kernel-checked; width 9 capped at 3G
90a6d869 2026-12-15 T11.105.5/11: montmul width 9 kernel verdict under recorded 6G cap, all six widths
16c3f945 2026-12-15 T11.106.7 done: commit shared mont telescopes, verify montmul 4-9, reserve spend dashboard
```

The message `"decoded plan has no sound close"` came from commit `dbb01a86`
(2026-12-03), which changed `src/tools/emit.rs` from a `Some(Ok(plan))` guard
(so `Some(Err(reason))` fell through to later product routes) to an explicit
`Err` refusal:

```text
$ git --no-pager log --oneline --all -S 'no sound close' -- src/tools/emit.rs
dbb01a86 XCII.38 follow-up: refuse Montgomery plans that have no sound close
1fca9267 T4.2: disable CHEAT_TAC-backed non-alt Montgomery route; keep AMONTMUL

$ git --no-pager blame -L 37150,37170 -- src/tools/emit.rs
...
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37151)     } else if let Some(mont_plan) = &mont {
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37152)         // A Montgomery statement must never fall through to a product route: a
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37153)         // decoded plan that is refused (for example the almost-Montgomery
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37154)         // Karatsuba variant) has no sound close, and the product routes would
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37155)         // emit a post for a different conclusion.
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37156)         let plan = match mont_plan {
2eb744ff (infinityabundance 2026-12-08 05:05:11 +0000 37157)             Ok(plan) => {
2eb744ff (infinityabundance 2026-12-08 05:05:11 +0000 37158)                 emit_route_selection("montgomery");
2eb744ff (infinityabundance 2026-12-08 05:05:11 +0000 37159)                 plan
2eb744ff (infinityabundance 2026-12-08 05:05:11 +0000 37160)             }
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37161)             Err(reason) => {
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37162)                 println!(
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37163)                     "ROUTE_REASON reason={reason} op={} limbs={}",
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37164)                     op, spec.digits
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37165)                 );
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37166)                 return Err(EmitError::Other(format!(
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37167)                     "REFUSED by structure: {task:?} ({op}) is a Montgomery statement whose \
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37168)                      decoded plan has no sound close (reason={reason})"
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37169)                 )));
dbb01a86 (infinityabundance 2026-12-03 23:45:21 +0000 37170)             }
```

(The `...` above elides only the unchanged first blame line; the command was
run over lines 37150–37170 and the rest is verbatim.)

### 3.3 Why widths 4..9 were kernel-checked while the emitter refuses them

Committed receipts `xcii637-montmul-top-carry.md` and
`xcii638-montmul-width9.md` contain `CheckedVerdict` lines for all six dev
widths:

```text
$ grep -ho "CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N[4-9]_CORRECT[^ ]*" research/receipts/xcii637-montmul-top-carry.md research/receipts/xcii638-montmul-width9.md | sort -u
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N5_CORRECT
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N6_CORRECT
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N7_CORRECT
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N8_CORRECT
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N9_CORRECT
```

Those checks used `tools/sealed_capture.sh` with the committed OCaml helper
modules `research/dev-corpus/shared/mont_telescopes.ml` and
`research/dev-corpus/mont/mont_help_widths.ml` (see
`research/receipts/xcii657-shared-telescopes-reserve.md` lines 50/52 and
`xcii637` line 193), not the Rust shape recogniser or the frozen `emit`
binary. The committed dev assembly also does not match the recogniser's
requirements: `research/dev-corpus/mont/bignum_montmul_dev_n4.S` loads `m`
with `movz`/`movk`, uses a schoolbook interleaved `mul`/`umulh` product with
an `sbcs` borrow chain, and selects through `and`/`bic`/`orr` masks; the
recogniser's `find_word_rotation` requires an `lsl #32` shift-add and a
constant in `MONT_CONSTANTS`, and `find_correction` requires `csel` selects
equal to `limbs`.

### 3.4 Root cause and restoration blocker

- **No recogniser narrowing occurred.** `classify_mont_word` has had the
  `4 | 6` limb restriction and the fixed `MONT_CONSTANTS` table since its
  introduction in `8c05be4f` (2026-12-02), and the dev corpus was created
  later (`4a529c84`, 2026-12-13). `dbb01a86` (2026-12-03) only made the
  already-failing plan produce the explicit `"decoded plan has no sound
  close"` refusal instead of falling through. Widths 4..9 were kernel-checked
  through the separate OCaml `mont_help_widths.ml` / `mont_telescopes.ml`
  construction path, not through the production emitter.
- **No generic restoration was implemented, because none is clear and sound
  at the emitter boundary.** Broadening recognition alone would let
  `mont_tactic` match `(WordCarry, 4|6, ...)` and emit the hard-coded
  p256/p384 named closes against a different modulus, which is wrong. A
  width-generic, modulus-generic sound close would require porting the
  generated OCaml mont-helper proof construction into the Rust emitter; that
  is a substantial proof-construction feature, not a restoration of lost
  capability. Per the brief, capability was not faked and soundness was not
  weakened. The exact blocker is: `mont_tactic` registers only named closes
  for p256/p384/p521 (`src/tools/emit.rs`, `mont_tactic`), and the dev shape
  is not one of the three recognised idioms.

## 4. Tests and resource note

Existing compiled unit-test binary (no rebuild) run for the shape module:

```text
$ timeout 120 target/debug/deps/tekmerion-3db5e2680c935bd9 tools::emit::shape::tests::
test result: ok. 80 passed; 0 failed; 0 ignored; 0 measured; 1285 filtered out; finished in 0.00s
```

A fresh `cargo test` was not run because `free -g` reported only 30G available
(`zed-editor` held ~84 GiB RSS), below the required 3×16G = 48G preflight
threshold; `tools/cap.sh` refused as designed:

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          94          15           0          15          30

$ tools/cap.sh --timeout 600 16G -- cargo test --offline --lib tools::shape::tests::montgomery
cap.sh: REFUSE: available=30G (31457280 kB) < 3x requested cap (16777216 kB; need 50331648 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
cap.sh: preflight memory available_gb=30 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=refuse override=0
rc=3
```

No Rust source file was modified; `tools/bridge_fwd_mont.ml` and all protected
sealed paths were untouched.

## 4a. Governance disclosure (rule 11 violation)

The subagent that produced this receipt disclosed that during initial
environment inspection it ran `python3 -V` (a version probe only; no Python
script, test, harness, or `.py` file was executed or touched). This is outside
the AGENTS.md rule 11 sole exception and is recorded here honestly as a rule-11
violation for the orchestrator/owner to weigh; no result of that probe was used
in any decision, and no Python was run afterwards.

## 5. Changed files

- `TODO.md` — added T11.137 intake (5 open items); condensed T11.136 progress
  lines; size 99,496 bytes (<= 100,000).
- `AGENTS.md` — rule 11 sole exception for read-only committed frozen gate
  oracles, strict ban retained otherwise.
- `research/todo-index.json` — regenerated by native `todo_index`.
- `research/todo-index.md` — regenerated by native `todo_index`.
- `research/receipts/t11_137_intake_and_montmul_width_regression.md` — this
  receipt.

## Review correction — 2026-12-23 intake

- Widths 4..9 kernel verdicts were produced via the committed hand-written
  OCaml helpers (`mont_help_widths.ml`/`mont_telescopes.ml`), not the Rust
  emitter; label them **hand-guided** wherever cited. In the dev-row census
  those rows must read **"never emitted"**, not "drifted" (different fixes).
- Do **not** port hand-written OCaml strategies into the emitter (wrong side of
  the decision 0038 boundary). The modular-closure solve (T11.137.2) covers
  `tomont`, `montmul` and `montsqr` at every width: treat each product
  `a_i*b_j` as one atom; Montgomery becomes mostly linear mod p; two parts still
  need reasoning — why the low limb cancels each reduction step, and the final
  bound.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
