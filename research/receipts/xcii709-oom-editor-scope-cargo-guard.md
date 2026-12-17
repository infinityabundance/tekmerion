# XCII.709 — OOM editor scoping and interactive cargo guard (T11.113.1)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **supersedes:** []
- **superseded_by:** null
- **Scope:** Implement the T11.113.1 review fix for the 2026-12-16 21:17 UTC OOM
  incident: exclude large generated trees from Zed file scanning and from the
  Rust language server, and install a tracked drop-in `cargo` wrapper plus
  interactive shell guard. No proof, kernel, HOL Light or cargo build/test was
  run; no proof-tree content was accessed or chmod-ed; no coverage/ledger counts
  were changed.

## 1. Incident context (cited, not rewritten)

The incident is recorded verbatim in
`research/receipts/xcii698-oom-incident-and-guard.md` (XCII.698). That receipt
records the kernel OOM at 2026-12-16 21:17:33 UTC:

- `Out of memory: Killed process 176401 (zed-editor) total-vm:270982912kB,
  anon-rss:60069832kB, ...`
- systemd: `app-dev.zed.Zed@70f21ebfdd9e49c0a23cc071664a7daf.service: ... 87.4G
  memory peak, 120.2G memory swap peak.`
- `research/receipts/xcii698-oom-incident-and-guard.md` §2 also records the
  honest uncertainty: the kernel selected `zed-editor` (largest RSS) as the
  victim; the uncapped cargo/rustc processes were a contributing pressure factor
  and lacked the cap/ledger guard, while the editor's large RSS was the immediate
  victim selected by the kernel.

This receipt does not restate or alter those findings; it applies the editor
scoping and cargo-guard fix requested by the review.

## 2. Zed configuration research (exact setting names cited)

Fetched 2026-12-17:

- <https://zed.dev/docs/configuring-zed> — **File Scan Exclusions**:
  - Setting: `file_scan_exclusions`
  - Description (verbatim): "Exclude files matching these glob patterns from
    file scans, file searches, and the project file tree. Takes precedence over
    `file_scan_inclusions`."
  - Default includes `**/.git`, `**/.svn`, `**/.hg`, `**/.DS_Store`, etc.
  - Extension syntax (verbatim): "Use `"..."` to add patterns without repeating
    Zed's defaults. In project settings, it extends the user or parent
    configuration value. Omit `"..."` to replace the inherited list."
  - **LSP** section: "To override configuration for a language server, add an
    entry for that language server's name to the `lsp` value." and "Some options
    are passed via `initialization_options` to the language server." The docs
    show the `"lsp": { "rust-analyzer": { "initialization_options": { ... } } }`
    form.
- <https://rust-analyzer.github.io/book/configuration.html> — fetched
  configuration reference:
  - `rust-analyzer.files.exclude`, Default `[]` — "List of files to ignore.
    These paths (file/directories) will be ignored by rust-analyzer. They are
    relative to the workspace root, and globs are not supported. You may also
    need to add the folders to Code's `files.watcherExclude`."
  - The current configuration page lists `files.exclude`; it does not list a
    `files.excludeDirs` option. The Zed `initialization_options` key used here
    is therefore `{"files": {"exclude": [...]}}`.

Zed project settings live in `.zed/settings.json` (JSONC). The live user
settings file is `~/.config/zed/settings.json`; because a running Zed process was
present and project settings can be subject to worktree trust, the same top-level
keys were applied to both the tracked project file and the user file.

## 3. Large generated trees under the repository

Command (directory metadata/sizes only; no proof content opened):

```text
$ du -sh .bench target .git research/evidence research/axis-a/observations research/sealed/artifacts research/receipts research/experiments research/dev-corpus research/fixtures dev tests tools src 2>/dev/null
297G    .bench
67G     target
270M    .git
156M    research/evidence
141M    research/axis-a/observations
54M     research/sealed/artifacts
26M     research/receipts
11M     research/experiments
3.6M    research/dev-corpus
2.4M    research/fixtures
17M     dev
15M     tests
5.4M    tools
8.7M    src
```

