# Receipt — XCII.360 / T11.57.4.1–.4.4: Go `addMulVVW` family spec corrections

Branch `staging`, HEAD at dispatch `37abeca`. Repository `/mnt/1tb_kingston/Tekmerion`.
No branch created, nothing committed, nothing pushed. All changes are in the working tree.

This receipt covers the four defects named in the XCII.357 review:

| task | defect | landing |
|---|---|---|
| T11.57.4.1 | `addMulVVWW` carry bound written with residual `B−1−m` (one too large) | spec §1.6, oracle `check_addmulvvww` |
| T11.57.4.2 | differential harness used `limbs(in.Y.([]any))` against `limbs([]string)`; stopped at width 16 | `go_addmulvvw_difftest.md`, `research/specs/godiff/` |
| T11.57.4.3 | oracle tested only uniform-random vectors | oracle §9–§11 (exhaustive + boundary) |
| T11.57.4.4 | no toolchain pinned, no differential run | `research/specs/godiff/`, this receipt |

Everything the AGENTS §4 rule asks for is below as verbatim command output. Numbers are not
hand-typed: each block is copied from a command run in this working tree.

---

## T11.57.4.1 — corrected `addMulVVWW` carry bound

`research/specs/go-addmulvvw.md` §1.6 now derives, rather than asserts, the bound. With
`R = B^N`, `X, Y ∈ [0, R)`, and single-radix-digit `m, a`:

```text
S = X + m·Y + a
  ≤ (R - 1) + m·(R - 1) + (B - 1)
  = (m + 1)(R - 1) + (B - 1)
  = R(m + 1) - (m + 1) + (B - 1)
  = R(m + 1) + (B - 2 - m)
```

The residual is `B - 2 - m`, **not** `B - 1 - m`: `(m+1)(R-1)` subtracts `m+1`, so the leftover
is `(B-1) - (m+1)`. For `m ≤ B-2`, `0 ≤ B-2-m < B ≤ R`, hence `c = S div R ≤ m+1`; for `m = B-1`
the residual is `-1`, so `c ≤ m`. The per-limb recurrence keeps `c` a digit (`c ≤ B-1`), giving

```text
c_max = min(m + 1, B - 1) .
```

`c = m + 1` is attained iff `m ≤ B-2` (take `X = Y = R-1`, `a = B-1`); at `m = B-1` the value
`m+1 = B` is not a digit and is unattainable. The old `B−1−m` text is gone from both the spec
and the oracle; the only remaining occurrences are the sentences quoting it as the corrected
defect. The oracle asserts `c <= min(m+1, B-1)` and `c < B`, and its witness block (below) shows
attainment at `m ∈ {0, 1, B-2}` and non-attainment at `m = B-1`.

---

## T11.57.4.2 — typed differential harness, widths 24 and 32

`research/specs/go_addmulvvw_difftest.md` was rewritten around the committed harness. The read
path no longer decodes `y` as `any`: `wireCase.Y` is `json.RawMessage`, decoded by
`scalar()` into one `uint` or by `array()` into `[]string` limbs, per kind. There is no
`[]any` and no type assertion on the read path. The harness also corrects the argument order to
the pinned source `addMulVVWW_g(z, x, y []Word, m, a Word)`.

Widths now include **24** (1536-bit) and **32** (2048-bit). Random widths are
`{1,2,3,4,5,8,12,16,24,32}`; boundary widths are `{1,2,4,16,24,32}`.

---

## T11.57.4.3 — oracle strengthened and run

`python3 research/specs/go_addmulvvw_oracle.py` — verbatim tail (full command output at §A).
The seeded random totals are unchanged; the exhaustive small-radix and constructed
boundary corpora are new and do not draw from the RNG.

```text
exhaustive_trials_ok addmulvvw 38632
exhaustive_trials_ok addvv 4772
exhaustive_trials_ok muladdvww 9080
exhaustive_trials_ok addmulvvww 336464
exhaustive_trials_ok_total 388948
boundary_trials_ok addmulvvw 576
boundary_trials_ok addvv 144
boundary_trials_ok muladdvww 288
boundary_trials_ok addmulvvww 1728
boundary_trials_ok_total 2736
AWW_bound_witnesses B=2^64 N=4
  m = 0x0 c = 0x1 c_max = min(m+1,B-1) = 0x1 attains m+1: True
  m = 0x1 c = 0x2 c_max = min(m+1,B-1) = 0x2 attains m+1: True
  m = 0xfffffffffffffffe c = 0xffffffffffffffff c_max = min(m+1,B-1) = 0xffffffffffffffff attains m+1: True
  m = 0xffffffffffffffff c = 0xffffffffffffffff c_max = min(m+1,B-1) = 0xffffffffffffffff attains m+1: False
aggregate_trials_ok 615684
OK
```

