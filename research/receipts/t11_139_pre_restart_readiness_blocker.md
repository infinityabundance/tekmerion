# T11.139.40 — Pre-restart readiness check and precise blocker

- **Date:** 2026-12-27
- **Repository / HEAD:** `/mnt/1tb_kingston/Tekmerion`, `staging`, `a07b41ac2b4ab92b023cb5fe43fe7f98aee3fe77`.
- **Scope:** operational readiness check only; no engine, bridge, freeze,
  admission, coverage, ledger or protected-target change; no protected query or
  answer read; no spend.

## Blocker (readiness condition failed)

The registered sequence requires a host restart and at least 60 GiB available
memory before the instrumentation validation and exact real-cap rehearsal. At
the check:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         101          19           0           5          23
Swap:            125         125           0
```

The host has **not been restarted** (`uptime -s`: `2026-12-19 07:11:13`), and
`MemAvailable` is **23 GiB**, below the required 60 GiB (and below the 48 GiB
minimum for a 16G cap). Per the directive: stop and report the precise blocker.
No readiness step that requires the compliant window was attempted. The engine
and freeze are unchanged (`research/sealed/frozen.json` sha256
`4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`,
`freeze_sealed_engine --verify` = `verify=ok`).

## Pre-restart ephemeral-dependency audit (for the next compliant window)

- The superseding preregistration
  `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule.json`
  (sha256 `42a436f2dab77f7f20926985e1e89092f1fd84c1dbfa6552319bc697a0240129`)
  contains **no `/tmp/` paths**; its required `TEKMERION_CAP_LEDGER`,
  `TEKMERION_JAIL_SEALED_MANIFEST` and `TEKMERION_JAIL_FREEZE_ATTESTATION`
  values are set inline to repository paths.
- The registered commands use repository-resident artefacts: `target/release/emit`,
  `target/release/emit_x86`, `target/release/guard`, `target/debug/freeze_sealed_engine`,
  `target/debug/sealed_preflight`, `target/debug/sealed_spend_gate`,
  `target/debug/sealed_clean_image`, `target/debug/sealed_clean_capture`,
  `target/debug/adjudicate`, `tools/sealed_jail.sh`, `tools/cap.sh`, the
  `.bench/s2n-bignum` objects, `.bench/sealed-clean/x86/image` and
  `.bench/xcii34/gen` (all present).
- Guard manifest, harness manifest and freeze attestation are not yet created;
  the superseding preregistration's `pipeline_inputs_pending_orchestrator` and
  `digest_fill_requirement` specify creating them and recording their digests in
  a clean finalisation record before `sealed_preflight`.
- To preserve the superseding preregistration byte-for-byte, finalisation should
  produce a new cryptographically linked finalisation record (not an in-place
  edit of `42a436f2…`), and commands should substitute the new clean
  finalisation commit where the preregistration note instructs. This remains a
  readiness step; it was not performed.

## Remaining registered sequence (unchanged)

1. Restart host; confirm ≥60 GiB available.
2. Complete instrumentation anchor validation in the compliant window.
3. Complete the exact 16G/8G real-cap rehearsal on `x86.bignum_tomont_p384_alt`.
4. Create/finalise guard/harness manifests, freeze attestation and digest
   bindings; verify guard attestation, image audit, `sealed_preflight` and
   `sealed_spend_gate`.
5. Execute one protected attempt only after all readiness conditions and explicit
   owner authorisation, under prereg `42a436f2`, freeze `4d3458d8`, closure
   `ff05e56c`, attempt budget 1; preserve the complete outcome unchanged.

No protected target access, probe or spend occurred. No Python was used.
