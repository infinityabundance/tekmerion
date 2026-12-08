# XCII.364 — G0–G5 strategic gates: measured state (2026-12-08)

**Scope.** This receipt maps the six strategic gates G0–G5 to the current measured
record, with one pointer per gate and an explicit `achieved / partial / not started`
verdict. It adds no result: every line is quoted from a committed file or receipt.
It is the honest status record requested after the 2026-12-07 frontier assessment.

**Gate definitions.** These are the strategic gates of `TODO.md` T11.59.10.1/.2 and
the **2026-12-07 superseding update** in
`research/16-DSFB-FRONTIER-2026-12.md` §"Superseding update — 2026-12-07":
G0 trust, G1 arithmetic (x86 `madd`), G2 generalisation (Montgomery), G3 transfer
(Go), G4 independence (prospective ≥100 unseen targets after freeze), G5 industrial
flagship. They are **not** the T7.14 milestone gates of the same labels (those use
G0 for the freeze protocol, G1 for the real-kernel closed loop, … and are a
different numbering).

**Base.** `staging`, HEAD `2372adf`, no commit and no push.

---

## 1. Measured state per gate

| Gate | What it asks | Measured state | Verdict | Pointer / receipt |
|---|---|---|---|---|
| **G0 trust** | One complete bound lifecycle: artifact, statement, certificate, semantics, dependencies, target manifest, engine, kernel, transcript and verdict bound and re-admitted. | **184 / 255** accepted tasks have a fully bound observation that reproduces from bytes and re-admits; **71 refused** with recorded causes (37 `emitted-answer-differs-from-audit`, 26 `capture-refused`, 7 `emitter-refused`, 1 `no-expected-statement-digest`). One vertical slice (`x86.bignum_mul_4_8`) was admitted end-to-end via `--admit-observation`; `--admit-only` reports **184 admitted / 0 refused**. `K_proof` **184 available / 71 unavailable**; `K_collection` **unknown** (71 keys missing). This is **184/255, not 255/255**. | **partial** | `research/receipts/xcii364-bound-adjudication.md` §1.3, §3.2, §4, §6; `research/axis-a/observations/index.json`; `research/axis-a/evidence-keys.csv`; `research/CLAIMS.md` metric row "Contemporaneously bound observations" |
| **G1 arithmetic** | A new x86 `madd` proof via the structured path, not a Boolean route. | The x86 `madd` candidate parses and typechecks, but the close is **parked**: the authorised **32 GiB / 2400 s** diagnostic run did **not** complete the first inner-body `X86_VACCSTEP_KEEP_TAC` step to `s1` (no `RESIDUAL`, no inner cap line; inner peak not measured). The diagonal product index was fixed (`a_k * b_k`, decoded offset), and the **`c4 = 0` prefix conjunct** was added to the inner summary but is **not separately discharged**. No judge `OK`, no dependency-closed replay, **no 256th accepted task**. | **partial (parked)** | `research/receipts/xcii364-x86-madd.md` §8 (32 G run), §9 (diagonal fix), §10 (`c4` conjunct), §13 (park blockers); `TODO.md` T11.59.10.2 (G1); coverage stays 255/898 (`research/axis-a/coverage-summary.json`) |
| **G2 generalisation** | A general Montgomery invariant, not a target-specific emitter change. | The **inner fold** and the **`N·Q`** component are discovered (`N = Σ_k B^k m_k`, `Q = Σ_p B^p d_p`); `MONT_OUTER_FACTOR` and `NSUM_LMUL_WEIGHTED` are **kernel-checked** (`hyps=0`, stamp `[1;2;3]`). The **full** boundary `Z + W·C = X + n·Q` is **not** assembled: the outer exit is stated at weight `B^X0` while the outer body reads it unweighted, so `eliminate_inner_exit` returns **`InnerExitRefusal::PositionalWeightMismatch`**; the outer memory-array frame is not built. Separately, `RADIX_FOLD` and its three instantiations (add, constant multiply-add, Montgomery) are **kernel-checked** (`hyps=0`, stamp `[1;2;3]`) by `SPECL`, but that is an algebraic fold, not a live machine-code proof. | **partial** | `research/receipts/xcii364-mont-discovery.md` §3 (what is/isn't discovered), §4 (`MONT_OUTER_FACTOR`), §9.4 (`PositionalWeightMismatch`, §9.4 quote), §9.6 (`NSUM_LMUL_WEIGHTED`); `research/receipts/xcii364-unified-conservation.md` §1–§4 (`RADIX_FOLD`, instantiations) |
| **G3 transfer** | Verify a shipped, compiler-produced implementation (Go `addMulVVW1024`), cross-ISA. | The upstream Go body is **byte-identical** to the scratch body: **0 differing offsets**, both `902` bytes, `sha256 e34e3cc9…`. The HOL decode of the 902 bytes is **209 / 209** instructions with `DECODE_FAILURE none`, including `MULX` ×16, `ADCX` ×17, `ADOX` ×17; an **ABI0 specification** (`$0-32`, `N=16`, `B=2^64`) is read from the decoded frame. The generic/ADX execution differential is **607,656 cases, 0 mismatches** (55,772×2 + 96,668×2 + 151,388×2). There is **no Go machine-code proof / refinement theorem**; decode and differential are not a kernel theorem. | **partial** | `research/receipts/xcii364-go-assembly.md` §13 (byte identity), §14 (HOL decode), §15 (ABI0 spec), §6 (differential), §16 (limits); freeze `sha256 31efe53b…` (same receipt §17) |
| **G4 independence** | Prospective evaluation on **≥ 100 unseen targets after a public freeze**. | **Not started.** No prospective ≥100-target experiment exists; the sealed harness has only synthetic self-tests (`research/axis-a/sealed-results.csv` all `synthetic=true`), and `independently_constructed` is **yes 0 / no 44 / unknown 211**. | **not started** | `TODO.md` T11.59.10.2 (G4); `research/axis-a/sealed-results.csv`; `research/protocols/tekmerion-sealed.md` §Status; `research/protocols/withholding.json` (`defined-no-runs`) |
| **G5 industrial** | One industrial flagship: new binaries, repair after recompilation, external reproduction. | **Not started.** No flagship routine has been attempted; there is no industrial-breach receipt. | **not started** | `TODO.md` T11.59.10.2 (G5); `research/16-DSFB-FRONTIER-2026-12.md` §3 ("has not moved materially closer to industrial autonomous proof synthesis") |

---

## 2. What the numbers do and do not mean

- **G0 is 184/255, not 255/255.** The 71 refusals each carry a recorded cause; they are
  not back-filled, and `K_collection` is `unknown` because a partial set has no Merkle root.
- **G1 changes no coverage.** The x86 `madd` is parked; coverage stays **255/898**. No
  `madd` answer has a judge `OK`, and the two `madd` rows stay `superseded`.
- **G2 is a kernel-checked fold, not a finished Montgomery proof.** `N·Q` is discovered;
  the `Z + W·C = X` boundary is not. `RADIX_FOLD` proves the shared algebra once, but
  consuming it inside an `ensures` simulation is a separate, uncompleted obligation.
- **G3 has static and execution evidence, not formal closure.** Byte identity, a 209/209
  HOL decode and a 607,656-case differential are strong, but a decode is not a refinement
  theorem and the upstream archive was not executed.
- **G4 and G5 have no measurement.** Neither has begun; nothing here is evidence for them.

---

## 3. What would move the number next (tied to the measured gaps)

1. **G0 — 71 refusals.** Close them by cause: **37** emitted-answer-differs (emitter
   reproduction), **26** sealed-perimeter helper theorems / `*_WINDOWS` comparisons,
   **7** `montmul`/`montsqr` `_alt` emission routes, **1** independently derived expected
   statement. Each closure must re-admit, moving 184 toward 255 — never by relaxing the
   admission standard.
2. **G1 — one proof.** Bound or eliminate the inner-body `X86_VACCSTEP` blow-up (the
   `bigdigit` candidate is built but not proof-run) and **discharge the `c4 = 0` conjunct**,
   then obtain one judge `OK` + dependency-closed replay. Only an evaluator `OK` moves
   coverage to 256.
3. **G2 — the boundary.** Assemble `Z + W·C = X` by applying the per-pass `B^N` weight to
   the outer relation first (the `PositionalWeightMismatch` obstruction) and add the outer
   memory-array frame (the `OuterLoopContract` / `MemoryElement` route). That turns the
   kernel-checked fold into a claimed full invariant.
4. **G3 — formal closure.** Turn the 209/209 decode and the 607,656-case differential into
   a HOL refinement theorem for the Go body; then the upstream archive itself can be the
   subject, not just the byte-identical scratch object.
5. **G4 — freeze.** Pre-register the arms, budget and metric, freeze the engine by tag and
   digest, and run a prospective **≥ 100**-target experiment with per-target
   `proved / refused / crashed` outcomes (the protocol in
   `research/16-DSFB-FRONTIER-2026-12.md` §4).
6. **G5 — flagship.** Select one industrial routine, verify **new** binaries, show repair
   after recompilation, and make the evidence artefact-bound and externally reproducible.

Each move needs its own receipt; none may be inferred from another.

---

## 4. Validation and scope notes

- No source, `TODO.md`, `src/` or `tools/` file was changed by this record. Only
  `research/CLAIMS.md` (structural-dispatch section) and this receipt were written.
- **Test-count citations:** this receipt cites no `#[test]` count (its numbers are
  observation, theorem and case counts), so `tools/check_claims.sh` had no test-count
  citation to bind. It is reported as not applicable rather than run on a guessed file.
- The 2026-12-07 frontier file's own live snapshot (253/254) is older than the receipts
  cited here; where they differ, the current receipt governs and is quoted.
