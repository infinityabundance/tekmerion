# XCII.135 — Coverage lattice and capability priorities (T11.23.8)

**Task.** The 643 unsupported targets in `research/axis-a/coverage.csv` are not
643 independent assignments. Build a capability matrix from the ledger and the
actual routine families, then order capabilities by `(targets that require the
capability) / (estimated effort)`.

**Outcome.** `tools/coverage_lattice.py` derives a capability set for every
unsupported target from a declared, reviewable op/family mapping and emits

- `research/axis-a/coverage-lattice.csv` — 643 rows, one per unsupported target;
- `research/axis-a/coverage-lattice.md` — per-op and per-capability counts plus the priority list.

This is a planning artefact. It does not change `coverage.csv`, aggregates,
`REPORT.md`, `src/**`, evaluator/setup/objects, README, tags, or `.bench/**`. It
does not claim that any task is closable. It runs Python stdlib only, with no
network.

---

## 1. Environment

`free -g` before the work (recorded, as required):

```
               total        used        free      shared  buff/cache   available
Mem:             125          33          55           0          37          92
Swap:            125          32          92
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          33          55           0          37          91
Swap:            125          32          92
```

Cap = `min(12 G, available/3) = min(12 G, 92/3 G) = 12 G`. No command in this
task allocates more than a few hundred MB: the tool reads an 899-line CSV and
writes two text files. Nothing was built, no HOL Light proof ran, and no
`cap.sh`-capped command was needed. Disk stayed above the 3 GB floor:

```
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  160G  88% /mnt/1tb_kingston
```

Source ledger digest (bytes on disk):

```
85db59de6aaab47ae1fb5e0ca140fa876c86c1b89914f5401e5c15d1233108d9  research/axis-a/coverage.csv
```

---

## 2. Method

### 2.1 Declared vocabulary

Twelve capabilities. The effort weight is a **declared judgement**, not a
measurement; one unit is roughly "one reusable certificate or lemma family plus
its instantiation". The weights encode what this project has already
demonstrated: carry chains, range and conditional selection are cheap; nested
induction, quotient witnesses and lane models are the frontier.

| capability | effort | rationale |
|---|---:|---|
| `carry-conservation` | 3 | limb-wise carry/borrow conserves the integer across the chain |
| `operand-exhaustion` | 5 | every operand length/shape or recursive split is covered |
| `padding` | 2 | partial top limb or packing words are shown ignored or bounded |
| `product-channel` | 4 | 64x64->128 low/high product decomposition and its sign |
| `positional-weight` | 3 | schoolbook B^(i+j) weight / decoded index relation |
| `nested-induction` | 6 | one or more loops, or nested loops, need inductive summaries |
| `modular-reduction` | 5 | reduction modulo a fixed modulus (Montgomery/pseudo-Mersenne) |
| `quotient-witness` | 6 | an existential quotient/remainder or modulus multiple is synthesised |
| `lane-semantics` | 5 | vector/lane/word-parallel state (SIMD, Keccak lanes, AES round) |
| `abi-region` | 2 | memory region, length and aliasing/overflow ABI conditions |
| `relational` | 2 | boolean/select/conditional behaviour (compare, cneg, select) |
| `range` | 3 | numeric range/overflow bound on a result (0 <= out < p, no wrap) |

### 2.2 Derivation

`capabilities_for(op, family)` in `tools/coverage_lattice.py` returns
`OP_CAPS[op]` plus additive family rules. The mapping is keyed on the ledger's
own `op` and `family` columns, not on task prose and not on a hand-written
643-row table. The groups:

- **mul/sqr** — carry chain, product channel, positional weight, range.
- **kmul/ksqr** — Karatsuba recursion adds operand exhaustion (and the existing
  nested induction, weight and padding).
- **Montgomery family** (`montmul`, `montsqr`, `amont*`, `demont`, `deamont`,
  `tomont`, `montifier`, `montredc`, `emontredc`, `amontredc`) — the product is
  reduced by a multiple of the modulus, so modular reduction and a quotient
  witness are added.
- **inv/montinv/modinv** — constant-time divstep/Binary-GCD: modular reduction,
  quotient witness, inductive loop summary, range.
- **mod/cdiv/divmod10/coprime** — division needs an existential quotient. Every
  unsupported `mod` row is a fixed-modulus routine (`bignum_mod_p256`, ...); the
  length-parameterised `bignum_mod` is accepted, so operand exhaustion is *not*
  in the `mod` baseline.
- **conditional variants** (`cmul`, `optneg`, `cmadd`, `cmnegadd`, `optsubadd`,
  `cmod`, `normalize`) — a relational/select layer over the arithmetic.
