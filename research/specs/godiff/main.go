// Command godiff is a bounded differential harness for Go's generic (pure-Go)
// word-arithmetic routines, checked against the committed Python oracle at
// research/specs/go_addmulvvw_oracle.py (retired; the retained native
// implementation of the same model is `spec_go_addmulvvw_oracle`).
//
// # What this tests
//
// addMulVVW is COPIED VERBATIM from Go's source at
//
//	$(go env GOROOT)/src/crypto/internal/fips140/bigmod/nat.go
//	SHA-256 8bde769fa598a9259638701bd993ce72171be2d136525487c338d1a2976f6301
//
// and addVV_g, mulAddVWW_g, mulAddWWW_g, addMulVVWW_g are COPIED VERBATIM from
//
//	$(go env GOROOT)/src/math/big/arith.go
//	SHA-256 6385f7d61018d118e7340803194d54ede7f26363bf5869db50ba7b7d4285e766
//
// with math/big's `type Word uint` represented here by the alias `Word = uint`
// (identical on 64-bit platforms).
//
// It tests the GENERIC ALGORITHM AS WRITTEN IN THOSE SOURCES, text-copied into
// a scratch package. It is NOT a compiled assembly routine, NOT an imported
// internal package (impossible out of tree), and NOT a proof. Passing here says
// the recurrence in research/specs/go-addmulvvw.md matches those generic
// bodies; it says nothing about the assembly paths or any sealed result.
//
// # Workflow
//
//  1. build a deterministic corpus: a fixed-seed random sweep (math/rand seed
//  20261208. over widths {1,2,3,4,5,8,12,16,24,32} plus a constructed
//     maximal/alternating-word boundary corpus at widths {1,2,4,16,24,32};
//  2. write the cases as JSONL, then READ THEM BACK through the typed decoder
//     below (json.RawMessage per field: no []any -> []string conversion);
//  3. run the copied routines, write the replies as JSONL;
//  4. invoke the native `spec_godiff_compare` binary, which recomputes every
//     case with the native oracle model and prints
//     `differential_cases <N> mismatches 0` (exit 1 on any mismatch).
//
// The Go and Python RNGs are never required to agree: comparison is per case,
// in file order, against the oracle model.
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"math/bits"
	"math/rand"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
)

// Word is math/big's limb type on this (64-bit) platform.
type Word = uint

// ---------------------------------------------------------------------------
// VERBATIM COPY 1
//
// Source: $(go env GOROOT)/src/crypto/internal/fips140/bigmod/nat.go, lines
// 905-928. SHA-256 recorded above. Do not edit.
// ---------------------------------------------------------------------------

// addMulVVW multiplies the multi-word value x by the single-word value y,
// adding the result to the multi-word value z and returning the final carry.
// It can be thought of as one row of a pen-and-paper column multiplication.
//
//go:norace
func addMulVVW(z, x []uint, y uint) (carry uint) {
	_ = x[len(z)-1] // bounds check elimination hint
	for i := range z {
		hi, lo := bits.Mul(x[i], y)
		lo, c := bits.Add(lo, z[i], 0)
		// We use bits.Add with zero to get an add-with-carry instruction that
		// absorbs the carry from the previous bits.Add.
		hi, _ = bits.Add(hi, 0, c)
		lo, c = bits.Add(lo, carry, 0)
		hi, _ = bits.Add(hi, 0, c)
		carry = hi
		z[i] = lo
	}
	return carry
}

// ---------------------------------------------------------------------------
// VERBATIM COPY 2
//
// Source: $(go env GOROOT)/src/math/big/arith.go. SHA-256 recorded above.
// Lines: mulAddWWW_g 48-52, addVV_g 63-73, mulAddVWW_g 244-253,
// addMulVVWW_g 255-269. Do not edit the bodies.
// ---------------------------------------------------------------------------

