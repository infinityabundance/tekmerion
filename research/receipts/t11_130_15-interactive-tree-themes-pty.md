# T11.130.15 — Optional interactive TUI, collapsible trees, themes and PTY tests (receipt)

- **Task:** T11.130.15 (P1) — bounded optional interactive dashboard/TUI (or documented non-TUI CLI decision), collapsible execution-tree rendering, theme selection, and PTY automation tests for terminal restoration/refresh; keep core independent and semantics-preserving.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base `2a30f5943199a0929640fd58c1b92b14bf3e253e`.
- **Language/authority:** native Rust, JSON and Markdown only. No new crate dependency (no TUI/terminal crate); no `.py` file created, edited, renamed or deleted; no network; no new trusted verdict path; core/verdict independent of presentation. Protected paths were never opened; `research/axis-a/proof-consultations.jsonl` remains 0 lines.
- **Decision reconciliation:** `research/decisions/0031-defer-interactive-tui-inspector.md` defers a full-screen TUI/new terminal dependency (`ratatui`/`crossterm`). This task honors that decision: no full-screen TUI or alternate-screen mode is added; the "document non-TUI CLI as decision" branch is satisfied by decision 0031. The bounded non-TUI parts of the item — collapsible tree rendering, theme selection, and PTY automation tests — are implemented here.
- **Measurements:** `research/receipts/t11_130_15-measurements/` (all changed/added blobs are below 8,388,608 bytes; see `blob-sizes.txt` / `blob-sizes-check.txt`).

## 1. Files changed / added

Modified:
- `src/tools/observability.rs` — added presentation-only `Theme` (`default`, `monochrome`, `high-contrast`) with `parse`/`as_str`/`description`/`from_env` (unknown `TEKMERION_THEME` fails closed with an error message); `paint_with_theme` maps the existing ANSI palette to high-contrast bold/bright codes and suppresses styling for monochrome; `RenderOptions` carries `theme`; `RenderOptions::detect_for` now forces color off whenever output is non-TTY, CI or `NO_COLOR` (even under `--color always`); `with_theme` applies a theme and re-enforces the non-TTY/CI/`NO_COLOR` zero-escape gate; existing human styling calls use `paint_with_theme`.
- `src/tools/flight_recorder.rs` — added `MAX_TREE_DEPTH = 8`, `TreeView` (`expanded` default, `compact`, `collapsed`) and `TreeRenderOptions` (`ascii`, `view`, `max_depth` clamped 1..=8, `theme`, `color`, optional explicit `width` for deterministic bounds); `render_critical_path_tree_with` renders the existing critical-path JSON with bounded collapse/expand, exact hidden-state counts (`established`, `pending`, `active`, `other`, `blocking`), explicit reasons (`--tree compact`, `--tree collapsed`, `--tree-depth N`, `node budget reached`), and `notable hidden: <id> [state]` naming salient hidden nodes past an explicit depth limit; `render_critical_path_tree` keeps its old signature and default behavior. `render_status_human_opts_with`, `render_wait_human_opts_with`, `render_explain_human_opts_with` accept `TreeRenderOptions`; existing `*_human_opts` wrappers remain.
- `src/tools/verify.rs` — `VerifyOptions` carries `theme`; human inspect/critical-path rendering accepts `TreeRenderOptions` (`render_inspect_human_with_options`); `render_inspect_human`/`render_inspect_human_with_ascii` keep prior signatures and delegate.
- `src/bin/tekmerion.rs` — global flags `--theme default|monochrome|high-contrast`, `--tree expanded|compact|collapsed`, `--tree-depth <1..8>`/`--tree-expand <1..8>` (plus `--flag=value` forms); theme precedence explicit flag > `TEKMERION_THEME` > `default`; invalid/conflicting values fail closed as structured `invalid-input`; help text and `GLOBAL_FLAGS` updated; `verify`/`runs resume` pass the resolved theme; `runs status|wait|explain|inspect` use `ResolvedCommon::tree_render_options()` (color only on a TTY, never in CI/`NO_COLOR`/monochrome); structured JSON errors are now emitted for `resolve_common` failures when `--format json|--json` was supplied (via `error_format_hint`).
- `src/tools/cli_contract.rs` — AI-contract flag entries and per-command support-matrix entries for `--theme`, `--tree`, `--tree-depth`/`--tree-expand`.
- `src/tools/cli_discovery.rs` — help/options/notes and bash/zsh/fish completion candidates for the new flags.
- `src/tools/cli_config.rs` — `TEKMERION_THEME` declared in env diagnostics.
- `src/tools/config.rs` — `TEKMERION_THEME` added to `ENV_VARS` and `ALL_ENV_VARS` (and the test `sample()` map). Note: the `config.rs` unit tests have pre-existing stale fixtures unrelated to this task (see §7 gaps).
- `src/tools/cli_quality.rs`, `tests/t11_133_3_presentation_progress.rs` — `RenderOptions` literals include `theme: Theme::Default`.

