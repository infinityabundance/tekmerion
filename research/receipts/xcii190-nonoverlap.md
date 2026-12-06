# XCII.190 — derive the non-overlap certificate from decoded semantics

Date: 2026-12-06. Branch: `staging`. Scope: T11.40.6.2 (the outstanding
"certificate supplied by the caller" limit) and T11.40.9.4 (three-class
protocol). All numbers and lines below are pasted command output; nothing is
hand-typed.

## What changed

- `src/tools/arith_derive/construct.rs`
  - `StoreAddress { base, index, stride_bytes }`.
  - `NonOverlapRefusal { IndexIsNotTheCounter { dest_index, counter }, ZeroStride, OpaqueAddress(String) }`
    with `NonOverlapRefusal::reason()`.
  - `StrideLemmaObligation { stride_bytes, written, bound }` with `statement()`
    (the typed `forall j. j < bound ==> j <> written ==> stride*j <> stride*written`).
  - `NonOverlapDerivation { certificate, stride_lemma }`.
  - `derive_non_overlap(index, address, bound) -> Result<NonOverlapDerivation, NonOverlapRefusal>`.
  - `discover_domain_partition_from_decoded(index, address, bound) -> DomainPartitionDiscovery`.
  - `DomainPartitionDiscovery` gains `stride_lemma: Option<StrideLemmaObligation>`,
    set to `None` by the unchanged `discover_domain_partition`.
- `tests/xcii190_nonoverlap.rs` (new): the six behaviours.
- `research/experiments/three-class.md` (new): the three-class protocol.
- `research/receipts/xcii190-nonoverlap.md` (this file).

Not touched: `src/tools/emit.rs`, other `arith_derive` modules,
`src/bin/capture_outcome.rs`, `src/tools/residual.rs`, `coverage.csv`,
`TODO.md`, HOL files.

## API shape: two deviations forced by existing constraints

1. **`bound` is a parameter.** `NonOverlapCertificate::bound` must equal the
   `MemoryPartition` bound it is validated against, and the decoded
   `OuterIndexRelation` does not carry the array length. The brief allowed
   "add it as a parameter if cleaner"; it is required here, so `derive_non_overlap`
   takes `bound: &str`.

2. **The stride lemma is returned with the certificate, not stored on it.**
   `NonOverlapCertificate` is constructed literally with exactly three fields in
   the pre-existing `tests/xcii184_representation.rs`, which this task may not
   edit; adding a field would break that test at compile time. The typed stride
   obligation is therefore returned in `NonOverlapDerivation { certificate,
   stride_lemma }`, and the decoded discovery carries it in
   `DomainPartitionDiscovery::stride_lemma`. It is recorded, not dropped.

`discover_domain_partition`'s signature and behaviour are unchanged; the only
change to its output is the new `stride_lemma: None` field. On refusal,
`discover_domain_partition_from_decoded` sets
`Derivation::Unsupported("non-overlap refused: …")` and `conclusion` stays
`None`.

## Resource discipline

### Before

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          18          74           0          32         106
Swap:            125          22         102
```

```
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.07 total=1055163787
full avg10=0.00 avg60=0.00 avg300=0.07 total=1046539725
```

```
$ tools/mem_guard.sh build
mem_guard: available_gb=106 full_avg10=0.00 class=build class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
```

### After

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          19          88           0          18         106
Swap:            125          22         102
```

```
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.01 avg300=0.03 total=1055227326
full avg10=0.00 avg60=0.00 avg300=0.02 total=1046583971
```

### Capped runs (sequential; never two at once)

New test target:

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii190_nonoverlap
...
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=927079 rc=0 sampled_group_peak_rss_kb=3441656 max_process_vmhwm_kb=2656152
```

Full suite:

```
$ tools/cap.sh 12G -- cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s

cap.sh: group=929383 rc=0 sampled_group_peak_rss_kb=6359032 max_process_vmhwm_kb=1068924
```

Aggregate over all test binaries in the run (`grep 'test result:'`):

```
passed=1390 failed=0 ignored=7
```

There were `121` lines matching `test result: ok` and no `FAILED`/`error[`
lines.

Clippy:

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.60s
cap.sh: group=940553 rc=0 sampled_group_peak_rss_kb=1761056 max_process_vmhwm_kb=860836
```

Result: clean, `-D warnings`, rc=0.

### Diff

```
$ git --no-pager diff --stat
 src/tools/arith_derive/construct.rs | 227 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 227 insertions(+)

$ git --no-pager status --short
 M src/tools/arith_derive/construct.rs
?? research/experiments/
?? tests/xcii190_nonoverlap.rs
```

## The six behaviours (all pass)

```
test a_zero_stride_is_refused ... ok
test a_store_indexed_by_the_counter_derives_non_overlap ... ok
test a_store_indexed_by_something_else_is_refused ... ok
test an_opaque_address_is_refused ... ok
test the_stride_lemma_obligation_is_recorded ... ok
test the_decoded_partition_concludes_the_array_difference ... ok
```

## Add-class honesty (T11.40.9.4)

The add class is handled by **forward telescoping**: `StepEquation::sum`
(defined in `src/tools/arith_derive/lift.rs`) sums the per-limb recurrence and
telescopes the carries, leaving the weighted carry potential `B^i c_i` and the
aggregate. This is **not** the inverse telescoper (`inverse.rs`) and is **not**
evidence that the inverse telescoper discovered anything on add. The
static-symbolic arm is `not run`; no such arm harness exists in the tree wired
to this protocol.

Existing add probe (an ordinary unit test, run inside the full suite above, not
one of the three experiment arms):

```
test summation_yields_the_weighted_invariant ... ok
test the_rendered_invariant_is_byte_identical_to_the_previous_text ... ok
```

Classes (ii) unseen multiply-accumulate and (iii) nested multiplication loop are
`not run`; `research/experiments/three-class.md` records what each would require.
No arm result is claimed.

## Verification notes

- The full suite ran with `cargo test --offline` under `tools/cap.sh 12G`;
  rc=0, 0 failures.
- Clippy ran with `-D warnings` under the same cap; rc=0.
- `git diff --stat` shows only `construct.rs` modified (227 insertions); the
  test and research files are new.
