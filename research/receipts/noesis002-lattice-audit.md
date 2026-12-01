# NOESIS.002 — primary-source audit of the Anthropic lattice formalisation

Status: inspection only. No Lean build, no `lake`, no `cargo`, no proof run.
Everything below was read from, or produced by a command against, the artefact
cloned at the pinned revision under the git-ignored `.bench/` tree.

Working root: `/mnt/1tb_kingston/Tekmerion` (branch `staging`, base HEAD `e92d7a3`).
Artefact: `/mnt/1tb_kingston/Tekmerion/.bench/noesis002/formal-math`.

---

## 1. Acquisition and environment

Commands actually run (verbatim), with key output:

```sh
cd /mnt/1tb_kingston/Tekmerion
git --no-pager rev-parse --abbrev-ref HEAD
git --no-pager rev-parse HEAD
git check-ignore -q .bench && echo BENCH_IGNORED_OK
mkdir -p .bench/noesis002
git init -q .bench/noesis002/formal-math
cd .bench/noesis002/formal-math
git remote add origin https://github.com/anthropics/formal-math
git -c protocol.version=2 fetch --depth 1 origin 487d55985d80f85f6b749248c513ec43eae38336
git checkout -q --detach FETCH_HEAD
git rev-parse HEAD
du -sh .bench/noesis002
```

Output:

```
staging
e92d7a3a058eeff9007a77167086ac529d82a86a
BENCH_IGNORED_OK
From https://github.com/anthropics/formal-math
 * branch            487d55985d80f85f6b749248c513ec43eae38336 -> FETCH_HEAD
487d55985d80f85f6b749248c513ec43eae38336
126M	/mnt/1tb_kingston/Tekmerion/.bench/noesis002
```

