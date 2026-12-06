#!/usr/bin/env python3
"""Build and verify tekmerion-discovery-001/manifest.json.

The manifest records, for every artefact file in this directory, its path,
SHA-256 and byte count, plus the sealed-capture identities cited in CLAIMS.md.

Nothing here is hand-typed as a hash or size: the artefact hashes and sizes are
computed from the files, the input hashes from the input files, and the sealed
values are extracted from the capture console
`.bench/xcii185/final/capture.log` (falling back to the XCII.185 receipt when the
console is absent). The emitted tactic is hashed from its file when present.

Usage:
    python3 tekmerion-discovery-001/build_manifest.py            # build
    python3 tekmerion-discovery-001/build_manifest.py --verify   # second pass

--verify recomputes every artefact hash/size, the input hashes, and (when the
file is present) the sealed emitted-tactic hash, and exits non-zero on any
mismatch.
"""

import datetime
import hashlib
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(ROOT)
MANIFEST = os.path.join(ROOT, "manifest.json")

INPUTS_JSON = os.path.join(ROOT, "inputs", "inputs.json")
INPUT_SPEC = {
    "task_id": "arm.bignum_madd.BIGNUM_MADD_CORRECT",
    "arch": "arm",
    "object": ".bench/s2n-bignum/arm/generic/bignum_madd.o",
    "query": ".bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt",
}
TACTIC_PATH = ".bench/xcii185/final/emitted.tactic"
CAPTURE_LOG = ".bench/xcii185/final/capture.log"
RECEIPT = "research/receipts/xcii185-inner-premises.md"


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def rel(path):
    return os.path.relpath(path, ROOT).replace(os.sep, "/")


def write_inputs():
    entry = {
        "task_id": INPUT_SPEC["task_id"],
        "arch": INPUT_SPEC["arch"],
        "note": "Binary inputs are referenced by path and SHA-256, not copied.",
    }
    for key in ("object", "query"):
        p = os.path.join(REPO, INPUT_SPEC[key])
        if os.path.isfile(p):
            entry[key] = {
                "path": INPUT_SPEC[key],
                "sha256": sha256_file(p),
                "bytes": os.path.getsize(p),
                "present": True,
            }
        else:
            entry[key] = {"path": INPUT_SPEC[key], "sha256": None, "bytes": None, "present": False}
    os.makedirs(os.path.dirname(INPUTS_JSON), exist_ok=True)
    with open(INPUTS_JSON, "w", encoding="utf-8") as f:
        json.dump(entry, f, indent=2, sort_keys=False)
        f.write("\n")
    return entry


def read_capture_text():
    candidates = [os.path.join(REPO, CAPTURE_LOG), os.path.join(REPO, RECEIPT)]
    for p in candidates:
        if os.path.isfile(p):
            with open(p, "r", encoding="utf-8", errors="replace") as f:
                text = f.read()
            if "CAPTURE_OUTCOME=" in text:
                return text, rel(p)
    raise SystemExit(
        "build_manifest: cannot find CAPTURE_OUTCOME in %s or %s"
        % (CAPTURE_LOG, RECEIPT)
    )


def extract_sealed():
    text, source = read_capture_text()
    m = re.search(r"CAPTURE_OUTCOME=(\{[^\n]*?\})\s*$", text, re.M)
    if not m:
        raise SystemExit("build_manifest: CAPTURE_OUTCOME JSON not parsable")
    outcome = json.loads(m.group(1))

    tac_path = os.path.join(REPO, TACTIC_PATH)
    if os.path.isfile(tac_path):
        tactic = {
            "path": TACTIC_PATH,
            "sha256": sha256_file(tac_path),
            "bytes": os.path.getsize(tac_path),
            "present_at_generation": True,
        }
    else:
        t = re.search(r"emitted tactic:.*?bytes=(\d+)\s+sha256=([0-9a-f]{64})", text)
        if not t:
            raise SystemExit("build_manifest: emitted tactic line not found")
        tactic = {
            "path": TACTIC_PATH,
            "sha256": t.group(2),
            "bytes": int(t.group(1)),
            "present_at_generation": False,
        }

    sealed = {
        "outcome": outcome["outcome"],
        "subgoals": outcome["subgoals"],
        "verified_close": outcome["verified_close"],
        "problem_id": outcome["problem"],
        "attempt_id": outcome["attempt"],
        "emitted_tactic": tactic,
        "snapshot": {
            "sha256": outcome["snapshot_sha256"],
            "bytes": outcome["snapshot_bytes"],
            "path": None,
            "note": "No standalone snapshot file in the work directory; the hash and length are the capture's CAPTURE_OUTCOME fields.",
        },
        "source": source,
        "receipt": RECEIPT,
    }
    return sealed


