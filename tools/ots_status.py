#!/usr/bin/env python3
"""tools/ots_status.py -- deterministic OpenTimestamps anchor status.

Reads every committed ``.ots`` anchor (tracked files outside
``research/ots-upgrades/``) and parses the proof with a small offline OTS
parser (no network, no ``ots`` client required), then records for each anchor:

* proof SHA-256 and size,
* the embedded file digest and target SHA-256 / match state,
* whether the proof carries a ``BitcoinBlockHeaderAttestation`` (with block
  height and merkle root) or only ``PendingAttestation`` calendar entries,
* an upgraded proof committed under ``research/ots-upgrades/`` when one exists
  (with SHA-256, block attestations and pending calendars).

Original committed anchors are immutable: many are hash-pinned in anchored
preregistrations, spend records and manifests, so upgrades are stored as new
files under ``research/ots-upgrades/<path without leading research/>`` and the
original ``.ots`` files are never overwritten.  The upgraded proof must embed
the same file digest as the original anchor (it attests the same anchored
bytes).

Usage:

    python3 tools/ots_status.py                  # table report
    python3 tools/ots_status.py --json           # canonical JSON status
    python3 tools/ots_status.py --write          # write research/ots-status.json
    python3 tools/ots_status.py --check          # verify tree matches status
"""

from __future__ import annotations

import argparse
import binascii
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

SCHEMA = "tekmerion.ots-status/v1"
DEFAULT_STATUS_FILE = "research/ots-status.json"
DEFAULT_UPGRADES_DIR = "research/ots-upgrades"
HEADER_MAGIC = b"\x00OpenTimestamps\x00\x00Proof\x00\xbf\x89\xe2\xe8\x84\xe8\x92\x94"
MAJOR_VERSION = 1
MAX_MSG_LENGTH = 4096
MAX_PAYLOAD_SIZE = 8192
MAX_RECURSION = 256

PENDING_TAG = bytes.fromhex("83dfe30d2ef90c8e")
BITCOIN_TAG = bytes.fromhex("0588960d73d71901")
LITECOIN_TAG = bytes.fromhex("06869a0d73d71b45")
ETHEREUM_TAG = bytes.fromhex("30fe8087b5b8d5e6")

HASH_OPS = {
    b"\x02": ("sha1", 20),
    b"\x03": ("ripemd160", 20),
    b"\x08": ("sha256", 32),
    b"\x67": ("keccak256", 32),
}
UNARY_OPS = {
    b"\xf2": "reverse",
    b"\xf3": "hexlify",
    b"\x02": "sha1",
    b"\x03": "ripemd160",
    b"\x08": "sha256",
    b"\x67": "keccak256",
}
BINARY_OPS = {b"\xf0": "append", b"\xf1": "prepend"}


class ParseError(RuntimeError):
    """Malformed or unsupported OpenTimestamps proof."""


class _Reader:
    def __init__(self, data: bytes) -> None:
        self.data = data
        self.pos = 0

    def read(self, n: int) -> bytes:
        if n < 0 or self.pos + n > len(self.data):
            raise ParseError(
                f"truncated proof: wanted {n} bytes at offset {self.pos}, have {len(self.data)}"
            )
        out = self.data[self.pos : self.pos + n]
        self.pos += n
        return out

    def read_u8(self) -> int:
        return self.read(1)[0]

    def read_varuint(self) -> int:
        value = 0
        shift = 0
        for _ in range(9):
            byte = self.read_u8()
            value |= (byte & 0x7F) << shift
            if not (byte & 0x80):
                return value
            shift += 7
        raise ParseError("varuint exceeds 9 bytes")

    def read_varbytes(self, max_len: int, min_len: int = 0) -> bytes:
        length = self.read_varuint()
        if length > max_len:
            raise ParseError(f"varbytes length {length} exceeds {max_len}")
        if length < min_len:
            raise ParseError(f"varbytes length {length} below {min_len}")
        return self.read(length)

    def assert_eof(self) -> None:
        if self.pos != len(self.data):
            raise ParseError(
                f"trailing garbage after proof: {len(self.data) - self.pos} bytes"
            )


