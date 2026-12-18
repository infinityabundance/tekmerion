# XCII.718 — reserve witness rule v4: public-query preconditions and modulus class

T11.115.1 (P0).  This receipt records the deterministic, fail-closed v4 witness
rule, the public-query target contracts, the v4 witness metadata, the v4
reserve-population registry/selection mode, the eligibility re-derivation over
the existing v3 witnesses, and the actual test/check outputs.  No reserve id was
spent, no benchmark proof file was read or listed
(`research/axis-a/proof-consultations.jsonl` remains 0 lines), and no `src/**`
was changed.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `943208c4` (this receipt follows it)
- supersedes: []
- superseded_by: null

Repository state line generated with `tools/receipt_state.sh` before this
receipt was added:

```text
base=943208c41797519efd09c50b4bce9c71d7ba8f27 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. v4 rule and derivation

### 1.1 Witness metadata schema

Every witness in v4 mode must carry `v4_metadata`:

```json
{
  "schema": "tekmerion.reserve-witness-metadata/v4",
  "rule_version": "v4",
  "operation_class": "<query shape class>",
  "preconditions": {
    "limb_count": 6,
    "guard_shape": "unguarded | a_lt_p | a_lt_2exp_k | other_a_lt",
    "guard_bound_bits": null,
    "guard_expression": null,
    "reduction_requirement": "forward_multiply_mod_reduction | full_modular_reduction | product_below_modulus | montgomery_reduction"
  },
  "modulus_class": {
    "modulus_symbol": "<public query modulus symbol>",
    "modulus_bits": 384,
    "residue_2exp_exp_mod_p": "<decimal>",
    "residue_bit_length": 129,
    "residue_class": "single_small_limb | multi_limb | power_of_two_shift",
    "word_boundary_mersenne": false
  },
  "source": {
    "query_path": "<public or private query path>",
    "query_sha256": "<sha256 of query bytes>",
    "modulus_source": "<committed manifest or public modulus definitions>"
  }
}
```

`validate_witness_v4` first runs the unchanged v1 kernel-receipt validation
(exact cited `===VERDICT=== status=checked ... hyp=0 frees=0` line, receipt
digest, theorem match), then validates v4 metadata fail closed:

- missing `v4_metadata`, wrong metadata schema, or wrong `rule_version` is
  refused;
- `operation_class` must equal the target contract's operation class;
- `preconditions.limb_count`, `preconditions.guard_shape`,
  `preconditions.guard_bound_bits`, and
  `preconditions.reduction_requirement` must equal the target contract values;
- `modulus_class.residue_class` must be one of the three classes and must equal
  the target contract value;
- `modulus_class.word_boundary_mersenne` must equal the target contract value;
- the witness arch must still match the candidate arch;
- any mismatch reports each mismatching field with both target and witness
  values.

### 1.2 Target contract derivation (public query only)

`tools/reserve_v4_metadata.py --write-contracts` derives
`research/axis-a/reserve-target-contracts-v4.json` from:

- `research/axis-a/sealed-reserve.json` (active 33-id reserve),
- `research/experiments/xcii678/reserve-classification.json` (public query
  class and `query_sha256`),
- `.bench/problems.json` **`query` field only** (public statement text; the
  script installs an audit hook refusing `/proofs/`, `.ml`, and
  `.bench/s2n-bignum`),
- `research/axis-a/public-modulus-definitions.json` (committed public modulus
  constants: `p_25519`, `p_256`, `p_256k1`, `p_384`, `p_521`, `p_sm2`, with
  expressions and provenance in public committed documentation; no proof file).

The derivation logic extracts the result limb count, the `a < ...` guard shape,
the exponent and modulus symbol from the public query, looks up the modulus
symbol in the public definitions data table (no task-id allowlist and no
modulus-name branch), and computes:

- `residue = 2^(64 * limb_count) MOD p` (equivalently `2^N MOD p` for the
  public forward-Montgomery exponent `N = 64 * limb_count`);
- `residue_class = single_small_limb` when `residue == 1` or
  `residue.bit_length() <= 64` and not a power of two; `power_of_two_shift` when
  `residue > 1` is a power of two; `multi_limb` when
  `residue.bit_length() > 64`;
- `word_boundary_mersenne = (p == 2^(64 * limb_count) - 1)`;
- cmul `reduction_requirement`: `full_modular_reduction` for `a < p` or any
  guard that does not bound the product below `p`; `product_below_modulus`
  when the guarded maximum `(2^64 - 1) * (2^k - 1) < p`.

Contract counts: `total=33`, `v4_supported=5`, `v4_unsupported=28`.  The five
supported targets are the tomont and cmul reserve ids; unsupported query
classes are fail-closed (`v4_supported=false`).

### 1.3 Concrete target expectations

- `arm.bignum_tomont_p384`, `x86.bignum_tomont_p384`: `forward_montgomery_conversion`,
  `limb_count=6`, `guard_shape=unguarded`, modulus `p_384`,
  `2^384 MOD p_384 = 340282367000166625977638945021017194497`
  (`2^128 + 2^96 - 2^32 + 1`), `residue_class=multi_limb`,
  `word_boundary_mersenne=false`.
- `arm.bignum_tomont_p521`: `forward_montgomery_conversion`, `limb_count=9`,
  `guard_shape=unguarded`, modulus `p_521`,
  `2^576 MOD p_521 = 36028797018963968` (`2^55`),
  `residue_class=power_of_two_shift`, `word_boundary_mersenne=false`.
- Both cmul targets (`x86.bignum_cmul_p384`, `x86.bignum_cmul_p521`):
  `constant_multiply_mod`, `guard_shape=a_lt_p` (`a < p_384` / `a < p_521`),
  `guard_bound_bits=null`, `reduction_requirement=full_modular_reduction`;
  modulus classes are `multi_limb` (p384) and `power_of_two_shift` (p521), both
  `word_boundary_mersenne=false`.

The existing private witnesses carry metadata derived from their private
dev-corpus query and manifest modulus: tomont witnesses have
`single_small_limb` (`2^(64n) MOD (2^(64n) - 3) = 3`), and cmul witnesses have
`guard_shape=a_lt_2exp_k` (320 or 512), `reduction_requirement=product_below_modulus`,
`single_small_limb` (`2^(64n) MOD (2^(64n) - 1) = 1`) and
`word_boundary_mersenne=true`.  They fail v4 matching for the real targets as
required.

## 2. Files changed / new (implementation commit `943208c4`)

Digests from `sha256sum` on the committed tree:

| path | change | sha256 |
|---|---|---|
| `tools/reserve_scope.py` | v4 metadata validation, public-query derivation, v4 candidate/class evaluation | `8c362b6762c0fce40b01b4ee99302db7778a74ae2d74e82fcb664a3a9e336006` |
| `tools/reserve_populations.py` | v4 registry build/check/select, deterministic re-derivation report | `a46fcfae6edd0f5e24a34744764f19120798dba8305e17497e0c7d14042e5b9d` |
| `tools/reserve_v4_metadata.py` | new; deterministic public-query contracts and witness metadata derivation | `55aa87868e3d4f5c9c446f7e57d57b587ca94f1a9532fd8b108f074a0df9b929` |
| `tests/test_reserve_scope.py` | focused v4 positive/negative/fail-closed tests | `04900272033a60259f0a9aa3acc6058d2df64ad35015ef6452ae9f09d45ef49f` |
| `tests/test_reserve_populations.py` | v4 fixture, deterministic re-derivation, frozen v1–v3 tests | `f0e2adf943ce8a73169ab1343354629eb83303fa0508b68b80868485e30fe40a` |
| `research/axis-a/public-modulus-definitions.json` | new; committed public modulus constants/provenance | `016388453bfac2488e399c1ec33c9e71f2469f337533e18de330ce13164c12a3` |
| `research/axis-a/reserve-target-contracts-v4.json` | new; deterministic public-query target contracts | `567259e3eeb1e6af86b3c180f239826bb8ecbc2cd609bdd568d768d6f2348a47` |
| `research/axis-a/reserve-shape-witnesses.json` | live v1 witness table plus v4 metadata on all 13 witnesses | `49312af13c84ae8eba4200ad3b4950ff2104b15ce69027a37414d07fb491d119` |
| `research/sealed/reserve-populations-v4.json` | new v4 registry (A=0, B=33, no spend) | `33846d4c70ca4b5cb7bb479729e6c135041edf2db772596a4a2f91aa8bff8164` |
| `research/sealed/reserve-populations-v4-witnesses.json` | v4 witness snapshot for historical check | `49312af13c84ae8eba4200ad3b4950ff2104b15ce69027a37414d07fb491d119` |
| `research/sealed/reserve-populations-v4-eligibility.json` | new; deterministic v4 eligibility re-derivation report | `33b64e2b1b0bf69c8874a736e6012a63ed12f8263890343110a1a53f5e0c0eef` |

Frozen registries unchanged:

```text
3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329  research/sealed/reserve-populations.json
7ebd3342cb8e4046dd4b7b0fb4184ee2213a8d79aab011648dedb28dd8c48a25  research/sealed/reserve-populations-v2.json
8d55918b8cda419e45e756b6842d715b6e9389e53b421d534eb7f237f9eef08d  research/sealed/reserve-populations-v3.json
```

## 3. v4 eligibility re-derivation over the existing v3 witnesses

Command and actual summary output:

```text
$ python3 tools/reserve_populations.py --rederive-v4-report research/sealed/reserve-populations-v4-eligibility.json
wrote research/sealed/reserve-populations-v4-eligibility.json
witnesses_sha256 49312af13c84ae8eba4200ad3b4950ff2104b15ce69027a37414d07fb491d119
counts total=33 v4_eligible=0 v4_ineligible=33 v3_eligible_previously=5 still_v4_eligible=0 now_v4_ineligible=5 reserve_spent_this_operation=0
```

Actual exact reasons for the 5 previously v3-eligible ids (read from
`research/sealed/reserve-populations-v4-eligibility.json`):

```text
counts {"previously_v3_eligible": 5, "previously_v3_eligible_now_v4_ineligible": 5, "previously_v3_eligible_still_v4_eligible": 0, "reserve_spent_this_operation": 0, "total": 33, "v4_eligible": 0, "v4_ineligible": 33}
TASK arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT v4_eligible=false
  arm.bignum_tomont_dev_n6.P_TOMONT_DEV_N6_CORRECT => v4 witness/target contract mismatch: modulus_class.residue_class target='multi_limb' witness='single_small_limb'
  x86.bignum_tomont_x86_n6.P_TOMONT_X86_N6_CORRECT => v4 witness/target contract mismatch: modulus_class.residue_class target='multi_limb' witness='single_small_limb'
  arm.bignum_tomont_dev_n9.P_TOMONT_DEV_N9_CORRECT => v4 witness/target contract mismatch: preconditions.limb_count target=6 witness=9; modulus_class.residue_class target='multi_limb' witness='single_small_limb'
