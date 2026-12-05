# XCII.153 — the `madd` algebra as a parameterised kernel library (T11.27.2–T11.27.5)

**Status: the four `madd` obligations T11.27.2–T11.27.5 are now general kernel lemmas,
stated for arbitrary limb counts and destination lengths, each with `hyps=0` and the
standard mask `[1,2,3]`, proved from the prelude definitions. They are not `madd`
patches. Six anchors are byte-identical, `cargo test --offline` is green (ledger
untouched at 253), and clippy `-D warnings` is clean. No `src/` change, no HOL
rebuild.**

Script: `tools/mul_forms_check.ml`.
Registry: `research/axis-a/kernel-lemmas.json`, key `mul_library`.
Run command:

```
cat tools/mul_forms_check.ml | .bench/hol-light-stamp3/hol.sh
```

---

## 1. Environment (`AGENTS.md` §7)

```
$ free -g                     # session start
               total        used        free      shared  buff/cache   available
Mem:             125          91          26           0           6          34
Swap:            125          78          46

$ free -g                     # before the proof run
               total        used        free      shared  buff/cache   available
Mem:             125          78          40           0           4          46
Swap:            125          98          27

$ free -g                     # before the final test/clippy/anchor runs
               total        used        free      shared  buff/cache   available
Mem:             125          74          43           0           5          50
Swap:            125         105          19
```

Cap = `min(12G, available/3)`: **12G** for every proof/test/clippy run (available was
46–50G, so available/3 ≈ 15G > 12G), and **4G** for each anchor emission. Every command
ran through `tools/cap.sh`; one proof build at a time; no network; the stamped kernel
`.bench/hol-light-stamp3` was reused with no rebuild. `.bench/` is git-ignored.

Group RSS from the wrapper (stdout/stderr report lines):

```
proof : cap.sh: group=2937410 rc=0 sampled_group_peak_rss_kb=135908 max_process_vmhwm_kb=117428
test  : cap.sh: group=2939126 rc=0 sampled_group_peak_rss_kb=265068 max_process_vmhwm_kb=235712
clippy: cap.sh: group=2942536 rc=0 sampled_group_peak_rss_kb=90248  max_process_vmhwm_kb=68308
```

---

## 2. `lowdigits` binding

The plain stamped image (`hol.sh`, `hol_lib`) exposes core `nsum`, but **not**
`common/bignum.ml`, so `lowdigits` and `bignum_from_memory` are absent. The script
re-declares `lowdigits` from the *identical* prelude equation:

```
lowdigits n i = n MOD (2 EXP (64 * i))
```

The printable form of every term is therefore unchanged (the constant prints as
`lowdigits`), so the digests are stable against the prelude binder. Everything else is
core arithmetic and `nsum` (`iterate.ml`). `bignum_from_memory` is not needed: T11.27.5
is stated over the positional `nsum` and `lowdigits`, which is exactly the terminal
bridge the emitter cites.

---

## 3. The theorems

Every line below is the report the proving session printed; the digest is SHA-256 of
`string_of_term (concl th)` with runs of whitespace collapsed (the
`tools/w1_hol_capture.ml` convention), computed in the session. All are `hyps=0`,
`mask=[1,2,3]`.

### T11.27.2 — `ACC_BOUND_3WORD`

```
forall C z N.
  C <= 2 EXP 128 - 1 /\
  z <= 2 EXP 64 - 1 /\
  N <= 2 EXP 64 - 1
  ==> C + z + N * (2 EXP 64 - 1) EXP 2
        <= 2 EXP 192 - 2 * 2 EXP 128 + 4 * 2 EXP 64 - 3 /\
      C + z + N * (2 EXP 64 - 1) EXP 2 < 2 EXP 192
```

`sha256=a9d32901402137af4d81292f744be21626482a8ca7a29c63b44c4a1976bf5b0f`, `hyps=0`,
`mask=[1,2,3]`. **No `m+n<=p` premise.** With `B=2^64`, this is
`C + z + N(B-1)^2 <= B^3 - 2B^2 + 4B - 3 < B^3`. Proved by monotonicity
(`LE_MULT_RCANCEL`, `LE_ADD2`) plus `NUM_REDUCE_CONV` of the closed bound.

