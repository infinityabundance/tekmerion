# reserve3 selector

`sealed_reserve3_select_reserve3` (native `src/bin/sealed_reserve3_select_reserve3.rs`,
`src/tools/sealed_reserve3_select.rs`; the Python prototype `select_reserve3.py`
is retired in `research/rust-port-deletions.json`) is the canonical future
reserve selector for T11.110.1 / XCII.684. **Future reserve selection must go
through the retained frozen oracle `tools/reserve_scope.py`.**
The selector refuses to rely on shape recognition alone: it evaluates every
active reserve row against `research/axis-a/reserve-shape-witnesses.json` and
only selects ids whose typed query shape has a valid kernel-checked witness on
an exposed target or private/dev-corpus routine of the same shape.

Historical `reserve1`/`reserve2` selectors are intentionally unmodified. After
XCII.716 (T11.114.2) the canonical witness table contains five valid private
same-shape witnesses: three `forward_montgomery_conversion` witnesses (ARM
widths 6 and 9; x86 width 6) and four `constant_multiply_mod` witnesses (ARM
and x86 widths 6 and 9).  The selector therefore reports five
`in_scope_ids_sorted` ids (three tomont and the two x86 cmul reserve ids) and,
within the cap of 4, selects the sorted first four (both ARM tomont ids and
both x86 cmul ids); `x86.bignum_tomont_p384` remains eligible in scope but is
not selected at the default cap.  This is a selection-only report: no reserve
id is spent, `targets.json` is not written, and no benchmark proof is read.
Any actual run still requires the anchored preregistration/preflight protocol.

```sh
target/debug/sealed_reserve3_select_reserve3
```