// z1<<_W + z0 = x*y + c
func mulAddWWW_g(x, y, c Word) (z1, z0 Word) {
	hi, lo := bits.Mul(uint(x), uint(y))
	var cc uint
	lo, cc = bits.Add(lo, uint(c), 0)
	return Word(hi + cc), Word(lo)
}

// The resulting carry c is either 0 or 1.
func addVV_g(z, x, y []Word) (c Word) {
	if len(x) != len(z) || len(y) != len(z) {
		panic("addVV len")
	}

	for i := range z {
		zi, cc := bits.Add(uint(x[i]), uint(y[i]), uint(c))
		z[i] = Word(zi)
		c = Word(cc)
	}
	return
}

func mulAddVWW_g(z, x []Word, y, r Word) (c Word) {
	if len(x) != len(z) {
		panic("mulAddVWW len")
	}
	c = r
	for i := range z {
		c, z[i] = mulAddWWW_g(x[i], y, c)
	}
	return
}

func addMulVVWW_g(z, x, y []Word, m, a Word) (c Word) {
	if len(x) != len(z) || len(y) != len(z) {
		panic("addMulVVWW len")
	}

	c = a
	for i := range z {
		z1, z0 := mulAddWWW_g(y[i], m, x[i])
		lo, cc := bits.Add(uint(z0), uint(c), 0)
		c, z[i] = Word(cc), Word(lo)
		c += z1
	}
	return
}

// ---------------------------------------------------------------------------
// Corpus generation
// ---------------------------------------------------------------------------

const (
	seed       = 20261208
	perWidthOp = 256 // random cases per (operation, width)
	maxWord    = ^uint(0)
)

var (
	// Includes the 1536-bit (n=24) and 2048-bit (n=32) targets.
	randomWidths   = []int{1, 2, 3, 4, 5, 8, 12, 16, 24, 32}
	boundaryWidths = []int{1, 2, 4, 16, 24, 32}
	patterns       = []string{"zero", "max", "alt_lo_hi", "alt_hi_lo", "one_low", "one_high"}
	scalars        = []uint{0, 1, maxWord - 1, maxWord}
)

// caseRec is the wire form written to cases.jsonl. Y is JSON either a string
// (addmulvvw, muladdvww) or an array of strings (addvv, addmulvvww).
type caseRec struct {
	Kind string          `json:"kind"`
	N    int             `json:"n"`
	X    []string        `json:"x"`
	Y    json.RawMessage `json:"y"`
	Z    []string        `json:"z,omitempty"`
	M    string          `json:"m,omitempty"`
	R    string          `json:"r,omitempty"`
	A    string          `json:"a,omitempty"`
}

func hexWord(v uint) string { return fmt.Sprintf("0x%x", v) }

func hexWords(xs []uint) []string {
	out := make([]string, len(xs))
	for i, v := range xs {
		out[i] = hexWord(v)
	}
	return out
}

func rawWord(v uint) json.RawMessage {
	b, err := json.Marshal(hexWord(v))
	if err != nil {
		panic(err)
	}
	return b
}

func rawWords(xs []uint) json.RawMessage {
	b, err := json.Marshal(hexWords(xs))
	if err != nil {
		panic(err)
	}
	return b
}

func randWords(rng *rand.Rand, n int) []uint {
	s := make([]uint, n)
	for i := range s {
		s[i] = uint(rng.Uint64())
	}
	return s
}

func patternWords(name string, n int) []uint {
	s := make([]uint, n)
	switch name {
	case "zero":
		// all zeros
	case "max":
		for i := range s {
			s[i] = maxWord
		}
	case "alt_lo_hi":
		for i := range s {
			if i%2 == 1 {
				s[i] = maxWord
			}
		}
	case "alt_hi_lo":
		for i := range s {
			if i%2 == 0 {
				s[i] = maxWord
			}
		}
	case "one_low":
		s[0] = 1
	case "one_high":
		s[n-1] = 1
	default:
		panic(name)
	}
	return s
}