- Checked-out revision: **`487d55985d80f85f6b749248c513ec43eae38336`** (equals the reference).
- Clone size: **126 MB** (`du -sh`), below the ~6 GB stop threshold. No `--filter` was needed.
- Disk at audit: `/dev/nvme1n1p1 1.3T total, 192G available`.
- Memory at audit: `total 125, free 90, available 97` (GB). (The prompt's "75 GB free" is stale; this is the observed value.)

### Licence

`lattices/LICENSE`, lines 1–2:

```
                                 Apache License
                           Version 2.0, January 2004
```

Actual licence: **Apache License, Version 2.0**.
`lattices/NOTICE` states: "This product is licensed under the Apache License, Version 2.0 … The papers are included under the Apache License, Version 2.0." `README.md:88`: "Apache 2.0; see [LICENSE](LICENSE) and [NOTICE](NOTICE)."

### Toolchain and dependency identity (artefact)

`lattices/lean-toolchain` (1 line, exact string):

```
leanprover/lean4:v4.34.1
```

Other projects in the same repo pin different toolchains (`3sum-apsp`, `vp-vnp`, `eth`: `v4.33.1`; `zeta23`: `v4.33.0-rc2`). **The lattice artefact is `v4.34.1`.**

`lattices/lake-manifest.json` (`version: 1.2.0`) pins:

| package | rev | url |
|---|---|---|
| mathlib | `d13f23b723b8a846827a245b89c10fc7d3f11612` | `leanprover-community/mathlib4` |
| plausible | `118aa17ee84656b8bd727fef7c458ee8c833385c` | `leanprover-community/plausible` |
| LeanSearchClient | `ddf04cf3949fa556442341e87d47f9f6e6074707` | `leanprover-community/LeanSearchClient` |
| importGraph | `e928b72544873815af278d38681b31c0293588e3` | `leanprover-community/import-graph` |
| proofwidgets | `106ff4fafc74ef4ac99d81dbf3ab399118f497a5` | `leanprover-community/ProofWidgets4` |
| aesop | `355695d523e41d0554926416cba2a2b3544fbbc9` | `leanprover-community/aesop` |
| Qq | `6a489d9af5d0c47e5b259e2e8bcdfc1811b5a259` | `leanprover-community/quote4` |
| batteries | `f2effa3d803fda822b1f97b806c47cf2adfbcbc2` | `leanprover-community/batteries` |
| Cli | `e92c9f15fdfacc8536f31cfb3b7ad26c3c8cd204` | `leanprover/lean4-cli` |

`lattices/lakefile.toml` declares `autoImplicit = false`, `relaxedAutoImplicit = false`, and marks `CryptoDefs`, `ConsistencyDefs`, `PaperDefs`, `PaperDetails`, `Challenge` as trusted; `Solution`, `CryptoMeta`, `Crypto`, `QL`, `QLMeta` as untrusted.

---

## 2. Path inventory (actual presence, size, hash)

All of the paths named in the brief exist. `find lattices -maxdepth 2 -type d` confirmed:
`Challenge/`, `ConsistencyDefs/`, `CryptoDefs/`, `docs/`, `PaperDefs/` (+`Common`, `P01`), `PaperDetails/` (+`Common`, `P01`–`P04`), `papers/`, `proof/`, `scripts/`, `Solution/`.

Per-file (line count and SHA-256; run from `lattices/`):

| Path | lines | SHA-256 |
|---|---:|---|
| `PaperDefs/P01/Cases.lean` | 548 | `d0cf96b68484ba68d7cf947e7cb15d2b48d863ba7855ed7133b0d56327c7f71b` |
| `PaperDefs/P01.lean` | 60 | `b79041eb9d28f9a539396bd1e8a5bee8427855f84838dcbe6df96d3a67f2c679` |
| `PaperDefs/README.md` | 38 | `74e814900d92ff46a9b74ee64469a44bb9dd05bd5e8ec933ce77b4586ad45ab4` |
| `PaperDefs/Common/Lattices.lean` | 625 | `b97fb3de4adce96d59e8ae17713bac749664b2f9468ffe31a8a58ca041a0b1ca` |
| `PaperDetails/P01/Cases.lean` | 98 | `4fd5b25314b3875584a8a2807a8e510069983281a2c88981c671415669b27bed` |
| `PaperDetails/P01/PartTwo.lean` | 476 | `92ab83d651efb527a0f65a6854aaa302e270232832af3c21809591ecc7dfc9b8` |
| `PaperDetails/P01/ModulePrograms.lean` | 261 | `5ee1db8d0a0cd78e51a62e67f96a8568dd42d120ef7834b7ece858a2f5148166` |
| `PaperDetails/P01/Families.lean` | 83 | `daa258dae5b2ac6d7f2c762c8f93eaf26c6fcd4a5c322b5bc441cae5c950d1d2` |
| `Challenge/Machine.lean` | 357 | `4fe72231fade040c2d0c1f085db92e881972d096d4dafe8daf74e61b9ed541e0` |
| `Challenge/Paper1.lean` | 484 | `8721154260b4327419482a9bdf924b6c2c267355e1e2dd28b53a660f75838f43` |
| `Challenge/Papers2to4.lean` | 376 | `e1eee61a0af2d8a3025125b515baafa55dd5fbaf650c92a7b69811c5fb90aa20` |
| `Solution/Machine.lean` | 9 | `35e06b1484f40137ba19e3368980e9fb4d73d6f47ea9faa02fe5411adc770699` |
| `Solution/Paper1.lean` | 52 | `f10ddc147895600032eb3b7be43829eefe8798fb286e2d3c80af2ecadcef39f9` |
| `Solution/Papers2to4.lean` | 23 | `ff8f2aa7a01990638b9a3c91a00b328da125e166bac607d22fc4ae34240f538c` |
| `CryptoDefs/Foundations.lean` | 697 | `d6726dab4185e192b02f592ba8b885b33a85fd6750589351461419f72cc72b1b` |
| `CryptoDefs/Problem.lean` | 130 | `f8f6385fd0f33197c7e52f73533f7ab1be65af2d5b52bb50a52056f75233ee1e` |
| `CryptoDefs/HostProgram.lean` | 70 | `d9014bb6c166dd00a5ff7a57f14c65dc5f5f5801cdf04b55d4989f8d06c69c9b` |
| `docs/departures.md` | 44 | `d147659eed4902321af6777c853db2f36fb3c69b23b082bf86fe71c9c77b1fcc` |
| `docs/INDEX.md` | 763 | `196da1bfe8764c7859785cf36c5e37c314605d58ce7749d6b02857f77ce234cf` |
| `comparator-machine.json` | 75 | `d13ce5a45db46fa4da993a58c5298cd945e3bb14a9a2235bfaf41baa44a3ec52` |
| `comparator-paper1.json` | 197 | `72b845a02476e67f2e80c8adc7a3f55c6d952b5393da983097406d3cc795bdc3` |
| `comparator-papers2to4.json` | 149 | `449cc26a1dafdfa7374d172ca0d5154297bafac151ae291ba38f697f536a7948` |
| `README.md` | 88 | `646a341e253ee4ec388eaa2ea25fc81d8c5284d1838b74d12b96c40da096f4bf` |
| `lean-toolchain` | 1 | `d5edba4e4b8faad9c1baeadb265716d20d03be4d1a2647dc5e35b0c0325bea7b` |
| `lake-manifest.json` | 117 | `a9c12287a08807b42df70546b5c11ac151baa2f8c9cc2d0f419789e92e978d6c` |

Directory digests (deterministic; command: `find <dir> -type f -print0 | sort -z | xargs -0 sha256sum | sha256sum`):

| Dir | files | bytes | digest |
|---|---:|---:|---|
| `CryptoDefs/` | 8 | 52996 | `5caaddace9634a28d3562003813bedc0c805fa4249e71b777516daba9ed217a5` |
| `Challenge/` | 3 | 82765 | `8b47435817cf90b8e54acef240255466423a3b0fc6df2818d6f986a28d375c30` |
| `Solution/` | 3 | 2643 | `447d3dc53d1e667f81fb99024dd072ccbbe5eac2868374a0061a756ce3d742d5` |
| `ConsistencyDefs/` | 7 | 17914 | `e1d88cf88932f5bceef545bdea3536246a8279d781c4abe41e95a41ce04c8f11` |
| `docs/` | 2 | 200740 | `3354f50cde5dd137011aa3ee0c428e774b53cdd5608103ccbb873c87db29703d` |
| `PaperDefs/P01/` | 8 | 176930 | `6fa129f83e440f6824302163e1216e31d6a26a384ca57c6b8bf19c2b1defd8e7` |
| `PaperDetails/` | 170 | 723087 | `cced7c99bd8af06b1afc2bcb47c955d6d19715748d49621c32587481608480bc` |

### What each actually contains (from reading, not filenames)

- **`CryptoDefs/`** — the trusted machine definition. `Foundations.lean` defines 64-bit words (`wordBits := 64`), the ALU op set, the qubit bank (`QState`, `QBank`), the six-gate set, and the step/exec semantics. `Problem.lean` defines resources (`Uses`), `Arity`, `Problem`, `successProb`, `adv`. `HostProgram.lean` encodes reductions/reductions-as-data. README calls it "the trusted definitions" and says it imports only Mathlib and Batteries.
- **`PaperDefs/P01/Cases.lean`** — eight short `def … : Prop` statements of paper-1 results, with fixed degree/width parameters; the two scheme families live here (see §3).
- **`PaperDetails/`** — 170 files of further/detailed statements (the `_detailed` forms, Tables, Families). Not proofs.
- **`Challenge/`** — three files, one theorem per compared statement with `by sorry` in place of the proof. `Machine.lean` ties the machine to Turing machines/circuits; `Paper1.lean` and `Papers2to4.lean` hold the paper theorems.
- **`Solution/`** — three tiny files that import the proofs and add nothing (`Solution/Machine.lean` imports `CryptoConsistency`, etc.).
- **`ConsistencyDefs/`** — definitions only (Turing machines, uniform circuits, oracles, classes, strings). README: "The folder imports Mathlib and `CryptoDefs` only. The proofs are in `../proof/CryptoConsistency/`."
- **`docs/departures.md`** — 44 lines; the "informal paper ≠ formal statement" register (see §5).
- **`docs/INDEX.md`** — 763 lines; maps each printed item number to Lean declarations.
- **`comparator-*.json`** — three Comparator configurations (see §6).

---

## 3. Exact formal statements (verbatim, with line numbers)

Root for all paths below: `.bench/noesis002/formal-math/lattices/`.

### 3.1 ML-KEM-like key-recovery family

`PaperDefs/P01/Cases.lean:508-515`:

```lean
/-- One quantum program, told the degree and the rank, which determines the parameter set, finds the secret key for all
coins of key generation but a fraction `2^(-n / 2^17)`, in time `2^(O(log² n))`, for all parameter sets, all powers of
two `n ≥ 2^29` and all primes `13 n ≤ q ≤ 2ⁿ` (the standard has `3329 = 13 · 256 + 1`). -/
def KeyRecoveryInFamiliesTheorem : Prop :=
  ∃ program : QuantumProgram, ∃ c : ℕ, ∀ p ∈ parameterSets,
    ∀ n ≥ 2 ^ 29, n.isPowerOfTwo → ∀ q ∈ Set.Icc (13 * n) (2 ^ n), q.Prime →
      program.SolvesAllInstancesButFraction (keyRecovery p n q) (told := [n, p.rank]) (time := 2 ^ (c * n.log2 ^ 2))
        (fraction := 2 ^ (-(n : ℝ) / 2 ^ 17))
```

`PaperDefs/P01/Cases.lean:274-280` defines `ParameterSet (rank η₁ η₂ du dv)` and
`parameterSets := [⟨2, 3, 2, 10, 4⟩, ⟨3, 2, 2, 10, 4⟩, ⟨4, 2, 2, 11, 5⟩]` (ML-KEM-512/768/1024).

### 3.2 ML-KEM-like message-recovery family

`PaperDefs/P01/Cases.lean:517-528`:

```lean
/-! For ciphertexts, `dv` is taken literally; `du` only bounds the rounding step of `u`:
`q / 2^uBits ≤ 3329 / 2^du`. The printed bounds for the rounding errors follow from this. -/

/-- One quantum program, told the degree and the rank, finds every message, each for all coins of key generation and
encryption but a fraction `2^(-n / 2^19)`, in time `2^(O(log² n))`, for all parameter sets, all powers of two
`n ≥ 2^30`, all primes `13 n ≤ q ≤ 2ⁿ` and all `uBits ≤ n` that compress `u` no more than the standard does. -/
def MessageRecoveryInFamiliesTheorem : Prop :=
  ∃ program : QuantumProgram, ∃ c : ℕ, ∀ p ∈ parameterSets,
    ∀ n ≥ 2 ^ 30, n.isPowerOfTwo → ∀ q ∈ Set.Icc (13 * n) (2 ^ n), q.Prime →
      ∀ uBits ≤ n, 2 ^ p.du * q ≤ 3329 * 2 ^ uBits → ∀ message,
        program.SolvesAllInstancesButFraction (messageRecovery p n q uBits message) (told := [n, p.rank])
          (time := 2 ^ (c * n.log2 ^ 2)) (fraction := 2 ^ (-(n : ℝ) / 2 ^ 19))
```

### 3.3 ML-DSA-like key-recovery family

`PaperDefs/P01/Cases.lean:532-544`:

```lean
/-! For ML-DSA the output is `s₁`; `s₂ - t₀` follows from `s₁`, `A` and `t₁`. The printed condition on the second
moments of the rounding errors follows from `q ≥ 32736 n`. -/

namespace MLDSALike

/-- One quantum program, told the degree and the number of rows, which determines the parameter set, finds `s₁` for all
coins of key generation but a fraction `2^(-n / 2^15)`, in time `2^(O(log² n))`, for all parameter sets, all powers of
two `n ≥ 2^30` and all primes `32736 n ≤ q ≤ 2ⁿ` (the standard has `8380417 = 32736 · 256 + 1`). -/
def KeyRecoveryInFamiliesTheorem : Prop :=
  ∃ program : QuantumProgram, ∃ c : ℕ, ∀ p ∈ parameterSets,
    ∀ n ≥ 2 ^ 30, n.isPowerOfTwo → ∀ q ∈ Set.Icc (32736 * n) (2 ^ n), q.Prime →
      program.SolvesAllInstancesButFraction (keyRecovery p n q) (told := [n, p.rows]) (time := 2 ^ (c * n.log2 ^ 2))
        (fraction := 2 ^ (-(n : ℝ) / 2 ^ 15))
```

`PaperDefs/P01/Cases.lean:384-389`: `ParameterSet (rows columns η)` and
`parameterSets := [⟨4, 4, 2⟩, ⟨6, 5, 4⟩, ⟨8, 7, 2⟩]` (ML-DSA-44/65/87).

### 3.4 Supporting definitions used above

`PaperDefs/P01/Cases.lean:83` — the type of programs:

```lean
abbrev QuantumProgram : Type 1 := Prog (Adjoin Empty) Empty
```

`PaperDefs/P01/Cases.lean:89-102` — the success predicates:

```lean
def ForAllButFraction (fraction : ℝ) {α : Type} [Fintype α] (holds : α → Prop) : Prop :=
  Nat.card {x // ¬holds x} ≤ fraction * Fintype.card α
...
def SolvesEveryInstance : Prop := ∀ x, 2 / 3 ≤ problem.successProb program told time x

/-- The same on all instances but at most this fraction of them. -/
def SolvesAllInstancesButFraction [Fintype problem.Inst] (fraction : ℝ) : Prop :=
  ForAllButFraction fraction fun x => 2 / 3 ≤ problem.successProb program told time x
```

`PaperDefs/P01/Cases.lean:316-322` (`keyRecovery`) and `364-371` (`messageRecovery`) define the problem instances: key recovery is scored by `∀ i j, read n y i j = key.s i j`; message recovery is scored by `output = message`. Both use `oracle := nofun`.

### 3.5 The "printed" family statements (different shape)

`PaperDetails/P01/Families.lean:39-45` — membership in a family:

```lean
/-- A member of the family: `n = 2^a ≥ 256`, a prime `q`, and a rounding `χ`. -/
structure Family.Member (F : Family) (a : ℕ) {q : ℕ} (χ : ZMod q → ℤ) : Prop where
  degree : 8 ≤ a
  prime : q.Prime
  ratio : F.ratio * 2 ^ a ≤ q
  range : ∀ y, F.lo ≤ χ y ∧ χ y ≤ F.hi
  moment : ∑ y ∈ Finset.range q, χ y ^ 2 ≤ 1.005 * F.moment * q
```

`PaperDetails/P01/ModulePrograms.lean:164`: **"«All sufficiently large `n`» is `n ≥ 2^30`."**
`SolvesFamily` (`:206-215`) and `IdentifiesInFamily` (`:221-229`) both gate on `30 ≤ a`
(i.e. `n = 2^a ≥ 2^30`) and, in `SolvesFamily`, on `q.log2 ≤ x.n`.

`PaperDetails/P01/PartTwo.lean:330-333`:

```lean
def Statement_parameterFamilies : Prop :=
  ∀ F ∈ KEM.families, SolvesFamily F ∧ ∀ P V C radius, IsProgramOfTheoremC P V C radius → IdentifiesInFamily P C F
```

Note: the short `Cases` theorem's docstring (`Cases.lean:504`) says "The printed form is
`Statement_parameterFamilies` in `PaperDetails.P01.PartTwo`." The actual
`Statement_parameterFamilies` is a *different proposition shape* (quantifying over
`KEM.families` and asserting `SolvesFamily`/`IdentifiesInFamily`), not literally the same
statement as `KeyRecoveryInFamiliesTheorem`. See discrepancy D3.

### 3.6 Computational model and assertion type

- **Model label.** `README.md:20`: "Algorithms are programs of a quantum word RAM, defined in about 1,000 lines in `CryptoDefs/`, and time is the number of its steps."
- **Formal model.** `CryptoDefs/Foundations.lean:16-19`: "The machine: a classical register machine that controls a bank of qubits (Knill's QRAM); … Data registers hold 64-bit words, address registers hold naturals. A program is a flat list of instructions without a data stack; frames nest by `call` and `qcall` only, and all count on one clock. There are six gates and no quantum-addressed memory. A measurement keeps both branches."
- **Coins.** `CryptoDefs/Problem.lean:92`: `abbrev Arity.withCoin (ar : Arity Ω Ξ) : Arity (Adjoin Ω) Ξ := ar.adjoin ⟨0, wordBits, 1⟩`. The proofs use `P.long.withCoin` (`proof/QL/Papers/P01/Cases.lean:64`).
- **Assertion type.** Each family statement is `∃ program : QuantumProgram, ∃ c : ℕ, …` with a time bound `2 ^ (c * n.log2 ^ 2)`. It asserts **existence** of a program and a constant together with an **asymptotic** step bound (there is no closed numeric cost and no `O()` term inside the statement; the `∃ c` supplies the asymptotic slack). The explicit named program is constructed separately, e.g. `proof/QL/Named/MinimalKEM.lean:18` (`keyFinder := keyFinderData.1.long.withCoin`); the "executes the printed algorithm" predicate is `ExecutesKeyText` at `proof/QLStatement/P01/Witnesses.lean:50-53`.

---

## 4. Verdicts on the intake prose

Each line checks one prose claim against the source.

```
VERDICT: The ML-KEM-like key-recovery family theorem's degree restriction is n ≥ 2^29 — CONFIRMED, source: lattices/PaperDefs/P01/Cases.lean:513, quote: "∀ n ≥ 2 ^ 29, n.isPowerOfTwo → ∀ q ∈ Set.Icc (13 * n) (2 ^ n), q.Prime →"
VERDICT: The ML-KEM-like message-recovery family theorem uses n ≥ 2^30 — CONFIRMED, source: lattices/PaperDefs/P01/Cases.lean:525, quote: "∀ n ≥ 2 ^ 30, n.isPowerOfTwo → ∀ q ∈ Set.Icc (13 * n) (2 ^ n), q.Prime →"
VERDICT: The hypotheses include n a power of two; q prime; 13n ≤ q ≤ 2^n — CONFIRMED (for both ML-KEM theorems), source: lattices/PaperDefs/P01/Cases.lean:513 and :525, quote: "n.isPowerOfTwo → ∀ q ∈ Set.Icc (13 * n) (2 ^ n), q.Prime →"
VERDICT: The ML-DSA-like family statement has its own degree, modulus and scheme-family hypotheses — CONFIRMED, source: lattices/PaperDefs/P01/Cases.lean:542, quote: "∀ n ≥ 2 ^ 30, n.isPowerOfTwo → ∀ q ∈ Set.Icc (32736 * n) (2 ^ n), q.Prime →"
```

Qualifications a reader must not drop (these do not change the verdicts, but they are part of the statements):

- All four `n ≥ …` bounds are conjoined with `n.isPowerOfTwo`; the quantified objects are powers of two only.
- The quantifier is `∀ p ∈ parameterSets` — exactly three fixed ML-KEM sets and three fixed ML-DSA sets, not an arbitrary scheme family.
- The conclusion is `SolvesAllInstancesButFraction … (fraction := …)`, i.e. **all but a fraction**, not "all instances":
  `2^(-n/2^17)` (KEM key), `2^(-n/2^19)` (KEM message), `2^(-n/2^15)` (DSA key).
- Message recovery adds two hypotheses absent from key recovery: `∀ uBits ≤ n, 2 ^ p.du * q ≤ 3329 * 2 ^ uBits` and `∀ message`.
- `q.Prime` is present in all three, together with the two-sided interval `Set.Icc (lower) (2 ^ n)`.

---

## 5. Departures (`docs/departures.md`, read in full)

The file is 44 lines. Departures that bear on an applicability checker:

**(a) Parameter/degree restrictions**

- `:17` — "`P01/Cases.lean` has simplified forms with success probability 2/3 (for 9.1, on average over the instance). Its statements on square Module-LWE and on schemes like ML-KEM and ML-DSA make the abstract and Section 12.5 concrete, **with thresholds (n ≥ 2^29 or 2^30 for the schemes) that the paper leaves unnamed**."
  → The `2^29`/`2^30` thresholds are **introduced by the formalisation**, not printed in the paper. The short statements are *simplified forms*.
- `:14` — "The hypothesis (Sampler) of Part 2 is discharged, so it does not appear in the statements."
- `:10` — "Each statement has its own constants where the text shares one. 'Sufficiently large' has explicit values, some very large, in the explicit programs."

**(b) ML-KEM vs ML-DSA differences**

- No separate bullet; the difference is visible only in the source: ML-KEM uses `13 · n` and `3329`, ML-DSA uses `32736 · n` and `8380417` (see §3 and `Families.lean:48,57`).
- `:17` treats "schemes like ML-KEM and ML-DSA" together but notes the differing thresholds.

**(c) Asymptotic vs concrete**

- `:5` — "The statements count steps of the machine in `CryptoDefs/`. Paper 1 counts bit operations and gates; its explicit exponents are stated here for steps."
- `:35` (paper 4) — "The factors Õ(·) and n^(1+1/k+o(1)) of the abstract are represented by the explicit factors of 1.2, 1.3 and 1.4."
- `:10` — "sufficiently large" replaced by explicit (very large) values.

**(d) Oracle / expected-runtime / model differences**

- `:6` — "`PaperDefs/` states that a program with the printed properties and bounds exists. That an explicit program follows the printed algorithm is stated in `proof/QLStatement/`: it records the printed values and makes the printed calls and random choices, in order; the work between these events is not fixed."
- `:7` — "Where a paper cites a task without an algorithm (Hermite normal forms, roots of polynomials, sampling from random bits), the programs use a method of ours."
- `:8` — "Programs run on X, H, S, T, CNOT and Toffoli. Circuits that a program writes out are over the printed gate set, or over any standard one."
- `:9` — "Real numbers are rationals or finitely many digits. A program is told the length of its input, and some are told a rank or a bound as well; the statements show which."
- `:40` — "`Challenge/Machine.lean` ties programs without oracles to Turing machines and uniform circuits up to polynomial factors; classical oracle programs are tied in `proof/QL/Consistency/`. **Quantum programs with oracles, the oracle programs of paper 1 and expected time are defined on the machine only.**"
- `:23` — "A quantum algorithm is a classical program that has circuits run, as in Section 19.1; the form on the quantum machine is in `PaperDetails/`."

**(e) Other**

- `:44` — "Remark 25.20 of paper 1 (open questions) and Remark 6.4 of paper 4 (a heuristic); outlines of proofs and comparisons with the literature."

---

## 6. Comparator and machine model

### 6.1 Comparator configurations

All three configs share these top-level keys (verified by parsing the JSON):
`challenge_module`, `solution_module`, `theorem_names`, `permitted_axioms`, `enable_nanoda`.

| Config | challenge → solution | `theorem_names` | `permitted_axioms` | `enable_nanoda` |
|---|---|---|---|---|
| `comparator-machine.json` | `Challenge.Machine` → `Solution.Machine` | 63 | `propext`, `Quot.sound`, `Classical.choice` | `true` |
| `comparator-paper1.json` | `Challenge.Paper1` → `Solution.Paper1` | 185 | same three | `true` |
| `comparator-papers2to4.json` | `Challenge.Papers2to4` → `Solution.Papers2to4` | 137 | same three | `true` |

What they check (from `README.md:58` and `.github/scripts/comparator-check.sh:1-7`): that each `Solution` theorem has exactly the statement of its trusted `Challenge` namesake, uses only the three permitted axioms, and "replays in both kernels", i.e. Lean's kernel and the independent `nanoda` kernel. The driver requires `git go cargo jq lean lake` and prints "Your solution is okay!" on success. `README.md:58`: "the proofs in Lean's kernel and in the independent kernel `nanoda`. Its three configurations take about 60, 40 and 5 minutes and up to 14 GB of memory."

`Challenge/*.lean` are the `sorry` copies. Counts of `by sorry`: `Challenge/Machine.lean` 62, `Challenge/Paper1.lean` 185, `Challenge/Papers2to4.lean` 137. `README.md:56`: "Only `Challenge/` contains `sorry`."

Replay-kernel pins actually present:

- `.github/pins/lattices.env`: `# Tool pins for the project lattices/ (Lean 4.34.1)`; `COMPARATOR_COMMIT=d03acab154d269c06e60e4de7e4cc85deebff94b` (`leanprover/comparator v4.34.0`); `NANODA_REPO=https://github.com/ammkrn/nanoda_lib.git`; `NANODA_COMMIT=0da9f98feadd3a0a2ef4b3dbcf52a298a6fef929` (`nanoda_lib 0.4.32`); `SPLIT_JOBS=1`; `MANUAL_ONLY=1`.
- The workflow defaults differ (`NANODA_COMMIT: 68d5ca9…`, `robsimmons/nanoda_lib`), but `.github/workflows/lean-projects.yml:50` says a project "may replace the comparator, nanoda and landrun pins in `.github/pins/<project>.env`", so the `lattices.env` values are the ones that apply to this artefact.

### 6.2 `Challenge/Machine.lean` and `ConsistencyDefs/`

- `ConsistencyDefs/` holds definitions only: `Turing.lean`, `Circuits.lean`, `Classes.lean`, `Guests.lean`, `Problems.lean`, `Strings.lean` (`README.md`: "The folder imports Mathlib and `CryptoDefs` only. The proofs are in `../proof/CryptoConsistency/`.").
- `Challenge/Machine.lean` states, with `sorry`, that the `CryptoDefs` machine agrees with textbook notions. Central statement (`:98-99`):
  ```lean
  theorem machine_eq_standard :
      Machine.P = TM2.P ∧ Machine.BPP = TM2.BPP ∧ Machine.PSPACE = TM2.PSPACE ∧ Machine.BQP = TM2.BQP := by sorry
  ```
- Its explicit-overhead assumptions (`:27-37`): `turing_simulates_machine (cl : P.classical)` gives time `T·S³` and space `S²`; the time-only form gives `T⁴` steps and `T²` stack height. The hypothesis is `P.classical` ("no quantum instruction": `Foundations.lean:331`).
- Stated scope (`ConsistencyDefs/README.md`): P, BPP, PSPACE, BQP equal the Turing-machine/uniform-circuit classes; P ⊆ BPP ⊆ BQP, P ⊆ PSPACE; space, qubits and queries are at most time; a host cannot interrupt its guest before its first call.
- The important limitation (`departures.md:40`): these correspondences are for programs **without** oracles and classical oracle programs; **quantum programs with oracles and expected time are defined on the machine only**, not tied to Turing machines/circuits.

---

## 7. Secondary sources — accessibility (not reconstructed)

All four requested URLs were reachable by the fetch tool. No `INACCESSIBLE` lines are
warranted. Short, directly observed content only:

- `ACCESSIBLE: https://scottaaronson.blog/?p=10405` — post "Now It Can Be Told" (dated Nov 30, 2026). Observed sentence: "the scaling of the attack is n^{O(log n)} … for any fixed lattice rank r, it's also exponential in poly(r)". Also records "Anthropic has finally released its paper on this".
- `ACCESSIBLE: https://scottaaronson.blog/?p=10379` — post "HOLY SHIT HOLY SHIT HOLY SHIT HOLY SHIT" (dated Nov 25, 2026). Observed sentence: "yes, I'm virtually certain, from multiple reliable sources, that the AI labs are now sitting on one or more bombshells in that area."
- `ACCESSIBLE: https://cirg.org/statements/1/?dedupe` — CIRG "Initial Assessment of Anthropic's Findings on Lattice Cryptography" (Nov 30, 2026). Observed: "the asymptotic running time is n^{poly(k) log(n)} for module lattices of rank k over power-of-two cyclotomic rings of degree n; this is n^{O(log n)} for fixed rank k." Footnote 3: "ML-KEM and ML-DSA reach higher security levels by increasing the number of components (the rank k) while keeping n=256 fixed."
- `ACCESSIBLE: https://x.com/ChrisPeikert/status/2127543051232907656` — Peikert thread (Nov 30, 2026). Observed: "it's 'quasi-polynomial' in the structure degree n … But also: much worse than exponential in the module *rank* k." and "it's '(ultra-)galactic' -- far more than 2¹⁰⁰⁰ quantum ops".

No contents were inferred beyond the quoted sentences.

---

## 8. Toolchain versions

### 8.1 Tekmerion's own pinned toolchain (authoritative checker)

Evidence, with `file:line`:

- `research/toolchains.lock.json:104-109`:
  ```json
  "name": "lean",
  "version": "4.29.1 (pinned)",
  "path": "/home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean",
  ```
- `research/toolchains.json:8`: `"path": "…/leanprover--lean4---v4.29.1/bin/lean"`, detail `"Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release); compiled a smoke theorem"`.
- `research/decision-lean-checker-as-trusted-path.md:32`: "**the pinned toolchain** — Lean `4.29.1`, whose binary digest is recorded in".
- `tools/lab_doctor.sh:79`: `LEAN_PINNED="$HOME/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean"`.
- `tests/freeze_milestone1.sh:39-40` uses the same path.

**Tekmerion pins Lean 4.29.1.** (No `lean-toolchain` file exists in the Tekmerion tree outside `.bench/`.)

### 8.2 The artefact's toolchain

**Artefact pins `leanprover/lean4:v4.34.1`** (`lattices/lean-toolchain`), with Mathlib at
`d13f23b723b8a846827a245b89c10fc7d3f11612` (`lake-manifest.json`).

**Version gap: Tekmerion 4.29.1 vs artefact 4.34.1.** A Tekmerion checker pinned at 4.29.1
cannot load `.olean` files produced by the artefact's 4.34.1 build, and the two Mathlib
revisions differ. Any "does the formal statement admit the intended instance" checker must
either (a) be run in the artefact's own 4.34.1 environment, or (b) re-elaborate the
statement text independently at 4.29.1. This is a toolchain-compatibility constraint, not a
mathematical one.

---

## 9. Discrepancies between the intake prose and the source

Listed bluntly; none was "fixed" by editing a quote.

1. **D1 — thresholds are formal-only.** The intake treats `n ≥ 2^29` / `n ≥ 2^30` as the
   schemes' degree restrictions. They are thresholds the *formalisation* chose. `docs/departures.md:17`
   says the paper "leaves [them] unnamed". Also `PaperDetails/P01/ModulePrograms.lean:164`:
   "«All sufficiently large `n`» is `n ≥ 2^30`." So the same artefact uses `2^30` for the
   general family statements and `2^29` only for the short KEM key-recovery case.

2. **D2 — `n` is restricted to powers of two, not merely bounded below.** Every family
   theorem conjoins `n.isPowerOfTwo`. A caller that feeds a non-power-of-two `n ≥ 2^29`
   is outside the theorem. The intake's "degree restriction is `n ≥ 2^29`" omits this.

3. **D3 — the "printed form" cross-reference is loose.** `Cases.lean:504` says "The printed
   form is `Statement_parameterFamilies` in `PaperDetails.P01.PartTwo`", but
   `Statement_parameterFamilies` (`PartTwo.lean:332-333`) is
   `∀ F ∈ KEM.families, SolvesFamily F ∧ ∀ P V C radius, IsProgramOfTheoremC P V C radius → IdentifiesInFamily P C F`,
   a different proposition shape from `KeyRecoveryInFamiliesTheorem`. They are related, but
   not the same statement.

4. **D4 — the two formal `q`-upper-bound spellings differ.** In the short `Cases` statements
   the bound is the explicit two-sided interval `q ∈ Set.Icc (13 * n) (2 ^ n)` (or `32736 * n`).
   In `Family.Member` (`Families.lean:39-45`) there is **no** upper bound at all
   (only `ratio * 2^a ≤ q`); the upper bound reappears separately as `q.log2 ≤ x.n` inside
   `SolvesFamily` (`ModulePrograms.lean:214`). A checker that inspects `Family.Member` alone
   will not see `q ≤ 2^n`.

5. **D5 — the message-recovery theorem has hypotheses the key-recovery theorem lacks.**
   `∀ uBits ≤ n` and `2 ^ p.du * q ≤ 3329 * 2 ^ uBits` and `∀ message`
   (`Cases.lean:526`). Treating the two ML-KEM theorems as differing only in the degree
   threshold and the fraction is wrong.

6. **D6 — "quantum word RAM" is a label, not the formal object.** `README.md:20` calls the
   machine a "quantum word RAM"; the definition (`Foundations.lean:16-19`) is "a classical
   register machine that controls a bank of qubits (Knill's QRAM) … 64-bit words … no data
   stack … six gates and **no quantum-addressed memory**". It is not a random-access
   quantum memory in the QRAM sense; "word RAM" refers to 64-bit words and flat instruction
   list, and the qubit bank is not addressable by a quantum index.

7. **D7 — "for all" in the prose vs "all but a fraction" in the source.** The source
   conclusions are `SolvesAllInstancesButFraction` with success probability `2/3` and
   fractions `2^(-n/2^17)`, `2^(-n/2^19)`, `2^(-n/2^15)` — not zero-error, not
   all-instance. `departures.md:17` flags the `2/3` success probability.

8. **D8 — the theorem does not say anything about the deployed parameters.** The quantified
   `n` is asymptotically large and a power of two; the three `parameterSets` fix the *rank*
   only. `n = 256` and `q = 3329` (ML-KEM) or `q = 8380417` (ML-DSA) are not instances of
   these theorems (they violate `n ≥ 2^29`). This matches CIRG/Peikert: the asymptotic
   speedup is in the degree `n` at fixed rank, whereas the standards fix `n = 256` and vary
   the rank. Any applicability checker must not read these theorems as claims about
   ML-KEM-512/768/1024 or ML-DSA-44/65/87 as deployed.

9. **D9 — no `O()` is literally in the statement.** The time is a concrete expression
   `2 ^ (c * n.log2 ^ 2)`; "quasi-polynomial" is the informal reading of `∃ c, 2^(c·log₂² n)`,
   and the `2/3`-success and "all but a fraction" bits are separate from the time bound.

10. **D10 — memory figure drift.** The intake states "75 GB RAM free"; observed was
    `free 90 GB, available 97 GB` at audit time. Disk matched (`192G` available). This is
    environmental drift, recorded for reproducibility, not a source discrepancy.

---

## 10. Reproduction appendix

The decisive textual checks used `grep`, `wc`, `sha256sum`, `sed`, `cat`, and `python3 -c`
for JSON parsing. No compiler was invoked. The clone is disposable and git-ignored
(`BENCH_IGNORED_OK`); it is not committed.

Key files to re-read for the claims:

```
lattices/PaperDefs/P01/Cases.lean           (548 lines; sha d0cf96b6…)
lattices/PaperDetails/P01/Families.lean     ( 83 lines; sha daa258da…)
lattices/PaperDetails/P01/ModulePrograms.lean (261 lines; sha 5ee1db8d…)
lattices/PaperDetails/P01/PartTwo.lean      (476 lines; sha 92ab83d6…)
lattices/CryptoDefs/Foundations.lean        (697 lines; sha d6726dab…)
lattices/CryptoDefs/Problem.lean            (130 lines; sha f8f6385f…)
lattices/docs/departures.md                 ( 44 lines; sha d147659e…)
lattices/README.md                          ( 88 lines; sha 646a341e…)
```
