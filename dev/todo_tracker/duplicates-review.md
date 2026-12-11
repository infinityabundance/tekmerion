# Duplicate review — every duplicate identifier

Recorded duplicate identifiers: 49.  Reviewed: 48.  Unreviewed: 1.

| Verdict | Count |
|---|---:|
| distinct | 46 |
| duplicate | 2 |
| unreviewed | 1 |

A `duplicate` verdict is a justified collapse: the canonical id remains
authoritative and this occurrence is only a pointer.  A `distinct` verdict
re-opens the occurrence as its own requirement under a stable derived id;
the id is based on the re-used identifier plus the section slug, so ordinary
reordering does not change it.  No collapse happens without a rationale.

| Duplicate ID | Base ID | Verdict | Final ID | Rationale |
|---|---|---|---|---|
| `A1#2` | `A1` | distinct | `A1@arms` | Id re-used in a different section (line 659 vs base line 26); text differs (similarity 0.05), so this is a distinct requirement, not a copy. |
| `C1#2` | `C1` | distinct | `C1@wall-1-c-sat-close-the-arithmetic-with-certified-sat-not-tem` | Id re-used in a different section (line 788 vs base line 101); text differs (similarity 0.04), so this is a distinct requirement, not a copy. |
| `C2#2` | `C2` | distinct | `C2@wall-1-c-sat-close-the-arithmetic-with-certified-sat-not-tem` | Id re-used in a different section (line 797 vs base line 108); text differs (similarity 0.04), so this is a distinct requirement, not a copy. |
| `C3#2` | `C3` | distinct | `C3@wall-1-c-sat-close-the-arithmetic-with-certified-sat-not-tem` | Id re-used in a different section (line 801 vs base line 119); text differs (similarity 0.05), so this is a distinct requirement, not a copy. |
| `C4#2` | `C4` | distinct | `C4@wall-1-c-sat-close-the-arithmetic-with-certified-sat-not-tem` | Id re-used in a different section (line 804 vs base line 132); text differs (similarity 0.07), so this is a distinct requirement, not a copy. |
| `D1#2` | `D1` | distinct | `D1@defects-and-protocol-from-review` | Id re-used in a different section (line 842 vs base line 146); text differs (similarity 0.06), so this is a distinct requirement, not a copy. |
| `D2#2` | `D2` | distinct | `D2@defects-and-protocol-from-review` | Id re-used in a different section (line 846 vs base line 155); text differs (similarity 0.02), so this is a distinct requirement, not a copy. |
| `D3#2` | `D3` | distinct | `D3@defects-and-protocol-from-review` | Id re-used in a different section (line 849 vs base line 163); text differs (similarity 0.05), so this is a distinct requirement, not a copy. |
| `D4#2` | `D4` | distinct | `D4@defects-and-protocol-from-review` | Id re-used in a different section (line 852 vs base line 168); text differs (similarity 0.01), so this is a distinct requirement, not a copy. |
| `D5#2` | `D5` | distinct | `D5@defects-and-protocol-from-review` | Id re-used in a different section (line 854 vs base line 176); text differs (similarity 0.07), so this is a distinct requirement, not a copy. |
| `F4#2` | `F4` | distinct | `F4@ledger-corrections-from-external-review` | Id re-used in a different section (line 581 vs base line 214); text differs (similarity 0.07), so this is a distinct requirement, not a copy. |
| `G1#2` | `G1` | distinct | `G1@t7-14-milestone-gates-0-5-review-s-execution-programme` | Id re-used in a different section (line 10856 vs base line 225); text differs (similarity 0.07), so this is a distinct requirement, not a copy. |
| `G2#2` | `G2` | distinct | `G2@t7-14-milestone-gates-0-5-review-s-execution-programme` | Id re-used in a different section (line 10858 vs base line 229); text differs (similarity 0.06), so this is a distinct requirement, not a copy. |
| `G3#2` | `G3` | distinct | `G3@t7-14-milestone-gates-0-5-review-s-execution-programme` | Id re-used in a different section (line 10861 vs base line 234); text differs (similarity 0.05), so this is a distinct requirement, not a copy. |
| `LX.2.3c#2` | `LX.2.3c` | distinct | `LX.2.3c@lx-2-p1-the-root-pruned-holtrace-comparison` | Id re-used in a different section (line 8239 vs base line 4092); text differs (similarity 0.05), so this is a distinct requirement, not a copy. |
| `P0#2` | `P0` | distinct | `P0@xxxiii-5-priorities-the-review-s-table-made-executable` | Id re-used in a different section (line 6618 vs base line 2583); text differs (similarity 0.07), so this is a distinct requirement, not a copy. |
| `P0#3` | `P0` | distinct | `P0@xxxiv-2-priorities-merged-executable` | Id re-used in a different section (line 6689 vs base line 2583); text differs (similarity 0.07), so this is a distinct requirement, not a copy. |
| `P1#2` | `P1` | distinct | `P1@xii-p-immediate-engineering-mandate-p0-p7` | Id re-used in a different section (line 2586 vs base line 543); text differs (similarity 0.05), so this is a distinct requirement, not a copy. |
| `P1#3` | `P1` | distinct | `P1@xxxiii-5-priorities-the-review-s-table-made-executable` | Id re-used in a different section (line 6619 vs base line 543); text differs (similarity 0.06), so this is a distinct requirement, not a copy. |
| `P1#4` | `P1` | distinct | `P1@xxxiv-2-priorities-merged-executable` | Id re-used in a different section (line 6693 vs base line 543); text differs (similarity 0.05), so this is a distinct requirement, not a copy. |
| `P2#2` | `P2` | distinct | `P2@xii-p-immediate-engineering-mandate-p0-p7` | Id re-used in a different section (line 2587 vs base line 549); text differs (similarity 0.05), so this is a distinct requirement, not a copy. |
| `P2#3` | `P2` | distinct | `P2@xxxiii-5-priorities-the-review-s-table-made-executable` | Id re-used in a different section (line 6620 vs base line 549); text differs (similarity 0.05), so this is a distinct requirement, not a copy. |
| `P2#4` | `P2` | distinct | `P2@xxxiv-2-priorities-merged-executable` | Id re-used in a different section (line 6702 vs base line 549); text differs (similarity 0.07), so this is a distinct requirement, not a copy. |
| `P3#2` | `P3` | distinct | `P3@xii-p-immediate-engineering-mandate-p0-p7` | Id re-used in a different section (line 2589 vs base line 555); text differs (similarity 0.05), so this is a distinct requirement, not a copy. |
| `P3#3` | `P3` | distinct | `P3@xxxiii-5-priorities-the-review-s-table-made-executable` | Id re-used in a different section (line 6621 vs base line 555); text differs (similarity 0.04), so this is a distinct requirement, not a copy. |
| `P3#4` | `P3` | distinct | `P3@xxxiv-2-priorities-merged-executable` | Id re-used in a different section (line 6704 vs base line 555); text differs (similarity 0.08), so this is a distinct requirement, not a copy. |
| `P4#2` | `P4` | distinct | `P4@xii-p-immediate-engineering-mandate-p0-p7` | Id re-used in a different section (line 2591 vs base line 560); text differs (similarity 0.05), so this is a distinct requirement, not a copy. |
| `P4#3` | `P4` | distinct | `P4@xxxiii-5-priorities-the-review-s-table-made-executable` | Id re-used in a different section (line 6623 vs base line 560); text differs (similarity 0.06), so this is a distinct requirement, not a copy. |
| `P4#4` | `P4` | distinct | `P4@xxxiv-2-priorities-merged-executable` | Id re-used in a different section (line 6706 vs base line 560); text differs (similarity 0.08), so this is a distinct requirement, not a copy. |
| `P5#2` | `P5` | distinct | `P5@xii-p-immediate-engineering-mandate-p0-p7` | Id re-used in a different section (line 2593 vs base line 566); text differs (similarity 0.08), so this is a distinct requirement, not a copy. |
| `P5#3` | `P5` | distinct | `P5@xxxiii-5-priorities-the-review-s-table-made-executable` | Id re-used in a different section (line 6624 vs base line 566); text differs (similarity 0.06), so this is a distinct requirement, not a copy. |
| `P5#4` | `P5` | distinct | `P5@xxxiv-2-priorities-merged-executable` | Id re-used in a different section (line 6707 vs base line 566); text differs (similarity 0.07), so this is a distinct requirement, not a copy. |
| `P6#2` | `P6` | distinct | `P6@xxxiii-5-priorities-the-review-s-table-made-executable` | Id re-used in a different section (line 6626 vs base line 2594); text differs (similarity 0.41), so this is a distinct requirement, not a copy. |
| `P6#3` | `P6` | distinct | `P6@xxxiv-2-priorities-merged-executable` | Id re-used in a different section (line 6709 vs base line 2594); text differs (similarity 0.35), so this is a distinct requirement, not a copy. |
| `P7#2` | `P7` | distinct | `P7@xxxiv-2-priorities-merged-executable` | Id re-used in a different section (line 6710 vs base line 2595); text differs (similarity 0.43), so this is a distinct requirement, not a copy. |
| `RV.49#2` | `RV.49` | distinct | `RV.49@lxxxix-2026-12-01-finish-rv-49-then-measure-generalisation` | Id re-used in a different section (line 9410 vs base line 9271); text differs (similarity 0.06), so this is a distinct requirement, not a copy. |
| `RV.50#2` | `RV.50` | distinct | `RV.50@lxxxix-2026-12-01-finish-rv-49-then-measure-generalisation` | Id re-used in a different section (line 9418 vs base line 9279); text differs (similarity 0.10), so this is a distinct requirement, not a copy. |
| `T11.89.26#2` | `T11.89.26` | duplicate | `T11.89.26#2` | Same requirement stated twice across two intakes (T11.89 intake line and T11.90 intake line); the T11.90 occurrence carries the verdict (XCII.521), so this occurrence is a pointer. |
| `T11.90.16#2` | `T11.90.16` | unreviewed | `T11.90.16#2` | no recorded decision; kept as duplicate pending review |
| `T11.90.8#2` | `T11.90.8` | duplicate | `T11.90.8` | Identical duplicate inserted by an edit; removed, canonical T11.90.8 retained. |
| `TELOS.032#2` | `TELOS.032` | distinct | `TELOS.032@telos-v-research-integrity-coverage-proof-economy` | Same section and re-used id; text differs (similarity 0.08) and records a different requirement/state, so collapsing would lose distinct work. |
| `V8.18#2` | `V8.18` | distinct | `V8.18@r4-reference-route-across-the-family-2026-11-23` | Id re-used in a different section (line 1193 vs base line 1118); text differs (similarity 0.10), so this is a distinct requirement, not a copy. |
| `V8.19#2` | `V8.19` | distinct | `V8.19@r3-first-coverage-increase-2026-11-23` | Id re-used in a different section (line 1148 vs base line 1068); text differs (similarity 0.07), so this is a distinct requirement, not a copy. |
| `X1#2` | `X1` | distinct | `X1@wall-3-x86` | Id re-used in a different section (line 827 vs base line 413); text differs (similarity 0.04), so this is a distinct requirement, not a copy. |
| `X2#2` | `X2` | distinct | `X2@wall-3-x86` | Id re-used in a different section (line 834 vs base line 417); text differs (similarity 0.06), so this is a distinct requirement, not a copy. |
| `XIII.A8#2` | `XIII.A8` | distinct | `XIII.A8@xiv-j-ix-61-certificates-as-data-measured-and-the-in-answer` | Id re-used in a different section (line 3204 vs base line 2794); text differs (similarity 0.11), so this is a distinct requirement, not a copy. |
| `XIII.A9#2` | `XIII.A9` | distinct | `XIII.A9@xiv-j-ix-61-certificates-as-data-measured-and-the-in-answer` | Id re-used in a different section (line 3216 vs base line 2800); text differs (similarity 0.06), so this is a distinct requirement, not a copy. |
| `XXX.B1#2` | `XXX.B1` | distinct | `XXX.B1@xxx-b-update-ix-102` | Id re-used in a different section (line 6160 vs base line 6116); text differs (similarity 0.15), so this is a distinct requirement, not a copy. |
| `XXX.G2#2` | `XXX.G2` | distinct | `XXX.G2@xxx-g-p6-one-typed-certificate-representation` | Id re-used in a different section (line 6203 vs base line 5881); text differs (similarity 0.09), so this is a distinct requirement, not a copy. |
