# Differential test: committed oracle vs Go's generic fallback

**Status: `pending-toolchain`. Not run, not partially run, no result claimed.**

XCII.357 / T11.56.6.3. Specification under test: `research/specs/go-addmulvvw.md`
(§1.1–1.2, §1.6). Oracle: `research/specs/go_addmulvvw_oracle.py` (seed 20261208).

---

## 1. What this harness is for, and what it is not

| question | answered here? |
|---|---|
| Does the oracle's arithmetic match Python big integers? | yes, by the oracle itself (§3.3 of the spec) |
| Does the oracle's arithmetic match Go's **generic fallback** source? | this harness, once a toolchain and pinned source are supplied |
| Does the *compiled AMD64 assembly* implement the fallback semantics? | **no** — that is the proof obligation (§4), not a test |
| Is the assembled routine correct? | **no** — nothing here discharges a proof obligation |

The harness is a *specification check against the reference implementation*. Passing it means
the equations of §1.1/§1.6 are the equations Go's fallback computes. It says nothing about the
assembly paths, which are the actual proof targets, and nothing about any element of the trusted
base.

It also cannot run in this repository: there is no Go toolchain, no Go source, no Go object, and
no network. Everything below is a procedure to be executed when a toolchain and a pinned release
are supplied, under the same resource discipline (AGENTS §7a: any `go build`/`go test` that can
allocate more than a couple of GB goes through `tools/cap.sh`; proofs, not tests, need the
12 G cap).

## 2. Preconditions (all `to-derive`; see spec §2.6)

Do not start until each row is filled and recorded in the run's freeze receipt:

| id | precondition | recorded as |
|---|---|---|
| P1 | Go release tag + commit SHA, source tarball SHA-256 | receipt |
| P2 | Object under test (if any) SHA-256 + build command | receipt |
| P3 | `go version`, `GOARCH`, `GOAMD64`, `GOFLAGS`, `-trimpath` | receipt |
| P4 | Exact paths + SHA-256 of the fallback source files containing `addVV_g`, `mulAddVWW_g`, `addMulVVW_g`, `addMulVVWW_g` | receipt |
| P5 | The fallback bodies, quoted verbatim, read from P4 — not recalled | receipt |
| P8 | `sha256sum research/specs/go-addmulvvw.md research/specs/go_addmulvvw_oracle.py`, published and timestamped **before** the run | receipt |

If P5 disagrees with the spec's recurrence or argument order, the specification is **amended
before the run** and the amendment is part of the published revision. Amending after seeing a
differential outcome is forbidden (AGENTS §9).

## 3. Case exchange (no RNG portability assumption)

CPython's `random.Random` and Go's generators do not produce the same stream, so the harness does
not try to share a seed. Instead Python writes the cases, Go consumes them, Python compares:
`JSONL` in, `JSONL` out, one record per case, in the same order.

Case record (Python → Go):

```json
{"kind": "addmulvvw",  "n": 16, "x": ["0x…", …], "y": "0x…", "z": ["0x…", …]}
{"kind": "addvv",      "n": 16, "x": ["0x…", …], "y": ["0x…", …]}
{"kind": "muladdvww",  "n": 16, "x": ["0x…", …], "y": "0x…", "r": "0x…"}
{"kind": "addmulvvww", "n": 16, "x": ["0x…", …], "m": "0x…", "y": ["0x…", …], "a": "0x…"}
```

Result record (Go → Python): `{"kind": …, "z": ["0x…", …], "c": "0x…"}`.

All values are 64-bit limbs written as lowercase hex with `0x`; the Go side parses with
`strconv.ParseUint(s[2:], 16, 64)`.

## 4. Driver (Python, derive from the committed oracle)

Put this beside the oracle as `go_addmulvvw_difftest_gen.py` when the run is made, and copy it
to `.bench/xcii357-difftest/gen.py` (it is *not* committed by XCII.357, to avoid shipping a
harness whose Go half cannot be exercised here):

