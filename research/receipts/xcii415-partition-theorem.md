# XCII.415 — the dispatch partition is a kernel theorem (T11.70.1–.4)

The OCaml 256-value enumeration in `tools/go_addmulvvw_concrete_gate.ml` is a
pre-filter. It runs in OCaml over parsed guards, so the parser and evaluator are
trusted: exhaustive sampling there is a test, not a proof. This receipt records
the replacement evidence — a kernel theorem for obligation (i) — and the three
controls that close the word-truncation, atom-matching and path-correspondence
escapes.

Run through `tools/run_go_addmulvvw_concrete_gate.sh`, which compiles, links and
runs the gate under `tools/cap.sh 12G` (one process). The statement files are
read-only and unchanged.

## 1. Obligation (i): the partition theorem

For the frozen r3 statement the two parsed dispatch guards, with `PRE s` fixed
true, are

```text
P_ADX     = \b. b = 1
P_generic = \b. ~(b = 1)
```

The atom `read (memory :> bytes8 (word sadr)) s` is translated to the dispatch
byte `b` and every `word n` literal to `n MOD 256`. `ARITH_RULE` then proves

```text
|- !b:num. b < 256 ==>
     ((P_ADX b \/ P_generic b) /\ ~(P_ADX b /\ P_generic b))
```

which prints as

```text
PARTITION_THEOREM ... :: |- forall b.
    b < 256 ==> (b = 1 \/ ~(b = 1)) /\ ~(b = 1 /\ ~(b = 1))
PARTITION_THEOREM_DIGEST ... :: sha256:1686e0eea6818f5fc49aed3ca3ecf7198a1e585908460ab93ba9d55aa3c0b75a (hyps=0 mask=[1;2;3] method=ARITH_RULE (kernel Presburger))
```

