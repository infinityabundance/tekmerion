#!/usr/bin/env python3
"""XCII.672 -- fresh-seed x86 bignum_madd schedule-reordering population.

This is a new adapted copy of the committed XCII.464/XCII.669 generator
machinery (``research/experiments/xcii464/generate_variants.py`` and
``asm_mutations.py`` are read-only inputs and are not modified).  It generates a
genuinely new schedule-reordering population for the frozen x86 ``bignum_madd``
implementation with fresh seed 6721, distinct from every prior madd/cmadd seed,
and deduplicates by object digest against the original object and every selected
object digest recorded in:

* ``research/experiments/xcii464/manifest.json`` (150 digests),
* ``research/experiments/xcii533/variant-manifest.json`` (150 digests),
* ``research/experiments/xcii534/generator-manifest.json`` (50 digests),
* ``research/experiments/xcii548/generator-manifest.json`` (148 digests),
* ``research/experiments/xcii669/generator-manifest.json`` (20 digests),
* ``research/experiments/xcii669/variant-manifest.json`` (47 digests).

Pipeline per candidate: cpp-preprocess the original source, run the conservative
independence-checked ``asm_mutations.generate_reorders`` with window 3 and a
200-candidate budget, assemble, check labels/branch targets/source control
instructions and decoded control flow, decode the object layout, generate the
variant query changing only the two layout numerals ``(word pc,span)`` and
``pc + exit``, and run the frozen release ``emit_x86`` once per selected variant
through ``tools/cap.sh --timeout 300 8G`` with an absolute
``TEKMERION_CAP_LEDGER``.  No kernel proof is run here; the sequential sealed
kernel sweep is run by ``run_sweep.py``.

Scratch output goes under ``.bench/xcii672/**`` (git-ignored); staged objects go
under ``.bench/s2n-bignum/x86/generic/bignum_madd_xcii672_*.o`` because the
emitter only reads objects under ``.bench/s2n-bignum``.
"""

import argparse
import difflib
import hashlib
import json
import os
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
sys.path.insert(0, str(REPO / "research/experiments/xcii464"))
import asm_mutations as am  # noqa: E402
import generate_variants as gv  # noqa: E402

# ---------------------------------------------------------------------------
# Fixed provenance / fresh schedule-reordering seed
# ---------------------------------------------------------------------------

EXPERIMENT = "XCII.672"
TAG = "xcii672"

# Fresh seed.  Prior madd seeds enumerated from the committed manifests:
#   XCII.464: 464, 4641, 4661
#   XCII.533: 5331, 5332, 5333
#   XCII.534: 5334
#   XCII.548: 5334, 5335, 5336
#   XCII.669: 6692
# (The XCII.655/664/666 seeds 6551-6553, 6641-6643, 6661-6663 are cmadd, not
# madd; they are avoided as well.)
SEED_REORDER = 6721
PRIOR_MADD_SEEDS = {
    464, 4641, 4661, 5331, 5332, 5333, 5334, 5335, 5336, 6692,
}
PRIOR_CMADD_SEEDS = {
    6551, 6552, 6553, 6641, 6642, 6643, 6661, 6662, 6663,
}
if SEED_REORDER in PRIOR_MADD_SEEDS | PRIOR_CMADD_SEEDS:
    raise SystemExit(f"generate_madd_variants: seed {SEED_REORDER} is not fresh")

REORDER_WINDOW = 3
REORDER_TARGET = 20
REORDER_CANDIDATE_TARGET = 200
ENDBR64_BYTES = 4

TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"
THEOREM = "BIGNUM_MADD_CORRECT"
OP = "madd"

ORIGINAL_SRC = REPO / ".bench/s2n-bignum/x86/generic/bignum_madd.S"
ORIGINAL_OBJ = REPO / ".bench/s2n-bignum/x86/generic/bignum_madd.o"
INCLUDE = REPO / ".bench/s2n-bignum/include"
FROZEN_QUERY = REPO / ".bench/xcii339/x86madd/query.txt"
EMIT = REPO / "target/release/emit_x86"
FROZEN_JSON = REPO / "research/sealed/frozen.json"
CARGO_LOCK = REPO / "Cargo.lock"
CAP_TOOL = REPO / "tools/cap.sh"
LEDGER = REPO / ".bench/xcii672/sessions.jsonl"

DEFAULT_OUT_ROOT = REPO / ".bench/xcii672"
DEFAULT_MANIFEST = HERE.parent / "generator-manifest.json"
DEFAULT_S2N_OBJ_DIR = REPO / ".bench/s2n-bignum/x86/generic"

PRIOR_MANIFESTS = {
    "prior-xcii464-manifest": (
        REPO / "research/experiments/xcii464/manifest.json"
    ),
    "prior-xcii533-variant": (
        REPO / "research/experiments/xcii533/variant-manifest.json"
    ),
    "prior-xcii534-generator": (
        REPO / "research/experiments/xcii534/generator-manifest.json"
    ),
    "prior-xcii548-generator": (
        REPO / "research/experiments/xcii548/generator-manifest.json"
    ),
    "prior-xcii669-generator": (
        REPO / "research/experiments/xcii669/generator-manifest.json"
    ),
    "prior-xcii669-variant": (
        REPO / "research/experiments/xcii669/variant-manifest.json"
    ),
}

