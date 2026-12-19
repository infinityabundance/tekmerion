#!/usr/bin/env python3
"""Tests for T11.118.8: durable OpenTimestamps upgrade status and tool."""

from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))
import ots_status  # noqa: E402

STATUS_FILE = REPO / "research/ots-status.json"
UPGRADES = REPO / "research/ots-upgrades"
TOOL = TOOLS / "ots_status.py"

# Every committed anchor at staging c9223338 must stay byte-identical: their
# SHA-256 values are pinned by anchored preregistrations, spend records and
# manifests, so upgrades are committed under research/ots-upgrades/ instead.
ORIGINAL_OTS_SHA256 = {
    "research/axis-a/reserve-target-contracts-v4.json.ots": "dce7aaeac4fca1036faaab2f081f311cbe81596e8b3ecbe368b36304640ff83b",
    "research/axis-a/sealed-reserve-v1.json.ots": "80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304",
    "research/axis-a/sealed-reserve-v2.json.ots": "2e87a63adf7049a16f67ff72f3e04e1f889b0d80e8e460be143ae2bf5221b760",
    "research/axis-a/sealed-reserve-v3.json.ots": "d305a505bb440adba7c911b5a62f04f97808fee7018bd6d3e0afccb3625752f9",
    "research/axis-a/sealed-reserve-v4.json.ots": "20f37c57e8b4ee922ab0504611a3458f228ed2d1d012a1971d735abf3b6a2e40",
    "research/axis-a/sealed-reserve-v5.json.ots": "2ad94298bc189805051f3a459f67e4a6f1b99aa8d8842f5985a0b5e764bd52a5",
    "research/axis-a/sealed-reserve.json.ots": "80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304",
    "research/evidence/crates/tekmerion-0.5.0.sha256.ots": "ea8370fe9811f539df1fd05990dcd2cedb311a40d8be0c9559b08e8ebe5ab14a",
    "research/evidence/crates/tekmerion-0.5.1.sha256.ots": "4721c6232e3a716cdcaf008e04c8b57480ec71faf075c2383027b97f200ef8f9",
    "research/hf-mirror-map.json.ots": "7193e503313fe8e499740cd83b05ad63d3ee4b55a750d945ccd45344e0e9a008",
    "research/sealed/reserve-populations-v4-eligibility.json.ots": "683c238fdee3c40ad447a4d27f0eb77ed3579b18e429f9731ad2be78afd00f63",
    "research/sealed/reserve-populations-v4.json.ots": "bd075b45eb1f373e71e71bf65951ddc46a56b0927fbeb1cbaadd8b2632703bf8",
    "research/sealed/reserve2/preregistration.json.ots": "e44b3c6970f6cb103e239456321da93f10e072b94fe51d8bba914ae2be987b48",
    "research/sealed/reserve3/attempt2/preregistration.json.ots": "de115b0798c89725f99f99234e41fa0ee0c1731a6fa08d8c8abd69f1cf2fbfc8",
    "research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json.ots": "af4347cbe6681a3ae0af9b490e81c63aaadd441f4fc64c0210bf30c4c92864a8",
    "research/sealed/reserve3/attempt2/reexecution/final/preregistration.json.ots": "32ce867e2caeb31de979408dfe597e9034aebcae6f42abeddb909dda1b1aa7f8",
    "research/sealed/reserve3/attempt2/reexecution/preregistration.json.ots": "a66085f9bbda85918b99ae4bf75d7e924e37d206040134f4b413fb7b1f1e01ee",
    "research/sealed/reserve3/preregistration.json.ots": "b4acde9d8273deb092fb54c510d86abe16df2f06d3334fa8f2aebcf7201cf036",
    "research/sealed/reserve3/void-attempt1.json.ots": "469ec344478173f0ecd9e26b0fa48f320832e9125086fb329eca55ca896410eb",
    "research/specs/go-addmulvvw-statement-r2.txt.ots": "4ef6f89d55baac11fe1698b22fb256c53e07e89abb9131c84f26ec12509819f7",
    "research/specs/go-addmulvvw-statement-r3.txt.ots": "e62b541ea5aeba2a57769264762cf93b3ab5522cea1815fa0209986d9ced2161",
    "research/specs/go-holdouts-declaration-r2.md.ots": "8429ffb1b024e205160b4afaf8128c0c720caa129da5a288e23474000de82568",
    "research/specs/go-holdouts-declaration.md.ots": "d28615b0d1d0370295668ff329454e1860b4aa50f9523c5d94d1d3872e2f0b64",
}