Added:
- `tests/t11_130_15_tree_themes_pty.rs` — native Rust tests (see §6).
- `research/receipts/t11_130_15-measurements/**` — raw demo outputs, PTY logs, test log and checks.
- `research/receipts/t11_130_15-interactive-tree-themes-pty.md` — this receipt.

No schema JSON changed and no `port_inventory --write` regeneration was needed (`schema_conformance` and `port_inventory --check` remain green).

## 2. Collapsible execution/critical-path tree interface and semantics

Human-presentation-only flags (accepted globally; affect human critical-path trees in `runs explain|status|wait|inspect` and `verify`/`inspect` human output; JSON/NDJSON/verdicts never change):

| Flag | Values | Meaning |
|---|---|---|
| `--tree` | `expanded` (default), `compact`, `collapsed` | `expanded`: full bounded tree. `compact`: collapse established-only subtrees whose whole subtree is established and non-blocking. `collapsed`: collapse non-salient subtrees; any node that is blocking, active, or in a state other than `established`/`pending` (for example error/obstructed/unknown) stays visible. |
| `--tree-depth <1..8>` / `--tree-expand <1..8>` | integer 1..=8 (clamped in the Rust API; invalid CLI values fail closed with exit 2) | Keep nodes up to the given depth below the root; deeper nodes are summarized with exact hidden counts and, when salient, named via `notable hidden: <id> [state]` (blocking nodes show `[BLOCKING <state>]`). |

Hidden-count and honesty rules:
- Every collapsed summary states the exact total and per-state counts of hidden nodes: `[collapsed] N hidden node(s) (established=.. pending=.. active=.. other=.. blocking=..) [reason]`. Adjacent hidden subtrees with the same reason are merged, and their counts are summed exactly.
- `compact`/`collapsed` never silently hide blocking/active/error/unknown nodes: blocking and active nodes remain visible; the only way a salient node falls into a summary is an explicit `--tree-depth` cutoff, where it is counted (`active`/`other`/`blocking`) and the first salient hidden node is named in the summary. A blocking hidden node's state string carries the `BLOCKING` prefix.
- The node budget remains `MAX_CRITICAL_PATH_NODES = 128`; overflow emits a summary with the exact remaining counts and `[node budget reached]` rather than an unqualified ellipsis.
- Ordering follows the existing deterministic node-array order; output is line-capped to `COLUMNS`/terminal width (clamped 20..240) and ASCII mode uses only `` `- ``/`|-` connectors.
- Non-TTY/NO_COLOR/CI output has zero escape bytes; color styling is enabled only for a TTY with color enabled and a styling theme; themes style only tree markers/`[collapsed]`, never labels, states, counts or verdict text.

## 3. Theme interface, precedence and compatibility

- `--theme default|monochrome|high-contrast` (global) and `TEKMERION_THEME`; precedence: explicit `--theme` > `TEKMERION_THEME` > `default`.
- `default` keeps the existing ANSI palette when color is enabled. `high-contrast` maps existing codes to bold/bright codes (`31→1;91`, `32→1;92`, `33→1;93`, `35→1;95`, `36→1;96`, `2→1;37`, and the corresponding tree marker codes). `monochrome` suppresses all ANSI styling.
- Non-TTY, CI and `NO_COLOR` emit zero escape sequences for every theme, including `--color always`; this gate is enforced both in `RenderOptions::detect_for`/`with_theme` and in `ResolvedCommon::tree_render_options`.
- Unknown values (`--theme bogus`, conflicting repeated `--theme`, `--tree bogus`, `--tree-depth 0|9`, `--tree-expand x`, `TEKMERION_THEME=bogus`) fail closed with structured `invalid-input` diagnostics (exit code 2). An explicit valid `--theme` overrides an invalid `TEKMERION_THEME`.
- Themes never change verdicts, JSON/NDJSON bytes, semantic report lines or tree text after ANSI stripping. Existing default output/tests are unchanged.

## 4. Demo outputs and measurements (actual commands)

All raw outputs are under `research/receipts/t11_130_15-measurements/`. The state fixture was created with:

```text
target/debug/tekmerion verify tests/fixtures/native/add_comm_8.cert --state-dir /tmp/t11-130-15-demo/state --recompute --presentation compact --format human --quiet --color never
target/debug/tekmerion verify tests/fixtures/native/add_comm_8.cert --state-dir /tmp/t11-130-15-demo/state --recompute --presentation detailed --format human --quiet --color never
target/debug/tekmerion verify /tmp/t11-130-15-demo/badcert/truncated.cert --state-dir /tmp/t11-130-15-demo/badstate --json --quiet   # exit 6, inconclusive
```

Key actual outputs (full files in the measurements directory):
- `verify-compact.txt` (1144 bytes), `verify-detailed.txt` (4069 bytes); both contain `verdict: verified` and zero ESC bytes (`escape-counts.txt`).
- `tree-expanded.txt`: 10 root children visible (`target:` plus 9 `checker stage ...` nodes), `blocking dependency: none`.
- `tree-compact.txt` / `tree-collapsed.txt`: `[collapsed] 10 hidden node(s) (established=10 pending=0 active=0 other=0 blocking=0) [collapsed by --tree compact|collapsed]`; zero hidden/visible nodes are misreported.
- `tree-collapsed-blocking.txt` (inconclusive bad-certificate run): 2 hidden established nodes and 7 hidden pending nodes are summarized; the blocking node stays visible: `[BLOCKING pending] checker stage parse` and `blocking dependency: stage:parse`.
- `tree-depth-1-blocking.txt`: the flat real tree is at depth 1 so all nodes remain visible; the explicit depth cutoff/`notable hidden` behavior is exercised by the synthetic tree test (`t11_130_15_tree_collapse_expand_honesty_theme_and_bounds`).
- `tree-ascii-collapsed.txt`: ASCII connectors (`` `- ``), no box-drawing characters; `tree-narrow-40.txt` shows `COLUMNS=40` truncation with `...`.
- `tree-theme-high-contrast-nontty.txt`: generated with `--theme high-contrast --color always` on a non-TTY; **0 ESC bytes**.
- PTY logs via util-linux `script` (`pty-*.txt`): `pty-verify-interactive-high-contrast.txt` has high-contrast SGR and terminal restoration; `pty-verify-monochrome.txt` 0 ESC; `pty-nocolor.txt` 0 ESC; `pty-tree-high-contrast.txt` and `pty-tree-env-high-contrast-flag-default.txt` show the high-contrast palette vs default `[32m` palette with explicit `--theme default` overriding `TEKMERION_THEME=high-contrast`; `pty-tree-monochrome.txt` 0 ESC; `pty-narrow-ascii-interactive.txt` and `pty-tree-ascii-narrow.txt` show narrow/ASCII fallback.
- `escape-counts.txt` records the actual ESC-byte counts per file (0 for every non-TTY file and for monochrome/NO_COLOR PTY logs; nonzero only for styled TTY runs).
- `invalid-*.stdout.txt` / `invalid-*.stderr.txt`: structured `invalid-input` errors for `--tree bogus`, `--tree-depth 0`, `--tree-depth 9`, `--tree-expand x`, `--theme bogus`, conflicting `--theme`, and `TEKMERION_THEME=bogus` (including JSON stdout when `--format json` is passed). The tests assert exit code 2 for each.

