# XCII.357 — Go `addMulVVW` specification corrections and oracle evidence

- **Item:** T11.56.6.1 (done), T11.56.6.2 / T11.56.6.3 (partial — differential test
  `pending-toolchain`).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`. HEAD before this task: `edae20422d39f258f49f1e03409d4214777d240c`
  (`XCII.355-356: …`). No branch created.
- **Files written:** `research/specs/go-addmulvvw.md` (in place),
  `research/specs/go_addmulvvw_oracle.py` (new, committed),
  `research/specs/go_addmulvvw_difftest.md` (new), `TODO.md` (T11.56.6.1–.3, .5 note), this
  receipt. Nothing under `src/`, `tools/`, `BIGNUM_OPS`, any ledger, or any sealed artifact.
- **Constraints honoured:** no `cargo`, no HOL Light, no `tools/cap.sh`, no Go, no network, no
  capture, no sealed target, no differential test. The only executable artifact run is the
  Python oracle (≈1 s, a few MB of RSS).

## 0. Resource state (verbatim)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         102           5           0          15          23
Swap:            125          69          55
```

Available memory **23 GB** (22 GB in the first reading of this task, before the oracle runs),
below the AGENTS §7a gate of 3 × 12 GB = 36 GB. No build, proof, Go toolchain, differential
test or capture was run. The specification's §0 records both readings.

## 1. The corrections applied

The eight items the XCII.353 review required, plus two that the oracle forced while checking
them. Full argument and equations: `research/specs/go-addmulvvw.md` §1.3, §1.5, §1.6, §2.5,
§2.6, §3, §4, §5, §5.1, §6, §7, §9.

