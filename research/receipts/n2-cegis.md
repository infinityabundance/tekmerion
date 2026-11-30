# Receipt — N2: CEGIS for helper lemmas, with kernel-checked certificates and measured reuse

- **Date:** 2026-11-30
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `aa7e6f2eaf7bd8fa6df392589e21318d882ca62f` (no commits were made)
- **New files:** `src/tools/cegis.rs`, `src/bin/cegis.rs`, `tests/cegis.rs`
- **Registration:** one line in `src/tools/mod.rs` (`pub mod cegis;`)
- **Not touched:** `TODO.md`, `src/native/**`, existing tests, `Cargo.*`, `tools/`, `.bench/`, Lean files
- **Network / dependencies:** none. `cargo --offline`, std only, no new crates, no Python.
  `cadical` 3.1.0 is invoked as a **producer subprocess**; `native::check` never invokes it.

## 1. Environment

```
$ uname -srm
Linux 7.3.6-1-cachyos x86_64
$ cadical --version
3.1.0
$ rustc --version
rustc 1.98.0 (88d9e12ae 2026-08-18)

$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          38          73           0          11          87
Swap:            125          30          95
```

87 GB available, above the 3× the 12 G cap floor. Every cargo command ran under
`tools/cap.sh 12G`, one at a time; the largest recorded group peak in these runs was about
2.8 GB during test compilation.

Content identities of the new files (`sha256sum`):

```
14abda793fe4e99378f2d2a74ac5b7f016e7f12536bbb7d16617d610d8b5b3a1  src/tools/cegis.rs
4e21553bc2a55d48241df1fdd45f2b64da10e98c9083610b937b692cd9d147f8  src/bin/cegis.rs
bdb90ce2dcfa010f50262d93a880dd75eb2de8106554ddf64cd8880f8b2bf417  tests/cegis.rs
```

## 2. What was built

`src/tools/cegis.rs` is a documented **producer** over Tekmerion's own five-rule native
calculus. It proposes; `native::check` decides.

- `Prop = Term` (a Boolean proposition); `Goal { name, proposition }`;
  `Lemma { name, proposition }`; `LemmaPool` (insertion ordered, keyed by name and by
  proposition digest).
- `counterexample(prop) -> Option<Model>`: bit-blasts the **negation** of `prop` (the native
  bit-blaster asserts the negation of its argument, `native::bitblast`), runs `cadical`, and
  returns `Some(model)` on rc 10 (SAT) or `None` on rc 20 (UNSAT). The model records the
  proposition digest, the canonical DIMACS digest and the raw `v` literals.
- `certify(prop) -> Option<Certificate>`: runs `cadical --lrat --binary=false --plain` on the
  canonical CNF, assembles a `bitblast` step in-process from the CNF and LRAT bytes, and
  returns it **only if `native::check` accepts it and its proposition is exactly `prop`**.
  Refusals are recorded verbatim in `certify_result(...).refusal`.
- `generalise(prop, model) -> Vec<Prop>` with two rules, `ConstantToVariable` and
  `SubtermToVariable`; `generalise_detailed` exposes the substitution witness.
- `run(goals, seed_lemmas, budget) -> Report` alternates counterexample / generalisation /
  certification until every goal is proved or the solver-call budget is exhausted.

### 2.1 What "weaker" means, and how it is checked

A generalisation `Q` of `P` is accepted only when `P` is an **instance** of `Q`: substituting
each fresh variable of `Q` back with the subterm it abstracted recovers `P` exactly as a term.
`verify_generalisation` performs that substitution and compares terms; the relation is checked,
never assumed. This is the "replace a constant by a fresh variable" notion of a weaker (more
general) constraint.

It is **not** entailment-weakening. This fragment has only `not` and word equality as Boolean
constructors, so an atomic equality has no nontrivial weakening; a false atom cannot be
weakened into a valid one. Consequently the pilot's false lemma is generalised and then
**dropped**, not certified (measured below), which the task permits.

### 2.2 Reuse is structural, and exact membership

A goal derivation is a `Certificate`. A lemma is counted as used by a derivation iff some
**proper ancestor** (transitive premise) of the derivation's root step has a conclusion whose
**term digest** equals the lemma's proposition digest (`LemmaPool::lemmas_used`). The root
itself is excluded, so a direct proof of the same proposition does not count as reuse. A lemma
is **reused** only when at least two different accepted goal derivations use it.

## 3. The run, verbatim

Command:

```
tools/cap.sh 12G -- cargo run --offline --bin cegis
```

Output (last rows; the `cap.sh` accounting line included):

```
# cadical: cadical
# N2 CEGIS pilot: counterexample -> generalised lemma -> kernel proof
# reuse is measured structurally over each goal derivation's strict premise closure
goal proved lemmas_used certificate_digest checker_accept
congr_left true comm8 413a6731fe8c5d94f7acf9bf2e3a303c96cf0d730b3000562e3c1c587e3fca1d true
congr_right true comm8 ce2e3a10b7e844b021d239552f2e64fcddf54304504ab9d0f2c194f425e61f67 true
assoc true - 6b71793d6f7eaf1dd6fce9d07d77cbb962c7792498a8d7c2a8b046e14b406105 true
alt_once true comm8_alt d85b8c73721fddc22ff2c873b62c12a91c49a0e9e2ac2828cb67e7d7ca72f74e true
reuse lemma times_used goals
reuse comm8 2 congr_left,congr_right
reuse comm8_alt 1 alt_once
# solver_calls=6 budget=64 exhausted=false reused=1
```

How the shared lemma is constructed. The seed lemma `comm8` is `(x + y) = (y + x)` at width 8.
Two distinct goals are genuine congruence consequences of it:

