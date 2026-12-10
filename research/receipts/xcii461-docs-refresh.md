# XCII.461 — documentation refresh after the post-0.5.1 receipts

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, based on commit `6bbc0e1`. The edits are left for orchestrator review; the
  orchestrator commits after verification.
- **Task:** a three-pass documentation audit after receipts `xcii454`–`xcii460`: factual staleness,
  claims versus evidence, and presentation.
- **Scope:** `README.md`, `CHANGELOG.md`, `SOUNDNESS.md`, `research/CLAIMS.md`,
  `research/release-checklist.md`, and this receipt. No source file, evidence bundle, admission
  record, frozen file, `TODO.md` or `Cargo.toml` was edited.

## 1. Fixed boundary

Coverage is the committed `research/axis-a/coverage-summary.json`:

```
"total": 898,
"official_accepted": 256,
"official_failure": 0,
"unsupported": 642,
"construction": { "generated": 212, "transplanted": 44 }
```

No new coverage count is introduced. The new work is evidence binding, claim authority, and typed
assembly/residual reduction; it adds no accepted row. The `256 / 898` and
`212 generated + 44 transplanted` figures are unchanged.

Inputs read: `README.md`, `CHANGELOG.md`, `SOUNDNESS.md`, `research/CLAIMS.md`,
`research/release-checklist.md`, `research/axis-a/coverage-summary.json`, and receipts
`xcii454`–`xcii460`.

## 2. Pass 1 — factual staleness

| # | Finding | Evidence | Action |
|---|---|---|---|
| 1 | README said the release described is `0.5.0`. | `Cargo.toml` is `0.5.1`; tag `v0.5.1` exists; `CHANGELOG.md` has `[0.5.1]`. | Changed the banner and the Quickstart tag to `0.5.1`. |
| 2 | Quickstart linked the versioned `0.5.0` crate page. | Tag `v0.5.1`; the receipt records the README-only patch. | Switched to the `v0.5.1` tag and the general crate URL. |
| 3 | README said “`main` is the released state”. | `git log v0.5.1..main` shows four post-tag commits. | Rephrased: `main` holds the published history; `v0.5.1` is the current release tag; `staging` is ahead. |
| 4 | README called the best result “one checked theorem”, omitting the checked sibling. | `xcii460` §5.2 records a `CheckedVerdict` for variant B. | Distinguished the one accepted row from the sibling generality test. |
| 5 | “Next experiments” still listed sibling transfer as pending. | `xcii460` completed the sibling transfer. | Replaced with variant-A sealed adjudication, strict admission, the n25519 residual, and `cmadd` kernel instantiation. |
| 6 | The portable-evidence paragraph did not mention that `object.o` is tracked or that roles are bound. | `xcii454` §1–§4: `object.o` tracked; `--check-bundle` binds five roles; `files 6`. | Added the tracked object and role binding, and added the `--check-bundle` step to the reproduce block. |
| 7 | `research/release-checklist.md` still named `0.5.0` in the version-bump line. | `Cargo.toml` is `0.5.1`; the checklist is generic. | Removed the hard-coded version. |
| 8 | Test counts were not recorded for the new receipts in the changelog. | `xcii454` 25/25 lifecycle; `xcii458` 16/16 commit-subject; `xcii459` 5/5 range tests; `xcii460` §14.2 reports 869/869 lib and 166/166 `tools_arith_derive`. | Added a labelled “separate receipt runs” line under `[Unreleased]`. |
| 9 | Branch/release status. | `git rev-parse`/`git log`: `staging` = `6bbc0e1`, tag `v0.5.1` = `c64e3c1`, `main` = `45c670e`. | Used only the verified tag and the `staging`/`main` relationship; no release claim added. |

**Deliberately left.**

- The historical inference and dependency-addressed-assembly numbers in `README.md` are scoped to
  their own receipts and commits. They were not re-measured and are not part of the new evidence.
- The 255-row replay and coverage sentences remain explicitly scoped to the prior 255-row
  population; the 256th (`x86.bignum_madd`) is checked but not in that replay.
- `SOUNDNESS.md` §3.6 records `currently_reproducible` as **211 yes / 37 transplanted no / 7
  unknown** from `xcii329`; `README.md` records **211 yes / 44 no / 0 unknown** from
  `xcii364` with the recorded emitter binaries restored. Both are receipted but measure different
  scopes, so they were not collapsed or edited without a new measurement.

## 3. Pass 2 — claims versus evidence

| # | Risk | Check | Result |
|---|---|---|---|
| 1 | Calling the x86 `madd` row “admitted”. | `xcii438`/`xcii440`: `checked`; observation refused `no-audited-answer-identity`. | README keeps “checked, not admitted”; no “admitted” wording was added. |
| 2 | Claiming “zero hand choices”. | `tools/hand_choices.py`: 1 routine-specific hand-authored text; `independently_constructed: false`. | README keeps “This is not ‘zero hand choices’.” |
| 3 | Treating the sibling transfer as independent synthesis or as a new coverage row. | `xcii460` §0/§9/§14: generality test; `independently_constructed: no`; variant B kernel-checked, variant A not. | New README section and `CLAIMS.md` (iv) label it a same-shape generality test, not S2–S4 and not independent synthesis. |
| 4 | Claiming variant A is kernel-checked. | `xcii460` §14.4: sealed run withheld; no verdict. | README and CHANGELOG say variant A emitted a deterministic answer but has **no sealed verdict**. |
| 5 | Claiming a `cmadd` kernel result. | `xcii456` §5 and `xcii457` §3: no answer, no HOL run, no kernel claim. | README and CHANGELOG describe typed/certificate assembly only. |
| 6 | Claiming an n25519 closure. | `xcii455` §5/§11: `REDUCE_STEP_ARITH` remains; both siblings refuse. | README and CHANGELOG say the residual is smaller and named; no closure. |
| 7 | Losing the 256/898, 212+44 split or the “accepted in development mode” phrasing. | `research/axis-a/coverage-summary.json`; README §Results. | Both retained unchanged. |
| 8 | Treating `prove (` or a bare banner as authority. | `xcii458`/`xcii459`: bound evidence digests and records; CI range audit. | README and CHANGELOG describe the binding rule; no `prove (`-only evidence was added. |

