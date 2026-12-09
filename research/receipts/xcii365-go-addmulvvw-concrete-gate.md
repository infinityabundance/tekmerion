# XCII.365 — Go `addMulVVW1024` frozen-spec concrete-instance gate and external anchor (T11.63.4)

- **Items:** T11.63.4.1 (concrete-instance gate for frozen specifications), T11.63.4.2
  (external anchor attempt).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`. HEAD before this task: `86ccabbe613c832cb3a8a90506e3129c8d13026a`
  (`T11.63.3: bind range certificates to subjects and derive the ADX bound on its own path`).
  No branch created. **No commit or push was made** (task instruction; see §9).
- **Files written:** `tools/go_addmulvvw_concrete_gate.ml` (new),
  `tools/run_go_addmulvvw_concrete_gate.sh` (new, capped runner),
  `tools/go_addmulvvw_freeze_gate.py` (new, freeze hook), this receipt, and
  `research/receipts/xcii365-go-addmulvvw-concrete-gate.log` (exact output).
  `research/specs/go-addmulvvw-statement-r2.txt.ots` (new, untracked OpenTimestamps
  proof). `TODO.md` (T11.63.4.1/.2 marked done). No change under `src/`, `BIGNUM_OPS`,
  any ledger, or any sealed artifact.
- **Constraints honoured:** no sealed target, no proof build, no `cargo`, no Go command,
  no capture, no differential test. One capped HOL run of a pure-arithmetic gate
  (`NUM_REDUCE_CONV`), ~75 MB peak RSS. Network was used only for the anchor attempt in
  §6, as that item requires.

## 0. Resource state (verbatim from the recorded run)

```
=== free -g (before) ===
               total        used        free      shared  buff/cache   available