def _apply_op(name: str, arg: bytes | None, msg: bytes | None) -> bytes | None:
    if name == "append":
        assert arg is not None
        return None if msg is None else msg + arg
    if name == "prepend":
        assert arg is not None
        return None if msg is None else arg + msg
    if name == "reverse":
        return None if msg is None else msg[::-1]
    if name == "hexlify":
        return None if msg is None else binascii.hexlify(msg)
    if msg is None:
        return None
    if name == "sha256":
        return hashlib.sha256(msg).digest()
    if name == "sha1":
        return hashlib.sha1(msg).digest()
    if name == "ripemd160":
        try:
            hasher = hashlib.new("ripemd160")
        except ValueError as exc:  # pragma: no cover - depends on OpenSSL
            raise ParseError("ripemd160 unavailable in hashlib") from exc
        hasher.update(msg)
        return hasher.digest()
    if name == "keccak256":
        # Keccak-256 is not SHA3-256 and is not in the standard library.
        return None
    raise ParseError(f"unknown op {name!r}")


def parse_ots(data: bytes) -> dict:
    """Parse a detached OpenTimestamps proof without network or external deps."""
    reader = _Reader(data)
    if reader.read(len(HEADER_MAGIC)) != HEADER_MAGIC:
        raise ParseError("bad OpenTimestamps magic")
    major = reader.read_u8()
    if major != MAJOR_VERSION:
        raise ParseError(f"unsupported major version {major}")
    hash_tag = reader.read(1)
    if hash_tag not in HASH_OPS:
        raise ParseError(f"unsupported file hash op tag {hash_tag.hex()}")
    algorithm, digest_len = HASH_OPS[hash_tag]
    file_digest = reader.read(digest_len)

    attestations: list[dict] = []

    def parse_payload(tag: bytes, payload: bytes, msg: bytes | None) -> None:
        payload_reader = _Reader(payload)
        if tag == PENDING_TAG:
            uri = payload_reader.read_varbytes(1000).decode("utf-8", "replace")
            payload_reader.assert_eof()
            attestations.append({"type": "pending", "uri": uri})
        elif tag == BITCOIN_TAG:
            height = payload_reader.read_varuint()
            payload_reader.assert_eof()
            merkle_root = None if msg is None else msg[::-1].hex()
            attestations.append(
                {
                    "type": "bitcoin",
                    "block_height": height,
                    "merkle_root": merkle_root,
                }
            )
        elif tag == LITECOIN_TAG:
            height = payload_reader.read_varuint()
            payload_reader.assert_eof()
            merkle_root = None if msg is None else msg[::-1].hex()
            attestations.append(
                {
                    "type": "litecoin",
                    "block_height": height,
                    "merkle_root": merkle_root,
                }
            )
        elif tag == ETHEREUM_TAG:
            payload_reader.assert_eof()
            attestations.append({"type": "ethereum"})
        else:
            payload_reader.assert_eof()
            attestations.append({"type": "unknown", "tag": tag.hex()})

    def read_timestamp(msg: bytes | None, depth: int) -> None:
        if depth > MAX_RECURSION:
            raise ParseError("recursion limit exceeded")
        tag = reader.read(1)
        while tag == b"\xff":
            handle_tag(reader.read(1), msg, depth)
            tag = reader.read(1)
        handle_tag(tag, msg, depth)

    def handle_tag(tag: bytes, msg: bytes | None, depth: int) -> None:
        if tag == b"\x00":
            attestation_tag = reader.read(8)
            payload = reader.read_varbytes(MAX_PAYLOAD_SIZE)
            parse_payload(attestation_tag, payload, msg)
            return
        if tag in BINARY_OPS:
            name = BINARY_OPS[tag]
            arg = reader.read_varbytes(MAX_MSG_LENGTH, min_len=1)
            new_msg = _apply_op(name, arg, msg)
            read_timestamp(new_msg, depth + 1)
            return
        if tag in UNARY_OPS:
            new_msg = _apply_op(UNARY_OPS[tag], None, msg)
            read_timestamp(new_msg, depth + 1)
            return
        raise ParseError(f"unknown timestamp tag {tag.hex()}")

    read_timestamp(file_digest, 0)
    reader.assert_eof()

    pending = sorted({a["uri"] for a in attestations if a["type"] == "pending"})
    bitcoin = sorted(
        {
            (
                a["block_height"],
                a["merkle_root"] if a["merkle_root"] is not None else "",
            )
            for a in attestations
            if a["type"] == "bitcoin"
        }
    )
    litecoin = sorted(
        {
            (
                a["block_height"],
                a["merkle_root"] if a["merkle_root"] is not None else "",
            )
            for a in attestations
            if a["type"] == "litecoin"
        }
    )
    unknown = sorted({a["tag"] for a in attestations if a["type"] == "unknown"})
    other = sorted({a["type"] for a in attestations if a["type"] in ("ethereum",)})

    if bitcoin:
        status = "bitcoin_block_attested"
    elif pending:
        status = "calendar_only_pending"
    elif litecoin:
        status = "litecoin_block_attested"
    else:
        status = "no_standard_attestation"

    return {
        "file_hash_algorithm": algorithm,
        "anchored_file_digest": file_digest.hex(),
        "status": status,
        "bitcoin_attestations": [
            {"block_height": height, "merkle_root": root or None}
            for height, root in bitcoin
        ],
        "litecoin_attestations": [
            {"block_height": height, "merkle_root": root or None}
            for height, root in litecoin
        ],
        "pending_calendars": pending,
        "unknown_attestation_tags": unknown,
        "other_attestation_types": other,
    }