def artefacts():
    out = []
    for dirpath, dirnames, filenames in os.walk(ROOT):
        dirnames[:] = sorted(d for d in dirnames if d != ".git")
        for name in sorted(filenames):
            p = os.path.join(dirpath, name)
            r = rel(p)
            if r == "manifest.json":
                continue
            out.append({"path": r, "sha256": sha256_file(p), "bytes": os.path.getsize(p)})
    out.sort(key=lambda e: e["path"])
    return out


def build():
    inputs = write_inputs()
    manifest = {
        "schema": "tekmerion-discovery-001/manifest@1",
        "root": "tekmerion-discovery-001",
        "generated_utc": datetime.datetime.now(datetime.timezone.utc)
        .replace(microsecond=0)
        .isoformat()
        .replace("+00:00", "Z"),
        "inputs": rel(INPUTS_JSON),
        "sealed_capture": extract_sealed(),
        "artefacts": artefacts(),
    }
    with open(MANIFEST, "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=2, sort_keys=False)
        f.write("\n")
    print(
        "manifest: wrote %s (%d artefacts, sealed subgoals=%d, snapshot=%s)"
        % (
            rel(MANIFEST),
            len(manifest["artefacts"]),
            manifest["sealed_capture"]["subgoals"],
            manifest["sealed_capture"]["snapshot"]["sha256"][:12],
        )
    )
    print(
        "inputs: object=%s query=%s"
        % (
            (inputs["object"]["sha256"] or "absent")[:12],
            (inputs["query"]["sha256"] or "absent")[:12],
        )
    )
    return 0


def verify():
    with open(MANIFEST, "r", encoding="utf-8") as f:
        manifest = json.load(f)
    ok = True

    for e in manifest["artefacts"]:
        p = os.path.join(ROOT, e["path"])
        if not os.path.isfile(p):
            print("MISSING  %s" % e["path"])
            ok = False
            continue
        h = sha256_file(p)
        b = os.path.getsize(p)
        if h != e["sha256"] or b != e["bytes"]:
            print(
                "MISMATCH %s: expected %s/%d got %s/%d"
                % (e["path"], e["sha256"], e["bytes"], h, b)
            )
            ok = False

    inputs = manifest["inputs"]
    with open(os.path.join(ROOT, inputs), "r", encoding="utf-8") as f:
        inp = json.load(f)
    for key in ("object", "query"):
        q = inp[key]
        if not q.get("present"):
            print("INPUT ABSENT %s (recorded as absent)" % key)
            continue
        p = os.path.join(REPO, q["path"])
        if not os.path.isfile(p):
            print("INPUT MISSING %s: %s" % (key, q["path"]))
            ok = False
            continue
        h = sha256_file(p)
        b = os.path.getsize(p)
        if h != q["sha256"] or b != q["bytes"]:
            print("INPUT MISMATCH %s: expected %s/%d got %s/%d" % (key, q["sha256"], q["bytes"], h, b))
            ok = False

    st = manifest["sealed_capture"]["emitted_tactic"]
    p = os.path.join(REPO, st["path"])
    if os.path.isfile(p):
        h = sha256_file(p)
        b = os.path.getsize(p)
        if h != st["sha256"] or b != st["bytes"]:
            print("SEALED MISMATCH %s: expected %s/%d got %s/%d" % (st["path"], st["sha256"], st["bytes"], h, b))
            ok = False
        else:
            print("sealed artefact OK: %s %s %d" % (st["path"], h, b))
    else:
        print("sealed artefact absent (recorded hash not recomputed): %s" % st["path"])

    snap = manifest["sealed_capture"]["snapshot"]
    print("snapshot recorded: %s %d (no standalone file)" % (snap["sha256"], snap["bytes"]))

    if ok:
        print("manifest verify: OK (%d artefacts)" % len(manifest["artefacts"]))
        return 0
    print("manifest verify: FAILED")
    return 1


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] in ("--verify", "-v"):
        sys.exit(verify())
    sys.exit(build())
