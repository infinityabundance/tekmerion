# XCII.626 — canonical relational arithmetic intermediate representation (T11.104.6)

- Branch: `staging`
- HEAD at dispatch and at work: `43582332304905c8df657e1dad0d0f744ac334a0`
- No commit, push, branch switch or tag was made.

## Resource record

`free -g` at dispatch (before any build/test):

```
               total        used        free      shared  buff/cache   available
Mem:             125          32          43           0          49          92
Swap:            125          25          99
```

`free -g` at receipt time:

```
               total        used        free      shared  buff/cache   available
Mem:             125          27          82           0          15          98
Swap:            125          39          86
```

No `cap.sh` run fired a cap: every recorded `cap.sh:` line has `rc=0`, and the
sampled peaks are below the 12G (or 8G for non-regression) limits.

## Files changed

- `src/tools/arith_derive/relational_ir.rs` (new)
- `src/tools/arith_derive/mod.rs` (module registration and re-export)
- `src/tools/arith_derive/weighted_sum.rs` (production integration)
- `src/tools/arith_derive/montgomery.rs` (production integration)
- `tests/tools_arith_derive.rs` (integration test for both call sites)
- `research/axis-a/current-emission.csv` (census refresh via `tools/emission_census.py`)
- `research/axis-a/evidence-dimensions.csv` (refresh via `tools/evidence_dimensions.py`; 0 changed)
- `research/receipts/xcii626-relational-ir.md` (this receipt)

## Design summary

`src/tools/arith_derive/relational_ir.rs` defines a typed canonical relational IR
independent of instruction syntax:

- `WeightedLimbSum` — `total = B^initial_offset · Σ_{j<bound} B^j · limb(j)`,
  with explicit `index`, `bound`, `weight: SymbolicWeight`, `initial_offset`
  and `base_bits`;
- `CarryRecurrence` — canonical carry/borrow recurrence with explicit result /
  side terms / `next_carry` / sources / `previous_carry` and carry sign
  (`v + B·c_next = u + c_prev` and the split/vanishing orientations `Z = z0 + B·z',
  z0 + low = B·t`);
- `ModularCongruence` — `lhs ≡ rhs (mod modulus)` with a quotient/remainder
  witness (`lhs = rhs + modulus·quotient (+ remainder)`);
- `ProductAccumulator` / `ProductOperands` — `B·high + low = Σ products +
  Σ addends` (including `B·hi + lo = x·y` and the product-sum form);
- `MemoryFrameCondition` — region write set, non-overlap condition, or preserved
  value frame, with a lifting from known `RegionWrites` (unknown regions are
  refused);
- `LoopInvariant` — a canonical set of relations at a program point/index
  (validated, sorted by canonical render, deduplicated; nested invariants are
  refused).

Each relation has a stable canonical `render()` text and an exact lowering
`to_linear_equation()` where applicable.  `WeightedLimbSum`, `CarryRecurrence`,
`ModularCongruence`, and `ProductAccumulator` also have typed lifting
constructors `from_linear_equation(...)` taking explicit role hints; malformed
shapes, missing roles, wrong coefficients, unsupported monomials, parameter
projection failures, wrong weights/bases, zero moduli and non-algebraic kinds
are refused through `RelationalIrError` rather than guessed.  `MemoryFrameCondition`
and `LoopInvariant` refuse a single-equation lowering with
`RelationalIrError::NotAlgebraic`; `LoopInvariant::lowered_relations` lowers its
atomic relations individually.

## Production call sites (two families/constructors)

1. **Weighted-sum family** (`src/tools/arith_derive/weighted_sum.rs`):
   `WeightedSumGhost::definition_ir()` constructs
   `RelationalRelation::WeightedSum(WeightedLimbSum { ... })`;
   `WeightedSumGhost::definition()` calls
   `self.definition_ir().to_linear_equation()`.  The emitted equation is
   unchanged (same terms, coefficients and order).

