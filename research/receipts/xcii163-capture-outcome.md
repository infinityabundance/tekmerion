# XCII.163 — the capture harness is a strict adjudicator (T11.30.1–T11.30.3)

Commit: `staging` (the commit that adds this receipt; see `git log -1 --format=%H`).
Branch: `staging`. No branch was created. Ledger untouched: `research/axis-a/evidence-keys.csv`
has **253** data rows (`tail -n +2 research/axis-a/evidence-keys.csv | wc -l` → `253`) and is not
modified.

The objective was to make `tools/capture_emitted.sh` a strict adjudicator: a typed outcome that
fails closed, a whole-context key on every record, and validation of the final structured tactic
for both accumulate forms immediately before serialisation.

## 1. Resources

`free -g` before any run (recorded first, per AGENTS.md §7a):

```
              total        used        free      shared  buff/cache   available
Mem:             125         123           0           0           2           1
Swap:            125          75          49
```

Available memory was **1 GB** at intake. The brief's formula gives
`cap = 3G` when available `< 9G`. The first test-profile build was run under
`tools/cap.sh 3G` and **the cap fired**: `rustc-LLVM ERROR: out of memory` while compiling the
library (`cap.sh: group=3707647 rc=101 sampled_group_peak_rss_kb=2286088
max_process_vmhwm_kb=2257756`). This is recorded as a capped result, not a silent retry.

Memory recovered as other work drained; the rebuild was run when `free -g` reported
`available = 35 GB`. The formula at that point gives `min(12G, 35/3) = 11G`, so every
subsequent `cargo` run used `tools/cap.sh 11G`, one process at a time, `--test-threads=1`.
`free -g` at the final test run:

```
              total        used        free      shared  buff/cache   available
Mem:             125          87          32           0           6          38
Swap:            125         123           1
```

No HOL Light proof was run. The work is a classifier, a parser and their tests; the anchors were
re-emitted with the existing live identity guard (section 6), not re-proved.

## 2. What changed

| file | change |
|---|---|
| `src/bin/capture_outcome.rs` (new, 585 lines) | typed outcome classifier, context-key mode, fail-closed rules, usage |
| `tests/capture_outcome.rs` (new, 318 lines) | the six required tests (five CLI tests, one parser test) |
| `tools/capture_emitted.sh` | shell out to `capture_outcome`; build the context manifests; exit with the typed status |
| `src/tools/emit.rs` | parse/validate both `*_ACCSTEPS_TAC` and `*_ACCSIM_TAC`; validate `info.tactic` immediately before `write_outputs` |
| `TODO.md`, `CHANGELOG.md` | T11.30.1–T11.30.3 and the `[Unreleased]` entry |

`git diff --stat` for the tracked files:

```
 CHANGELOG.md             |  24 ++++++++++++
 TODO.md                  |  31 ++++++++++++++--
 src/tools/emit.rs        | 134 +++++++++++++++++++++++++++++++++++++++++++++++++------------------
 tools/capture_emitted.sh | 111 ++++++++++++++++++++++++++++++++++++++++++++++++-------
 4 files changed, 248 insertions(+), 52 deletions(-)
```

`src/tools/emit.rs` was restored to `HEAD` and patched with an exact-string script
(`.bench/patch_emit.py`) after an editor format pass inflated the diff; the committed diff is the
98-insertion/36-deletion change shown above.

## 3. Entailment rules (T11.30.1)

`src/bin/capture_outcome.rs` implements:

```
Closed(CheckedTheoremId)
Residual(snapshot)
TacticFailed(reason)
ProcessFailed(reason)
Unobservable(reason)
```

The rules, in the order the classifier applies them:

1. **`ProcessFailed` first.** A non-zero capture exit is `ProcessFailed`; it never produces a
   residual or a close. (A legitimate verdict cannot rescue a crashed process; `adjudicate` already
   refuses this case too.)
2. **`TacticFailed` next.** The marker `===TACTIC EXCEPTION===` means the tactic raised. The reason
   is copied from the next line; there is no residual count on a tactic failure.