EXPECTED_ORIGINAL_SRC_SHA256 = (
    "731e447230bccb2bdcb5c914cd89917d7245a99858d7c09cb9950c657c345a4e"
)
EXPECTED_ORIGINAL_OBJ_SHA256 = (
    "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80"
)
EXPECTED_FROZEN_QUERY_SHA256 = (
    "2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18"
)
EXPECTED_EMITTER_SHA256 = (
    "03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446"
)
EXPECTED_EMIT_SHA256 = (
    "ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3"
)
EXPECTED_CARGO_LOCK_SHA256 = (
    "259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d"
)
EXPECTED_BASELINE_ANSWER_SHA256 = (
    "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927"
)
EXPECTED_BASELINE_ANSWER_BYTES = 169177

SPAN_RE = re.compile(r"\(word pc,(0x[0-9a-f]+)\)")
EXIT_RE = re.compile(r"read RIP s = word \(pc \+ (0x[0-9a-f]+)\)")
LABEL_LINE_RE = re.compile(r"^([0-9a-f]+) <([^>]+)>:$")
INSN_LINE_RE = re.compile(r"^\s*([0-9a-f]+):\s+([A-Za-z0-9_.]+)\s*(.*)$")

OUT_ROOT = DEFAULT_OUT_ROOT
MANIFEST = DEFAULT_MANIFEST
PRIOR_DIGESTS = set()
PRIOR_DIGEST_SOURCES = {}
S2N_OBJ_DIR = DEFAULT_S2N_OBJ_DIR
BENCH = OUT_ROOT
SRC_DIR = BENCH / "src"
OBJ_DIR = BENCH / "obj"
ANS_DIR = BENCH / "answer"
LOG_DIR = BENCH / "logs"
QUERY_DIR = BENCH / "query"
PRE_DIR = BENCH / "pre"


def die(message):
    print(f"generate_madd_variants: {message} (refusing; nothing is fetched)",
          file=sys.stderr)
    raise SystemExit(2)


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256_file(path):
    return sha256_bytes(Path(path).read_bytes())


def rel(path):
    try:
        return str(Path(path).resolve().relative_to(REPO))
    except ValueError:
        return str(path)


def _abspath(path):
    path = Path(path)
    return path.resolve() if path.is_absolute() else (REPO / path).resolve()


def configure_paths(out_root=None, manifest_path=None):
    global OUT_ROOT, MANIFEST, BENCH, SRC_DIR, OBJ_DIR, ANS_DIR, LOG_DIR
    global QUERY_DIR, PRE_DIR, S2N_OBJ_DIR
    OUT_ROOT = DEFAULT_OUT_ROOT if out_root is None else _abspath(out_root)
    MANIFEST = DEFAULT_MANIFEST if manifest_path is None else _abspath(manifest_path)
    BENCH = OUT_ROOT
    SRC_DIR = BENCH / "src"
    OBJ_DIR = BENCH / "obj"
    ANS_DIR = BENCH / "answer"
    LOG_DIR = BENCH / "logs"
    QUERY_DIR = BENCH / "query"
    PRE_DIR = BENCH / "pre"
    S2N_OBJ_DIR = DEFAULT_S2N_OBJ_DIR


def need_file(path, label):
    if not Path(path).is_file():
        die(f"missing input {label}: {path}")


def need_tool(path, label):
    if not (os.path.isfile(path) and os.access(path, os.X_OK)):
        die(f"missing executable {label}: {path}")


def check_inputs():
    need_file(ORIGINAL_SRC, "original madd source")
    need_file(ORIGINAL_OBJ, "original madd object")
    need_file(INCLUDE / "_internal_s2n_bignum_x86.h", "include header")
    need_file(FROZEN_QUERY, "frozen madd query")
    need_file(FROZEN_JSON, "sealed frozen.json")
    need_file(CARGO_LOCK, "Cargo.lock")
    for kind, manifest in PRIOR_MANIFESTS.items():
        need_file(manifest, f"prior manifest ({kind})")
    need_tool(EMIT, "frozen emit_x86")
    need_tool(CAP_TOOL, "tools/cap.sh")
    for tool, label in ((gv.GCC, "gcc"), (gv.AS, "as"),
                        (gv.OBJDUMP, "objdump")):
        need_tool(tool, label)


def _digests_from_manifest(data):
    """Collect object_sha256 values from either manifest shape."""
    digests = set()
    if isinstance(data.get("variants"), list):
        for variant in data["variants"]:
            sha = variant.get("object_sha256")
            if isinstance(sha, str) and len(sha) == 64:
                digests.add(sha)
    for block in data.get("operators", {}).values():
        for variant in block.get("variants", []):
            sha = variant.get("object_sha256")
            if isinstance(sha, str) and len(sha) == 64:
                digests.add(sha)
    return digests


def load_prior_digest_sources(manifests=None):
    """Object digests selected in prior manifests, mapped to manifest labels."""
    manifests = PRIOR_MANIFESTS if manifests is None else manifests
    per_manifest = {}
    sources = {}
    for kind, path in manifests.items():
        if not Path(path).is_file():
            die(f"missing prior manifest ({kind}): {path}")
        data = json.loads(Path(path).read_text())
        digests = _digests_from_manifest(data)
        if not digests:
            die(f"prior manifest names no object digests ({kind}): {path}")
        per_manifest[kind] = digests
        for sha in digests:
            sources.setdefault(sha, set()).add(kind)
    return sources, per_manifest


