#!/usr/bin/env python3
"""XCII.703 -- re-emit the XCII.691 cmadd instruction-substitution variants.

The 8 substitution objects and their layout-adapted queries are the exact
XCII.691 artifacts (nothing is regenerated or overwritten there).  This script
verifies the source manifest, object and query digests, verifies the live
frozen engine against ``research/sealed/frozen.json`` before and after, and
emits each answer once with the final frozen ``target/release/emit_x86``.
"""

import hashlib
import json
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
EXPERIMENT = "XCII.703"
TASK = "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT"
EMIT = REPO / "target/release/emit_x86"
FROZEN_JSON = REPO / "research/sealed/frozen.json"
CARGO_LOCK = REPO / "Cargo.lock"
SOURCE_MANIFEST = REPO / "research/experiments/xcii691/generator-manifest.json"
OUT_ROOT = REPO / ".bench/xcii703"
MANIFEST_OUT = HERE.parent / "reemit-manifest.json"


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256_file(path):
    return sha256_bytes(Path(path).read_bytes())


def rel(path):
    try:
        return str(Path(path).resolve().relative_to(REPO))
    except ValueError:
        return str(path)


def freeze_state():
    frozen_sha = sha256_file(FROZEN_JSON)
    frozen = json.loads(FROZEN_JSON.read_text())
    bins = {b["name"]: b for b in frozen["engine_binaries"]}
    checks = []
    for name in ("emit", "emit_x86"):
        expected = bins[name]
        path = REPO / expected["path"]
        live_sha = sha256_file(path)
        live_bytes = path.stat().st_size
        checks.append({
            "label": name,
            "path": expected["path"],
            "expected_sha256": expected["sha256"],
            "live_sha256": live_sha,
            "expected_bytes": expected["bytes"],
            "live_bytes": live_bytes,
            "match": (live_sha == expected["sha256"]
                      and live_bytes == expected["bytes"]),
        })
    lock_sha = sha256_file(CARGO_LOCK)
    lock_expected = frozen.get("cargo_lock", {}).get("sha256")
    checks.append({
        "label": "Cargo.lock",
        "path": "Cargo.lock",
        "expected_sha256": lock_expected,
        "live_sha256": lock_sha,
        "expected_bytes": frozen.get("cargo_lock", {}).get("bytes"),
        "live_bytes": CARGO_LOCK.stat().st_size,
        "match": lock_sha == lock_expected,
    })
    return {
        "frozen_json": rel(FROZEN_JSON),
        "frozen_json_sha256": frozen_sha,
        "git_revision": subprocess.run(
            ["git", "--no-pager", "rev-parse", "HEAD"],
            cwd=str(REPO), capture_output=True, text=True, check=True
        ).stdout.strip(),
        "checks": checks,
        "match": all(c["match"] for c in checks),
    }


def classify_refusal(text):
    stripped = text.strip()
    if not stripped:
        return "none", None
    low = stripped.lower()
    if "cmadd-shape-refused" in low:
        return "cmadd-shape-refused", stripped
    if "refused at close" in low or "refused at close:" in low:
        return "refused-at-close", stripped
    if "refused:" in low:
        return "refused-other", stripped
    return "other-error", stripped


