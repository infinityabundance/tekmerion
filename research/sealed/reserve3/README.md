# reserve3 selector

`select_reserve3.py` is the canonical future reserve selector for T11.110.1 /
XCII.684. **Future reserve selection must go through `tools/reserve_scope.py`.**
The selector refuses to rely on shape recognition alone: it evaluates every
active reserve row against `research/axis-a/reserve-shape-witnesses.json` and
only selects ids whose typed query shape has a valid kernel-checked witness on
an exposed target or private/dev-corpus routine of the same shape.

Historical `reserve1`/`reserve2` selectors are intentionally unmodified. No
`targets.json` is written while the selected list is empty; on the current
33-task active reserve `selected_task_ids` is empty, `spend_permitted` is false,
and no spend is made.

```
python3 research/sealed/reserve3/select_reserve3.py
```
