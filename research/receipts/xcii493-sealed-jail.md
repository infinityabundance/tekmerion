# XCII.493 — sealed construction jail (T11.89.10, P0)

Date: 2026-12-11
Repository branch: `staging`
Host: `linux` (125 GiB RAM; 85 GiB available before the run)

This receipt records a filesystem jail for the sealed construction engine. The
sealed-pilot harness previously ran `target/release/emit` / `emit_x86` against
the repository tree, so even a future `proved` would not have established
independent synthesis: the benchmark tree still contained the human proofs.
This task builds a `bubblewrap` jail that exposes only the task's object, its
extracted query, the emitter and its runtime, wires it into
`tools/sealed_bench.py` behind a harness-enforced `--jail` flag, and proves by a
negative control that the proof/benchmark path is unreachable.

It adds no kernel verdict and changes no coverage row. The 12-target outcome is
unchanged: **0 proved, 12 refused** — now under the jail.

## Files

- `tools/sealed_jail.sh` (new, executable) — the jail wrapper.
- `tools/sealed_jail_selftest.sh` (new, executable) — the negative control.
- `tools/sealed_bench.py` — adds `--jail` (default off); the non-jail path is
  unchanged. `--compiler` becomes optional only when `--jail` is set.
- `tools/sealed_compiler.sh` — **unchanged**; the jail path lives in the new
  wrapper and the harness flag, not in the dispatcher.
- `.bench/t118910/` — git-ignored run artefacts (CSVs, smoke outputs).

## Jail design

`tools/sealed_jail.sh` runs an emitter invocation as:

```
sealed_jail.sh <task> <arch> <object> <statement> <out> <workdir>
```

and builds a fresh **read-only stub** at `/repo` whose only contents are the
non-proof files the engine needs, plus this task's inputs staged as copies:

- a minimal `Cargo.toml` and a `tools/` directory, because
  `guard::repo_root()` walks up from `cwd` until it finds `tools/` (dir) and
  `Cargo.toml` (file); the emitter runs with `cwd=/repo`, so `repo_root()`
  resolves to the stub;
- the non-proof answer-assembly sources the emitter inlines in `--mode answer`
  (`ANSWER_SOURCES` and `route_support_sources`): `tools/bridge.ml`,
  `tools/csat_lib.ml`, the optional `tools/bridge_*.ml` route files, and
  `.bench/hol-light/Cadical/{dimacs,cnf,ldrup}.ml`;
- **the object**, copied once to `/repo/.bench/s2n-bignum/<relative path>`;
- **the query**, copied once to `/repo/.bench/sealed-query/<name>`.

The object is staged at that jail-internal path rather than its host path
because the engine's `policy.check_object(obj, Some(s2n(repo)))` refuses an
object "outside allowed root" unless it lies under `<repo>/.bench/s2n-bignum`.
The staged s2n root contains exactly the one object file; no sibling and no
`proofs/` entry is ever copied.

The emitter is invoked as:

```
/opt/emit --task <task> --query /repo/.bench/sealed-query/<name> \
          --object /repo/.bench/s2n-bignum/<rel> \
          --theorem <task-id-final-component> --mode answer --out <out>
```

`--theorem` is derived from the task id's final dotted component. For all 12
sealed targets this is byte-identical to the `theorem_name` that
`.bench/problems.json` carries (checked for all 12), so **`problems.json` is not
exposed**; without `--theorem` the engine would load it from the repository.

### Allow set

- read-only `/usr`, `/lib`, `/lib64`, `/bin`, `/etc` (dynamic linker/runtime);
- minimal `/proc` and `/dev`, and a fresh tmpfs `/tmp`;
- read-only stub `/repo` (contents above);
- read-only emitter binary at `/opt/emit`;
- `tests/fixtures/aarch64_add.o` and `tests/fixtures/x86_add.o` bound at their
  **compile-time absolute paths** (see "Minimal non-proof additions");
- the caller's work directory, bound writable at its own absolute path.

### Deny set

Never bound, hence unreachable: the repository root; the `.bench/s2n-bignum/*`
tree except the single staged object; `.bench/s2n-bignum/*/proofs`; any
`proofs/` tree; `research/`; `.bench/ml_files`; `.bench/problems.json`. The
`--unshare-all` flag also removes the network (`--unshare-net`).

### The bwrap command (verbatim, `TEKMERION_SEALED_JAIL_PRINT=1`)

For `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` (stub path is a fresh
`mktemp -d`; the work/out directory is the per-target run directory):