def main():
    source = json.loads(SOURCE_MANIFEST.read_text())
    before = freeze_state()
    if not before["match"]:
        print("reemit: frozen engine does not match research/sealed/frozen.json",
              file=sys.stderr)
        print(json.dumps(before, indent=2), file=sys.stderr)
        return 2

    selected = [
        v for v in source["operators"]["instruction_substitution"]["variants"]
    ]
    if len(selected) != 8:
        print(f"reemit: expected 8 substitution variants, found {len(selected)}",
              file=sys.stderr)
        return 2

    ans_dir = OUT_ROOT / "answer"
    log_dir = OUT_ROOT / "logs"
    ans_dir.mkdir(parents=True, exist_ok=True)
    log_dir.mkdir(parents=True, exist_ok=True)

    variants = []
    for variant in sorted(selected, key=lambda v: v["index"]):
        index = variant["index"]
        name = f"instruction_substitution_{index:03d}"
        obj_path = REPO / variant["object"]
        query_path = REPO / variant["generated_query"]
        obj_sha = sha256_file(obj_path)
        query_sha = sha256_file(query_path)
        if obj_sha != variant["object_sha256"]:
            print(f"reemit: {name}: object sha differs from XCII.691 manifest",
                  file=sys.stderr)
            return 2
        if query_sha != variant["generated_query_sha256"]:
            print(f"reemit: {name}: query sha differs from XCII.691 manifest",
                  file=sys.stderr)
            return 2

        out_path = ans_dir / f"{name}.answer"
        if out_path.exists():
            out_path.unlink()
        cmd = [
            str(EMIT),
            "--task", TASK,
            "--query", str(query_path.resolve()),
            "--object", str(obj_path.resolve()),
            "--mode", "answer",
            "--out", str(out_path.resolve()),
        ]
        started = time.time()
        proc = subprocess.run(cmd, cwd=str(REPO), capture_output=True)
        elapsed = round(time.time() - started, 3)
        stdout = proc.stdout.decode(errors="replace")
        stderr = proc.stderr.decode(errors="replace")
        out_log = log_dir / f"{name}.generated.out"
        err_log = log_dir / f"{name}.generated.err"
        out_log.write_text(stdout)
        err_log.write_text(stderr)

        emitted = proc.returncode == 0 and out_path.is_file()
        refusal_class, refusal_text = (
            ("none", None) if emitted else classify_refusal(stderr)
        )
        answer_sha = sha256_file(out_path) if emitted else None
        answer_bytes = out_path.stat().st_size if emitted else None
        metadata = variant.get("metadata") or {}
        row = {
            "operator": "instruction_substitution",
            "index": index,
            "name": name,
            "source_manifest": rel(SOURCE_MANIFEST),
            "source_manifest_variant_object": variant["object"],
            "source_manifest_variant_query": variant["generated_query"],
            "object": rel(obj_path),
            "object_sha256": obj_sha,
            "object_bytes": obj_path.stat().st_size,
            "query": rel(query_path),
            "query_sha256": query_sha,
            "query_bytes": query_path.stat().st_size,
            "derived_code_span": variant["derived_code_span"],
            "derived_exit_label": variant["derived_exit_label"],
            "substitution_kind": metadata.get("kind"),
            "substitution_index": metadata.get("index"),
            "substitution_original": metadata.get("original"),
            "substitution_replacement": metadata.get("replacement"),
            "source_xiic691_emitter_rc": variant["emitter_rc"],
            "source_xiic691_answer_sha256": variant.get("answer_sha256"),
            "source_xiic691_answer_bytes": variant.get("answer_bytes"),
            "emitter_command": cmd,
            "emitter_rc": proc.returncode,
            "emitted": emitted,
            "refusal_class": refusal_class,
            "refusal_text": refusal_text,
            "answer": rel(out_path) if emitted else None,
            "answer_sha256": answer_sha,
            "answer_bytes": answer_bytes,
            "stdout": stdout,
            "stderr": stderr,
            "stdout_log": rel(out_log),
            "stderr_log": rel(err_log),
            "elapsed_s": elapsed,
        }
        variants.append(row)
        print(f"[{index:03d}] rc={proc.returncode} emitted={emitted} "
              f"bytes={answer_bytes} sha={answer_sha} "
              f"kind={metadata.get('kind')}")

    after = freeze_state()
    manifest = {
        "manifest": rel(MANIFEST_OUT),
        "experiment": EXPERIMENT,
        "task": TASK,
        "source_manifest": rel(SOURCE_MANIFEST),
        "source_manifest_sha256": sha256_file(SOURCE_MANIFEST),
        "source_variant_manifest": "research/experiments/xcii691/variant-manifest.json",
        "freeze_before": before,
        "freeze_after": after,
        "freeze_unchanged": (
            before["frozen_json_sha256"] == after["frozen_json_sha256"]
            and [c["live_sha256"] for c in before["checks"]]
            == [c["live_sha256"] for c in after["checks"]]
        ),
        "variants": variants,
        "counts": {
            "total": len(variants),
            "emitted": sum(1 for v in variants if v["emitted"]),
            "refused": sum(1 for v in variants if not v["emitted"]),
        },
    }
    MANIFEST_OUT.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"wrote {rel(MANIFEST_OUT)} emitted={manifest['counts']['emitted']}"
          f"/{manifest['counts']['total']} freeze_unchanged="
          f"{manifest['freeze_unchanged']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
