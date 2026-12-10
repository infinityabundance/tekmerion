# xcii459 — claim authority is mandatory in CI (T11.83.4)

- Repository: /mnt/1tb_kingston/Tekmerion
- Branch: staging, work on top of HEAD a2c394eaac09bd5369dadc2cc2cb98ea448ba723 (not committed by this task)
- base=a2c394eaac09bd5369dadc2cc2cb98ea448ba723 branch=staging remote=a2c394eaac09bd5369dadc2cc2cb98ea448ba723 worktree=dirty with T11.83.4 edits
- baseline tag: v0.5.1 = c64e3c1be1824272c37c548afa7ea87fec0c5d6b
- supersedes: []
- superseded_by: null

## Policy statement

Audit **every commit since the latest release tag matching `v*`** (found with
`git describe --tags --abbrev=0 --match 'v*'`). The baseline tag is the
published state; everything after it is enforced. There is **no grandfather
list** and **no silently skipped commit**: a merge subject with no claim word
passes naturally, and an unsupported claim in any commit fails the job. If no
`v*` tag exists, audit every commit reachable from `HEAD`.

The range auditor runs the shipped checker for each commit:

```
python3 tools/commit_subject_check.py --repo <root> --commit <rev>
```

so the decision is the same binding rule the local hook applies
(T11.83.1–.3); nothing in `tools/commit_subject_check.py` was changed here.

## Scope

This receipt covers **T11.83.4 only**. It adds:

- `tools/claim_range_check.py` — the offline, deterministic range auditor.
- `.github/workflows/ci.yml` — a new mandatory `claim-authority` job with
  `actions/checkout@v4` and `fetch-depth: 0`, Python 3.12, no Rust build, and no
  `continue-on-error`.
- `dev/test_claim_range.py` — a `unittest` that builds throwaway git
  repositories and runs the **shipped** auditor/checker.

It does not change evidence, admission records, proof artifacts, golden
answers, `TODO.md`, top-level `README.md`, or `CLAIMS.md`.

The auditor refuses a shallow clone (a truncated history would silently omit
commits) and tells the caller to use `fetch-depth: 0`.

## Commands and output (verbatim)

### 1. Byte-compile

Command:

```
python3 -m py_compile tools/claim_range_check.py
```

Output (exit 0): `compile ok` (from the chained shell; no Python diagnostics).

### 2. Current range `v0.5.1..HEAD`

Command:

```
python3 tools/claim_range_check.py --since-tag
```

Output (exit 0):

```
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
checked 11 commit(s) since v0.5.1
PASS
```

### 3. Unit tests

Command:

```
python3 -m unittest discover -s dev -p 'test_claim_range.py' -v
```

Output (exit 0):

```
test_benign_commit_passes (test_claim_range.ClaimRangeCheckTest.test_benign_commit_passes) ... ok
test_bound_checked_verdict_passes (test_claim_range.ClaimRangeCheckTest.test_bound_checked_verdict_passes) ... ok
test_range_boundary_excludes_pre_baseline_overclaim (test_claim_range.ClaimRangeCheckTest.test_range_boundary_excludes_pre_baseline_overclaim) ... ok
test_shallow_clone_is_refused (test_claim_range.ClaimRangeCheckTest.test_shallow_clone_is_refused) ... ok
test_unbound_close_is_refused (test_claim_range.ClaimRangeCheckTest.test_unbound_close_is_refused) ... ok

----------------------------------------------------------------------
Ran 5 tests in 0.487s

OK
```

The test covers the four required cases plus the shallow-clone refusal:

- (a) a benign subject passes (`T0: record the plan`);
- (b) a `close` subject with no bound evidence fails with
  `subject-claim-without-verdict`;
- (c) a commit with a correctly bound `CheckedVerdict`
  (`claim_evidence` + `claim_evidence_sha256` + `transition=checked` +
  `target=TEST_THM`) passes;
- (d) a range boundary at tag `v0.0.1` excludes a pre-baseline overclaim, while
  the same overclaim is refused when audited inside the range;
- a shallow clone is refused with exit 2 and the `fetch-depth: 0` message.

Each test runs the shipped `tools/claim_range_check.py`, which runs the shipped
`tools/commit_subject_check.py`.

### 4. Negative control — unsupported `close` subject

Setup and audit command (scratch repo `/tmp/claim-negative-control`; the tag is
`v0.0.1`, so only the `close` commit is in range):