TASK arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT v4_eligible=false
  arm.bignum_tomont_dev_n6.P_TOMONT_DEV_N6_CORRECT => v4 witness/target contract mismatch: preconditions.limb_count target=9 witness=6; modulus_class.residue_class target='power_of_two_shift' witness='single_small_limb'
  x86.bignum_tomont_x86_n6.P_TOMONT_X86_N6_CORRECT => v4 witness/target contract mismatch: preconditions.limb_count target=9 witness=6; modulus_class.residue_class target='power_of_two_shift' witness='single_small_limb'
  arm.bignum_tomont_dev_n9.P_TOMONT_DEV_N9_CORRECT => v4 witness/target contract mismatch: modulus_class.residue_class target='power_of_two_shift' witness='single_small_limb'
TASK x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT v4_eligible=false
  x86.bignum_cmul_x86_n6.P_CMUL_X86_N6_CORRECT => v4 witness/target contract mismatch: preconditions.guard_shape target='a_lt_p' witness='a_lt_2exp_k'; preconditions.guard_bound_bits target=None witness=320; preconditions.reduction_requirement target='full_modular_reduction' witness='product_below_modulus'; modulus_class.residue_class target='multi_limb' witness='single_small_limb'; modulus_class.word_boundary_mersenne target=False witness=True
  x86.bignum_cmul_x86_n9.P_CMUL_X86_N9_CORRECT => v4 witness/target contract mismatch: preconditions.limb_count target=6 witness=9; preconditions.guard_shape target='a_lt_p' witness='a_lt_2exp_k'; preconditions.guard_bound_bits target=None witness=512; preconditions.reduction_requirement target='full_modular_reduction' witness='product_below_modulus'; modulus_class.residue_class target='multi_limb' witness='single_small_limb'; modulus_class.word_boundary_mersenne target=False witness=True
  arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT => v4 witness/target contract mismatch: preconditions.guard_shape target='a_lt_p' witness='a_lt_2exp_k'; preconditions.guard_bound_bits target=None witness=320; preconditions.reduction_requirement target='full_modular_reduction' witness='product_below_modulus'; modulus_class.residue_class target='multi_limb' witness='single_small_limb'; modulus_class.word_boundary_mersenne target=False witness=True
  arm.bignum_cmul_dev_n9.P_CMUL_DEV_N9_CORRECT => v4 witness/target contract mismatch: preconditions.limb_count target=6 witness=9; preconditions.guard_shape target='a_lt_p' witness='a_lt_2exp_k'; preconditions.guard_bound_bits target=None witness=512; preconditions.reduction_requirement target='full_modular_reduction' witness='product_below_modulus'; modulus_class.residue_class target='multi_limb' witness='single_small_limb'; modulus_class.word_boundary_mersenne target=False witness=True