PENDING_ANCHORS = [
    "research/axis-a/sealed-reserve-v4.json.ots",
    "research/axis-a/sealed-reserve-v5.json.ots",
    "research/sealed/reserve3/attempt2/preregistration.json.ots",
    "research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json.ots",
    "research/sealed/reserve3/attempt2/reexecution/final/preregistration.json.ots",
    "research/sealed/reserve3/attempt2/reexecution/preregistration.json.ots",
    "research/sealed/reserve3/void-attempt1.json.ots",
]


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_tool(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(TOOL), *args],
        cwd=str(REPO),
        capture_output=True,
        text=True,
        check=False,
    )


class OtsProofParserTests(unittest.TestCase):
    def test_original_proofs_parse_to_known_attestations(self) -> None:
        confirmed = ots_status.parse_ots(
            (REPO / "research/specs/go-addmulvvw-statement-r2.txt.ots").read_bytes()
        )
        self.assertEqual(confirmed["status"], "bitcoin_block_attested")
        self.assertEqual(
            confirmed["bitcoin_attestations"],
            [
                {
                    "block_height": 979360,
                    "merkle_root": "8b15a15d8bd3b95684c368532e5954b565c006b29b7e0d3c083536656090fb6b",
                }
            ],
        )
        holdouts = ots_status.parse_ots(
            (REPO / "research/specs/go-holdouts-declaration-r2.md.ots").read_bytes()
        )
        self.assertEqual(holdouts["status"], "bitcoin_block_attested")
        self.assertEqual(
            holdouts["bitcoin_attestations"],
            [
                {
                    "block_height": 979490,
                    "merkle_root": "72fb1dc0f3da1bb3e438a9b717fd0323a3f77943cfbdf0e951b6429815c849b1",
                }
            ],
        )
        pending = ots_status.parse_ots(
            (REPO / "research/axis-a/sealed-reserve-v4.json.ots").read_bytes()
        )
        self.assertEqual(pending["status"], "calendar_only_pending")
        self.assertEqual(pending["bitcoin_attestations"], [])
        self.assertEqual(len(pending["pending_calendars"]), 4)

    def test_upgraded_proof_parses_and_preserves_anchored_digest(self) -> None:
        original = ots_status.parse_ots(
            (REPO / "research/axis-a/reserve-target-contracts-v4.json.ots").read_bytes()
        )
        upgraded_path = UPGRADES / "axis-a/reserve-target-contracts-v4.json.ots"
        upgraded = ots_status.parse_ots(upgraded_path.read_bytes())
        self.assertEqual(upgraded["status"], "bitcoin_block_attested")
        self.assertEqual(
            upgraded["anchored_file_digest"], original["anchored_file_digest"]
        )
        self.assertEqual(
            {a["block_height"] for a in upgraded["bitcoin_attestations"]},
            {980689, 980690, 980710, 980715},
        )
        roots = {
            a["block_height"]: a["merkle_root"]
            for a in upgraded["bitcoin_attestations"]
        }
        self.assertEqual(
            roots[980689],
            "5f778e05322d39dc827b7a718942e395254533b4aa4302c94edf047dee6ac5d6",
        )
        self.assertEqual(
            roots[980715],
            "57bfd5695ef8e33fdb49a3654a5457595cf7cfb008af5dd0f7bf14302b613396",
        )

    def test_bad_magic_is_rejected(self) -> None:
        with self.assertRaises(ots_status.ParseError):
            ots_status.parse_ots(b"not-an-ots-proof")


class OtsAnchorImmutabilityTests(unittest.TestCase):
    def test_every_original_anchor_is_byte_unchanged(self) -> None:
        for rel, expected in sorted(ORIGINAL_OTS_SHA256.items()):
            path = REPO / rel
            self.assertTrue(path.is_file(), rel)
            self.assertEqual(sha256_file(path), expected, rel)

    def test_status_record_covers_all_committed_anchors(self) -> None:
        status = json.loads(STATUS_FILE.read_text(encoding="utf-8"))
        recorded = {row["path"]: row["sha256"] for row in status["anchors"]}
        for rel, expected in ORIGINAL_OTS_SHA256.items():
            self.assertEqual(recorded.get(rel), expected, rel)


