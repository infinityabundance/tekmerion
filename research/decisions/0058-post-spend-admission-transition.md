# 0058 — Post-spend admission transition for successful spent targets

- **Status:** Accepted (owner directive recorded in the T11.141.5 mentorship instruction, 2026-12-29)
- **Date:** 2026-12-29
- **Author:** T11.141.5 policy and admission-investigation agent
- **Related:**
  - `TODO.md` T11.141.5
  - `research/axis-a/post-spend-admission-allowlist.json`
  - `research/receipts/t11_141_5_spent_policy_and_tomont_admission.md`
  - `research/receipts/t11_139_seven_construction_verification.md`
  - `research/receipts/t11_139_final_spend.md`
  - `research/axis-a/sealed-reserve-spent.json`, `research/axis-a/sealed-reserve.json`
  - `src/tools/admit_candidates.rs` (`policy_guard`, `blind_attempt_guard`, `load_post_spend_allowlist`, `parse_post_spend_allowlist`)
  - Decisions 0002, 0036, 0042, 0043, 0057

**Abbreviations:** ARM means Advanced RISC Machine; HOL means Higher Order Logic; SHA-256 means Secure Hash Algorithm 256-bit; TOMONT means Montgomery conversion; x86 means the Intel x86-64 instruction set family.

## Context

The sanctioned admission path `admit_candidates::policy_guard` is the guard that
controls whether a protected reserve target, a spent reserve target, or a
preregistered sealed target may enter the official-admission path (subject to
the post-spend admission transition below). Before T11.141.5 it
read `tasks` arrays from both `research/axis-a/sealed-reserve.json` and
`research/axis-a/sealed-reserve-spent.json`. The spent manifest
(`tekmerion.sealed-reserve-spent/v1`) does not store a `tasks` array: it stores a
`spent` object mapping task id to the reason the reserve attempt was spent.
Consequently spent targets were not guarded through the spent manifest at all.

Separately, two spent targets — `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`
and `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` — now have recorded
successful protected/development `CheckedVerdict` outcomes (see the two cited
T11.139 receipts) while remaining `unsupported` in the coverage ledger. The
owner directive in the T11.141.5 mentorship instruction asks for an explicit,
auditable post-spend admission transition: a spent target with a successful
completed protected or development outcome may be considered for **official
corpus admission only**, subject to every existing admission requirement, while
permanently remaining ineligible for any blind/protected evaluation or reserve
spend.

## Decision

1. **Fix the spent-manifest parsing defect fail-closed.** `policy_guard` now
   collects both the active reserve's `tasks` array and the spent manifest's
   `spent` object keys (and tolerates a `tasks`/string-array form for
   compatibility). Active reserve targets are always refused. Spent targets are
   refused by default. Preregistered sealed targets are refused unless the
   target is currently spent **and** has a valid owner-authorised post-spend
   admission allowlist entry, in which case it may pass `policy_guard` for
   official-corpus-admission checking only. Unreadable or malformed
   reserve/spent manifests fail closed. Preregistration discovery now also
   recognises the committed nested forms (`target.task` and `targets[]` objects
   with `task`), strengthening — never weakening — the preregistered sealed
   guard.

2. **Owner-authorised post-spend admission transition record.** The narrow
   committed record `research/axis-a/post-spend-admission-allowlist.json`
   (`tekmerion.post-spend-admission-allowlist/v1`, task `T11.141.5`) records the
   owner directive provenance (this T11.141.5 mentorship instruction), the
   decision record path, and an entry per admitted-for-consideration spent
   target. Every entry must carry:
   - `original_spend_status = "spent"` and `historical_outcome_preserved = true`;
   - `scope = "official-corpus-admission-only"`;
   - `blind_evaluation_eligible = false`, `protected_evaluation_eligible = false`
     and `reserve_spend_eligible = false`;
   - positive success evidence: `outcome_class = "CheckedVerdict"`, matching
     theorem, valid lowercase 64-hex conclusion/answer/object digests, `hyp = 0`,
     `frees = 0`, `axiom_mask = [1, 2, 3]`, a committed receipt under
     `research/receipts/*.md`, its live SHA-256, and a `CheckedVerdict` line in
     that receipt matching the task, theorem and all three digests.

   The parser rejects unknown fields, duplicate targets, malformed JSON, wrong
   schema/task/scope, wrong eligibility flags, missing/mismatched receipts or
   receipts without a matching positive `CheckedVerdict`. Any such defect fails
   closed: `policy_guard` refuses rather than allowing the transition.

3. **Transition scope is strictly admission-only and preserves guards.** A valid
   allowlist entry lets a spent target pass the spent-manifest refusal and, when
   that spent target is also named in a historical preregistration record, the
   preregistered-sealed refusal, so the sanctioned admission tool can proceed to
   its next requirement for official-corpus-admission checking only. It does
   not bypass the active-reserve guard (which remains unconditional), or the
   fresh expected-statement derivation, artifact binding, frozen release-emitter
   determinism, answer self-containment, provenance evidence, fresh sealed
   kernel `CheckedVerdict`, the construction/evidence-cycle records, or the
   decision-0043 isolated official-evaluator receipt. All preregistered-sealed
   targets that are not both currently spent and validly allowlisted remain
   refused. `blind_attempt_guard` never consults the allowlist: every
   spent/preregistered/active-reserve target remains permanently ineligible for
   any blind/protected evaluation or reserve spend. Original historical
   outcomes, frozen identities and spent status in the manifests/receipts are
   preserved unchanged; no coverage or sealed-reserve file is edited by this
   transition.

4. **Investigation of the two successful P384 TOMONT targets.** Both targets are
   spent and named in committed historical preregistration records under
   `research/sealed/`; both are listed in the allowlist with their recorded
   positive `CheckedVerdict` evidence. With valid allowlist entries, both now
   pass `policy_guard` and advance to the next admission requirement for
   official-corpus-admission checking only; neither is admitted, and
   `blind_attempt_guard` still refuses both. The T11.141.5 receipt records the
   exact static prerequisite report and the remaining blockers, which are no
   longer a policy preregistered-sealed refusal: both lack the fresh
   expected-statement/artifact bindings, fresh frozen-emitter reproduction,
   self-containment/provenance/construction/observation evidence, fresh kernel
   capture on the current frozen engine, and the orchestrator-only decision-0043
   official-evaluator `OK` receipt. No requirement is weakened and no evaluator
   or heavy capture was run in T11.141.5.
