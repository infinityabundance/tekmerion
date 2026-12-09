# XCII.267 (T11.50.4) — accumulator significance from the carry dependency graph

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `f699ac6`
- **Scope:** replace the XCII.259 *first-write* significance order of the accumulator
  words with the order induced by the decoded **carry dependency graph**; keep the
  first-write order as the fallback. No commit or push.
- **Files changed:** `src/tools/derive.rs`, `src/tools/emit.rs` only.

```
$ git --no-pager diff --stat
 src/tools/derive.rs | 189 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-
 src/tools/emit.rs   | 142 ++++++++++++++++++++++++++++++++++++++++++++++++------
 2 files changed, 315 insertions(+), 16 deletions(-)
```

The madd answer, freeze, coverage and kernel files are untouched.

## 1. The helper

`src/tools/derive.rs:1028`:

```rust
pub fn carry_chain_order(steps: &[Step], arch: &str, tokens: &[String]) -> Option<Vec<String>>
```

It reads the typed semantics (`InstructionSemantics { form, dest, sources,
reads_carry, writes_carry, ... }`) from `default_semantics()` (ARM) or
`x86_semantics()` (x86), selected by `normalize_arch`, with mnemonics first passed
through `canonical_mnemonic` so an x86-width-suffixed spelling resolves to the same
entry. A step is a *link* only when it is an add/sub form with a value destination
(`sem.form.is_some()` and `dest_operand` canonicalises through
`canonical_register`).

The emitter helper is `src/tools/emit.rs:13234`:

```rust
fn accumulator_word_order(
    body_steps: Option<&[derive::Step]>,
    arch: &str,
    word_writes: &[(String, usize)],
) -> Vec<String>
```

`word_writes` is the existing `(Word register, first-write position)` list after
the XCII.259 sort. `accumulator_word_order` returns the chain order when
`carry_chain_order` succeeds and covers every token, else it returns the sorted
token list unchanged (the fallback). It is called from
`inner_padown_close_checked` over the decoded inner body slice
`steps[body.inner.0 - 1 .. body.inner.1 - 1]`, the same range the first-write scan
uses.

## 2. The chain rule

Given the accumulator register tokens:

1. **Start** at the unique link whose destination is one of the tokens and which
   writes the carry flag **without reading it** (`writes_carry && !reads_carry`,
   the `adds`).
2. **Follow** to the first later step that reads the carry (`reads_carry`). A
   `writes_carry` step before that consumer clobbers the carried flag and the
   helper returns `None`.
3. The consumer's destination must be a **not-yet-seen token** (the `adcs` link,
   or the final plain `adc` that materialises the incoming carry into the top
   word). If the consumer writes the carry it becomes the next producer; if it
   does not, the chain terminates.
4. The chain must terminate having covered **every** token exactly once.

`None` — never a guess — is returned when: the token is not a general register
or is repeated; there is no unique start (zero or two `adds`-like links);
no later consumer exists; a flag writer clobbers the carry first; a consumer's
destination is not a remaining token; or tokens are left over when the chain
ends. This makes the rule robust to interleaved schedules (unrelated writes are
ignored) and, because it uses the typed flags rather than mnemonic spellings,
ready for the x86 dual-chain forms (`adcx`/`adox`).

## 3. The disagree-test

`src/tools/derive.rs:1988`, `mod carry_chain_order_tests`:

```rust
let steps = [
    cstep(1, "mov",  &["x8", "xzr"]),        // x8 first written early
    cstep(2, "adds", &["x6", "x3", "x4"]),   // start
    cstep(3, "adcs", &["x7", "x3", "x4"]),   // middle
    cstep(4, "adc",  &["x8", "xzr", "xzr"]), // x8 joins the chain last
];
```

`the_carry_graph_outranks_the_first_write` asserts the first-write order is
`["X8", "X6", "X7"]` and that `carry_chain_order` returns
`["X6", "X7", "X8"]`. The first-write scan is a local test helper; the helper
under test is the production one.

The emitter-level equivalent, `src/tools/emit.rs:29249` `mod
accumulator_word_order_tests`, passes `first_write = [("X8",1),("X6",2),("X7",3)]`
and asserts `accumulator_word_order` returns `["X6","X7","X8"]` — the graph wins.

Negative cases:

- `two_chain_starts_are_not_a_single_chain` — two `adds` links, `None`.
- `a_broken_link_is_not_a_single_chain` — the middle link is a plain `add`, `None`.
- `a_non_single_chain_falls_back_to_the_first_write_order` — the broken-chain
  steps, together with `first_write = [("X19",1),("X7",2),("X3",3)]`, are asserted
  to fall back to `["X19","X7","X3"]`.
- `a_missing_body_falls_back_to_the_first_write_order` — `None` body slice.

Actual output:

