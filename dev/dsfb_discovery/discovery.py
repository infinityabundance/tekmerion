#!/usr/bin/env python3
"""DSFB discovery prototype (T11.89.20, P1) — DEVELOPMENT ONLY.

This module demonstrates the failure-driven discovery loop the research
programme claims:

    recorded failure -> higher-order residual -> candidate reusable mechanism
    -> certification obligation -> held-out transfer evaluation.

What it is
----------
A **specification-level** replay over a *known* variant population.  The
failure taxonomy is read from the content-addressed failure store and the
variant population from the committed XCII.464 manifest.  Receipt files are
referenced by path and only checked for existence; no proof text, no kernel
log, no object file and no held-out outcome is opened while selecting a rule.

What it is not
--------------
* It is **not** automated proof construction.
* It is **not** a blind synthesis result.  The mechanisms in the rule library
  were implemented by guided engineering (XCII.482/483/489/490/491/492/495),
  and the prototype encodes their specification so the *selection and transfer
  bookkeeping* can be exercised mechanically.
* It makes **no kernel verdict**.  None of the selected rules produces,
  replays or checks a proof here.

The prototype lives under ``dev/`` and is therefore outside the crate package
(``Cargo.toml``'s ``include`` list does not contain ``dev/**``).

Standard library only.  No network.  No cargo.  No HOL.
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import re
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Iterable, Sequence

# ---------------------------------------------------------------------------
# Paths and constants
# ---------------------------------------------------------------------------

REPO_ROOT = Path(__file__).resolve().parents[2]
FAILURE_STORE_DIR = REPO_ROOT / "research" / "failures"
VARIANT_MANIFEST_PATH = (
    REPO_ROOT / "research" / "experiments" / "xcii464" / "variant-manifest.json"
)
RECEIPTS_DIR = REPO_ROOT / "research" / "receipts"

SUBSTITUTION_OPERATOR = "instruction_substitution"
SCHEDULE_OPERATOR = "schedule_reordering"
REGISTER_OPERATOR = "register_permutation"

# The five residual levels.  The ordering is a *depth* ordering, not a severity
# ordering: R0 is the bare obligation, R4 is a capability/verdict gap.
R_LEVELS: dict[str, tuple[str, int]] = {
    "R0": ("obligation", 0),
    "R1": ("structural", 1),
    "R2": ("derivation", 2),
    "R3": ("representation", 3),
    "R4": ("capability", 4),
}
R_ORDER = ("R0", "R1", "R2", "R3", "R4")

# When one record mentions more than one layer, the *current* residual wins.
# A tactic/verdict gap (R4) is terminal; a wrong loop or phase selection (R1)
# invalidates any downstream derivation; a representation/identity mismatch
# (R3) invalidates the algebraic reading; a derivation gap (R2) is the base
# algebraic residual.  Diagnosis-kind overrides in ``classify_event`` handle
# the cases where the record's own taxonomy is more specific than this text.
RESIDUAL_PRIORITY = ("R4", "R1", "R3", "R2")

# The substitution variants that contain no substituted ``lea``.  They emitted
# at the R2 stage before the two-operand address build existed.  Derived from
# ``research/experiments/xcii464/README.md`` (the ``instruction_substitution``
# result table: the ``xor``-only rows) and receipted in XCII.489 §4.
XOR_ONLY_SUBSTITUTION_INDICES = frozenset(
    {6, 7, 8, 13, 15, 21, 29, 30, 31, 34, 36, 43}
)

# The substitution variants in which *both* leas were substituted (decoded 0).
# The complement of this set within the lea-containing variants retains one
# direct ``lea`` (decoded 1).  Derived from the same XCII.464 table and
# receipted in XCII.489 §"why the lea lowering does not move these 38".
BOTH_LEA_SUBSTITUTED_INDICES = frozenset(
    {0, 1, 2, 9, 10, 11, 24, 27, 40, 42, 49}
)

# The schedule-reordering variants the outer-composition contract refused.
# Derived from XCII.482 §2 (also the manifest's nine ``outer-composition``
# failures) and receipted in XCII.482/483/492.
SCHEDULE_REFUSED_INDICES = frozenset({0, 16, 35, 36, 37, 38, 39, 40, 41})

# ---------------------------------------------------------------------------
# Deterministic content addressing
# ---------------------------------------------------------------------------


def canonical_bytes(value: object) -> bytes:
    """Canonical JSON bytes; no wall-clock, no locale, no hash seed."""
    return json.dumps(
        value, sort_keys=True, separators=(",", ":"), ensure_ascii=False
    ).encode("utf-8")


def content_id(value: object) -> str:
    """A deterministic content address for a plain data value."""
    if hasattr(value, "__dataclass_fields__"):
        value = asdict(value)  # type: ignore[arg-type]
    return hashlib.sha256(canonical_bytes(value)).hexdigest()


# ---------------------------------------------------------------------------
# Failure records and the R0-R4 classifier
# ---------------------------------------------------------------------------


class LeakageError(Exception):
    """The selector was handed a failure outside the development split."""


@dataclass(frozen=True)
class Failure:
    """One failure, either a store event or a variant-level instance."""

    key: str
    source: str
    r_level: str
    reason: str
    markers: tuple[str, ...]
    operator: str | None = None
    index: int | None = None
    split: str = "not_split"  # development | held_out | not_split
    detail: str = ""

    def __post_init__(self) -> None:
        if self.r_level not in R_LEVELS:
            raise ValueError(f"unknown residual level: {self.r_level!r}")
        if self.split not in ("development", "held_out", "not_split"):
            raise ValueError(f"unknown split: {self.split!r}")

    @property
    def level_name(self) -> str:
        return R_LEVELS[self.r_level][0]

    @property
    def level_rank(self) -> int:
        return R_LEVELS[self.r_level][1]


# Marker table.  This is the documented mapping from a decoded residual token
# to a level.  It is deliberately token based: the store records free text and
# named gaps, not a normative enum, and the receipts name the exact tactics.
MARKER_PATTERNS: dict[str, re.Pattern[str]] = {
    "R1": re.compile(
        r"InnerNotNested|NoOuterLoop|NoInnerLoop|not contained|CFG region|"
        r"nested phase|phase pair|loop identity|loop/test selection|adjacency",
        re.IGNORECASE,
    ),
    "R2": re.compile(
        r"NoIndexedStore|IndexSumNotConstant|indexed store|index relation|"
        r"two inner operand loads|carry recurrence|stored-limb|"
        r"modular-reduction|REDUCE_STEP_ARITH|NatMulAddMod",
        re.IGNORECASE,
    ),
    "R3": re.compile(
        r"UncertifiedBound|representation|significance|register-token|"
        r"ObjectMismatch|audited answer identity|no-audited-answer-identity",
        re.IGNORECASE,
    ),
    "R4": re.compile(
        r"X_GEN_TAC|dest_eq|Failure\(\"hd\"\)|Failure\(\"tryfind\"\)|"
        r"typechecking|tactic exception|tactic-exception|MISSING_VERDICT|"
        r"proof script|kernel instantiation|EXIT_CONSERVATION_UNCLOSED",
        re.IGNORECASE,
    ),
}

# A diagnosis kind is a stronger signal than free-text outcome tokens, except
# for the generic ``semantic_gap`` / ``mathematical_residual`` kinds, which are
# refined by the text.
DIAGNOSIS_LEVEL: dict[str, str] = {
    "abstraction_gap": "R1",
    "tactic_failure": "R4",
    "representation_mismatch": "R3",
    "assurance_refusal": "R3",
    "resource_exhaustion": "R0",
}


def current_diagnoses(diagnoses: Iterable[dict]) -> list[dict]:
    """Drop diagnoses that a later diagnosis explicitly supersedes."""
    diagnoses = list(diagnoses)
    superseded = {
        d.get("supersedes") for d in diagnoses if d.get("supersedes") is not None
    }
    return [d for d in diagnoses if d.get("id") not in superseded]


def event_text(
    event: dict,
    diagnoses: Iterable[dict] = (),
    negative: Iterable[dict] = (),
) -> str:
    """Collect the free text a classification may read.  No file is opened."""
    parts: list[str] = [
        str(event.get("attempt", "")),
        str(event.get("obligation", "")),
        str(event.get("epistemic", {}).get("category", "")),
    ]
    outcome = event.get("outcome", {})
    for key in ("type", "detail", "residual", "diagnostic", "statement", "violation", "operation"):
        if key in outcome:
            parts.append(str(outcome[key]))
    observation = event.get("observation", {})
    for key in (
        "refusal",
        "exception",
        "status",
        "named_gap",
        "named_residual",
        "tactic_exception",
        "reason",
    ):
        if key in observation:
            parts.append(str(observation[key]))
    for dependency in event.get("dependencies", []):
        parts.append(str(dependency.get("obligation", "")))
        parts.append(str(dependency.get("description", "")))
    for diagnosis in diagnoses:
        parts.append(str(diagnosis.get("kind", "")))
        parts.append(str(diagnosis.get("rationale", "")))
        for evidence in diagnosis.get("evidence", []):
            parts.append(str(evidence.get("detail", "")))
    for entry in negative:
        parts.append(str(entry.get("statement", "")))
        parts.append(str(entry.get("domain", "")))
    return "\n".join(parts)


def classify_text(text: str) -> tuple[str, tuple[str, ...]]:
    """Map free text to a level and the markers that produced it.

    The first matching level in :data:`RESIDUAL_PRIORITY` is the current
    residual; the marker tuple keeps every layer the text names so a reviewer
    can see the upstream dependencies.
    """
    markers: list[str] = []
    level = "R0"
    for candidate in RESIDUAL_PRIORITY:
        match = MARKER_PATTERNS[candidate].search(text)
        if match:
            if level == "R0":
                level = candidate
            markers.append(match.group(0))
    if not markers:
        markers.append("unclassified-obligation")
    return level, tuple(markers)


def classify_event(
    event: dict,
    diagnoses: Iterable[dict] = (),
    negative: Iterable[dict] = (),
) -> tuple[str, str, tuple[str, ...]]:
    """Classify one store event into (level, reason, markers)."""
    outcome_type = str(event.get("outcome", {}).get("type", ""))
    if outcome_type == "resource_exhausted":
        return "R0", "resource-exhausted", ("RESOURCE_EXHAUSTED",)

    for diagnosis in current_diagnoses(diagnoses):
        level = DIAGNOSIS_LEVEL.get(str(diagnosis.get("kind", "")))
        if level is not None:
            return level, f"diagnosis:{diagnosis['kind']}", (str(diagnosis["kind"]),)

    level, markers = classify_text(event_text(event, diagnoses, negative))
    return level, markers[0], markers


def family_of_attempt(attempt: str) -> str:
    """``x86.bignum_madd.BIGNUM_MADD_CORRECT/...`` -> ``bignum_madd``."""
    head = attempt.split("/", 1)[0]
    parts = head.split(".")
    if len(parts) >= 2:
        return parts[1]
    return head or "unknown"


def _load_store_module(repo_root: Path):
    """Load ``dev/failure_store/store.py`` without touching ``sys.path``."""
    path = Path(repo_root) / "dev" / "failure_store" / "store.py"
    spec = importlib.util.spec_from_file_location("tekmerion_failure_store", path)
    if spec is None or spec.loader is None:  # pragma: no cover - defensive
        raise ImportError(f"cannot load the failure store from {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def load_failure_store(repo_root: Path = REPO_ROOT) -> tuple[Failure, ...]:
    """Read the failure store through its validated API and classify each event.

    Only ``research/failures/**`` and (optionally) ``research/axis-a/supersessions.json``
    are read.  No proof content is opened.
    """
    repo_root = Path(repo_root)
    store_module = _load_store_module(repo_root)
    store = store_module.FailureStore(
        repo_root / "research" / "failures", repo_root=repo_root
    )
    events = store.events()
    diagnoses = list(store.diagnoses().values())
    negative = list(store.negative().values())

    diagnoses_by_event: dict[str, list[dict]] = {}
    for diagnosis in diagnoses:
        diagnoses_by_event.setdefault(diagnosis["of"], []).append(diagnosis)

    negative_by_event: dict[str, list[dict]] = {}
    for entry in negative:
        for event_id in entry.get("events", []):
            negative_by_event.setdefault(event_id, []).append(entry)

    failures: list[Failure] = []
    for event_id in sorted(events):
        event = events[event_id]
        level, reason, markers = classify_event(
            event,
            diagnoses_by_event.get(event_id, ()),
            negative_by_event.get(event_id, ()),
        )
        failures.append(
            Failure(
                key=f"store:{event_id[:12]}",
                source=f"store:{event_id}",
                r_level=level,
                reason=reason,
                markers=markers,
                operator=family_of_attempt(str(event.get("attempt", ""))),
                split="not_split",
                detail=str(event.get("obligation", "")),
            )
        )
    return tuple(failures)


# ---------------------------------------------------------------------------
# Variant population and the development / held-out split
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Split:
    """Even substitution index -> development; odd -> held out."""

    operator: str = SUBSTITUTION_OPERATOR

    def label(self, index: int) -> str:
        return "development" if index % 2 == 0 else "held_out"

    def development_indices(self, count: int = 50) -> tuple[int, ...]:
        return tuple(i for i in range(count) if i % 2 == 0)

    def heldout_indices(self, count: int = 50) -> tuple[int, ...]:
        return tuple(i for i in range(count) if i % 2 == 1)


def load_variant_manifest(path: Path = VARIANT_MANIFEST_PATH) -> dict:
    return json.loads(Path(path).read_text(encoding="utf-8"))


def substitution_variant_failures(
    manifest: dict, split: Split | None = None
) -> tuple[Failure, ...]:
    """The receipted R2 (address-derivation) failures of the substitution arm.

    The label is the *pre-XCII.490* state: every lea-containing substitution
    refused at ``OuterIndexRelation::derive``; the xor-only variants emitted.
    This is the state the two-operand address build addressed.  It is not a
    claim about the manifest's current kernel status (all 50 substitution
    variants are ``emitted-unchecked``).
    """
    split = split or Split()
    failures: list[Failure] = []
    for variant in manifest.get("variants", []):
        if variant.get("operator") != SUBSTITUTION_OPERATOR:
            continue
        index = int(variant["index"])
        if index in XOR_ONLY_SUBSTITUTION_INDICES:
            continue
        markers = ["IndexSumNotConstant", "lea_substituted"]
        if index not in BOTH_LEA_SUBSTITUTED_INDICES:
            markers.append("direct_lea")
        failures.append(
            Failure(
                key=f"subst:{index:03d}",
                source="receipt:xcii489/xcii490",
                r_level="R2",
                reason=(
                    "outer-composition-refused: the two inner operand loads are "
                    "not derived from the two-operand address build"
                ),
                markers=tuple(markers),
                operator=SUBSTITUTION_OPERATOR,
                index=index,
                split=split.label(index),
                detail=(
                    "the substituted mov/add address build is not recognised as "
                    "the lea pointer"
                ),
            )
        )
    return tuple(sorted(failures, key=lambda failure: failure.index))


def schedule_variant_failures() -> tuple[Failure, ...]:
    """The receipted R1 (loop-identity) failures of the schedule arm.

    These are demonstration instances only; the required development/held-out
    split is defined for the substitution variants.  They let the library's R1
    rules be exercised mechanically.
    """
    failures: list[Failure] = []
    for index in sorted(SCHEDULE_REFUSED_INDICES):
        failures.append(
            Failure(
                key=f"sched:{index:03d}",
                source="store:50206946/receipt:xcii482",
                r_level="R1",
                reason=(
                    "outer-composition-refused: the reordered loop is not "
                    "contained in its CFG region"
                ),
                markers=("InnerNotNested", "flag-preserving-gap"),
                operator=SCHEDULE_OPERATOR,
                index=index,
                split="development",  # demonstration population, not the split
                detail=(
                    "a flag-preserving move between the compare and its branch "
                    "hides the test and the bound"
                ),
            )
        )
    return tuple(failures)


# ---------------------------------------------------------------------------
# Certificates
# ---------------------------------------------------------------------------


class UncertifiedRuleError(Exception):
    """A rule's certificate reference does not resolve to a known certificate."""


# Trivial identities in the ``ADD_ASSOC`` class.  These are *references to the
# algebraic obligation*, not checked applications.  No kernel verdict is
# claimed by naming them.
IDENTITY_CERTIFICATES: dict[str, str] = {
    "ADD_ASSOC": "((a + b) + c) = (a + (b + c))  [associativity of addition]",
    "ADD_COMM": "(a + b) = (b + a)  [commutativity of addition]",
    "WORD_ADD_ASSOC": "((a + b) + c) = (a + (b + c))  [64-bit word modular addition]",
    "WORD_ADD_COMM": "(a + b) = (b + a)  [64-bit word modular addition]",
}


@dataclass(frozen=True)
class Certificate:
    id: str
    kind: str  # identity | receipt
    ref: str
    statement: str


def _receipt(id_suffix: str, statement: str) -> Certificate:
    ref = f"research/receipts/{id_suffix}.md"
    return Certificate(
        id=f"receipt:{id_suffix}",
        kind="receipt",
        ref=ref,
        statement=statement,
    )


def build_certificate_registry() -> dict[str, Certificate]:
    registry: dict[str, Certificate] = {
        name: Certificate(name, "identity", name, statement)
        for name, statement in IDENTITY_CERTIFICATES.items()
    }
    receipts = (
        _receipt(
            "xcii482-loop-identity-transfer",
            "CFG-nesting loop identity and flag-preserving test/bound scan (R1)",
        ),
        _receipt(
            "xcii483-schedule-independent-close",
            "schedule-independent exit split; the nine reorders' exact residual",
        ),
        _receipt(
            "xcii489-lea-normalisation",
            "lea lowered as a flag-preserving 64-bit address addition (R2)",
        ),
        _receipt(
            "xcii490-two-operand-address",
            "two-operand Intel address build recognised as the lea counterpart (R2)",
        ),
        _receipt(
            "xcii491-substitution-close",
            "the substituted pointer maps the product operands (R2/R3)",
        ),
        _receipt(
            "xcii492-schedule-kernel-census",
            "kernel census of the schedule-reordering answer digests (R4 evidence)",
        ),
        _receipt(
            "xcii495-substitution-script",
            "shape-selected conjuncts; entry ghosts by decoded identity (R4)",
        ),
        _receipt(
            "xcii460-sibling-transfer",
            "significance-ordered invariant window for a renamed accumulator (R3)",
        ),
        _receipt(
            "xcii481-errata",
            "errata for the register-permutation representation residual (R3)",
        ),
    )
    for cert in receipts:
        registry[cert.id] = cert
    return registry


CERTIFICATES: dict[str, Certificate] = build_certificate_registry()


def validate_certificate(
    certificate_id: str, repo_root: Path = REPO_ROOT
) -> Certificate:
    """Resolve and validate a certificate reference.

    An identity must be a known ``ADD_ASSOC``-class identity.  A receipt must
    be an existing file under the repository.  Existence is checked with
    ``is_file()``; the receipt is never read, so no proof text is opened.
    """
    certificate = CERTIFICATES.get(certificate_id)
    if certificate is None:
        raise UncertifiedRuleError(
            f"no certificate registered under {certificate_id!r}"
        )
    if certificate.kind == "identity":
        if certificate.ref not in IDENTITY_CERTIFICATES:
            raise UncertifiedRuleError(
                f"unknown trivial identity: {certificate.ref!r}"
            )
        return certificate
    if certificate.kind == "receipt":
        path = Path(repo_root) / certificate.ref
        if not path.is_file():
            raise UncertifiedRuleError(
                f"certificate receipt not found: {certificate.ref}"
            )
        return certificate
    raise UncertifiedRuleError(
        f"unknown certificate kind for {certificate_id!r}: {certificate.kind!r}"
    )


# ---------------------------------------------------------------------------
# The rule library
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Rule:
    """A candidate reusable mechanism.

    ``predicate`` is one of the documented predicate kinds below.  The rule is
    selected only if ``validate_certificate`` accepts ``certificate`` and every
    ``evidence`` receipt exists.
    """

    name: str
    r_level: str
    predicate: str
    predicate_doc: str
    certificate: str
    obligations: tuple[str, ...]
    evidence: tuple[str, ...] = ()
    requires: tuple[str, ...] = ()

    def matches(self, failure: Failure) -> bool:
        if failure.r_level != self.r_level:
            return False
        if self.predicate == "loop_identity":
            return bool(
                {"InnerNotNested", "abstraction_gap", "loop-identity"}
                & set(failure.markers)
            )
        if self.predicate == "flag_preserving_test":
            return "flag-preserving-gap" in failure.markers
        if self.predicate == "direct_lea_address":
            return (
                failure.operator == SUBSTITUTION_OPERATOR
                and "direct_lea" in failure.markers
            )
        if self.predicate == "lea_substituted_address":
            return (
                failure.operator == SUBSTITUTION_OPERATOR
                and "lea_substituted" in failure.markers
            )
        if self.predicate == "script_capability":
            return bool(
                {"X_GEN_TAC", "dest_eq", "MISSING_VERDICT", "tactic_failure"}
                & set(failure.markers)
            )
        if self.predicate == "representation_order":
            return "representation_mismatch" in failure.markers
        return False


def rule_library() -> tuple[Rule, ...]:
    """The certified rule library.  Sorted by name for determinism."""
    rules = (
        Rule(
            name="cfg_nested_loop",
            r_level="R1",
            predicate="loop_identity",
            predicate_doc=(
                "select the outer/inner loop pair by strict CFG nesting "
                "(inner body contained in outer, distinct headers), not by "
                "first-update/adjacency lookup"
            ),
            certificate="receipt:xcii482-loop-identity-transfer",
            obligations=(
                "inner.body is strictly contained in outer.body",
                "inner.header != outer.header",
                "the outer induction is the unique unit-stride update in the "
                "outer-only region",
            ),
            evidence=(
                "research/receipts/xcii483-schedule-independent-close.md",
                "research/receipts/xcii492-schedule-kernel-census.md",
            ),
            requires=("flag_preserving_scan",),
        ),
        Rule(
            name="flag_preserving_scan",
            r_level="R1",
            predicate="flag_preserving_test",
            predicate_doc=(
                "select the loop-back test and the bound by scanning back over "
                "instructions that provably do not write the flags, stopping at "
                "the first unknown or flag-writing instruction"
            ),
            certificate="receipt:xcii482-loop-identity-transfer",
            obligations=(
                "every skipped instruction has no flag write",
                "the scan stops at the first unknown or flag-writing instruction",
                "the selected test is the last flag writer before the branch",
            ),
            evidence=("research/receipts/xcii483-schedule-independent-close.md",),
        ),
        Rule(
            name="lea_as_address_add",
            r_level="R2",
            predicate="direct_lea_address",
            predicate_doc=(
                "a direct `lea dst,[base + index*scale + disp]` is a 64-bit "
                "modular address addition with no carry, flag or memory effect"
            ),
            certificate="WORD_ADD_ASSOC",
            obligations=(
                "dst = base + index*scale + disp (mod 2^64)",
                "no carry enters or leaves the effect",
                "no flag and no memory access",
            ),
            evidence=("research/receipts/xcii489-lea-normalisation.md",),
        ),
        Rule(
            name="two_operand_address_build",
            r_level="R2",
            predicate="lea_substituted_address",
            predicate_doc=(
                "the in-place Intel sequence `mov d,index; add d,d (x3); "
                "add d,base; add d,disp` is the affine address "
                "`base + 8*index + disp` (mod 2^64), the lea branch's counterpart"
            ),
            certificate="ADD_ASSOC",
            obligations=(
                "(base + 8*index) + disp = base + (8*index + disp) (mod 2^64)",
                "three doublings give the scale 8 (k = 3)",
                "a whole-limb displacement gives the limb offset disp/8",
            ),
            evidence=(
                "research/receipts/xcii490-two-operand-address.md",
                "research/receipts/xcii491-substitution-close.md",
            ),
            requires=("lea_as_address_add",),
        ),
        Rule(
            name="shape_selected_conjuncts",
            r_level="R4",
            predicate="script_capability",
            predicate_doc=(
                "select the postcondition conjuncts by shape (an ORELSE chain), "
                "not by position, and select the entry words by decoded identity"
            ),
            certificate="receipt:xcii495-substitution-script",
            obligations=(
                "each closer is applied only to a conjunct of its shape",
                "a non-matching conjunct is left as an observable residual "
                "(ALL_TAC), never bound to the wrong closer",
                "the terminal close fails closed instead of raising hd/dest_eq",
            ),
            evidence=("research/receipts/xcii491-substitution-close.md",),
        ),
        Rule(
            name="significance_ordered_window",
            r_level="R3",
            predicate="representation_order",
            predicate_doc=(
                "order a renamed accumulator window by base-power significance, "
                "not by register-token iteration order"
            ),
            certificate="receipt:xcii460-sibling-transfer",
            obligations=(
                "the invariant window is sorted by base-power degree",
                "register-token order is not treated as significance order",
            ),
            evidence=("research/receipts/xcii481-errata.md",),
        ),
    )
    return tuple(sorted(rules, key=lambda rule: rule.name))


def uncertified_control_rule() -> Rule:
    """A rule with no resolvable certificate; it must never be selected."""
    return Rule(
        name="heuristic_guess",
        r_level="R2",
        predicate="lea_substituted_address",
        predicate_doc=(
            "an unbacked heuristic that rewrites the address sequence without "
            "an algebraic certificate"
        ),
        certificate="ADD_MAGIC",
        obligations=("unspecified",),
    )


# ---------------------------------------------------------------------------
# Deterministic selection
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Selection:
    addressing: tuple[str, ...]  # rules that directly cover development failures
    prerequisites: tuple[str, ...]  # certified prerequisite mechanisms
    selected: tuple[str, ...]  # addressing + prerequisites, topologically ordered
    refused: tuple[tuple[str, str], ...]  # (rule, reason), sorted
    coverage: tuple[tuple[str, int], ...]  # (rule, development failures covered)
    uncovered: tuple[str, ...]
    dev_failures: int
    dev_covered: int

    def coverage_of(self, name: str) -> int:
        for rule_name, count in self.coverage:
            if rule_name == name:
                return count
        return 0

    @property
    def refused_names(self) -> tuple[str, ...]:
        return tuple(name for name, _ in self.refused)


def _certify_rules(
    rules: Sequence[Rule], repo_root: Path
) -> tuple[list[Rule], list[tuple[str, str]]]:
    certified: list[Rule] = []
    refused: list[tuple[str, str]] = []
    for rule in sorted(rules, key=lambda item: item.name):
        try:
            validate_certificate(rule.certificate, repo_root)
            for evidence in rule.evidence:
                if not (Path(repo_root) / evidence).is_file():
                    raise UncertifiedRuleError(
                        f"evidence receipt not found: {evidence}"
                    )
        except UncertifiedRuleError as error:
            refused.append((rule.name, str(error)))
        else:
            certified.append(rule)

    # A rule whose prerequisite is not itself certified cannot be selected.
    changed = True
    while changed:
        changed = False
        names = {rule.name for rule in certified}
        for rule in list(certified):
            missing = [req for req in rule.requires if req not in names]
            if missing:
                certified.remove(rule)
                refused.append(
                    (rule.name, f"prerequisite not certified: {', '.join(missing)}")
                )
                changed = True
    return certified, sorted(refused)


def _expand_prerequisites(
    addressing: Sequence[Rule], certified: Sequence[Rule]
) -> tuple[str, ...]:
    by_name = {rule.name: rule for rule in certified}
    ordered: list[str] = []
    visiting: set[str] = set()
    done: set[str] = set()

    def visit(name: str) -> None:
        if name in done:
            return
        if name in visiting:
            raise UncertifiedRuleError(f"prerequisite cycle at {name!r}")
        visiting.add(name)
        rule = by_name[name]
        for requirement in rule.requires:
            visit(requirement)
        visiting.remove(name)
        done.add(name)
        ordered.append(name)

    for rule in addressing:
        visit(rule.name)
    return tuple(ordered)


def select_rules(
    failures: Sequence[Failure],
    rules: Sequence[Rule] | None = None,
    repo_root: Path = REPO_ROOT,
) -> Selection:
    """Select a certified, deterministic rule set for *development* failures.

    The function refuses any failure whose ``split`` is not ``development``.
    Held-out outcomes are therefore not an input to selection by construction.
    """
    repo_root = Path(repo_root)
    failures = tuple(sorted(failures, key=lambda failure: failure.key))
    for failure in failures:
        if failure.split != "development":
            raise LeakageError(
                "select_rules received a non-development failure: "
                f"{failure.key} (split={failure.split})"
            )

    rules = tuple(rules) if rules is not None else rule_library()
    certified, refused = _certify_rules(rules, repo_root)

    coverage: dict[str, tuple[str, ...]] = {
        rule.name: tuple(
            failure.key for failure in failures if rule.matches(failure)
        )
        for rule in certified
    }

    uncovered = {failure.key for failure in failures}
    addressing: list[Rule] = []
    while True:
        best: Rule | None = None
        best_key: tuple[int, int, str] | None = None
        for rule in certified:
            if rule in addressing:
                continue
            gain = len(set(coverage[rule.name]) & uncovered)
            if gain == 0:
                continue
            key = (-gain, -len(coverage[rule.name]), rule.name)
            if best_key is None or key < best_key:
                best, best_key = rule, key
        if best is None:
            break
        addressing.append(best)
        uncovered -= set(coverage[best.name])

    ordered = _expand_prerequisites(addressing, certified)
    by_name = {rule.name: rule for rule in certified}
    prerequisite_names = tuple(
        name for name in ordered if name not in {rule.name for rule in addressing}
    )
    dev_covered = len({failure.key for failure in failures} - uncovered)

    return Selection(
        addressing=tuple(rule.name for rule in addressing),
        prerequisites=prerequisite_names,
        selected=ordered,
        refused=tuple(refused),
        coverage=tuple(
            (rule.name, len(coverage[rule.name])) for rule in certified
        ),
        uncovered=tuple(sorted(uncovered)),
        dev_failures=len(failures),
        dev_covered=dev_covered,
    )


# ---------------------------------------------------------------------------
# Evaluation (development and held-out)
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Coverage:
    split: str
    failures: int
    covered: int
    indices: tuple[int, ...]
    covered_indices: tuple[int, ...]

    @property
    def ratio(self) -> float:
        return 1.0 if self.failures == 0 else self.covered / self.failures


def evaluate(
    selected: Sequence[str],
    failures: Sequence[Failure],
    split: str,
    rules: Sequence[Rule] | None = None,
) -> Coverage:
    """Report coverage of ``failures`` in ``split`` by the selected rules.

    This is called *after* selection.  It never feeds back into selection.
    """
    rules = tuple(rules) if rules is not None else rule_library()
    by_name = {rule.name: rule for rule in rules}
    selected_rules = [by_name[name] for name in selected if name in by_name]
    relevant = sorted(
        (failure for failure in failures if failure.split == split),
        key=lambda failure: failure.index if failure.index is not None else -1,
    )
    covered = [
        failure
        for failure in relevant
        if any(rule.matches(failure) for rule in selected_rules)
    ]
    return Coverage(
        split=split,
        failures=len(relevant),
        covered=len(covered),
        indices=tuple(
            failure.index for failure in relevant if failure.index is not None
        ),
        covered_indices=tuple(
            failure.index for failure in covered if failure.index is not None
        ),
    )


# ---------------------------------------------------------------------------
# The discovery trace
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class DiscoveryTrace:
    trace_id: str
    store_failures: tuple[Failure, ...]
    level_counts: tuple[tuple[str, int], ...]
    recorded_failure: Failure
    higher_order_residual: str
    selection: Selection
    certificates: tuple[Certificate, ...]
    development: Coverage
    heldout: Coverage
    split_counts: tuple[tuple[str, int], ...]
    uncertified_control: tuple[str, str]
    leakage_control: str


def discover(repo_root: Path = REPO_ROOT) -> DiscoveryTrace:
    """Run the discovery loop over the substitution R2 residual."""
    repo_root = Path(repo_root)
    store_failures = load_failure_store(repo_root)
    manifest = load_variant_manifest(repo_root / "research" / "experiments" / "xcii464" / "variant-manifest.json")
    split = Split()

    all_failures = substitution_variant_failures(manifest, split)
    development = tuple(
        failure for failure in all_failures if failure.split == "development"
    )
    heldout = tuple(failure for failure in all_failures if failure.split == "held_out")

    rules = rule_library() + (uncertified_control_rule(),)
    selection = select_rules(development, rules, repo_root)

    by_name = {rule.name: rule for rule in rules}
    certificates = tuple(
        validate_certificate(by_name[name].certificate, repo_root)
        for name in selection.selected
    )

    development_coverage = evaluate(selection.selected, all_failures, "development", rules)
    heldout_coverage = evaluate(selection.selected, all_failures, "held_out", rules)

    uncertified_name = uncertified_control_rule().name
    uncertified_reason = dict(selection.refused).get(uncertified_name, "not refused")
    if uncertified_name in selection.selected:
        raise AssertionError("an uncertified rule was selected")

    # Leakage control: the selector must reject a held-out failure outright.
    leakage_message = "not raised"
    try:
        select_rules(development + (heldout[0],), rules, repo_root)
    except LeakageError as error:
        leakage_message = str(error)
    else:  # pragma: no cover - the guard must fire
        raise AssertionError("select_rules accepted a held-out failure")

    level_counts: dict[str, int] = {level: 0 for level in R_ORDER}
    for failure in store_failures:
        level_counts[failure.r_level] += 1

    recorded_failure = development[0] if development else all_failures[0]
    higher_order_residual = (
        "R2 derivation: the address-form derivation recognises `lea` and the "
        "three-operand `add` but not the in-place two-operand build, so the "
        "substituted address does not reconstruct the `(base, index, disp)` "
        "pointer; this is a class residual, not a single-variant defect."
    )

    split_counts = (
        ("development_variants", len(split.development_indices())),
        ("heldout_variants", len(split.heldout_indices())),
        ("development_failures", len(development)),
        ("heldout_failures", len(heldout)),
        ("xor_only_non_failures", len(XOR_ONLY_SUBSTITUTION_INDICES)),
    )

    payload = {
        "store_failures": [asdict(failure) for failure in store_failures],
        "recorded_failure": asdict(recorded_failure),
        "selection": asdict(selection),
        "development": asdict(development_coverage),
        "heldout": asdict(heldout_coverage),
        "split_counts": split_counts,
    }
    return DiscoveryTrace(
        trace_id=content_id(payload),
        store_failures=store_failures,
        level_counts=tuple((level, level_counts[level]) for level in R_ORDER),
        recorded_failure=recorded_failure,
        higher_order_residual=higher_order_residual,
        selection=selection,
        certificates=certificates,
        development=development_coverage,
        heldout=heldout_coverage,
        split_counts=split_counts,
        uncertified_control=(uncertified_name, uncertified_reason),
        leakage_control=leakage_message,
    )


__all__ = [
    "CERTIFICATES",
    "IDENTITY_CERTIFICATES",
    "Certificate",
    "Coverage",
    "DiscoveryTrace",
    "Failure",
    "LeakageError",
    "R_LEVELS",
    "R_ORDER",
    "Rule",
    "Selection",
    "Split",
    "UncertifiedRuleError",
    "classify_event",
    "classify_text",
    "content_id",
    "discover",
    "evaluate",
    "load_failure_store",
    "load_variant_manifest",
    "rule_library",
    "select_rules",
    "substitution_variant_failures",
    "schedule_variant_failures",
    "validate_certificate",
]