TASK x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT v4_eligible=false
  x86.bignum_cmul_x86_n6.P_CMUL_X86_N6_CORRECT => v4 witness/target contract mismatch: preconditions.limb_count target=9 witness=6; preconditions.guard_shape target='a_lt_p' witness='a_lt_2exp_k'; preconditions.guard_bound_bits target=None witness=320; preconditions.reduction_requirement target='full_modular_reduction' witness='product_below_modulus'; modulus_class.residue_class target='power_of_two_shift' witness='single_small_limb'; modulus_class.word_boundary_mersenne target=False witness=True
  x86.bignum_cmul_x86_n9.P_CMUL_X86_N9_CORRECT => v4 witness/target contract mismatch: preconditions.guard_shape target='a_lt_p' witness='a_lt_2exp_k'; preconditions.guard_bound_bits target=None witness=512; preconditions.reduction_requirement target='full_modular_reduction' witness='product_below_modulus'; modulus_class.residue_class target='power_of_two_shift' witness='single_small_limb'; modulus_class.word_boundary_mersenne target=False witness=True
  arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT => v4 witness/target contract mismatch: preconditions.limb_count target=9 witness=6; preconditions.guard_shape target='a_lt_p' witness='a_lt_2exp_k'; preconditions.guard_bound_bits target=None witness=320; preconditions.reduction_requirement target='full_modular_reduction' witness='product_below_modulus'; modulus_class.residue_class target='power_of_two_shift' witness='single_small_limb'; modulus_class.word_boundary_mersenne target=False witness=True
  arm.bignum_cmul_dev_n9.P_CMUL_DEV_N9_CORRECT => v4 witness/target contract mismatch: preconditions.guard_shape target='a_lt_p' witness='a_lt_2exp_k'; preconditions.guard_bound_bits target=None witness=512; preconditions.reduction_requirement target='full_modular_reduction' witness='product_below_modulus'; modulus_class.residue_class target='power_of_two_shift' witness='single_small_limb'; modulus_class.word_boundary_mersenne target=False witness=True