Exhaustive grid: `(bits, n) ∈ {(1,1),(1,2),(1,3),(2,1),(2,2),(3,1),(3,2),(4,1)}`, every digit
slot enumerated. Boundary corpus: radix `2^64`, widths `{1,2,4,16}`, patterns
`{zero, max, alt_lo_hi, alt_hi_lo, one_low, one_high}`, scalar digits `{0,1,B−2,B−1}`.

**Per-operation counts changed?** The randomized counts did **not** change (each shape remains
`4 radices × 7 widths × 2000 = 56000`; aggregate random `224000`; published vectors
byte-identical). The new totals are the exhaustive `388 948` and boundary `2 736`, for an
aggregate of `615 684` model checks.

---

## T11.57.4.4 — pinned toolchain and bounded differential

### Toolchain and source pins (verbatim)

```text
$ go version
go version go1.27.4-X:nodwarf5 linux/amd64

$ readlink -f /usr/bin/go
/usr/lib/go/bin/go

$ go env GOROOT
/usr/lib/go

$ sha256sum /usr/bin/go
ea076710e0e7cad64ef1302d8297565c4a88a492380e3062eab4d6bd24f64798  /usr/bin/go

$ sha256sum /usr/lib/go/src/crypto/internal/fips140/bigmod/nat.go
8bde769fa598a9259638701bd993ce72171be2d136525487c338d1a2976f6301  /usr/lib/go/src/crypto/internal/fips140/bigmod/nat.go

$ sha256sum /usr/lib/go/src/math/big/arith.go
6385f7d61018d118e7340803194d54ede7f26363bf5869db50ba7b7d4285e766  /usr/lib/go/src/math/big/arith.go
```

### What was tested

`research/specs/godiff/main.go` **text-copies verbatim**:

- `addMulVVW` from `crypto/internal/fips140/bigmod/nat.go` lines 905–925 (comment block through
  closing brace);
- `mulAddWWW_g`, `addVV_g`, `mulAddVWW_g`, `addMulVVWW_g` from `math/big/arith.go`
  lines 48–54, 62–74, 244–253, 255–268, with `type Word = uint` (identical to math/big's
  `type Word uint` on this 64-bit platform).

Byte-identity was checked with `diff` over `sed`-extracted source ranges, not by eye. Verbatim:

```text
$ sed -n '905,925p' /usr/lib/go/src/crypto/internal/fips140/bigmod/nat.go > /tmp/p4_nat_addmulvvw.txt
$ sed -n '63,83p' main.go > /tmp/h_nat_addmulvvw.txt
$ diff -u /tmp/p4_nat_addmulvvw.txt /tmp/h_nat_addmulvvw.txt; echo "nat_diff_rc=$?"
nat_diff_rc=0

$ { sed -n '48,54p' /usr/lib/go/src/math/big/arith.go; sed -n '62,74p' /usr/lib/go/src/math/big/arith.go; sed -n '244,253p' /usr/lib/go/src/math/big/arith.go; sed -n '255,268p' /usr/lib/go/src/math/big/arith.go; } > /tmp/p4_arith.txt
$ sed -n '92,98p;100,112p;114,123p;125,138p' main.go > /tmp/h_arith.txt
$ diff -u /tmp/p4_arith.txt /tmp/h_arith.txt; echo "arith_diff_rc=$?"
arith_diff_rc=0
```

Both diffs produced no output; the only textual additions in the harness are the comment
headers naming the source file, line range and SHA-256.

### Differential run (verbatim)

```text
$ cd research/specs/godiff
$ GOPROXY=off GOFLAGS=-mod=mod GOTOOLCHAIN=local \
    /mnt/1tb_kingston/Tekmerion/tools/cap.sh 4G -- go run .
go_harness cases=14344 read_back=14344 seed=20261208 widths=[1 2 3 4 5 8 12 16 24 32] boundary_widths=[1 2 4 16 24 32]
go_harness kind=addmulvvw cases=3424
go_harness kind=addvv cases=2776
go_harness kind=muladdvww cases=2992
go_harness kind=addmulvvww cases=5152
differential_cases 14344 mismatches 0
cap.sh: group=2322072 rc=0 sampled_group_peak_rss_kb=29208 max_process_vmhwm_kb=28916
```

The harness writes cases, reads them back through the typed `wireCase` decoder, runs the copied
bodies, and invokes `compare.py`, which recomputes every case with
`go_addmulvvw_oracle.py`'s `check_*` wrappers (so the bound assertions also fire). **14 344
cases, 0 mismatches, exit status 0.** The run is offline (`GOPROXY=off`,
`GOTOOLCHAIN=local`) and capped (`tools/cap.sh 4G`, peak group RSS ≈ 29 MiB per `cap.sh`). A
second run produced the same `go_harness`/`differential_cases` lines and `mismatches 0` (only the
`group=`/RSS counters differ).

