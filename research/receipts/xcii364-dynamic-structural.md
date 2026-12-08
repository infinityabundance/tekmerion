# XCII.364 — measured conclusion-based (structural) dispatch

**Status:** measured, scoped. Supersedes the *unmeasured* "ceiling 108 (42.35%)" reading of
XCII.354/356 with a **measured** re-emission under the current code and a runtime marker as
evidence. It is **not** a full 255-task text-keyed-site-disabled run.

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `62ca9bc`.

## 1. What was measured

`src/tools/emit.rs` selects four dispatches from the parsed `Conclusion` (never the `op`
token): doubling, Montgomery, mod-conditional-subtract, and mul/sqr. The mul/sqr dispatch
includes the four Karatsuba recognisers (`karatsuba`, `karatsuba_adk`, `karatsuba_mul`,
`karatsuba_mul_adk`), the reduced product/square (`modmul`), and the schoolbook column sum
(ARM and x86). A fifth pre-existing structural dispatch (byte-order) is unchanged and was
already in the static 40.

A single helper was added and called at each branch **only when the structural path is
actually taken**:

```rust
fn emit_route_selection(class: &str) {
    println!("ROUTE_SELECTION basis=conclusion class={class}");
}
```

Call sites (post-change line numbers in `src/tools/emit.rs`):

| class | ARM markers | x86 markers |
| --- | --- | --- |
| `doubling` | 27951 | 29431 |
| `montgomery` | 27812 | 29366 |
| `mod-condsub` | 27769 | 29313 |
| `mul-sqr` | 27858, 27887, 27892, 27897, 27902, 27907 | 29395 |

No answer text, route record, or refusal was changed; the marker is an additional `stdout`
line. The change is 24 inserted lines and 1 replaced line (the ARM Montgomery `Ok(plan) => plan,`
arm became a block so the marker prints only on success). Diff:

```
 src/tools/emit.rs | 25 ++++++++++++++++++++++++-
 1 file changed, 24 insertions(+), 1 deletion(-)
```

## 2. Build (under the cap)

`free -g` before the run: `Mem: total 125, used 26, free 85, available 99` (well above 3× the
8G cap).

Command and verbatim result:

```
$ tools/cap.sh 8G -- cargo build --offline --bin emit --bin emit_x86
Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.55s
cap.sh: group=2712132 rc=0 sampled_group_peak_rss_kb=1553100 max_process_vmhwm_kb=1583120
```

Built emitter digests:

```
4aced30c996ebcb803f9279c449c9466c9ee8f68d2d67dc0663547893c064821  target/debug/emit
1a0f65116d61a5d8e01aa07651088005eaf8cf39a6667a6e72d981a7ba68ef20  target/debug/emit_x86
```

## 3. Sweep

The existing `.bench/xcii349/sweep.py` (git-ignored) was extended to capture each task's
`stdout`/`stderr` and to record the marker classes. It runs the 255 `official_accepted` rows of
`research/axis-a/coverage.csv`. Command and verbatim summary (full per-task output in
`.bench/xcii349/sweep-run.txt`, per-task stdout in `.bench/xcii349/sweep.json`):

```
$ tools/cap.sh --timeout 1800 8G -- python3 .bench/xcii349/sweep.py
tasks=255 emitted=248 not_emitted=7
  arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT: rc=1 malformed ACCSTEPS_TAC BIGNUM_MONTMUL_P384_ALT_EXEC: no numeric '(lo--hi)' accumulate range
  arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT: rc=1 malformed ACCSTEPS_TAC BIGNUM_MONTMUL_P384_ALT_EXEC: no numeric '(lo--hi)' accumulate range
  arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT: rc=1 malformed ACCSTEPS_TAC BIGNUM_MONTSQR_P384_ALT_EXEC: no numeric '(lo--hi)' accumulate range
  x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT: rc=1 unrecognised ACCSTEPS_TAC execution constant ""
  x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT: rc=1 unrecognised ACCSTEPS_TAC execution constant ""
  x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT: rc=1 malformed ACCSTEPS_TAC BIGNUM_MONTMUL_P521_ALT_EXEC: no numeric '(lo--hi)' simulation interval after the accumulate set
  x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT: rc=1 malformed ACCSTEPS_TAC BIGNUM_MONTSQR_P521_ALT_EXEC: no numeric '(lo--hi)' simulation interval after the accumulate set
marker_tasks=68 marker_tasks_with_answer=61 marker_tasks_without_answer=7
marker_total=68
marker_class doubling=12
marker_class montgomery=22
marker_class mod-condsub=8
marker_class mul-sqr=26
cap.sh: group=2724449 rc=0 sampled_group_peak_rss_kb=211004 max_process_vmhwm_kb=189304
```

