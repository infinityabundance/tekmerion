#!/usr/bin/env python3
"""Audit the arithmetic-proof code boundary (T11.112.9).

This tool is a deterministic, offline audit of where arithmetic proof recipes
and tactic text live.  It reports line/byte/string metrics for
``src/tools/emit.rs`` against the dedicated typed modules under
``src/tools/arith_derive/`` and enforces the boundary recorded in
``research/decisions/0006-compact-certificates-and-module-boundary.md``:

1. ``emit.rs`` remains an assembler/adapter.  The recorded baseline set of
   opaque proof-string blocks (raw string literals of at least
   ``PROOF_BLOCK_MIN_BYTES`` bytes that contain a proof marker) must not grow
   in count or bytes, and no new or edited opaque proof-string block is
   accepted outside the recorded baseline allowlist.
2. New arithmetic proof recipes/primitives belong in dedicated typed
   ``arith_derive`` modules.  New ``emit.rs`` ``macro_rules!`` definitions or
   ``include_str!``/``include_bytes!`` references to ``.ml``/``.tactic``/
   ``.proof`` files are refused beyond the baseline.
3. Every ``.rs`` file in ``src/tools/arith_derive/`` must be registered in
   ``src/tools/arith_derive/mod.rs``; the dedicated typed modules must be
   present.

The audit measures bytes/lines and serialization-style deterministic counts
only.  It makes no memory measurement or proof claim.  ``--json`` emits stable
JSON (no timestamps); ``--check`` exits non-zero on a policy refusal.

Usage:
    python3 tools/arith_boundary.py
    python3 tools/arith_boundary.py --json
    python3 tools/arith_boundary.py --check
    python3 tools/arith_boundary.py --write-baseline \
        --commit <start-commit-sha>
    python3 tools/arith_boundary.py --root DIR --baseline PATH --check
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

SCHEMA = "tekmerion.arith-boundary/1"
PROOF_BLOCK_MIN_BYTES = 1024
PROOF_MARKERS = (
    "prove",
    "REWRITE_TAC",
    "MESON_TAC",
    "CONV_TAC",
    "TAUT",
    "SUBGOAL_THEN",
    "MATCH_MP_TAC",
    "ARITH_TAC",
)
EMIT_REL = "src/tools/emit.rs"
ARITH_DIR_REL = "src/tools/arith_derive"
MOD_REL = "src/tools/arith_derive/mod.rs"
DEDICATED_MODULES = (
    "src/tools/arith_derive/mont_unguarded_primitives.rs",
    "src/tools/arith_derive/carry_graph.rs",
    "src/tools/arith_derive/compact_certificate.rs",
    "src/tools/arith_derive/cmadd_primitives.rs",
    "src/tools/arith_derive/state_transition.rs",
    "src/tools/arith_derive/pass_close_primitives.rs",
    "src/tools/arith_derive/linear_certificate.rs",
    "src/tools/arith_derive/check.rs",
)
PROOF_EXTENSIONS = (".ml", ".tactic", ".proof")
PUB_CONST_STR_RE = re.compile(r"(?m)^\s*pub const [A-Z0-9_]+:\s*&str\s*=")
MACRO_RULES_RE = re.compile(r"\bmacro_rules!\s*[A-Za-z0-9_]+")
INCLUDE_RE = re.compile(r'include_(?:str|bytes)!\s*\(\s*"([^"]+)"')
MOD_DECL_RE = re.compile(r"(?m)^\s*(?:pub\s+)?mod\s+([A-Za-z0-9_]+)\s*;")


def _advance_line(line: int, text: str, start: int, end: int) -> int:
    return line + text.count("\n", start, end)


def scan_string_literals(text: str) -> list[dict]:
    """Return deterministic records for every Rust string literal.

    Comments and character literals are skipped so braces/quotes in prose do
    not become string blocks.  Raw and normal string literals are returned.
    """
    records: list[dict] = []
    n = len(text)
    i = 0
    line = 1
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            j = text.find("\n", i)
            if j == -1:
                break
            line += 1
            i = j + 1
            continue
        if text.startswith("/*", i):
            start = i
            i += 2
            depth = 1
            while i < n and depth:
                if text.startswith("/*", i):
                    depth += 1
                    i += 2
                elif text.startswith("*/", i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
            line = _advance_line(line, text, start, i)
            continue
        if c == "'":
            if i + 1 < n and text[i + 1] == "\\":
                j = i + 2
                while j < n and text[j] != "'":
                    if text[j] == "\\":
                        j += 2
                    else:
                        j += 1
                i = min(j + 1, n)
                continue
            if i + 2 < n and text[i + 2] == "'":
                i += 3
                continue
            i += 1
            continue
        raw_start = None
        prefix_len = 0
        if c == "r":
            raw_start = i
            prefix_len = 1
        elif c == "b" and i + 1 < n and text[i + 1] == "r":
            raw_start = i
            prefix_len = 2
        if raw_start is not None:
            j = raw_start + prefix_len
            hashes = 0
            while j < n and text[j] == "#":
                hashes += 1
                j += 1
            if j < n and text[j] == '"':
                content_start = j + 1
                closing = '"' + "#" * hashes
                end = text.find(closing, content_start)
                if end == -1:
                    content = text[content_start:]
                    i = n
                else:
                    content = text[content_start:end]
                    i = end + len(closing)
                records.append(
                    {
                        "kind": "raw",
                        "line": line,
                        "content": content,
                        "bytes": len(content.encode("utf-8")),
                        "lines": content.count("\n"),
                    }
                )
                line = _advance_line(line, text, raw_start, i)
                continue
            i += 1
            continue
        if c == '"':
            start = i
            j = i + 1
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text[j] == '"':
                    j += 1
                    break
                j += 1
            content = text[start + 1 : j - 1] if j <= n else text[start + 1 :]
            records.append(
                {
                    "kind": "normal",
                    "line": line,
                    "content": content,
                    "bytes": len(content.encode("utf-8")),
                    "lines": content.count("\n"),
                }
            )
            line = _advance_line(line, text, start, j)
            i = j
            continue
        if c == "b" and i + 1 < n and text[i + 1] == '"':
            start = i + 1
            j = i + 2
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text[j] == '"':
                    j += 1
                    break
                j += 1
            content = text[start + 1 : j - 1] if j <= n else text[start + 1 :]
            records.append(
                {
                    "kind": "normal",
                    "line": line,
                    "content": content,
                    "bytes": len(content.encode("utf-8")),
                    "lines": content.count("\n"),
                }
            )
            line = _advance_line(line, text, start, j)
            i = j
            continue
        if c == "\n":
            line += 1
        i += 1
    return records


def _is_proof_text(content: str) -> bool:
    return any(marker in content for marker in PROOF_MARKERS)


def audit_file(root: Path, rel: str) -> dict:
    path = root / rel
    if not path.is_file():
        return {"path": rel, "present": False}
    raw = path.read_bytes()
    text = raw.decode("utf-8")
    literals = scan_string_literals(text)
    raw_literals = [lit for lit in literals if lit["kind"] == "raw"]
    proof_blocks = []
    for lit in raw_literals:
        if lit["bytes"] >= PROOF_BLOCK_MIN_BYTES and _is_proof_text(lit["content"]):
            proof_blocks.append(
                {
                    "line": lit["line"],
                    "bytes": lit["bytes"],
                    "lines": lit["lines"],
                    "sha256": hashlib.sha256(
                        lit["content"].encode("utf-8")
                    ).hexdigest(),
                }
            )
    proof_blocks.sort(key=lambda block: (block["line"], block["sha256"], block["bytes"]))
    foreign_includes = sorted(
        target
        for target in INCLUDE_RE.findall(text)
        if target.endswith(PROOF_EXTENSIONS)
    )
    return {
        "path": rel,
        "present": True,
        "bytes": len(raw),
        "lines": len(text.splitlines()),
        "raw_string_blocks": len(raw_literals),
        "raw_string_bytes": sum(lit["bytes"] for lit in raw_literals),
        "raw_string_lines": sum(lit["lines"] for lit in raw_literals),
        "string_literals": len(literals),
        "string_literal_bytes": sum(lit["bytes"] for lit in literals),
        "proof_string_blocks": len(proof_blocks),
        "proof_string_bytes": sum(block["bytes"] for block in proof_blocks),
        "proof_blocks": proof_blocks,
        "pub_const_str": len(PUB_CONST_STR_RE.findall(text)),
        "macro_rules": len(MACRO_RULES_RE.findall(text)),
        "foreign_proof_includes": foreign_includes,
        "sha256": hashlib.sha256(raw).hexdigest(),
    }


def _module_registration(root: Path, rel: str) -> tuple[list[str], bool]:
    arith_dir = root / ARITH_DIR_REL
    if not arith_dir.is_dir():
        return [], False
    mod_path = root / MOD_REL
    if not mod_path.is_file():
        return sorted(p.stem for p in arith_dir.glob("*.rs")), False
    mod_text = mod_path.read_text(encoding="utf-8")
    declared = set(MOD_DECL_RE.findall(mod_text))
    files = sorted(
        p.stem for p in arith_dir.glob("*.rs") if p.is_file() and p.stem != "mod"
    )
    unregistered = [stem for stem in files if stem not in declared]
    return unregistered, True


def audit(root: Path) -> dict:
    emit = audit_file(root, EMIT_REL)
    dedicated = {rel: audit_file(root, rel) for rel in DEDICATED_MODULES}
    arith_dir = root / ARITH_DIR_REL
    arith_files = (
        {
            str(path.relative_to(root).as_posix()): audit_file(
                root, str(path.relative_to(root).as_posix())
            )
            for path in sorted(arith_dir.glob("*.rs"))
        }
        if arith_dir.is_dir()
        else {}
    )
    unregistered, mod_present = _module_registration(root, MOD_REL)
    return {
        "schema": SCHEMA,
        "policy": {
            "proof_block_min_bytes": PROOF_BLOCK_MIN_BYTES,
            "proof_markers": list(PROOF_MARKERS),
            "proof_extensions": list(PROOF_EXTENSIONS),
        },
        "emit": emit,
        "dedicated_modules": dedicated,
        "arith_derive_all": {
            "files": len(arith_files),
            "bytes": sum(item.get("bytes", 0) for item in arith_files.values()),
            "lines": sum(item.get("lines", 0) for item in arith_files.values()),
            "proof_string_blocks": sum(
                item.get("proof_string_blocks", 0) for item in arith_files.values()
            ),
            "proof_string_bytes": sum(
                item.get("proof_string_bytes", 0) for item in arith_files.values()
            ),
        },
        "registration": {
            "mod_present": mod_present,
            "unregistered_modules": unregistered,
        },
    }


def build_baseline(report: dict, commit: str | None) -> dict:
    emit = report["emit"]
    if not emit.get("present"):
        raise SystemExit(f"arith_boundary: missing {EMIT_REL}")
    return {
        "schema": SCHEMA,
        "measured_at_base_commit": commit,
        "policy": report["policy"],
        "emit": {
            "path": EMIT_REL,
            "bytes": emit["bytes"],
            "lines": emit["lines"],
            "raw_string_blocks": emit["raw_string_blocks"],
            "raw_string_bytes": emit["raw_string_bytes"],
            "proof_string_blocks": emit["proof_string_blocks"],
            "proof_string_bytes": emit["proof_string_bytes"],
            "macro_rules": emit["macro_rules"],
            "foreign_proof_includes": emit["foreign_proof_includes"],
            "proof_blocks": [
                {
                    "line": block["line"],
                    "bytes": block["bytes"],
                    "sha256": block["sha256"],
                }
                for block in emit["proof_blocks"]
            ],
        },
        "dedicated_modules_at_baseline": {
            rel: {
                "bytes": item.get("bytes"),
                "lines": item.get("lines"),
                "proof_string_blocks": item.get("proof_string_blocks"),
                "proof_string_bytes": item.get("proof_string_bytes"),
            }
            for rel, item in report["dedicated_modules"].items()
        },
    }


def evaluate(root: Path, baseline: dict | None) -> tuple[dict, list[dict]]:
    report = audit(root)
    refusals: list[dict] = []
    emit = report["emit"]
    if not emit.get("present"):
        refusals.append({"code": "missing-emit", "detail": EMIT_REL})
    if baseline is None:
        refusals.append(
            {"code": "missing-baseline", "detail": "no baseline file supplied"}
        )
        return report, refusals

    policy = baseline.get("policy", {})
    if (
        policy.get("proof_block_min_bytes") != PROOF_BLOCK_MIN_BYTES
        or tuple(policy.get("proof_markers", [])) != PROOF_MARKERS
    ):
        refusals.append(
            {
                "code": "baseline-policy-mismatch",
                "detail": "baseline proof-block policy differs from this tool",
            }
        )
    baseline_emit = baseline.get("emit")
    if not isinstance(baseline_emit, dict):
        refusals.append(
            {"code": "baseline-invalid", "detail": "baseline has no emit record"}
        )
        return report, refusals
    if emit.get("present"):
        allowlist = {
            (block["sha256"], block["bytes"])
            for block in baseline_emit.get("proof_blocks", [])
        }
        allowed_digests = {block["sha256"] for block in baseline_emit.get("proof_blocks", [])}
        if emit["proof_string_blocks"] > baseline_emit.get("proof_string_blocks", 0):
            refusals.append(
                {
                    "code": "emit-proof-block-count-growth",
                    "detail": f"current={emit['proof_string_blocks']} "
                    f"baseline={baseline_emit.get('proof_string_blocks', 0)}",
                }
            )
        if emit["proof_string_bytes"] > baseline_emit.get("proof_string_bytes", 0):
            refusals.append(
                {
                    "code": "emit-proof-block-bytes-growth",
                    "detail": f"current={emit['proof_string_bytes']} "
                    f"baseline={baseline_emit.get('proof_string_bytes', 0)}",
                }
            )
        for block in emit["proof_blocks"]:
            if not (
                block["sha256"] in allowed_digests
                and (block["sha256"], block["bytes"]) in allowlist
            ):
                refusals.append(
                    {
                        "code": "emit-new-opaque-proof-block",
                        "detail": f"line={block['line']} bytes={block['bytes']} "
                        f"sha256={block['sha256']}",
                    }
                )
        if emit["macro_rules"] > baseline_emit.get("macro_rules", 0):
            refusals.append(
                {
                    "code": "emit-macro-rules-growth",
                    "detail": f"current={emit['macro_rules']} "
                    f"baseline={baseline_emit.get('macro_rules', 0)}",
                }
            )
        if len(emit["foreign_proof_includes"]) > len(
            baseline_emit.get("foreign_proof_includes", [])
        ):
            refusals.append(
                {
                    "code": "emit-foreign-proof-include",
                    "detail": ",".join(emit["foreign_proof_includes"]),
                }
            )

    for rel in DEDICATED_MODULES:
        if not report["dedicated_modules"].get(rel, {}).get("present"):
            refusals.append({"code": "missing-typed-module", "detail": rel})
    registration = report["registration"]
    if not registration["mod_present"]:
        refusals.append(
            {"code": "missing-arith-mod", "detail": "src/tools/arith_derive/mod.rs"}
        )
    for stem in registration["unregistered_modules"]:
        refusals.append(
            {
                "code": "unregistered-arith-module",
                "detail": f"src/tools/arith_derive/{stem}.rs is not declared in mod.rs",
            }
        )
    return report, refusals


def render_summary(report: dict, baseline: dict | None, refusals: list[dict]) -> str:
    lines = []
    emit = report["emit"]
    lines.append(
        "arith_boundary: emit.rs "
        f"lines={emit.get('lines')} bytes={emit.get('bytes')} "
        f"raw_string_blocks={emit.get('raw_string_blocks')} "
        f"raw_string_bytes={emit.get('raw_string_bytes')} "
        f"proof_string_blocks={emit.get('proof_string_blocks')} "
        f"proof_string_bytes={emit.get('proof_string_bytes')} "
        f"macro_rules={emit.get('macro_rules')} "
        f"foreign_proof_includes={len(emit.get('foreign_proof_includes', []))}"
    )
    dedicated = report["dedicated_modules"]
    present = [item for item in dedicated.values() if item.get("present")]
    lines.append(
        "arith_boundary: dedicated_modules "
        f"count={len(present)}/{len(DEDICATED_MODULES)} "
        f"lines={sum(item['lines'] for item in present)} "
        f"bytes={sum(item['bytes'] for item in present)} "
        f"proof_string_blocks={sum(item['proof_string_blocks'] for item in present)} "
        f"proof_string_bytes={sum(item['proof_string_bytes'] for item in present)}"
    )
    for rel in DEDICATED_MODULES:
        item = dedicated.get(rel, {})
        if not item.get("present"):
            lines.append(f"arith_boundary: module={rel} present=false")
            continue
        lines.append(
            f"arith_boundary: module={rel} lines={item['lines']} bytes={item['bytes']} "
            f"raw_string_blocks={item['raw_string_blocks']} "
            f"proof_string_blocks={item['proof_string_blocks']} "
            f"proof_string_bytes={item['proof_string_bytes']} "
            f"pub_const_str={item['pub_const_str']} macro_rules={item['macro_rules']}"
        )
    all_arith = report["arith_derive_all"]
    lines.append(
        "arith_boundary: arith_derive_all "
        f"files={all_arith['files']} lines={all_arith['lines']} bytes={all_arith['bytes']} "
        f"proof_string_blocks={all_arith['proof_string_blocks']} "
        f"proof_string_bytes={all_arith['proof_string_bytes']}"
    )
    if baseline is not None:
        base_emit = baseline.get("emit", {})
        lines.append(
            "arith_boundary: baseline "
            f"proof_string_blocks={base_emit.get('proof_string_blocks')} "
            f"proof_string_bytes={base_emit.get('proof_string_bytes')} "
            f"emit_lines={base_emit.get('lines')} emit_bytes={base_emit.get('bytes')} "
            f"delta_lines={emit.get('lines', 0) - base_emit.get('lines', 0)} "
            f"delta_bytes={emit.get('bytes', 0) - base_emit.get('bytes', 0)}"
        )
    lines.append(f"arith_boundary: refusals={len(refusals)}")
    for refusal in refusals:
        lines.append(f"arith_boundary: REFUSED {refusal['code']}: {refusal['detail']}")
    status = "ok" if not refusals else "FAILED"
    lines.append(f"arith_boundary: check={status}")
    return "\n".join(lines)


def load_baseline(path: Path) -> dict | None:
    if not path.is_file():
        return None
    return json.loads(path.read_text(encoding="utf-8"))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=".", help="repository root")
    parser.add_argument(
        "--baseline",
        default=None,
        help="baseline JSON path (default: <root>/tools/arith_boundary_baseline.json)",
    )
    parser.add_argument("--check", action="store_true", help="fail on policy refusals")
    parser.add_argument("--json", action="store_true", help="emit deterministic JSON")
    parser.add_argument(
        "--write-baseline",
        action="store_true",
        help="write the baseline JSON from the current tree",
    )
    parser.add_argument(
        "--commit",
        default=None,
        help="base commit SHA recorded in a written baseline",
    )
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()
    baseline_path = (
        Path(args.baseline).resolve()
        if args.baseline
        else root / "tools" / "arith_boundary_baseline.json"
    )

    if args.write_baseline:
        report = audit(root)
        baseline = build_baseline(report, args.commit)
        baseline_path.parent.mkdir(parents=True, exist_ok=True)
        baseline_path.write_text(
            json.dumps(baseline, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        print(f"arith_boundary: wrote {baseline_path}")
        return 0

    baseline = load_baseline(baseline_path)
    report, refusals = evaluate(root, baseline)
    if args.json:
        payload = {
            "report": report,
            "baseline_loaded": baseline is not None,
            "baseline_path": str(
                baseline_path.relative_to(root)
                if baseline_path.is_relative_to(root)
                else baseline_path
            ),
            "refusals": refusals,
            "check": "ok" if not refusals else "failed",
        }
        print(json.dumps(payload, indent=2, sort_keys=True))
    else:
        print(render_summary(report, baseline, refusals))
    if args.check and refusals:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