## 5. Tests (actual counts)

Command saved in `tests.log` (all listed integration suites, 4G cap; available 17126 MiB at preflight):

```text
tools/cap.sh --timeout 900 4G -- env CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --test t11_130_15_tree_themes_pty --test t11_133_3_presentation_progress --test t11_133_10_cli_quality --test t11_133_1_cli_discovery --test t11_133_4_ai_contract --test t11_130_observability --test t11_134_8_hardening_schema_lifecycle --test t11_133_8_flight_recorder --test t11_134_reuse_safety
```

Actual results (`tests.log`, rc=0):
- `t11_130_15_tree_themes_pty`: 3 passed, 0 failed
- `t11_130_observability`: 12 passed, 0 failed
- `t11_133_10_cli_quality`: 6 passed, 0 failed
- `t11_133_1_cli_discovery`: 8 passed, 0 failed
- `t11_133_3_presentation_progress`: 7 passed, 0 failed
- `t11_133_4_ai_contract`: 5 passed, 0 failed
- `t11_133_8_flight_recorder`: 5 passed, 0 failed
- `t11_134_8_hardening_schema_lifecycle`: 7 passed, 0 failed
- `t11_134_reuse_safety`: 5 passed, 0 failed
- **Total: 58 passed, 0 failed, 0 ignored.**

## 6. New test suite (`tests/t11_130_15_tree_themes_pty.rs`)

