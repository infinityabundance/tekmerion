# XCII.352 — a physical read barrier and reachable-set log for the registered run

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `a93f5f6`
- **Ticket:** T11.55.6.3 (the reviewer's "the read barrier is still only procedural" item).
- **Scope:** `tools/sealed_readbarrier.sh` (new), `research/protocols/tekmerion-sealed.md` §15. No
  build, no capture, no sealed target.

## 1. The defect

§13 of the sealed protocol said which files must not be read. Nothing enforced it. The reviewer's
point: disjointness was checked by op/family spelling, not by exposure, and a procedural rule is not
a barrier.

## 2. The barrier

`tools/sealed_readbarrier.sh` runs a command under a user-namespace mount view:

```
bwrap --unshare-all --die-with-parent --cap-drop ALL --proc /proc --dev /dev --tmpfs /tmp \
      --ro-bind <allow> <allow> ... --bind <workdir> <workdir> \
      --ro-bind /dev/null <deny> ... --chdir <cwd> -- <command>
```

- only the named allow paths are mounted (plus `/usr`, `/bin`, `/lib`, `/lib64`, `/etc`); `/home`
  is deliberately **not** bound wholesale, because the repository and upstream proofs live there on
  some hosts;
- every deny path is overwritten with `/dev/null` inside the view;
- an allow path inside a deny path is refused (exit 2) before the command starts;
- the network, PID and IPC namespaces are unshared and capabilities are dropped;
- a JSON barrier log records the command, the allow set, the read-write set, the deny set and the
  UTC time.

The log records the **reachable set**, not a trace of every `open`. `strace` is not installed on this
host, so a per-open access log is not available; the reachable-set log is the exposure measure the
protocol can produce here.

## 3. Verified controls (verbatim)

```
$ tools/sealed_readbarrier.sh --allow /tmp/rbtest --deny /tmp/rbtest/denied.txt \
    -- cat /tmp/rbtest/allowed.txt
ALLOWED
rc=0

$ tools/sealed_readbarrier.sh --allow /tmp/rbtest --deny /tmp/rbtest/denied.txt \
    -- cat /tmp/rbtest/denied.txt
cat: /tmp/rbtest/denied.txt: Permission denied
rc=1

$ tools/sealed_readbarrier.sh --allow /tmp/rbtest/denied.txt --deny /tmp/rbtest \
    -- cat /tmp/rbtest/allowed.txt
sealed_readbarrier: allow path /tmp/rbtest/denied.txt is inside deny path /tmp/rbtest
rc=2

$ tools/sealed_readbarrier.sh --allow /tmp/rbtest --allow-rw /tmp/rbtest/work \
    --cwd /tmp/rbtest/work -- sh -c 'echo made > out.txt && cat out.txt'
made
rc=0
```

The barrier log:

```json
{"allow": ["/tmp/rbtest"], "allow_rw": [], "barrier": "bubblewrap",
 "command": "cat /tmp/rbtest/allowed.txt", "cwd": "/tmp/tmp...",
 "deny": ["/tmp/rbtest/denied.txt"], "utc": "2026-12-08T02:02:26Z"}
```

## 4. Protocol

`research/protocols/tekmerion-sealed.md` §15 now requires the registered run to execute inside the
wrapper, names the allow set (HOL tree, prelude, object, specification, permitted lemmas), the
read-write work directory, and the deny set (every target's upstream proof and every sealed
query/proof), and says a registered run without its barrier log is void.

## 5. Limits

- It is process-level enforcement, not a host-level sandbox. A root process outside the namespace can
  still read anything.
- It does not produce a per-open trace. If `strace`/`ptrace` becomes available, the wrapper should
  add `strace -f -e trace=openat` and record the read set alongside the bound set.
- The barrier does not decide whether a read is *legitimate*; it enforces the allow/deny set the
  caller supplies. The caller must derive that set from the frozen dependency list (XCII.350).