2. **Montgomery family** (`src/tools/arith_derive/montgomery.rs`):
   - `EntryCancellation::derive` builds `truncation` and `product_split` as
     `RelationalRelation::ProductAccumulator` via `truncation_relation` /
     `product_split_relation` and `lower_relation`, and builds `low_word` as
     `RelationalRelation::Carry` via `low_word_relation` and `lower_relation`;
     `EntryCancellation::check` still replays the exact elimination and confirms
     `low_word` agrees.  Public accessors `product_split_ir()` and
     `low_word_ir()` return the canonical IR.
   - `FirstLimbComposition::derive` builds `accumulator_split` and
     `modulus_split` as `RelationalRelation::Carry` via
     `accumulator_split_relation` / `modulus_split_relation` and
     `lower_relation`; public accessors `accumulator_split_ir()` and
     `modulus_split_ir()` return the canonical IR.

The integration test `the_relational_ir_is_used_by_weighted_sum_and_montgomery_constructors`
in `tests/tools_arith_derive.rs` checks both production paths, their IR kinds,
their lowering equality with the production relations, and the weighted-sum
lift round-trip.

## Tests and validation commands (verbatim tails)

### Library tests

```
$ tools/cap.sh 12G -- cargo test --offline --lib arith
...
test result: ok. 369 passed; 0 failed; 0 ignored; 0 measured; 641 filtered out; finished in 0.71s

cap.sh: group=1891956 rc=0 sampled_group_peak_rss_kb=4470976 max_process_vmhwm_kb=4671140
```

### Integration tests (`tools_arith_derive`)

```
$ tools/cap.sh 12G -- cargo test --offline --test tools_arith_derive
...
test result: ok. 177 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s

cap.sh: group=1894041 rc=0 sampled_group_peak_rss_kb=331196 max_process_vmhwm_kb=186924
```

### Lifecycle tests

```
$ tools/cap.sh 12G -- cargo test --offline --test evidence_lifecycle
...
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.68s

cap.sh: group=1894320 rc=0 sampled_group_peak_rss_kb=298156 max_process_vmhwm_kb=56628
```

```
$ tools/cap.sh 12G -- cargo test --offline --test evidence_lifecycle regenerated_dimensions_reproduce_the_hand_guided_row
...
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.37s

cap.sh: group=1894592 rc=0 sampled_group_peak_rss_kb=47168 max_process_vmhwm_kb=27592
```

### Axis-A ledger tests

```
$ tools/cap.sh 12G -- cargo test --offline --test axis_a_ledger
...
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1894501 rc=0 sampled_group_peak_rss_kb=271228 max_process_vmhwm_kb=285540
```

### Clippy

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.00s
cap.sh: group=1894642 rc=0 sampled_group_peak_rss_kb=2712448 max_process_vmhwm_kb=1002340
```

## Census refresh

```
$ tools/cap.sh 12G -- cargo build --offline
Blocking waiting for file lock on build directory
   Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 28.27s
cap.sh: group=1867981 rc=0 sampled_group_peak_rss_kb=4998044 max_process_vmhwm_kb=4368584

$ tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py \
    --tasks-file .bench/xcii613/tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
... (272 per-task lines)
cap.sh: group=1873295 rc=0 sampled_group_peak_rss_kb=340348 max_process_vmhwm_kb=190800

$ tools/cap.sh 12G -- python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 272
  changed 0
  emitter_source_sha256 2b9c052faf7b5078ae96785d03fec84bf56f4e0c949dfab738b4a96e89d16290
