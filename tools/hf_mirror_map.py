#!/usr/bin/env python3
"""tools/hf_mirror_map.py — HISTORICAL canonical -> Hugging Face mirror map.

STATUS: retained for the audit trail of the rewritten-mirror era; superseded
by research/decisions/0003-hf-direct-canonical-sync.md and
research/receipts/xcii701-hf-direct-lfs-sync.md.  The active policy is direct
canonical refs (`tools/hf_direct_sync.py`): Hugging Face staging must equal
canonical staging by commit hash, with no mirror map or rewrite for future
history.  The committed map `research/hf-mirror-map.json` and its `.ots`
anchor are deliberately left byte-identical as historical artefacts; do not
generate new mapping rounds.

The historical mirror was a deterministic rewritten graph (excluded
historical xz blob, LFS pointers, normalised identity, stripped
Co-authored-by trailers), so its commit hashes differed from canonical hashes.
This tool verifies that canonical `refs/heads/staging` and mirror
`refs/heads/staging` have the same commit count, that both histories align
one-to-one in `git rev-list --reverse` order (subjects and parent chains), and
writes a deterministic JSON map (fixed key order, indent 2, no timestamps).

Usage:

    python3 tools/hf_mirror_map.py
    python3 tools/hf_mirror_map.py --mirror /tmp/hf-rebuild2
    python3 tools/hf_mirror_map.py --check research/hf-mirror-map.json
    python3 tools/hf_mirror_map.py --verify-direct --remote huggingface

`--check` regenerates the historical map in memory and compares it with the
existing file; it also re-verifies every pair against the two repositories.
The mirror working clone is read-only here.  `--verify-direct` is the active
replacement check: it verifies remote `staging` equals canonical `staging` and
the remote has only `main` and `staging` with zero tags (delegates to
`tools/hf_direct_sync.py`, usable with fixture remotes in tests).
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFAULT_OUTPUT = os.path.join(ROOT, "research", "hf-mirror-map.json")
DEFAULT_MIRROR = "/tmp/hf-rebuild2"
DEFAULT_CANONICAL_STAGING_REF = "refs/heads/staging"
DEFAULT_MIRROR_STAGING_REF = "refs/heads/staging"
DEFAULT_CANONICAL_MAIN_REF = "refs/heads/main"
DEFAULT_MIRROR_MAIN_REF = "refs/remotes/hf/main"
SCHEMA = "tekmerion.hf-mirror-map/1"
DECISION_RECORD = "research/decisions/0001-canonical-history-and-mirror-provenance.md"
SUPERSEDED_BY = "research/decisions/0003-hf-direct-canonical-sync.md"
DEFAULT_REMOTE = "huggingface"


class MapError(RuntimeError):
    """A mapping invariant failed; no map is emitted."""


def _git(repo: str, *args: str) -> str:
    result = subprocess.run(
        ["git", "--no-optional-locks", "-C", repo, *args],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise MapError(
            f"git {' '.join(args)} failed in {repo}: "
            f"{result.stderr.strip() or result.stdout.strip()}"
        )
    return result.stdout


def rev_parse(repo: str, ref: str) -> str:
    value = _git(repo, "rev-parse", "--verify", ref).strip()
    if len(value) != 40:
        raise MapError(f"unexpected object id for {ref} in {repo}: {value!r}")
    return value


def collect_commits(repo: str, ref: str) -> list[dict]:
    """Return commits reachable from `ref` in deterministic rev-list order."""
    hashes = _git(repo, "rev-list", "--reverse", ref).splitlines()
    if not hashes:
        raise MapError(f"no commits reachable from {ref} in {repo}")
    log = _git(repo, "log", "--format=%H%x09%P%x09%s", ref)
    metadata: dict[str, dict] = {}
    for line in log.splitlines():
        parts = line.split("\t", 2)
        if len(parts) != 3:
            raise MapError(f"unparseable log line in {repo}: {line!r}")
        commit, parents_text, subject = parts
        metadata[commit] = {
            "hash": commit,
            "parents": parents_text.split() if parents_text else [],
            "subject": subject,
        }
    commits = []
    for commit in hashes:
        meta = metadata.get(commit)
        if meta is None:
            raise MapError(f"missing metadata for {commit} in {repo}")
        commits.append(meta)
    return commits


def build_map(
    canonical_repo: str,
    mirror_repo: str,
    canonical_staging_ref: str = DEFAULT_CANONICAL_STAGING_REF,
    mirror_staging_ref: str = DEFAULT_MIRROR_STAGING_REF,
    canonical_main_ref: str = DEFAULT_CANONICAL_MAIN_REF,
    mirror_main_ref: str = DEFAULT_MIRROR_MAIN_REF,
    anchor_canonical: str | None = None,
    anchor_hf: str | None = None,
) -> dict:
    canonical = collect_commits(canonical_repo, canonical_staging_ref)
    mirror = collect_commits(mirror_repo, mirror_staging_ref)
    if len(canonical) != len(mirror):
        raise MapError(
            "commit count mismatch: "
            f"canonical {canonical_staging_ref} has {len(canonical)} commits, "
            f"mirror {mirror_staging_ref} has {len(mirror)} commits; refusing to guess a map"
        )
    canonical_index = {commit["hash"]: index for index, commit in enumerate(canonical)}
    mirror_index = {commit["hash"]: index for index, commit in enumerate(mirror)}

    for index, (left, right) in enumerate(zip(canonical, mirror)):
        if left["subject"] != right["subject"]:
            raise MapError(
                f"subject mismatch at position {index}: "
                f"canonical {left['hash']} {left['subject']!r} != "
                f"mirror {right['hash']} {right['subject']!r}"
            )
        expected_parents = []
        for parent in left["parents"]:
            parent_index = canonical_index.get(parent)
            if parent_index is None:
                raise MapError(
                    f"canonical parent {parent} of {left['hash']} is outside the staging map"
                )
            expected_parents.append(mirror[parent_index]["hash"])
        if right["parents"] != expected_parents:
            raise MapError(
                f"parent-chain mismatch at position {index}: "
                f"canonical {left['hash']} expects mirror parents {expected_parents}, "
                f"mirror {right['hash']} has {right['parents']}"
            )
        for parent in right["parents"]:
            if parent not in mirror_index:
                raise MapError(
                    f"mirror parent {parent} of {right['hash']} is outside the staging map"
                )

    if anchor_canonical is None:
        anchor_index = len(canonical) - 1
    else:
        found = canonical_index.get(anchor_canonical)
        if found is None:
            raise MapError(
                f"anchor canonical {anchor_canonical} is outside {canonical_staging_ref}"
            )
        anchor_index = found
    if anchor_hf is not None and mirror[anchor_index]["hash"] != anchor_hf:
        raise MapError(
            "anchor mirror hash mismatch: "
            f"canonical anchor {canonical[anchor_index]['hash']} maps to "
            f"{mirror[anchor_index]['hash']}, not {anchor_hf}"
        )
    pairs = [
        {"canonical": left["hash"], "hf": right["hash"]}
        for left, right in zip(canonical[: anchor_index + 1], mirror[: anchor_index + 1])
    ]
    canonical_staging = rev_parse(canonical_repo, canonical_staging_ref)
    hf_staging = rev_parse(mirror_repo, mirror_staging_ref)
    if canonical_staging != canonical[-1]["hash"] or hf_staging != mirror[-1]["hash"]:
        raise MapError("rev-list tail does not equal the resolved staging head")
    canonical_main = rev_parse(canonical_repo, canonical_main_ref)
    hf_main = rev_parse(mirror_repo, mirror_main_ref)

    main_index = canonical_index.get(canonical_main)
    if main_index is None:
        raise MapError(
            f"canonical main {canonical_main} is not reachable from {canonical_staging_ref}"
        )
    hf_main_staging_equivalent = mirror[main_index]["hash"]
    canonical_tree = rev_parse(mirror_repo, hf_main_staging_equivalent + "^{tree}")
    hf_main_tree = rev_parse(mirror_repo, hf_main + "^{tree}")
    tree_equals = canonical_tree == hf_main_tree
    if not tree_equals:
        raise MapError(
            "HF main tree does not equal the filtered tree of canonical main: "
            f"canonical {canonical_main} -> mirror staging {hf_main_staging_equivalent} "
            f"tree {canonical_tree}, HF main {hf_main} tree {hf_main_tree}"
        )

    return {
        "schema": SCHEMA,
        "name": "tekmerion Hugging Face mirror commit map",
        "description": (
            "Deterministic one-to-one map from canonical (unrewritten) "
            "staging commit hashes to Hugging Face mirror staging commit hashes. "
            "The canonical history is the local and Gitea history with identical "
            "hashes; Hugging Face is the primary public publishing surface and a "
            "deterministic rewritten mirror. Receipts and evidence cite canonical "
            "hashes; translate them to HF hashes through this map."
        ),
        "decision_record": DECISION_RECORD,
        "canonical_history": {
            "remote": "https://gitea.com/riaandebeer/tekmerion.git",
            "role": "canonical unrewritten history; receipts and evidence cite these hashes",
            "staging_ref": canonical_staging_ref,
            "main_ref": canonical_main_ref,
        },
        "hf_mirror": {
            "remote": "https://huggingface.co/riaandebeer/tekmerion",
            "role": "primary public publishing surface; deterministic rewritten mirror",
            "staging_ref": mirror_staging_ref,
            "main_ref": mirror_main_ref,
            "main_is_snapshot": True,
        },
        "mapped_through": {
            "canonical": canonical[anchor_index]["hash"],
            "hf": mirror[anchor_index]["hash"],
            "position": anchor_index,
            "note": (
                "pairs map the prefix through this commit; --check still verifies "
                "all later commits one-to-one by subject/parent chain, allowing a "
                "trailing map-update metadata commit without a self-referential hash"
            ),
        },
        "main_mapping": {
            "canonical_main_ref": canonical_main_ref,
            "mirror_main_ref": mirror_main_ref,
            "mapping_basis": (
                "HF main is a snapshot commit outside the staging one-to-one map; "
                "its tree equals the HF filtered tree of the mirror staging commit "
                "mapped from canonical main, verified by tree hash equality at check time"
            ),
            "tree_equals_filtered_canonical_tree": tree_equals,
            "main_is_snapshot": True,
        },
        "generated_by": "tools/hf_mirror_map.py",
        "regenerate": "python3 tools/hf_mirror_map.py",
        "check": "python3 tools/hf_mirror_map.py --check research/hf-mirror-map.json",
        "mirror_filters": [
            "excluded historical blob research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz",
            "Git LFS pointers for *.gz, *.o, *.ots, *.bin, *.out, *.proof, *.xz and *.crate",
            "author/committer identity normalised to Riaan de Beer <rdebeer.infinityabundance@gmail.com>",
            "Co-authored-by trailers stripped",
        ],
        "notes": [
            (
                "Every pair is one-to-one by position in `git rev-list --reverse` "
                "order; the two staging histories have equal counts and their tail "
                "commits are checked structurally even when trailing the mapped anchor."
            ),
            (
                "Commit subjects match one-to-one and parent chains align; mirror "
                "commit bodies may differ where Co-authored-by trailers were stripped."
            ),
            (
                "Mirror commits have normalised author/committer identity, normalised "
                "message bodies with trailers stripped, and LFS/removed-blob filters "
                "applied, so their hashes differ from canonical hashes by design."
            ),
            (
                "Canonical history is never rewritten; rewrites happen only on the "
                "HF mirror and are recorded/mapped here (decision record "
                f"{DECISION_RECORD})."
            ),
        ],
        "pairs_count": len(pairs),
        "pairs": pairs,
    }


def serialize(document: dict) -> str:
    return json.dumps(document, indent=2, ensure_ascii=False) + "\n"


def write_atomic(path: str, text: str) -> None:
    directory = os.path.dirname(os.path.abspath(path))
    os.makedirs(directory, exist_ok=True)
    handle, temp_path = tempfile.mkstemp(prefix=".hf-mirror-map.", dir=directory)
    try:
        with os.fdopen(handle, "w", encoding="utf-8") as stream:
            stream.write(text)
        os.chmod(temp_path, 0o644)
        os.replace(temp_path, path)
    finally:
        if os.path.exists(temp_path):
            os.unlink(temp_path)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--canonical", default=ROOT, help="canonical repository path")
    parser.add_argument("--mirror", default=DEFAULT_MIRROR, help="HF mirror clone path")
    parser.add_argument("--output", default=DEFAULT_OUTPUT, help="map output path")
    parser.add_argument("--canonical-staging-ref", default=DEFAULT_CANONICAL_STAGING_REF)
    parser.add_argument("--mirror-staging-ref", default=DEFAULT_MIRROR_STAGING_REF)
    parser.add_argument("--canonical-main-ref", default=DEFAULT_CANONICAL_MAIN_REF)
    parser.add_argument("--mirror-main-ref", default=DEFAULT_MIRROR_MAIN_REF)
    parser.add_argument("--anchor-canonical", default=None)
    parser.add_argument("--anchor-hf", default=None)
    parser.add_argument(
        "--check",
        metavar="PATH",
        help="check an existing historical map instead of writing one",
    )
    parser.add_argument(
        "--verify-direct",
        action="store_true",
        help=(
            "active direct-sync check: remote staging equals canonical staging, "
            "only main+staging, zero tags (delegates to hf_direct_sync)"
        ),
    )
    parser.add_argument(
        "--remote",
        default=DEFAULT_REMOTE,
        help="git remote name or URL used by --verify-direct",
    )
    parser.add_argument("--timeout", type=int, default=900)
    args = parser.parse_args(argv)
    if args.verify_direct:
        import importlib.util

        direct_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "hf_direct_sync.py")
        spec = importlib.util.spec_from_file_location("hf_direct_sync", direct_path)
        direct = importlib.util.module_from_spec(spec)
        assert spec.loader is not None
        spec.loader.exec_module(direct)
        try:
            result = direct.verify_remote(
                args.canonical,
                remote=args.remote,
                staging_ref=args.canonical_staging_ref,
                main_ref=args.canonical_main_ref,
                timeout=args.timeout,
            )
        except direct.SyncError as exc:
            print(f"hf_mirror_map: direct-check FAIL: {exc}", file=sys.stderr)
            return 2
        if result["ok"]:
            print(
                f"hf_mirror_map: direct-check OK canonical_staging={result['canonical_staging']} "
                f"remote_staging={result['remote_staging']} remote_main={result['remote_main']} "
                f"heads={[ref for _, ref in result['heads']]} tags=0"
            )
            return 0
        print(
            "hf_mirror_map: direct-check FAIL "
            f"canonical_staging={result['canonical_staging']} "
            f"remote_staging={result['remote_staging']} "
            f"errors={' | '.join(result['errors'])}"
        )
        return 1
    anchor_canonical = args.anchor_canonical
    anchor_hf = args.anchor_hf
    if args.check:
        try:
            with open(args.check, "r", encoding="utf-8") as stream:
                existing_document = json.load(stream)
            mapped = existing_document.get("mapped_through")
            if isinstance(mapped, dict):
                anchor_canonical = mapped.get("canonical")
                anchor_hf = mapped.get("hf")
        except (OSError, json.JSONDecodeError):
            pass
    try:
        document = build_map(
            args.canonical,
            args.mirror,
            canonical_staging_ref=args.canonical_staging_ref,
            mirror_staging_ref=args.mirror_staging_ref,
            canonical_main_ref=args.canonical_main_ref,
            mirror_main_ref=args.mirror_main_ref,
            anchor_canonical=anchor_canonical,
            anchor_hf=anchor_hf,
        )
    except MapError as exc:
        print(f"hf_mirror_map: FAIL: {exc}", file=sys.stderr)
        return 2
    text = serialize(document)
    if args.check:
        try:
            with open(args.check, "r", encoding="utf-8") as stream:
                existing_text = stream.read()
        except OSError as exc:
            print(f"hf_mirror_map: FAIL: cannot read {args.check}: {exc}", file=sys.stderr)
            return 2
        if existing_text != text:
            try:
                existing = json.loads(existing_text)
            except json.JSONDecodeError as exc:
                print(
                    f"hf_mirror_map: FAIL: {args.check} is not valid JSON: {exc}",
                    file=sys.stderr,
                )
                return 1
            if existing != document:
                print(
                    f"hf_mirror_map: FAIL: {args.check} differs from the regenerated map",
                    file=sys.stderr,
                )
                return 1
            print(
                f"hf_mirror_map: FAIL: {args.check} differs only in JSON formatting",
                file=sys.stderr,
            )
            return 1
        mapped = document["mapped_through"]
        print(
            f"hf_mirror_map: OK pairs={document['pairs_count']} "
            f"mapped_canonical={mapped['canonical']} "
            f"mapped_hf={mapped['hf']} "
            f"tree_equals={str(document['main_mapping']['tree_equals_filtered_canonical_tree']).lower()} "
            f"historical=true superseded_by={SUPERSEDED_BY}"
        )
        return 0
    write_atomic(args.output, text)
    mapped = document["mapped_through"]
    print(
        f"hf_mirror_map: wrote {os.path.relpath(os.path.abspath(args.output), ROOT)} "
        f"pairs={document['pairs_count']} "
        f"mapped_canonical={mapped['canonical']} "
        f"mapped_hf={mapped['hf']} "
        f"tree_equals={str(document['main_mapping']['tree_equals_filtered_canonical_tree']).lower()} "
        f"historical=true superseded_by={SUPERSEDED_BY}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