- **curves** (`edwards25519`, `curve25519`, `p256`, `p384`, `p521`, `sm2`,
  `secp256k1`) — field arithmetic composes the carry, product, weight, modular
  reduction and range obligations. Family rules add `nested-induction` for
  scalar multiplication/ladders, `abi-region` for byte/encode/decode/packed I/O,
  and `padding` for 25519 and 521-bit (9-limb, 9-bit top limb) families.
- **ML-KEM/ML-DSA** — NTT/basemul are lane/word-parallel and reduce mod q;
  `rej_uniform` adds a variable-length quotient witness, operand exhaustion, a
  loop and an ABI region; `pointwise_acc` adds an induction; packed I/O adds
  padding.
- **SHA-3/AES** — Keccak lanes/AES rounds are `lane-semantics`; the round/block
  loop is `nested-induction`; XTS partial blocks are `padding`; the buffer
  contract is `abi-region`.

`est_difficulty` is the sum of the weights of the row's capabilities. Its
observed range is 4–36.

### 2.3 Blockers

`blocked_by` names an open TODO id only where one already exists. An empty
field means "no single open id is on record", not "unblocked".

- `madd` rows: ARM `T11.26.1;T11.25.7;T11.23.5`; x86 `T11.26.2;T11.23.5`.
- `T11.23.10` (Tekmerion-Sealed) is a release gate, not a capability of an
  ordinary s2n-bignum task. `grep -ci sealed research/axis-a/coverage.csv`
  returns 0, so no row carries it. The tool has the rule; it matched no row.
- No other capability has a single named open TODO id. The field is left empty
  rather than inventing one.

### 2.4 Regression guards

The tool refuses to run if an op has no mapping, if a capability is outside the
declared vocabulary, if a row's capability set is empty, or if the unsupported
count differs from `--expect-unsupported`. The run below used
`--expect-unsupported 643`.

---

## 3. Counts (actual output)

### 3.1 Rows

```
LATTICE_ROWS 643
```

The 643 lattice tasks are exactly the ledger's 643 `unsupported` tasks (set
equality checked; no `official_accepted` or `superseded` row is present). The
per-op counts reconcile exactly with `research/axis-a/coverage-by-op.csv`
(no mismatches). Arch split: 343 ARM, 300 x86.

### 3.2 Per operation

```
mod 57 | edwards25519 54 | p521 48 | montsqr 40 | montmul 36 | inv 30
p256 27 | mldsa 22 | mlkem 22 | cmul 20 | curve25519 20 | p384 20
mul 19 | sqr 19 | montinv 18 | sm2 16 | demont 14 | aes 13 | tomont 13
deamont 12 | invsqrt 12 | secp256k1 12 | sqrt 12 | sha3 10 | emontredc 7
kmul 6 | optneg 6 | cdiv 4 | madd 4 | modinv 4 | word 4 | ksqr 3
amontifier 2 | amontmul 2 | amontredc 2 | amontsqr 2 | bitfield 2
cmadd 2 | cmnegadd 2 | cmod 2 | coprime 2 | divmod10 2 | modexp 2
modifier 2 | montifier 2 | montredc 2 | muladd10 2 | mux16 2
negmodinv 2 | normalize 2 | optsubadd 2 | copy 1
```

### 3.3 Per capability

`targets` is the number of unsupported rows that list the capability. `rarest`
counts rows in which it is the least-common capability (0 means it is never the
sole bottleneck). `frontier` counts rows in which it carries the highest
declared effort weight. All three are counts over the CSV plus the mapping.

```
carry-conservation   targets=559  rarest=0    frontier=14
operand-exhaustion   targets=26   rarest=26   frontier=0
padding              targets=237  rarest=193  frontier=0
product-channel      targets=463  rarest=2    frontier=60
positional-weight    targets=417  rarest=73   frontier=0
nested-induction     targets=254  rarest=62   frontier=254
modular-reduction    targets=516  rarest=0    frontier=101
quotient-witness     targets=268  rarest=168  frontier=268
lane-semantics       targets=67   rarest=29   frontier=0
abi-region           targets=58   rarest=51   frontier=3
relational           targets=58   rarest=56   frontier=3
range                targets=638  rarest=0    frontier=16
```

### 3.4 Priority by targets / estimated effort