| # | defect | correction |
|---|---|---|
| 1 | `addVV` was `MULADD_FOLD_ONE` with `h_i := x_i + y_i`; the premise `h_i < B` fails at `2B−2` | `addVV` is `MONT_FOLD_N` with `d := 1`, `m k := x k`, `z k := y k`, `s k := z'_k`, `cin := 0`; conclusion `Z' + B^N c = X + Y`. `MULADD_FOLD_ONE` can never take a second *stream* |
| 2 | `addMulVVWW` was `z = x·y + r` with one input array | `Z' = (X + m·Y + a) mod B^N`, `c = (X + m·Y + a) div B^N`; recurrence `c_0 = a`, `t_i = x_i + m·y_i + c_i`, `s_i = t_i mod B`, `c_{i+1} = t_i div B`; `MONT_FOLD_N` with `d := m`, `m k := y k`, `z k := x k`, `cin := a` |
| 3 | ADX treated as two independently complete folds whose potentials are added | global potential `Φ(s) = Σ_{v∈L(s)} w_v·val_s(v)` over the live set (unconsumed multiplicand limbs with `μ = y`, unabsorbed destination limbs, committed digits, intermediate words, CF/OF bits), with `w_v = μ_v·B^{κ(v)}`; each decoded transition establishes a checked conservation relation; `lo_k` at `B^k`, `hi_k` at `B^{k+1}`; the two-fold split is a *derived* special case, never a premise |
| 4 | the high chain's terminal weight (`B^{i+1}·c^{hi}`) contradicted the reconciliation | terminal quantity is at column `N`, weight `B^N`; both chains' leftovers are summed into the single column-`N` word `c`; no carry out of column `N` since `c ≤ y < B` |
| 5 | provenance leaned on remembered fallback semantics | §2.6 table P1–P8, all `to-derive`: Go release/commit, object hash, build command/flags, pure-Go fallback commit + file hashes, the recurrence read from that source, ABI fields, live-set columns, spec/oracle hashes |
| 6 | the experiment was described as blind | **external implementation transfer of familiar mathematics**; generic path = blind generalisation with certified-template construction; ADX = the discovery test; exposure (a content search over the engine's inputs), not the existence of a public proof, is the criterion |
| 7 | no run matrix | nine-case matrix (1024/1536/2048 × generic/ADX/arm64) with closure, mask, peak memory, construction time, primitive inferences, manual interventions, reused certificates; engine unchanged throughout; every cell `pending` |
| 8 | ISA coverage asserted from memory | `ADOX` verified in the local clone (§3 below); a Tekmerion refusal is a local decoder gap, not a HOL-model gap |
| 9 | §1.3 claimed the incoming-carry reuse relaxes the bound to `c_N ≤ y + 1` | tight bound is still `c_N ≤ y`; `y + 1` was loose, not wrong (oracle `mulAddVWW` arm asserts `c ≤ y`) |
| 10 | — (found by the oracle) | the (AWW) carry bound is `c ≤ m + 1`, not `m`; witness `m = 0`, `X = B^N − 1`, `Y = 0`, `a = B − 1` gives `c = 1` |

## 2. Oracle: committed file, seed, commands, verbatim output

The model that was a scratch copy under the git-ignored `.bench/t115561/refmodel.py` is now
committed as `research/specs/go_addmulvvw_oracle.py`, seeded, with the reproduction command in
its docstring. It models all four shapes at a parametrised radix.

```
$ time python3 research/specs/go_addmulvvw_oracle.py > .bench/xcii357-oracle.out \
    2> .bench/xcii357-oracle.err; echo "rc=$?"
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
OK
real	0m0.987s
user	0m0.976s
sys	0m0.007s
rc=0
$ wc -l .bench/xcii357-oracle.out .bench/xcii357-oracle.err
38 .bench/xcii357-oracle.out
 0 .bench/xcii357-oracle.err
 38 total
```

stdout is the block above, verbatim (38 lines); stderr was empty; the `time` report went to the
shell's stderr, not to the file; exit status 0.

Seed **20261208**; default sweep 4 radices × 7 widths × 2000 cases = 56 000 trials **per
shape** (224 000 total), plus the four published vectors and five edge vectors. The
`addMulVVW` block reproduces the XCII.353 §3.3 vectors byte-for-byte, so the previously
published vectors stand.

The (C_AWW) witness (`c = 1 > m = 0`), run separately because it is the bound the draft did not
have:

```
$ python3 -c "import importlib.util; s=importlib.util.spec_from_file_location('o','research/specs/go_addmulvvw_oracle.py'); m=importlib.util.module_from_spec(s); s.loader.exec_module(m); B=1<<64; print(m.check_addmulvvww(64,4,[B-1]*4,0,[0]*4,B-1))"
([18446744073709551614, 0, 0, 0], 1)
```

`Z' = [B−2, 0, 0, 0]`, `c = 1`, `m = 0`: `c > m`, so `c ≤ m` is false and `c ≤ m + 1` is the
correct bound.

**What this does and does not establish.** The oracle validates the *model* against Python big
integers: the div/mod identities, the per-limb recurrence (R), the (T) digit bound and the carry
bounds. It does **not** validate a Go binary, does not compare against Go's fallback, and is not
a proof. A sample cannot discharge §4's obligations.

## 3. ISA coverage: `ADOX` in the pinned local clone

Read only; no HOL run. The local checkout is the revision measured in
`research/receipts/v3-recount-5e0fc782.md`.

```
$ git -C .bench/s2n-bignum --no-pager rev-parse HEAD
5e0fc782ae6d587c2ae40faf2c2c4d0b637e6240

$ grep -n "ADOX\|adox" .bench/s2n-bignum/x86/proofs/decode.ml
396:        | (F, RepZ, SG0) -> SOME (ADOX reg rm,l)

$ grep -n "ADOX\|adox" .bench/s2n-bignum/x86/proofs/x86.ml
839:let x86_ADOX = new_definition
840: `x86_ADOX dest src s =
2841:    | ADOX dest src ->
2845:           64 -> x86_ADOX (OPERAND64 dest s) (OPERAND64 src s)
2846:         | 32 -> x86_ADOX (OPERAND32 dest s) (OPERAND32 src s)) s)) s
4440:let x86_ADOX_ALT = prove
4741:   [x86_ADC_ALT; x86_ADCX_ALT; x86_ADOX_ALT; x86_ADD_ALT;
4771:    INST_TYPE[`:32`,`:N`] x86_ADOX;

$ sed -n '839,843p' .bench/s2n-bignum/x86/proofs/x86.ml
let x86_ADOX = new_definition
 `x86_ADOX dest src s =
        let x = read dest s and y = read src s and c = bitval(read OF s) in
        let z = word_add (word_add x y) (word c) in
        (dest := (z:N word) ,,
         OF := ~(val x + val y + c = val z)) s`;;

$ sed -n '395,396p' .bench/s2n-bignum/x86/proofs/decode.ml
        | (T, Rep0, SG0) -> SOME (ADCX reg rm,l)
        | (F, RepZ, SG0) -> SOME (ADOX reg rm,l)
```

`MULX` is likewise defined and enumerated: `x86_MULX4` at `x86/proofs/x86.ml:1225`, execution at
`:3127`, clause entry at `:4749`.

**Consequence:** `ADOX` is present in the upstream HOL x86 model. If Tekmerion refuses an ADX
construct, the gap is in Tekmerion's own decoder/semantics table, not in the HOL model, and the
refusal must be recorded as a local defect.

## 4. Exposure record (the independence search)

Run at XCII.357 over the engine's sources, excluding the specification set itself (which
necessarily contains the names it is about):

```
$ grep -rln "addMulVVW\|addMulVVWW\|math/big\|bigmod" research/ tools/ src/ 2>/dev/null \
    | grep -v "research/specs/go-addmulvvw.md\|research/specs/go_addmulvvw_oracle.py\|research/specs/go_addmulvvw_difftest.md\|research/receipts/xcii357"
research/receipts/xcii354-structural-baseline.md

$ grep -n "addMulVVW\|addMulVVWW\|math/big\|bigmod" research/receipts/xcii354-structural-baseline.md
4:- **Branch:** `staging` at `b3adf95` (`XCII.353: specification of the Go addMulVVW family for the blind run`).
```

The single match is a quotation of a commit subject in a receipt header. There is no Go routine,
no Go object, no Go proof, and no Go-shaped template or hint file in `research/`, `tools/` or
`src/`. This is the *exposure* evidence for §6 of the specification; it is not a claim that no
public proof exists anywhere.

## 5. Hashes (as committed at XCII.357)

```
$ sha256sum research/specs/go-addmulvvw.md research/specs/go_addmulvvw_oracle.py \
    research/specs/go_addmulvvw_difftest.md
ba44939216c51b8b3a46e9dc7e6968ef819855ebf5b766ade4807a62dbb3654e  research/specs/go-addmulvvw.md
68efe8de69b18fd8c83b6af05a03115d8533cffa522d910fd853a71e15701127  research/specs/go_addmulvvw_oracle.py
f0e0d78897cab92ac77c7415194dad131b4ed9f26705b18e1a464dfad3b34590  research/specs/go_addmulvvw_difftest.md
```

These are the values to re-check and timestamp at freeze time (spec §2.6 P8). The XCII.353
draft of the specification is preserved in git at `b3adf95`.

## 6. Still `to-derive` / pending

| item | status |
|---|---|
| Go release tag/commit, source tarball hash (P1) | `to-derive` — no toolchain, no network |
| Object + SHA-256, build command and flags (P2, P3) | `to-derive` |
| Pure-Go fallback commit and file hashes, recurrence read from source (P4, P5) | `to-derive` |
| ABI offsets/registers, symbol names, `N`, path selection, live-set columns (P6, P7) | `to-derive-from-object` |
| Differential test oracle vs Go generic fallback | **`pending-toolchain`** — not run, no result claimed |
| Spec published and timestamped before the run | **pending** — hashes recorded here, freeze not performed |
| Nine-case matrix cells | all `pending` (spec §5.1) |

## 7. What was not run

`cargo`, HOL Light, `make`, `tools/cap.sh`, any Go command, any capture, any proof, any
differential test, any network access. No Go source or object exists in this tree and none was
fetched. The only process executed was `python3 research/specs/go_addmulvvw_oracle.py` (≈1 s)
and read-only `git`/`grep`/`sed`/`sha256sum`/`free`.

---

Authored by `infinityabundance <255699974+infinityabundance@users.noreply.github.com>`.