## 4. Pass 3 — presentation

- Added **“What has been demonstrated since 0.5.1”** to `README.md`, before `## Results`. It has one
  bullet per result and keeps the limit beside each: kernel-checked register-renamed sibling (but
  variant A has no verdict); tracked and role-bound evidence bundle; typed stored-limb/sequential
  assembly (no kernel verdict); smaller named n25519 residual (no closure); claim-authority CI.
- Added an `[Unreleased]` section to `CHANGELOG.md` with the same receipts grouped under evidence
  binding, typed assembly, and the sibling transfer. No version bump was made.
- Added one sentence to `CLAIMS.md` (iv) and updated its summary row so the sibling transfer cannot
  be read as an S2–S4 generalisation result.
- Added the new admission-manager controls to the `SOUNDNESS.md` §9 status row without adding a
  number.

## 5. Files changed

| File | Rationale |
|---|---|
| `README.md` | Version `0.5.0` → `0.5.1`; accepted-versus-sibling framing; tracked/role-bound bundle and `--check-bundle` step; revised next experiments; new “What has been demonstrated since 0.5.1” section. |
| `CHANGELOG.md` | New `[Unreleased]` section covering `xcii454`–`xcii460`; coverage explicitly unchanged; no version bump. |
| `SOUNDNESS.md` | §9 admission-manager status now names role-bound bundle validation (`xcii454`) and CI claim authority (`xcii458`/`xcii459`); no counts added. |
| `research/CLAIMS.md` | Claim (iv) summary and status now separate the same-shape sibling transfer from an S2–S4 result. |
| `research/release-checklist.md` | Removed the stale hard-coded `0.5.0` version example. |
| `research/receipts/xcii461-docs-refresh.md` | This receipt. |

## 6. Verification

### 6.1 Receipt lint

```
$ python3 tools/receipt_lint.py
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 0 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0
```

### 6.2 Markdown links and named paths

A directory-relative check over `README.md`, `CHANGELOG.md`, `SOUNDNESS.md`, `research/CLAIMS.md`
and `research/release-checklist.md`, plus the receipt paths and bundle paths named in the new text:

```
README.md -> ok
CHANGELOG.md -> ok
SOUNDNESS.md -> ok
research/CLAIMS.md -> ok
research/release-checklist.md -> ok
```

### 6.3 Claim-authority range (supplementary)

The audit range is longer than the 11 commits recorded in `xcii459`; the current range also passes.

```
$ python3 tools/claim_range_check.py --since-tag
ok   06fa31229b14  T11.85: record the 0.5.1 crate digest and corrected README
ok   b0208a6906c9  T11.84: reconcile the tracker after the 0.5.1 release
ok   58f8a62f8107  T11.77.19: recognise the modular madd postcondition as a named form
ok   45c670ee430c  T11.84: reconcile the tracker after the modular madd parser intake
ok   bec6c5557fed  T11.83: bind evidence bundle artifacts to their anchors
ok   1762c0ef8d26  T11.77.23: name the n25519 conditional reduction residual
ok   425d62cc9406  T11.84: reconcile the tracker after the n25519 residual intake
ok   26134270f84b  T11.77.21: type the stored-limb carry recurrence
ok   b7cf6f7e0d5f  T11.77.22: assemble cmadd's sequential phases
ok   43174515c3bc  T11.84: reconcile the tracker after the sequential assembly intake
ok   a2c394eaac09  T11.83: bind commit claims to indexed evidence
ok   bd0bbaa091ef  T11.83.4: enforce claim authority in CI
ok   67a3d8fa17f3  T11.84: reconcile the tracker after the claim-authority intake
ok   c54731df07cd  T11.77.20: test a register-renamed madd sibling
ok   03a083b06a91  T11.84: reconcile the tracker after the sibling-transfer intake
ok   d03380822181  T11.77.26: order madd accumulator words by transport
ok   c919b0332fa1  T11.84: reconcile the tracker after the accumulator-order intake
ok   6bbc0e140510  T11.77.27: order the inner accumulator invariant
checked 18 commit(s) since v0.5.1
PASS
rc=0
```

### 6.4 Working tree

```
$ git --no-optional-locks status --short
M CHANGELOG.md
 M README.md
 M SOUNDNESS.md
 M research/CLAIMS.md
 M research/release-checklist.md
?? research/receipts/xcii461-docs-refresh.md
```

## 7. Acceptance mapping

- README and CHANGELOG reflect the new committed evidence (`xcii454`–`xcii460`): §2–§4.
- No unmeasured claim was added; every number is quoted from a receipt or the coverage summary:
  §1, §2, §6.
- No version bump, no source change: §5 and §6.4.
- `python3 tools/receipt_lint.py` exits 0: §6.1.
- All relative links and named paths resolve: §6.2.

## 8. Addendum — CHANGELOG lead sentence corrected

The first version of the `[Unreleased]` lead sentence read “No coverage count, proof,
kernel, frozen evidence or source file changed”. That was intended to scope the
*coverage* result but could be read as denying the source/kernel work recorded in
the same section. It now reads: the coverage count is unchanged at 256/898, and
the entries record the source, evidence and kernel work that landed after the
tag with each limit stated. No other document changed in this addendum.
