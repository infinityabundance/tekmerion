# XCII.482-ERRATA — allowlist exception and scope record

- **Receipt corrected:** `research/receipts/xcii482-loop-identity-transfer.md`
- **Rule established:** a subagent that must edit a file outside its stated allowlist records the
  exception here, with the reason each out-of-scope edit was necessary, instead of leaving it only
  in a chat report.

## 1. The exception

The T11.88.6 brief allowed `src/tools/arith_derive/eliminate.rs` and `tests/tools_arith_derive.rs`.
The schedule generalisation also required two files outside that list:

| File | Change | Why it was necessary |
| --- | --- | --- |
| `src/tools/shape.rs` | `preserves_flags`; `test_register`/`test_step` scan past flag-preserving instructions to the real compare | The reordered variants put `mov r14,r15` (which does not write flags) between `cmp r10,rdi` and `jb`; the loop test was selected by adjacency, so the correct outer test was not found |
| `src/tools/arith_derive/sum.rs` | `preserves_flags`; `exit_predicate` scans past the same instructions to the bound compare | Same decoded fact is needed by the bound/exit certification; without it the nine variants stop at `NoIndexedStore`/`UncertifiedBound` |

Both changes are conservative: the `preserves_flags` list names only instructions that never write
the condition flags on x86-64 (`mov`, `movabs`, `movzx`, `movsx`, `movsxd`, `lea`, `nop`, `endbr64`,
`push`, `pop`, `pushq`, `popq`, `cmov*`). An unknown mnemonic stops the backward scan, so the
existing refusal is kept.

## 2. Effect and boundary

- The 41 previously emitting schedule answers stayed byte-identical.
- The nine previously refusing variants now emit; none of the nine kernel-closes, and the named
  residuals are in `xcii482`/`xcii483`.
- This is schedule generalisation within the madd family, not independent synthesis; coverage is
  unchanged.
- The duplicated `preserves_flags` logic is a known debt and is tracked as T11.89.16.

## 3. Process change

Future briefs widen the allowlist before the subagent edits, or the subagent records the exception
here before returning. A file change outside the allowlist without a recorded exception is a brief
defect, not a silent success.