```text
$ find . -path ./.bench -prune -o -path ./target -prune -o -path ./.git -prune -o \( -name '__pycache__' -o -name 'node_modules' -o -name '.pytest_cache' \) -print 2>/dev/null | sort
./dev/failure_store/__pycache__
./.pytest_cache
./research/dev-corpus/mont/__pycache__
./research/experiments/xcii464/__pycache__
./research/experiments/xcii548/__pycache__
./research/experiments/xcii666/__pycache__
./research/experiments/xcii678/__pycache__
./research/experiments/xcii704/__pycache__
./research/sealed/reserve3/__pycache__
./tests/__pycache__
./tools/__pycache__

$ printf 'tracked .bench: '; git ls-files .bench | wc -l
tracked .bench: 0
$ printf 'tracked target: '; git ls-files target | wc -l
tracked target: 0
$ printf 'tracked sealed artifacts: '; git ls-files research/sealed/artifacts | wc -l
tracked sealed artifacts: 33
$ printf 'tracked research/evidence: '; git ls-files research/evidence | wc -l
tracked research/evidence: 18
$ printf 'tracked research/axis-a/observations: '; git ls-files research/axis-a/observations | wc -l
tracked research/axis-a/observations: 3193
```

The 33/18/3193 tracked entries remain in git; exclusions only hide them from
Zed's scan/search/tree and rust-analyzer's indexing.

## 4. Zed configuration applied

### 4.1 Tracked project config: `.zed/settings.json` (new, strict JSON, 931 B)

```json
{
  "file_scan_exclusions": [
    "**/.bench",
    "**/.bench/**",
    "**/target",
    "**/target/**",
    "**/.git",
    "**/.git/**",
    "**/research/sealed/artifacts",
    "**/research/sealed/artifacts/**",
    "**/research/evidence",
    "**/research/evidence/**",
    "**/research/axis-a/observations",
    "**/research/axis-a/observations/**",
    "**/__pycache__",
    "**/__pycache__/**",
    "**/.pytest_cache",
    "**/.pytest_cache/**",
    "**/node_modules",
    "**/node_modules/**",
    "..."
  ],
  "lsp": {
    "rust-analyzer": {
      "initialization_options": {
        "files": {
          "exclude": [
            ".bench",
            "target",
            ".git",
            "research/sealed/artifacts",
            "research/evidence",
            "research/axis-a/observations",
            "__pycache__",
            ".pytest_cache",
            "node_modules"
          ]
        }
      }
    }
  }
}
```

Validation:

```text
$ python3 -m json.tool .zed/settings.json >/dev/null && echo 'python3 -m json.tool .zed/settings.json: OK'
python3 -m json.tool .zed/settings.json: OK
```

### 4.2 Live user config: `~/.config/zed/settings.json`

- Backup made first, mode preserved:
  `~/.config/zed/settings.json.bak.xcii709-20261217T063301Z`
  (mode `600`, 5260 B, sha256
  `584be6c2afa5b8500b8c79b7b2f905213b2419c26ef838ee967db7aaac032c82`).
- The existing file is JSONC (comments, trailing commas, duplicate keys) and
  was edited by inserting the same top-level `file_scan_exclusions` and `lsp`
  keys after the opening brace; existing theme/agent/tool-permission text was
  preserved byte-for-byte.
- Result: mode `600`, 6188 B, sha256
  `314795d4a67b5f30a0e53fbe4c870ee11bd7f799e7b302b5d47dcfa770f9a28a`.
