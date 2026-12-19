#!/usr/bin/env python3
"""Metamorphic noninterference proof for T11.118.15 coverage frontier levels 2-4.

Builds the coverage frontier twice in temporary fixture trees:

1. baseline: exact copies of the committed public metadata inputs;
2. mutated: protected-population membership metadata is altered by adding a
   synthetic sentinel protected id / shape class and changing existing
   aggregate membership counts, while all development inputs stay fixed.

The proof compares canonical SHA-256 hashes of every development section
(classifications, primitive mappings, diagnostic refinement, hypergraph
requirements, portfolio selections, rankings, costs) and of the protected
aggregate section.  Development sections must be identical; only the protected
aggregate and protected input digests may change.  The synthetic sentinel must
not appear in any development/per-target priority output.

Usage:
    python3 tools/coverage_frontier_metamorphic.py --write
    python3 tools/coverage_frontier_metamorphic.py --check
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import shutil
import sys
import tempfile
from pathlib import Path

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
TOOL_PATH = Path(__file__).resolve().parent / "coverage_frontier.py"
SCHEMA = "tekmerion.coverage-frontier-metamorphic/v1"
TASK = "T11.118.15"
LABEL = "metamorphic_protected_membership_noninterference"
SENTINEL_ID = "arm.bignum_metamorphic_sentinel_0000.METAMORPHIC_SENTINEL_CORRECT"
SENTINEL_SHAPE_CLASS = "metamorphic_sentinel_shape_class_0000"
MUTATED_PROTECTED_FILES = [
    "research/axis-a/sealed-reserve.json",
    "research/sealed/reserve-populations-v4.json",
    "research/sealed/reserve-populations-v4-eligibility-v2.json",
]


def load_tool():
    spec = importlib.util.spec_from_file_location("coverage_frontier_for_metamorphic", TOOL_PATH)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {TOOL_PATH}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def canonical_json(document) -> str:
    return json.dumps(document, indent=2, sort_keys=True, ensure_ascii=True) + "\n"


def compact_bytes(document) -> bytes:
    return json.dumps(document, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode("utf-8")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_json(document) -> str:
    return sha256_bytes(compact_bytes(document))


def prepare_fixture(tool, source_root: Path, target_root: Path) -> None:
    for rel in tool.collect_input_paths(source_root):
        source = source_root / rel
        target = target_root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)


def mutate_protected_membership(tool, root: Path) -> list[dict]:
    mutations: list[dict] = []
    # 1. Active reserve membership list: add synthetic sentinel id and grow declared size.
    reserve_path = root / "research/axis-a/sealed-reserve.json"
    doc = tool._read_json(reserve_path)
    tasks = doc.get("tasks")
    if not isinstance(tasks, list):
        raise RuntimeError("fixture sealed-reserve.json tasks is not a list")
    tasks.append(SENTINEL_ID)
    if isinstance(doc.get("size"), int):
        doc["size"] = int(doc["size"]) + 1
    reserve_path.write_text(canonical_json(doc), encoding="utf-8")
    mutations.append(
        {
            "path": "research/axis-a/sealed-reserve.json",
            "field": "tasks,size",
            "operation": "append synthetic sentinel protected id to membership list; increment declared size",
        }
    )

    # 2. v4 reserve population membership/class rows: flip one existing row and add sentinel row.
    pop_path = root / "research/sealed/reserve-populations-v4.json"
    doc = tool._read_json(pop_path)
    rows = doc.get("rows")
    if not isinstance(rows, list):
        raise RuntimeError("fixture reserve-populations-v4.json rows is not a list")
    if rows and isinstance(rows[0], dict):
        current = str(rows[0].get("assigned_population", ""))
        rows[0]["assigned_population"] = "B" if current == "A" else "A"
    rows.append(
        {
            "task": SENTINEL_ID,
            "assigned_population": "Z",
            "query_shape_class": SENTINEL_SHAPE_CLASS,
        }
    )
    pop_path.write_text(canonical_json(doc), encoding="utf-8")
    mutations.append(
        {
            "path": "research/sealed/reserve-populations-v4.json",
            "field": "rows[].assigned_population,rows[].query_shape_class",
            "operation": "flip one existing row's assigned population and add synthetic sentinel membership row with sentinel shape class",
        }
    )

    # 3. v4 eligibility membership: add sentinel id to eligible id list.
    elig_path = root / "research/sealed/reserve-populations-v4-eligibility-v2.json"
    doc = tool._read_json(elig_path)
    eligible = doc.get("v4_eligible_ids_sorted")
    if not isinstance(eligible, list):
        raise RuntimeError("fixture reserve-populations-v4-eligibility-v2.json v4_eligible_ids_sorted is not a list")
    eligible.append(SENTINEL_ID)
    elig_path.write_text(canonical_json(doc), encoding="utf-8")
    mutations.append(
        {
            "path": "research/sealed/reserve-populations-v4-eligibility-v2.json",
            "field": "v4_eligible_ids_sorted",
            "operation": "append synthetic sentinel protected id to eligible membership list",
        }
    )
    return mutations


def development_projection(report: dict, tool) -> dict:
    return {
        "schema": report["schema"],
        "task": report["task"],
        "label": report["label"],
        "generated_by": report["generated_by"],
        "scope": report["scope"],
        "not_a_claim": report["not_a_claim"],
        "counts": report["counts"],
        "definitions": report["definitions"],
        "leverage": report["leverage"],
        "primitive_decomposition": report["primitive_decomposition"],
        "level2_diagnostic_refinement": report["level2_diagnostic_refinement"],
        "level3_hypergraph_portfolio": report["level3_hypergraph_portfolio"],
        "capability_portfolio": report["capability_portfolio"],
        "level4_calibrated_costs": report["level4_calibrated_costs"],
        "obligations": report["obligations"],
        "capability_dependency_graph": report["capability_dependency_graph"],
        "auxiliary_refusal_classifications": report["auxiliary_metadata"]["refusal_classifications"],
        "auxiliary_blockers": report["auxiliary_metadata"]["auxiliary_blockers"],
        "protected_population_isolation": report["protected_population_isolation"],
        "proof_exposure": report["proof_exposure"],
        "caveats": report["caveats"],
        "development_input_digests": {
            path: meta
            for path, meta in report["inputs"]["files"].items()
            if path not in {p.as_posix() for p in tool.POPULATION_FILES}
            and path not in set(MUTATED_PROTECTED_FILES)
        },
    }


def protected_aggregate_projection(report: dict, tool) -> dict:
    protected_paths = sorted({path.as_posix() for path in tool.POPULATION_FILES} | set(MUTATED_PROTECTED_FILES))
    return {
        "protected_population_metadata": {
            path: report["auxiliary_metadata"]["evidence_and_population_metadata"].get(path)
            for path in sorted(report["auxiliary_metadata"]["evidence_and_population_metadata"])
            if path in set(protected_paths)
        },
        "protected_input_digests": {
            path: report["inputs"]["files"].get(path)
            for path in protected_paths
            if path in report["inputs"]["files"]
        },
    }


def section_hashes(report: dict, tool) -> dict:
    portfolio = report["capability_portfolio"]
    return {
        "classifications": sha256_json(report["obligations"]),
        "counts": sha256_json(report["counts"]),
        "primitive_decomposition": sha256_json(report["primitive_decomposition"]),
        "diagnostic_refinement": sha256_json(report["level2_diagnostic_refinement"]),
        "hypergraph_requirements": sha256_json(portfolio["hypergraph"]),
        "portfolio_selections": sha256_json(portfolio["portfolios"]),
        "selectable_items": sha256_json(portfolio["selectable_items"]),
        "leverage_ranking": sha256_json(report["leverage"]),
        "capability_dependency_graph": sha256_json(report["capability_dependency_graph"]),
        "level3_hypergraph_portfolio": sha256_json(report["level3_hypergraph_portfolio"]),
        "level4_calibrated_costs": sha256_json(report["level4_calibrated_costs"]),
        "definitions": sha256_json(report["definitions"]),
        "development_projection": sha256_json(development_projection(report, tool)),
        "protected_aggregate": sha256_json(protected_aggregate_projection(report, tool)),
    }


def build_document(root: Path) -> dict:
    tool = load_tool()
    with tempfile.TemporaryDirectory() as base_dir, tempfile.TemporaryDirectory() as mutated_dir:
        baseline_root = Path(base_dir)
        mutated_root = Path(mutated_dir)
        prepare_fixture(tool, root, baseline_root)
        prepare_fixture(tool, root, mutated_root)
        mutations = mutate_protected_membership(tool, mutated_root)

        baseline_report, baseline_graph, _ = tool.build_report(baseline_root)
        mutated_report, mutated_graph, _ = tool.build_report(mutated_root)

        baseline_markdown = tool.render_markdown(baseline_report)
        mutated_markdown = tool.render_markdown(mutated_report)
        baseline_portfolio_text = tool.render_json(baseline_report["capability_portfolio"])
        mutated_portfolio_text = tool.render_json(mutated_report["capability_portfolio"])

        baseline_hashes = section_hashes(baseline_report, tool)
        mutated_hashes = section_hashes(mutated_report, tool)
        development_section_names = [
            "classifications",
            "counts",
            "primitive_decomposition",
            "diagnostic_refinement",
            "hypergraph_requirements",
            "portfolio_selections",
            "selectable_items",
            "leverage_ranking",
            "capability_dependency_graph",
            "level3_hypergraph_portfolio",
            "level4_calibrated_costs",
            "definitions",
            "development_projection",
        ]
        unchanged_sections = [
            name for name in development_section_names if baseline_hashes[name] == mutated_hashes[name]
        ]
        changed_sections = [
            name for name in ("protected_aggregate",) if baseline_hashes[name] != mutated_hashes[name]
        ]
        development_identical = unchanged_sections == development_section_names
        protected_changed = "protected_aggregate" in changed_sections

        development_text = json.dumps(development_projection(baseline_report, tool), sort_keys=True)
        priority_text = json.dumps(
            {
                "leverage": baseline_report["leverage"],
                "portfolio": baseline_report["capability_portfolio"],
                "graph": baseline_report["capability_dependency_graph"],
                "obligations": baseline_report["obligations"],
                "level2": baseline_report["level2_diagnostic_refinement"],
                "level3": baseline_report["level3_hypergraph_portfolio"],
                "primitive_decomposition": baseline_report["primitive_decomposition"],
                "level4": baseline_report["level4_calibrated_costs"],
            },
            sort_keys=True,
        )
        sentinel_id_absent_development = SENTINEL_ID not in development_text
        sentinel_shape_absent_development = SENTINEL_SHAPE_CLASS not in development_text
        sentinel_id_absent_priority = SENTINEL_ID not in priority_text
        sentinel_shape_absent_priority = SENTINEL_SHAPE_CLASS not in priority_text
        sentinel_id_absent_markdown = SENTINEL_ID not in mutated_markdown and SENTINEL_SHAPE_CLASS not in mutated_markdown
        sentinel_id_absent_full_report = SENTINEL_ID not in json.dumps(mutated_report, sort_keys=True)

        baseline_outputs = {
            "coverage-frontier.json": sha256_bytes(tool.render_json(baseline_report).encode("utf-8")),
            "coverage-frontier.md": sha256_bytes(baseline_markdown.encode("utf-8")),
            "capability-dependency-graph.json": sha256_bytes(tool.render_json(baseline_graph).encode("utf-8")),
            "capability-portfolio.json": sha256_bytes(baseline_portfolio_text.encode("utf-8")),
        }
        mutated_outputs = {
            "coverage-frontier.json": sha256_bytes(tool.render_json(mutated_report).encode("utf-8")),
            "coverage-frontier.md": sha256_bytes(mutated_markdown.encode("utf-8")),
            "capability-dependency-graph.json": sha256_bytes(tool.render_json(mutated_graph).encode("utf-8")),
            "capability-portfolio.json": sha256_bytes(mutated_portfolio_text.encode("utf-8")),
        }

        document = {
            "schema": SCHEMA,
            "task": TASK,
            "label": LABEL,
            "generated_by": "tools/coverage_frontier_metamorphic.py",
            "scope": "temporary_fixture_public_metadata_only",
            "mutation": {
                "kind": "protected_population_membership_metadata",
                "synthetic_sentinel_id": SENTINEL_ID,
                "synthetic_sentinel_shape_class": SENTINEL_SHAPE_CLASS,
                "mutated_files": mutations,
                "development_inputs_held_fixed": True,
            },
            "baseline_section_hashes": baseline_hashes,
            "mutated_section_hashes": mutated_hashes,
            "unchanged_sections": unchanged_sections,
            "changed_sections": changed_sections,
            "development_classifications_identical": baseline_hashes["classifications"] == mutated_hashes["classifications"],
            "primitive_mappings_identical": baseline_hashes["primitive_decomposition"] == mutated_hashes["primitive_decomposition"],
            "hypergraph_requirements_identical": baseline_hashes["hypergraph_requirements"] == mutated_hashes["hypergraph_requirements"],
            "portfolio_selections_identical": baseline_hashes["portfolio_selections"] == mutated_hashes["portfolio_selections"],
            "development_rankings_identical": (
                baseline_hashes["leverage_ranking"] == mutated_hashes["leverage_ranking"]
                and baseline_hashes["portfolio_selections"] == mutated_hashes["portfolio_selections"]
            ),
            "development_projection_identical": development_identical,
            "protected_aggregate_changed": protected_changed,
            "allowed_changed_sections": [
                "protected_aggregate",
                "protected_input_digests",
            ],
            "privacy_checks": {
                "sentinel_id_absent_from_development_outputs": sentinel_id_absent_development,
                "sentinel_shape_class_absent_from_development_outputs": sentinel_shape_absent_development,
                "sentinel_id_absent_from_per_target_priority_outputs": sentinel_id_absent_priority,
                "sentinel_shape_class_absent_from_per_target_priority_outputs": sentinel_shape_absent_priority,
                "sentinel_tokens_absent_from_markdown": sentinel_id_absent_markdown,
                "sentinel_id_absent_from_full_report_json": sentinel_id_absent_full_report,
            },
            "generated_output_sha256": {
                "baseline": baseline_outputs,
                "mutated": mutated_outputs,
                "baseline_markdown_equals_mutated": baseline_markdown == mutated_markdown,
                "baseline_portfolio_equals_mutated": baseline_portfolio_text == mutated_portfolio_text,
                "baseline_graph_equals_mutated": tool.render_json(baseline_graph) == tool.render_json(mutated_graph),
            },
            "ci_checks": {
                "development_outputs_identical": development_identical,
                "protected_aggregate_changed": protected_changed,
                "all_privacy_checks_pass": all(
                    [
                        sentinel_id_absent_development,
                        sentinel_shape_absent_development,
                        sentinel_id_absent_priority,
                        sentinel_shape_absent_priority,
                        sentinel_id_absent_markdown,
                        sentinel_id_absent_full_report,
                    ]
                ),
            },
            "proof_checks_pass": bool(
                development_identical
                and protected_changed
                and sentinel_id_absent_development
                and sentinel_shape_absent_development
                and sentinel_id_absent_priority
                and sentinel_shape_absent_priority
                and sentinel_id_absent_markdown
                and sentinel_id_absent_full_report
            ),
            "limitations": [
                "The mutation adds a synthetic sentinel id/class and flips an existing assigned population; it does not test private reserve contents because protected membership is never read per target.",
                "Only the synthetic sentinel is checked for leakage; no real protected id is embedded in this proof artifact.",
                "Baseline/mutated fixture roots are temporary; hashes are over deterministic in-memory renderings and reports.",
            ],
        }
    return document


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Build or check the T11.118.15 metamorphic noninterference proof.")
    parser.add_argument("--root", default=str(ROOT_DEFAULT))
    parser.add_argument("--out", default="research/axis-a/coverage-frontier-metamorphic.json")
    parser.add_argument("--write", action="store_true", help="write the committed proof (default when --check is absent)")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()
    out_path = root / args.out if not Path(args.out).is_absolute() else Path(args.out)
    try:
        document = build_document(root)
    except Exception as error:
        print(f"coverage_frontier_metamorphic: refused: {error}", file=sys.stderr)
        return 2
    text = canonical_json(document)
    if args.check:
        if not out_path.is_file():
            print(f"coverage_frontier_metamorphic: missing output: {out_path}", file=sys.stderr)
            return 1
        if out_path.read_text(encoding="utf-8") != text:
            print(f"coverage_frontier_metamorphic: stale output: {out_path}", file=sys.stderr)
            return 1
        checks = document["ci_checks"]
        if not document["proof_checks_pass"]:
            print("coverage_frontier_metamorphic: proof checks failed", file=sys.stderr)
            return 1
        print(
            "coverage_frontier_metamorphic: OK "
            f"development_identical={checks['development_outputs_identical']} "
            f"protected_changed={checks['protected_aggregate_changed']} "
            f"privacy={checks['all_privacy_checks_pass']}"
        )
        return 0
    out_path.parent.mkdir(parents=True, exist_ok=True)
    tmp = out_path.with_name(f".{out_path.name}.tmp.{os.getpid()}")
    tmp.write_text(text, encoding="utf-8")
    os.replace(tmp, out_path)
    print(
        "coverage_frontier_metamorphic: wrote "
        f"{out_path} development_identical={document['development_projection_identical']} "
        f"protected_changed={document['protected_aggregate_changed']} "
        f"proof_checks_pass={document['proof_checks_pass']}"
    )
    return 0 if document["proof_checks_pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