cap.sh: group=1888323 rc=0 sampled_group_peak_rss_kb=33284 max_process_vmhwm_kb=34868
```

Observed diff scope of `research/axis-a/current-emission.csv` compared with
`HEAD` (only identity columns changed; no emitted/audit digest, match verdict,
command or coverage/claim cell changed):

```
rows 272 changed_rows 272
{'task': 0, 'emission_path': 0, 'emitted_sha256': 0, 'audit_sha256': 0, 'matches': 0, 'command': 0, 'compiler_revision': 272, 'emitter_sha256': 272, 'emitter_bytes_sha256': 272, 'emitter_source_sha256': 272}
```

`research/axis-a/evidence-dimensions.csv` had no diff (0 rows changed).

## Non-regression for emitted answers

```
$ tools/cap.sh 8G -- python3 .bench/xcii589/nonreg.py
name rc sha bytes MATCH
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 want=f9e95c242bebbfd6 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 want=0dd3a8169b99fd28 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 want=43e574f701658515 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 want=eb8d0c4e6abca7f4 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 want=bd4904baaff7ae9d MATCH
arm_corpus_demont_n4         rc=0 0f873a8de4078e6a   8391 want=0f873a8de4078e6a MATCH
arm_corpus_demont_n5         rc=0 e958d3065c03a230   8959 want=e958d3065c03a230 MATCH
arm_corpus_demont_n6         rc=0 8a7820afc58b5680   9512 want=8a7820afc58b5680 MATCH
arm_corpus_demont_n7         rc=0 0cdda523537122f1  10070 want=0cdda523537122f1 MATCH
arm_corpus_demont_n8         rc=0 afab3a12a03112fc  10633 want=afab3a12a03112fc MATCH
arm_corpus_demont_n9         rc=0 5246160e9df83073  11191 want=5246160e9df83073 MATCH
x86_corpus_lg_n4             rc=0 1ed90f192fd86d71   2091 want=1ed90f192fd86d71 MATCH
x86_corpus_adx_n4            rc=0 c4f22d0660bce57e   2012 want=c4f22d0660bce57e MATCH
x86_corpus_sf_n4             rc=0 450fe53203317522   4077 want=450fe53203317522 MATCH
x86_corpus_lg_n5             rc=0 d270ca8c878e178c   2091 want=d270ca8c878e178c MATCH
x86_corpus_adx_n5            rc=0 c6c3322330baeb40   2012 want=c6c3322330baeb40 MATCH
x86_corpus_sf_n5             rc=0 fc4ab5ae4aad3ebf   4091 want=fc4ab5ae4aad3ebf MATCH
x86_corpus_lg_n6             rc=0 49c3f7e9f5f99df9   2091 want=49c3f7e9f5f99df9 MATCH
x86_corpus_adx_n6            rc=0 68c536dbc0f110e4   2012 want=68c536dbc0f110e4 MATCH
x86_corpus_sf_n6             rc=0 8426154ce5113281   4107 want=8426154ce5113281 MATCH
x86_corpus_lg_n7             rc=0 5aa5ecddf0391008   2091 want=5aa5ecddf0391008 MATCH
x86_corpus_adx_n7            rc=0 b86f3257fe8daf40   2012 want=b86f3257fe8daf40 MATCH
x86_corpus_sf_n7             rc=0 6fb07c202ff415b6   4124 want=6fb07c202ff415b6 MATCH
x86_corpus_lg_n8             rc=0 b2efd8e298b8b5dd   2091 want=b2efd8e298b8b5dd MATCH
x86_corpus_adx_n8            rc=0 583534da5ab248ee   2014 want=583534da5ab248ee MATCH
x86_corpus_sf_n8             rc=0 616961f3a1556c38   4139 want=616961f3a1556c38 MATCH
x86_corpus_lg_n9             rc=0 7310beca1acba622   2091 want=7310beca1acba622 MATCH
x86_corpus_adx_n9            rc=0 c960cedb3992e5df   2014 want=c960cedb3992e5df MATCH
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
cap.sh: group=1891766 rc=0 sampled_group_peak_rss_kb=164436 max_process_vmhwm_kb=186652
```

## Working tree status

```
$ git --no-optional-locks status --short
 M research/axis-a/current-emission.csv
 M src/tools/arith_derive/mod.rs
 M src/tools/arith_derive/montgomery.rs
 M src/tools/arith_derive/weighted_sum.rs
 M tests/tools_arith_derive.rs
?? research/receipts/xcii626-relational-ir.md
?? src/tools/arith_derive/relational_ir.rs
```
