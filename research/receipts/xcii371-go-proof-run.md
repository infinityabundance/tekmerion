# XCII.371 — T11.64.5: the frozen-engine run against the Go `addMulVVW1024` r2 statement

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`. Freeze commit `2ef46a87e23c11d3f8bc5fffc827685db22ef5f0`
  (XCII.370, `T11.64.5a`).
- **Task:** T11.64.5. Run the **newly minted, authenticated** freeze against the r2 statement,
  generic AMD64 path first. This receipt continues XCII.369
  (`research/receipts/xcii369-go-proof-attempt.md`), which is left unchanged; that receipt
  recorded the stale-freeze blocker, and this one records what happened once the freeze was
  replaced.
- **Result in one line:** the re-freeze is valid
  (`frozen_authenticity yes=21 no=0 unknown=0 overall=yes`), but the frozen release emitter
  **cannot consume the r2 statement**: it refuses at the query parser with
  `query does not start with a universal quantifier`. No candidate was emitted, so
  `tools/sealed_capture.sh` was not run and no HOL process was started. Emitting a candidate
  needs a `src/**` parser/route change, which would invalidate the freeze and restart the
  experiment, so the run stops here as the brief requires.

## 1. Resource preconditions

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          24          61           0          38         100
Swap:            125          38          86
```

`df -h /mnt/1tb_kingston` reported 115 GB available. The emitter step allocates no GB; no
proof build was started.

## 2. Freeze verification immediately before the run

```console
$ python3 tools/evidence_dimensions.py --verify-authenticity research/sealed/frozen.json \
    --inventory-policy relative-to-recorded-inventory --require-inventory-policy
frozen_authenticity yes=21 no=0 unknown=0 overall=yes
inventory_policy relative-to-recorded-inventory
inventory_scope validating every artifact in the recorded inventory authenticates those artifacts; it is not proof that every required artifact was listed. The result is relative to the recorded inventory, not exhaustive closure.
RC=0
```

The check passes after the XCII.370 commit; none of the pinned artifacts moved with that
commit (it touched only `research/sealed/` and a receipt). The descriptor in force:

```console
$ sha256sum research/sealed/frozen.json
2ca89b1ce6d402937d997df9e38b71e0fc1c2d15d86b61ed0ca99aba808f4d8c  research/sealed/frozen.json
```

`target/release/freeze verify --manifest research/sealed/frozen.json --runtime` is **not** the
consumer of this descriptor: it owns schema `tekmerion-freeze-closure/1` and refuses
`sealed-engine-freeze/v1` with `REFUSED: freeze manifest has unknown key "cargo_lock"` (rc=2).
That schema mismatch is recorded in XCII.370; the consumer named by the task,
`tools/evidence_dimensions.py`, is the check above and it passes.

## 3. Frozen inputs and binary

```console
$ sha256sum target/release/emit_x86
51de3fcd03d0df69fa1fe56346038437d9f4422d3e24f071fd32a8b41364b9f7  target/release/emit_x86
$ sha256sum research/specs/go-addmulvvw-statement-r2.txt
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
$ sha256sum .bench/goasm-upstream/go_addmulvvw1024_mc.o
bf87909be4523dd41774132aed710c1902d571dadc3c07716cd6de23ab15f356  .bench/goasm-upstream/go_addmulvvw1024_mc.o
```

The emitter is the release binary pinned by the new descriptor (`emit_x86`, `51de3fcd…`);
`target/debug` was not used. The statement and object digests are the ones the brief names.

## 4. Emitter invocation and verbatim refusal

Object-driven mode, deferred operation from the `x86.*` task id (XCII.342):

```console
$ target/release/emit_x86 \
    --object .bench/goasm-upstream/go_addmulvvw1024_mc.o \
    --query research/specs/go-addmulvvw-statement-r2.txt \
    --theorem GO_ADDMULVVW1024_CORRECT \
    --task x86.go_addmulvvw1024.GO_ADDMULVVW1024_CORRECT \
    --mode answer \
    --out .bench/xcii371/goaddmul/generic.answer
ROUTE_REASON reason=deferred-op task=x86.go_addmulvvw1024.GO_ADDMULVVW1024_CORRECT
query does not start with a universal quantifier
RC=1
```

The same refusal with an explicit operation token, and with no task id:

```console
$ target/release/emit_x86 \
    --object .bench/goasm-upstream/go_addmulvvw1024_mc.o \
    --query research/specs/go-addmulvvw-statement-r2.txt \
    --theorem GO_ADDMULVVW1024_CORRECT --op madd --mode answer \
    --out .bench/xcii371/goaddmul/generic-op.answer
query does not start with a universal quantifier
RC=1
```

**No candidate was produced.** `.bench/xcii371/goaddmul/` exists but contains no answer file;
there is therefore no candidate path and no candidate digest.

## 5. Why the emitter cannot read the r2 statement

`parse_spec` (`src/tools/emit.rs:976`) unquotes the leading/trailing backtick and then
requires a plain binder run:

```rust
let rest = rest.strip_prefix('!')...;
let run_bytes = rest.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b' ')
```

The r2 statement binds typed variables:

```text
`!z x yv pc sadr stk ra X Z (zi:num->num) (xi:num->num) (PRE:x86state->bool) (POST:x86state->bool).
```

The scan stops at the first `(`, so the token after the binder run is not `.` and the parser
errors. `parse_short_spec` has the identical run-then-`.` check, so it also returns `None`.
The statement is a *whole-body* specification: it quantifies `PRE` and `POST` separately
(`!s. PRE s <=> …`, `!s'. POST s' <=> …`) and closes with **two** `ensures x86` conjuncts
(the ADX and generic branches) over shared `PRE`/`POST`. The emitter's spec dialect is the
s2n-bignum per-routine form (`!k z n pc. … ensures x86 (\s. …) (\s. …)`, seen in the
`parse_short_spec` unit tests at `src/tools/emit.rs:32333`), not this form.

Two controls confirm the diagnosis is structural, not an r2 defect and not a CLI-shape
mistake:

```console
$ target/release/emit_x86 --object .bench/goasm-upstream/go_addmulvvw1024_mc.o \
    --query research/specs/go-addmulvvw-statement.txt \
    --theorem GO_ADDMULVVW1024_CORRECT --op madd --mode answer \
    --out .bench/xcii371/goaddmul/old.answer
query does not start with a universal quantifier
RC=1
```

The historical statement fails identically. As a **diagnostic only** (written to `/tmp`, not
used as a candidate, not bound to anything), removing just the four typed binder groups gets
past that check and fails on the next dialect difference:

```console
$ target/release/emit_x86 --object .bench/goasm-upstream/go_addmulvvw1024_mc.o \
    --query /tmp/go-r2-nobinders.txt --theorem GO_ADDMULVVW1024_CORRECT \
    --op madd --mode answer --out /tmp/go-r2-nobinders.answer
cannot find nonoverlapping shape in query
RC=1
```

So the gap is the whole-body/two-branch specification dialect itself, not one stray token.
There is no Go route in the engine: `grep -rn "addmul" src/` finds nothing, and the emitter
exposes no Go-specific flag or environment variable. Emitting the generic-path candidate
would require a `src/**` change (parse typed binders and quantified `PRE`/`POST`, and handle
the two `ensures x86` conjuncts, or add a dedicated Go route). The brief forbids `src/**`
edits after the freeze, and such an edit invalidates the freeze and restarts the experiment.
This is the stop point.

## 6. Sealed capture and verdict

`tools/sealed_capture.sh` was **not** invoked. Its `--answer` input does not exist, and
running it without a candidate would only re-derive the expected statement, not prove one.
Consequently:

- no sealed-capture transcript and no transcript tail;
- no adjudicator `CheckedVerdict`, no `hyp`, no `axiom_mask`, no conclusion digest;
- no first open goal and no failing tactic, because no proof was attempted;
- no HOL process was started, and none is running.

## 7. Honest scope

This run is development-exposed: the r2 statement, the Go object and the surrounding gate
work were all built here, and any closure would be a transfer demonstration, not a blind
prospective result. This particular run establishes no closure and no non-closure of
`GO_ADDMULVVW1024_CORRECT`: it establishes that the frozen release emitter cannot parse the
standalone statement at all. That is an engine-interface fact, not a mathematical result. Go
is not one of the 898 benchmark targets, and nothing here changes a published count.

The blocker is narrower than XCII.369's: the freeze is now authentic and records bytes that
do contain `range_engine.rs`. What remains is that the *emitter's query parser* was never
given the Go whole-body dialect. Resolving it needs a source change and a fresh freeze; until
then T11.64.5 stays blocked.
