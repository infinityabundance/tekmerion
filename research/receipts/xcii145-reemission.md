# XCII.145 — Re-emission against the current emitter (T11.16.4 refresh)

T11.16.4 binds `currently_reproducible` to the emitter **as built right now**. After the
emitter changes landed in XCII.130–XCII.140, the digest recorded in
`research/axis-a/current-emission.csv` (from revision `a01996c9…`) no longer matched the
built binary, so the generator (correctly) reported `currently_reproducible = unknown` for
all 253 accepted answers. This receipt re-establishes the evidence with the current tree.

**Result: no accepted answer changed bytes.** All 253 re-emit to their audited SHA-256
(249 via the standard CLI path, 4 via the live `inlined_answer` path). The evidence table
now reads `currently_reproducible = yes=253`, and the typed `evidence_key` becomes
available for all 253 rows (previously unavailable for all, because the `certificate`
component depends on `currently_reproducible`).

Branch: `staging`, base commit `73cf2b8155c23f5198460ad5652b8a22d095857f`.
Working tree was clean before the work; this receipt's files are the only changes.

## 1. Resources and the capped rebuild

`free -g` recorded before any run (AGENTS.md §7a):

```
               total        used        free      shared  buff/cache   available
Mem:             125          40          69           0          16          84
Swap:            125          29          95
```

Cap = `min(12G, available/3)` = `min(12G, 28G)` = **12G**.

Rebuild (one build at a time, capped):

```
tools/cap.sh --timeout 2400 12G -- cargo build --offline --bin emit --bin emit_x86
    Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.74s
cap.sh: group=2428497 rc=0 sampled_group_peak_rss_kb=1826700 max_process_vmhwm_kb=1863884
```

Toolchain: `rustc 1.98.0 (88d9e12ae 2026-08-18)`, `cargo 1.98.0 (797e8a9bc 2026-08-05)`.

Fresh emitter digests (the binaries this ticket binds the evidence to):

| arch | binary | `emitter_sha256` (file) | bytes | `emitter_bytes_sha256` (`.text` via `objcopy -O binary --only-section=.text`) |
|---|---|---|---|---|
| arm | `target/debug/emit` | `83c5fde504bde209b3efac648f9b39c394817c4c2ffdc984029d18e0cacf0e8b` | 79,621,544 | `a12d2ae273bf5c10d2c5475299ed2189f94954490aa73d522fa9ba94606b9037` |
| x86 | `target/debug/emit_x86` | `f680284ca63e22abd4ee4363d6f04d80829516b154a9344d8d981fc2f45c34bc` | 79,111,888 | `8b6632cefc04b39ba0e6d57683add2d41bb022567cdda120fc419728e5dddab7` |

Superseded (XCII.104, revision `a01996c9…`): arm `b4fc6989946086af028f473876e8c4acdb86fcb3ca613f3ef1aeeb7072baa653` /
`fc3dde585fa27d6355ed6fc1ee5b38adb31be6fbde5c279cece83faae74ea03a`; x86
`9c23ce3716f11ce6d23ba1423aad6eb20776b78feddb24b5399be5db8fe28116` /
`3fc6b1d04191b4e17adb08e6db3dd8363b90795b51d864996878f1d4eb4af4cb`.

## 2. Non-regression harness — standard path (249 rows)

The harness is `.bench/xcii39/nonregress.py` (unchanged; reads `coverage.csv` read-only,
writes answers under the git-ignored `.bench/xcii39/nonregress/`). Command and actual
output:

```
tools/cap.sh --timeout 1800 12G -- python3 .bench/xcii39/nonregress.py

accepted_rows=253
audit_entries_matching_rows=253
missing_from_audit=0 []
emitted_and_compared=253
MATCH=249
MISMATCH=4
  arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT
    want=6a111aeca4bd365d87da6e24ae904732f0ae1cb87f762ad0e64b77a3372f93f6
    got =990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1
  arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT
    want=3523564a9b84717cbf943dbe17e6ef58e46c8bfccf4dd10015f6d62a96339ff0
    got =e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b
  arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT
    want=c726f93a51aa49f073557b56a81dedf351c2918eaccf94d61a84a40feb4b9eb8
    got =b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae
  arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT
    want=04025ca8e3600a7a7deb42efa388b391af687cf2b42171a5ca8bf8980ed92926
    got =0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430
EMIT_FAILED=0
cap.sh: group=2438545 rc=1 sampled_group_peak_rss_kb=219016 max_process_vmhwm_kb=188324

real    3m51.932s
```