def _sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _discover_anchors(root: Path, upgrades_dir: Path) -> list[str]:
    try:
        proc = subprocess.run(
            ["git", "--no-optional-locks", "-C", str(root), "ls-files", "--", "*.ots"],
            capture_output=True,
            text=True,
            check=False,
        )
        files = proc.stdout.splitlines() if proc.returncode == 0 else []
    except OSError:
        files = []
    if not files:
        files = []
        for dirpath, dirnames, filenames in os.walk(root):
            rel_dir = os.path.relpath(dirpath, root)
            parts = [] if rel_dir == "." else rel_dir.split(os.sep)
            dirnames[:] = sorted(
                d
                for d in dirnames
                if d not in (".git", ".bench", "target") and d != "ots-upgrades"
            )
            for name in sorted(filenames):
                if name.endswith(".ots"):
                    files.append(os.path.join(rel_dir, name) if parts else name)
    upgrades_rel = upgrades_dir.relative_to(root).as_posix().rstrip("/") + "/"
    anchors = []
    for path in sorted(set(files)):
        norm = path.replace(os.sep, "/")
        if norm.startswith(upgrades_rel):
            continue
        if norm.startswith("target/") or norm.startswith(".bench/"):
            continue
        anchors.append(norm)
    return sorted(anchors)


def _upgrade_path(root: Path, upgrades_dir: Path, anchor: str) -> Path:
    rel = anchor[len("research/") :] if anchor.startswith("research/") else anchor
    return upgrades_dir / rel


def _relpath(path: Path, root: Path) -> str:
    return path.relative_to(root).as_posix()