```python
#!/usr/bin/env python3
"""Emit differential cases from the committed oracle; compare Go's replies."""
import json
import random
import sys

sys.path.insert(0, "research/specs")
import go_addmulvvw_oracle as O


def emit(path, seed=20261208, trials=2000):
    rng = random.Random(seed)
    with open(path, "w") as f:
        for bits in O.RADICES:
            for n in O.WIDTHS:
                for _ in range(trials):
                    x, y, z = O.rand_case(bits, n, rng)
                    m = rng.randrange(1 << bits)
                    a = rng.randrange(1 << bits)
                    r = rng.randrange(1 << bits)
                    # Only 64-bit cases go to Go: narrower radices are a Python-only
                    # cross-check against the same recurrence.
                    if bits != 64:
                        continue
                    rec = lambda kind, **kw: f.write(json.dumps(dict(kind=kind, n=n, **kw)) + "\n")
                    rec("addmulvvw", x=[hex(v) for v in x], y=hex(y), z=[hex(v) for v in z])
                    rec("addvv", x=[hex(v) for v in x], y=[hex(v) for v in z])
                    rec("muladdvww", x=[hex(v) for v in x], y=hex(y), r=hex(r))
                    rec("addmulvvww", x=[hex(v) for v in x], m=hex(m),
                        y=[hex(v) for v in z], a=hex(a))


def compare(cases_path, results_path):
    cases = [json.loads(l) for l in open(cases_path)]
    results = [json.loads(l) for l in open(results_path)]
    assert len(cases) == len(results), (len(cases), len(results))
    bad = 0
    for case, got in zip(cases, results):
        n = case["n"]
        parse = lambda xs: [int(v, 16) for v in xs]
        if case["kind"] == "addmulvvw":
            z, c = O.addmulvvw(64, n, parse(case["x"]), int(case["y"], 16), parse(case["z"]))
        elif case["kind"] == "addvv":
            z, c = O.addvv(64, n, parse(case["x"]), parse(case["y"]))
        elif case["kind"] == "muladdvww":
            z, c = O.muladdvww(64, n, parse(case["x"]), int(case["y"], 16), int(case["r"], 16))
        elif case["kind"] == "addmulvvww":
            z, c = O.addmulvvww(64, n, parse(case["x"]), int(case["m"], 16),
                                parse(case["y"]), int(case["a"], 16))
        else:
            raise SystemExit(f"unknown kind {case['kind']}")
        if parse(got["z"]) != z or int(got["c"], 16) != c:
            bad += 1
            print("MISMATCH", case["kind"], case, got)
    print("differential_cases", len(cases), "mismatches", bad)
    return 1 if bad else 0


if __name__ == "__main__":
    if sys.argv[1] == "emit":
        emit(sys.argv[2])
    else:
        raise SystemExit(compare(sys.argv[2], sys.argv[3]))
```

## 5. Go half (procedure, not committed)

The fallback routines are **internal** to the standard library (`math/big` and
`crypto/internal/fips140/bigmod`), so an out-of-tree program cannot import them. The harness
therefore *copies the pinned fallback bodies verbatim* into a scratch package and records the
source file hashes it copied from (P4). This is the intended test: the copied text *is* the
reference implementation, and the copy is checkable against P4 by `sha256sum`.