Mem:             125          63          39           1          16          61
```

Available **61 GB**, above the AGENTS §7a gate of 3 × 12 GB = 36 GB, so the capped run
was allowed. The gate is a single process under `tools/cap.sh 12G`; its reported line is

```
cap.sh: group=1674769 rc=0 sampled_group_peak_rss_kb=74996 max_process_vmhwm_kb=74996
```

i.e. 74 996 kB ≈ 73 MB peak for one process. No second process ran concurrently; the
compile and link steps are separate capped invocations in the runner.

## 1. The defect the gate must catch

The superseded statement `research/specs/go-addmulvvw-statement.txt`
(sha256 `9bb06238e5693ef1ea60036a76b95cf67fab46bf9df914277f1072403444121e`) writes

```
bignum_from_memory (z,8 * 16)   bignum_from_memory (x,8 * 16)
```

In the s2n-bignum library `bignum_from_memory (a,k) s` takes the **limb** count `k`
(`common/bignum.ml`: `nsum {i | i < k} (2 EXP (64*i) * val(read ...))`). `8 * 16` is
therefore **128 limbs**, while the routine only reads/writes 16 limbs. The carry factor in
the same postcondition is `2 EXP (64 * 16)` = `2^1024`, the weight of 16 limbs. The
statement thus reads 128 limbs but scales the carry at 16 limbs — dimensionally
inconsistent, and in fact false.

The corrected revision `research/specs/go-addmulvvw-statement-r2.txt`
(sha256 `bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f`) writes
`bignum_from_memory (z,16)` and `(x,16)` with the same `2 EXP (64 * 16)` factor.

A static dimension checker (`tools/go_addmulvvw_dims_check.py`, XCII.364) already refuses
the old text. T11.63.4.1 asks for a **concrete-instance** gate: instantiate the
postcondition with vectors and evaluate it in HOL, so the refusal is backed by an
evaluated `false`, not only by a count-expression comparison.

## 2. What the gate evaluates

For a concrete memory, the postcondition's arithmetic reduces to

```
(sum_{i<K} 2^(64*i) * z'_i) + 2^W * c  =  (sum_{i<K} 2^(64*i) * z_i)
                                       + (sum_{i<K} 2^(64*i) * x_i) * y
```

with `K` the statement's own `bignum_from_memory` limb count and `W` the exponent in the
statement's own factor. The gate reads `K` and `W` **from the statement text** (it
evaluates `8 * 16` and `16` with `NUM_REDUCE_CONV` themselves, not by assuming a value),
expands the sums to that `K`, and reduces each side and the equality with
`NUM_REDUCE_CONV`. It also instantiates the per-limb recurrence conjuncts

```
cc 0 = 0
cc window = c
z'_i + 2^64 * cc_{i+1} = z_i + x_i*y + cc_i
cc_{i+1} < 2^64
```

for `i < window`, using `z'` and `cc` derived by the true 16-limb recurrence
`z'_i = (z_i + x_i*y + cc_i) mod 2^64`, `cc_{i+1} = ... div 2^64`. The recurrence holds
for both revisions (both use `i < 16`); the **total** is where the limb-count error
shows. `W` is `1024` in both files, so the factor is `2^1024` in both.

The parsing is exact for these files: the limb-count expressions contain no parentheses,
so `capture_to_rparen` stops at the closing `)` of the call. The statement's own
`i < 16` is read as the window.

## 3. Vectors

A vector fixes the 16 written destination limbs `z`, the 16 in-window source limbs `x`,
any source limb **beyond** the window, and `y`. `x_16` denotes limb index 16 (the 17th
limb, i.e. `2^(64*16) = 2^1024`); the routine never touches it.

| id | vector | why |
|---|---|---|
| `V0_falsifier` | `z = 0`, `x_0..15 = 0`, **`x_16 = 1`**, `y = 1` | the falsifier required by T11.63.4.1 |
| `V1_zero` | all zero, `y = 0` | base case |
| `V2_single` | `z_0 = 3`, `x_0 = 2`, `y = 5` | ordinary small product |
| `V3_max` | `z_i = x_i = 2^64-1` for `i<16`, `y = 2^64-1` | maximal in-window limbs, carry out |
| `V4_carry` | `z_i = 1`, `x_i = 2^64-1` for `i<16`, `y = 2^64-1` | carry chain through all limbs |

`V0` is admissible under both statements' premises: the premise quantifies
`(!i. i < 16 ==> xi i < 2 EXP 64)`, so limb 16 is unconstrained. The old statement's
`bignum_from_memory (x,8*16)` then reads that limb; the corrected `bignum_from_memory
(x,16)` does not.

## 4. Results

The decisive vector, exactly as printed (the two `rhs` values are 309-digit decimals;
`V0`'s old `rhs` is the printed numeral and equals `2^1024`, checked separately with
Python `2**1024`):

```
# superseded statement, K = 128
VEC V0_falsifier total=false recurrence=true lhs=0 rhs=179769313486231590772930519078902473361797697894230657273430081157732675805500963132708477322407536021120113879871393357658789768814416622492847430639474124377767893424865485276302219601246094119453082952085005768838150682342462881473913110540827237163350510684586298239947245938479716304835356329624224137216  [z=0, x_0..15=0, x_16=1, y=1]
VERDICT .../go-addmulvvw-statement.txt = REJECT

# corrected statement, K = 16
VEC V0_falsifier total=true recurrence=true lhs=0 rhs=0  [z=0, x_0..15=0, x_16=1, y=1]
VERDICT .../go-addmulvvw-statement-r2.txt = ACCEPT
```

Summary of every vector (the exact lines, with the full `lhs=`/`rhs=` numerals, are in
§5's log):

| statement | K | V0 | V1 | V2 | V3 | V4 | verdict |
|---|---:|---|---|---|---|---|---|
| `go-addmulvvw-statement.txt` | 128 | **total=false**, recurrence=true | true | true | true | true | **REJECT** |
| `go-addmulvvw-statement-r2.txt` | 16 | true, recurrence=true | true | true | true | true | **ACCEPT** |

Why only `V0` separates the two: `V1`–`V4` put mass only in limbs 0..15, so the extra
112 zero limbs that the old `K = 128` reads contribute nothing; the total agrees. `V0`
puts `1` at limb 16, which the old `K = 128` read includes as `2^1024` but the routine
never writes. The old left side is `0 + 2^1024 * 0 = 0`; the right side is
`0 + 2^1024 * 1 = 2^1024`; the postcondition asserts `0 = 2^1024`, evaluated `false`.

## 5. Exact command and output

```
$ tools/run_go_addmulvvw_concrete_gate.sh
=== free -g (before) ===
               total        used        free      shared  buff/cache   available
Mem:             125          63          39           1          16          61
=== sha256 of the statement(s) under test ===
9bb06238e5693ef1ea60036a76b95cf67fab46bf9df914277f1072403444121e  /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement.txt
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r2.txt
=== compile ===
=== link ===
=== run: tools/cap.sh --timeout 600 12G -- replay.exe --selftest .../go-addmulvvw-statement.txt .../go-addmulvvw-statement-r2.txt ===
=== gate output (GATE/VEC/VERDICT/=== lines) ===
GATE statement=.../go-addmulvvw-statement.txt K=128 window=16 factor=2 EXP (64 * 16)
VEC V0_falsifier total=false recurrence=true lhs=0 rhs=<2^1024>  [z=0, x_0..15=0, x_16=1, y=1]
VEC V1_zero total=true recurrence=true lhs=0 rhs=0  [z=0, x=0, y=0]
VEC V2_single total=true recurrence=true lhs=13 rhs=13  [z_0=3, x_0=2, y=5]
VEC V3_max total=true recurrence=true lhs=<n> rhs=<n>  [z_i=x_i=2^64-1 for i<16, y=2^64-1]
VEC V4_carry total=true recurrence=true lhs=<n> rhs=<n>  [z_i=1, x_i=2^64-1 for i<16, y=2^64-1]
VERDICT .../go-addmulvvw-statement.txt = REJECT
=== go_addmulvvw concrete-instance gate (T11.63.4.1) ===
GATE statement=.../go-addmulvvw-statement-r2.txt K=16 window=16 factor=2 EXP (64 * 16)
VEC V0_falsifier total=true recurrence=true lhs=0 rhs=0  [z=0, x_0..15=0, x_16=1, y=1]
VEC V1_zero total=true recurrence=true lhs=0 rhs=0  [z=0, x=0, y=0]
VEC V2_single total=true recurrence=true lhs=13 rhs=13  [z_0=3, x_0=2, y=5]
VEC V3_max total=true recurrence=true lhs=<n> rhs=<n>  [z_i=x_i=2^64-1 for i<16, y=2^64-1]
VEC V4_carry total=true recurrence=true lhs=<n> rhs=<n>  [z_i=1, x_i=2^64-1 for i<16, y=2^64-1]
VERDICT .../go-addmulvvw-statement-r2.txt = ACCEPT
=== SELFTEST old=REJECT new=ACCEPT old_falsifier=FALSE ===
=== CONCRETE_GATE_OK ===
=== cap.sh resource line (run step) ===
cap.sh: group=1674769 rc=0 sampled_group_peak_rss_kb=74996 max_process_vmhwm_kb=74996
=== replay exit rc=0 ===
```

This block is an abridgement: `...` and `<n>` replace absolute paths and the exact
`lhs`/`rhs` numerals so the decisive values stay readable. The **unabridged** output,
with every path and every numeral, is stored verbatim at
`research/receipts/xcii365-go-addmulvvw-concrete-gate.log`
(sha256 `1fc23d06f20eecd742407a31ace4fad99121e5ef9a87a053733d5a39109bd57d`).
The runner's exit status was `0`. The gate's own exit status is `0` iff
`OLD` is rejected on `V0`, `NEW` is accepted on all vectors, and `V0`'s old total is
`false`; the run printed `=== CONCRETE_GATE_OK ===`.

Freeze-check mode (used by §6) was run on each file separately:

```
$ tools/run_go_addmulvvw_concrete_gate.sh --freeze-check .../go-addmulvvw-statement-r2.txt
VERDICT .../go-addmulvvw-statement-r2.txt = ACCEPT
=== FREEZE-CHECK .../go-addmulvvw-statement-r2.txt = PASS ===        # exit 0

$ tools/run_go_addmulvvw_concrete_gate.sh --freeze-check .../go-addmulvvw-statement.txt
VERDICT .../go-addmulvvw-statement.txt = REJECT
=== FREEZE-CHECK .../go-addmulvvw-statement.txt = FAIL ===           # exit 1
```

## 6. Wiring the gate into the freeze procedure

The rule, enforced by `tools/go_addmulvvw_freeze_gate.py`:

> A specification statement may be marked **frozen** — a `frozen_utc` may be written for
> it, or it may be used as the statement of a run — **only if**
> `tools/go_addmulvvw_freeze_gate.py --statement <FILE>` exits `0`,
> i.e. only if the concrete-instance gate accepts every vector.

The hook invokes `tools/run_go_addmulvvw_concrete_gate.sh --freeze-check <FILE>`, which
compiles and runs `tools/go_addmulvvw_concrete_gate.ml` under `tools/cap.sh 12G`. Its
recorded behaviour:

```
$ tools/go_addmulvvw_freeze_gate.py --statement research/specs/go-addmulvvw-statement-r2.txt
$ .../tools/run_go_addmulvvw_concrete_gate.sh --freeze-check .../go-addmulvvw-statement-r2.txt
...
=== FREEZE-CHECK .../go-addmulvvw-statement-r2.txt = PASS ===
FROZEN .../go-addmulvvw-statement-r2.txt: concrete-instance gate PASS        # exit 0

$ tools/go_addmulvvw_freeze_gate.py --statement research/specs/go-addmulvvw-statement.txt
...
=== FREEZE-CHECK .../go-addmulvvw-statement.txt = FAIL ===
REFUSED .../go-addmulvvw-statement.txt: concrete-instance gate FAIL (rc=1); not frozen   # exit 1
```

Consequently the superseded `go-addmulvvw-statement.txt` can never be (re)frozen, and
`go-addmulvvw-statement-r2.txt` is the only revision that can be. Wiring this into CI is
**not** required by T11.63.4.2; the hook is the reproducible freeze step and this receipt
is the rule of record. The existing `research/specs/go-addmulvvw-freeze.json` was not
edited: `statement_rev2.frozen_utc` already exists, and re-writing a frozen record here
would be a state change outside the task. A future freeze that sets a new `frozen_utc`
must call the hook first.

## 7. External anchor (T11.63.4.2)

The sandbox **did** have network and a client after installation, so this is an actual
attempt, not a blocked record.

**OpenTimestamps — succeeded.**

```
$ python3 -m venv .bench/anchor-attempt/venv
$ .bench/anchor-attempt/venv/bin/pip install opentimestamps-client
Successfully installed GitPython-3.2.1 PySocks-1.7.1 gitdb-4.0.12 opentimestamps-0.5.0
  opentimestamps-client-0.8.0 platformdirs-4.14.9 pycryptodomex-3.24.2
  python-bitcoinlib-0.12.2 smmap-5.0.3
$ .bench/anchor-attempt/venv/bin/ots --version
v0.8.0
$ .bench/anchor-attempt/venv/bin/ots stamp research/specs/go-addmulvvw-statement-r2.txt
Submitting to remote calendar https://a.pool.opentimestamps.org
Submitting to remote calendar https://b.pool.opentimestamps.org
Submitting to remote calendar https://a.pool.eternitywall.com
Submitting to remote calendar https://ots.btc.catallaxy.com
# exit 0; wrote research/specs/go-addmulvvw-statement-r2.txt.ots (875 bytes)
```

`ots info` reports `File sha256 hash: bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f`
(the statement's own sha256) and three `PendingAttestation` calendar proofs. The stamp is
**pending Bitcoin confirmation**: `ots upgrade`/`ots verify` cannot complete until a
block includes it, so this is an existence anchor at stamp time, not a finished Bitcoin
attestation.

Hashes:

```
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
557c5964697031a5b79ddcceab7d978c891e2028fdd53452060d520bab1db862  research/specs/go-addmulvvw-statement-r2.txt.ots
```

**Software Heritage — blocked (HTTP 403).** Attempted the documented API on the
repository's public origin (`https://github.com/infinityabundance/tekmerion.git`):

```
GET  /api/1/origin/https://github.com/infinityabundance/tekmerion.git/get/  -> HTTP 403
POST /api/1/origin/save/git/url/https://github.com/infinityabundance/tekmerion.git/ -> HTTP 403
```

Both returned SWH's Varnish page `403 Forbidden access, please respect
https://www.softwareheritage.org/legal/users-ethical-charter/`. No SWH identifier was
obtained.

**Zenodo — blocked (authentication required).** `GET https://zenodo.org/api/` returns
`HTTP 404` (API root moved), and `POST https://zenodo.org/api/deposit/depositions` with
no token returns `{"status": 403, "message": "Permission denied."}`. A deposition needs
an account token, which this run does not have. No Zenodo record was created.

**Commit status of the `.ots`.** T11.63.4.2 says "if it succeeds, commit the `.ots`
file"; the task's closing instruction and the run's global constraint say **do not
commit**. The closing instruction was followed: the `.ots` exists in the working tree
(untracked) and its hash is reported here, but it is **not committed**. It can be
committed unchanged when a commit is authorised.

## 8. What the gate does and does not establish

- **Does:** for the exact statement text under test, it reads the limb count `K` and the
  carry weight from that text, instantiates the postcondition's arithmetic and per-limb
  recurrence with five concrete vectors, and evaluates them with `NUM_REDUCE_CONV`
  (exact arbitrary-precision arithmetic; 128-term sums). It proves, by evaluation, that
  the superseded statement has a **false** instance (`0 = 2^1024`), so that statement is
  not merely dimensionally suspicious but unsatisfiable. It shows the corrected revision
  has no false instance among the five and reduces to `0 = 0` on the falsifier.
- **Does not:** prove the statement. Acceptance of five vectors is a consistency check,
  not a proof, and a proof obligation is not discharged by it. The gate abstracts
  `read`/`memory`/`x86state` to the concrete limb values via the bignum defining
  equation; it does not model `PRE`/`POST`, the `cc` existential beyond the concrete
  recurrence, aliasing, the 902-byte body, or the branch predicate. Rejection on `V0` is
  sound for that instance; acceptance is evidence, not a proof.

## 9. Repository state and hashes

File hashes (as written in this task):

```
02b36085fe39b6bfe268bfdcae9289a0afcca3981267f734e9710c80a4c10bd8  tools/go_addmulvvw_concrete_gate.ml
b2be8deabc00eb3a83c665da02bf0d4529db6d12a7274d8e9db912ca3d937301  tools/run_go_addmulvvw_concrete_gate.sh
8414984c63b8dcc0c9562106485b9621c8192ba40ece861cfd1b07fcb02c6dc8  tools/go_addmulvvw_freeze_gate.py
1fc23d06f20eecd742407a31ace4fad99121e5ef9a87a053733d5a39109bd57d  research/receipts/xcii365-go-addmulvvw-concrete-gate.log
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
9bb06238e5693ef1ea60036a76b95cf67fab46bf9df914277f1072403444121e  research/specs/go-addmulvvw-statement.txt
```

**No commit or push was made.** `git --no-pager diff --stat` is reported in the run
message. The working tree additionally contains the untracked
`research/specs/go-addmulvvw-statement-r2.txt.ots` from §7.

---

Authored by the Tekmerion agent under the project rules (`AGENTS.md`).

---

## T11.64.4 follow-up — OpenTimestamps upgrade to a Bitcoin attestation (appended)

Appended 2026-12-09. The `.ots` anchor from §7 was pending Bitcoin confirmation
when this receipt was written. It has now been upgraded with the maintained
Python client.

**Client install.** `ots` was not installed (`which ots` failed). System `pip`
refused (`externally-managed-environment`, PEP 668), so the client was installed
into an isolated venv, not system-wide:

```
$ python3 -m venv .bench/ots-venv
$ .bench/ots-venv/bin/pip install opentimestamps-client
Successfully installed GitPython-3.2.1 PySocks-1.7.1 gitdb-4.0.12 opentimestamps-0.5.0 opentimestamps-client-0.8.0 platformdirs-4.14.10 pycryptodomex-3.24.2 python-bitcoinlib-0.12.2 smmap-5.0.3
$ .bench/ots-venv/bin/ots --version
v0.8.0
```

**Before upgrade.** `sha256 557c5964697031a5b79ddcceab7d978c891e2028fdd53452060d520bab1db862`,
875 bytes; four `PendingAttestation` calendar proofs, no Bitcoin attestation.

**Upgrade.**

```
$ ots upgrade research/specs/go-addmulvvw-statement-r2.txt.ots
Calendar https://alice.btc.calendar.opentimestamps.org: Timestamped by transaction e59fd776aa1616191788f4a5341e3d5e49e8e8c12c1246c39aa808d4500739f7; waiting for 6 confirmations
Calendar https://btc.calendar.catallaxy.com: Pending confirmation in Bitcoin blockchain
Got 1 attestation(s) from https://finney.calendar.eternitywall.com
Calendar https://bob.btc.calendar.opentimestamps.org: Timestamped by transaction 81cf63b135658210ee83ec28ca94470eb58484fdb89939fc5a8e2dacaf206fcb; waiting for 6 confirmations
Success! Timestamp complete
```

The upgraded timestamp carries one Bitcoin path. `ots info` prints it verbatim:

```
    verify BitcoinBlockHeaderAttestation(979360)
    # Bitcoin block merkle root 8b15a15d8bd3b95684c368532e5954b565c006b29b7e0d3c083536656090fb6b
```

**`ots verify` — could not complete locally, no Bitcoin node.** This host has no
`bitcoind`; `ots verify` exits 1 before it can check the block header:

```
$ ots verify research/specs/go-addmulvvw-statement-r2.txt.ots
Assuming target filename is 'research/specs/go-addmulvvw-statement-r2.txt'
Could not connect to Bitcoin node: Cookie file unusable ([Errno 2] No such file or directory: '/home/one/.bitcoin/.cookie') and rpcpassword not specified in the configuration file: '/home/one/.bitcoin/bitcoin.conf'
```

With Bitcoin disabled, `ots verify` prints the manual check (and exits 1):

```
$ ots --no-bitcoin verify research/specs/go-addmulvvw-statement-r2.txt.ots
Assuming target filename is 'research/specs/go-addmulvvw-statement-r2.txt'
Not checking Bitcoin attestation; Bitcoin disabled
To verify manually, check that Bitcoin block 979360 has merkleroot 8b15a15d8bd3b95684c368532e5954b565c006b29b7e0d3c083536656090fb6b
```

That manual check was performed against two independent public explorers, which
agree on the block hash and the merkle root, and report the block in the best
chain:

```
$ curl -s https://blockstream.info/api/block-height/979360
0000000000000000000179aaf335e607fbfca164ccf54f9e6f39b17d9ed3f1ce
$ curl -s https://blockstream.info/api/block/0000000000000000000179aaf335e607fbfca164ccf54f9e6f39b17d9ed3f1ce
{"id":"0000000000000000000179aaf335e607fbfca164ccf54f9e6f39b17d9ed3f1ce","height":979360,...,"merkle_root":"8b15a15d8bd3b95684c368532e5954b565c006b29b7e0d3c083536656090fb6b",...}
$ curl -s https://blockstream.info/api/block/0000000000000000000179aaf335e607fbfca164ccf54f9e6f39b17d9ed3f1ce/status
{"in_best_chain":true,"height":979360,...}
```

`mempool.space` returns the same hash and the same `merkle_root`.

**After upgrade.** `sha256 4ef6f89d55baac11fe1698b22fb256c53e07e89abb9131c84f26ec12509819f7`,
1981 bytes. It is committed with the T11.64 batch.

**Scope.** The stamp proves the statement file existed at or before block 979360
(merkle root above). It does not prove the statement, the gate, or any theorem.
`ots verify` itself did not print a success line on this host (no Bitcoin node);
the Bitcoin attestation is the one `ots info` prints and that two explorers
independently confirm.

## Repository-state correction (T11.64.10, appended)

<!-- receipt-state-lint: corrected -->
The earlier sentences in this receipt that call
`research/specs/go-addmulvvw-statement-r2.txt.ots` untracked and that say "No
commit or push was made" are historical and are superseded by this appended
record. Checked with `git log` and `git ls-files`:

- `git ls-files research/specs/go-addmulvvw-statement-r2.txt.ots` lists the file:
  it is tracked. It entered the repository in commit `8b97647` ("T11.63.4: add
  the concrete spec gate and timestamp the r2 statement").
- That same commit added the receipt's deliverables:
  `research/receipts/xcii365-go-addmulvvw-concrete-gate.log`,
  `research/receipts/xcii365-go-addmulvvw-concrete-gate.md`,
  `research/specs/go-addmulvvw-statement-r2.txt.ots`,
  `tools/go_addmulvvw_concrete_gate.ml`, `tools/go_addmulvvw_freeze_gate.py`,
  `tools/run_go_addmulvvw_concrete_gate.sh`.
- Current repository state is generated, not typed: run `tools/receipt_state.sh`
  after the commit. The historical text above is unchanged (append-only).
