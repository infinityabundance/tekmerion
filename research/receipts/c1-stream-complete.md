# Receipt — C1: the attempt stream now reports whether it is complete

- **Date:** 2026-11-30
- **Files changed:** `trace/exptrace_failure.ml`, `tests/write_through.rs`
- **Scope:** instrument honesty. This does **not** by itself close C1's "no sampling" clause;
  it makes that clause measurable and truthful.

## The defect

`stream_complete` was hardcoded `false` in two places:

- the `attempt_end` line (`"stream_complete":false`), and
- the manifest (`"retention": { "stream_complete": false, … }`, plus each channel's
  `"complete": false`).

The module's own documentation said the stream "sets `stream_complete = false` whenever anything
was dropped", which implies it should be `true` when nothing was dropped. As written, a lossless
run could never be identified, so C1's acceptance ("no sampling on this stream") could not be
stated or checked from the artefact.

## The fix

- `exptrace_attempt_end_line` computes `complete = (total_streamed = events)`: true exactly when
  every counted tactic/conversion event was written, i.e. nothing fell outside its wrapper's
  head/tail window and no success was suppressed by the cap. Completeness is a claim about
  **events**, not retained term text: an event whose term was dropped is still present in the
  stream.
- `exptrace_channel_manifest` now emits `"complete": (ch_streamed = ch_total)` per channel.
- The manifest's retention block computes the same global condition and the note now states both
  cases: when `stream_complete` is true the stream is the complete event log; when false it must
  not be presented as one.

## Tests

New: `tests/write_through.rs::attempt_stream_is_complete_when_nothing_dropped` runs a 3-event
attempt (two tactic events, one conversion event, one success per name) and asserts
`stream_complete == true` in the `attempt_end` line, in `retention.stream_complete`, and in both
channels' `complete`. The existing `attempt` and `scale` runs still assert `false`, because they
deliberately drop events (36 dropped; 199,680 suppressed successes).

```
$ tools/cap.sh --timeout 900 12G -- cargo test --offline --test write_through
running 3 tests
test attempt_stream_is_complete_when_nothing_dropped ... ok
test exptrace_failure_write_through_and_attempt_stream ... ok
test exptrace_conversion_retention_scale ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=2680263 rc=0 sampled_group_peak_rss_kb=111492 max_process_vmhwm_kb=129556
```

Full suite (same session):

```
$ tools/cap.sh --timeout 1500 12G -- cargo test --offline
```

Every test binary reported `test result: ok`; summed across the binaries and the 3 doc-tests the
run reports **318 passed, 0 failed**. `ocamlc` is 5.5.0, so the OCaml harness tests ran rather
than skipped.

## Scope and remaining work

**Validated in the real instrument.** The P1 runs (`research/receipts/p1-attempt-streams.md`) used
this committed `trace/exptrace_failure.ml` against `.bench/hol-light` and compiled cleanly; every
one of the three `attempt_end` lines carries a computed `"stream_complete":false`, not a literal.
So the change is exercised by real proofs, not only by the OCaml harness tests.

The production default still bounds the stream (first-64 + last-64 per wrapper, success cap 64)
for the C9 byte budget, so a large proof's stream is usually **not** complete. P1 showed that
raising `TEKMERION_SUCCESS_CAP` alone does not help — the first/last window and channel byte cap
still drop events — and a lossless stream is estimated at 2–3 GB per routine. Closing C1 needs a
recorded decision: raise the budget for a lossless pilot, or re-scope the clause to "no sampling
of failures, successes retained with exact accounting" (the C9 resolution). C1 therefore stays
`[~]`.