1. `t11_130_15_tree_collapse_expand_honesty_theme_and_bounds` — synthetic critical-path tree: expanded default keeps all nodes; compact collapses only established-only subtrees with exact `established/pending/active/other/blocking` counts; collapsed hides non-salient subtrees but keeps active/blocking/error nodes visible; depth 1 summarizes hidden nodes and names salient hidden nodes (`notable hidden: b1 [active]`); ASCII/narrow bounds; themes style markers only and strip to identical text; monochrome/color-off zero ESC; node budget caps at `MAX_CRITICAL_PATH_NODES` with exact remaining counts; unavailable path degrades honestly.
2. `t11_130_15_cli_tree_theme_flags_semantics_and_error_paths` — real verified run: `runs explain --critical-path --json` bytes are identical across tree/theme/depth flags and verdict stays `verified`; human expanded/compact/collapsed exact hidden counts and unchanged non-tree semantics; non-TTY zero ESC for all themes with/without `NO_COLOR` and `--color always`; invalid flag/env cases fail closed with structured `invalid-input` (exit 2); blocking bad-certificate run keeps `[BLOCKING pending] checker stage parse` visible under collapse; help/capabilities/completion surfaces list the flags; broken-pipe safety with new flags.
3. `t11_130_15_pty_interactive_tree_themes_restoration_resize_and_signals` — real PTY (libc `posix_openpt`/`grantpt`/`unlockpt`/`TIOCSWINSZ`): interactive high-contrast animation/report, terminal line restored with newline, no alternate screen/panic, bounded output; monochrome and `NO_COLOR` on a TTY emit zero ESC; env vs flag theme precedence; tree collapse/theme on PTY; narrow/ASCII fallback; mid-run `TIOCSWINSZ` resize; SIGINT and SIGTERM exit 7 with restored newline and no orphan; inconclusive error outcome and invalid-input on PTY restore cleanly.

## 7. Resources, builds and repository checks

- Caps/resource discipline: preflight refused 6G/5G at times when available memory was 14–16 GiB (3× rule); a 4G full build failed inside `rustc`/archive mapping (`memory allocation of 37748752 bytes failed`, then `2097152 bytes failed`; archive `failed to map object file: Cannot allocate memory`) even with `CARGO_INCREMENTAL=0`; the successful build used the largest cap permitted by the then-measured available memory (`MemAvailable: 18585348 kB`, 3× allows 5600M):
  ```text
  tools/cap.sh --timeout 900 5600M -- env CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build -j1 --offline --bin tekmerion
  Finished `dev` profile [unoptimized] target(s) in 53.71s
  cap.sh: group=1996537 rc=0 sampled_group_peak_rss_kb=4084328 max_process_vmhwm_kb=4119000 elapsed_s=53.771
  ```
- `free -g` (`free-g.txt`): `Mem: 125 total, 108 used, 16 free, 1 shared, 3 buff/cache, 17 available`; `MemAvailable: 18091028 kB` recorded at check time. Disk stayed above 3 GB free (28G available on the project volume).
- Schema conformance (`schema-conformance.txt`, `schema-conformance.json`): `schema_conformance: ok (50 schema(s), breaking=0, additive=0)`; JSON `ok: true`, `breaking_changes: 0`, `schema_count: 50`. No schema changed, baseline not regenerated.
- Port inventory (`port-inventory-check.txt`): `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516321 markdown_bytes=50998`.
- No `.py` changed (`python-files-status.txt`): `git status --porcelain -- '*.py'` prints nothing (count 0).
- Protected consultation ledger (`proof-consultations-lines.txt`): 0 lines in `research/axis-a/proof-consultations.jsonl`.
- Receipt lint before this receipt (`receipt-lint-before.txt`): `receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`; after writing this receipt (`receipt-lint-after.txt`): `receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`.
- Blob sizes (`blob-sizes.txt`, `blob-sizes-check.txt`): all changed/added files including this receipt are below 8,388,608 bytes.
- `git status --porcelain` for the task is recorded in `git-status-porcelain.txt` (only the task's changed/added files; no unrelated paths).

Honest gaps / notes:
- `cargo test --lib config::` was also attempted (`config-unit-tests.log`, 3 passed, 5 failed). Those failures are pre-existing stale fixtures unrelated to this task: the test `sample()` omits `TEKMERION_ASCII` (and other declared variables) even at the base commit, and `declared_binary_vars_match_the_source` finds pre-existing `src/` `TEKMERION_*` names not in `ENV_VARS` (for example `TEKMERION_ADJUDICATOR`, `TEKMERION_BIN`, `TEKMERION_CAP_LEDGER`). This task only added `TEKMERION_THEME` to both declaration lists and the test sample; the required integration suites above are all green.
- The real fixture critical-path tree is flat at depth 1, so the real-run demo of `--tree-depth 1` shows no cutoff; the depth cutoff, notable-hidden naming, and node-budget summaries are exercised by the synthetic test in §6.
- Full-screen TUI remains deferred per decision 0031; no alternate-screen UI (`\x1b[?1049`), no new terminal dependency, and no new verdict path were added.
- No commit, push, amend, branch switch or branch creation was performed; acceptance "pushed/mirrored" is left to the orchestrator.
