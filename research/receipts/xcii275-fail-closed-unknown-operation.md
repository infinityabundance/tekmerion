# XCII.275 — fail closed on the unknown-operation placeholder

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `fc4e5ea` (working tree also carries the uncommitted
  XCII.272/274 object-driven x86 change; **not committed or pushed**).
- **Deliverable:** make the emitter refuse to write a structured tactic whose text contains
  the `unknown operation` placeholder. The sealed harness treats "emitted an answer" as
  `proved`, so an emitted non-proving tactic is a false acceptance.
- **Result in one line:** the placeholder is now a hard refusal in both emit paths;
  `x86.bignum_kmul_16_32` refuses (`rc=1`, no output) instead of writing a 349446-byte
  non-proof, the other five x86 sealed targets keep their structural refusals, and the
  three pinned anchors are byte-identical. **No proof is claimed; no target is run
  through HOL.**

## 1. Change — `src/tools/emit.rs` only

The placeholder is produced by the fallback arm of `post_text_entry`:

```rust
other => format!("{other}: unknown operation"),
```

A named constant and a fail-closed check were added just above `post_text_entry`:

```rust
const UNKNOWN_OPERATION_MARKER: &str = "unknown operation";

fn ensure_no_unknown_operation(tactic: &str) -> Result<()> {
    let marker = UNKNOWN_OPERATION_MARKER;
    if tactic.contains(marker) {
        return Err(EmitError::Other(format!(
            "REFUSED: the emitted tactic contains an unknown-operation placeholder ({marker})"
        )));
    }
    Ok(())
}
```

`ensure_no_unknown_operation(&info.tactic)?` is called in **both** `emit_arm` and
`emit_x86`, on the structured tactic (`info.tactic`, not the inlined answer), immediately
after construction and **before any output is serialised**: in `emit_arm` it precedes the
`cert-producer` early return as well as `write_outputs`; in `emit_x86` it precedes
`write_outputs`.

Two unit tests were added to `mod backend_tests`:

- `a_tactic_with_the_unknown_operation_placeholder_is_refused` — a tactic ending
  `kmul: unknown operation` is refused, and the message starts with `REFUSED:` and names
  the marker.
- `a_legitimate_tactic_is_accepted` — the pinned add tail (which has no placeholder) is
  accepted.

**False-positive check.** `grep -rn "unknown operation"` over tracked sources, fixtures,
answers and receipts finds the phrase only in HOL Limit's unrelated
`Rqe/poly_ext.ml` (`failwith "POLYNATE_CONV: unknown operation"`) and in these receipts
(documentation). The three pinned anchor outputs below each contain **zero** occurrences
(`grep -c` → `0 0 0`), so the guard does not reject a legitimate answer.

Final source diff (it includes the uncommitted XCII.274 change plus this guard):

```
$ git diff --stat -- src/tools/emit.rs
 src/tools/emit.rs | 167 +++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
 1 file changed, 146 insertions(+), 21 deletions(-)
```

The XCII.274 portion is the original 96/21; this task adds the constant, helper, two call
sites and two unit tests. No unrelated reflow.

## 2. Re-run of the six x86 sealed probes (verbatim)

Command template (no `--task`; object/query/theorem from `research/sealed/`, `--op` from
the manifest), each run alone under `tools/cap.sh 12G`:

```
tools/cap.sh 12G -- target/debug/emit_x86 --object <object> \
  --query research/sealed/queries/<task>.txt \
  --theorem <THEOREM> --op <op> --mode answer --out /tmp/xcii275_probe_x86_<op>.tactic
```

| target | object | rc | wrote | last line |
|---|---|---:|---|---|
| `x86.bignum_cdiv` | `x86/generic/bignum_cdiv.o` | 1 | no | `unrecognised postcondition equality shape` |
| `x86.bignum_cmnegadd` | `x86/generic/bignum_cmnegadd.o` | 1 | no | `unrecognised postcondition equality shape` |
| `x86.bignum_cmod` | `x86/generic/bignum_cmod.o` | 1 | no | `cannot find nonoverlapping shape in query` |
| `x86.bignum_kmul_16_32` | `x86/fastmul/bignum_kmul_16_32.o` | 1 | no | `REFUSED: the emitted tactic contains an unknown-operation placeholder (unknown operation)` |
| `x86.bignum_modexp` | `x86/generic/bignum_modexp.o` | 1 | no | `cannot find nonoverlapping shape in query` |
| `x86.bignum_montredc` | `x86/generic/bignum_montredc.o` | 1 | no | `REFUSED by structure: "BIGNUM_MONTREDC_CORRECT" returns at offset 0x17c but the postcondition names pc + 0x16e (stated exit 0x16e is not the epilogue entry: 0x16e is "add", not a pop)` |