```bash
# Scratch only; .bench/ is git-ignored. Nothing here is committed.
mkdir -p .bench/xcii357-difftest
cd .bench/xcii357-difftest
# 1. copy the pinned fallback bodies (files per P4) into arith_ref.go, verbatim,
#    package main, adding nothing but the driver below
# 2. sha256sum the copied files against P4 and paste into the receipt
# 3. run the driver, reading the Python-emitted cases from stdin
cat > main.go <<'EOF'
package main

// addVV_g, mulAddVWW_g, addMulVVW_g, addMulVVWW_g copied verbatim from the
// pinned release (P4). Do not edit the bodies.

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"strconv"
)

type caseRec struct {
	Kind string   `json:"kind"`
	N    int      `json:"n"`
	X    []string `json:"x"`
	Y    any      `json:"y"`
	Z    []string `json:"z"`
	M    string   `json:"m"`
	R    string   `json:"r"`
	A    string   `json:"a"`
}

type resRec struct {
	Kind string   `json:"kind"`
	Z    []string `json:"z"`
	C    string   `json:"c"`
}

func limbs(xs []string) []uint {
	out := make([]uint, len(xs))
	for i, s := range xs {
		v, _ := strconv.ParseUint(s[2:], 16, 64)
		out[i] = uint(v)
	}
	return out
}

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Buffer(make([]byte, 1<<20), 1<<24)
	enc := json.NewEncoder(os.Stdout)
	for sc.Scan() {
		var in caseRec
		if err := json.Unmarshal(sc.Bytes(), &in); err != nil {
			panic(err)
		}
		var z []uint
		var c uint
		switch in.Kind {
		case "addmulvvw":
			y, _ := strconv.ParseUint(in.Y.(string)[2:], 16, 64)
			z = limbs(in.Z)
			c = addMulVVW_g(z, limbs(in.X), uint(y))
		case "addvv":
			z = make([]uint, in.N)
			c = addVV_g(z, limbs(in.X), limbs(in.Y.([]any)))
		case "muladdvww":
			y, _ := strconv.ParseUint(in.Y.(string)[2:], 16, 64)
			r, _ := strconv.ParseUint(in.R[2:], 16, 64)
			z = make([]uint, in.N)
			c = mulAddVWW_g(z, limbs(in.X), uint(y), uint(r))
		case "addmulvvww":
			m, _ := strconv.ParseUint(in.M[2:], 16, 64)
			a, _ := strconv.ParseUint(in.A[2:], 16, 64)
			z = make([]uint, in.N)
			c = addMulVVWW_g(z, limbs(in.X), uint(m), limbs(in.Y.([]any)), uint(a))
		default:
			panic(in.Kind)
		}
		out := resRec{Kind: in.Kind, C: fmt.Sprintf("0x%x", c)}
		for _, w := range z {
			out.Z = append(out.Z, fmt.Sprintf("0x%x", w))
		}
		_ = enc.Encode(out)
	}
}
EOF
```

The exact signatures `addMulVVWW_g(z, x []Word, m Word, y []Word, a Word)` and the argument
order are **`to-derive`** (§2.6 P4/P5). The driver above is written against the specification's
equation (AWW); if the pinned source orders the arguments differently, the driver is corrected
to match the source and the specification is amended *before* the run.

Commands, once a toolchain exists (offline; no module downloads):

```bash
# from the repository root
python3 .bench/xcii357-difftest/gen.py emit .bench/xcii357-difftest/cases.jsonl
cd .bench/xcii357-difftest
GOFLAGS=-mod=mod GOPROXY=off GOTOOLCHAIN=local \
  ../../tools/cap.sh 4G -- go run . < cases.jsonl > results.jsonl
cd ../..
python3 .bench/xcii357-difftest/gen.py compare \
  .bench/xcii357-difftest/cases.jsonl .bench/xcii357-difftest/results.jsonl
```

Expected last line: `differential_cases <n> mismatches 0`, exit status 0. Any mismatch is a
**specification defect** until shown otherwise; it is recorded, not retried with a different
seed.

## 6. Coverage of the differential run

- All 64-bit cases from the oracle's sweep: `n ∈ {1,2,3,4,5,8,16}` and the oracle's 2000
  cases per width per shape, i.e. up to 4 shapes × 2000 × 7 widths (the generator above emits
  the 64-bit radix only; the narrower radices remain a Python-only check because Go's `Word` is
  64-bit).
- The published vectors of the specification's §3.3, re-emitted as explicit cases, including
  `V_small_B=2^64 N=2`, `V_1024_structured`, `V_1024_random`, `V_addVV_max`, `V_mulAddVWW_max`,
  `V_addMulVVWW_max`, and the five `EDGE` rows.
- The bound witnesses: `c <= y` for `addMulVVW`/`mulAddVWW`, `c <= 1` for `addVV`,
  `c <= m + 1` for `addMulVVWW` (with the `m = 0, a = B - 1, X = B^N - 1` witness).

## 7. Status table

| step | status | blocked on |
|---|---|---|
| oracle committed, seeded, reproduces published vectors | done (XCII.357) | — |
| spec corrected, published | done (XCII.357) | — |
| P1–P5, P8 recorded in a freeze receipt | pending | Go release + toolchain supplied |
| Python driver `gen.py` at the path above | pending | written only when the Go half exists |
| Go half compiled and run | **`pending-toolchain`** | Go toolchain + pinned source |
| differential comparison | **`pending-toolchain`** | the row above |

No differential result is claimed by XCII.357. The only executable artifact in this
specification set today is the Python oracle, which validates the model against Python big
integers.
