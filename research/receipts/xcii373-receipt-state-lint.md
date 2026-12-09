# XCII.373 — receipt-state lint, OpenTimestamps upgrade, and the checker inventory

Tasks: T11.64.10 (receipt-state lint), T11.64.4 (OpenTimestamps upgrade), and
T11.64.11 (checker inventory).

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`. HEAD at start: `ca05010` ("T11.64.5b: accept the whole-body
  Go specification dialect in the emitter").
- `supersedes: []`
- `superseded_by: null`
- Constraints honoured: no change to `src/tools/emit.rs` or any engine source;
  `research/sealed/**`, `research/axis-a/**`, `research/CLAIMS.md`,
  `research/specs/go-addmulvvw-statement.txt` and
  `research/specs/go-addmulvvw-statement-r2.txt` are untouched; `tools/cap.sh`,
  `tools/montredc_check.ml` and every target's own `proofs/<base>.ml` are
  untouched. No branch was created and `main` was not touched.

## 1. T11.64.10 — stop the repository-state line misreporting at its source

### The tool

`tools/receipt_lint.py` scans `research/receipts/*.md` and exits non-zero when a
receipt carries a hand-typed repository-state claim that the repository
contradicts:

- a hand-typed `head=<sha>` or `worktree=<clean|dirty>` line that is not the
  canonical four-field output of `tools/receipt_state.sh`;
- a flat negative commit claim in a receipt that also offers commit evidence (a
  commit SHA or `git add`);
- a path called not-in-version-control that `git ls-files` now tracks.

The canonical four-field line, fenced command output, `--untracked-files`
arguments, explicitly historical descriptions ("at diff time", "appears as
untracked once committed", ...), creation descriptions ("new", "additions",
"written") and receipts carrying an appended correction are exempt. The lint is
offline; its only external input is `git ls-files`. The rule and the exemption
list are in the module docstring.

Wiring: `tests/receipt_lint.rs` drives the script on synthetic ledgers (a
hand-typed negative claim is `REFUSED`; the canonical line, fenced output and a
file with no commit evidence are accepted) and runs it on the committed ledger.
`tools/receipt_lint.py --self-test` carries the same nine cases in Python.

### The audit

Run of the lint before the corrections:

```
$ python3 tools/receipt_lint.py
REFUSED receipts/xcii184-representation.md
  213: [no-commit-claim] - No commit or push was made; the orchestrator owns git.
REFUSED receipts/xcii259-semantic-ordering.md
  204: [untracked-but-tracked:tests/xcii259_semantic_ordering.rs] `tests/xcii259_semantic_ordering.rs` (untracked).
REFUSED receipts/xcii267-carry-graph.md
  7: [no-commit-claim] first-write order as the fallback. No commit or push.
REFUSED receipts/xcii364-coefficient-parameters.md
  9: [no-commit-claim] No commit or push was made. `TODO.md` and `research/axis-a/**` were not touched.
  233: [no-commit-claim] No commit or push was performed.
REFUSED receipts/xcii365-go-addmulvvw-concrete-gate.md
  8: [no-commit-claim] No branch created. **No commit or push was made** (task instruction; see §9).
  323: [no-commit-claim] **No commit or push was made.** `git --no-pager diff --stat` is reported in the run
receipt_lint: 2 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
receipt_lint: 5 offender(s), 2 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

So **before: 5 uncorrected offenders**; with the 2 receipts that already carry a
correction, **7 receipts in total had misstated repository state**. That is the
seven the task names. The run after the corrections:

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
```

**After: 0 offenders, 7 corrected receipts.**

### Corrected receipts

Each correction is an append-only section (`## Repository-state correction`),
marked `<!-- receipt-state-lint: corrected -->`; no historical line was edited or
removed.

| Receipt | Earlier claim | Correct state (from `git log` / `git ls-files`) |
|---------|---------------|--------------------------------------------------|
| `research/receipts/xcii184-representation.md` | flat negative commit claim | tracked; added in `8282e7c` with `src/tools/arith_derive/construct.rs`, `mod.rs`, `remainder.rs`, `tests/xcii184_representation.rs` |
| `research/receipts/xcii259-semantic-ordering.md` | `tests/xcii259_semantic_ordering.rs` called not-in-version-control | tracked; added in `33e0264`, the same commit that added the receipt |
| `research/receipts/xcii267-carry-graph.md` | flat negative commit claim | tracked; added in `a07c264` with `src/tools/derive.rs`, `src/tools/emit.rs`, `TODO.md` |
| `research/receipts/xcii364-coefficient-parameters.md` | two flat negative commit claims | tracked; added in `6909b4a` with the `arith_derive` coefficient changes and tests |
| `research/receipts/xcii365-go-addmulvvw-concrete-gate.md` | the `.ots` called not-in-version-control; flat negative commit claims | `.ots` tracked; added in `8b97647` with the gate, runner, freeze hook, log and receipt |
| `research/receipts/xcii364-go-assembly.md` | already corrected in-receipt ("were true when written") | no edit; acknowledged by the lint |
| `research/receipts/xcii364-mont-discovery.md` | already corrected in-receipt ("were true when written") | no edit; acknowledged by the lint |

## 2. T11.64.4 — OpenTimestamps upgrade

The client was not installed; system `pip` is externally managed, so
`opentimestamps-client 0.8.0` was installed into an isolated venv
(`.bench/ots-venv`, git-ignored). `ots upgrade` produced one Bitcoin path
(`BitcoinBlockHeaderAttestation(979360)`, merkle root
`8b15a15d8bd3b95684c368532e5954b565c006b29b7e0d3c083536656090fb6b`). Full
`ots verify` could not run on this host because there is no Bitcoin node
(`~/.bitcoin/.cookie` absent); `ots --no-bitcoin verify` prints the manual check,
and two public explorers independently return the same merkle root for block
979360 with the block in the best chain. The upgraded file
(`sha256 4ef6f89d…`, 1981 bytes) is committed by this task. The verbatim command
output is appended to `research/receipts/xcii365-go-addmulvvw-concrete-gate.md`.

## 3. T11.64.11 — checker inventory

`research/CHECKERS.md` lists **26 numbered checkers**: **21 controlled** (a test
or command feeds the known-wrong input and asserts the refusal), **4 untested**
(a control exists but needs the stamped HOL Light image or a full `cargo package`
build; the command is recorded), and **1 fail-open** (`conservation_check.ml` has
no parametric wrong input). The fail-open section also names `tools/lab_doctor.sh`
(a diagnostic with no fixture). `tests/checker_controls.rs` adds the one control
that had no cheap test — strict evidence admission with a substituted
certificate — and guards the inventory: every `path::test` reference in
`CHECKERS.md` must still resolve to a `fn`, so a renamed control breaks
`cargo test`.

## 4. Validation (actual output)

See the run transcript in the task report. The decisive commands were
`python3 tools/receipt_lint.py` (above), `python3 tools/evidence_dimensions.py
--self-test` (72 cases), `python3 tools/current_evidence.py --self-test` (75
cases), `tools/sealed_guard.sh --self-test` (3 cases), and `cargo test` for
`receipt_lint`, `checker_controls` and the cited controls. All passed.

## 5. Repository state

HEAD at start was `ca05010` on `staging`. The task commit carries this receipt,
`tools/receipt_lint.py`, `tests/receipt_lint.rs`, `tests/checker_controls.rs`,
`research/CHECKERS.md`, the upgraded `.ots`, and the appended corrections. Its
SHA is reported in the task report; no hand-typed state line is asserted here.
