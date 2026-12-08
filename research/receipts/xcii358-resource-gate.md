# XCII.358 — resource gate: diagnosis, measured peaks, and a per-task cap proposal

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Ticket:** T11.57.5.1 (XCII.357 review §6; the latest review's "free the memory or
  recalibrate the gate").
- **Status:** diagnosis recorded; **AGENTS §7a is not edited**. This is a decision record and an
  operational request, not a change to the binding rule.

## 1. The measurement

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         101          15           0           7          24
$ grep -E 'MemAvailable|MemFree' /proc/meminfo | awk '{printf "%s %.2f GiB\n", $1, $2/1048576}'
MemFree: 15.04 GiB
MemAvailable: 24.06 GiB
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=1625569493
full avg10=0.00 avg60=0.00 avg300=0.00 total=1598280359
$ ps -o rss= -C zed-editor | awk '{s+=$1} END {printf "zed-editor total %.1f GiB\n", s/1048576}'
zed-editor total 65.2 GiB
```

Memory pressure is flat (0.00); the machine is not thrashing. The single large holder is
`zed-editor` (65.2 GiB RSS). Every other process is ≤ 1.6 GiB.

## 2. The two rules and how they interact

- **AGENTS §7a (binding):** before any long run, check `free -g`; if available is **under 3× the
  cap**, stop and report instead of running. The default cap for a single HOL Light proof is 12G,
  so the gate is 36G on this host. **Available 24.06 GiB < 36 GiB ⇒ blocked for a 12G-capped run.**
- **T11.37.7 (task-sized cap):** `cap = min(32G, available/3)`, sized to the task; "a working cap
  that is too small is as wrong as no cap." At this instant `available/3 ≈ 8.02G`, so a task-sized
  cap of **8G** both satisfies `3×cap ≤ available` (24 ≤ 24.06) and is the formula's own result.

These are consistent: AGENTS sets the *gate shape* (3× the cap) and a *default* cap (12G for a HOL
proof); T11.37.7 says the actual cap is task-sized and may be lower than the default. A lower cap is
permitted; a higher one is the decision that needs a record.

## 3. Measured peaks (from this project's own capped runs)

| Workload | Measured peak | Safe cap | Under an 8G cap? |
| --- | ---: | ---: | --- |
| `cargo build` (debug, offline) | ~4.2 GiB | 8G | **yes** (≈1.9× headroom) |
| `cargo build --release` | ~1.4 GiB | 4G | yes |
| `cargo test` (full) | ~10.2 GiB | 12G | **no** — 10.2 > 8, the cap would fire |
| HOL Light single proof | 3–8 GiB typical | 12G | n/a (needs HOL tree; not the blocker) |

The 8G task-sized cap therefore clears the gate for **debug builds only**. It is too low for a full
`cargo test`/clippy build, whose measured peak (10.2 GiB) exceeds it — and T11.37.7 explicitly says a
cap that is too small to let legitimate work complete is as wrong as no cap. Running the 10.2 GiB
test build under an 8G cap would fire the cap; a fired cap is a recorded result, not a retry.

## 4. Decision

1. **Do not edit AGENTS §7a.** The 3× gate and the 12G default stay. This record does not lower the
   gate, raise the cap, or authorise a shadow build.
2. **Permitted now, capped and recorded:** a task-sized **8G** cap for **debug-build-only** work
   (`tools/cap.sh 8G -- cargo build --offline`), because 3×8 = 24 ≤ 24.06 and the measured peak is
   4.2 GiB.
3. **Still blocked at 8G:** `cargo test`, clippy, and any workload whose measured peak exceeds the
   task-sized cap. These require `available ≥ 36 GiB` for a 12G cap.
4. **The operational fix is to free the holder, not to change the rule.** Closing or restarting
   `zed-editor` releases its 65.2 GiB RSS; available would rise to roughly 85 GiB, clearing 36 GiB
   for a 12G cap with headroom. This is a user action (orchestrator must not kill the editor
   out from under the session).

## 5. What this does and does not claim

- It **does** record that the host is below the AGENTS gate for a 12G cap, name the holder, and give
  the measured peaks that justify an 8G debug-build cap under the existing rule.
- It **does not** resolve the underlying constraint: the decisive experiments (typed-AST build +
  full test, dynamic structural re-emission, x86 `madd`, Montgomery close) need a 12G-capped
  `cargo test`/proof run and remain blocked until memory is freed.
- It **does not** change any gate, cap default, or AGENTS line.