- Validation used the JSON5/JSONC parser (strict `json.tool` does not accept
  the file's existing comments/trailing commas):

```text
$ python3 - <<'PY'
import json5
d=json5.load(open('/home/one/.config/zed/settings.json', encoding='utf-8'))
print('json5.load user settings keys:', list(d.keys()))
print('user file_scan_exclusions:', len(d['file_scan_exclusions']), 'patterns')
print('user rust-analyzer files.exclude:', d['lsp']['rust-analyzer']['initialization_options']['files']['exclude'])
PY
json5.load user settings keys: ['file_scan_exclusions', 'lsp', 'theme', 'proxy', 'agent', 'edit_predictions', 'language_models', 'context_servers']
user file_scan_exclusions: 19 patterns
user rust-analyzer files.exclude: ['.bench', 'target', '.git', 'research/sealed/artifacts', 'research/evidence', 'research/axis-a/observations', '__pycache__', '.pytest_cache', 'node_modules']
```

Note: the pre-existing user JSONC already contained duplicate top-level keys
and an apparently misplaced nesting around `language_models`; that pre-existing
structure was not rewritten here (to avoid destroying theme/agent/tool
permissions), and the new keys parse as top-level keys. A running Zed process
was observed (pid 111561 and language-server children, including
`rust-analyzer-2`, `basedpyright`, `ruff`, `bash-language-server` and
`json-language-server`); the GUI was not launched, killed or restarted. Zed
watches/reloads settings, and `file_scan_exclusions` triggers a worktree rescan,
but rust-analyzer `initialization_options` requires a rust-analyzer/Zed restart
to take effect. Other language servers' own excluded-path settings were not
invented; `file_scan_exclusions` covers Zed's scan/search/tree, and
rust-analyzer is configured via its documented `files.exclude`.

## 5. Cargo guard files and installed shell alias

### 5.1 Tracked files

- `tools/cap_cargo_direct.sh` (new, mode `755`): drop-in cargo wrapper. It
  validates `TEKMERION_CARGO_TIMEOUT` (default `1200`) and
  `TEKMERION_CARGO_CAP` (default `6G`), removes any inherited `cargo` function,
  and executes
  `tools/cap_cargo.sh --timeout "$timeout" "$mem" -- cargo "$@"`.
  `TEKMERION_CAP_CARGO_HELPER` is a test/override hook; the default helper is
  `$here/cap_cargo.sh` (by path, so no PATH alias recursion).
- `tools/cargo_guard.sh` (new, mode `644`, POSIX shell sourceable): defines a
  non-exported `cargo()` function that invokes
  `/mnt/1tb_kingston/Tekmerion/tools/cap_cargo_direct.sh "$@"` when executable.
- `tests/test_cargo_guard.py` (new, mode `644`): fixture-only tests with a fake
  `cap_cargo.sh`; no real cargo is run.

### 5.2 Shell rc installation

Backups (mode preserved) before append:

```text
/home/one/.bashrc.bak.xcii709-20261217T063301Z
/home/one/.zshrc.bak.xcii709-20261217T063301Z
/home/one/.profile.bak.xcii709-20261217T063301Z
```

Appended interactive-only blocks:

`~/.bashrc` (the file already returns early when non-interactive):

```sh
# Tekmerion cargo guard (T11.113.1): interactive cargo goes through tools/cap_cargo_direct.sh
if [ -x /mnt/1tb_kingston/Tekmerion/tools/cap_cargo_direct.sh ]; then
  . /mnt/1tb_kingston/Tekmerion/tools/cargo_guard.sh
fi
```

`~/.zshrc` and `~/.profile`:

```sh
# Tekmerion cargo guard (T11.113.1): interactive cargo goes through tools/cap_cargo_direct.sh
case $- in
  *i*)
    if [ -x /mnt/1tb_kingston/Tekmerion/tools/cap_cargo_direct.sh ]; then
      . /mnt/1tb_kingston/Tekmerion/tools/cargo_guard.sh
    fi
    ;;
esac
```

Resulting rc sha256:

```text
3fece13695f77f366895b0b62566d80931cd42007e00ec3e1b04d99e58ff7b30  ~/.bashrc
7e0b5cdda0e3b4a3522abc3a5e55d5ed5eeeccd365c2c369d3ab3a8e681d0ef8  ~/.zshrc
0a72e2ea4cd8759ac3d37a4d79a37fa387af14fc947245f46b9180dabdd03cc6  ~/.profile
```

Syntax and interactive checks:

```text
$ bash -n ~/.bashrc && echo 'bashrc bash -n OK'
bashrc bash -n OK
$ zsh -n ~/.zshrc && echo 'zshrc zsh -n OK'
zshrc zsh -n OK
$ sh -n ~/.profile && echo 'profile sh -n OK'
profile sh -n OK
$ bash -n ~/.profile && echo 'profile bash -n OK'
profile bash -n OK
$ zsh -n ~/.profile && echo 'profile zsh -n OK'
profile zsh -n OK
$ bash -ic 'type cargo'
cargo is a function
cargo ()
{
    /mnt/1tb_kingston/Tekmerion/tools/cap_cargo_direct.sh "$@"
}
$ zsh -ic 'type cargo'
cargo is a shell function from /mnt/1tb_kingston/Tekmerion/tools/cargo_guard.sh
$ sh -lic 'type cargo'
cargo is a function
cargo ()
{
    /mnt/1tb_kingston/Tekmerion/tools/cap_cargo_direct.sh "$@"
}
$ bash -c 'type -t cargo'
file
$ sh -c 'type cargo'
cargo is /home/one/.cargo/bin/cargo
```

(The existing `~/.local/bin/env`-missing warning from the shells' pre-existing
lines is unrelated and left untouched.) A fake-helper interactive invocation
verified the installed rc path and argument preservation:

```text
$ bash -ic 'export TEKMERION_CAP_CARGO_HELPER=/tmp/xcii709_fake_cap_cargo.sh; cargo test --offline --test "spaced name"'
$ cat /tmp/xcii709_fake_argv.json
["--timeout", "1200", "6G", "--", "cargo", "test", "--offline", "--test", "spaced name"]

$ zsh -ic 'export TEKMERION_CAP_CARGO_HELPER=/tmp/xcii709_zsh_fake.sh; cargo build --release'
$ cat /tmp/xcii709_zsh_argv.txt
--timeout
1200
6G
--
cargo
build
--release
```

## 6. Tests and validation outputs

Focused tests (fake helper; 7 tests) under cap; full Python suite under cap with
ledger `.bench/xcii709/sessions.jsonl` (git-ignored):

```text
$ cap.sh preflight and suite (full log .bench/xcii709/unittest_full.log):
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          35          67           0          21          90
Swap:            125          33          91
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii709/sessions.jsonl tools/cap.sh --timeout 900 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
...
Ran 165 tests in 18.357s

OK
cap.sh: group=1281296 rc=0 sampled_group_peak_rss_kb=191428 max_process_vmhwm_kb=234500 elapsed_s=18.417

$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 300 6G -- python3 -m unittest tests.test_cargo_guard -v
test_env_overrides_timeout_and_cap ... ok
test_exit_status_is_propagated ... ok
test_guard_defines_cargo_function_delegating_to_direct_wrapper ... ok
test_invalid_inputs_refuse_without_launch ... ok
test_no_recursion_with_exported_cargo_function ... ok
test_project_zed_settings_exclude_large_trees_and_rust_analyzer_dirs ... ok
test_translates_plain_cargo_arguments ... ok
----------------------------------------------------------------------
Ran 7 tests in 0.085s

OK
cap.sh: group=1287965 rc=0 sampled_group_peak_rss_kb=20216 max_process_vmhwm_kb=20216 elapsed_s=0.127
```

Ledger records:

```text
{"elapsed_s":18.417,"epoch_s":1797489243,"group":1281296,"max_process_vmhwm_kb":234500,"rc":0,"sampled_group_peak_rss_kb":191428}
{"elapsed_s":0.127,"epoch_s":1797489253,"group":1287965,"max_process_vmhwm_kb":20216,"rc":0,"sampled_group_peak_rss_kb":20216}
```

The wrapper's recursion/translation tests assert:

- default translation: `--timeout 1200 6G -- cargo <args>` with arguments
  preserved verbatim (including spaces);
- env overrides: `TEKMERION_CARGO_TIMEOUT=300 TEKMERION_CARGO_CAP=12G` ->
  `--timeout 300 12G -- cargo ...`;
- invalid timeout/cap or missing helper exit `2` without launching the helper;
- helper exit status is propagated;
- a bash-exported `cargo` function does not reach the helper and is not called;
- sourcing `tools/cargo_guard.sh` defines a `cargo` function (type `function`)
  that delegates to the direct wrapper.

## 7. Worktree summary

Pre-commit status/diff summary (receipt not yet added when this list was taken;
the final staged/commit record is below):

```text
$ git --no-optional-locks status --short
?? .zed/
?? tests/test_cargo_guard.py
?? tools/cap_cargo_direct.sh
?? tools/cargo_guard.sh

$ wc -c .zed/settings.json tools/cap_cargo_direct.sh tools/cargo_guard.sh tests/test_cargo_guard.py
  931 .zed/settings.json
 2147 tools/cap_cargo_direct.sh
  711 tools/cargo_guard.sh
 9018 tests/test_cargo_guard.py
12807 total
```

## 8. Honesty and limits

- Zed `file_scan_exclusions` removes matching paths from Zed's file scans,
  file searches and project tree; it is not a kernel/memory sandbox and does not
  cap the editor's memory. rust-analyzer's `files.exclude` is documented as
  relative workspace-root paths with no glob support; this change configures
  those paths. Other language servers observed in the running Zed process
  (`basedpyright`, `ruff`, `bash-language-server`, `json-language-server`) were
  not given invented per-server exclusion keys; their own file watching is not
  controlled by this setting.
- The running Zed instance must restart rust-analyzer (or Zed) for
  `initialization_options` to apply; `file_scan_exclusions` is a Zed setting
  and triggers a worktree rescan on reload. No GUI was launched or killed.
- The shell `cargo` guard applies only to interactive shells that source the
  updated rc files; non-interactive scripts, make/cargo subprocesses,
  rust-analyzer and direct `/home/one/.cargo/bin/cargo` invocations still
  resolve the real cargo. The wrapper calls `tools/cap_cargo.sh` by path and
  never invokes `cargo` through PATH, so the interactive function cannot
  recurse. Environment overrides of the timeout/cap are explicitly allowed and
  are not a sandbox; `tools/cap.sh` remains an advisory per-process RLIMIT_AS +
  timeout + lock guard, not a cgroup.
- No proof, kernel, HOL Light or cargo build/test was run. No proof-tree path
  was read or chmod-ed; no coverage/evidence ledger count was changed; no HF
  push was attempted.

## 9. Lint, dashboard and derived-output checks

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint rc=0

$ python3 tools/research_dashboard.py --check   # initially failed DRIFT after TODO intake change
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
dashboard rc=0

$ python3 tools/marginal_cost.py --check   # before committing this receipt; refresh follows the receipt commit
marginal_cost: accepted=279/898 windows=9 measured_receipts=37 measured_kernel_sessions=2317 measured_elapsed_s=99402.560 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
marginal rc=0
```

The dashboard was regenerated (`python3 tools/research_dashboard.py`) to reflect
the T11.113 TODO intake and the completed T11.113.1 item; the derived changes
are `research/DASHBOARD.md` and `research/dashboard.json` (CLAIMS unchanged).
As in prior receipt commits, the marginal-cost derived outputs are refreshed in
a separate commit after this receipt is committed, because `marginal_cost.py`
reads committed blobs only.

## 10. Repository state (generated before commit)

```text
$ sh tools/receipt_state.sh
base=94b1af104caee7b6324691143e83803ac3c0b9a6 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=2 elapsed_s=18.544 max_session_s=18.417 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
