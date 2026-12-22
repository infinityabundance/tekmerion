# T11.127.2 proof-tree metrics

> Generated deterministically from committed logs under `research/receipts/t11_135_1-measurements/`. No run is invented. Not on the verdict path.

## Extracted runs

| run | outer_branches | branch_completions | split_nodes | max_binary_atoms_per_branch | sha256 |
|---|---:|---:|---:|---:|---|
| `branch33_fix_dev_run.out` | 33 | 32 | 41 | 34 | `0f21a8a0d9f04c80` |
| `branch33_dev_run.out` | 33 | 32 | 40 | 34 | `2c151e5c60da2f2c` |
| `dev_run.out` | 33 | 32 | 40 | 34 | `9dd11cca789a09d2` |
| `dev_run_marker_summary.txt` | 33 | 32 | 40 | 34 | `38a48207c63bc687` |

## Elimination comparisons

- `dev_run.out` -> `branch33_fix_dev_run.out`: verdict=`tree_rising`, atoms_reduced=0, split_nodes_delta=1, outer_branches_delta=0
- `branch33_dev_run.out` -> `branch33_fix_dev_run.out`: verdict=`tree_rising`, atoms_reduced=0, split_nodes_delta=1, outer_branches_delta=0
- `dev_run_marker_summary.txt` -> `branch33_fix_dev_run.out`: verdict=`tree_rising`, atoms_reduced=0, split_nodes_delta=1, outer_branches_delta=0

A rising tree is reported as `tree_rising` and is never presented as progress.