* hypotheses: `hyps=0`
* axiom mask: `[1;2;3]` (ETA_AX, SELECT_AX, INFINITY_AX)
* method: `ARITH_RULE` (HOL Light's kernel Presburger decision procedure)
* digest: `sha256:1686e0eea6818f5fc49aed3ca3ecf7198a1e585908460ab93ba9d55aa3c0b75a`

`ARITH_RULE` closed the r3 guards directly, so no 256-way case split was
needed; a case split is the fallback, `TAUT` alone is not (it yields mask
`[1;2]`, and the fallback conjoins a numeral witness to restore `[1;2;3]`).

The same run also refuses M16 in the kernel rather than only in the pre-filter:

```text
ESCAPE M16_theorem = REFUSED :: the kernel partition theorem could not be proved
  for the parsed guards P_ADX b = b = 1 and P_generic b = ~(b = 1) /\ ~(b = 42):
  the guards are not exhaustive and exclusive over b < 256
```

### Assurance

`assurance_name` now maps `n >= 4` to `L4`; `L5` can never print. The OCaml
pre-filter alone justifies at most `L3` (full domain) or `L2` (sample); the
structural path reaches `L4` only via the theorem. The concrete-only path stays
`L2`.

## 2. Obligation (ii): the decoded dispatch fact

The fact file `research/specs/go-addmulvvw-dispatch.tsv` records the compare
site and byte from the 209-instruction decode
(`tests/fixtures/go_addmulvvw1024.steps.tsv`, rows 0–1;
`research/receipts/xcii364-go-assembly.md` §18.2):

```text
site_offset 0x0  cmpb  compare_byte 0x1
branch_offset 0x7  je   branch_target 0x1f2
```

The gate takes `--dispatch-fact FILE`; the runner injects it for every mode.
Obligation (ii) is separate from (i):

```text
ESCAPE obligation_ii_fact       = ACCEPT :: ... obligation_i=kernel_theorem obligation_ii=decoded(site=offset 0x0 byte=1) ...
ESCAPE obligation_ii_absent     = REFUSED :: obligation (ii) path correspondence: no decoded dispatch fact supplied (pass --dispatch-fact FILE)
ESCAPE obligation_ii_wrong_byte = REFUSED :: obligation (ii) path correspondence: the decoded dispatch fact names byte 2, but the ADX guard tests byte 1
```

Partition correctness (i) does not stand in for path correspondence (ii).

## 3. Word truncation (M17)

M17 replaces the generic guard's literal `word 1` with `word 257`. At 8 bits
these are the same byte; `guard_num` now normalises `word n` to `n MOD 256`.
The old reading (257 treated as a distinct numeral) grows an overlap at `b = 1`;
the truncated reading is the baseline partition.

```text
ESCAPE M17_old = REFUSED :: the dispatch predicates overlap at b = 1: an input satisfies both paths
ESCAPE M17_new = ACCEPT(equivalent) :: M17_WORD_TRUNCATION: |- 257 MOD 256 = 1 (hyps=0 mask=[1;2;3]) :: theorem_matches_baseline=true
```

The equivalence is granted only after the kernel fact `257 MOD 256 = 1` is
proved; the M17 partition theorem is syntactically the same term as the
baseline's. In the mutation table M17 is `EQUIVALENT(M17_WORD_TRUNCATION)`, not a
survivor and not forced into a rejection.

## 4. Exact atom matching (M18)

`is_read_sadr_atom` was replaced by `is_exact_read_atom`, which requires

```text
read (memory :> bytes8 (word sadr)) <state>
```

with `<state>` the clause's own lambda binder. The old check only looked for the
subterms `read`, `bytes8` and `sadr`. M18 keeps every subterm but reads `... s9`
while the clause binds `\s.`:

```text
ESCAPE atom_lookalike = REFUSED :: dispatch atom is not exactly `read (memory :> bytes8 (word sadr)) s`: the state or memory operand differs
```

M18 is structure-refused in the mutation table; the OCaml pre-filter and the
kernel translation share the same exact matcher, so neither silently abstracts a
look-alike as the dispatch byte.

## 5. Assurance report

```text
ESCAPE assurance = L4
ESCAPE L5 = UNREACHABLE(maps to L4) :: assurance_name 5 = L4
```

## 6. Controls and results

`--selfcheck` (r2/r3, M16):

```text
SELFCHECK r2 = REFUTED (exit 1) [assurance=L3]
SELFCHECK r3 = WITNESSED (exit 0) [assurance=L3]
SELFCHECK concrete-only(r3) assurance=L2 (expected L2)
SELFCHECK structure(r3) = ACCEPT(assurance=L4) :: theorem_digest=sha256:1686e0ee... obligation_i=kernel_theorem obligation_ii=decoded
SELFCHECK M16 = REFUSED :: old_sample=ACCEPT full_domain=REFUSED(b = 42)
=== SELFCHECK_OK ===
```

`--mutate` (18 mutants, now M1–M18):

```text
MUTROW M17 struct=OK ... real=ACCEPT => EQUIVALENT(M17_WORD_TRUNCATION)
MUTROW M18 struct=REFUSED real=NOT_RUN => REJECTED(structure) :: dispatch atom is not exactly ...
MUTATE_RESULT: no survivors (18 mutants; 7 refuted, 6 structure-refused,
  1 vacuous, 0 inadmissible, 2 unsupported, 2 equivalent, 0 survivors,
  0 unresolved, 0 unparseable)
=== MUTATION_GATE_OK ===
```

Other pre-existing controls (`--selftest`, `--selftest-partition-old`,
`--selftest-interpretation`, `--selftest-m5-variant`) remain green; in
particular `--selftest-partition-old` still shows the old four-value sample
accepting M16 while the 256-value domain refuses it at `b = 42`.

`cargo test --offline --test spec_gate_controls` (run under `tools/cap.sh 16G`):

```text
running 3 tests
test spec_gate_source_keeps_the_full_domain_and_the_assurance_cap ... ok
test spec_gate_closes_word_atom_and_path_escapes ... ok
test spec_gate_refutes_r2_witnesses_r3_and_refuses_m16 ... ok

test result: ok. 3 passed; 0 failed
```

## 7. Digests

```text
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
32ba37264840e9664f0511c6c0a3276ea029ce0a1faad877ba05fbdc26435262  research/specs/go-addmulvvw-statement-r3.txt
9bb06238e5693ef1ea60036a76b95cf67fab46bf9df914277f1072403444121e  research/specs/go-addmulvvw-statement.txt
a40c60162974b365030f2ad0f193ec71d4ca2f8c964d41c7b89cdea75959fc0a  research/specs/go-addmulvvw-dispatch.tsv
```

`git diff HEAD` over the three statement files and the freeze JSON is empty, so
these are the before and after digests.