func emitCases(w *bufio.Writer, rng *rand.Rand) int {
	enc := json.NewEncoder(w)
	count := 0
	write := func(c caseRec) {
		if err := enc.Encode(c); err != nil {
			panic(err)
		}
		count++
	}

	// Random sweep.
	for _, n := range randomWidths {
		for k := 0; k < perWidthOp; k++ {
			x := randWords(rng, n)
			z := randWords(rng, n)
			y := uint(rng.Uint64())
			m := uint(rng.Uint64())
			a := uint(rng.Uint64())
			r := uint(rng.Uint64())
			write(caseRec{Kind: "addmulvvw", N: n, X: hexWords(x), Y: rawWord(y), Z: hexWords(z)})
			write(caseRec{Kind: "addvv", N: n, X: hexWords(x), Y: rawWords(z)})
			write(caseRec{Kind: "muladdvww", N: n, X: hexWords(x), Y: rawWord(y), R: hexWord(r)})
			write(caseRec{Kind: "addmulvvww", N: n, X: hexWords(x), Y: rawWords(z), M: hexWord(m), A: hexWord(a)})
		}
	}

	// Constructed carry-boundary corpus.
	smallScalars := []uint{0, 1, maxWord - 1, maxWord}
	smallScalarsNoMax := []uint{0, 1, maxWord}
	for _, n := range boundaryWidths {
		for _, px := range patterns {
			x := patternWords(px, n)
			for _, y := range smallScalars {
				for _, pz := range patterns {
					write(caseRec{Kind: "addmulvvw", N: n, X: hexWords(x), Y: rawWord(y),
						Z: hexWords(patternWords(pz, n))})
				}
			}
			for _, py := range patterns {
				write(caseRec{Kind: "addvv", N: n, X: hexWords(x), Y: rawWords(patternWords(py, n))})
			}
			for _, y := range smallScalars {
				for _, r := range smallScalarsNoMax {
					write(caseRec{Kind: "muladdvww", N: n, X: hexWords(x), Y: rawWord(y), R: hexWord(r)})
				}
			}
			for _, m := range smallScalars {
				for _, py := range patterns {
					for _, a := range smallScalarsNoMax {
						write(caseRec{Kind: "addmulvvww", N: n, X: hexWords(x),
							M: hexWord(m), Y: rawWords(patternWords(py, n)), A: hexWord(a)})
					}
				}
			}
		}
	}
	return count
}

// ---------------------------------------------------------------------------
// Typed decode + compute
// ---------------------------------------------------------------------------

// wireCase is the read side. Every field is explicitly typed; Y is inspected
// only through json.RawMessage, so there is no []any -> []string conversion
// (the XCII.357/T11.57.4.2 defect).
type wireCase struct {
	Kind string          `json:"kind"`
	N    int             `json:"n"`
	X    []string        `json:"x"`
	Y    json.RawMessage `json:"y"`
	Z    []string        `json:"z"`
	M    string          `json:"m"`
	R    string          `json:"r"`
	A    string          `json:"a"`
}

type resRec struct {
	Kind string   `json:"kind"`
	Z    []string `json:"z"`
	C    string   `json:"c"`
}

func parseWord(s string) uint {
	v, err := strconv.ParseUint(s[2:], 16, 64)
	if err != nil {
		panic(err)
	}
	return uint(v)
}

func parseWords(xs []string) []uint {
	out := make([]uint, len(xs))
	for i, s := range xs {
		out[i] = parseWord(s)
	}
	return out
}

// scalar decodes a JSON string like "0x1f" as one word.
func scalar(raw json.RawMessage) uint {
	var s string
	if err := json.Unmarshal(raw, &s); err != nil {
		panic(err)
	}
	return parseWord(s)
}

// array decodes a JSON array of hex strings as limbs.
func array(raw json.RawMessage) []uint {
	var xs []string
	if err := json.Unmarshal(raw, &xs); err != nil {
		panic(err)
	}
	return parseWords(xs)
}