```
$ tools/cap.sh 12G -- cargo test --offline --lib carry_chain_order
running 3 tests
test tools::derive::carry_chain_order_tests::two_chain_starts_are_not_a_single_chain ... ok
test tools::derive::carry_chain_order_tests::the_carry_graph_outranks_the_first_write ... ok
test tools::derive::carry_chain_order_tests::a_broken_link_is_not_a_single_chain ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 459 filtered out; ...

$ tools/cap.sh 12G -- cargo test --offline --lib accumulator_word_order
running 3 tests
test tools::emit::accumulator_word_order_tests::a_missing_body_falls_back_to_the_first_write_order ... ok
test tools::emit::accumulator_word_order_tests::a_non_single_chain_falls_back_to_the_first_write_order ... ok
test tools::emit::accumulator_word_order_tests::the_carry_graph_wins_over_the_first_write ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 459 filtered out; ...
```

## 4. Byte-identity evidence

Memory before the runs: `free -g` reported `available 80` (GiB), above the
required `3 × 12` GiB.

```
$ tools/cap.sh 12G -- cargo build --offline --bin emit
Finished `dev` profile [unoptimized + debuginfo] target(s) in 13.94s
cap.sh: group=2038966 rc=0 sampled_group_peak_rss_kb=1110056 max_process_vmhwm_kb=1148832

$ TEKMERION_STRICT_ZT=1 tools/cap.sh 12G -- target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/x245f.tactic
wrote /tmp/x245f.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313
cap.sh: group=2039635 rc=0 sampled_group_peak_rss_kb=138336 max_process_vmhwm_kb=139324
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/x245f.tactic
470313 /tmp/x245f.tactic
```

Required madd hash `9b72b5a0…` and size 470313 B: **match**.

```
$ tools/cap.sh 12G -- target/debug/emit \
    --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/x267_add.tactic
wrote /tmp/x267_add.tactic mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376129
cap.sh: group=2039686 rc=0 sampled_group_peak_rss_kb=137188 max_process_vmhwm_kb=138152
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/x267_add.tactic
376129 /tmp/x267_add.tactic
```

Required `arm.bignum_add` prefix `fec6d538…`: **match**.

On the real madd body the chain is `adds x6` → `adcs x7` → `adc x8`, so the
graph order coincides with the XCII.259 first-write order and the emitted bytes
are unchanged. `arm.bignum_add` has no threaded carry (`carry=-` in its route
log), so `carry_chain_order` refuses and the first-write fallback is used
unchanged.

## 5. Acceptance runs

```
$ tools/cap.sh 12G -- cargo test --offline \
    --test xcii259_semantic_ordering --test xcii260_write_set \
    --test xcii266_fail_closed_effects --test xcii245_zero_trip --test tools_emit
tools_emit:                    15 passed; 0 failed
xcii245_zero_trip:              5 passed; 0 failed
xcii259_semantic_ordering:      3 passed; 0 failed
xcii260_write_set:             11 passed; 0 failed
xcii266_fail_closed_effects:   14 passed; 0 failed
cap.sh: group=2039728 rc=0 sampled_group_peak_rss_kb=3847248 max_process_vmhwm_kb=2338628
```

(From the first, identical run of this command: `xcii259_semantic_ordering`
reported `3 passed; 0 failed` and `xcii245_zero_trip` reported `5 passed;
0 failed`; both runs exited `rc=0`.)

```
$ tools/cap.sh 12G -- cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored; ... (doc-tests)
cap.sh: group=2042492 rc=0 sampled_group_peak_rss_kb=9807476 max_process_vmhwm_kb=1143620
```

`rc=0`, **0 FAILED** across the workspace.

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.78s
cap.sh: group=2034846 rc=0 sampled_group_peak_rss_kb=2224388 max_process_vmhwm_kb=817824
```

Clippy clean.

## 6. Scope and what is deliberately unchanged

- **Fallback retained.** When the tokens are not one carry chain,
  `accumulator_word_order` (and therefore `low_reg`/`mid_reg`/`high_reg`) uses the
  XCII.259 first-write order, exactly as before. The helper never substitutes a
  guessed order for a refused chain.
- **Missing-role fallback retained.** A missing `Word` role still yields the
  literal `X6` / `X7` / `X8` via `unwrap_or_else`, unchanged.
- **The X6/X7/X8 refusal remains open.** The decision to *refuse* a body whose
  missing word roles would force those literals is still T11.49.2.4; this change
  does not claim it.
- Only `src/tools/derive.rs` and `src/tools/emit.rs` are modified. The madd
  answer, the freeze, the coverage tables and the kernel files are not changed.
- No network was used; every build/test/emit ran through `tools/cap.sh 12G`, one
  process at a time, and `.bench/`/sealed artifacts were not touched.

---

## Repository-state correction (T11.64.10, appended)

<!-- receipt-state-lint: corrected -->
The earlier sentence "No commit or push" is historical and is superseded by this
appended record. Checked with `git log` and `git ls-files`:

- The receipt itself is tracked: it entered the repository in commit `a07c264`
  ("XCII.267: accumulator significance from the carry dependency graph").
- `git show --stat a07c264` lists the delivered files: `TODO.md`,
  `research/receipts/xcii267-carry-graph.md`, `src/tools/derive.rs`,
  `src/tools/emit.rs`.
- Current repository state is generated, not typed: run `tools/receipt_state.sh`
  after the commit. The historical text above is unchanged (append-only).