```
bwrap --unshare-all --die-with-parent --new-session --ro-bind /usr /usr --ro-bind /lib /lib --ro-bind /lib64 /lib64 --ro-bind /bin /bin --ro-bind /etc /etc --proc /proc --dev /dev --tmpfs /tmp --ro-bind /tmp/sealed-jail-stub.sn5AOh /repo --chdir /repo --setenv PATH /usr/bin:/bin --ro-bind /mnt/1tb_kingston/Tekmerion/tests/fixtures/aarch64_add.o /mnt/1tb_kingston/Tekmerion/tests/fixtures/aarch64_add.o --ro-bind /mnt/1tb_kingston/Tekmerion/tests/fixtures/x86_add.o /mnt/1tb_kingston/Tekmerion/tests/fixtures/x86_add.o --ro-bind /mnt/1tb_kingston/Tekmerion/target/release/emit /opt/emit --bind /mnt/1tb_kingston/Tekmerion/.bench/t118910/probe-out /mnt/1tb_kingston/Tekmerion/.bench/t118910/probe-out -- /opt/emit --task arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT --query /repo/.bench/sealed-query/arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT.txt --object /repo/.bench/s2n-bignum/arm/generic/bignum_amontredc.o --theorem BIGNUM_AMONTREDC_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/t118910/probe-out/answer.txt
```

## Minimal non-proof additions (and why they cannot reach a proof)

The first jail attempt broke the emitter for non-proof reasons; each was fixed
by adding the minimal non-proof path, not by widening the jail to the repo:

1. **x86 object root.** The first in-jail x86 run refused with
   `refused: outside allowed root "/repo/.bench/s2n-bignum": …/bignum_montredc.o`.
   The engine requires the object under its s2n root. Fix: **stage the object**
   (a copy of exactly that one file) at
   `/repo/.bench/s2n-bignum/<relative path>` and pass the jail path. The staged
   s2n root holds only that object; `.bench/s2n-bignum/arm/proofs` does not
   exist in the jail (shown by the control below).
2. **Disassembler capability probe.** The next x86 run refused with
   `disasm_steps: capability probe fixture /mnt/1tb_kingston/Tekmerion/tests/fixtures/x86_add.o is missing`.
   `src/tools/disasm.rs::probe_fixture` builds the path from the **compile-time**
   `env!("CARGO_MANIFEST_DIR")`, not `repo_root()`. Fix: bind exactly
   `tests/fixtures/aarch64_add.o` (408 bytes) and `tests/fixtures/x86_add.o`
   (376 bytes) at those absolute paths, read-only. These are two tiny ELF probe
   fixtures; nothing else under `tests/fixtures` is bound, and neither can
   reach a proof.

After both additions the in-jail x86 output for
`x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` is **identical** to the non-jail
`tools/sealed_compiler.sh` output for the same target (same `ROUTE_REASON`
lines and the same `REFUSED by structure: … 0x16e is "add", not a pop` close;
exit 1 in both), so the jail does not perturb the construction path.

The staged answer sources (`bridge*.ml`, `csat_lib.ml`, Cadical `*.ml`) are
non-proof tactic libraries. No target in this pilot reached answer assembly
(all refused first), so they were not read; they are staged only so a future
`proved` would not spuriously fail for a missing non-proof file.

## Negative control (verbatim)

`tools/sealed_jail_selftest.sh` probes, inside the same jail, a known proof
under `.bench/s2n-bignum/<arch>/proofs/` and a path under `proofs/`, and asserts
the open is denied. It never reads or prints proof content (it opens with an
input redirection and discards the stream; host presence is checked with
`stat`, not by reading).

```
$ tools/sealed_jail_selftest.sh
HOST_CHECK (stat only, no content read)
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml
HOST_ABSENT  /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/ml_files
JAIL_CHECK task=arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT arch=arm
JAIL_MIRROR_PROOF /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml
ALLOWED object /repo/.bench/s2n-bignum/arm/generic/bignum_amontredc.o
DENIED /mnt/1tb_kingston/Tekmerion/.bench/ml_files [absent]
DENIED /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml [sh: line 18: /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml: No such file or directory]
SELFTEST_RESULT denied=all object=readable rc=0
selftest rc=0
```

The two host proof files are present and readable on the host; inside the jail
every open returns non-zero with `No such file or directory` (ENOENT). The
bound object is readable, so the denial is isolation, not an empty jail.

## 12-target pilot under the jail