- `congr_left` = `((x + y) + z) = ((y + x) + z)`, derived by `congr` on the left operand;
- `congr_right` = `(z + (x + y)) = (z + (y + x))`, derived by `congr` on the right operand.

Each derivation's root step has the `comm8` `bitblast` step as a **proper premise ancestor**, so
`comm8` has `times_used = 2` and is reused. `assoc` is proved directly and uses no lemma
(`lemmas_used = -`). `comm8_alt` (a different variable naming, `(p + q) = (q + p)`) is used by
exactly one goal (`times_used = 1`), so its reuse count is 0.

Honest caveat: every valid goal in this fragment is also directly bit-blastable, so `comm8` is
**reused, not necessary**. The reported derivations are the lemma-using ones and genuinely
depend on it through the root's strict premise closure; the run does not claim the lemma was
required.

## 4. Validation commands, verbatim

```
$ tools/cap.sh 12G -- cargo test --offline --test cegis
running 11 tests
test generalise_exposes_at_least_two_rules ... ok
test generalise_refuses_a_model_bound_to_another_proposition ... ok
test generalise_returns_only_verified_weaker_propositions ... ok
test budget_exhaustion_is_reported_not_hidden ... ok
test accepted_certificate_is_bound_to_the_lemmas_proposition ... ok
test no_counterexample_implies_a_certificate_the_checker_accepts ... ok
test a_false_lemma_has_a_counterexample_and_is_never_certified ... ok
test a_lemma_used_once_is_not_reused ... ok
test a_direct_goal_derivation_uses_no_lemma ... ok
test a_shared_lemma_is_reused_by_two_goals ... ok
test two_runs_produce_identical_reports ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
cap.sh: group=3500106 rc=0 sampled_group_peak_rss_kb=27460 max_process_vmhwm_kb=135596

$ tools/cap.sh 12G -- cargo test --offline --test native
test result: ok. 71 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=3501015 rc=0 sampled_group_peak_rss_kb=287752 max_process_vmhwm_kb=293976

$ cargo fmt --check
(no output, rc=0)

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.54s
cap.sh: group=3501082 rc=0 sampled_group_peak_rss_kb=2179676 max_process_vmhwm_kb=566544
```

## 5. Absence is loud, not silent

With the solver forced missing, the binary prints the exact error and exits non-zero; it does
not skip and does not report a false "proved":

```
$ CADICAL=/nonexistent/cadical ./target/debug/cegis
cegis: cadical not found: tried /nonexistent/cadical; cannot execute "/nonexistent/cadical": No such file or directory (os error 2). Install cadical 3.1.0 on PATH or set CADICAL.
rc=1
```

`resolve_cadical()` executes `<cadical> --version` and is preflighted by `src/bin/cegis.rs`
before any work. The library entry points panic (never return a silent `None`) if the solver
cannot run; `_result` variants return `CegisError` for callers that prefer to handle it.

## 6. Determinism

Two consecutive binary runs produced byte-identical output:

```
$ ./target/debug/cegis > /tmp/cegis1.txt 2>&1; ./target/debug/cegis > /tmp/cegis2.txt 2>&1
$ diff /tmp/cegis1.txt /tmp/cegis2.txt && echo "DETERMINISTIC: identical"
DETERMINISTIC: identical
```

The `run` determinism is also asserted in-process (`two_runs_produce_identical_reports`:
`first == second` as whole `Report` values).

## 7. The false lemma: measured, not assumed

A deliberately false lemma `x + 3 = x` (width 8) is refuted: `counterexample` returns a model,
`certify` returns `None`, and `certify_result` records the refusal
(`cadical returned SAT (rc=10) …`). Its two generalisations (constant→variable `x + g = x`,
compound-subterm→variable `v = x`) are both still falsifiable, so neither is certified. Measured
in the test run with a temporary instrument (then removed):

```
MEASURE false-lemma generalisations total=2 certified=0
```

So the false lemma is **dropped**; the task requires exactly that it is never certified, and it
is not.

## 8. What this does NOT establish

**(a) There is no SMT solver here.** `cadical` is a propositional SAT solver over the
bit-blasted formula. It has no theory reasoning, no arithmetic decision procedure, and no model
of a source program. The certificates are LRAT refutations of a CNF that the native bit-blaster
re-derives from the claimed proposition; `native::check` is the only authority.

**(b) The lemma pool and the generalisation rules are hand-designed.** The two rules
(`ConstantToVariable`, `SubtermToVariable`) and the choice to derive goals by a single
`congr`/`sym` step from a pooled lemma are deliberate engineering, not learned or synthesised
search. The pilot does not claim a general lemma-discovery method.

**(c) No semantic model is involved (this is not the F4 arm).** A SAT answer is recorded as
"satisfiable + DIMACS digest + raw literals". The preserved DIMACS variable numbering is
deliberately not exported, so the model is not mapped back to named term variables; generalisation
is structural over the proposition. F4 (model access driving synthesis) is a different arm and is
not exercised.

**(d) Reuse is over this pilot goal set, not s2n-bignum proofs.** The measured reuse
(`comm8` = 2, `comm8_alt` = 1) is over four small 8-bit goals. It says nothing about lemma reuse
in the s2n-bignum proof corpus, the HOL Light route, or any sealed task.

**(e) The goals are also directly certifiable.** Every valid goal here has a one-step `bitblast`
proof, so `comm8` is reused but not necessary. The run does not establish that a lemma search
reduces proof cost; it establishes that a shared lemma can be kernel-checked once and structurally
reused by two accepted goal derivations, with the count decided by premise closure rather than by
a claim.
