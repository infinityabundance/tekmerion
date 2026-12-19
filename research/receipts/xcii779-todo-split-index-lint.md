# XCII.779 — TODO split, milestone archives, generated index and 100 KB lint

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`; date: 2026-12-19
- Scope: T11.125.7 — split monolithic `TODO.md` into active open work, open
  backlog, finished archives, generated index, and size lint; patch dependent
  derived-report tools to resolve archived anchors.

## What changed

- `TODO.md` now contains only active open work (T11.118–T11.125); measured
  **54,214 bytes** on the final split (below the 100 KB limit).
- Finished work (`1,478` items) moved to `research/todo-archive/` by milestone
  group (68 files); each item carries an `Archive-record` line with a
  receipt/evidence link when one is named, otherwise an explicit
  `not recorded in original item` note; the original preamble is preserved as
  `research/todo-archive/00-original-preamble.md`.
- Older open items (`1,955`) preserved under `research/todo-open/` by milestone
  group (61 files), linked from `TODO.md`.
- Generated `research/todo-index.json` (2,051,440 bytes) and
  `research/todo-index.md` (1,219,537 bytes) map all 3,502 entries with `id`,
  `status`, `section`, `source`, `group`, acceptance presence and receipt paths.
- New tools: `tools/todo_split.py` (one-time migration),
  `tools/todo_index.py` (deterministic index + `--check`),
  `tools/todo_lint.py` (size/status/index/archive checks), plus
  `tests/test_todo_lint.py` (4 tests).
- Dependent tools updated to locate archived anchors:
  `research_dashboard.py` parses active + open backlog + archive for status/id
  resolution while keeping current-window intake summaries active-only;
  `performance_ambitions_report.py` and `lifecycle_perf_receipt.py` read
  `research/todo-archive/T11.116.md` for T11.116.17 / T11.116.15 targets.

## Verification

```text
$ python3 tools/todo_split.py
todo_split: active=70 active_bytes=55116 archive=1477 archive_groups=67 open_backlog=1955 open_groups=61

$ python3 tools/todo_index.py
todo_index: wrote research/todo-index.json (2051440 B) and research/todo-index.md (1219537 B); total=3502 open=2024 done=1478 active=70 open_backlog=1955 archive=1477

$ python3 tools/todo_lint.py
todo_lint: OK TODO.md=54214 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open

$ python3 -m pytest -q tests/test_todo_lint.py
4 passed in 0.02s

$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)

$ python3 tools/performance_ambitions_report.py --check
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap

$ python3 tools/lifecycle_perf_receipt.py --check
lifecycle_perf_receipt: check=ok runs=3 stages=10 json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md
```

After moving T11.125.7's own completed record to the archive, the final
`todo_lint` run reports the active size, freshness and archive record checks
all green; the index includes the archived item under `archive`.

No proof path or answer text was accessed, no historical receipt or OTS anchor
was modified, and all generated files are below 8,388,608 bytes.