TASK x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT v4_eligible=false
  arm.bignum_tomont_dev_n6.P_TOMONT_DEV_N6_CORRECT => v4 witness/target contract mismatch: modulus_class.residue_class target='multi_limb' witness='single_small_limb'
  x86.bignum_tomont_x86_n6.P_TOMONT_X86_N6_CORRECT => v4 witness/target contract mismatch: modulus_class.residue_class target='multi_limb' witness='single_small_limb'
  arm.bignum_tomont_dev_n9.P_TOMONT_DEV_N9_CORRECT => v4 witness/target contract mismatch: preconditions.limb_count target=6 witness=9; modulus_class.residue_class target='multi_limb' witness='single_small_limb'
```

No id legitimately passes; `v4_eligible=0`, `v4_ineligible=33`,
`previously_v3_eligible=5`, `previously_v3_eligible_still_v4_eligible=0`,
`previously_v3_eligible_now_v4_ineligible=5`, `reserve_spent_this_operation=0`.

## 4. Versioned registry/check outputs

```text
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations.json --check
check: OK total=33 assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v2.json --check
schema tekmerion.reserve-populations/v2
check: OK total=33 assigned_A=3 assigned_B=30 eligible_A=3 eligible_B=0 spendable_total=3 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v3.json --check
schema tekmerion.reserve-populations/v3
check: OK total=33 assigned_A=5 assigned_B=28 eligible_A=5 eligible_B=0 spendable_total=5 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v4.json --check
schema tekmerion.reserve-populations/v4
check: OK total=33 assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v4.json --select A
population A
registry_sha256 33846d4c70ca4b5cb7bb479729e6c135041edf2db772596a4a2f91aa8bff8164
cap 4 max_targets 4
assigned_ids_sorted
eligible_ids_sorted
selected_task_ids
spend_permitted false
spended false
spend_statement no witness-backed eligible Population A id; select nothing and spend nothing
```

`python3 tools/reserve_populations.py --write --schema-version v4 --registry
research/sealed/reserve-populations-v4.json` produced the v4 registry; the CLI
also accepts `--schema-version 4` as an alias.  The v4 registry is a fresh
versioned preregistration under the v4 rule (no v4-matching witness currently),
so its partition has 0 Population A and 33 Population B; the previously v3
eligible 5 ids remain identified in `reserve-populations-v4-eligibility.json`
with exact rejection reasons above.

## 5. Scope/metadata checks

```text
$ python3 tools/reserve_v4_metadata.py --check
check: OK contracts and witness v4 metadata match deterministic derivation
$ python3 tools/reserve_scope.py --class forward_montgomery_conversion
class=forward_montgomery_conversion witness_present=true valid=3 arches=arm,x86 reason=3 valid kernel-checked witness(es) for forward_montgomery_conversion
rc=0
$ python3 tools/reserve_scope.py --class constant_multiply_mod
class=constant_multiply_mod witness_present=true valid=4 arches=arm,x86 reason=4 valid kernel-checked witness(es) for constant_multiply_mod
rc=0
$ python3 tools/reserve_scope.py --schema-version v4 --class forward_montgomery_conversion
v4 class=forward_montgomery_conversion eligible_targets=0 eligible= reason=0 of 3 target(s) have a v4-matching witness
rc=1
$ python3 tools/reserve_scope.py --schema-version v4 --class constant_multiply_mod
v4 class=constant_multiply_mod eligible_targets=0 eligible= reason=0 of 2 target(s) have a v4-matching witness
rc=1
```

## 6. Tests, lint and freeze checks

Full Python suite under the 6G cap (`free -g` recorded available 100G before):

```text
$ tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 222 tests in 31.087s
OK (skipped=1)
cap.sh: group=11831 rc=0 sampled_group_peak_rss_kb=232492 max_process_vmhwm_kb=237552 elapsed_s=31.149
```

Focused reserve tests:

```text
$ python3 -m unittest tests.test_reserve_scope tests.test_reserve_populations -v
Ran 30 tests in 0.357s
OK
```

The 30 focused tests include:

- trivial-small-limb tomont witness rejected for a multi-limb target;
- power-of-two shift witness rejected for a multi-limb target;
- multi-limb witness accepted only when preconditions and modulus class match;
- guarded cmul witness rejected for the `a < p` full-reduction target;
- missing/malformed v4 metadata fails closed;
- old v1/v2/v3 registries verify unchanged;
- deterministic v4 eligibility re-derivation and v4 fixture positive/negative
  paths.

Other checks:

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ git diff --name-only -- src | wc -l
0
$ git ls-tree -r -l 943208c4 -- <implementation paths> | awk '{print $4, $5}' | sort -rn | head -5
99476 research/sealed/reserve-populations-v4.json
85733 tools/reserve_populations.py
52215 tests/test_reserve_populations.py
40525 research/sealed/reserve-populations-v4-witnesses.json
40525 research/axis-a/reserve-shape-witnesses.json
```

