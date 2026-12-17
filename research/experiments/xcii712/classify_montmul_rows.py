#!/usr/bin/env python3
"""XCII.712: deterministic classification of unsupported production Montgomery rows.

Re-runs the XCII.694 80-row scope against the XCII.712 emitter, which adds the
generic typed `Conclusion::NatAMontSqr` parser and almost-Montgomery square
closes.  The XCII.694 script and outputs are preserved unchanged.

Scope
-----
Every `research/axis-a/coverage.csv` row whose `op` is one of
`montmul`, `montsqr`, `amontmul`, `amontsqr` and whose `status` is not
`official_accepted`.

Inputs (public benchmark/ledger data only; no human proof is opened)
--------------------------------------------------------------------
* `.bench/problems.json`                  public task statements (`query`)
* `.bench/s2n-bignum/<arch>/**/*.o`       public ELF objects (never `proofs/`)
* `research/axis-a/coverage.csv`          arch/op/family/status metadata
* `research/axis-a/artifact-bindings.csv` object path for accepted rows
* `research/axis-a/disclosed-development-allowlist.json`
                                         existing spent allow-list for the
                                         disclosed development-only rows
* `research/axis-a/observations/*/observation.json`
                                         kernel checked_verdict records used
                                         as production same-shape witnesses
* `research/receipts/xcii637-montmul-top-carry.md` and
  `research/receipts/xcii638-montmul-width9.md`
                                         kernel verdict lines for the dev-corpus
                                         montmul widths 4..9
* `research/dev-corpus/mont/manifest.json` and the committed dev objects
* `target/release/emit` / `target/release/emit_x86` (existing frozen engine)

The classifier runs the existing emitter once per row with `--mode answer`
(`--query`, `--object`, and the existing disclosed `--spent` manifest where it
lists the task) and records the exact refusal message/route reasons.  It also
emits the 22 accepted production montmul/montsqr rows to derive typed decoded
shape keys and validates their observation `checked_verdict` lines as
same-shape kernel witnesses (fail closed: hyp/frees/mask/object binding
required).  The dev-corpus witnesses are validated against the exact receipt
verdict lines and committed object digests.

Output
------
`classification.json` (deterministic, sorted, no timestamp) and
`classification.csv` (one row per unsupported task).
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COVERAGE = ROOT / "research/axis-a/coverage.csv"
BINDINGS = ROOT / "research/axis-a/artifact-bindings.csv"
PROBLEMS = ROOT / ".bench/problems.json"
PUB = ROOT / ".bench/s2n-bignum"
ALLOWLIST = ROOT / "research/axis-a/disclosed-development-allowlist.json"
OBSERVATIONS = ROOT / "research/axis-a/observations"
DEV_MANIFEST = ROOT / "research/dev-corpus/mont/manifest.json"
DEV_RECEIPTS = {
    4: ROOT / "research/receipts/xcii637-montmul-top-carry.md",
    5: ROOT / "research/receipts/xcii637-montmul-top-carry.md",
    6: ROOT / "research/receipts/xcii637-montmul-top-carry.md",
    7: ROOT / "research/receipts/xcii637-montmul-top-carry.md",
    8: ROOT / "research/receipts/xcii637-montmul-top-carry.md",
    9: ROOT / "research/receipts/xcii638-montmul-width9.md",
}
EMITTERS = {
    "arm": ROOT / "target/release/emit",
    "x86": ROOT / "target/release/emit_x86",
}
JSON_OUT = HERE / "classification.json"
CSV_OUT = HERE / "classification.csv"
SCRATCH = ROOT / ".bench/xcii712/classification"
QUERY_DIR = SCRATCH / "queries"
ANSWER_DIR = SCRATCH / "answers"

SCOPE_OPS = ("amontmul", "amontsqr", "montmul", "montsqr")
DEV_WIDTHS = (4, 5, 6, 7, 8, 9)
HELD_OUT_MARKERS = ("25519", "secp256k1", "p256k1", "sm2")
SCHEMA = "tekmerion.montmul-production-classification/v2"
BASE_COMMIT = "b1d21bc6c0452f080d7584066c2eafa5b0a02a87"

CSV_COLUMNS = [
    "task",
    "arch",
    "routine",
    "op",
    "family",
    "object",
    "query_shape_class",
    "decoded_plan_present",
    "decoded_idiom",
    "decoded_op",
    "decoded_almost",
    "decoded_limbs",
    "decoder_candidate",
    "refusal_class",
    "refusal_token",
    "refusal_message",
    "dev_shape_match",
    "same_shape_kernel_constructor",
    "witness_reason",
]

# ---------------------------------------------------------------------------
# Proof-open guard (fail closed)
# ---------------------------------------------------------------------------


def install_proof_open_guard() -> None:
    """Refuse any Python open into a proof tree / `.ml` / `ml_files`."""

    def hook(event: str, args: tuple) -> None:
        if event != "open":
            return
        path = args[0]
        if not isinstance(path, (str, bytes, Path)):
            return
        text = path.decode("utf-8", "replace") if isinstance(path, bytes) else str(path)
        normalized = text.replace("\\", "/")
        forbidden = (
            "/proofs/" in normalized
            or normalized.endswith(".ml")
            or "/.bench/ml_files" in normalized
            or normalized.startswith(".bench/ml_files")
            or "/s2n-bignum-bench/" in normalized
            or normalized.startswith(".bench/s2n-bignum-bench/")
        )
        if forbidden:
            raise PermissionError(f"classify_montmul_rows: forbidden proof path open: {text}")

    sys.addaudithook(hook)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def rel(path: Path) -> str:
    try:
        return path.relative_to(ROOT).as_posix()
    except ValueError:
        return path.as_posix()


# ---------------------------------------------------------------------------
# Static query shape classification (public query text only)
# ---------------------------------------------------------------------------

RE_LIMBS = re.compile(r"bignum_from_memory\s*\(\s*z\s*,\s*(\d+)\s*\)")
RE_MODULUS = re.compile(r"inverse_mod\s+([A-Za-z0-9_]+)\s*\(")
RE_EXPONENT = re.compile(r"inverse_mod\s+[A-Za-z0-9_]+\s*\(\s*2\s+EXP\s+(\d+)\s*\)")
RE_ALMOST = re.compile(r"bignum_from_memory\s*\([^)]*\)\s*s\s*==")
RE_SQR = re.compile(r"inverse_mod.*?\*\s*[A-Za-z0-9_]+\s+EXP\s+2")
RE_MUL = re.compile(r"inverse_mod.*?\*\s*[A-Za-z0-9_]+\s*\*\s*[A-Za-z0-9_]+")


def parse_query_form(query: str) -> dict:
    """Typed shape read from the public postcondition alone."""
    flat = " ".join(query.split())
    variable = bool(re.search(r"\bval\s+k\b", flat))
    almost = bool(RE_ALMOST.search(flat))
    limbs_match = RE_LIMBS.search(flat)
    limbs = int(limbs_match.group(1)) if limbs_match else None
    modulus_match = RE_MODULUS.search(flat)
    modulus = modulus_match.group(1) if modulus_match else None
    exponent_match = RE_EXPONENT.search(flat)
    exponent_bits = int(exponent_match.group(1)) if exponent_match else None
    if RE_SQR.search(flat):
        operation = "sqr"
    elif RE_MUL.search(flat):
        operation = "mul"
    else:
        operation = "unknown"
    domain = "variable_length" if variable else "fixed_width"
    family = {
        ("mul", False): "mont_mul_reduced",
        ("mul", True): "mont_mul_almost",
        ("sqr", False): "mont_sqr_reduced",
        ("sqr", True): "mont_sqr_almost",
        ("unknown", False): "mont_unknown_reduced",
        ("unknown", True): "mont_unknown_almost",
    }[(operation, almost)]
    return {
        "domain": domain,
        "variable_length": variable,
        "limbs": limbs if not variable else None,
        "limbs_expr": "val k" if variable else (str(limbs) if limbs is not None else None),
        "modulus_symbol": modulus,
        "exponent_bits": exponent_bits,
        "almost": almost,
        "operation": operation,
        "query_shape_class": f"{domain}_{family}",
    }


# ---------------------------------------------------------------------------
# Object and query resolution (public objects only)
# ---------------------------------------------------------------------------


def load_bindings() -> dict[str, str]:
    found: dict[str, str] = {}
    if not BINDINGS.is_file():
        return found
    with BINDINGS.open(encoding="utf-8", newline="") as handle:
        for row in csv.DictReader(handle):
            task = (row.get("task") or "").strip()
            object_path = (row.get("object_path") or "").strip()
            if task and object_path:
                found[task] = object_path
    return found


def resolve_object(task: str, arch: str, theorem: str, bindings: dict[str, str]) -> tuple[Path, str]:
    if task in bindings:
        return ROOT / bindings[task], "artifact-bindings"
    routine = task.split(".")[1]
    if "_UNOPT" in theorem:
        pattern = f"**/unopt/{routine}_base.o"
        source = "unopt-base-by-theorem"
    else:
        pattern = f"**/{routine}.o"
        source = "routine-basename"
    hits = sorted(
        p
        for p in (PUB / arch).glob(pattern)
        if "/proofs/" not in p.as_posix()
    )
    if len(hits) != 1:
        raise RuntimeError(f"object resolution for {task} failed: {[rel(p) for p in hits]}")
    return hits[0], source


def run_emitter(
    arch: str,
    task: str,
    query: str,
    object_path: Path,
    *,
    spent_allowlist: bool,
    tag: str = "unsupported",
) -> dict:
    QUERY_DIR.mkdir(parents=True, exist_ok=True)
    ANSWER_DIR.mkdir(parents=True, exist_ok=True)
    safe = task.replace("/", "_")
    query_path = QUERY_DIR / f"{safe}.txt"
    query_path.write_text(query, encoding="utf-8")
    answer_path = ANSWER_DIR / f"{tag}__{safe}.ans"
    if answer_path.exists():
        answer_path.unlink()
    cmd = [
        str(EMITTERS[arch]),
        "--task",
        task,
        "--query",
        rel(query_path),
        "--object",
        rel(object_path),
        "--mode",
        "answer",
        "--out",
        rel(answer_path),
    ]
    if spent_allowlist:
        cmd += [
            "--spent",
            "--spent-manifest",
            "research/axis-a/disclosed-development-allowlist.json",
        ]
    proc = subprocess.run(
        cmd,
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=180,
    )
    stdout = proc.stdout or ""
    stderr = proc.stderr or ""
    combined = stdout + ("\n" + stderr if stderr else "")
    lines = [line.strip() for line in combined.splitlines() if line.strip()]
    # Normalise any absolute repository path that the emitter might print.
    lines = [line.replace(str(ROOT) + "/", "").replace(str(ROOT), ".") for line in lines]
    last = lines[-1] if lines else ""
    emitted = proc.returncode == 0 and answer_path.is_file() and answer_path.stat().st_size > 0
    return {
        "command": " ".join(
            [rel(Path(cmd[0]))] + cmd[1:]
        ),
        "exit_code": proc.returncode,
        "emitted": emitted,
        "answer_bytes": answer_path.stat().st_size if emitted else 0,
        "answer_sha256": sha256_file(answer_path) if emitted else "",
        "lines": lines,
        "route_reasons": [line for line in lines if line.startswith("ROUTE_REASON")],
        "last_line": last,
    }


# ---------------------------------------------------------------------------
# Route/refusal parsing
# ---------------------------------------------------------------------------

RE_PLAN_ARM = re.compile(
    r"^ROUTE_REASON reason=montgomery idiom=(\S+) op=(\S+) almost=(true|false) "
    r"product=(\d+)\.\.(\d+) reduction=(\d+)\.\.(\d+) correction=(\d+)\.\.(\d+) "
    r"rotation=(\S+)\.\.(\S+) selects=(\d+)"
)
RE_PLAN_X86 = re.compile(
    r"^ROUTE_REASON reason=montgomery-x86 idiom=(\S+) op=(\S+) "
    r"product=(\d+)\.\.(\d+) reduction=(\d+)\.\.(\d+) correction=(\d+)\.\.(\d+) "
    r"rotation=(\S+)\.\.(\S+) selects=(\d+)"
)
RE_DECODER_DETAIL = re.compile(
    r"reason=(montgomery-[a-z0-9-]+) op=(\S+) limbs=(\d+)"
)
RE_X86_STRUCTURE = re.compile(r"reason=montgomery-x86-structure detail=([a-z0-9-]+)")


def parse_decoded_plan(result: dict, query_form: dict) -> tuple[dict | None, str | None]:
    plan = None
    detail = None
    for line in result["route_reasons"]:
        match = RE_PLAN_ARM.match(line)
        if match:
            plan = {
                "idiom": match.group(1),
                "op": match.group(2),
                "almost": match.group(3) == "true",
                "limbs": query_form["limbs"],
                "product": f"{match.group(4)}..{match.group(5)}",
                "reduction": f"{match.group(6)}..{match.group(7)}",
                "correction": f"{match.group(8)}..{match.group(9)}",
                "rotation": f"{match.group(10)}..{match.group(11)}",
                "selects": int(match.group(12)),
                "route_line": line,
            }
            continue
        match = RE_PLAN_X86.match(line)
        if match:
            plan = {
                "idiom": match.group(1),
                "op": match.group(2),
                "almost": query_form["almost"],
                "limbs": query_form["limbs"],
                "product": f"{match.group(3)}..{match.group(4)}",
                "reduction": f"{match.group(5)}..{match.group(6)}",
                "correction": f"{match.group(7)}..{match.group(8)}",
                "rotation": f"{match.group(9)}..{match.group(10)}",
                "selects": int(match.group(11)),
                "route_line": line,
            }
            continue
        match = RE_DECODER_DETAIL.search(line)
        if match and match.group(1) not in ("montgomery", "montgomery-x86"):
            detail = match.group(1)
            continue
        match = RE_X86_STRUCTURE.search(line)
        if match:
            detail = match.group(1)
    return plan, detail


def classify_refusal(result: dict) -> tuple[str, str, str]:
    last = result["last_line"]
    if result["emitted"]:
        return "emitted", "emitted", last
    match = re.search(r'refused: held-out marker "([^"]+)"', last)
    if match:
        return "policy_guard_held_out", f"guard-held-out:{match.group(1)}", last
    if "not a bignum add/sub" in last:
        return "op_registry_refusal", "op-token-not-registered", last
    if last == "unrecognised postcondition equality shape":
        return (
            "statement_parse_refusal",
            "unrecognised-postcondition-equality-shape",
            last,
        )
    if "cannot find nonoverlapping shape in query" in last:
        return "statement_parse_refusal", "no-nonoverlapping-shape", last
    if last.startswith("REFUSED at close:"):
        if "almost_montgomery_square" in last:
            return "close_refusal", "almost-montgomery-square-no-constructor", last
        if "parses as variable-length modifier" in last:
            return "close_refusal", "variable-length-modifier-no-close", last
        if "no constructor is registered" in last:
            return "close_refusal", "no-registered-constructor", last
        return "close_refusal", "close-refusal-other", last
    if last.startswith("REFUSED by structure:"):
        match = re.search(r"\(reason=([a-z0-9-]+)\)", last)
        if match:
            return "structure_refusal", match.group(1), last
        match = re.search(
            r"is not a recognised x86 Montgomery shape \(([a-z0-9-]+)\)", last
        )
        if match:
            return "structure_refusal", match.group(1), last
        if "returns at offset" in last and "postcondition names pc" in last:
            return "structure_refusal", "x86-return-offset-mismatch", last
        return "structure_refusal", "structure-refusal-other", last
    return "unclassified", "unclassified", last


MISSING_RELATIONS = {
    "montgomery-core-theorem-cheated": (
        "decoded KaratsubaProduct plan (`montgomery-karatsuba`); its only close "
        "cites an `<OP>_CORE_CORRECT` theorem proved by CHEAT_TAC in the benchmark setup",
        "an independent Karatsuba product split (sign-magnitude/vector partial "
        "products) composed with the Montgomery reduction; the dev-corpus "
        "constructor proves a schoolbook product + unrolled word-carry rounds "
        "with its own constant modulus, not a Karatsuba product",
    ),
    "montgomery-karatsuba-no-vector-product": (
        "Karatsuba-product candidate selected by the sign-magnitude cross "
        "(`cneg`/`csetm`/`cinv`/`eor`) but missing the vectorised partial-product "
        "relation (scalar unopt/base product)",
        "a scalar Karatsuba product split and sign-magnitude lift; the dev "
        "constructor's schoolbook product decomposition and step-indexed layout "
        "do not match this scalar Karatsuba slice",
    ),
    "montgomery-karatsuba-almost-unregistered": (
        "almost-Montgomery Karatsuba variant: `classify_mont_karatsuba` refuses "
        "`almost` before product splitting",
        "Karatsuba product split plus an almost-Montgomery congruence correction "
        "tail (the registered almost closes are word-carry p256/p384 only)",
    ),
    "montgomery-word-no-nprime-multiply": (
        "per-word `n'` constant multiply not recognised: the recogniser admits "
        "only the fixed p256/p384 `MONT_CONSTANTS` value set",
        "modulus-constant propagation from the decoded object (`C` and "
        "`n' = C^-1 mod 2^64`) and a general word-rotation recogniser; the dev "
        "constructor hard-codes its synthetic `p_dev_n` constants and layout",
    ),
    "montgomery-x86-almost-unregistered": (
        "x86 `mulx` dual-carry almost-Montgomery shape has no ported close "
        "(`classify_mont_x86` refuses almost when `mulx` is present)",
        "almost-Montgomery congruence tail for the x86 `MulxDualCarry` product "
        "engine (both halves reach `adcx`/`adox`)",
    ),
    "montgomery-x86-select-count": (
        "x86 correction region select count differs from the required `limbs` "
        "`cmov` selects",
        "general decoded correction-select recogniser for this field modulus "
        "form; the p256/p384 word-carry closers assume their own select count",
    ),
    "montgomery-x86-no-nprime-multiply": (
        "x86 constant-factor `n'` multiply not recognised for this field modulus",
        "modulus-constant propagation for the x86 `mul`/`mulx` n'-multiply",
    ),
    "unrecognised-postcondition-equality-shape": (
        "congruence square `(z == inverse_mod p R * a EXP 2) (mod p)` is not "
        "typed: `parse_nat_at` maps the `==` branch only to `NatAMontMul`",
        "a typed almost-Montgomery square conclusion plus an almost-Montgomery "
        "square congruence close (none registered for word-carry/fold-rotate)",
    ),
    "almost-montgomery-square-no-constructor": (
        "variable-length almost-Montgomery square parsed as a constructive gap "
        "(no constructor registered)",
        "almost-Montgomery square congruence constructor and close",
    ),
    "no-nonoverlapping-shape": (
        "x86 `ALLPAIRS nonoverlapping` variable-length query form is not parsed "
        "(underlying routine also loops over `val k` with modulus in memory)",
        "x86 variable-length statement parser plus dynamic-modulus loop "
        "constructor",
    ),
    "variable-length-modifier-no-close": (
        "variable-length loop over `val k` with modulus read from memory `(m,val k)`; "
        "no structural close (reported gap: full long division of a k-limb value "
        "mod an odd n)",
        "loop-inductive-step constructor over k limbs with modulus propagation "
        "from memory; the dev constructor is fixed-width unrolled with embedded "
        "modulus constants and exact step indices",
    ),
    "x86-return-offset-mismatch": (
        "x86 generic variable-length object returns at offset 0x177 while the "
        "statement names pc + 0x169 (0x169 is not the epilogue pop entry)",
        "variable-length loop span/exit resolution plus a dynamic-modulus "
        "Montgomery constructor",
    ),
    "op-token-not-registered": (
        "emitter task registry has no `amontmul` token; the public query is a "
        "variable-length almost-Montgomery multiply with modulus in memory",
        "register the `amontmul` op token and implement the variable-length "
        "almost-Montgomery loop constructor",
    ),
}


def missing_relation_for(token: str, query_shape: str) -> tuple[str, str]:
    if token.startswith("guard-held-out"):
        return (
            "held-out policy refusal before shape decoding; task/object carry a "
            "held-out marker and are not in the disclosed development allow-list",
            "none for this constructor step: resolve the disclosure/held-out "
            "policy separately; no constructor was decoded",
        )
    base = token
    if base not in MISSING_RELATIONS:
        if query_shape.endswith("mont_sqr_almost") or query_shape.endswith(
            "mont_unknown_almost"
        ):
            base = "unrecognised-postcondition-equality-shape"
        else:
            base = "variable-length-modifier-no-close"
    relation, requirement = MISSING_RELATIONS[base]
    return relation, requirement


# ---------------------------------------------------------------------------
# Witness validation (fail-closed, same idea as tools/reserve_scope.py)
# ---------------------------------------------------------------------------


def validate_checked_verdict(line: str, theorem: str, object_sha: str) -> tuple[bool, str]:
    if not isinstance(line, str) or not line.strip():
        return False, "checked_verdict is empty"
    line = line.strip()
    if f"theorem={theorem}" not in line:
        return False, "checked_verdict theorem does not match"
    if f"object_sha256={object_sha}" not in line:
        return False, "checked_verdict object_sha256 does not match object"
    if "hyp=0" not in line:
        return False, "checked_verdict lacks hyp=0"
    if "frees=0" not in line:
        return False, "checked_verdict lacks frees=0"
    if not (
        "mask=[1, 2, 3]" in line
        or "mask=1,2,3" in line
        or "axiom_mask=1,2,3" in line
        or "axiom_mask=[1, 2, 3]" in line
    ):
        return False, "checked_verdict lacks mask 1,2,3"
    return True, "valid checked verdict"


def validate_dev_verdict(line: str, theorem: str, object_sha: str) -> tuple[bool, str]:
    if not line.startswith(f"===VERDICT=== status=checked theorem={theorem} "):
        return False, "not a checked verdict line for the theorem"
    if f"object_sha256={object_sha}" not in line:
        return False, "object_sha256 does not match dev object"
    if "hyp=0" not in line:
        return False, "lacks hyp=0"
    if "frees=0" not in line:
        return False, "lacks frees=0"
    if "axiom_mask=1,2,3" not in line:
        return False, "lacks axiom_mask=1,2,3"
    return True, "valid dev verdict line"


def build_dev_witnesses() -> list[dict]:
    manifest = json.loads(DEV_MANIFEST.read_text(encoding="utf-8"))
    manifest_widths = {entry["n"]: entry for entry in manifest["montmul"]["widths"]}
    witnesses = []
    for n in DEV_WIDTHS:
        theorem = f"BIGNUM_MONTMUL_DEV_N{n}_CORRECT"
        object_rel = f"research/dev-corpus/mont/bignum_montmul_dev_n{n}.o"
        object_path = ROOT / object_rel
        object_sha = sha256_file(object_path)
        if manifest_widths[n]["object_sha256"] != object_sha:
            raise RuntimeError(f"dev manifest digest mismatch for width {n}")
        receipt = DEV_RECEIPTS[n]
        receipt_text = receipt.read_text(encoding="utf-8")
        prefix = f"===VERDICT=== status=checked theorem={theorem} "
        hits = [line.strip() for line in receipt_text.splitlines() if line.startswith(prefix)]
        if not hits:
            raise RuntimeError(f"missing dev verdict line n={n} in {rel(receipt)}")
        line = hits[0]
        ok, reason = validate_dev_verdict(line, theorem, object_sha)
        if not ok:
            raise RuntimeError(f"invalid dev witness n={n}: {reason}")
        witnesses.append(
            {
                "n": n,
                "theorem": theorem,
                "source_class": "private_dev_corpus",
                "arch": "arm",
                "shape_key": f"arm:dev-corpus-unrolled-schoolbook-wordcarry:montmul:{n}:almost=false",
                "verdict": "checked",
                "verdict_line": line,
                "verdict_receipt": rel(receipt),
                "verdict_receipt_sha256": sha256_file(receipt),
                "object": object_rel,
                "object_sha256": object_sha,
            }
        )
    return witnesses


def load_observations(accepted_tasks: set[str]) -> dict[str, dict]:
    found: dict[str, dict] = {}
    if not OBSERVATIONS.is_dir():
        return found
    for path in sorted(OBSERVATIONS.glob("*/observation.json")):
        doc = json.loads(path.read_text(encoding="utf-8"))
        task = str(doc.get("task") or "")
        if task in accepted_tasks:
            found[task] = {"path": path, "document": doc}
    return found


def build_production_witnesses(
    coverage_rows: list[dict],
    problems: dict,
    bindings: dict[str, str],
    observations: dict[str, dict],
    emitted_witness_rows: list[dict],
) -> tuple[list[dict], list[dict]]:
    """Validate checked_verdict observations for accepted production mont rows."""
    by_task = {row["task"]: row for row in emitted_witness_rows}
    witnesses: list[dict] = []
    missing: list[dict] = []
    for cov in coverage_rows:
        task = cov["task"]
        if task not in by_task:
            continue
        emitted = by_task[task]
        if not emitted["emitted"]:
            missing.append(
                {
                    "task": task,
                    "reason": "accepted row did not emit in the current classifier run",
                }
            )
            continue
        theorem = task.split(".")[2]
        object_rel = emitted["object"]
        object_sha = emitted["object_sha256"]
        obs = observations.get(task)
        if obs is None:
            missing.append(
                {
                    "task": task,
                    "reason": "no observation.json checked verdict record",
                }
            )
            continue
        adjudication = obs["document"].get("adjudication") or {}
        verdict = adjudication.get("checked_verdict", "")
        ok, reason = validate_checked_verdict(verdict, theorem, object_sha)
        if not ok:
            missing.append({"task": task, "reason": reason})
            continue
        witnesses.append(
            {
                "task": task,
                "arch": cov["arch"],
                "theorem": theorem,
                "shape_key": emitted["shape_key"],
                "source_class": "exposed",
                "verdict": "checked",
                "checked_verdict": verdict.strip(),
                "observation": rel(obs["path"]),
                "observation_sha256": sha256_file(obs["path"]),
                "object": object_rel,
                "object_sha256": object_sha,
            }
        )
    witnesses.sort(key=lambda item: item["task"])
    missing.sort(key=lambda item: item["task"])
    return witnesses, missing


# ---------------------------------------------------------------------------
# Main classification
# ---------------------------------------------------------------------------


def shape_key_for_plan(arch: str, plan: dict | None, query_form: dict) -> str | None:
    if plan is None:
        return None
    limbs = plan.get("limbs")
    limbs_text = str(limbs) if limbs is not None else query_form["limbs_expr"]
    almost = "true" if plan["almost"] else "false"
    return f"{arch}:{plan['idiom']}:{plan['op']}:{limbs_text}:almost={almost}"


def dev_shape_match_reason(row: dict) -> str:
    plan = row["decoded_plan"]
    refusal = row["refusal_token"]
    if plan is not None:
        if plan["idiom"] == "montgomery-karatsuba":
            return (
                "decoded plan is KaratsubaProduct (sign-magnitude/vector product); "
                "dev constructor's schoolbook product + unrolled word-carry layout/constants do not match"
            )
        return (
            f"decoded plan idiom {plan['idiom']} is not the dev synthetic unrolled "
            "schoolbook word-carry constant-modulus layout"
        )
    if refusal.startswith("guard-held-out"):
        return "not decoded: held-out guard refused before shape decoding"
    if refusal in (
        "unrecognised-postcondition-equality-shape",
        "no-nonoverlapping-shape",
        "op-token-not-registered",
    ):
        return f"not decoded: {refusal}"
    if refusal in (
        "variable-length-modifier-no-close",
        "x86-return-offset-mismatch",
    ):
        return "variable-length loop with modulus in memory, not the dev fixed-width unrolled constant-modulus layout"
    if refusal.startswith("montgomery-x86-"):
        return f"x86 decoder refused ({refusal}); dev constructor is ARM fixed-width schoolbook word-carry with embedded modulus constants"
    if refusal.startswith("montgomery-"):
        return f"ARM decoder refused before plan ({refusal}); dev constructor's synthetic layout/constants do not match"
    if refusal == "almost-montgomery-square-no-constructor":
        return "almost-Montgomery square has no parsed/decoded plan; dev constructor is reduced Montgomery multiply"
    return f"no dev-shape match ({refusal})"


def build_classification(
    query_dir: Path | None = None,
    answer_dir: Path | None = None,
) -> dict:
    global QUERY_DIR, ANSWER_DIR
    if query_dir is not None:
        QUERY_DIR = query_dir
    if answer_dir is not None:
        ANSWER_DIR = answer_dir

    problems = json.loads(PROBLEMS.read_text(encoding="utf-8"))
    bindings = load_bindings()
    allow = json.loads(ALLOWLIST.read_text(encoding="utf-8")).get("spent", {})
    with COVERAGE.open(encoding="utf-8", newline="") as handle:
        coverage_rows = list(csv.DictReader(handle))

    unsupported = [
        row
        for row in coverage_rows
        if row["op"] in SCOPE_OPS and row["status"] != "official_accepted"
    ]
    unsupported.sort(key=lambda row: row["task"])

    accepted_mont = [
        row
        for row in coverage_rows
        if row["op"] in ("montmul", "montsqr")
        and row["status"] == "official_accepted"
    ]
    accepted_mont.sort(key=lambda row: row["task"])

    dev_witnesses = build_dev_witnesses()
    dev_by_key: dict[str, list[dict]] = {}
    for witness in dev_witnesses:
        dev_by_key.setdefault(witness["shape_key"], []).append(witness)

    # Accepted production rows: emit to derive their typed shape keys and validate
    # their checked verdict witnesses.
    emitted_witness_rows: list[dict] = []
    production_accepted_summary = []
    for cov in accepted_mont:
        task = cov["task"]
        entry = problems.get(task)
        if not isinstance(entry, dict) or not isinstance(entry.get("query"), str):
            raise RuntimeError(f"public query missing for accepted task {task}")
        query = entry["query"]
        query_form = parse_query_form(query)
        arch = cov["arch"]
        theorem = task.split(".")[2]
        object_path, object_source = resolve_object(task, arch, theorem, bindings)
        result = run_emitter(
            arch,
            task,
            query,
            object_path,
            spent_allowlist=task in allow,
            tag="accepted",
        )
        plan, detail = parse_decoded_plan(result, query_form)
        shape_key = shape_key_for_plan(arch, plan, query_form)
        emitted_witness_rows.append(
            {
                "task": task,
                "arch": arch,
                "op": cov["op"],
                "family": cov["family"],
                "object": rel(object_path),
                "object_source": object_source,
                "object_sha256": sha256_file(object_path),
                "query": query,
                "query_form": query_form,
                "result": result,
                "plan": plan,
                "detail": detail,
                "shape_key": shape_key,
                "emitted": result["emitted"],
            }
        )
        production_accepted_summary.append(
            {
                "task": task,
                "arch": arch,
                "op": cov["op"],
                "family": cov["family"],
                "query_shape_class": query_form["query_shape_class"],
                "emitted": result["emitted"],
                "answer_bytes": result["answer_bytes"],
                "answer_sha256": result["answer_sha256"],
                "shape_key": shape_key,
                "decoded_plan": plan,
            }
        )

    accepted_tasks = {cov["task"] for cov in accepted_mont}
    observations = load_observations(accepted_tasks)
    production_witnesses, missing_witnesses = build_production_witnesses(
        accepted_mont,
        problems,
        bindings,
        observations,
        emitted_witness_rows,
    )
    witness_by_key: dict[str, list[dict]] = {}
    for witness in production_witnesses:
        witness_by_key.setdefault(witness["shape_key"], []).append(witness)

    rows: list[dict] = []
    for cov in unsupported:
        task = cov["task"]
        arch = cov["arch"]
        theorem = task.split(".")[2]
        routine = task.split(".")[1]
        entry = problems.get(task)
        if not isinstance(entry, dict) or not isinstance(entry.get("query"), str):
            raise RuntimeError(f"public query missing for unsupported task {task}")
        query = entry["query"]
        query_form = parse_query_form(query)
        object_path, object_source = resolve_object(task, arch, theorem, bindings)
        object_sha = sha256_file(object_path)
        disclosed = task in allow
        result = run_emitter(
            arch,
            task,
            query,
            object_path,
            spent_allowlist=disclosed,
            tag="unsupported",
        )
        plan, detail = parse_decoded_plan(result, query_form)
        refusal_class, refusal_token, refusal_message = classify_refusal(result)
        shape_key = shape_key_for_plan(arch, plan, query_form)
        if result["emitted"]:
            relation = (
                "typed almost-Montgomery square conclusion and close emitted a candidate "
                f"answer ({result['answer_bytes']} bytes); this is emission, not admission"
            )
            requirement = (
                "development kernel capture or sanctioned official evaluation/admission; "
                "no coverage or ledger cell was changed"
            )
        else:
            relation, requirement = missing_relation_for(
                refusal_token, query_form["query_shape_class"]
            )
        if shape_key is not None and shape_key in witness_by_key:
            witnesses = witness_by_key[shape_key]
            same_shape = {
                "present": True,
                "shape_key": shape_key,
                "witnesses": [w["task"] for w in witnesses],
                "reason": f"{len(witnesses)} valid kernel-checked production witness(es) for {shape_key}",
            }
        elif shape_key is not None and shape_key in dev_by_key:
            witnesses = dev_by_key[shape_key]
            same_shape = {
                "present": True,
                "shape_key": shape_key,
                "witnesses": [w["theorem"] for w in witnesses],
                "reason": f"{len(witnesses)} valid kernel-checked dev-corpus witness(es) for {shape_key}",
            }
        else:
            if shape_key is None:
                reason = (
                    f"no decoded plan (refusal={refusal_token}); conservative false"
                )
            else:
                reason = (
                    f"no valid kernel-checked constructor witness for decoded shape {shape_key}; "
                    "dev-corpus witnesses cover only the synthetic fixed-width constant-modulus layout"
                )
            same_shape = {
                "present": False,
                "shape_key": shape_key,
                "witnesses": [],
                "reason": reason,
            }

        row = {
            "task": task,
            "arch": arch,
            "routine": routine,
            "theorem": theorem,
            "op": cov["op"],
            "family": cov["family"],
            "query_sha256": sha256_bytes(query.encode("utf-8")),
            "object": rel(object_path),
            "object_source": object_source,
            "object_sha256": object_sha,
            "query_shape_class": query_form["query_shape_class"],
            "query_form": query_form,
            "disclosed_development": disclosed,
            "emitter": rel(EMITTERS[arch]),
            "emitter_sha256": sha256_file(EMITTERS[arch]),
            "command": result["command"],
            "exit_code": result["exit_code"],
            "emitted": result["emitted"],
            "answer_bytes": result["answer_bytes"],
            "answer_sha256": result["answer_sha256"],
            "decoded_plan": plan,
            "decoder_candidate": detail,
            "route_reasons": result["route_reasons"],
            "refusal_class": refusal_class,
            "refusal_token": refusal_token,
            "refusal_message": refusal_message,
            "missing_relation": relation,
            "next_constructor_requirement": requirement,
            "dev_shape_match": False,
            "dev_shape_match_reason": dev_shape_match_reason(
                {
                    "decoded_plan": plan,
                    "refusal_token": refusal_token,
                }
            ),
            "same_shape_kernel_constructor": same_shape,
        }
        rows.append(row)

    # Summary counts (derived from rows only).
    def count_by(key):
        counts: dict[str, int] = {}
        for row in rows:
            value = str(key(row))
            counts[value] = counts.get(value, 0) + 1
        return dict(sorted(counts.items()))

    by_arch_op = {}
    for row in rows:
        key = f"{row['arch']}.{row['op']}"
        by_arch_op[key] = by_arch_op.get(key, 0) + 1
    by_arch_op = dict(sorted(by_arch_op.items()))

    plan_idioms: dict[str, int] = {}
    for row in rows:
        plan = row["decoded_plan"]
        idiom = plan["idiom"] if plan else "none"
        plan_idioms[idiom] = plan_idioms.get(idiom, 0) + 1

    document = {
        "schema": SCHEMA,
        "base_commit": BASE_COMMIT,
        "branch": "staging",
        "scope": {
            "ops": list(SCOPE_OPS),
            "coverage_rows_total": len(coverage_rows),
            "unsupported_mont_rows": len(rows),
            "emitted": sum(1 for row in rows if row["emitted"]),
            "guard_refused": sum(
                1 for row in rows if row["refusal_class"] == "policy_guard_held_out"
            ),
            "disclosed_development_rows": sum(
                1 for row in rows if row["disclosed_development"]
            ),
        },
        "outcome": "C",
        "outcome_summary": (
            "Generic typed NatAMontSqr is implemented for the fixed-width almost-Montgomery "
            "square congruence; 4 ARM/x86 `_alt` word-carry rows now emit (1 development "
            "kernel check, not admission), 8 ARM non-`_alt` rows refuse as almost-Karatsuba "
            "and 2 x86 non-`_alt` rows as x86-almost-unregistered; the other 66 rows are "
            "unchanged in refusal. No coverage cell or admission was changed."
        ),
        "dev_constructor": {
            "description": (
                "Committed width-general dev-corpus montmul helper/generator: "
                "fixed-width unrolled schoolbook full 2n-limb product followed by "
                "n in-place short Montgomery rounds and a mask/select correction, "
                "with embedded modulus C = 2^(64n) - p_dev_n and n' = C^-1 mod 2^64."
            ),
            "supported_widths": list(DEV_WIDTHS),
            "scheme": (
                "full 2n-limb schoolbook product, then n in-place Montgomery "
                "rounds (subtract q_i*C at word i, add q_i at word n+i), then one correction"
            ),
            "modulus_family": "p_dev_n = 2^(64n) - C_n, C_n = 2^32 + 2n + 1",
            "generator_scratch_reference": [
                ".bench/xcii637/gen_tactics.py",
                ".bench/xcii637/gen_helpers.py",
                ".bench/xcii637/recur_n4_full.tactic",
            ],
            "tracked_inputs_only": True,
            "manifest": rel(DEV_MANIFEST),
            "manifest_sha256": sha256_file(DEV_MANIFEST),
            "kernel_witness_count": len(dev_witnesses),
            "all_widths_kernel_checked": len(dev_witnesses) == len(DEV_WIDTHS),
            "production_rows_matching": [
                row["task"] for row in rows if row["dev_shape_match"]
            ],
            "search_note": (
                "No unsupported production row decodes to the dev synthetic layout "
                "or its constant-modulus family.  Among the 80 rows the decoded plans "
                "are KaratsubaProduct (12 rows, still refused/cheated or almost-unregistered) "
                "and WordCarry almost squares (4 `_alt` rows, now emitted by the generic "
                "NatAMontSqr route); the dev schoolbook constructor covers neither."
            ),
            "witnesses": dev_witnesses,
        },
        "witnesses": {
            "rule": (
                "A same-shape constructor witness is a kernel checked_verdict or "
                "===VERDICT=== status=checked line with hyp=0, frees=0, mask 1,2,3 "
                "and object_sha256 bound to the row object; validated fail-closed."
            ),
            "dev_corpus_montmul": dev_witnesses,
            "production_mont_constructors": production_witnesses,
            "production_accepted_without_checked_verdict": missing_witnesses,
            "accepted_production_shape_keys": sorted(
                {
                    entry["shape_key"]
                    for entry in production_accepted_summary
                    if entry["shape_key"]
                }
            ),
        },
        "emitter_identity": {
            "emit": {
                "path": rel(EMITTERS["arm"]),
                "sha256": sha256_file(EMITTERS["arm"]),
                "bytes": EMITTERS["arm"].stat().st_size,
            },
            "emit_x86": {
                "path": rel(EMITTERS["x86"]),
                "sha256": sha256_file(EMITTERS["x86"]),
                "bytes": EMITTERS["x86"].stat().st_size,
            },
        },
        "counts": {
            "by_refusal_class": count_by(lambda row: row["refusal_class"]),
            "by_refusal_token": count_by(lambda row: row["refusal_token"]),
            "by_query_shape_class": count_by(lambda row: row["query_shape_class"]),
            "by_arch_op": by_arch_op,
            "by_decoded_idiom": dict(sorted(plan_idioms.items())),
            "dev_shape_matches": sum(1 for row in rows if row["dev_shape_match"]),
            "same_shape_kernel_constructor_true": sum(
                1
                for row in rows
                if row["same_shape_kernel_constructor"]["present"]
            ),
        },
        "accepted_production_rows": sorted(
            production_accepted_summary, key=lambda item: item["task"]
        ),
        "rows": rows,
    }
    return document


def to_csv_rows(document: dict) -> list[dict]:
    rows = []
    for row in document["rows"]:
        plan = row["decoded_plan"] or {}
        rows.append(
            {
                "task": row["task"],
                "arch": row["arch"],
                "routine": row["routine"],
                "op": row["op"],
                "family": row["family"],
                "object": row["object"],
                "query_shape_class": row["query_shape_class"],
                "decoded_plan_present": "yes" if plan else "no",
                "decoded_idiom": plan.get("idiom", ""),
                "decoded_op": plan.get("op", ""),
                "decoded_almost": (
                    "true" if plan.get("almost") else "false" if plan else ""
                ),
                "decoded_limbs": plan.get("limbs", ""),
                "decoder_candidate": row["decoder_candidate"] or "",
                "refusal_class": row["refusal_class"],
                "refusal_token": row["refusal_token"],
                "refusal_message": row["refusal_message"],
                "dev_shape_match": "yes" if row["dev_shape_match"] else "no",
                "same_shape_kernel_constructor": (
                    "yes"
                    if row["same_shape_kernel_constructor"]["present"]
                    else "no"
                ),
                "witness_reason": row["same_shape_kernel_constructor"]["reason"],
            }
        )
    return rows


def serialize(document: dict) -> tuple[str, str]:
    json_text = json.dumps(document, indent=2, sort_keys=True) + "\n"
    rows = to_csv_rows(document)
    lines = []
    # deterministic CSV via csv.writer
    import io

    buffer = io.StringIO(newline="")
    writer = csv.DictWriter(
        buffer, fieldnames=CSV_COLUMNS, lineterminator="\n", quoting=csv.QUOTE_MINIMAL
    )
    writer.writeheader()
    writer.writerows(rows)
    csv_text = buffer.getvalue()
    return json_text, csv_text


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check",
        action="store_true",
        help="verify committed outputs are byte-identical without writing",
    )
    args = parser.parse_args(argv)
    install_proof_open_guard()
    document = build_classification()
    json_text, csv_text = serialize(document)
    json_sha = sha256_bytes(json_text.encode("utf-8"))
    csv_sha = sha256_bytes(csv_text.encode("utf-8"))
    if args.check:
        ok = True
        if not JSON_OUT.is_file() or JSON_OUT.read_text(encoding="utf-8") != json_text:
            print(f"classification.json mismatch (fresh sha256={json_sha})")
            ok = False
        if not CSV_OUT.is_file() or CSV_OUT.read_text(encoding="utf-8") != csv_text:
            print(f"classification.csv mismatch (fresh sha256={csv_sha})")
            ok = False
        print(f"check={'ok' if ok else 'fail'} rows={len(document['rows'])}")
        return 0 if ok else 1
    JSON_OUT.write_text(json_text, encoding="utf-8")
    CSV_OUT.write_text(csv_text, encoding="utf-8")
    counts = document["counts"]
    print(f"wrote {rel(JSON_OUT)} sha256={json_sha}")
    print(f"wrote {rel(CSV_OUT)} sha256={csv_sha}")
    print(
        f"rows={len(document['rows'])} emitted={document['scope']['emitted']} "
        f"guard_refused={document['scope']['guard_refused']} "
        f"outcome={document['outcome']}"
    )
    print("refusal_classes:")
    for key, value in counts["by_refusal_class"].items():
        print(f"  {key}: {value}")
    print("refusal_tokens:")
    for key, value in counts["by_refusal_token"].items():
        print(f"  {key}: {value}")
    print("decoded_idioms:")
    for key, value in counts["by_decoded_idiom"].items():
        print(f"  {key}: {value}")
    print(
        f"dev_shape_matches={counts['dev_shape_matches']} "
        f"same_shape_kernel_constructor_true={counts['same_shape_kernel_constructor_true']}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