| rank | capability | targets | rarest | frontier | effort | ratio |
|---:|---|---:|---:|---:|---:|---:|
| 1 | `range` | 638 | 0 | 16 | 3 | 212.67 |
| 2 | `carry-conservation` | 559 | 0 | 14 | 3 | 186.33 |
| 3 | `positional-weight` | 417 | 73 | 0 | 3 | 139.00 |
| 4 | `padding` | 237 | 193 | 0 | 2 | 118.50 |
| 5 | `product-channel` | 463 | 2 | 60 | 4 | 115.75 |
| 6 | `modular-reduction` | 516 | 0 | 101 | 5 | 103.20 |
| 7 | `quotient-witness` | 268 | 168 | 268 | 6 | 44.67 |
| 8 | `nested-induction` | 254 | 62 | 254 | 6 | 42.33 |
| 9 | `abi-region` | 58 | 51 | 3 | 2 | 29.00 |
| 10 | `relational` | 58 | 56 | 3 | 2 | 29.00 |
| 11 | `lane-semantics` | 67 | 29 | 0 | 5 | 13.40 |
| 12 | `operand-exhaustion` | 26 | 26 | 0 | 5 | 5.20 |

### 3.5 Difficulty distribution (summed effort units)

```
 4:3   7:2   8:12   9:2   10:4   13:20   14:8   15:34   16:10
17:63  18:68  19:17  20:32  21:4   22:2   23:69   24:152  25:15
26:110 27:5   28:4   36:7
```

### 3.6 Blocked rows

```
T11.23.5  4 rows
T11.25.7  2 rows
T11.26.1  2 rows
T11.26.2  2 rows
```

Exactly 4 of 643 rows have a non-empty `blocked_by`: the four unsupported
`madd_n25519` tasks.

---

## 4. Reasoning

The requested ratio rewards a capability that is listed by many targets and is
cheap to build. That is why `range` and `carry-conservation` lead: they are
pervasive and already demonstrated for the accepted additive routines, so the
weight is small. It is also why `padding` (effort 2) ranks above
`product-channel` (effort 4): padding is cheap and shared, not more fundamental.
The ratio is therefore a **leverage** measure, not a work plan on its own.

The sharper companion order is by `frontier`, i.e. by how many targets have the
capability as their *hardest* requirement:

```
quotient-witness 268 | nested-induction 254 | modular-reduction 101
product-channel 60 | range 16 | carry-conservation 14
abi-region 3 | relational 3
```

This is the actionable order. Building quotient-witness and nested-induction is
where the largest number of hard targets become reachable; `modular-reduction`
and `product-channel` are the next tier. `lane-semantics` has a low `frontier`
count only because every ML-KEM/ML-DSA row already contains `nested-induction`
(weight 6); it remains a distinct prerequisite for those 67 targets and is not
made redundant by a loop capability.

The counts do **not** show that any target closes when a capability is built. A
capability is necessary, not sufficient: the decoded-schedule invariant, the
kernel-certified transition and the sealed-benchmark gate are separate
obligations (T11.26.1, T11.25.7, T11.23.10).

---

## 5. Caveats: counts vs estimates, and scope

- **Counts (measured from the CSV + mapping):** 643 rows; per-op counts; per-capability `targets`, `rarest`, `frontier`; arch split; blocked-row counts; source digest.
- **Estimates (declared, not measured):** the twelve effort weights, `est_difficulty` (their sum), and every ratio that divides one by the other.
- The mapping is **op/family-level**. Two routines sharing `op` and `family` get the same capability set even if their instruction schedules differ. The decoded-schedule invariant is explicitly out of scope here (T11.26.1).
- `rarest` allocates tied rows to every tied capability, so its column does not sum to 643. `frontier` does the same for effort ties.
- The four `madd_n25519` rows are marked with the `bignum_madd` objective ids (T11.26.1 ARM / T11.26.2 x86) because they share the product-channel, positional-weight and nested-induction chain. The two `bignum_madd` ledger rows themselves are `superseded`, not `unsupported`, so they are not in the lattice: 4 unsupported `madd` rows, not 6.
- `T11.23.10` (sealed) is not attached to any row because no ledger row is a sealed task (`grep -ci sealed coverage.csv` = 0). It remains the release gate for any eventual closability claim.
- No task is marked closable, and no ledger or aggregate file was modified.

---

## 6. Reproduction

```
$ python3 tools/coverage_lattice.py --expect-unsupported 643 --print-summary
LATTICE_ROWS 643
...
```

Validation actually run:

```
ledger unsupported 643 lattice 643
tasks match: True
no accepted in lattice: True
per-op mismatches: none
header ['task','arch','op','family','required_capabilities','blocked_by','est_difficulty']
empty caps 0
difficulty mismatches: [] 0
arch Counter({'arm': 343, 'x86': 300})
py_compile OK
```

---

## 7. Files

- `tools/coverage_lattice.py` — new; the declared vocabulary, op/family mapping, blocker rules, generator.
- `research/axis-a/coverage-lattice.csv` — new; 643 rows + header.
- `research/axis-a/coverage-lattice.md` — new; generated summary.
- `research/receipts/xcii135-coverage-lattice.md` — this receipt.
- `TODO.md` — T11.23.8 status and receipt pointer.
- `CHANGELOG.md` — `[Unreleased]` entry.