3. **`Closed` is two facts, not one.** It requires
   * a structured `===VERDICT=== status=checked theorem=<name>` line in the capture transcript,
   * an `adjudicate` run with exit `0`, and
   * an adjudicator log that carries `CheckedVerdict … theorem=<same name>` and no `Rejection`.
   A checked verdict without adjudication is `Unobservable` ("closed capture claim was not
   adjudicated"); a failed or mismatched adjudication is `Unobservable`, never `Closed`.
4. **An empty-goal print is `Residual`.** `===CLOSED===`, `No subgoals`, or an empty
   `===RESIDUAL===` block with no verdict is `Residual` with `subgoals = 0` and
   `"verified_close": false`. An empty goal stack is a diagnostic, not an acceptance.
5. **Unreadable is `Unobservable`.** No residual block and no verdict, a malformed verdict, a
   contradictory verdict-plus-goals capture, or a non-empty block with no goal count is
   `Unobservable`, never zero.

The process exit status is `0` only for `Closed`; `Residual`/`TacticFailed`/`ProcessFailed`/
`Unobservable` map to `20/21/22/23`. `tools/capture_emitted.sh` now executes this binary and
`exit "$outcome_rc"`, so the wrapper cannot return success unless the outcome is `Closed`. The old
tail (`EMITTED_SUBGOALS=<n>` after any parseable line, then `exit 0`) is removed.

The wrapper can run the adjudicator when `===VERDICT===` is present and the independently prepared
`--conclusion-sha256`/`--object-sha256` are supplied; it then passes `--adjudicate-exit` and
`--adjudicator-log` to the classifier. Without them a verdict-bearing capture is `Unobservable`
(fail closed). The emitted-capture flow normally carries no verdict and leaves a residual, so this
is not exercised by a live HOL run here.

## 4. Context key (T11.30.2)

Every `Closed`/`Residual` record carries `key`, and a missing or non-hex `--key` is a usage error.
The canonical encoding (documented in the binary and below) is:

```
domain = "tekmerion.capture.context.v1"

K = SHA256(
    u64be(len(domain)) || domain
    || u64be(len("binary"))        || "binary"        || u64be(len(B)) || B
    || u64be(len("specification")) || "specification" || u64be(len(S)) || S
    || u64be(len("candidate"))     || "candidate"     || u64be(len(C)) || C
    || u64be(len("library"))       || "library"       || u64be(len(L)) || L
    || u64be(len("kernel"))        || "kernel"        || u64be(len(Kn))|| Kn
    || u64be(len("compiler"))      || "compiler"      || u64be(len(Cp))|| Cp
)
```

Both the label and the bytes are length-prefixed, and the order is fixed, so moving a byte between
components (or between a label and its payload) changes `K`. `context-key` hashes the six files the
caller names. `tools/capture_emitted.sh` builds deterministic manifests instead of hashing
directories:

* `library` = `sha256sum` of `x25_prelude_<arch>.cmx`, `x25_defs.cmx`, and each `--lemmas` file,
  sorted with `LC_ALL=C`;
* `kernel` = `sha256sum` of `$H/hol.sh`, `$H/hol_lib.cmxa`, `$H/hol_lib.cmi`, sorted;
* `compiler` = `sha256sum` of `$B/ocamlopt.byte` plus its `-version`.

and prints `CAPTURE_CONTEXT_KEY=$K` before the kernel run.

## 5. Both accumulate forms (T11.30.3)

`emitted_accumulate_calls` now scans for both `ACCSTEPS_TAC` and `ACCSIM_TAC` suffixes. The
upstream signature for both is `<tactic> <exec> <anums> <snums>`, so the parser accepts:

* `<anums>` = `[<steps>]` (a step list), or `(<lo>--<hi>)` (a real accumulate range, expanded to
  every named step);
* `<snums>` = the real `(<lo>--<hi>)` execution interval (recorded in
  `EmittedAccumulate::interval`).

Missing constants, unterminated lists, non-numeric steps, and a missing/non-numeric/`0`/reversed
interval are refused. `emit_arm` and `emit_x86` call `emitted_accumulate_calls(&info.tactic)`
immediately before `write_outputs`, i.e. on the structured tactic that is serialised, not on the
diagnostic `message` echo. The madd-specific decoded-set contract
(`check_rendered_accumulate`) now sees `ACCSIM_TAC` calls as well.

## 6. Tests

`tests/capture_outcome.rs` drives the real binary (`CARGO_BIN_EXE_capture_outcome`) and the library
parser:

```
running 6 tests
test a_closed_outcome_requires_adjudication ... ok
test a_nonzero_capture_exit_is_process_failed_not_residual ... ok
test a_tactic_exception_is_tactic_failed ... ok
test an_accsim_call_is_validated_like_accsteps ... ok
test an_empty_goal_print_alone_is_residual_not_closed ... ok
test the_context_key_binds_all_six_components ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=3738313 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

The binary's own unit tests also run (`cargo test` output, line 477 of the full log):
`a_nonzero_exit_is_process_failed_even_with_a_residual`, `a_tactic_exception_is_tactic_failed`,
`an_empty_goal_print_is_a_zero_residual_not_a_close`,
`a_checked_verdict_needs_an_admitted_adjudication`, `every_residual_record_carries_the_key`,
`the_key_is_length_prefixed_and_order_fixed`.

### Anchors (byte-identical)

The live identity guard was run restricted to the six published anchors with a dump directory:

```
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
TEKMERION_XCII30_DUMP=.bench/xcii163/anchors \
  cargo test --offline --test xcii30_identity live_answers_match_the_audit_identities -- --test-threads=1
...
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 1.44s
```

`sha256sum` of the emitted bytes:

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt      376129 B
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt      376644 B
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt      372319 B
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt      376452 B
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt 373177 B
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt 377206 B
```

The same six digests are in `research/receipts/xcii22-provenance-audit.json`; the live guard asserts
them, so this is a re-emission check, not a copy of the receipt.

### Full suite and clippy

`cargo test --offline -- --test-threads=1` under `tools/cap.sh 11G`:

```
106 test-result blocks; passed=1277 failed=0 ignored=7
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.10s
cap.sh: group=3734670 rc=0 sampled_group_peak_rss_kb=265320 max_process_vmhwm_kb=235364
```

`cargo clippy --offline --all-targets -- -D warnings` under `tools/cap.sh 11G`:

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.10s
cap.sh: group=3738137 rc=0 sampled_group_peak_rss_kb=48540 max_process_vmhwm_kb=27632
```

## 7. Honest limits

* **No live HOL capture was run.** The five entailment tests use synthetic transcripts; the parser
  test uses rendered tactic strings. This is deliberate: the six deliverables are classification
  and validation units, and a proof build is not needed to establish them. The classifier was
  driven by the real compiled binary, not a mock.
* **`capture_emitted.sh` was syntax-checked (`bash -n`), not run end to end.** Its new tail is the
  binary call; the binary is tested directly. A live run would need the stamp3 kernel and an
  emitted tactic, and would still normally produce `Residual` (T11.29.2: the emitted artifact does
  not close).
* **The `Closed` path is opt-in in the wrapper.** The emitted-capture transcript carries no
  structured verdict, so the wrapper cannot close it today. If a future capture does carry a
  verdict, the wrapper only closes it when the caller also supplies the independently prepared
  conclusion/object digests; otherwise the outcome is `Unobservable`. This is the intended
  fail-closed behaviour, not an unverified claim of closure.
* **The 3G cap fired on the first test-profile build** (LLVM OOM). It was recorded, not treated as
  a retry loop; the rebuild used the formula's cap at the recovered available memory (11G).
* **Ledger.** No ledger/aggregate file was touched. `evidence-keys.csv` remains 253 data rows.

## 8. Reproduction

```
# the six required tests
tools/cap.sh 11G -- cargo test --offline --test capture_outcome -- --test-threads=1

# both accumulate forms, parsed and validated
tools/cap.sh 11G -- cargo test --offline --test capture_outcome an_accsim_call_is_validated_like_accsteps

# whole-context key
target/debug/capture_outcome context-key --binary … --specification … --candidate … \
  --library … --kernel … --compiler …

# anchors (writes the emitted bytes; digests listed above)
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
TEKMERION_XCII30_DUMP=.bench/xcii163/anchors \
  tools/cap.sh 11G -- cargo test --offline --test xcii30_identity live_answers_match_the_audit_identities -- --test-threads=1

# whole suite and lint
tools/cap.sh 11G -- cargo test --offline -- --test-threads=1
tools/cap.sh 11G -- cargo clippy --offline --all-targets -- -D warnings
```