Runtime: **3m51.9s** (first identical run: 3m52.150s). Peak RSS ≈ 219 MB.

The 4 `MISMATCH` rows are **not** byte changes. They are precisely the four accepted
answers whose audited artefact is `inlined_answer`; the `--mode answer` CLI deliberately
substitutes the solver-free variant for these algebraic routes (see
`tests/xcii30_identity.rs`, lines 181–184). They are re-checked on their correct path in §3.

## 3. The four `inlined_answer` rows — live path (re-checked separately)

Command (ARM emitter; the live test links the current `tekmerion::tools::emit` and hashes
`inlined_answer`, not the CLI):

```
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii102/p25519-4.txt \
TEKMERION_XCII30_DUMP=.bench/xcii102/live-p25519 \
  cargo test --offline --test xcii30_identity \
  live_answers_match_the_audit_identities -- --nocapture

running 1 test
ROUTE class=D1 correction=add-constant-top-bit selector=per-limb-csel operands=equal limbs=4
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.97s
cap.sh: group=2438429 rc=0 sampled_group_peak_rss_kb=219684 max_process_vmhwm_kb=192424

real    1.009s
```

Regenerated dump digests — **all four equal the audit's `answer_sha256`**:

| task | emitted (`inlined_answer`) == `audit_sha256` |
|---|---|
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | `6a111aeca4bd365d87da6e24ae904732f0ae1cb87f762ad0e64b77a3372f93f6` |
| `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | `3523564a9b84717cbf943dbe17e6ef58e46c8bfccf4dd10015f6d62a96339ff0` |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | `c726f93a51aa49f073557b56a81dedf351c2918eaccf94d61a84a40feb4b9eb8` |
| `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | `04025ca8e3600a7a7deb42efa388b391af687cf2b42171a5ca8bf8980ed92926` |

The live test binary (`target/debug/deps/xcii30_identity-ab9dd5119be12dc5`, built
2026-12-05 10:09:29) postdates the last source edit (`src/tools/emit.rs`, 10:08:18), and
cargo reported it fresh, so it runs the current tree.

## 4. Byte changes

**None.** For all 253 accepted tasks the emitted hash equals the audit `answer_sha256`.
No accepted answer changed identity, so the escalation path in the brief (record both
digests, hold the row at `unknown`, require an identity event and a fresh genuine replay)
was **not** triggered, and the audit was not updated.

The only digests that differ between the harness's `--mode answer` output and the audit
are the four p25519 rows in §2 — a *path* difference (`standard` solver-free variant vs
`inlined_answer`), not an identity change; the correct path (§3) reproduces the audit
exactly.

## 5. Refreshed `research/axis-a/current-emission.csv`

Schema unchanged (`task,emission_path,emitted_sha256,audit_sha256,matches,command,
compiler_revision,emitter_sha256,emitter_bytes_sha256`). Rewritten from the bytes actually
on disk after the rebuild:

- **253 data rows**: 249 `standard`, 4 `inlined_answer` (kept distinct).
- `compiler_revision` = `73cf2b8155c23f5198460ad5652b8a22d095857f` (current HEAD) on every row.
- `emitter_sha256` / `emitter_bytes_sha256` per arch from §1 (119 ARM rows, 134 x86 rows).
- `matches = yes` on all 253 rows; `emitted_sha256 == audit_sha256` on all 253.
- `command` records, per row, the exact invocation: the `emit`/`emit_x86` `--mode answer`
  command for `standard`, the XCII.30 live command for `inlined_answer`.

## 6. Resulting evidence counts

`python3 tools/evidence_dimensions.py` (current binaries on disk):