All implementation blobs are below the 8,388,608 B hard limit (largest
99,476 B).  `research/DASHBOARD.md`, `research/dashboard.json`, and
`marginal-cost` are refreshed in the follow-up derived-evidence commit after
this receipt is committed, as in prior intake commits.

## 7. Honest limitations

- This is a witness-scope rule change only.  It makes no coverage, admission,
  or mathematical-result claim, and rebuilds no private witness.  T11.115.2
  (real multi-limb/p521-like tomont witnesses) and T11.115.3 (unguarded
  full-reduction cmul witness) remain open.
- The v4 rule adds exact `limb_count` matching in addition to guard shape,
  reduction requirement, residue class, and word-boundary-Mersenne class.  This
  is intentionally stricter and fail-closed; a future real target witness must
  match all of these fields.
- Target contracts are committed derived artifacts produced from the public
  query field in `.bench/problems.json` and public committed classification +
  public modulus definitions.  Regeneration of
  `research/axis-a/reserve-target-contracts-v4.json` requires that public
  `.bench/problems.json` query metadata (the committable contract itself is in
  the tree and checked by tests).
- The public modulus definitions cover the six standard public moduli present
  in the public protocol documentation; an unknown modulus symbol fails
  closed rather than being guessed.
- Classes outside the three supported operation classes remain fail-closed
  (`v4_supported=false`); this task targets the tomont/cmul witness problem.
- No reserve target was spent (`spent` map remains the 7 prior entries; the
  active 33-id reserve is untouched); no proof path was opened or listed.
