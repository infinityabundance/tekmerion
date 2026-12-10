#!/usr/bin/env python3
"""dev/agent_workflow_demo.py — an external-agent-style API walkthrough.

This script is deliberately written as a *client* of the reference API.  It
imports no internal module, reads no repository file directly and never touches
the evidence tree.  It only runs ``tools/tekmerion_api.py`` as a subprocess and
consumes the JSON envelope.

The documented sequence is:

1. discover capabilities;
2. inspect the x86 BIGNUM_MADD checked evidence;
3. assess the variant-A generalisation claim;
4. list the matching failure event;
5. read that event's diagnoses, links and next actions;
6. confirm that no suggestion was promoted to admitted/checked evidence and
   that the variant-A claim remains unresolved.

Exit status is 0 only when every check passes.  A refusal state reported as
established, a validated kernel role that is actually missing, or an admitted
suggestion is a failure.  The script uses only the Python standard library.

Usage:
    python3 dev/agent_workflow_demo.py
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
API = REPO_ROOT / "tools" / "tekmerion_api.py"
VARIANT_CLAIM = "research/assessments/claims/variant-a-generalises.claim.json"
X86_TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"


class DemoFailure(Exception):
    pass


def must(condition: bool, message: str) -> None:
    if not condition:
        raise DemoFailure(message)


def call(*arguments: str) -> tuple[int, dict]:
    proc = subprocess.run(
        [sys.executable, str(API), *arguments],
        cwd=str(REPO_ROOT),
        capture_output=True,
        text=True,
        check=False,
    )
    try:
        body = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        raise DemoFailure(
            f"the API did not return one JSON document for {arguments}: {exc}"
        ) from exc
    if not isinstance(body, dict) or "schema" not in body:
        raise DemoFailure(f"the API response is not an envelope for {arguments}")
    if "Traceback" in proc.stdout or "Traceback" in proc.stderr:
        raise DemoFailure(f"the API leaked a traceback for {arguments}")
    return proc.returncode, body


def heading(step: str, title: str) -> None:
    print(f"\n[{step}] {title}")


def main() -> int:
    print("Tekmerion reference API — external-agent workflow")
    print(f"repository: {REPO_ROOT}")
    print("client: dev/agent_workflow_demo.py (API subprocess only, no imports)")

    # 1. Discover capabilities.
    heading("1/6", "capabilities")
    code, body = call("capabilities")
    must(code == 0, f"capabilities exited {code}")
    must(body["ok"] is True and body["status"] == "ok", "capabilities is not ok")
    result = body["result"]
    operation_names = [row["name"] for row in result["operations"]]
    must("claim.assess" in operation_names, "claim.assess is not advertised")
    must("failure.show" in operation_names, "failure.show is not advertised")
    schemas_ready = sum(1 for row in result["schemas"] if row["matches_canonical"])
    print(f"    exit={code} ok={body['ok']} status={body['status']}")
    print(f"    operations={len(operation_names)} schemas_ready={schemas_ready}/{len(result['schemas'])}")
    print(f"    authority={result['authority']['claim_assessment']}")

    # 2. Inspect the x86 checked evidence.
    heading("2/6", f"evidence.status --task {X86_TASK}")
    code, body = call("evidence.status", "--task", X86_TASK)
    must(code == 0, f"evidence.status exited {code}")
    evidence = body["result"]
    must(evidence["coverage"] is not None, "the x86 task has no coverage row")
    must(
        evidence["coverage"]["status"] == "official_accepted",
        "the x86 coverage row is not official_accepted",
    )
    must(
        evidence["evidence_bundle"] is not None
        and evidence["evidence_bundle"]["verdict_status"] == "checked",
        "the x86 evidence bundle is not checked",
    )
    claims = {row["id"]: row for row in evidence["claims"]}
    must(
        claims.get("x86-bignum-madd-checked", {}).get("status") == "ESTABLISHED",
        "the x86 checked claim is not ESTABLISHED",
    )
    must(
        claims.get("variant-a-generalises", {}).get("status") == "UNRESOLVED",
        "the variant-A claim is not reported UNRESOLVED",
    )
    print(f"    exit={code} aggregate={evidence['status']}")
    print(f"    coverage.status={evidence['coverage']['status']}")
    print(
        "    evidence_bundle.verdict_status="
        f"{evidence['evidence_bundle']['verdict_status']} "
        f"admitted={str(evidence['evidence_bundle']['admitted']).lower()}"
    )
    print(f"    claim x86-bignum-madd-checked: {claims['x86-bignum-madd-checked']['status']}")
    print(f"    claim variant-a-generalises: {claims['variant-a-generalises']['status']}")
    print(f"    matching failure events={len(evidence['failures'])}")

    # 3. Assess the variant-A generalisation claim.
    heading("3/6", f"claim.assess --claim {VARIANT_CLAIM}")
    code, body = call("claim.assess", "--claim", VARIANT_CLAIM)
    must(code == 1, f"the unresolved claim should exit 1, got {code}")
    must(body["ok"] is True and body["status"] == "not-established", "claim envelope is wrong")
    assessment = body["result"]
    must(assessment["status"] == "UNRESOLVED", "the variant-A claim is not UNRESOLVED")
    must(
        assessment["validated_roles"] == ["variant_a_transfer"],
        "the variant-A validated roles are not exactly the transfer role",
    )
    must(
        "variant_a_kernel_verdict" not in assessment["validated_roles"],
        "a missing kernel role was reported as validated",
    )
    missing = [
        row for row in assessment["residual"] if row["class"] == "MissingEvidence"
    ]
    must(
        any(
            row.get("role") == "variant_a_kernel_verdict"
            and row.get("reason") == "no-checked-verdict"
            for row in missing
        ),
        "the missing kernel evidence is not typed",
    )
    supporting = [
        row for row in assessment["assessment"]["required"]
        if row["role"] == "variant_a_transfer"
    ]
    must(
        bool(supporting)
        and supporting[0]["supported_transitions"] == ["transferred"],
        "the transfer role wrongly supports generalises",
    )
    print(f"    exit={code} ok={body['ok']} api_status={body['status']}")
    print(f"    assessment.status={assessment['status']}")
    print(f"    validated_roles={','.join(assessment['validated_roles'])}")
    print("    missing evidence=variant_a_kernel_verdict reason=no-checked-verdict")
    print(
        "    suggestions="
        f"{assessment['promotion']['suggestions_total']} "
        f"admitted={assessment['promotion']['suggestions_admitted']} "
        f"checked={assessment['promotion']['suggestions_checked']}"
    )

    # 4. List the matching failure event.
    heading("4/6", "failure.list")
    code, body = call("failure.list")
    must(code == 0, f"failure.list exited {code}")
    events = body["result"]["events"]
    matching = [
        row
        for row in events
        if row["outcome_type"] == "backend_exception"
        and "variant" in row["obligation"].lower()
    ]
    must(len(matching) == 1, f"expected exactly one variant-A failure event, got {len(matching)}")
    event = matching[0]
    must(event["logical_invalidity"] is False, "the failure was wrongly labelled a refutation")
    print(f"    exit={code} events={len(events)}")
    print(
        f"    selected {event['id']} {event['outcome_type']} "
        f"{event['epistemic_category']} logical_invalidity={str(event['logical_invalidity']).lower()}"
    )

    # 5. Read the event's next actions and residual.
    heading("5/6", f"failure.show --id {event['id'][:12]}")
    code, body = call("failure.show", "--id", event["id"][:12])
    must(code == 0, f"failure.show exited {code}")
    shown = body["result"]
    must(shown["id"] == event["id"], "failure.show resolved the wrong event")
    must(
        shown["event"]["epistemic"]["logical_invalidity"] is False,
        "the shown event is wrongly a logical refutation",
    )
    must(
        shown["event"]["observation"]["kernel_verdict"] == "absent",
        "the event does not record an absent kernel verdict",
    )
    must(len(shown["next_actions"]) > 0, "the event has no next action")
    for action in shown["next_actions"]:
        must(action["label"] == "suggestion", "a next action is not labelled suggestion")
        must(action["admitted"] is False, "a next action is admitted")
        must(action["checked"] is False, "a next action is checked")
    print(f"    exit={code} diagnoses={shown['counts']['diagnoses']} "
          f"links={shown['counts']['links']} negative={shown['counts']['negative_knowledge']}")
    print(f"    event.observation.kernel_verdict={shown['event']['observation']['kernel_verdict']}")
    for action in shown["next_actions"]:
        print(f"    next-action [suggestion] {action['action']}")

    # 6. Confirm no promotion occurred.
    heading("6/6", "promotion check")
    must(
        body["result"]["event"]["epistemic"]["logical_invalidity"] is False,
        "the resolution was promoted to a refutation",
    )
    promoted = [
        item
        for item in assessment["suggestions"]
        if item["admitted"] is True or item["checked"] is True or item["is_evidence"] is True
    ]
    must(promoted == [], "a suggestion was promoted to evidence")
    must(
        assessment["promotion"]["evidence_from_suggestions"] is False,
        "the API reports evidence from suggestions",
    )
    print("    assessment.status=UNRESOLVED (unchanged)")
    print("    kernel-role-validated=false")
    print(
        "    suggestions: "
        f"admitted={assessment['promotion']['suggestions_admitted']} "
        f"checked={assessment['promotion']['suggestions_checked']} "
        f"evidence_from_suggestions={str(assessment['promotion']['evidence_from_suggestions']).lower()}"
    )
    print("\nRESULT: refusal state correctly reported; no suggestion was promoted.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except DemoFailure as exc:
        print(f"\nDEMO FAIL: {exc}", file=sys.stderr)
        sys.exit(1)
    except Exception as exc:  # a client-side surprise is still a non-zero exit
        print(f"\nDEMO FAIL: unexpected {type(exc).__name__}: {exc}", file=sys.stderr)
        sys.exit(1)