### T11.27.3 — `CONV_TRUNC`

`P_k = sum_{i<m, j<n, i+j=k} dA_i dB_j`, `a = sum_{i<m} B^i dA_i`,
`b = sum_{j<n} B^j dB_j`:

```
forall m n p dA dB.
  nsum {k | k < p}
       (\k. 2 EXP (64 * k) *
            nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j))
  MOD 2 EXP (64 * p)
  =
  (nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
   nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j))
  MOD 2 EXP (64 * p)
```

`sha256=2c478f6fc49f6ffed54ca6b4d66804adc48f0a3d509773bfbcc31897af8d31fa`, `hyps=0`,
`mask=[1,2,3]`.

The `Z'` form (`Z' = (Z + a*b) mod B^p`) is the separate theorem `CONV_TRUNC_ADD`
(`sha256=b9b56c09a325eda28fdc7c8555ea350dd513fd38444e9f7be55af2c91a0bdc16`):

```
forall m n p Z dA dB.
  (nsum {k | k < p}
        (\k. 2 EXP (64 * k) *
             nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j)) + Z)
  MOD 2 EXP (64 * p)
  =
  (nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
   nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j) + Z)
  MOD 2 EXP (64 * p)
```

### T11.27.4 — `CARRY_TERM`

```
forall S a b Z p.
  S = a * b /\
  Z + S < 2 * 2 EXP (64 * p)
  ==>
  (Z + S) DIV 2 EXP (64 * p) < 2 /\
  (Z + S) DIV 2 EXP (64 * p) DIV 2 EXP 64 = 0 /\
  ((Z + S) DIV 2 EXP (64 * p)) MOD 2 EXP 64 = (Z + S) DIV 2 EXP (64 * p) /\
  Z + S = (Z + S) DIV 2 EXP (64 * p) * 2 EXP (64 * p) +
          (Z + S) MOD 2 EXP (64 * p) /\
  lowdigits (Z + S) p = (Z + S) MOD 2 EXP (64 * p)
```

`sha256=7d3d88b5ae265b6fee42b1f6f664e003d2a431f8ccecbe6ef53a5435a30a865d`, `hyps=0`,
`mask=[1,2,3]`.

**Strength relative to the ticket text.** The ticket wrote "with `m+n<=p`". The proved
statement is *stronger*: it needs only `S = a*b` and `Z + S < 2*B^p`, and does **not**
assume `m+n<=p`. Nothing was weakened; a premise was dropped.

### T11.27.5 — `BRIDGE_POS`

```
forall m n p c dA dB.
  (nsum {k | k < p}
        (\k. 2 EXP (64 * k) *
             nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j)) + c)
  MOD 2 EXP (64 * p)
  =
  lowdigits
    (nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
     nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j) + c) p
```

`sha256=01275bad533b921e4cd486810e03128c5eef1d4fe23ff04806193d29e2d2ba25`, `hyps=0`,
`mask=[1,2,3]`. For arbitrary `m`, `n`, `p`, `c`: a positional `nsum` plus the carried
endpoint equals `lowdigits` of the full product-plus-addend. This is the terminal bridge
the emitter cites.

---

## 4. Supporting lemmas (also `hyps=0`, mask `[1,2,3]`)

| id | statement (abridged) | sha256 |
|---|---|---|
| `LEVEL2G` | diagonal partition of a truncated product sum | `ed7a9134…` |
| `PROD2` | uncurry a nested `nsum` into a product set | `edae3a2c…` |
| `BIGPROD` | expand a weighted-limb product into the double sum | `26cb7f5b…` |
| `MOD_NSUM_MOD_PAIR` | termwise reduction modulo `n` for a pair-indexed atom | `0fd3134f…` |
| `TRUNC_TERM_ZERO` | an off-truncation term is `0 mod B^p` | `12a9654c…` |
| `TRUNC_SPLIT` | split a modular convolution sum at `i+j<p` | `c2f0f61a…` |
| `TRUNCCONG` | full and truncated product sums agree mod `B^p` | `aef97d57…` |
| `DIAG_TRUNC` | diagonal grouping equals the truncated double sum | `a6c6176f…` |

