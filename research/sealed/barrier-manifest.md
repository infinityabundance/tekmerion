# Barrier manifest schema (T11.57.1.5)

`tools/sealed_readbarrier.sh --manifest <file>` derives the allow, allow-rw and
deny sets from one JSON file instead of the caller passing them ad hoc. The
file is validated by `tools/validate_barrier_manifest.py`, which is fail-closed:
any doubt is a refusal with exit status 2, and the command does not run.

## Shape

```json
{
  "allow":    ["/absolute/path", "..."],
  "allow_rw": ["/absolute/path", "..."],
  "deny":     ["/absolute/path", "..."]
}
```

- `allow` — required, a non-empty list of absolute path strings. These are
  mounted read-only inside the barrier.
- `allow_rw` — optional (defaults to `[]`), a list of absolute path strings
  mounted read-write (the run's scratch or work directory).
- `deny` — optional (defaults to `[]`), a list of absolute path strings
  overwritten with `/dev/null` inside the barrier.
- `note` — optional string. Informational only; ignored for enforcement.
- `run_id` — optional string. Informational only; ignored for enforcement.

`note` and `run_id` are the only permitted keys beyond the three collections.
Any other key is rejected: there is no "ignore unknown keys" path.

## Validation rules (each is a refusal, exit status 2)

| Condition | Refusal message prefix |
| --- | --- |
| file missing / unreadable | `manifest file not found` / `cannot read manifest` |
| not valid JSON / not UTF-8 | `is not valid JSON` / `is not valid UTF-8` |
| JSON value is not an object | `manifest must be a JSON object` |
| unknown key | `unknown key(s)` |
| a collection is not a list | `must be a list` |
| an element is not a string | `must be a string` |
| a path is not absolute | `is not an absolute path` |
| no allow path | `must not be empty` |
| an allow/allow-rw path is inside a deny path | `allow path ... is inside deny path` |
| a deny path is inside an allow/allow-rw path | `deny path ... is inside allow path` |

Paths are canonicalised with non-strict `realpath` (equivalent to
`realpath -m`) before the overlap test, so the test is on the paths that will
actually be mounted. Overlap is rejected in **both** directions: an allow path
nested under a deny path, and a deny path nested under an allow path.

## One authoritative source

`--manifest` may not be combined with `--allow`, `--allow-rw` or `--deny`; that
mix is refused (exit status 2). Use either a manifest or an ad-hoc set, never
both, so there is exactly one place the set comes from.

## What the log records

Every run writes a JSON barrier log with `allow`, `allow_rw`, `deny` and
`system_binds`, plus:

- `manifest` — the resolved absolute path of the manifest, or `null` for an
  ad-hoc run;
- `manifest_sha256` — the SHA-256 of the exact bytes that were parsed and
  validated, or `null` for an ad-hoc run.

The digest is computed over the same single read the validator parsed, so the
logged digest cannot diverge from the validated set.

## Commands

```sh
python3 tools/validate_barrier_manifest.py research/sealed/barrier-manifest.example.json
# prints OK and exits 0, or prints the refusal and exits 2

tools/sealed_readbarrier.sh --manifest research/sealed/barrier-manifest.example.json \
    --log /tmp/run.log -- <command> [args...]
```

## Example

`research/sealed/barrier-manifest.example.json` is a schema-valid example. Its
paths are placeholders; it is not intended to be run against the real sealed
tree. A real manifest must list the frozen dependency closure that the run is
allowed to read.

## What this does not do

The validator enforces shape, absolute paths, non-emptiness and non-overlap. It
does **not** decide whether the allow set is *complete* or *minimal* for the
command: those paths are still supplied by the run author, so the manifest can
be over-broad even when it is schema-valid. It is a checked, hashed description
of the set, not a derivation of it from the dependency graph.
