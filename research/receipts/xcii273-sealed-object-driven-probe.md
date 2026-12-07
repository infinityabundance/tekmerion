# XCII.273 — object-driven probe of the 12 sealed targets

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `1d70527`
- **Deliverable:** run the object-driven construction path (XCII.272) on every frozen
  sealed target, using only its object, extracted query and theorem name, and record the
  per-target outcome. **No proof is claimed; no target is run through HOL.**
- **Result in one line:** the ARM path is now object-driven and reaches the spec parser,
  where all six targets refuse **structurally**; the x86 CLI still requires `--task`
  (a gap, not a mathematical refusal).

## 1. Method

For each target in `research/sealed/targets.json`:

```
<emit|emit_x86> --object <object> --query research/sealed/queries/<task>.txt \
    --theorem <theorem> --op <op> --mode answer --out /tmp/probe_<task>.tactic
```

The object and query are the frozen artefacts (XCII.256); the theorem name is the
manifest task's second component; `--op` is the manifest's op label. No `--task` is
passed. The upstream `.ml` proof is not opened.

## 2. Per-target outcome (verbatim last line)

| target | rc | wrote | outcome |
|---|---:|---|---|
| `arm.bignum_amontredc` | 1 | no | `unrecognised postcondition equality shape` |
| `arm.bignum_cdiv_exact` | 1 | no | `unrecognised postcondition equality shape` |
| `arm.bignum_divmod10` | 1 | no | `unrecognised postcondition equality shape` |
| `arm.bignum_ksqr_16_32` | 1 | no | `cannot find nonoverlapping shape in query` |
| `arm.bignum_montifier` | 1 | no | `cannot find nonoverlapping shape in query` |
| `arm.bignum_muladd10` | 1 | no | `unrecognised postcondition equality shape` |
| `x86.bignum_cdiv` | 1 | no | `--task is required for the x86 emitter` |
| `x86.bignum_cmnegadd` | 1 | no | `--task is required for the x86 emitter` |
| `x86.bignum_cmod` | 1 | no | `--task is required for the x86 emitter` |
| `x86.bignum_kmul_16_32` | 1 | no | `--task is required for the x86 emitter` |
| `x86.bignum_modexp` | 1 | no | `--task is required for the x86 emitter` |
| `x86.bignum_montredc` | 1 | no | `--task is required for the x86 emitter` |

## 3. What this establishes

- **The ARM dispatcher is no longer the blocker.** Before XCII.272 these six refused
  with "not a bignum … task" *before* decoding. Now the object-driven path decodes the
  object, parses the specification, and refuses at the **spec-shape** stage. That is the
  mathematical-construction boundary, not a registry gap.
- **The refusals are two specific postcondition shapes.** Four targets
  (`amontredc`, `cdiv_exact`, `divmod10`, `muladd10`) have a postcondition the current
  `parse_spec` does not recognise; two (`ksqr_16_32`, `montifier`) lack the
  `nonoverlapping` shape. These are the concrete spec forms the emitter must learn; they
  are the roadmap for the sealed ops, not a mystery.
- **The x86 CLI is an engineering gap, not a mathematical one.** The library-level
  `build_x86_with_spec` exists (XCII.272), but `emit_x86` still errors with
  "--task is required for the x86 emitter". This must be threaded like the ARM path
  before the x86 targets can be probed at all.

## 4. Scope

- No sealed target was proved, and no `proved`/`refused` pilot row is claimed. The
  pre-registered endpoint is still not reachable for these ops (it needs the routes).
- The freeze is unchanged here; XCII.271/272 supersede the XCII.269 freeze and a
  re-freeze is still required before any pilot run.
- Follow-on: fix the x86 CLI object-driven path (T11.50.1), then teach `parse_spec` the
  four unrecognised postcondition shapes and the missing `nonoverlapping` form.

## 5. XCII.274 — the x86 CLI gap is closed

XCII.274 threads the object-driven flags through `emit_x86` exactly as XCII.272 did for
`emit_arm`. Re-running the six x86 targets with no `--task` now reaches the
spec/region parser: `cdiv`, `cmnegadd`, `cmod`, `modexp` refuse with the same
spec-shape classes as their ARM siblings, `montredc` refuses on the declared exit
offset, and `kmul_16_32` parses and falls through to the reference close (tactic body
`kmul: unknown operation`; not a proof). The x86 add anchor
(`04a6a56e…`, 372319 B) is reproduced object-driven and the other three add/sub
anchors are unchanged. Full evidence, commands and the re-freeze note are in
`research/receipts/xcii274-object-driven-x86.md`.