func compute(in wireCase) resRec {
	switch in.Kind {
	case "addmulvvw":
		z := parseWords(in.Z) // destination pre-state, mutated in place
		c := addMulVVW(z, parseWords(in.X), scalar(in.Y))
		return resRec{Kind: in.Kind, Z: hexWords(z), C: hexWord(c)}
	case "addvv":
		z := make([]uint, in.N)
		c := addVV_g(z, parseWords(in.X), array(in.Y))
		return resRec{Kind: in.Kind, Z: hexWords(z), C: hexWord(c)}
	case "muladdvww":
		z := make([]uint, in.N)
		c := mulAddVWW_g(z, parseWords(in.X), scalar(in.Y), parseWord(in.R))
		return resRec{Kind: in.Kind, Z: hexWords(z), C: hexWord(c)}
	case "addmulvvww":
		z := make([]uint, in.N)
		c := addMulVVWW_g(z, parseWords(in.X), array(in.Y), parseWord(in.M), parseWord(in.A))
		return resRec{Kind: in.Kind, Z: hexWords(z), C: hexWord(c)}
	default:
		panic(in.Kind)
	}
}

func main() {
	dir, err := os.MkdirTemp("", "godiff-")
	if err != nil {
		panic(err)
	}
	defer os.RemoveAll(dir)
	casesPath := filepath.Join(dir, "cases.jsonl")
	resultsPath := filepath.Join(dir, "results.jsonl")

	cf, err := os.Create(casesPath)
	if err != nil {
		panic(err)
	}
	w := bufio.NewWriter(cf)
	rng := rand.New(rand.NewSource(seed))
	total := emitCases(w, rng)
	if err := w.Flush(); err != nil {
		panic(err)
	}
	if err := cf.Close(); err != nil {
		panic(err)
	}

	in, err := os.Open(casesPath)
	if err != nil {
		panic(err)
	}
	rf, err := os.Create(resultsPath)
	if err != nil {
		panic(err)
	}
	out := bufio.NewWriter(rf)
	enc := json.NewEncoder(out)
	sc := bufio.NewScanner(in)
	sc.Buffer(make([]byte, 1<<20), 1<<24)
	counts := map[string]int{}
	read := 0
	for sc.Scan() {
		var c wireCase
		if err := json.Unmarshal(sc.Bytes(), &c); err != nil {
			panic(err)
		}
		if err := enc.Encode(compute(c)); err != nil {
			panic(err)
		}
		counts[c.Kind]++
		read++
	}
	if err := sc.Err(); err != nil {
		panic(err)
	}
	if err := out.Flush(); err != nil {
		panic(err)
	}
	if err := rf.Close(); err != nil {
		panic(err)
	}
	if err := in.Close(); err != nil {
		panic(err)
	}

	fmt.Printf("go_harness cases=%d read_back=%d seed=%d widths=%v boundary_widths=%v\n",
		total, read, seed, randomWidths, boundaryWidths)
	for _, k := range []string{"addmulvvw", "addvv", "muladdvww", "addmulvvww"} {
		fmt.Printf("go_harness kind=%s cases=%d\n", k, counts[k])
	}

	compareBin := os.Getenv("TEKMERION_GODIFF_COMPARE")
	if compareBin == "" {
		for _, candidate := range []string{
			"../../../target/release/spec_godiff_compare",
			"../../../target/debug/spec_godiff_compare",
		} {
			if _, err := os.Stat(candidate); err == nil {
				compareBin = candidate
				break
			}
		}
	}
	if compareBin == "" {
		compareBin = "spec_godiff_compare"
	}
	cmd := exec.Command(compareBin, casesPath, resultsPath)
	cmd.Stdout = os.Stdout
	cmd.Stderr = os.Stderr
	if err := cmd.Run(); err != nil {
		fmt.Fprintln(os.Stderr, "differential FAILED:", err)
		os.Exit(1)
	}
}