def build_status(root: Path, upgrades_dir: Path) -> dict:
    anchors = _discover_anchors(root, upgrades_dir)
    anchor_targets = {a: a[:-4] for a in anchors}
    target_digests: dict[str, str] = {}
    for target in anchor_targets.values():
        path = root / target
        if path.is_file():
            target_digests[target] = _sha256(path.read_bytes())

    rows = []
    for anchor in anchors:
        anchor_path = root / anchor
        data = anchor_path.read_bytes()
        parsed = parse_ots(data)
        target = anchor_targets[anchor]
        target_sha = target_digests.get(target)
        target_exists = target_sha is not None
        matches = (
            None
            if target_sha is None
            else target_sha == parsed["anchored_file_digest"]
        )
        matching_targets = sorted(
            path
            for path, digest in target_digests.items()
            if digest == parsed["anchored_file_digest"]
        )
        upgrade_path = _upgrade_path(root, upgrades_dir, anchor)
        upgraded = None
        if upgrade_path.is_file():
            upgrade_data = upgrade_path.read_bytes()
            upgrade_parsed = parse_ots(upgrade_data)
            upgraded = {
                "path": _relpath(upgrade_path, root),
                "sha256": _sha256(upgrade_data),
                "bytes": len(upgrade_data),
                "file_hash_algorithm": upgrade_parsed["file_hash_algorithm"],
                "anchored_file_digest": upgrade_parsed["anchored_file_digest"],
                "same_anchored_digest": (
                    upgrade_parsed["anchored_file_digest"]
                    == parsed["anchored_file_digest"]
                ),
                "status": upgrade_parsed["status"],
                "bitcoin_attestations": upgrade_parsed["bitcoin_attestations"],
                "litecoin_attestations": upgrade_parsed["litecoin_attestations"],
                "pending_calendars": upgrade_parsed["pending_calendars"],
            }
        if parsed["status"] == "bitcoin_block_attested":
            upgrade_state = "original_bitcoin_block_attested"
        elif upgraded is not None and upgraded["status"] == "bitcoin_block_attested":
            upgrade_state = "upgraded_bitcoin_block_attested"
        else:
            upgrade_state = "pending_after_upgrade_attempt"

        rows.append(
            {
                "path": anchor,
                "sha256": _sha256(data),
                "bytes": len(data),
                "file_hash_algorithm": parsed["file_hash_algorithm"],
                "anchored_file_digest": parsed["anchored_file_digest"],
                "status": parsed["status"],
                "bitcoin_attestations": parsed["bitcoin_attestations"],
                "litecoin_attestations": parsed["litecoin_attestations"],
                "pending_calendars": parsed["pending_calendars"],
                "unknown_attestation_tags": parsed["unknown_attestation_tags"],
                "other_attestation_types": parsed["other_attestation_types"],
                "target": {
                    "path": target,
                    "exists": target_exists,
                    "sha256": target_sha,
                    "matches_anchored_digest": matches,
                    "matching_current_targets": matching_targets,
                },
                "upgraded": upgraded,
                "upgrade_state": upgrade_state,
            }
        )

    pending_paths = sorted(
        row["path"]
        for row in rows
        if row["upgrade_state"] == "pending_after_upgrade_attempt"
    )
    mismatch_paths = sorted(
        row["path"]
        for row in rows
        if row["target"]["matches_anchored_digest"] is False
    )
    summary = {
        "anchor_count": len(rows),
        "original_bitcoin_block_attested": sum(
            1
            for row in rows
            if row["upgrade_state"] == "original_bitcoin_block_attested"
        ),
        "upgraded_bitcoin_block_attested": sum(
            1
            for row in rows
            if row["upgrade_state"] == "upgraded_bitcoin_block_attested"
        ),
        "pending_after_upgrade_attempt": len(pending_paths),
        "upgraded_proofs_committed": sum(
            1 for row in rows if row["upgraded"] is not None
        ),
        "pending_paths": pending_paths,
        "target_digest_mismatch_paths": mismatch_paths,
    }
    return {"schema": SCHEMA, "anchors": rows, "summary": summary}


def canonical_json(status: dict) -> str:
    return json.dumps(status, indent=2, ensure_ascii=False) + "\n"


def format_table(status: dict) -> str:
    lines = [
        "path | original | upgraded | final_blocks | pending | target_match"
    ]
    for row in status["anchors"]:
        upgraded = row["upgraded"]
        if upgraded is not None:
            upgraded_text = upgraded["status"].replace("_attested", "")
            proof = upgraded
        else:
            upgraded_text = "none"
            proof = row
        blocks = ",".join(
            str(a["block_height"]) for a in proof["bitcoin_attestations"]
        ) or "-"
        pending = len(proof["pending_calendars"])
        match = row["target"]["matches_anchored_digest"]
        match_text = "n/a" if match is None else ("yes" if match else "NO")
        original_text = row["status"].replace("_attested", "")
        lines.append(
            f"{row['path']} | {original_text} | {upgraded_text} | {blocks} | {pending} | {match_text}"
        )
    summary = status["summary"]
    lines.append(
        "SUMMARY: "
        f"anchors={summary['anchor_count']} "
        f"original_bitcoin={summary['original_bitcoin_block_attested']} "
        f"upgraded_bitcoin={summary['upgraded_bitcoin_block_attested']} "
        f"pending={summary['pending_after_upgrade_attempt']} "
        f"upgraded_files={summary['upgraded_proofs_committed']}"
    )
    if summary["pending_paths"]:
        lines.append("PENDING: " + ", ".join(summary["pending_paths"]))
    if summary["target_digest_mismatch_paths"]:
        lines.append(
            "TARGET_MISMATCH: "
            + ", ".join(summary["target_digest_mismatch_paths"])
        )
    return "\n".join(lines) + "\n"


