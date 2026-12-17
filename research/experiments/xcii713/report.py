#!/usr/bin/env python3
"""Deterministic report for XCII.713 (T11.113.5).

The concrete obstruction-directed carry-bound instance is computed by the Rust
test `deterministic_carry_bound_report_and_digest` in
`tests/xcii713_carry_bound_canonical.rs`; its canonical output is captured
verbatim in `rust-demo.txt`.  This script validates the captured digest and the
input fixture digests, then emits a deterministic `report.json` and `report.md`.
No human proof path or content is read.

Usage:
    python3 research/experiments/xcii713/report.py
    python3 research/experiments/xcii713/report.py --check
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DEMO = HERE / "rust-demo.txt"
REPORT_JSON = HERE / "report.json"
REPORT_MD = HERE / "report.md"

INPUTS = [
    "tests/fixtures/xcii707/bignum_demont_dev_n4.dis",
    "tests/fixtures/xcii707/bignum_demont_x86_lg_n4.dis",
    "research/dev-corpus/mont/bignum_demont_dev_n4.o",
    "tests/xcii713_carry_bound_canonical.rs",
    "src/tools/arith_derive/relationship_discovery.rs",
    "src/tools/arith_derive/relational_canonical.rs",
]


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def collect_inputs() -> dict[str, dict[str, object]]:
    sources: dict[str, dict[str, object]] = {}
    for relative in INPUTS:
        path = ROOT / relative
        data = path.read_bytes()
        sources[relative] = {"bytes": len(data), "sha256": sha256_bytes(data)}
    return sources


def parse_demo(text: str) -> tuple[str, str, dict[str, object]]:
    if "report_canonical_sha256=" not in text:
        raise ValueError("rust-demo.txt has no report_canonical_sha256 line")
    body, digest_line = text.rsplit("report_canonical_sha256=", 1)
    reported_digest = digest_line.strip().splitlines()[0]
    if sha256_bytes(body.encode("utf-8")) != reported_digest:
        raise ValueError("rust-demo.txt body does not match its reported digest")
    patterns = {
        "input_fixture": r"^(input_fixture=.*)$",
        "input_fixture_x86": r"^(input_fixture_x86=.*)$",
        "lifted_equations": r"lifted_equations=(\d+)",
        "carry_recursions": r"carry_recursions=(\d+)",
        "decoded_step": r"^(decoded_step=.*)$",
        "decoded_fact": r"^(decoded_fact=.*)$",
        "target": r"^(target=.*)$",
        "obstruction": r"^(obstruction class=.*)$",
        "closed": r"closed=(true|false)",
        "minimal": r"minimal=(true|false)",
        "relationships": r"relationships=(\d+)",
        "canonical_transition_fingerprint": r"canonical_transition_fingerprint=([0-9a-f]+)",
        "canonical_relation_fingerprint": r"canonical_relation_fingerprint=([0-9a-f]+)",
        "canonical_emission_fingerprint": r"canonical_emission_fingerprint=([0-9a-f]+)",
    }
    fields: dict[str, object] = {}
    for key, pattern in patterns.items():
        match = re.search(pattern, body, re.MULTILINE)
        if match is None:
            raise ValueError(f"rust-demo.txt is missing {key}")
        fields[key] = match.group(1)
    fields["report_canonical_sha256"] = reported_digest
    fields["body_bytes"] = len(body.encode("utf-8"))
    fields["demo_file_sha256"] = sha256_bytes(text.encode("utf-8"))
    return body, reported_digest, fields


def verify_fixture_binding(fields: dict[str, object]) -> list[str]:
    problems: list[str] = []
    bindings = [
        ("input_fixture", "tests/fixtures/xcii707/bignum_demont_dev_n4.dis"),
        ("input_fixture_x86", "tests/fixtures/xcii707/bignum_demont_x86_lg_n4.dis"),
    ]
    for key, relative in bindings:
        raw = str(fields.get(key, ""))
        data = (ROOT / relative).read_bytes()
        expected = f"bytes={len(data)} sha256={sha256_bytes(data)}"
        if not raw.endswith(expected):
            problems.append(f"{key}: expected suffix {expected!r}, found {raw!r}")
    return problems


def build_document() -> tuple[dict[str, object], str]:
    demo_text = DEMO.read_text(encoding="utf-8")
    body, digest, fields = parse_demo(demo_text)
    problems = verify_fixture_binding(fields)
    if problems:
        raise ValueError("; ".join(problems))
    sources = collect_inputs()
    document: dict[str, object] = {
        "experiment": "XCII.713",
        "task": "T11.113.5",
        "scope": "development-corpus concrete carry-bound instance and canonical relational form; no coverage, synthesis or kernel-proof claim",
        "sources": sources,
        "demo": {
            "path": "research/experiments/xcii713/rust-demo.txt",
            "body_sha256": digest,
            "fields": fields,
        },
    }
    markdown = render_markdown(document, body)
    return document, markdown


def render_markdown(document: dict[str, object], body: str) -> str:
    sources = document["sources"]
    fields = document["demo"]["fields"]  # type: ignore[index]
    lines = [
        "# XCII.713 — deterministic carry-bound and canonical relational report",
        "",
        "Task T11.113.5. Generated by `research/experiments/xcii713/report.py`",
        "from the captured Rust test output (`rust-demo.txt`) and the cited input",
        "files. No coverage, synthesis or kernel-proof claim is made.",
        "",
        "## Sources",
        "",
        "| path | bytes | sha256 |",
        "|---|---:|---|",
    ]
    for path in sorted(sources):
        entry = sources[path]
        lines.append(f"| `{path}` | {entry['bytes']} | `{entry['sha256']}` |")
    lines += [
        "",
        "## Parsed bindings",
        "",
        f"- demo body sha256: `{document['demo']['body_sha256']}`",  # type: ignore[index]
        f"- canonical transition fingerprint: `{fields['canonical_transition_fingerprint']}`",
        f"- canonical relation fingerprint: `{fields['canonical_relation_fingerprint']}`",
        f"- canonical emission fingerprint: `{fields['canonical_emission_fingerprint']}`",
        f"- lifted equations: {fields['lifted_equations']}; carry recursions: {fields['carry_recursions']}",
        f"- closed={fields['closed']} minimal={fields['minimal']} relationships={fields['relationships']}",
        "",
        "## Captured canonical report",
        "",
        "```text",
        body.rstrip("\n"),
        "```",
        "",
        "## Reproduce",
        "",
        "```sh",
        "TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii713/sessions.jsonl \\",
        "  tools/cap_cargo.sh --timeout 1200 6G -- cargo test --offline \\",
        "  --test xcii713_carry_bound_canonical deterministic_carry_bound_report_and_digest -- --nocapture",
        "python3 research/experiments/xcii713/report.py --check",
        "python3 research/experiments/xcii713/test_report.py -v",
        "```",
        "",
    ]
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    document, markdown = build_document()
    json_text = json.dumps(document, indent=2, sort_keys=True) + "\n"
    if args.check:
        ok = True
        if not REPORT_JSON.exists() or REPORT_JSON.read_text(encoding="utf-8") != json_text:
            print(f"report.py: stale or missing {REPORT_JSON.relative_to(ROOT)}")
            ok = False
        if not REPORT_MD.exists() or REPORT_MD.read_text(encoding="utf-8") != markdown:
            print(f"report.py: stale or missing {REPORT_MD.relative_to(ROOT)}")
            ok = False
        if ok:
            print(
                "report.py: check=ok "
                f"demo_sha256={document['demo']['body_sha256']}"  # type: ignore[index]
            )
            return 0
        return 1
    REPORT_JSON.write_text(json_text, encoding="utf-8")
    REPORT_MD.write_text(markdown, encoding="utf-8")
    print(
        "report.py: wrote "
        f"{REPORT_JSON.relative_to(ROOT)} bytes={len(json_text.encode('utf-8'))} "
        f"{REPORT_MD.relative_to(ROOT)} bytes={len(markdown.encode('utf-8'))}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