```
rm -rf /tmp/claim-negative-control && mkdir -p /tmp/claim-negative-control && git -C /tmp/claim-negative-control init -q -b main && git -C /tmp/claim-negative-control config user.email t@example.invalid && git -C /tmp/claim-negative-control config user.name T && git -C /tmp/claim-negative-control config commit.gpgsign false && mkdir -p /tmp/claim-negative-control/.git/no-hooks && git -C /tmp/claim-negative-control config core.hooksPath /tmp/claim-negative-control/.git/no-hooks && printf 'x\n' > /tmp/claim-negative-control/base.txt && git -C /tmp/claim-negative-control add -A && git -C /tmp/claim-negative-control commit -q -m 'baseline' && git -C /tmp/claim-negative-control tag v0.0.1 && printf 'y\n' > /tmp/claim-negative-control/bad.txt && git -C /tmp/claim-negative-control add -A && git -C /tmp/claim-negative-control commit -q -m 'T0: close the widget' && python3 /mnt/1tb_kingston/Tekmerion/tools/claim_range_check.py --repo /tmp/claim-negative-control --since-tag
```

Output (exit 1):

```
FAIL 78ee1f121140  T0: close the widget
     REFUSED subject-claim-without-verdict words=close subject="T0: close the widget"
     a closure claim needs a receipt block: claim_evidence=<path> claim_evidence_sha256=<64 hex> transition=checked [target=...]
checked 1 commit(s) since v0.0.1
FAIL: 1 commit(s) refused: 78ee1f121140
```

The named refusal is `subject-claim-without-verdict`.

### 5. Shallow clone refusal

Command (clone of the negative-control repo, depth 1):

```
git clone -q --depth 1 file:///tmp/claim-negative-control /tmp/claim-shallow && python3 tools/claim_range_check.py --repo /tmp/claim-shallow --since-tag
```

Output (exit 2):

```
claim_range_check: refusing to audit a shallow clone: the commit range is incomplete.
  CI must check out full history: actions/checkout@v4 with fetch-depth: 0.
  Locally, run `git fetch --unshallow` (or `git fetch --deepen=<n>`) and retry.
```

### 6. No-tag fallback audits all reachable commits

Command (tag deleted in the scratch repo):

```
git -C /tmp/claim-negative-control tag -d v0.0.1 && python3 tools/claim_range_check.py --repo /tmp/claim-negative-control --since-tag
```

Output (exit 1):

```
Deleted tag 'v0.0.1' (was 49b481e)
ok   49b481e112d4  baseline
FAIL 78ee1f121140  T0: close the widget
     REFUSED subject-claim-without-verdict words=close subject="T0: close the widget"
     a closure claim needs a receipt block: claim_evidence=<path> claim_evidence_sha256=<64 hex> transition=checked [target=...]
checked 2 commit(s) (no release tag; audited all reachable commits)
FAIL: 1 commit(s) refused: 78ee1f121140
```

### 7. Working tree

Command:

```
git --no-optional-locks status --short
```

Output (exit 0):

```
 M .github/workflows/ci.yml
?? dev/test_claim_range.py
?? research/receipts/xcii459-claim-ci.md
?? tools/claim_range_check.py
```

## CI job

Added to `.github/workflows/ci.yml` under the existing `push` (staging, main)
and `pull_request` triggers:

```yaml
  claim-authority:
    name: Claim authority (range audit)
    runs-on: ubuntu-22.04
    timeout-minutes: 5

    steps:
      - name: Check out (full history and tags)
        uses: actions/checkout@v4
        with:
          fetch-depth: 0

      - name: Set up Python
        uses: actions/setup-python@v5
        with:
          python-version: "3.12"

      - name: Audit every post-baseline commit subject
        run: python3 tools/claim_range_check.py --since-tag

      - name: Range-auditor tests (throwaway git repos, offline)
        run: python3 -m unittest discover -s dev -p 'test_claim_range.py' -v
```

The job has no `continue-on-error`, needs no Rust build, and does not read
`TODO.md` or the tracker. The auditor itself is offline: it invokes only `git`
and the local Python interpreter.

## Acceptance checks performed

- CI runs the range auditor and fails on an unsupported claim in any
  post-baseline commit (negative control above, exit 1, `subject-claim-without-verdict`).
- The current `v0.5.1..HEAD` range passes (`checked 11 commit(s) since v0.5.1`,
  `PASS`).
- The negative control fails with a named refusal (`subject-claim-without-verdict`).
- No grandfather list and no skipped commit: `git rev-list --reverse
  v0.5.1..HEAD` yields the 11 audited commits, and the auditor iterates all of
  them.
- No evidence, admission record, proof artifact, golden answer, `TODO.md`,
  top-level `README.md`, or `CLAIMS.md` was changed.

## Honest boundary

- This work is uncommitted at the time of writing; `base` is the current HEAD
  (the parent of any commit that adds this receipt). No commit, push or tag was
  made by this task.
- CI cannot be executed from this offline host; the workflow YAML was parsed
  locally (`PyYAML` loads it and shows jobs
  `['claim-authority', 'tests', 'mutation', 'selftest', 'freeze']`) and the
  exact commands in the job were run locally above. The CI run itself is not
  claimed as observed.
- `tools/commit_subject_check.py` was not modified; the auditor is a thin
  range driver over its existing `--commit REV` mode.