Notes:

- **`marker_tasks=68`**: every task whose emission printed a `ROUTE_SELECTION basis=conclusion`
  line. Each such task printed exactly one marker.
- **`marker_tasks_with_answer=61`**: 12 doubling + 15 Montgomery + 8 mod-condsub + 26 mul-sqr
  produced an answer and a marker.
- **`marker_tasks_without_answer=7`**: the seven Montgomery `_alt` refusals above. They select the
  conclusion-based Montgomery recogniser (the marker fires) and then the tactic builder refuses on
  a pre-existing `ACCSTEPS_TAC` range-parse defect; no answer is emitted. Their **route selection**
  is structural; the label records selection, not a current emitted answer.
- The 46 non-Montgomery marker tasks are 12 doubling + 8 mod-condsub + 26 mul-sqr (all emitted).

Per-class marker counts (all marker tasks):

| class | marker tasks | of which answered |
| --- | ---: | ---: |
| doubling | 12 | 12 |
| montgomery | 22 | 15 |
| mod-condsub | 8 | 8 |
| mul-sqr | 26 | 26 |
| **total** | **68** | **61** |

The 68 marker tasks are exactly the converted set the ceiling counted (all 68 were `text-keyed`
before this change); no other accepted task printed a marker.

## 4. Answer comparison (no accepted answer changed)

Compared the sweep's `answer_sha256` for the 248 emitted tasks against the committed
`research/axis-a/current-emission.csv`:

```
emitted=248
vs current-emission emitted_sha256: match=248 mismatch=0
vs current-emission audit_sha256:  match=211 mismatch=37
```

- **248 / 248 emitted answers are byte-identical to the recorded `emitted_sha256`. Zero answer
  changes.** The 37 `audit_sha256` differences are the rows the committed table already marks
  `matches=no` (pre-existing supersession; not introduced here).
- The 7 refusals are pre-existing: the committed `current-emission.csv` has 248 rows and the same
  7 tasks are absent, so the emitted set is unchanged.

## 5. Reclassification (`research/axis-a/structural-baseline.csv`)

Exactly the 68 tasks that printed a marker were changed from `text-keyed` to `structural`; each
got the new decisive site/receipt (the conclusion guard + predicate + the marker line) and a
reason naming the conclusion-based guard. No task that failed to print a marker was reclassified.
All other lines were left byte-for-byte unchanged.

```
changed rows 68 of 68
final classes {'text-keyed': 147, 'structural': 108} total 255
```

| class | before | after |
| --- | ---: | ---: |
| structural | 40 | **108** |
| text-keyed | 215 | **147** |
| unknown | 0 | 0 |
| **total** | 255 | 255 |

`108 / 255 = 42.35%`. The measured total is **108**, matching `40 + 68`, because all 68 expected
converted tasks printed the marker (the 7 builder refusals still select the conclusion-based
route).

## 6. Claims and README

`research/CLAIMS.md` (section "Structural dispatch…" and the metric-table row) and `README.md`
(paragraph "Structural dispatch, beside coverage") now state the **measured** 108 / 255 (42.35%)
with 147 text-keyed, the per-class marker counts, and the scope: measured for the four converted
dispatches only, not a 255-task text-keyed-site-disabled run.

