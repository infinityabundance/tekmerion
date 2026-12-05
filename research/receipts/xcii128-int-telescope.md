# XCII.128 — the telescoping lemma is validated and integer-valued (T11.25.5)

Scope: the summation certificate's `lemma` field is now checked against the committed
`research/axis-a/kernel-lemmas.json`, the certificate records its carrier (natural or
signed), and an integer-valued telescoping identity is proved in HOL Light.  Base commit
`476b6f6` (`staging`).  No HOL rebuild, no network.  `src/tools/emit.rs`, the ledger and
the evaluator were not touched.

## Resources

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          58          22           0          40          66
Swap:            125           6         119
```

Cap = min(12 GiB, 66/3 = 22 GiB) = **12 GiB**.  The HOL run and both Rust builds ran through
`tools/cap.sh`, one at a time.  The stamped image was reused; it was not rebuilt.

```
cap.sh: group=1623771 rc=0 sampled_group_peak_rss_kb=129484 max_process_vmhwm_kb=116952   # telescope proof
cap.sh: group=1630557 rc=0 sampled_group_peak_rss_kb=4659548 max_process_vmhwm_kb=2548368   # full cargo test
cap.sh: group=1629792 rc=0 sampled_group_peak_rss_kb=2989240 max_process_vmhwm_kb=1006960   # clippy
```

Run command (unchanged): `cat tools/telescope_check.ml | .bench/hol-light-stamp3/hol.sh`.

## The theorems

The script now proves eight statements.  Every one closes with `hyps=0` and axiom mask
`[1,2,3]` (ETA_AX, SELECT_AX, INFINITY_AX).  Output from the run:

```
NSUM_0 hyps=0 mask=[1,2,3] sha256=f530c23c00c1c2cb1979fd4c9e24191951a8cac95f111ed93f9ef1d06f31aedd statement=forall f. seq_sum f 0 = 0
NSUM_SUC hyps=0 mask=[1,2,3] sha256=d102094626489a6f9c2cdcbef6f29e116da892840542e2fca9e0b40a2988df54 statement=forall f n. seq_sum f (SUC n) = seq_sum f n + f n
TELESCOPE_STEP hyps=0 mask=[1,2,3] sha256=4390d2c1d9b7c8f0d9740ee67ea6dfcb9dbaee51d3dbd3cadab3dddba05f66ed statement=forall A p. (forall n. A (SUC n) = A n + p n) ==> (forall N. A N = A 0 + seq_sum p N)
TELESCOPE_WEIGHTED hyps=0 mask=[1,2,3] sha256=f781f654b1af17fa35087c30966f426d29e73a261e216d9c2b8e9059b661066a statement=forall A w p. (forall n. A (SUC n) = A n + w n * p n) ==> (forall N. A N = A 0 + seq_sum (\k. w k * p k) N)
INT_NSUM_0 hyps=0 mask=[1,2,3] sha256=18aba12ad804fff66a7271d41d173b7b8e303bb21be7a90c04be4a2cd1638d87 statement=forall f. iseq_sum f 0 = &0
INT_NSUM_SUC hyps=0 mask=[1,2,3] sha256=4979b58e4a2eb8742346e4876f0721f5b862e1b6a1e8bf59d83cccf52b5e0267 statement=forall f n. iseq_sum f (SUC n) = iseq_sum f n + f n
INT_TELESCOPE_STEP hyps=0 mask=[1,2,3] sha256=c2874b5e36f8d3cf84adca5ada475f14e64458da2a1bc564faeafef7b5b7aec1 statement=forall A p. (forall n. A (SUC n) = A n + p n) ==> (forall N. A N = A 0 + iseq_sum p N)
INT_TELESCOPE_WEIGHTED hyps=0 mask=[1,2,3] sha256=4232502923f6e843745e3e44696b2f17cdbce12c327f32cc715463320a506da0 statement=forall A w p. (forall n. A (SUC n) = A n + w n * p n) ==> (forall N. A N = A 0 + iseq_sum (\k. w k * p k) N)
===TELESCOPE_OK===
```

`check_axioms ()` and the script's own final guard (`hyp th = []` and `stamp_of th = [1;2;3]`
for every theorem) both pass.  No `cheat`, `mk_thm` or `new_axiom` was used.

### Carrier and induction

The integer theorems are over `int`-valued functions: `A : num -> int`, `w : num -> int`,
`p : num -> int`, with the sum `iseq_sum : (num->int) -> num -> int` defined by the kernel's
recursive-definition rule.  This is the exact shape the IR instantiates: the loop bound `N`
is a natural iteration count, while the accumulator and the contribution are integers in
`Z[B]`.  The proof is `INDUCT_TAC` on the iteration index with the integer ring lemmas
`INT_ADD_RID` and `INT_ADD_ASSOC`; the weighted form is proved directly by induction rather
than as a `SPECL` corollary.

This HOL Light (`int.ml`) has no `INT_INDUCTION`; it provides `INT_FORALL_POS`, the bridge
that turns `!i:int. &0 <= i ==> P i` into `!n. P(&n)`.  It is not needed here because the
bound is already a natural count, so the integer-valued natural-index statement is the
statement the IR needs.  Nothing about the identity is left unproved.

## The domain rule

The natural-number identity is over `num`; the IR's coefficients are exact integers and a
contribution can be negative.  The certificate now carries a `domain : SumDomain` field:

- `SumDomain::Natural` — all contribution coefficients are nonnegative; the certificate must
  name `KernelLemma::NatTelescope` = `TELESCOPE_WEIGHTED`.
- `SumDomain::Signed` — at least one contribution coefficient is negative; the certificate
  must name `KernelLemma::IntTelescope` = `INT_TELESCOPE_WEIGHTED`.

`SummationCertificate::check()` enforces three things before it replays the algebra:

1. a `Natural` declaration contradicted by a structurally negative contribution coefficient
   is refused with `SummationRefusal::NaturalDomainWithSignedContribution`;
2. a `Signed` sum whose lemma id is the natural-number theorem is refused with
   `SummationRefusal::NaturalLemmaForSignedSum`;
3. the lemma id **and** SHA-256 must equal the committed binding for the domain, else
   `SummationRefusal::LemmaMismatch { expected, expected_digest, found, found_digest }`.

`sum_over_bound_with_region` derives the domain from `SumDomain::of_contribution` and selects
the matching lemma, so the production path cannot name a theorem that the domain forbids.
The `madd` inner recurrence sums a product whose coefficient is `-1`, so it is classified
`Signed` and names `INT_TELESCOPE_WEIGHTED`.

**The exact limit of the structural check.**  The check can refute a natural declaration only
from the weights (the `BasePoly` coefficients), which are decidable.  Nonnegativity of the
symbolic contribution *quantities* is not decided; a `Natural` certificate records that claim.
The integer theorem covers every sum whose coefficients are signed, and a signed sum can never
be passed off as natural.

## Binding file and Rust types

`research/axis-a/kernel-lemmas.json` now records the eight theorems with id, canonical
statement, SHA-256, `hyps`, `axiom_mask`, `carrier`, `domain`, script and run command.  On the
Rust side `KernelLemma::{NatTelescope, IntTelescope}` maps to the committed bindings
(`TELESCOPE_WEIGHTED_LEMMA`, `INT_TELESCOPE_WEIGHTED_LEMMA`), and `INT_TELESCOPE_STEP_LEMMA`
is recorded for the unweighted integer form.

## The tests

Five relevant tests pass (the four required plus the updated binding test):

```
test a_signed_sum_cannot_use_the_natural_number_lemma ... ok
test a_signed_sum_uses_the_integer_telescope ... ok
test a_certificate_with_a_wrong_lemma_id_is_refused ... ok
test the_committed_lemma_digest_matches_the_script ... ok
test a_summation_certificate_names_the_kernel_telescoping_lemma ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out
```

- `a_certificate_with_a_wrong_lemma_id_is_refused` changes the id (leaving the digest) and,
  separately, forges the digest (leaving the id); both are refused with `LemmaMismatch`.
- `a_signed_sum_cannot_use_the_natural_number_lemma` replaces the lemma with
  `TELESCOPE_WEIGHTED_LEMMA` and requires `NaturalLemmaForSignedSum`.
- `a_signed_sum_uses_the_integer_telescope` requires `domain == Signed`, the exact
  `IntTelescope` binding and `lemma.id == "INT_TELESCOPE_WEIGHTED"`.
- `the_committed_lemma_digest_matches_the_script` parses
  `research/axis-a/kernel-lemmas.json`, checks that each id is defined in the script, and
  matches the digest, `hyps == 0` and mask `[1,2,3]`.

The full `tools_arith_derive` suite runs 68/68.

## Non-regression

`cargo test --offline`, aggregated over all suites:

```
passed=1182 failed=0 ignored=7
```

(100 suites report `test result: ok`; the previous total was 1178, and the four new tests
account for the difference.)

`cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.72s
```

The six anchors, re-hashed from the recorded anchor files (`.bench/xcii123/anchors/`; not
modified):

| anchor | task | bytes | SHA-256 |
|---|---|---:|---|
| `fec6d538…` | `arm.bignum_add` | 376129 | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` |
| `74f29f03…` | `arm.bignum_sub` | 376644 | `74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9` |
| `04a6a56e…` | `x86.bignum_add` | 372319 | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` |
| `674d3ed9…` | `x86.bignum_sub` | 376452 | `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355` |
| `9e5fe2d5…` | `x86.bignum_add` (`BIGNUM_ADD_WINDOWS_CORRECT`) | 373177 | `9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc` |
| `035e1634…` | `x86.bignum_sub` (`BIGNUM_SUB_WINDOWS_CORRECT`) | 377206 | `035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc` |

`src/tools/emit.rs` is untouched, so the byte-identical emission tests pass in the full suite.
The ledger `research/axis-a/coverage-summary.json` still reads `"official_accepted": 253`
and was not modified.  Our two Rust files are `rustfmt --check` clean; `cargo fmt --check`
still reports a pre-existing diff in `src/bin/proof_dag.rs`, which this commit does not touch.
No evaluator ran.

## What remains

- **Instantiation against a kernel-checked transition (T11.25.7).**  The integer identity is
  proved and bound, but its premise `!n. A(SUC n) = A n + w n * p n` is the decoded recurrence.
  Deriving that premise from the primitive AArch64 instruction semantics in HOL Light is not
  done here; the certificate validates its algebra and names the committed theorem, it does not
  prove the machine step that supplies the premise.
- **Symbolic nonnegativity.**  The `Natural` domain is a recorded claim on the contribution
  values; only the weights are checked structurally.  A conservative `Signed` default, or a
  proof that the contribution terms are nonnegative, would remove the remaining gap.
- **Integer-indexed statement.**  Not needed for the IR (its bound is a natural count), so it
  is not proved; the integer-valued natural-index identity is the exact binding.
