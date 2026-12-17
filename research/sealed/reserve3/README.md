# reserve3 selector

`select_reserve3.py` is the canonical future reserve selector for T11.110.1 /
XCII.684. **Future reserve selection must go through `tools/reserve_scope.py`.**
The selector refuses to rely on shape recognition alone: it evaluates every
active reserve row against `research/axis-a/reserve-shape-witnesses.json` and
only selects ids whose typed query shape has a valid kernel-checked witness on
an exposed target or private/dev-corpus routine of the same shape.

Historical `reserve1`/`reserve2` selectors are intentionally unmodified. After
XCII.715 (T11.114.1) the canonical witness table contains three valid private
`forward_montgomery_conversion` witnesses (ARM widths 6 and 9; x86 width 6), so
the selector now reports the three tomont reserve ids in
`selected_task_ids` (within the cap of 4). This is a selection-only report: no
reserve id is spent, `targets.json` is not written, and no benchmark proof is
read. Any actual run still requires the anchored preregistration/preflight
protocol.

```
python3 research/sealed/reserve3/select_reserve3.py
```