def load_prior_digests(manifests=None):
    sources, _ = load_prior_digest_sources(manifests)
    return set(sources)


# ---------------------------------------------------------------------------
# Freeze verification
# ---------------------------------------------------------------------------


def verify_frozen():
    """Verify live frozen binaries/lock match research/sealed/frozen.json."""
    frozen = json.loads(FROZEN_JSON.read_text())
    bins = {entry["name"]: entry for entry in frozen["engine_binaries"]}
    checks = []

    def add(path, expected_sha, expected_bytes=None, label=""):
        live_sha = sha256_file(path)
        live_bytes = Path(path).stat().st_size
        ok = live_sha == expected_sha
        if expected_bytes is not None:
            ok = ok and live_bytes == expected_bytes
        checks.append({
            "label": label,
            "path": rel(path),
            "expected_sha256": expected_sha,
            "live_sha256": live_sha,
            "expected_bytes": expected_bytes,
            "live_bytes": live_bytes,
            "match": ok,
        })

    emit_x86 = bins["emit_x86"]
    emit = bins["emit"]
    lock = frozen["cargo_lock"]
    add(Path(REPO) / emit_x86["path"], emit_x86["sha256"],
        emit_x86["bytes"], "emit_x86")
    add(Path(REPO) / emit["path"], emit["sha256"], emit["bytes"], "emit")
    add(CARGO_LOCK, lock["sha256"], lock["bytes"], "Cargo.lock")
    if not all(c["match"] for c in checks):
        bad = ", ".join(c["label"] for c in checks if not c["match"])
        die(f"live freeze does not match {rel(FROZEN_JSON)}: {bad}")
    if sha256_file(EMIT) != EXPECTED_EMITTER_SHA256:
        die("emit_x86 does not match the frozen sha256 in the brief")
    if sha256_file(Path(REPO) / emit["path"]) != EXPECTED_EMIT_SHA256:
        die("emit does not match the frozen sha256 in the brief")
    if sha256_file(CARGO_LOCK) != EXPECTED_CARGO_LOCK_SHA256:
        die("Cargo.lock does not match the frozen sha256 in the brief")
    rev = subprocess.run(["git", "--no-pager", "rev-parse", "HEAD"],
                         cwd=str(REPO), capture_output=True, text=True)
    return {
        "frozen_json": rel(FROZEN_JSON),
        "frozen_json_sha256": sha256_file(FROZEN_JSON),
        "git_revision": rev.stdout.strip() if rev.returncode == 0 else None,
        "checks": checks,
        "match": True,
    }


# ---------------------------------------------------------------------------
# Layout derivation and generated query (madd: span=ret+1, exit=ret-10)
# ---------------------------------------------------------------------------


def parse_frozen_layout(text):
    spans = SPAN_RE.findall(text)
    if len(spans) != 1:
        raise RuntimeError(f"expected one (word pc,0x...) span token, found {spans}")
    exits = EXIT_RE.findall(text)
    if len(exits) != 1:
        raise RuntimeError(f"expected one exit-RIP offset token, found {exits}")
    return int(spans[0], 16), int(exits[0], 16)


def generate_madd_query(frozen_text, span, exit_label):
    old_span, old_exit = parse_frozen_layout(frozen_text)
    span_token = f"(word pc,0x{old_span:x})"
    exit_token = f"pc + 0x{old_exit:x}"
    if frozen_text.count(span_token) != 1 or frozen_text.count(exit_token) != 1:
        raise RuntimeError("frozen layout tokens are not unique")
    query = frozen_text.replace(span_token, f"(word pc,0x{span:x})")
    query = query.replace(exit_token, f"pc + 0x{exit_label:x}")
    if len(query.splitlines()) != len(frozen_text.splitlines()):
        raise RuntimeError("generated query changed the line count")
    changed = sum(1 for a, b in zip(frozen_text.splitlines(), query.splitlines())
                  if a != b)
    same = span == old_span and exit_label == old_exit
    if changed != (0 if same else 2):
        raise RuntimeError(f"generated query changed {changed} lines")
    new_span, new_exit = parse_frozen_layout(query)
    if new_span != span or new_exit != exit_label:
        raise RuntimeError("generated query layout numerals did not round-trip")
    if query.replace(f"(word pc,0x{span:x})", span_token).replace(
            f"pc + 0x{exit_label:x}", exit_token) != frozen_text:
        raise RuntimeError("generated query changed terms other than the two layout numerals")
    return query


def derive_layout(obj_path):
    ret_full, ret_stripped, text_size = gv.decode_layout(obj_path)
    return {
        "ret_full": ret_full,
        "ret_stripped": ret_stripped,
        "text_size": text_size,
        "span": ret_stripped + 1,
        "exit_label": ret_stripped - 10,
    }


# ---------------------------------------------------------------------------
# Capped frozen emitter invocation
# ---------------------------------------------------------------------------

EMIT_TIMEOUT = "300"
CAP = "8G"


