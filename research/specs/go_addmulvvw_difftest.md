# Differential test: committed oracle vs Go's generic `addMulVVW` family

**Status: `run-bounded` (XCII.360 / T11.57.4.2, T11.57.4.4).**
The harness is committed at `research/specs/godiff/` and was run against the pinned local
Go source: **14344 cases, 0 mismatches**. See §5 for the verbatim output.

Specification under test: `research/specs/go-addmulvvw.md` (§1.1–1.2, §1.6).
Oracle: retired Python `research/specs/go_addmulvvw_oracle.py` replaced by native `spec_go_addmulvvw_oracle` / `src/tools/go_addmulvvw_oracle.rs` (seed 20261208; ledger `research/rust-port-deletions.json`).
Harness: `research/specs/godiff/{go.mod,main.go}` plus native `src/tools/godiff_compare.rs`.

---

## 1. What this harness is for, and what it is not

| question | answered here? |
|---|---|
| Does the oracle's arithmetic match Python big integers? | yes, by the oracle itself (spec §3.3) |
| Does the oracle's arithmetic match the **generic algorithm as written in Go's source at the recorded SHA**? | **yes** — this harness, over the case set of §6 |
| Does the *compiled AMD64 assembly* implement the generic semantics? | **no** — that is the proof obligation (spec §4), not a test |
| Is any assembled routine correct? | **no** — nothing here discharges a proof obligation |

The Go half **text-copies** the four generic bodies (`addMulVVW` from
`crypto/internal/fips140/bigmod/nat.go`; `addVV_g`, `mulAddVWW_g`, `mulAddWWW_g`,
`addMulVVWW_g` from `math/big/arith.go`) verbatim into a scratch `package main` and records
the source files' SHA-256. The copy is checkable against P4 by `diff`. This is honest about
scope:

- it tests the **generic algorithm as written in the source at the pinned SHA**;
- it is **not** a compiled assembly routine (the assembly paths are separate targets);
- it is **not** an imported internal package (out-of-tree code cannot import
  `crypto/internal/...` or the unexported `math/big` helpers);
- it is **not** a proof, and it confers no soundness on any sealed result.

The Go and Python random generators are **not** required to agree. The harness compares
**per case, in file order, against the oracle model**; it never shares a random stream.

## 2. Pinned toolchain and source (all recorded in the receipt)

| id | item | recorded value |
|---|---|---|
| P1/P3 | `go version` | `go version go1.27.4-X:nodwarf5 linux/amd64` |
| P3 | `GOARCH` | `amd64` (binary path `/usr/bin/go`, `GOROOT=/usr/lib/go`) |
| P2 | `sha256sum /usr/bin/go` | `ea076710e0e7cad64ef1302d8297565c4a88a492380e3062eab4d6bd24f64798` |
| P4 | `sha256sum $(go env GOROOT)/src/crypto/internal/fips140/bigmod/nat.go` | `8bde769fa598a9259638701bd993ce72171be2d136525487c338d1a2976f6301` |
| P4 | `sha256sum $(go env GOROOT)/src/math/big/arith.go` | `6385f7d61018d118e7340803194d54ede7f26363bf5869db50ba7b7d4285e766` |
| P5 | copied bodies checked verbatim | `diff` clean against source lines `nat.go:905-925`, `arith.go:48-54,62-74,244-253,255-268` |
| P8 | `sha256sum research/specs/go-addmulvvw.md` | `9c0e2aba17d973f372fa1545f7c89c4fbe6f32111a285efb7b9c406f24d30118` |
| P8 | `sha256sum research/specs/go_addmulvvw_oracle.py` | `1ed33804e67e7a6cd79530578b81809afa634264b6bc44ae15340fb0c9745d8f` |
| P8 | `sha256sum research/specs/godiff/main.go` | `f9614c04e239d9c03876812ba1e5f651b5017570feac5b8ab9f394645d42fd8c` |

If P5 disagreed with the spec's recurrence or argument order, the specification would be
**amended before the run** (AGENTS §9). It did not: the copied bodies are `Z' + B^N·c =
Z + X·y` for `addMulVVW` and `Z' + B^N·c = X + m·Y + a` for `addMulVVWW`, matching §1.1/§1.6.

## 3. Case exchange, and the corrected typed decoding (T11.57.4.2)

Case record (written by Go → `cases.jsonl`):

```json
{"kind": "addmulvvw",  "n": 16, "x": ["0x…", …], "y": "0x…", "z": ["0x…", …]}
{"kind": "addvv",      "n": 16, "x": ["0x…", …], "y": ["0x…", …]}
{"kind": "muladdvww",  "n": 16, "x": ["0x…", …], "y": "0x…", "r": "0x…"}
{"kind": "addmulvvww", "n": 16, "x": ["0x…", …], "m": "0x…", "y": ["0x…", …], "a": "0x…"}
```

Result record (Go → `results.jsonl`): `{"kind": …, "z": ["0x…", …], "c": "0x…"}`.

**The XCII.357 draft decoded `y` as `any` and then wrote `limbs(in.Y.([]any))` while `limbs`
took `[]string`.** Go performs no implicit `[]any → []string` conversion, so that draft could
not compile. The committed reader types every field explicitly and inspects the polymorphic
`y` only through `json.RawMessage`, decoded into the concrete type each kind requires:

```go
// Every field is explicitly typed; Y is inspected only through json.RawMessage.
type wireCase struct {
	Kind string          `json:"kind"`
	N    int             `json:"n"`
	X    []string        `json:"x"`
	Y    json.RawMessage `json:"y"` // a string, or an array of strings
	Z    []string        `json:"z"`
	M    string          `json:"m"`
	R    string          `json:"r"`
	A    string          `json:"a"`
}

func scalar(raw json.RawMessage) uint { // "0x…" -> one word
	var s string
	if err := json.Unmarshal(raw, &s); err != nil { panic(err) }
	return parseWord(s)
}

func array(raw json.RawMessage) []uint { // ["0x…", …] -> limbs
	var xs []string
	if err := json.Unmarshal(raw, &xs); err != nil { panic(err) }
	return parseWords(xs)
}
```

`addvv` and `addmulvvww` call `array(in.Y)`; `addmulvvw` and `muladdvww` call `scalar(in.Y)`.
There is no `any` and no type assertion on the read path. `parseWord` is
`strconv.ParseUint(s[2:], 16, 64)`.

**Signature correction.** The draft also called
`addMulVVWW_g(z, x, uint(m), y, uint(a))`; the pinned source
(`arith.go:255`) is `addMulVVWW_g(z, x, y []Word, m, a Word)`. The committed harness uses the
source order.

## 4. The harness as committed

`research/specs/godiff/main.go` is stdlib-only and offline:

1. builds a deterministic corpus (§6);
2. writes cases to a temporary `cases.jsonl` and **reads them back through `wireCase`** above
   (so the fixed decoder is actually exercised);
3. runs the copied generic bodies and writes `results.jsonl`;
4. invokes `target/debug/spec_godiff_compare cases.jsonl results.jsonl`, which recomputes every case with
   the oracle's `check_*` wrappers (so the spec's bound assertions also fire) and prints the
   verdict.

The native `spec_godiff_compare` uses `src/tools/godiff_compare.rs` and `src/tools/go_addmulvvw_oracle.rs` in-process (previously `research/specs/godiff/compare.py` imported the Python oracle);
no shared RNG, no network, no module downloads.

## 5. Command and verbatim result (T11.57.4.4)

From the repository root, all offline and under `tools/cap.sh 4G`:

```bash
cd research/specs/godiff
GOPROXY=off GOFLAGS=-mod=mod GOTOOLCHAIN=local \
  /mnt/1tb_kingston/Tekmerion/tools/cap.sh 4G -- go run .
```

Verbatim output:

```text
go_harness cases=14344 read_back=14344 seed=20261208 widths=[1 2 3 4 5 8 12 16 24 32] boundary_widths=[1 2 4 16 24 32]
go_harness kind=addmulvvw cases=3424
go_harness kind=addvv cases=2776
go_harness kind=muladdvww cases=2992
go_harness kind=addmulvvww cases=5152
differential_cases 14344 mismatches 0
cap.sh: group=2320463 rc=0 sampled_group_peak_rss_kb=44688 max_process_vmhwm_kb=27344
```

`mismatches 0`, exit status 0. Any mismatch would be recorded as a **specification defect**
(AGENTS §9), never retried with a different seed.

## 6. Coverage of this run (T11.57.4.2)

- **Random sweep**, `math/rand` seed 20261208, 256 cases per (operation, width), widths
  `n ∈ {1,2,3,4,5,8,12,16,24,32}` — this includes the 1536-bit (`n = 24`) and 2048-bit
  (`n = 32`) targets that the XCII.357 draft stopped short of (it ended at 16).
  Per op: `256 × 10 = 2560`.
- **Constructed carry-boundary corpus**, radix `2^64`, widths `n ∈ {1,2,4,16,24,32}`, limb
  patterns `{zero, max, alt_lo_hi, alt_hi_lo, one_low, one_high}` and scalar digits
  `{0, 1, B−2, B−1}` (plus `{0, 1, B−1}` for addends):
  - `addmulvvw`: 6 widths × 6 x-patterns × 4 y × 6 z-patterns = 864;
  - `addvv`: 6 widths × 6 × 6 = 216;
  - `muladdvww`: 6 widths × 6 x-patterns × 4 y × 3 r = 432;
  - `addmulvvww`: 6 widths × 6 x-patterns × 4 m × 6 y-patterns × 3 a = 2592.
- Totals per operation: `addmulvvw 3424`, `addvv 2776`, `muladdvww 2992`,
  `addmulvvww 5152`; **aggregate 14344**.

Only 64-bit cases go to Go: a Go `Word` is 64-bit, so narrower radices remain a Python-only
cross-check (the oracle's exhaustive sweep, §9 of the oracle). The boundary corpus includes
all-maximal words, which is exactly where the `addMulVVWW` cap `min(m+1, B−1)` binds.

## 7. Status table

| step | status | notes |
|---|---|---|
| oracle committed, seeded, reproduces published vectors | done (XCII.357) | random totals unchanged by XCII.360 |
| spec bound `c ≤ min(m+1, B−1)` corrected | done (XCII.360) | derivation in spec §1.6 |
| P1–P5, P8 recorded | done (XCII.360) | table §2; receipt |
| Go half committed and run | done (XCII.360) | 14344 cases, 0 mismatches |
| differential comparison | **0 mismatches** | generic algorithm at the recorded SHA only |

## 8. What is NOT claimed

- **No compiled Go binary and no assembly routine** were tested or verified. The run exercises
  the generic source, text-copied; the AMD64 `addMulVVW1024/1536/2048` assembly paths and any
  compiled object remain unprejudiced proof targets (spec §4).
- **No HOL theorem** and no trusted-base change. Passing a differential is not a proof.
- The result is scoped to Go `go1.27.4-X:nodwarf5` at the recorded `nat.go`/`arith.go` SHAs and
  to this case set. It does not generalise to another release, another architecture, or another
  case set.
- Nothing in `src/`, `tools/bridge.ml`, `BIGNUM_OPS`, or any sealed artifact was touched.
