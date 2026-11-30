# Receipt — P1: attempt-level tracing on three routines

- **Date:** 2026-11-30
- **Runner:** `tools/run_traces.sh` (patched mode, no `--inject`)
- **Architecture:** ARM, s2n-bignum at the pinned `.bench/s2n-bignum`
- **Direction:** each run under `tools/cap.sh --timeout 2400 12G`, strictly one at a time
- **Raw scratch:** `.bench/p1/` (git-ignored); `SUMMARY.txt` there is the sub-agent's log.
  Every number below was re-read from the stream and manifest files in this session.

## Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          23          89           0          10         101
Swap:            125          18         107
```

101 GB available, above the 40 GB floor. `pgrep` for a live `ocaml-hol` returned nothing before
each run. `cap.sh` reported `rc=0` for all three; peak group RSS was ≈2.3–2.6 GB, under 12 G.

## Commands (sequential)

```
env TEKMERION_SUCCESS_CAP=100000000 tools/cap.sh --timeout 2400 12G -- tools/run_traces.sh --arch arm --success-dir .bench/p1/word_clz/success --failure-dir .bench/p1/word_clz/failures --attempt-dir .bench/p1/word_clz/attempts --force word_clz
env TEKMERION_SUCCESS_CAP=100000000 tools/cap.sh --timeout 2400 12G -- tools/run_traces.sh --arch arm --success-dir .bench/p1/word_max/success --failure-dir .bench/p1/word_max/failures --attempt-dir .bench/p1/word_max/attempts --force word_max
env TEKMERION_SUCCESS_CAP=100000000 tools/cap.sh --timeout 2400 12G -- tools/run_traces.sh --arch arm --success-dir .bench/p1/bignum_add_p25519/success --failure-dir .bench/p1/bignum_add_p25519/failures --attempt-dir .bench/p1/bignum_add_p25519/attempts --force bignum_add_p25519
```

All three `rc=0`, all three terminal outcomes `"outcome":"proved"`.

## Results

| routine | events | tactic_events | conv_events | streamed | dropped | stream rows | stream bytes | `stream_complete` |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `word_clz` | 4,169,217 | 93,211 | 4,076,006 | 7,348 | 4,161,869 | 7,489 | 3,626,248 | **false** |
| `word_max` | 4,176,744 | 94,270 | 4,082,474 | 7,412 | 4,169,332 | 7,554 | 3,674,138 | **false** |
| `bignum_add_p25519` | 4,424,918 | 146,580 | 4,278,338 | 7,980 | 4,416,938 | 8,133 | 5,240,738 | **false** |

`retention.success_cap` is `100000000` in all three manifests, as set.

`attempt_end` for `word_clz` (verbatim, last line of the stream):

```
{"seq":4169357,"kind":"attempt_end","name":"attempt_end","scope":"attempt","goal_sha256":null,"goal_bytes":0,"elapsed_cpu_s":40.1507,"outcome":"proved","events":4169217,"tactic_events":93211,"conv_events":4076006,"tactic_ok":45010,"tactic_raised":48201,"conv_ok":412449,"conv_raised":3663557,"kinds":{"attempt_start":1,"tactic_ok":45010,"tactic_raised":48201,"conv_ok":412449,"conv_raised":3663557},"tactic_ok_written":3364,"tactic_ok_suppressed":41646,"tactic_raised_written":274,"tactic_raised_suppressed":47927,"conv_ok_written":2815,"conv_ok_suppressed":409634,"conv_raised_written":895,"conv_raised_suppressed":3662662,"success_cap":100000000,"streamed_events":7348,"dropped_events":4161869,"stream_complete":false}
```

`attempt_end` for `word_max` (verbatim):

```
{"seq":4176885,"kind":"attempt_end","name":"attempt_end","scope":"attempt","goal_sha256":null,"goal_bytes":0,"elapsed_cpu_s":40.4193,"outcome":"proved","events":4176744,"tactic_events":94270,"conv_events":4082474,"tactic_ok":45500,"tactic_raised":48770,"conv_ok":413354,"conv_raised":3669120,"kinds":{"attempt_start":1,"tactic_ok":45500,"tactic_raised":48770,"conv_ok":413354,"conv_raised":3669120},"tactic_ok_written":3392,"tactic_ok_suppressed":42108,"tactic_raised_written":275,"tactic_raised_suppressed":48495,"conv_ok_written":2850,"conv_ok_suppressed":410504,"conv_raised_written":895,"conv_raised_suppressed":3668225,"success_cap":100000000,"streamed_events":7412,"dropped_events":4169332,"stream_complete":false}
```

`attempt_end` for `bignum_add_p25519` (verbatim):

```
{"seq":4425070,"kind":"attempt_end","name":"attempt_end","scope":"attempt","goal_sha256":null,"goal_bytes":0,"elapsed_cpu_s":44.5988,"outcome":"proved","events":4424918,"tactic_events":146580,"conv_events":4278338,"tactic_ok":61602,"tactic_raised":84978,"conv_ok":449064,"conv_raised":3829274,"kinds":{"attempt_start":1,"tactic_ok":61602,"tactic_raised":84978,"conv_ok":449064,"conv_raised":3829274},"tactic_ok_written":3541,"tactic_ok_suppressed":58061,"tactic_raised_written":287,"tactic_raised_suppressed":84691,"conv_ok_written":3282,"conv_ok_suppressed":445782,"conv_raised_written":870,"conv_raised_suppressed":3828404,"success_cap":100000000,"streamed_events":7980,"dropped_events":4416938,"stream_complete":false}
```

## The important negative result

**No routine produced a lossless stream.** Raising `TEKMERION_SUCCESS_CAP` to 100,000,000 did
**not** help, because the success cap governs only successful events beyond the per-name cap. The
dropped events are the ones outside each wrapper's first-32/last-32 retention window and the
per-channel retained-byte cap, which the success cap does not touch.

**Estimated lossless size** (a *derived estimate*, not a measurement): measured bytes-per-row ×
event count = 4,169,217 × 484 B ≈ **2.0 GB** (`word_clz`), 4,176,744 × 486 B ≈ **2.0 GB**
(`word_max`), 4,424,918 × 644 B ≈ **2.9 GB** (`bignum_add_p25519`). A fully lossless attempt
stream for a conversion-heavy s2n-bignum proof is therefore multi-gigabyte, which is
incompatible with the declared 128 MiB per-attempt budget (C9).

## Consequence for C1

C1's "no sampling on this stream" cannot be satisfied for these routines by raising the success
cap alone. Closing it requires an explicit decision: either (a) raise the budget for a lossless
pilot and accept multi-GB streams, or (b) re-scope C1's clause to "no sampling of failures;
successes retained with exact, declared accounting" — the same resolution C9 reached for
conversion journals. C1 stays `[~]` until that decision is recorded. P1 itself (reproduce
attempt-level tracing on three routines of increasing difficulty) is **met**: all three proofs
were traced, all three proved, and each produced its ordered attempt stream and manifest.