def validate_status(status: dict) -> list[str]:
    errors: list[str] = []
    if status.get("schema") != SCHEMA:
        errors.append(f"unexpected schema {status.get('schema')!r}")
    anchors = status.get("anchors")
    if not isinstance(anchors, list):
        errors.append("anchors must be a list")
        return errors
    seen = set()
    for row in anchors:
        path = row.get("path")
        if path in seen:
            errors.append(f"duplicate anchor {path}")
        seen.add(path)
        if row.get("upgrade_state") == "upgraded_bitcoin_block_attested":
            upgraded = row.get("upgraded")
            if not upgraded or upgraded.get("status") != "bitcoin_block_attested":
                errors.append(f"{path}: upgraded state without bitcoin proof")
            elif not upgraded.get("same_anchored_digest"):
                errors.append(f"{path}: upgraded proof embeds a different file digest")
            elif any(
                a.get("merkle_root") is None
                for a in upgraded.get("bitcoin_attestations", [])
            ):
                errors.append(f"{path}: upgraded bitcoin attestation missing merkle root")
        if row.get("upgrade_state") == "original_bitcoin_block_attested":
            if row.get("status") != "bitcoin_block_attested":
                errors.append(f"{path}: original bitcoin state disagrees with proof")
    summary = status.get("summary", {})
    if summary.get("anchor_count") != len(anchors):
        errors.append("summary.anchor_count disagrees with anchors")
    if summary.get("pending_after_upgrade_attempt") != len(
        summary.get("pending_paths", [])
    ):
        errors.append("summary.pending_after_upgrade_attempt disagrees with pending_paths")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    default_root = Path(__file__).resolve().parents[1]
    parser.add_argument("--root", type=Path, default=default_root, help="repository root")
    parser.add_argument(
        "--status-file",
        default=DEFAULT_STATUS_FILE,
        help=f"status JSON path relative to root (default: {DEFAULT_STATUS_FILE})",
    )
    parser.add_argument(
        "--upgrades-dir",
        default=DEFAULT_UPGRADES_DIR,
        help=f"upgraded proof directory relative to root (default: {DEFAULT_UPGRADES_DIR})",
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--json", action="store_true", help="print canonical JSON status")
    mode.add_argument("--write", action="store_true", help="write status JSON file")
    mode.add_argument("--check", action="store_true", help="check tree against status JSON")
    args = parser.parse_args(argv)

    root = args.root.resolve()
    upgrades_dir = (root / args.upgrades_dir).resolve()
    status_path = (root / args.status_file).resolve()
    try:
        status = build_status(root, upgrades_dir)
    except (OSError, ParseError) as exc:
        print(f"ots_status: error: {exc}", file=sys.stderr)
        return 1

    if args.json:
        sys.stdout.write(canonical_json(status))
        return 0

    if args.write:
        status_path.parent.mkdir(parents=True, exist_ok=True)
        status_path.write_text(canonical_json(status), encoding="utf-8")
        print(f"wrote {_relpath(status_path, root)}")
        return 0

    if args.check:
        sys.stdout.write(format_table(status))
        if not status_path.is_file():
            print(f"ots_status: missing status file {status_path}", file=sys.stderr)
            return 1
        recorded_text = status_path.read_text(encoding="utf-8")
        try:
            recorded = json.loads(recorded_text)
        except json.JSONDecodeError as exc:
            print(f"ots_status: invalid status JSON: {exc}", file=sys.stderr)
            return 1
        errors = validate_status(status)
        if recorded != status:
            import difflib

            diff = list(
                difflib.unified_diff(
                    recorded_text.splitlines(),
                    canonical_json(status).splitlines(),
                    fromfile=str(args.status_file),
                    tofile="computed",
                    lineterm="",
                )
            )
            errors.append("status file differs from computed status")
            if diff:
                errors.append("\n".join(diff[:80]))
        if errors:
            for error in errors:
                print(f"ots_status: FAIL: {error}", file=sys.stderr)
            return 1
        summary = status["summary"]
        print(
            "ots_status: OK "
            f"anchors={summary['anchor_count']} "
            f"original_bitcoin={summary['original_bitcoin_block_attested']} "
            f"upgraded_bitcoin={summary['upgraded_bitcoin_block_attested']} "
            f"pending={summary['pending_after_upgrade_attempt']} "
            f"upgraded_files={summary['upgraded_proofs_committed']}"
        )
        return 0

    sys.stdout.write(format_table(status))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
