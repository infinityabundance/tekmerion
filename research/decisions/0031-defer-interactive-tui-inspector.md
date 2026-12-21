# 0031 — Defer a full interactive TUI execution inspector (P2)

- **Status:** Deferred (P2 decision; no new subsystem implemented)
- **Date:** 2026-12-21
- **Task:** T11.134.13 (CLI acceptance audit, priority item 4; relates to T11.130.15)
- **Decision record:** `research/decisions/0031-defer-interactive-tui-inspector.md`
- **Evidence basis:**
  - `research/receipts/t11_130-rust-cli-observability.md` §7
    (T11.130.4/T11.130.12: non-TUI CLI implemented; open TUI/collapsible
    tree/themes)
  - `research/receipts/t11_133_10-cli-scorecard.md` (visual refinement 90/100;
    automated terminal checks, no TUI requirement)
  - `research/receipts/t11_134_13-cli-acceptance-audit.md` (audit matrix and
    measurements)
  - Existing surfaces: `--presentation compact|detailed|interactive` for
    verify/check human output, `runs inspect|status|wait|events|explain|replay|compare`
    JSON/human output, the Unicode/ASCII critical-path tree, and the PTY /
    terminal-restoration tests in `tests/t11_133_3_presentation_progress.rs`
    and `tests/t11_133_10_cli_quality.rs`.

## Context

T11.134.13 asked whether an optional interactive execution inspector
(full-screen TUI) is required, or whether the existing CLI/JSON inspection
surface suffices. T11.130.15 separately lists an optional interactive TUI,
collapsible trees and themes.

## Decision

1. **Do not add a full-screen TUI inspector now.** The existing line-oriented
   human presentation, bounded interactive progress animation (TTY-adaptive,
   capped at 12 Hz, degrades cleanly in non-TTY/CI/reduced-motion), JSON/NDJSON
   inspection commands and Unicode/ASCII critical-path tree already answer the
   inspection questions without a new terminal/UI subsystem or dependency.
2. **Keep the core independent of presentation.** No terminal backend crate
   (`ratatui`/`crossterm` or equivalent) is added; the verdict path and event
   semantics remain unchanged, and non-TTY output remains deterministic with
   zero escape bytes.
3. **Revisit only if a concrete requirement appears**, for example:
   - users need live multi-run navigation or collapsible execution-tree
     interaction that cannot be served by `runs inspect|explain|status|events`
     and the existing critical-path tree;
   - an interactive inspector can be implemented as an optional TTY-only path
     without changing verdicts, JSON contracts, non-TTY determinism or the
     dependency/trust boundary;
   - PTY tests can prove terminal restoration, bounded refresh and clean
     fallback for every interactive mode.
   T11.130.15 remains the tracked place for that optional work.

## Consequences

- No TUI subsystem, theme engine or collapsible-tree renderer is introduced by
  T11.134.13; the deferred decision is recorded here and in the audit receipt.
- Existing interactive rendering/PTY tests continue to cover the bounded
  presentation behavior that is implemented.