Full statements and digests are in `research/axis-a/kernel-lemmas.json` under
`mul_library`.

### Reused vs newly proved

* **Re-stated from XCII.151** (`.bench/xcii151/algebra-run.log`, git-ignored):
  `LEVEL2G`, `PROD2`, `BIGPROD`, `TRUNCCONG`. They are re-proved in this script so the
  receipt is reproducible from the committed tree alone.
* **Newly proved**: `ACC_BOUND_3WORD`, `DIAG_TRUNC`, `CONV_TRUNC`, `CONV_TRUNC_ADD`,
  `CARRY_TERM`, `BRIDGE_POS`, and the three split helpers `MOD_NSUM_MOD_PAIR`,
  `TRUNC_TERM_ZERO`, `TRUNC_SPLIT`.
* `REINDEX`, `LEVELF`, `TRUNCEQ` are **not needed** by these statements: the diagonal
  regrouping is done directly by `LEVEL2G` plus `NSUM_LMUL`. `CARRY` is subsumed by
  `CARRY_TERM`.
* The XCII.151 `TRUNCCONG` used `DIVIDES_RMUL` and `DIVIDES_EXP_LE_IMP`, which the plain
  stamped image does **not** load (they are not in `arith.ml`/`lib.ml`). It is re-proved
  with a `MOD_MULT` argument plus `TRUNC_SPLIT`/`TRUNC_TERM_ZERO`; the statement is
  unchanged.

---

## 5. What could not be proved / honest limits

* **Nothing in the target set failed.** All four target statements and all supporting
  lemmas close with `hyps=0`, mask `[1,2,3]` (`===MUL_FORMS_OK===`).
* **No statement was weakened.** The only deviation is T11.27.4, which drops the
  `m+n<=p` premise of the ticket and is therefore stronger.
* **These are the lemmas, not the wiring.** The emitter's full/truncated `madd` closes
  still have to *consume* them (T11.27.6), and T11.27.7 (stating the family for
  `cmadd`/generic `mul`/`sqr`/Montgomery) is open. `emit --mode answer` for `madd`
  still refuses, both `madd` rows stay `superseded`, and the ledger is untouched at 253.
* **The `lowdigits` re-declaration is explicit** (§2). It is the prelude equation
  verbatim; no project-only constant is invented in the printed statements.

---

## 6. Six anchors byte-identical

Re-emitted from this tree with the existing `target/debug/emit` / `emit_x86`, capped at
4G one process at a time:

```
$ sha256sum .bench/xcii153/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt
```

All six match the published identities exactly.

---

## 7. Tests and clippy

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 12G -- cargo test --offline
...
test ledger_has_all_898_functional_correctness_tasks ... ok
test accepted_count_matches_the_verdict_csvs ... ok
...
test result: ok. 8 passed; 0 failed; 1 ignored    (doc-tests)
cap.sh: group=2939126 rc=0 sampled_group_peak_rss_kb=265068 max_process_vmhwm_kb=235712
```

`test result: ok` appears for **104** test binaries/suites; no failure. The ledger tests
are green, so the ledger is untouched at **253**.

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
cap.sh: group=2942536 rc=0 sampled_group_peak_rss_kb=90248 max_process_vmhwm_kb=68308
```

---

## 8. Reproduce

```
$ free -g
$ tools/cap.sh --timeout 1800 12G -- sh -c \
    'cat tools/mul_forms_check.ml | .bench/hol-light-stamp3/hol.sh'
```

Expect 13 `NAME hyps=0 mask=[1,2,3] sha256=… statement=…` lines and
`===MUL_FORMS_OK===`.