class OtsStatusToolTests(unittest.TestCase):
    def test_status_file_is_canonical_and_deterministic(self) -> None:
        status = ots_status.build_status(REPO, UPGRADES)
        text = ots_status.canonical_json(status)
        self.assertEqual(STATUS_FILE.read_text(encoding="utf-8"), text)
        self.assertEqual(ots_status.canonical_json(status), text)

    def test_check_lists_anchors_and_passes(self) -> None:
        proc = run_tool("--check")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn(
            "SUMMARY: anchors=23 original_bitcoin=2 upgraded_bitcoin=14 pending=7 upgraded_files=14",
            proc.stdout,
        )
        self.assertIn("PENDING: " + ", ".join(PENDING_ANCHORS), proc.stdout)
        self.assertIn(
            "TARGET_MISMATCH: research/axis-a/sealed-reserve.json.ots, "
            "research/sealed/reserve-populations-v4-eligibility.json.ots",
            proc.stdout,
        )
        for rel in ORIGINAL_OTS_SHA256:
            self.assertIn(rel, proc.stdout)
        self.assertIn("ots_status: OK", proc.stdout)

    def test_json_output_matches_committed_status_and_is_stable(self) -> None:
        first = run_tool("--json")
        second = run_tool("--json")
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(first.stdout, second.stdout)
        self.assertEqual(
            first.stdout, STATUS_FILE.read_text(encoding="utf-8")
        )

    def test_summary_counts_and_upgrades(self) -> None:
        status = json.loads(STATUS_FILE.read_text(encoding="utf-8"))
        summary = status["summary"]
        self.assertEqual(summary["anchor_count"], 23)
        self.assertEqual(summary["original_bitcoin_block_attested"], 2)
        self.assertEqual(summary["upgraded_bitcoin_block_attested"], 14)
        self.assertEqual(summary["pending_after_upgrade_attempt"], 7)
        self.assertEqual(summary["upgraded_proofs_committed"], 14)
        self.assertEqual(summary["pending_paths"], PENDING_ANCHORS)
        self.assertEqual(
            summary["target_digest_mismatch_paths"],
            [
                "research/axis-a/sealed-reserve.json.ots",
                "research/sealed/reserve-populations-v4-eligibility.json.ots",
            ],
        )
        rows = {row["path"]: row for row in status["anchors"]}
        for path in PENDING_ANCHORS:
            row = rows[path]
            self.assertEqual(row["upgrade_state"], "pending_after_upgrade_attempt")
            self.assertIsNone(row["upgraded"])
            self.assertEqual(row["status"], "calendar_only_pending")
        upgraded_rows = [row for row in status["anchors"] if row["upgraded"]]
        self.assertEqual(len(upgraded_rows), 14)
        for row in upgraded_rows:
            upgraded = row["upgraded"]
            self.assertEqual(row["upgrade_state"], "upgraded_bitcoin_block_attested")
            self.assertTrue(upgraded["same_anchored_digest"])
            self.assertEqual(upgraded["status"], "bitcoin_block_attested")
            self.assertTrue(upgraded["bitcoin_attestations"])
            self.assertTrue((REPO / upgraded["path"]).is_file())
        self.assertEqual(
            rows["research/axis-a/sealed-reserve.json.ots"]["target"][
                "matching_current_targets"
            ],
            ["research/axis-a/sealed-reserve-v1.json"],
        )
        self.assertEqual(
            rows["research/sealed/reserve-populations-v4-eligibility.json.ots"][
                "target"
            ]["matching_current_targets"],
            [],
        )

    def test_check_fails_on_status_file_mismatch(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tampered = Path(tmp) / "ots-status.json"
            shutil.copy2(STATUS_FILE, tampered)
            data = json.loads(tampered.read_text(encoding="utf-8"))
            data["summary"]["anchor_count"] = 999
            tampered.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
            proc = run_tool("--check", "--status-file", str(tampered))
            self.assertEqual(proc.returncode, 1)
            self.assertIn("FAIL", proc.stderr)
            self.assertIn("status file differs", proc.stderr)

    def test_validation_rejects_upgraded_proof_for_different_anchor(self) -> None:
        status = json.loads(STATUS_FILE.read_text(encoding="utf-8"))
        status["anchors"][0]["upgraded"]["same_anchored_digest"] = False
        errors = ots_status.validate_status(status)
        self.assertTrue(
            any("different file digest" in error for error in errors), errors
        )

    def test_block_observations_cover_every_attested_block(self) -> None:
        observations = json.loads(
            (REPO / "research/ots-block-observations.json").read_text(
                encoding="utf-8"
            )
        )
        self.assertEqual(observations["source"], "https://blockstream.info/api")
        blocks = observations["blocks"]
        status = json.loads(STATUS_FILE.read_text(encoding="utf-8"))
        attested: set[str] = set()
        for row in status["anchors"]:
            proofs = [row]
            if row["upgraded"]:
                proofs.append(row["upgraded"])
            for proof in proofs:
                for att in proof["bitcoin_attestations"]:
                    height = str(att["block_height"])
                    attested.add(height)
                    self.assertIn(height, blocks)
                    block = blocks[height]
                    self.assertEqual(block["merkle_root"], att["merkle_root"])
                    self.assertEqual(block["proof_merkle_root"], att["merkle_root"])
                    self.assertTrue(block["matches_proof"])
                    self.assertGreater(block["timestamp"], 0)
                    self.assertEqual(len(block["hash"]), 64)
        self.assertEqual(attested, set(blocks))


if __name__ == "__main__":
    unittest.main()