def emitter_argv(obj_path, query_path, out_path):
    return [
        str(EMIT),
        "--task", TASK,
        "--query", str(query_path),
        "--object", str(obj_path),
        "--mode", "answer",
        "--out", str(out_path),
    ]


def capped_emitter_command(obj_path, query_path, out_path):
    return [
        str(CAP_TOOL), "--timeout", EMIT_TIMEOUT, CAP, "--",
        *emitter_argv(obj_path, query_path, out_path),
    ]


def run_emitter_capped(obj_path, query_path, out_path):
    command = capped_emitter_command(obj_path, query_path, out_path)
    env = dict(os.environ)
    env["TEKMERION_CAP_LEDGER"] = str(LEDGER.resolve())
    proc = subprocess.run(command, cwd=str(REPO), capture_output=True, env=env)
    return (command, proc.returncode, proc.stdout.decode(errors="replace"),
            proc.stderr.decode(errors="replace"))


def classify_refusal(stderr):
    text = stderr.strip()
    if not text:
        return "none"
    base = gv.classify_refusal(text)
    if base != "other-error":
        return base
    low = text.lower()
    if "deferred-op" in low:
        return "deferred-op"
    if "refused:" in low:
        return "refused-other"
    return "other-error"


# ---------------------------------------------------------------------------
# Conservative schedule specs (reuse xcii464 asm_mutations)
# ---------------------------------------------------------------------------


def schedule_reordering_specs(plain_text, seed, window, n_candidates):
    items = am.parse(plain_text)
    for spec in am.generate_reorders(items, seed, n_candidates, window):
        spec["meta"]["operator"] = "schedule_reordering"
        spec["meta"]["window"] = window
        spec["meta"]["seed"] = seed
        spec["meta"]["source_diff"] = "".join(difflib.unified_diff(
            plain_text.splitlines(keepends=True),
            spec["source"].splitlines(keepends=True),
            fromfile="bignum_madd.clean.S",
            tofile="bignum_madd_reordered.S",
        ))
        yield spec


# ---------------------------------------------------------------------------
# Control-flow and label integrity checks
# ---------------------------------------------------------------------------


def source_control_signature(items):
    labels = []
    control = []
    for item in items:
        text = item["text"].strip()
        if item["kind"] == "fixed" and text.endswith(":") and not text.startswith("."):
            labels.append(text[:-1])
        if item["kind"] == "instr" and item.get("control"):
            control.append((item["mnem"], tuple(item.get("operands", []))))
    return {"labels": labels, "control": control}