## 7. Honest scope

- **Converted / measured:** doubling, Montgomery, mod-conditional-subtract, and mul/sqr
  (schoolbook, reduced product/square, and the four Karatsuba recognisers) select from
  `spec.conclusion` and now emit `ROUTE_SELECTION basis=conclusion`. 68 tasks exercised this.
- **Not disabled / not measured:** the remaining **147** accepted tasks still take a text-keyed
  decision site (benchmark name, `op` token, or register spelling). This work did **not** disable
  those sites, and did **not** re-emit a "structural-only" 255-task corpus. The byte-order
  dispatch was already structural in the static 40 and was not part of this conversion.
- **Refusals:** the 7 Montgomery `_alt` refusals are pre-existing `ACCSTEPS_TAC` parse failures,
  not caused by the marker. They are counted as structural *selection* only; they contribute no
  emitted answer.
- **`current-emission.csv` binding refreshed (follow-up):** the answer content was never
  invalidated (248/248 emitted answers unchanged), but the marker build changed the emitter
  binary digests, so the recorded `emitter_sha256` was stale (recorded `a808ed89…`/`517319dc…`;
  pre-change binary `3bef1d09…`/`7b7fbc07…`; marker build `4aced30c…`/`1a0f6511…`). The table was
  regenerated with the repo's actual generator `.bench/xcii349/make_census.py` (measuring the
  current binaries and HEAD `62ca9bc`), giving 248 rows, `matches=yes 211 / no 37`, and the new
  digests; `python3 tools/evidence_dimensions.py` then reports
  `currently_reproducible yes=211 no=37 unknown=7` and `certificate=211/255`, with no answer
  changed. See §8.


## 8. Binding refresh (follow-up)

The answers are unchanged (248/248), but the marker rebuild changed the emitter binary digests,
so `current-emission.csv` was regenerated with the repo's actual generator (measured, not
hardcoded):

```
$ python3 .bench/xcii349/make_census.py
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/current-emission.csv rows=248 yes=211 no=37
compiler_revision 62ca9bc59edbef2a63fa244f01f2b9654af1f1e2
emitter_sha256 arm 4aced30c996ebcb803f9279c449c9466c9ee8f68d2d67dc0663547893c064821
emitter_sha256 x86 1a0f65116d61a5d8e01aa07651088005eaf8cf39a6667a6e72d981a7ba68ef20
```

`python3 tools/evidence_dimensions.py` (full summary):

```
rows 255
current_emission_rows 248
historically_accepted: yes=255 no=0 unknown=0
valid_proof: yes=255 no=0 unknown=0
currently_reproducible: yes=211 no=37 unknown=7
dependency_closed: yes=255 no=0 unknown=0
artifact_bound: yes=255 no=0 unknown=0
independently_constructed: yes=0 no=44 unknown=211
statement_bound: yes=254 no=0 unknown=1
revoked: yes=0 no=255 unknown=0
currently_admissible: yes=254 no=0 unknown=1
evidence_key: available=0 unavailable=255
evidence_key_admitted 0 refused 255
bindings: statement=254/255 executable=255/255 certificate=211/255 semantics=255/255 dependencies=255/255 target_manifest=255/255 engine=0/255 kernel=0/255 ledger=255/255 transcript=255/255
```

This matches the expected `currently_reproducible yes=211/no=37/unknown=7` and
`certificate=211/255`. `evidence_key` remains `0/255` (engine and kernel are unrecorded at
adjudication) and `independently_constructed` remains `0/44/211`, both honestly unchanged. The 7
`unknown` are the seven tasks that currently refuse to re-emit (absent from the 248-row table).
The regenerated `evidence-dimensions.csv` and `evidence-keys.csv` are byte-identical to the
committed versions.

`python3 tools/current_evidence.py --self-test` ends `self-test ok: 56 cases`;
`python3 tools/evidence_dimensions.py --self-test` ends `self-test ok: 27 cases`.