---

## A. Full oracle output (verbatim)

Command: `python3 research/specs/go_addmulvvw_oracle.py`

```text
random_trials_ok 56000
V_small_B=2^64 N=2
  X = ['0xffffffffffffffff', '0x2']
  y = 0x3
  Z = ['0x1', '0xfffffffffffffffe']
  Z' = ['0xfffffffffffffffe', '0x6']
  c = 0x1
V_1024_structured N=16
  X = ['0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff']
  y = 0xffffffffffffffff
  Z = ['0x123456789abcdef', '0x2468acf13579bde', '0x369d0369d0369cd', '0x48d159e26af37bc', '0x5b05b05b05b05ab', '0x6d3a06d3a06d39a', '0x7f6e5d4c3b2a189', '0x91a2b3c4d5e6f78', '0xa3d70a3d70a3d67', '0xb60b60b60b60b56', '0xc83fb72ea61d945', '0xda740da740da734', '0xeca8641fdb97523', '0xfedcba987654312', '0x1111111111111101', '0x123456789abcdef0']
  Z' = ['0x123456789abcdf0', '0x2468acf13579bdd', '0x369d0369d0369cd', '0x48d159e26af37bc', '0x5b05b05b05b05ab', '0x6d3a06d3a06d39a', '0x7f6e5d4c3b2a189', '0x91a2b3c4d5e6f78', '0xa3d70a3d70a3d67', '0xb60b60b60b60b56', '0xc83fb72ea61d945', '0xda740da740da734', '0xeca8641fdb97523', '0xfedcba987654312', '0x1111111111111101', '0x123456789abcdef0']
  c = 0xffffffffffffffff
  Z+X*y = 0xffffffffffffffff123456789abcdef011111111111111010fedcba9876543120eca8641fdb975230da740da740da7340c83fb72ea61d9450b60b60b60b60b560a3d70a3d70a3d67091a2b3c4d5e6f7807f6e5d4c3b2a18906d3a06d3a06d39a05b05b05b05b05ab048d159e26af37bc0369d0369d0369cd02468acf13579bdd0123456789abcdf0
V_1024_random N=16 seed=20261208
  X = ['0x4f583846fc298b4f', '0x60f5bbdffbecb772', '0xf6b8b3849f6d942b', '0x1950c04d2d7d830d', '0x73843f4583ae642d', '0x8992e5ac58bae9d0', '0xc337e950f29b59dc', '0xad7d883bd36946b9', '0x9682af7a4b62112a', '0xf9f86a3154675223', '0x4546510a02af6340', '0xd5a4af11dc8cd9b5', '0x63b3418b27bdeba3', '0xdc83579319964d41', '0x66e220e0ab74d22e', '0x6e03b9167e28c4d9']
  y = 0xd200867340c45d82
  Z = ['0xff0269b25b4d3a22', '0x6ff9975be8a499bc', '0xd1b931d2778dfe8e', '0x35bd80349ab1b125', '0x722ca4659afe5c12', '0x417c8a8305bc9550', '0xde6f0f89ce5bbe24', '0x64de618ca8381005', '0x8de1ba5ab713873', '0xaa8c89247a769033', '0xa85e2c6bd33d0171', '0xd75d213f26ce6646', '0x27bd3326b986d22', '0xf5d3edddce319e5', '0x7d61cc49c18f2776', '0xce584383fc3c4489']
  Z' = ['0xff392878e87dab40', '0xa0ee08c3e9c99a60', '0x5d72d66170dd7be2', '0x837017756f2156bb', '0x67004a5ac00ced0e', '0x1ac412d53f9d6988', '0x64e3d6ab722142aa', '0xd137590a36a8857a', '0x11cfe73f1ba686de', '0xad049035ff0a655a', '0x3da53db7ed03c7b5', '0x2975f4df74bbf0e9', '0x63b645a7cb06e1db', '0x62a34c93b8b34f8f', '0xd56b46f7601335aa', '0xb4fbedadce0eb5bf']
  c = 0x5a3f479bede0aded
EDGE all_zero c = 0x0 bound c<=y: True
EDGE x_max_y_max_z_max c = 0xffffffffffffffff bound c<=y: True
EDGE x_max_y_max_z_zero c = 0xfffffffffffffffe bound c<=y: True
EDGE y_zero c = 0x0 bound c<=y: True
EDGE y_one_z_max c = 0x1 bound c<=y: True
addVV_random_trials_ok 56000
V_addVV_max N=4
  Z' = ['0xfffffffffffffffe', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff']
  c = 0x1
mulAddVWW_random_trials_ok 56000
V_mulAddVWW_max N=4
  Z' = ['0x0', '0x0', '0x0', '0x0']
  c = 0xffffffffffffffff
addMulVVWW_random_trials_ok 56000
V_addMulVVWW_max N=4
  Z' = ['0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff']
  c = 0xffffffffffffffff
exhaustive_trials_ok addmulvvw 38632
exhaustive_trials_ok addvv 4772
exhaustive_trials_ok muladdvww 9080
exhaustive_trials_ok addmulvvww 336464
exhaustive_trials_ok_total 388948
boundary_trials_ok addmulvvw 576
boundary_trials_ok addvv 144
boundary_trials_ok muladdvww 288
boundary_trials_ok addmulvvww 1728
boundary_trials_ok_total 2736
AWW_bound_witnesses B=2^64 N=4
  m = 0x0 c = 0x1 c_max = min(m+1,B-1) = 0x1 attains m+1: True
  m = 0x1 c = 0x2 c_max = min(m+1,B-1) = 0x2 attains m+1: True
  m = 0xfffffffffffffffe c = 0xffffffffffffffff c_max = min(m+1,B-1) = 0xffffffffffffffff attains m+1: True
  m = 0xffffffffffffffff c = 0xffffffffffffffff c_max = min(m+1,B-1) = 0xffffffffffffffff attains m+1: False
aggregate_trials_ok 615684
OK
```