def object_control_signature(obj_path):
    proc = subprocess.run(
        [gv.OBJDUMP, "-d", "--no-show-raw-insn", str(obj_path)],
        capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(f"objdump failed for {obj_path}: {proc.stderr}")
    labels, edges = [], []
    for line in proc.stdout.splitlines():
        m = LABEL_LINE_RE.match(line.strip())
        if m:
            labels.append(m.group(2))
            continue
        m = INSN_LINE_RE.match(line)
        if not m:
            continue
        mnem, rest = m.group(2).lower(), m.group(3)
        if mnem.startswith("j") or mnem in {"call", "ret", "retq", "loop"}:
            target = None
            tm = re.search(r"<([^>]+)>", rest)
            if tm:
                target = tm.group(1)
            edges.append((mnem, target))
    return {"labels": labels, "edges": edges}


def preprocess_clean(src_path):
    proc = subprocess.run([gv.GCC, "-E", f"-I{INCLUDE}", str(src_path)],
                          capture_output=True)
    if proc.returncode != 0:
        raise RuntimeError(proc.stderr.decode(errors="replace"))
    return am.clean_preprocessed(proc.stdout.decode(errors="replace"))


# ---------------------------------------------------------------------------
# Population generation
# ---------------------------------------------------------------------------


def process_operator(name, description, specs, target, base_items, base_obj_sig,
                     base_source_sig, global_seen, base_text_size, base_ret):
    variants = []
    duplicates = []
    assemble_failures = []
    source_checks_failures = []
    layout_failures = []
    control_flow_failures = []
    attempted = 0
    consumed = 0

    for cand_index, spec in enumerate(specs):
        if target is not None and len(variants) >= target:
            break
        attempted += 1
        consumed = cand_index + 1
        index = len(variants)
        src_path = SRC_DIR / f"{name}_{index:03d}.S"
        obj_path = OBJ_DIR / f"{name}_{index:03d}.o"
        src_path.write_text(spec["source"])

        ok, err = gv.assemble(src_path, obj_path)
        if not ok:
            assemble_failures.append({
                "candidate_index": cand_index,
                "error": err.strip(),
                "meta": spec["meta"],
            })
            continue
        obj_sha = sha256_file(obj_path)
        if obj_sha in global_seen:
            prior_kinds = sorted(PRIOR_DIGEST_SOURCES.get(obj_sha, []))
            if obj_sha == base_obj_sig["sha256"]:
                dup_kind = "original"
            elif prior_kinds:
                dup_kind = "prior-manifest"
            else:
                dup_kind = "previously-selected-this-run"
            duplicates.append({
                "candidate_index": cand_index,
                "object_sha256": obj_sha,
                "kind": dup_kind,
                "prior_manifest_kinds": prior_kinds,
                "meta": spec["meta"],
            })
            continue

        # Source-level labels / branch targets / control instructions must be
        # exactly those of the original preprocessed madd.
        try:
            clean_text = preprocess_clean(src_path)
            var_items = am.parse(clean_text)
            var_source_sig = source_control_signature(var_items)
            base_labels, base_targets = gv.labels_and_targets(base_items)
            var_labels, var_targets = gv.labels_and_targets(var_items)
        except Exception as exc:  # noqa: BLE001
            source_checks_failures.append({
                "candidate_index": cand_index,
                "error": str(exc),
                "meta": spec["meta"],
            })
            continue
        if (var_labels != base_labels or var_targets != base_targets
                or var_source_sig != base_source_sig):
            source_checks_failures.append({
                "candidate_index": cand_index,
                "error": "labels-targets-or-control-changed",
                "meta": spec["meta"],
            })
            continue

        # Decoded layout (requires endbr64 and exactly one ret).
        try:
            layout = derive_layout(obj_path)
        except Exception as exc:  # noqa: BLE001
            layout_failures.append({
                "candidate_index": cand_index,
                "error": str(exc),
                "meta": spec["meta"],
            })
            continue

        # Disassembly-level control-flow / label preservation.
        try:
            var_obj_sig = object_control_signature(obj_path)
        except Exception as exc:  # noqa: BLE001
            control_flow_failures.append({
                "candidate_index": cand_index,
                "error": str(exc),
                "meta": spec["meta"],
            })
            continue
        if (var_obj_sig["labels"] != base_obj_sig["labels"]
                or var_obj_sig["edges"] != base_obj_sig["edges"]):
            control_flow_failures.append({
                "candidate_index": cand_index,
                "error": "object-labels-or-control-flow-changed",
                "meta": spec["meta"],
            })
            continue

        # Selected: register digest globally, stage under .bench/s2n-bignum,
        # generate the query and run the frozen emitter once (capped).
        global_seen.add(obj_sha)
        staged_obj = S2N_OBJ_DIR / f"bignum_madd_{TAG}_{name}_{index:03d}.o"
        staged_obj.write_bytes(obj_path.read_bytes())
        query_path = QUERY_DIR / f"{name}_{index:03d}.query"
        frozen_text = FROZEN_QUERY.read_text()
        gen_query_text = generate_madd_query(
            frozen_text, layout["span"], layout["exit_label"])
        query_path.write_text(gen_query_text)

        answer_path = ANS_DIR / f"{name}_{index:03d}.answer"
        cmd, rc, out, err = run_emitter_capped(
            staged_obj.resolve(), query_path.resolve(), answer_path.resolve())
        (LOG_DIR / f"{name}_{index:03d}.answer.out").write_text(out)
        (LOG_DIR / f"{name}_{index:03d}.answer.err").write_text(err)
        route_lines = [line for line in out.splitlines()
                       if line.startswith("ROUTE_REASON")]
        wrote = next((line for line in out.splitlines()
                      if line.startswith("wrote ")), None)
        answer_sha = answer_bytes = None
        if rc == 0 and answer_path.is_file():
            data = answer_path.read_bytes()
            answer_sha = sha256_bytes(data)
            answer_bytes = len(data)
        elif answer_path.exists():
            answer_path.unlink()
        refusal_class = None if rc == 0 else classify_refusal(err)
        refusal_text = None if rc == 0 else err.strip()
        cap_line = next((line for line in err.splitlines()
                         if line.startswith("cap.sh:")), None)

        entry = {
            "operator": name,
            "index": index,
            "candidate_index": cand_index,
            "attempt": attempted - 1,
            "source": rel(src_path),
            "source_sha256": sha256_file(src_path),
            "local_object": rel(obj_path),
            "object": rel(staged_obj),
            "object_sha256": obj_sha,
            "object_bytes": staged_obj.stat().st_size,
            "text_size": f"0x{layout['text_size']:x}",
            "ret_full_offset": f"0x{layout['ret_full']:x}",
            "ret_stripped_offset": f"0x{layout['ret_stripped']:x}",
            "derived_code_span": f"0x{layout['span']:x}",
            "derived_exit_label": f"0x{layout['exit_label']:x}",
            "layout_changed": not (
                layout["text_size"] == base_text_size
                and layout["ret_stripped"] == base_ret),
            "generated_query": rel(query_path),
            "generated_query_sha256": sha256_file(query_path),
            "generated_query_equals_frozen": gen_query_text == frozen_text,
            "emitter_command": cmd,
            "emitter_rc": rc,
            "emitter_cap_line": cap_line,
            "emitter_stdout": rel(LOG_DIR / f"{name}_{index:03d}.answer.out"),
            "emitter_stderr": rel(LOG_DIR / f"{name}_{index:03d}.answer.err"),
            "route_lines": route_lines,
            "wrote": wrote,
            "answer": rel(answer_path) if rc == 0 else None,
            "answer_sha256": answer_sha,
            "answer_bytes": answer_bytes,
            "refusal_class": refusal_class,
            "refusal_text": refusal_text,
            "metadata": spec["meta"],
            "labels_and_targets_preserved": True,
            "object_control_flow_preserved": True,
        }
        variants.append(entry)

        status = "emitted" if rc == 0 else (refusal_class or "refused")
        print(f"[{name}] variant {index:03d} (cand {cand_index:03d}): "
              f"ret=0x{layout['ret_stripped']:x} span=0x{layout['span']:x} "
              f"exit=0x{layout['exit_label']:x} object={obj_sha[:12]} "
              f"{status}", flush=True)

    if target is not None and len(variants) < target:
        print(f"generate_madd_variants: WARNING {name}: only {len(variants)}/"
              f"{target} sound distinct variants from {len(specs)} candidates",
              file=sys.stderr)

    emitted = [v for v in variants if v["emitter_rc"] == 0]
    refused = [v for v in variants if v["emitter_rc"] != 0]
    refusal_counts = {}
    for v in refused:
        key = v["refusal_class"]
        refusal_counts[key] = refusal_counts.get(key, 0) + 1
    answer_hashes = {}
    for v in emitted:
        answer_hashes.setdefault(v["answer_sha256"], []).append(v["index"])
    duplicate_answers = {h: idx for h, idx in answer_hashes.items() if len(idx) > 1}

    result = {
        "description": description,
        "target": target,
        "candidates_generated": len(specs),
        "candidates_consumed": consumed,
        "attempts": attempted,
        "assembled_ok": attempted - len(assemble_failures),
        "distinct_selected": len(variants),
        "skipped_total": (len(duplicates) + len(assemble_failures)
                          + len(source_checks_failures) + len(layout_failures)
                          + len(control_flow_failures)),
        "duplicates_skipped": duplicates,
        "assemble_failures": assemble_failures,
        "source_checks_failures": source_checks_failures,
        "layout_failures": layout_failures,
        "control_flow_failures": control_flow_failures,
        "emitted": len(emitted),
        "refused": len(refused),
        "emission_pass_rate": {
            "emitted_over_total": f"{len(emitted)}/{len(variants)}",
            "percent": round(100.0 * len(emitted) / len(variants), 2)
            if variants else 0.0,
        },
        "refusal_class_counts": refusal_counts,
        "distinct_answer_hashes": len(answer_hashes),
        "duplicate_answer_groups": duplicate_answers,
        "variants": variants,
    }
    return result


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed-reorder", type=int,
                        default=_env_int("TEKMERION_SEED_REORDER", SEED_REORDER))
    parser.add_argument("--out-root", default=os.environ.get("TEKMERION_OUT_ROOT"))
    parser.add_argument("--manifest", default=os.environ.get("TEKMERION_MANIFEST"))
    return parser.parse_args(argv)