```
wrote research/axis-a/evidence-dimensions.csv
wrote research/axis-a/evidence-keys.csv
rows 253
current_emission_rows 253
historically_accepted: yes=253 no=0 unknown=0
valid_proof: yes=253 no=0 unknown=0
currently_reproducible: yes=253 no=0 unknown=0
dependency_closed: yes=253 no=0 unknown=0
artifact_bound: yes=253 no=0 unknown=0
independently_constructed: yes=0 no=44 unknown=209
statement_bound: yes=253 no=0 unknown=0
revoked: yes=0 no=253 unknown=0
currently_admissible: yes=253 no=0 unknown=0
evidence_key: available=253 unavailable=0
evidence_key_admitted 253 refused 0
```

Requested columns: **`currently_reproducible = yes=253`** (was `unknown=253`),
**`statement_bound = yes=253`**, **`currently_admissible = yes=253`**, and the
**`evidence_key` is now available for all 253 rows** (was `available=0, unavailable=253`;
the previously-missing `certificate` component is populated once
`currently_reproducible = yes`). `independently_constructed` is unchanged
(`yes=0, no=44, unknown=209`) — no withholding protocol record exists.

Dedicated controls on the committed tables:

```
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
rows 253
currently_reproducible_yes 253
currently_reproducible_not_yes 0
exit=0

$ python3 tools/evidence_dimensions.py --check-admission research/axis-a/evidence-keys.csv
observations 253
admitted 253
refused 0
exit=0
```

## 7. Non-regression checks

- **Ledger untouched** at **253** `official_accepted` rows (`coverage.csv` not modified).
- **Six anchors byte-identical** (`emitted_sha256 == audit_sha256`, `matches=yes`):
  - `arm.bignum_add.BIGNUM_ADD_CORRECT` — `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5`
  - `arm.bignum_sub.BIGNUM_SUB_CORRECT` — `74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9`
  - `x86.bignum_add.BIGNUM_ADD_CORRECT` — `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479`
  - `x86.bignum_sub.BIGNUM_SUB_CORRECT` — `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355`
  - `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` — `9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc`
  - `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` — `035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc`
- **`cargo test --offline` green**: 104 `test result: ok` blocks, **1246 passed, 0 failed**,
  `rc=0` (`real 7.763s`).
- **Clippy**: `cargo clippy --offline --all-targets -- -D warnings` → `rc=0` (clean).

## 8. Reproduction caveat: `cargo test` re-uplifts a different-profile emitter

Cargo lifts the built `emit`/`emit_x86` artifact to `target/debug/…`. The bound digests in
§1 are the **dev-profile** artifacts produced by `cargo build --offline --bin emit --bin
emit_x86` (the binaries the emission in §2 actually used). Running `cargo test` re-lifts
the **opt-level=1 test-profile** artifacts to the same path (verified deterministically):

```
# after `cargo build --bin emit --bin emit_x86`:
target/debug/emit        83c5fde504bde209b3efac648f9b39c394817c4c2ffdc984029d18e0cacf0e8b  79,621,544 B
# after `cargo test --offline --no-run`:
target/debug/emit        1b59b1bda23ab60ece9290953a3a9b6b9b198550bb57d277259d3f2bc77db424 103,216,992 B
```

Both are built from the same current source; only the profile differs. The fail-closed
check hashes whatever sits at the path, so **run
`cargo build --offline --bin emit --bin emit_x86` before `tools/evidence_dimensions.py`**
to test against the bound artifact. This is pre-existing schema behaviour (the CSV binds a
single binary path); it is recorded here so a reviewer who last ran `cargo test` does not
mistake the resulting `unknown` for a regression. After restoring the dev build, the check
returns `currently_reproducible_yes 253` (verified).

## 9. What remains

- `independently_constructed` is still `yes=0, no=44, unknown=209`: the 44 disclosed
  `transplanted:*` rows are `no` by definition, and the 209 generated rows have no verified
  target-proof **withholding** record (`research/protocols/withholding.json`). Unchanged by
  this ticket and out of scope.
- The revision binding is tied to commit `73cf2b8` and the §1 digests. Any future change to
  the emitter will make `currently_reproducible` read `unknown` again until this refresh is
  re-run — which is the intended T11.16.4 behaviour, not a defect.
- No audit row was changed and no identity event was required, because no accepted answer
  changed bytes.