Determinism: default seed `20261208`; the exhaustive and boundary corpora use no RNG. Two
consecutive runs were diffed and were identical:

```text
$ python3 research/specs/go_addmulvvw_oracle.py > /tmp/oracle_run1.txt 2>&1
$ python3 research/specs/go_addmulvvw_oracle.py > /tmp/oracle_run2.txt 2>&1
$ diff -u /tmp/oracle_run1.txt /tmp/oracle_run2.txt && echo "ORACLE_DETERMINISTIC"
ORACLE_DETERMINISTIC
```

---

## B. File hashes at freeze (verbatim)

```text
$ sha256sum research/specs/go-addmulvvw.md research/specs/go_addmulvvw_oracle.py \
    research/specs/go_addmulvvw_difftest.md research/specs/godiff/main.go \
    research/specs/godiff/compare.py research/specs/godiff/go.mod
9c0e2aba17d973f372fa1545f7c89c4fbe6f32111a285efb7b9c406f24d30118  research/specs/go-addmulvvw.md
1ed33804e67e7a6cd79530578b81809afa634264b6bc44ae15340fb0c9745d8f  research/specs/go_addmulvvw_oracle.py
c86306fd24e34a6c0813ad5948327914122bb47c04f7a6516d0074697c304d7c  research/specs/go_addmulvvw_difftest.md
f9614c04e239d9c03876812ba1e5f651b5017570feac5b8ab9f394645d42fd8c  research/specs/godiff/main.go
67ce776bb56fca49eb89fc06aad39f3f3e4d61f8d74cf8b7a7b4c642ec253305  research/specs/godiff/compare.py
24311feef01f145acafca0076788e01e047f48deeb3aa674f08c0fdcac55bf49  research/specs/godiff/go.mod
```

Note: the spec and the difftest document were edited after the differential run (documentation
only); the oracle and the Go harness are byte-identical to those the run used, and their hashes
match the P8 table in `go_addmulvvw_difftest.md`.

---

## C. Working-tree status (verbatim, final)

```text
$ git --no-optional-locks status --short
 M research/specs/go-addmulvvw.md
 M research/specs/go_addmulvvw_difftest.md
 M research/specs/go_addmulvvw_oracle.py
?? research/specs/godiff/
```

---

## D. What this does NOT claim

- **No compiled Go binary and no assembly routine** were tested. The differential exercises the
  **generic algorithm as written in Go's source at the recorded SHA**, text-copied into a
  scratch package. The AMD64 `addMulVVW1024/1536/2048` assembly paths are not invoked and remain
  unprejudiced proof targets.
- **No imported internal package.** Out-of-tree code cannot import
  `crypto/internal/fips140/bigmod` or the unexported `math/big` helpers; the bodies are copied,
  and the copy is checked by `diff` against the sources at the recorded SHAs.
- **No HOL theorem** and no trusted-base change. A finite differential is not a proof.
- The result is scoped to `go1.27.4-X:nodwarf5` and the recorded `nat.go`/`arith.go` SHAs and to
  this case set; it does not generalise to another release, architecture, or case set.
- No sealed target, `src/`, `tests/`, `TODO.md`, `CLAIMS.md`, `README.md`,
  `research/axis-a/`, `research/sealed/`, or any other receipt was read, probed, or modified.
- No `cargo`, HOL, or full test suite was run.