def _env_int(name, default):
    value = os.environ.get(name)
    return default if value is None else int(value)


def main(argv=None):
    args = parse_args(argv)
    configure_paths(args.out_root, args.manifest)
    if args.seed_reorder != SEED_REORDER:
        die(f"seed {args.seed_reorder} differs from the fixed fresh seed "
            f"{SEED_REORDER}")
    if args.seed_reorder in PRIOR_MADD_SEEDS | PRIOR_CMADD_SEEDS:
        die(f"seed {args.seed_reorder} is not fresh")

    check_inputs()
    for directory in (SRC_DIR, OBJ_DIR, ANS_DIR, LOG_DIR, QUERY_DIR, PRE_DIR,
                      S2N_OBJ_DIR):
        directory.mkdir(parents=True, exist_ok=True)
    MANIFEST.parent.mkdir(parents=True, exist_ok=True)
    LEDGER.parent.mkdir(parents=True, exist_ok=True)

    # Clean only this experiment's fresh schedule objects/artefacts.
    for stale in S2N_OBJ_DIR.glob(f"bignum_madd_{TAG}_schedule_reordering_*.o"):
        stale.unlink()
    for directory, pattern in (
        (SRC_DIR, "*.S"), (OBJ_DIR, "*.o"), (ANS_DIR, "*.answer"),
        (LOG_DIR, "*"), (QUERY_DIR, "*.query"), (PRE_DIR, "*"),
    ):
        for stale in directory.glob(pattern):
            if stale.is_file():
                stale.unlink()

    freeze_before = verify_frozen()
    if sha256_file(ORIGINAL_SRC) != EXPECTED_ORIGINAL_SRC_SHA256:
        die("original bignum_madd.S sha256 differs from the brief")
    if sha256_file(ORIGINAL_OBJ) != EXPECTED_ORIGINAL_OBJ_SHA256:
        die("original bignum_madd.o sha256 differs from the brief")
    if sha256_file(FROZEN_QUERY) != EXPECTED_FROZEN_QUERY_SHA256:
        die("frozen madd statement sha256 differs from the brief")

    original_text = ORIGINAL_SRC.read_text()
    frozen_text = FROZEN_QUERY.read_text()
    original_obj_sha = sha256_file(ORIGINAL_OBJ)

    # Layout derivation on the original object vs the frozen query.
    base_layout = derive_layout(ORIGINAL_OBJ)
    frozen_span, frozen_exit = parse_frozen_layout(frozen_text)
    if base_layout["ret_full"] != 0x92 or base_layout["ret_stripped"] != 0x8e:
        die(f"unexpected original ret offsets: {base_layout}")
    if frozen_span != base_layout["span"] or frozen_exit != base_layout["exit_label"]:
        die(f"original layout does not match frozen query: "
            f"object=({base_layout['span']:#x},{base_layout['exit_label']:#x}) "
            f"query=({frozen_span:#x},{frozen_exit:#x})")
    if generate_madd_query(frozen_text, frozen_span, frozen_exit) != frozen_text:
        die("generated original query is not byte-identical to the frozen query")
    if base_layout["text_size"] - ENDBR64_BYTES != frozen_span:
        die("original .text size minus endbr64 does not equal the frozen span")

    # Preprocess original: must assemble byte-identically to the sealed object.
    pre = subprocess.run([gv.GCC, "-E", f"-I{INCLUDE}", str(ORIGINAL_SRC)],
                         capture_output=True)
    if pre.returncode != 0:
        die(f"preprocessing failed: {pre.stderr.decode(errors='replace')}")
    plain_text = am.clean_preprocessed(pre.stdout.decode(errors="replace"))
    plain_path = PRE_DIR / "original.clean.S"
    plain_path.write_text(plain_text)
    pre_obj = PRE_DIR / "original.clean.o"
    ok, err = gv.assemble(plain_path, pre_obj)
    if not ok:
        die(f"preprocessed original failed to assemble: {err}")
    if sha256_file(pre_obj) != original_obj_sha:
        die("preprocessed original does not assemble byte-identically to the sealed object")

    base_items = am.parse(plain_text)
    base_source_sig = source_control_signature(base_items)
    base_obj_sig = object_control_signature(ORIGINAL_OBJ)
    base_obj_sig["sha256"] = original_obj_sha

    # Baseline emission with the frozen query (capped).
    baseline_answer = ANS_DIR / "original.answer"
    base_cmd, base_rc, base_out, base_err = run_emitter_capped(
        ORIGINAL_OBJ.resolve(), FROZEN_QUERY.resolve(), baseline_answer.resolve())
    (LOG_DIR / "original.out").write_text(base_out)
    (LOG_DIR / "original.err").write_text(base_err)
    if base_rc != 0:
        die(f"baseline emitter failed rc={base_rc}: {base_err.strip()}")
    base_answer_sha = sha256_file(baseline_answer)
    base_answer_bytes = baseline_answer.stat().st_size
    if base_answer_sha != EXPECTED_BASELINE_ANSWER_SHA256:
        die(f"baseline answer sha256 {base_answer_sha} differs from sealed original "
            f"{EXPECTED_BASELINE_ANSWER_SHA256}")
    if base_answer_bytes != EXPECTED_BASELINE_ANSWER_BYTES:
        die(f"baseline answer bytes {base_answer_bytes} differ from sealed original "
            f"{EXPECTED_BASELINE_ANSWER_BYTES}")

    global PRIOR_DIGESTS, PRIOR_DIGEST_SOURCES
    prior_sources, prior_per_manifest = load_prior_digest_sources()
    PRIOR_DIGEST_SOURCES = prior_sources
    PRIOR_DIGESTS = set(prior_sources)
    prior_digests = PRIOR_DIGESTS
    global_seen = {original_obj_sha} | prior_digests

    reorder_specs = list(schedule_reordering_specs(
        plain_text, args.seed_reorder, REORDER_WINDOW, REORDER_CANDIDATE_TARGET))
    print(f"schedule_reordering: {len(reorder_specs)} candidates "
          f"(seed={args.seed_reorder}, window={REORDER_WINDOW}, "
          f"target={REORDER_TARGET})", flush=True)

    operators = {}
    operators["schedule_reordering"] = process_operator(
        description=(
            "asm_mutations.generate_reorders with conservative independence "
            "checker, window 3, fresh seed 6721, object-digest dedupe against "
            "the original object and the XCII.464/533/534/548/669 manifests"),
        name="schedule_reordering",
        specs=reorder_specs,
        target=REORDER_TARGET,
        base_items=base_items,
        base_obj_sig=base_obj_sig,
        base_source_sig=base_source_sig,
        global_seen=global_seen,
        base_text_size=base_layout["text_size"],
        base_ret=base_layout["ret_stripped"],
    )

    freeze_after = verify_frozen()
    freeze_identical = (
        [c["live_sha256"] for c in freeze_before["checks"]]
        == [c["live_sha256"] for c in freeze_after["checks"]]
        and freeze_before["git_revision"] == freeze_after["git_revision"]
    )
    if not freeze_identical:
        die("live freeze changed during generation")

    all_variants = [v for op in operators.values() for v in op["variants"]]
    all_digests = [v["object_sha256"] for v in all_variants]
    digest_counts = Counter(all_digests)
    repeated = {d: n for d, n in digest_counts.items() if n > 1}
    if repeated:
        die(f"duplicate object digests across selected variants: {repeated}")
    if original_obj_sha in all_digests:
        die("a mutated variant object equals the original object digest")

    manifest = {
        "experiment": EXPERIMENT,
        "task": ("XCII.672 fresh-seed x86.bignum_madd.BIGNUM_MADD_CORRECT "
                 "schedule-reordering population (emission only)"),
        "generator": rel(HERE),
        "generator_sha256": sha256_file(HERE),
        "operators_order": ["schedule_reordering"],
        "seeds": {
            "schedule_reordering": args.seed_reorder,
            "reorder_window": REORDER_WINDOW,
            "fresh_seed_note": (
                "distinct from prior madd seeds {464, 4641, 4661, 5331, 5332, "
                "5333, 5334, 5335, 5336, 6692} (XCII.533 also 5333; "
                "XCII.534/548 use 5334; XCII.548 uses 5335/5336; XCII.669 uses "
                "6692) and cmadd seeds {6551, 6552, 6553, 6641, 6642, 6643, "
                "6661, 6662, 6663}"),
            "prior_madd_seeds": sorted(PRIOR_MADD_SEEDS),
            "prior_cmadd_seeds": sorted(PRIOR_CMADD_SEEDS),
        },
        "targets": {
            "schedule_reordering": REORDER_TARGET,
            "schedule_reordering_candidate_budget": REORDER_CANDIDATE_TARGET,
        },
        "provenance": {
            "original_source": rel(ORIGINAL_SRC),
            "original_source_sha256": sha256_file(ORIGINAL_SRC),
            "original_object": rel(ORIGINAL_OBJ),
            "original_object_sha256": original_obj_sha,
            "frozen_query": rel(FROZEN_QUERY),
            "frozen_query_sha256": sha256_file(FROZEN_QUERY),
            "include_dir": rel(INCLUDE),
            "emitter": rel(EMIT),
            "emitter_sha256": sha256_file(EMIT),
            "emitter_bytes": EMIT.stat().st_size,
            "emitter_cli": ("emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT "
                            "--query <query> --object <object> --mode answer --out <out>"),
            "emitter_capped_via": f"tools/cap.sh --timeout {EMIT_TIMEOUT} {CAP}",
            "emitter_cap_ledger": rel(LEDGER),
            "preprocessed_plain": rel(plain_path),
            "preprocessed_sha256": sha256_file(plain_path),
            "preprocessed_assembles_byte_identical": True,
        },
        "freeze_before": freeze_before,
        "freeze_after": freeze_after,
        "freeze_identical_before_after": freeze_identical,
        "layout_derivation": {
            "endbr64_bytes_stripped": ENDBR64_BYTES,
            "original_ret_full_offset": f"0x{base_layout['ret_full']:x}",
            "original_ret_stripped_offset": f"0x{base_layout['ret_stripped']:x}",
            "original_text_size": f"0x{base_layout['text_size']:x}",
            "span_delta": "span = ret_stripped + 1",
            "exit_delta": "exit = ret_stripped - 10 (six fixed pops)",
            "frozen_span": f"0x{frozen_span:x}",
            "frozen_exit": f"0x{frozen_exit:x}",
            "verified_on_original": True,
            "original_generated_query_equals_frozen": True,
        },
        "baseline_original": {
            "object": rel(ORIGINAL_OBJ),
            "object_sha256": original_obj_sha,
            "query": rel(FROZEN_QUERY),
            "query_sha256": sha256_file(FROZEN_QUERY),
            "emitter_command": base_cmd,
            "rc": base_rc,
            "answer": rel(baseline_answer),
            "answer_sha256": base_answer_sha,
            "answer_bytes": base_answer_bytes,
        },
        "operators": operators,
        "dedupe": {
            "global_initial_digest": original_obj_sha,
            "prior_manifests": [
                {
                    "kind": kind,
                    "path": rel(path),
                    "sha256": sha256_file(path),
                    "digests_count": len(prior_per_manifest[kind]),
                }
                for kind, path in PRIOR_MANIFESTS.items()
            ],
            "prior_manifests_note": (
                "object-digest dedupe against the original object and every "
                "selected object digest in the XCII.464 manifest, XCII.533 "
                "variant manifest, XCII.534 generator manifest, XCII.548 "
                "generator manifest, XCII.669 generator manifest and XCII.669 "
                "variant manifest"),
            "prior_digests_count": len(prior_digests),
            "prior_digests_per_manifest": {
                kind: sorted(prior_per_manifest[kind])
                for kind in PRIOR_MANIFESTS
            },
            "prior_digests_union_count": len(prior_digests),
            "prior_digests": sorted(prior_digests),
            "total_selected": len(all_variants),
            "distinct_object_digests": len(digest_counts),
            "all_distinct": not repeated,
            "original_not_in_variants": original_obj_sha not in all_digests,
            "prior_overlap_selected": len(set(all_digests) & prior_digests),
            "duplicates_skipped_by_kind": {
                kind: sum(1 for op in operators.values()
                          for dup in op["duplicates_skipped"]
                          if dup["kind"] == kind)
                for kind in ("original", "prior-manifest",
                             "previously-selected-this-run")
            },
        },
        "kernel_verdict": ("NOT RUN here -- emission only; the sequential sealed "
                           "kernel sweep is run by run_sweep.py"),
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2) + "\n")

    print()
    for name in manifest["operators_order"]:
        block = operators[name]
        print(f"{name:26s} attempts={block['attempts']} "
              f"generated={block['candidates_generated']} "
              f"consumed={block['candidates_consumed']} "
              f"selected={block['distinct_selected']} "
              f"emitted={block['emitted']} refused={block['refused']} "
              f"duplicates={len(block['duplicates_skipped'])} "
              f"skipped={block['skipped_total']} "
              f"classes={block['refusal_class_counts']}")
    print(f"total_variants={len(all_variants)} distinct={len(digest_counts)}")
    print(f"manifest={rel(MANIFEST)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