Notes, stated plainly:

- **`kmul_16_32` now refuses.** XCII.274 recorded it as `rc=0`, writing 349446 B whose
  tactic tail was `kmul: unknown operation`. The same invocation now exits `1`, writes no
  file (the probe checks `out=absent`), and the last line is the guard's `REFUSED:` message.
  The XCII.274 row is superseded by this one.
- The other five refusals are unchanged from XCII.274: four spec-shape classes
  (`cdiv`/`cmnegadd`: unrecognised postcondition equality shape; `cmod`/`modexp`: cannot
  find nonoverlapping shape) and `montredc`'s declared-exit/`ret` offset mismatch.

## 3. Anchors unchanged (verbatim)

Each command ran alone under `tools/cap.sh 12G`; `TEKMERION_STRICT_ZT=1` is the recorded
condition for the madd anchor.

| anchor | command | bytes | sha256 |
|---|---|---:|---|
| ARM madd | `TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer` | 470313 | `9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0` |
| ARM add | `target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer` | 376129 | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` |
| x86 add (object-driven) | `target/debug/emit_x86 --object .bench/s2n-bignum/x86/generic/bignum_add.o --query .bench/xcii96/wd/x86.bignum_add.BIGNUM_ADD_CORRECT/query.txt --theorem BIGNUM_ADD_CORRECT --op add --mode answer` | 372319 | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` |

All three match the pinned identities exactly (`9b72b5a0…` 470313 B, `fec6d538…`
376129 B, `04a6a56e…` 372319 B).

## 4. Tests, full suite, clippy (actual)

Environment before the runs: `free -g` reported `available 81`; it was still `available
75` after the full suite. Every command ran under `tools/cap.sh 12G`, one process at a
time.

```
tools/cap.sh 12G -- cargo test --offline \
    --test xcii274_object_driven_x86 --test xcii272_object_driven \
    --test tools_emit --test xcii245_zero_trip
# 1 + 2 + 15 + 5 passed, 0 failed (cap rc=0)

cap.sh: group=2381619 rc=0 sampled_group_peak_rss_kb=6620832 max_process_vmhwm_kb=2975552
```

```
tools/cap.sh 12G -- cargo test --offline
# 1670 passed, 0 failed, 9 ignored (181 test-result lines; cap rc=0)
# both new tests ran:
#   tools::emit::backend_tests::a_legitimate_tactic_is_accepted ... ok
#   tools::emit::backend_tests::a_tactic_with_the_unknown_operation_placeholder_is_refused ... ok

cap.sh: group=2385145 rc=0 sampled_group_peak_rss_kb=10483088 max_process_vmhwm_kb=1304076
```

```
tools/cap.sh 12G -- cargo clippy --offline --all-targets
# Finished `dev` profile ... (no warnings)
cap.sh: group=2415781 rc=0 sampled_group_peak_rss_kb=1697720 max_process_vmhwm_kb=836624
```

`git diff --stat` for the source change is the 146/21 shown in §1; the XCII.274 test,
fixtures and receipt remain the pre-existing untracked files.

## 5. Scope and freeze

- **This closes a false-acceptance path before any pilot run.** An emitted answer that
  still contained `unknown operation` could have been scored `proved` by a harness that
  treats "wrote a tactic" as success; the emitter now refuses to produce it.
- No coverage, kernel file, benchmark object, or sealed artefact was modified. `.bench/`
  was used only for git-ignored local scripts/logs and was otherwise read.
- No sealed target was proved. No `proved`/`refused` pilot row is claimed.
- The XCII.269 freeze remains superseded by XCII.271/272/274; **a re-freeze is still
  required before any pilot run.** This task neither re-freezes nor authorises a pilot.
- Follow-on (unchanged from XCII.273/274): teach `parse_spec` the four unrecognised
  postcondition shapes and the missing `nonoverlapping` form, and register routes for
  `kmul` and the `montredc` exit convention.