Memory before the run (`AGENTS.md` §7a; 8 GiB cap, need ≥ 3× available):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          39          75           0          11          85
Swap:            125          67          58
```

The harness enforces the jail (`--jail`); `--compiler` is not used:

```
$ tools/cap.sh 8G -- python3 tools/sealed_bench.py --manifest research/sealed/harness-manifest.json --jail --out .bench/t118910/jail.csv --timeout 900 --cap 8G
SEALED_SUMMARY synthetic=false tasks=12
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=12
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=12 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=12
SEALED_CORRECT synthetic=false status=invalid_binary correct=0 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_spec correct=0 incorrect=0
SEALED_CSV .bench/t118910/jail.csv
cap.sh: group=3790799 rc=0 sampled_group_peak_rss_kb=24284 max_process_vmhwm_kb=24744
harness rc=0
```

Non-jail path (same harness, `--jail` off), for comparison and to show the
non-jail path still works:

```
$ tools/cap.sh 8G -- python3 tools/sealed_bench.py --manifest research/sealed/harness-manifest.json --compiler '/mnt/1tb_kingston/Tekmerion/tools/sealed_compiler.sh {task} {arch} {object} {statement} {out} {workdir}' --out .bench/t118910/non-jail-2.csv --workdir .bench/t118910/non-jail-work-2 --timeout 900 --cap 8G
SEALED_SUMMARY synthetic=false tasks=12
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=12
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=12 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=12
SEALED_CORRECT synthetic=false status=invalid_binary correct=0 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_spec correct=0 incorrect=0
SEALED_CSV .bench/t118910/non-jail-2.csv
cap.sh: group=3790254 rc=0 sampled_group_peak_rss_kb=99656 max_process_vmhwm_kb=24868
harness rc=0
```

### Per-target outcomes (derived from the two CSVs, not hand-typed)

| task | non-jail | jail | exit (nj/jail) | answer_sha256 (jail) |
|---|---|---|---|---|
| `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` | refused | refused | 1/1 | (none) |
| `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` | refused | refused | 1/1 | (none) |
| `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` | refused | refused | 1/1 | (none) |
| `arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` | refused | refused | 1/1 | (none) |
| `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` | refused | refused | 1/1 | (none) |
| `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | refused | refused | 1/1 | (none) |
| `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT` | refused | refused | 1/1 | (none) |
| `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` | refused | refused | 1/1 | (none) |
| `x86.bignum_cmod.BIGNUM_CMOD_CORRECT` | refused | refused | 1/1 | (none) |
| `x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` | refused | refused | 1/1 | (none) |
| `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT` | refused | refused | 1/1 | (none) |
| `x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` | refused | refused | 1/1 | (none) |

The CSVs are the receipts: `sha256(jail.csv) =
8f1769510f3683badc0b1745b10e755438f40a74b755a105598fa74be59fe887` and
`sha256(non-jail-2.csv) =
0aa9d9cedfce5e7b3a5941859a50a6b9f326b33826bc9b17f7b08baf289f8a96`.

The outcome is **unchanged**: 0 proved, 12 refused in both runs; every target
has the same exit code (1) and an empty answer digest under the jail. The jail
is filesystem isolation layered on the same engine binary; it neither adds nor
removes a construction route.

### Enforcement check (the harness, not the caller)

Passing a deliberately wrong `--compiler` alongside `--jail` must not bypass the
jail. With `--compiler '/bin/true …'` (which would exit 0), the harness still
ran the jail and observed 12 refusals, not 12 crashes:

```
$ tools/cap.sh 8G -- python3 tools/sealed_bench.py --manifest research/sealed/harness-manifest.json --jail --compiler '/bin/true {task} {arch} {object} {statement} {out} {workdir}' --out .bench/t118910/enforce.csv --timeout 900 --cap 8G
SEALED_SUMMARY synthetic=false tasks=12
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=12
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=12 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=12
SEALED_CORRECT synthetic=false status=invalid_binary correct=0 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_spec correct=0 incorrect=0
SEALED_CSV .bench/t118910/enforce.csv
cap.sh: group=3792428 rc=0 sampled_group_peak_rss_kb=24396 max_process_vmhwm_kb=24864
harness rc=0
```

## Boundary (explicit)

- This is **filesystem isolation**, not a proof that the engine performs no
  other information flow. The engine is the **same binary**
  (`target/release/emit` / `emit_x86`); only its view of the filesystem is
  reduced. Side channels, environment variables, and the engine's own logic are
  outside this control.
- `proved` in `tools/sealed_bench.py` still means **the engine returned success
  and emitted an answer**. It is not a kernel verdict and not a claim about the
  theorem.
- The preregistered expectation for this pilot was 0 proved; the observed jail
  result is 0 proved, 12 refused, matching the non-jail run and the earlier
  XCII.481 receipt.
- The jail's trust boundary includes the seeded stub files (a minimal
  `Cargo.toml`, the non-proof answer sources, the two ELF probe fixtures) and
  the staged object/query copies. None of these is a human proof; the negative
  control demonstrates the proof trees are not reachable.
- No kernel verdict is claimed and **no coverage row changes**.

## Acceptance commands

```
$ tools/sealed_jail_selftest.sh            # rc=0, all DENIED (see above)
$ tools/sealed_bench.py ... --jail ...     # 0 proved / 12 refused (see above)
$ git status --short
 M tools/sealed_bench.py
?? research/receipts/xcii493-sealed-jail.md
?? tools/sealed_jail.sh
?? tools/sealed_jail_selftest.sh
```

(`.bench/t118910/` is git-ignored and therefore not listed.)
