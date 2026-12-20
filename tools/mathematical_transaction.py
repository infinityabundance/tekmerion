#!/usr/bin/env python3
"""Mathematical transactions as a core architectural primitive (T11.126.4).

Every speculative mathematical construction runs inside an explicit transaction
scope.  A transaction owns:

* an immutable/persistent mathematical DAG built over a weakly-interned node
  table (hash-consing that never retains unreachable nodes by itself);
* an explicit scope arena (the lifetime of speculative nodes is the scope, not
  a forced garbage collection);
* a persistent map root for snapshot isolation (reads see the snapshot taken
  at ``begin``; writes are private to the transaction);
* a resource reservation with aggregate-budget admission (mirroring the
  existing ``tools/cap.sh`` preflight rules);
* a verified-commit gate: only a result carrying an independent
  ``VerificationWitness`` (checker, 64-hex proof digest, matching kernel
  fingerprint) enters committed certified state.

``rollback`` discards the speculative root and closes the scope arena, then
emits one bounded, content-addressed obstruction record.  The record contains
only digests, counts and bounded text — never the failed proof state — and is
classified as empirical strategy failure (``may_exclude=false``,
``scheduling_weight`` only), so it can feed DSFB scheduling and the defeater
ledger without becoming a claim of refutation.

This is a prototype, not a theorem and not a kernel.  It never reads answer
text or protected proof paths.  It is standard-library only and needs no
network.  See ``research/receipts/t11_126_4-mathematical-transactions.md``.

Run:
    python3 tools/mathematical_transaction.py bench --out .bench/t11_126_4/bench.json
    python3 tools/mathematical_transaction.py ingest-benchmark \\
        --report research/receipts/t11_126_6-measurements/failed_construction_benchmark.json
"""

from __future__ import annotations

import argparse
import gc
import hashlib
import importlib.util
import json
import re
import sys
import time
import weakref
from collections import OrderedDict
from pathlib import Path
from typing import Any, Callable, Iterable, Sequence

ROOT = Path(__file__).resolve().parent.parent

SCHEMA_BENCH = "tekmerion.math-transaction-benchmark/v1"
SCHEMA_INGEST = "tekmerion.math-transaction-report-ingest/v1"
SCHEMA_OBSTRUCTION = "tekmerion.math-transaction-obstruction/v1"
SCHEMA_HOST_GATE = "tekmerion.math-transaction-host-gate/v1"

# Hard bounds: an obstruction record is compact evidence, not proof state.
MAX_OBSTRUCTION_BYTES = 1024
MAX_OBSTRUCTION_CLASS_CHARS = 64
MAX_OBSTRUCTION_DETAIL_CHARS = 160
MAX_OBSTRUCTION_STATEMENT_CHARS = 192
MAX_OBSTRUCTION_STATS = 12
MAX_OBSTRUCTION_STAT_KEY_CHARS = 40
DEFAULT_LEDGER_RECORDS = 1024

DEFAULT_CACHE_ENTRIES = 128
DEFAULT_CACHE_BYTES = 1 << 20

# Mirrors tools/cap.sh: legacy per-process RLIMIT_AS preflight requires
# MemAvailable >= 3 * cap; the validated reserve policy (decision 0027)
# requires MemAvailable >= cap + reserve (default 8 GiB).
RLIMIT_SAFETY_FACTOR = 3
DEFAULT_RESERVE_BYTES = 8 << 30
DEFAULT_KERNEL_FINGERPRINT = "prototype-kernel/v1"
DEFAULT_SCHEDULER_BUDGET_BYTES = 64 << 20

HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
STAT_KEY_RE = re.compile(r"^[a-z0-9_]{1,40}$")

DEFAULT_REPORT = (
    ROOT / "research" / "receipts" / "t11_126_6-measurements"
    / "failed_construction_benchmark.json"
)


class TransactionError(Exception):
    """Base class for fail-closed transaction errors."""


class TransactionInvariantError(TransactionError):
    """An invariant was violated (bad state, duplicate release, bad value)."""


class ScopeClosedError(TransactionError):
    """A closed arena/scope was used after its lifetime ended."""


class AdmissionRefused(TransactionError):
    """Aggregate memory budget refused admission of a transaction."""


class PolicyRefusal(TransactionError):
    """A host/memory policy gate failed closed."""


class CommitRejected(TransactionError):
    """A result failed the verified-commit gate."""


class RestoreRefused(TransactionError):
    """A snapshot failed integrity or trust-fence verification."""


class ObstructionBoundError(TransactionError):
    """An obstruction record exceeded its hard compactness bound."""


def canonical_json_text(obj: Any) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def canonical_json_bytes(obj: Any) -> bytes:
    return canonical_json_text(obj).encode("utf-8")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_text(text: str) -> str:
    return sha256_bytes(text.encode("utf-8"))


def bounded_text(value: Any, limit: int) -> str:
    """Return a deterministic string of at most ``limit`` characters.

    Long inputs are truncated and bound to their SHA-256 prefix; the full
    input is never retained in the record.
    """
    if limit <= 0:
        raise TransactionInvariantError("bounded_text limit must be positive")
    if value is None:
        text = ""
    elif isinstance(value, str):
        text = value
    else:
        text = str(value)
    text = text.replace("\x00", " ")
    if len(text) <= limit:
        return text
    digest = sha256_text(text)[:16]
    keep = max(0, limit - len(digest) - 1)
    return text[:keep] + ":" + digest


def bounded_digest(value: Any) -> str | None:
    if value is None:
        return None
    if isinstance(value, bytes):
        data = value
    elif isinstance(value, str):
        data = value.encode("utf-8", "replace")
    else:
        data = canonical_json_bytes(value)
    return sha256_bytes(data)


# ---------------------------------------------------------------------------
# Immutable persistent mathematical DAG with weak interning
# ---------------------------------------------------------------------------


class MathNode:
    """An immutable mathematical DAG node.

    ``children`` are strong references (the DAG owns its dependencies);
    identity is structural through the ``WeakInterner`` table.
    """

    __slots__ = ("id", "op", "label", "children", "own_bytes", "__weakref__")

    def __init__(
        self,
        node_id: str,
        op: str,
        label: str,
        children: tuple["MathNode", ...],
        own_bytes: int,
    ) -> None:
        self.id = node_id
        self.op = op
        self.label = label
        self.children = children
        self.own_bytes = own_bytes

    def __repr__(self) -> str:  # compact; never prints the DAG contents
        return f"MathNode(id={self.id[:12]},op={self.op!r},children={len(self.children)})"


class WeakInterner:
    """Structural hash-consing with weak values (no unbounded retention).

    Values are held weakly, so a node lives exactly while some root (a
    committed state, an active transaction arena, a snapshot or a bounded
    cache) references it.  No forced garbage collection is used.
    """

    __slots__ = (
        "hits", "misses", "total_created", "total_reused", "peak_live",
        "_table",
    )

    def __init__(self) -> None:
        self._table: weakref.WeakValueDictionary[str, MathNode] = (
            weakref.WeakValueDictionary()
        )
        self.hits = 0
        self.misses = 0
        self.total_created = 0
        self.total_reused = 0
        self.peak_live = 0

    def intern(
        self, op: str, label: str, children: Sequence[MathNode] = ()
    ) -> tuple[MathNode, bool]:
        if not isinstance(op, str) or not op:
            raise TransactionInvariantError("node op must be a non-empty string")
        if not isinstance(label, str):
            raise TransactionInvariantError("node label must be a string")
        children_tuple = tuple(children)
        for child in children_tuple:
            if not isinstance(child, MathNode):
                raise TransactionInvariantError("node children must be MathNode")
        key = canonical_json_text(
            [op, label, [child.id for child in children_tuple]]
        )
        existing = self._table.get(key)
        if existing is not None:
            self.hits += 1
            self.total_reused += 1
            return existing, False
        self.misses += 1
        node_id = sha256_text(key)
        own_bytes = 64 + len(op) + len(label) + 8 * len(children_tuple)
        node = MathNode(node_id, op, label, children_tuple, own_bytes)
        self._table[key] = node
        self.total_created += 1
        live = len(self._table)
        if live > self.peak_live:
            self.peak_live = live
        return node, True

    def live_count(self) -> int:
        return len(self._table)

    def live_bytes(self) -> int:
        return sum(node.own_bytes for node in list(self._table.values()))


# ---------------------------------------------------------------------------
# Immutable persistent map (deterministic treap, path copying)
# ---------------------------------------------------------------------------


class _PMNode:
    __slots__ = ("key", "value", "prio", "left", "right", "size")

    def __init__(
        self,
        key: str,
        value: MathNode,
        prio: bytes,
        left: "_PMNode | None",
        right: "_PMNode | None",
    ) -> None:
        self.key = key
        self.value = value
        self.prio = prio
        self.left = left
        self.right = right
        self.size = 1 + (left.size if left else 0) + (right.size if right else 0)


def _pm_prio(key: str) -> bytes:
    return hashlib.sha256(key.encode("utf-8")).digest()[:8]


def _pm_higher(a: bytes, akey: str, b: bytes, bkey: str) -> bool:
    return a > b or (a == b and akey > bkey)


def _pm_rotate_right(node: _PMNode) -> _PMNode:
    left = node.left
    assert left is not None
    new_right = _PMNode(
        node.key, node.value, node.prio, left.right, node.right
    )
    return _PMNode(
        left.key, left.value, left.prio, left.left, new_right
    )


def _pm_rotate_left(node: _PMNode) -> _PMNode:
    right = node.right
    assert right is not None
    new_left = _PMNode(
        node.key, node.value, node.prio, node.left, right.left
    )
    return _PMNode(
        right.key, right.value, right.prio, new_left, right.right
    )


def pmap_insert(root: _PMNode | None, key: str, value: MathNode) -> _PMNode:
    if not isinstance(key, str) or not key:
        raise TransactionInvariantError("persistent map key must be non-empty")
    if not isinstance(value, MathNode):
        raise TransactionInvariantError("persistent map value must be MathNode")
    if root is None:
        return _PMNode(key, value, _pm_prio(key), None, None)
    if key == root.key:
        return _PMNode(key, value, root.prio, root.left, root.right)
    if key < root.key:
        left = pmap_insert(root.left, key, value)
        node = _PMNode(root.key, root.value, root.prio, left, root.right)
        if _pm_higher(left.prio, left.key, node.prio, node.key):
            return _pm_rotate_right(node)
        return node
    right = pmap_insert(root.right, key, value)
    node = _PMNode(root.key, root.value, root.prio, root.left, right)
    if _pm_higher(right.prio, right.key, node.prio, node.key):
        return _pm_rotate_left(node)
    return node


def pmap_get(root: _PMNode | None, key: str) -> MathNode | None:
    node = root
    while node is not None:
        if key == node.key:
            return node.value
        node = node.left if key < node.key else node.right
    return None


def pmap_count(root: _PMNode | None) -> int:
    return root.size if root is not None else 0


def pmap_items(root: _PMNode | None) -> list[tuple[str, MathNode]]:
    out: list[tuple[str, MathNode]] = []
    stack: list[_PMNode] = []
    node = root
    while stack or node is not None:
        while node is not None:
            stack.append(node)
            node = node.left
        node = stack.pop()
        out.append((node.key, node.value))
        node = node.right
    return out


def reachable_nodes(root: _PMNode | None) -> dict[str, MathNode]:
    """Dependency-directed reachability from a persistent root.

    Only nodes reachable from the live root survive reclamation; a node shared
    with another live root (committed state, snapshot, active transaction) is
    kept, and a node solely owned by a rolled-back scope is not reachable.
    """
    seen: dict[str, MathNode] = {}
    stack = [node for _, node in pmap_items(root)]
    while stack:
        node = stack.pop()
        if node.id in seen:
            continue
        seen[node.id] = node
        stack.extend(node.children)
    return seen


def state_digest(root: _PMNode | None) -> str:
    payload = "".join(
        f"{key}={node.id}\n" for key, node in sorted(pmap_items(root))
    )
    return sha256_text(payload)


# ---------------------------------------------------------------------------
# Explicit scope arena and lifetime
# ---------------------------------------------------------------------------


class ScopeArena:
    """Transaction-scoped arena holding strong refs to nodes created in scope.

    Closing the arena drops every scope-owned reference at source.  Shared
    nodes remain alive only because a committed root, parent transaction or
    snapshot still references them.  There is no forced GC call.
    """

    __slots__ = (
        "scope_id", "parent_id", "kind", "created_nodes", "created_bytes",
        "closed", "_held",
    )

    def __init__(
        self, scope_id: str, parent_id: str | None, kind: str
    ) -> None:
        self.scope_id = scope_id
        self.parent_id = parent_id
        self.kind = kind
        self.created_nodes = 0
        self.created_bytes = 0
        self.closed = False
        self._held: list[MathNode] = []

    def track(self, node: MathNode) -> None:
        if self.closed:
            raise ScopeClosedError(f"scope {self.scope_id} is closed")
        if not isinstance(node, MathNode):
            raise TransactionInvariantError("arena accepts MathNode only")
        self._held.append(node)
        self.created_nodes += 1
        self.created_bytes += node.own_bytes

    def close(self) -> None:
        if self.closed:
            return
        self.closed = True
        self._held.clear()

    def held_count(self) -> int:
        return len(self._held)


# ---------------------------------------------------------------------------
# Bounded caches
# ---------------------------------------------------------------------------


class BoundedCache:
    """LRU cache bounded by both entry count and total accounted bytes."""

    __slots__ = (
        "max_entries", "max_bytes", "hits", "misses", "evictions",
        "too_large", "refused", "_entries", "_used_bytes",
    )

    def __init__(self, max_entries: int, max_bytes: int) -> None:
        if not isinstance(max_entries, int) or max_entries <= 0:
            raise TransactionInvariantError("max_entries must be positive")
        if not isinstance(max_bytes, int) or max_bytes <= 0:
            raise TransactionInvariantError("max_bytes must be positive")
        self.max_entries = max_entries
        self.max_bytes = max_bytes
        self.hits = 0
        self.misses = 0
        self.evictions = 0
        self.too_large = 0
        self.refused = 0
        self._entries: OrderedDict[str, tuple[Any, int]] = OrderedDict()
        self._used_bytes = 0

    def put(self, key: str, value: Any, size: int | None = None) -> bool:
        if not isinstance(key, str) or not key:
            raise TransactionInvariantError("cache key must be non-empty")
        if size is None:
            if isinstance(value, MathNode):
                size = value.own_bytes
            else:
                raise TransactionInvariantError("cache size must be supplied")
        if not isinstance(size, int) or size < 0:
            raise TransactionInvariantError("cache size must be non-negative int")
        if size > self.max_bytes:
            self.too_large += 1
            return False
        if key in self._entries:
            _, old_size = self._entries.pop(key)
            self._used_bytes -= old_size
        self._entries[key] = (value, size)
        self._used_bytes += size
        while self._entries and (
            len(self._entries) > self.max_entries
            or self._used_bytes > self.max_bytes
        ):
            _, (_, old_size) = self._entries.popitem(last=False)
            self._used_bytes -= old_size
            self.evictions += 1
        return True

    def get(self, key: str) -> Any | None:
        entry = self._entries.get(key)
        if entry is None:
            self.misses += 1
            return None
        self._entries.move_to_end(key)
        self.hits += 1
        return entry[0]

    def clear(self) -> None:
        self._entries.clear()
        self._used_bytes = 0

    def __len__(self) -> int:
        return len(self._entries)

    def bytes(self) -> int:
        return self._used_bytes


# ---------------------------------------------------------------------------
# Compact obstruction / defeater records
# ---------------------------------------------------------------------------


class ObstructionRecord:
    """Bounded, content-addressed failure evidence.

    Admissible semantics: empirical strategy failure, never a refutation,
    ``may_exclude=false``; it contributes scheduling weight to DSFB and the
    defeater ledger only.  No failed proof state is retained.
    """

    __slots__ = (
        "obstruction_id", "transaction_id", "scope_id", "obstruction_class",
        "statement", "residual_digest", "context_digest", "statistics",
        "scheduling_weight", "body", "text", "byte_size",
    )

    def __init__(
        self,
        body: dict[str, Any],
        text: str,
        byte_size: int,
    ) -> None:
        self.body = body
        self.text = text
        self.byte_size = byte_size
        self.obstruction_id = str(body["obstruction_id"])
        self.transaction_id = str(body["transaction_id"])
        self.scope_id = str(body["scope_id"])
        self.obstruction_class = str(body["obstruction_class"])
        self.statement = str(body["statement"])
        self.residual_digest = body.get("residual_digest")
        self.context_digest = body.get("context_digest")
        self.statistics = dict(body.get("statistics") or {})
        self.scheduling_weight = int(body.get("scheduling_weight", 1))
        if byte_size > MAX_OBSTRUCTION_BYTES:
            raise ObstructionBoundError(
                f"obstruction {byte_size} B > {MAX_OBSTRUCTION_BYTES} B"
            )

    @classmethod
    def create(
        cls,
        *,
        transaction_id: str,
        scope_id: str,
        obstruction_class: str,
        detail: str = "",
        residual: Any = None,
        context: Any = None,
        statistics: dict[str, int] | None = None,
    ) -> "ObstructionRecord":
        cls_text = bounded_text(
            obstruction_class or "UnspecifiedObstruction",
            MAX_OBSTRUCTION_CLASS_CHARS,
        ) or "UnspecifiedObstruction"
        detail_text = bounded_text(detail, MAX_OBSTRUCTION_DETAIL_CHARS)
        residual_digest = bounded_digest(residual)
        context_digest = bounded_digest(context)
        stats: dict[str, int] = {}
        for key, value in (statistics or {}).items():
            if not isinstance(key, str) or not STAT_KEY_RE.match(key):
                raise TransactionInvariantError(
                    f"invalid obstruction statistic key: {key!r}"
                )
            if isinstance(value, bool):
                value = int(value)
            if not isinstance(value, int) or value < 0:
                raise TransactionInvariantError(
                    f"obstruction statistic {key} must be a non-negative int"
                )
            stats[key] = value
        if len(stats) > MAX_OBSTRUCTION_STATS:
            raise ObstructionBoundError(
                f"too many obstruction statistics ({len(stats)} > {MAX_OBSTRUCTION_STATS})"
            )
        statement = bounded_text(
            f"{cls_text}: {detail_text}" if detail_text else cls_text,
            MAX_OBSTRUCTION_STATEMENT_CHARS,
        )
        semantic: dict[str, Any] = {
            "schema": SCHEMA_OBSTRUCTION,
            "obstruction_class": cls_text,
            "statement": statement,
            "residual_digest": residual_digest,
            "context_digest": context_digest,
            "authority": "empirical_strategy_failure",
            "may_exclude": False,
            "exclusion_authority": "scheduling_weight_only",
            "kind": "mathematical_residual",
            "epistemic_category": "typed-residual",
            "logical_invalidity": False,
            "scheduling_weight": 1,
        }
        obstruction_id = sha256_bytes(canonical_json_bytes(semantic))
        body = dict(semantic)
        body["obstruction_id"] = obstruction_id
        body["transaction_id"] = bounded_text(transaction_id, 64)
        body["scope_id"] = bounded_text(scope_id, 64)
        body["statistics"] = stats
        raw = canonical_json_bytes(body)
        if len(raw) > MAX_OBSTRUCTION_BYTES:
            raise ObstructionBoundError(
                f"obstruction record {len(raw)} B exceeds bound "
                f"{MAX_OBSTRUCTION_BYTES} B"
            )
        return cls(body, raw.decode("utf-8"), len(raw))

    def verify(self) -> tuple[bool, str]:
        raw = canonical_json_bytes(self.body)
        if len(raw) > MAX_OBSTRUCTION_BYTES:
            return False, "oversize"
        semantic = {
            key: value
            for key, value in self.body.items()
            if key
            not in ("obstruction_id", "transaction_id", "scope_id", "statistics")
        }
        if sha256_bytes(canonical_json_bytes(semantic)) != self.obstruction_id:
            return False, "digest-mismatch"
        if self.body.get("may_exclude") is not False:
            return False, "may-exclude"
        if self.body.get("authority") != "empirical_strategy_failure":
            return False, "authority"
        if self.body.get("logical_invalidity") is not False:
            return False, "logical-invalidity"
        return True, "ok"

    def dsfb_view(self) -> dict[str, Any]:
        return {
            "obstruction_id": self.obstruction_id,
            "obstruction_class": self.obstruction_class,
            "kind": self.body.get("kind"),
            "residual_digest": self.residual_digest,
            "context_digest": self.context_digest,
            "scheduling_weight": self.scheduling_weight,
            "may_exclude": False,
        }

    def to_dict(self) -> dict[str, Any]:
        return dict(self.body)


class ObstructionLedger:
    """Bounded defeater/obstruction ledger with content-addressed dedup."""

    __slots__ = (
        "max_records", "total_added", "evicted", "peak_records",
        "peak_bytes", "max_record_bytes", "bytes", "_records",
        "_occurrences",
    )

    def __init__(self, max_records: int = DEFAULT_LEDGER_RECORDS) -> None:
        if not isinstance(max_records, int) or max_records <= 0:
            raise TransactionInvariantError("max_records must be positive")
        self.max_records = max_records
        self.total_added = 0
        self.evicted = 0
        self.peak_records = 0
        self.peak_bytes = 0
        self.max_record_bytes = 0
        self.bytes = 0
        self._records: OrderedDict[str, ObstructionRecord] = OrderedDict()
        self._occurrences: dict[str, int] = {}

    def add(self, record: ObstructionRecord) -> str:
        if not isinstance(record, ObstructionRecord):
            raise TransactionInvariantError("ledger accepts ObstructionRecord")
        self.total_added += 1
        oid = record.obstruction_id
        if oid in self._records:
            self._occurrences[oid] += 1
            self._records.move_to_end(oid)
            return oid
        if len(self._records) >= self.max_records:
            old_id, old_record = self._records.popitem(last=False)
            self.bytes -= old_record.byte_size
            self._occurrences.pop(old_id, None)
            self.evicted += 1
        self._records[oid] = record
        self._occurrences[oid] = 1
        self.bytes += record.byte_size
        if record.byte_size > self.max_record_bytes:
            self.max_record_bytes = record.byte_size
        if len(self._records) > self.peak_records:
            self.peak_records = len(self._records)
        if self.bytes > self.peak_bytes:
            self.peak_bytes = self.bytes
        return oid

    def occurrences(self, obstruction_id: str) -> int:
        return self._occurrences.get(obstruction_id, 0)

    def records(self) -> list[ObstructionRecord]:
        return list(self._records.values())

    def dsfb_entries(self, limit: int | None = None) -> list[dict[str, Any]]:
        rows = [record.dsfb_view() for record in self._records.values()]
        if limit is not None:
            return rows[: max(0, limit)]
        return rows

    def __len__(self) -> int:
        return len(self._records)


# ---------------------------------------------------------------------------
# Host memory policy and resource-aware scheduling / admission
# ---------------------------------------------------------------------------


class HostMemoryGate:
    """Mirror of the existing cap.sh preflight policy, fail-closed."""

    @staticmethod
    def read_meminfo(path: str = "/proc/meminfo") -> dict[str, int]:
        values: dict[str, int] = {}
        with open(path, "r", encoding="ascii") as handle:
            for line in handle:
                parts = line.split()
                if len(parts) >= 3 and parts[0].endswith(":") and parts[2] == "kB":
                    try:
                        values[parts[0].rstrip(":")] = int(parts[1]) * 1024
                    except ValueError:
                        continue
                elif len(parts) == 2 and parts[0].endswith(":"):
                    try:
                        values[parts[0].rstrip(":")] = int(parts[1])
                    except ValueError:
                        continue
        return values

    @staticmethod
    def available_bytes(path: str = "/proc/meminfo") -> int | None:
        try:
            values = HostMemoryGate.read_meminfo(path)
        except OSError:
            return None
        value = values.get("MemAvailable")
        return value if isinstance(value, int) and value >= 0 else None

    @staticmethod
    def evaluate(
        cap_bytes: int,
        available_bytes: int | None,
        *,
        policy: str = "legacy_3x",
        reserve_bytes: int = DEFAULT_RESERVE_BYTES,
    ) -> dict[str, Any]:
        if not isinstance(cap_bytes, int) or cap_bytes <= 0:
            raise PolicyRefusal("cap_bytes must be a positive integer")
        if policy not in ("legacy_3x", "reserve"):
            raise PolicyRefusal(f"unknown memory policy: {policy!r}")
        if policy == "reserve":
            if not isinstance(reserve_bytes, int) or reserve_bytes < 0:
                raise PolicyRefusal("reserve_bytes must be a non-negative integer")
            required = cap_bytes + reserve_bytes
        else:
            required = RLIMIT_SAFETY_FACTOR * cap_bytes
        if available_bytes is None or not isinstance(available_bytes, int):
            verdict = "refuse"
            reason = "unknown-available-memory"
        elif available_bytes < 0:
            verdict = "refuse"
            reason = "negative-available-memory"
        elif available_bytes < required:
            verdict = "refuse"
            reason = "insufficient-available-memory"
        else:
            verdict = "allow"
            reason = "sufficient-available-memory"
        return {
            "schema": SCHEMA_HOST_GATE,
            "policy": policy,
            "cap_bytes": cap_bytes,
            "available_bytes": available_bytes,
            "reserve_bytes": reserve_bytes if policy == "reserve" else None,
            "required_bytes": required,
            "verdict": verdict,
            "reason": reason,
            "fail_closed": True,
        }

    @staticmethod
    def require(
        cap_bytes: int,
        available_bytes: int | None,
        *,
        policy: str = "legacy_3x",
        reserve_bytes: int = DEFAULT_RESERVE_BYTES,
    ) -> dict[str, Any]:
        result = HostMemoryGate.evaluate(
            cap_bytes,
            available_bytes,
            policy=policy,
            reserve_bytes=reserve_bytes,
        )
        if result["verdict"] != "allow":
            raise PolicyRefusal(f"{result['reason']}: {result}")
        return result


class ResourceScheduler:
    """Aggregate-budget admission control for concurrent transaction scopes."""

    __slots__ = (
        "budget_bytes", "used_bytes", "peak_bytes", "reservations",
        "refusals", "_reserved",
    )

    def __init__(self, budget_bytes: int) -> None:
        if not isinstance(budget_bytes, int) or budget_bytes <= 0:
            raise TransactionInvariantError("budget_bytes must be positive")
        self.budget_bytes = budget_bytes
        self.used_bytes = 0
        self.peak_bytes = 0
        self.reservations = 0
        self.refusals = 0
        self._reserved: OrderedDict[str, int] = OrderedDict()

    def reserve(self, owner: str, amount_bytes: int) -> int:
        if not isinstance(owner, str) or not owner:
            raise TransactionInvariantError("reservation owner must be non-empty")
        if not isinstance(amount_bytes, int) or amount_bytes < 0:
            raise TransactionInvariantError(
                "reservation amount must be a non-negative integer"
            )
        if owner in self._reserved:
            raise TransactionInvariantError(
                f"duplicate reservation for {owner}"
            )
        if self.used_bytes + amount_bytes > self.budget_bytes:
            self.refusals += 1
            raise AdmissionRefused(
                f"admission refused: used={self.used_bytes} "
                f"requested={amount_bytes} budget={self.budget_bytes}"
            )
        self._reserved[owner] = amount_bytes
        self.used_bytes += amount_bytes
        self.reservations += 1
        if self.used_bytes > self.peak_bytes:
            self.peak_bytes = self.used_bytes
        return amount_bytes

    def release(self, owner: str) -> int:
        amount = self._reserved.pop(owner, None)
        if amount is None:
            raise TransactionInvariantError(f"no reservation for {owner}")
        self.used_bytes -= amount
        return amount

    def available_bytes(self) -> int:
        return self.budget_bytes - self.used_bytes


# ---------------------------------------------------------------------------
# Verified commit and snapshot/restore
# ---------------------------------------------------------------------------


class VerificationWitness:
    """Independent proof that a result is established, not merely speculative."""

    __slots__ = ("checker", "proof_digest", "kernel_fingerprint", "verified")

    def __init__(
        self,
        checker: str,
        proof_digest: str,
        kernel_fingerprint: str,
        verified: bool = True,
    ) -> None:
        if not isinstance(checker, str) or not checker.strip():
            raise TransactionInvariantError("witness checker must be non-empty")
        if len(checker) > 128:
            raise TransactionInvariantError("witness checker name too long")
        if not isinstance(proof_digest, str) or not HEX64_RE.match(proof_digest):
            raise TransactionInvariantError("witness proof_digest must be 64-hex")
        if not isinstance(kernel_fingerprint, str) or not kernel_fingerprint:
            raise TransactionInvariantError("witness kernel_fingerprint required")
        if verified is not True:
            raise TransactionInvariantError("witness verified must be True")
        self.checker = checker
        self.proof_digest = proof_digest
        self.kernel_fingerprint = kernel_fingerprint
        self.verified = True


class CommitRecord:
    __slots__ = (
        "transaction_id", "name", "node_id", "checker", "proof_digest",
        "kernel_fingerprint", "parent_committed_digest", "committed_digest",
    )

    def __init__(
        self,
        transaction_id: str,
        name: str,
        node_id: str,
        checker: str,
        proof_digest: str,
        kernel_fingerprint: str,
        parent_committed_digest: str,
        committed_digest: str,
    ) -> None:
        self.transaction_id = transaction_id
        self.name = name
        self.node_id = node_id
        self.checker = checker
        self.proof_digest = proof_digest
        self.kernel_fingerprint = kernel_fingerprint
        self.parent_committed_digest = parent_committed_digest
        self.committed_digest = committed_digest

    def to_dict(self) -> dict[str, Any]:
        return {
            "transaction_id": self.transaction_id,
            "name": self.name,
            "node_id": self.node_id,
            "checker": self.checker,
            "proof_digest": self.proof_digest,
            "kernel_fingerprint": self.kernel_fingerprint,
            "parent_committed_digest": self.parent_committed_digest,
            "committed_digest": self.committed_digest,
        }


class StateSnapshot:
    """Immutable committed/speculative state root with a trust fence."""

    __slots__ = ("root", "digest", "fingerprint", "generation", "label")

    def __init__(
        self,
        root: _PMNode | None,
        fingerprint: str,
        generation: int,
        label: str = "",
    ) -> None:
        self.root = root
        self.digest = state_digest(root)
        self.fingerprint = fingerprint
        self.generation = generation
        self.label = label

    def verify(self, fingerprint: str | None = None) -> tuple[bool, str]:
        if not isinstance(self.fingerprint, str) or not self.fingerprint:
            return False, "missing-fingerprint"
        if fingerprint is not None and self.fingerprint != fingerprint:
            return False, "fingerprint-mismatch"
        if not isinstance(self.digest, str) or not HEX64_RE.match(self.digest):
            return False, "missing-digest"
        recomputed = state_digest(self.root)
        if recomputed != self.digest:
            return False, "digest-mismatch"
        return True, "ok"

    def reachable(self) -> dict[str, MathNode]:
        return reachable_nodes(self.root)


class Transaction:
    """A speculative mathematical transaction scope."""

    __slots__ = (
        "tx_id", "parent_id", "scope", "_engine", "_read_root",
        "_spec_root", "state", "__weakref__",
    )

    def __init__(
        self,
        tx_id: str,
        parent_id: str | None,
        engine: "TransactionEngine",
        base_root: _PMNode | None,
    ) -> None:
        self.tx_id = tx_id
        self.parent_id = parent_id
        self.scope = ScopeArena(tx_id, parent_id, "transaction")
        self._engine = engine
        self._read_root = base_root
        self._spec_root = base_root
        self.state = "active"

    def _require_active(self) -> None:
        if self.state != "active":
            raise TransactionInvariantError(
                f"transaction {self.tx_id} is {self.state}"
            )

    def get(self, name: str) -> MathNode | None:
        self._require_active()
        return pmap_get(self._spec_root, name)

    def read(self, name: str) -> MathNode:
        node = self.get(name)
        if node is None:
            raise KeyError(name)
        return node

    def node(
        self,
        op: str,
        label: str = "",
        children: Sequence[MathNode] = (),
    ) -> MathNode:
        self._require_active()
        node, created = self._engine.interner.intern(op, label, children)
        if created:
            self.scope.track(node)
        return node

    def write(self, name: str, node: MathNode) -> "Transaction":
        self._require_active()
        self._spec_root = pmap_insert(self._spec_root, name, node)
        return self

    def write_expr(
        self,
        name: str,
        op: str,
        label: str = "",
        children: Sequence[MathNode] = (),
    ) -> MathNode:
        node = self.node(op, label, children)
        self.write(name, node)
        return node

    def snapshot(self) -> StateSnapshot:
        self._require_active()
        return StateSnapshot(
            self._spec_root,
            self._engine.fingerprint,
            self._engine.committed.generation,
            f"tx:{self.tx_id}",
        )

    def commit_verified(
        self,
        name: str,
        verifier: Callable[[MathNode], VerificationWitness],
    ) -> CommitRecord:
        self._require_active()
        if self.parent_id is not None:
            raise TransactionInvariantError(
                "nested transaction cannot commit directly to engine state"
            )
        node = pmap_get(self._spec_root, name)
        if node is None:
            raise CommitRejected(f"missing-value: {name}")
        witness = self._engine._verify(verifier, node)
        return self._engine._apply_commit(self, name, node, witness)

    def _release_reservation(self) -> None:
        if self._engine is not None:
            self._engine.scheduler.release(self.tx_id)

    def rollback(
        self,
        obstruction_class: str,
        *,
        detail: str = "",
        residual: Any = None,
        context: Any = None,
        extra_statistics: dict[str, int] | None = None,
    ) -> ObstructionRecord:
        self._require_active()
        stats: dict[str, int] = {
            "discarded_nodes": self.scope.created_nodes,
            "discarded_bytes": self.scope.created_bytes,
            "speculative_entries": pmap_count(self._spec_root),
        }
        if extra_statistics:
            stats.update(extra_statistics)
        record = ObstructionRecord.create(
            transaction_id=self.tx_id,
            scope_id=self.scope.scope_id,
            obstruction_class=obstruction_class,
            detail=detail,
            residual=residual,
            context=context,
            statistics=stats,
        )
        # Remove retaining references at source, then close the explicit
        # lifetime.  Shared nodes survive only through committed/snapshot
        # roots; unreachable speculative nodes are reclaimed without a forced
        # GC because the DAG is acyclic and the interner is weak.
        self._spec_root = None
        self._read_root = None
        self.scope.close()
        self.state = "rolled_back"
        self._engine._record_obstruction(record)
        self._release_reservation()
        return record

    def finish(self) -> None:
        """End a successful transaction, discarding uncommitted speculation."""
        self._require_active()
        self._spec_root = None
        self._read_root = None
        self.scope.close()
        self.state = "committed"
        self._release_reservation()


class TransactionEngine:
    """Committed state, interner, scheduler, caches, ledger and commit gate."""

    def __init__(
        self,
        *,
        fingerprint: str = DEFAULT_KERNEL_FINGERPRINT,
        interner: WeakInterner | None = None,
        scheduler: ResourceScheduler | None = None,
        ledger_records: int = DEFAULT_LEDGER_RECORDS,
        cache_entries: int = DEFAULT_CACHE_ENTRIES,
        cache_bytes: int = DEFAULT_CACHE_BYTES,
    ) -> None:
        if not isinstance(fingerprint, str) or not fingerprint:
            raise TransactionInvariantError("fingerprint must be non-empty")
        self.fingerprint = fingerprint
        self.interner = interner if interner is not None else WeakInterner()
        self.scheduler = (
            scheduler
            if scheduler is not None
            else ResourceScheduler(DEFAULT_SCHEDULER_BUDGET_BYTES)
        )
        self.obstructions = ObstructionLedger(ledger_records)
        self.cache = BoundedCache(cache_entries, cache_bytes)
        self.committed = StateSnapshot(None, fingerprint, 0, "genesis")
        self.commits: list[CommitRecord] = []
        self.restore_count = 0
        self._active: weakref.WeakValueDictionary[str, Transaction] = (
            weakref.WeakValueDictionary()
        )
        self._next_id = 0

    def begin(
        self,
        *,
        parent: Transaction | None = None,
        estimate_bytes: int = 0,
        label: str = "",
    ) -> Transaction:
        if parent is not None:
            if not isinstance(parent, Transaction):
                raise TransactionInvariantError("parent must be a Transaction")
            if parent._engine is not self:
                raise TransactionInvariantError("parent belongs to another engine")
            parent._require_active()
            parent_id = parent.tx_id
            base_root = parent._spec_root
        else:
            parent_id = None
            base_root = self.committed.root
        self._next_id += 1
        tx_id = f"tx-{self._next_id:06d}"
        self.scheduler.reserve(tx_id, estimate_bytes)
        tx = Transaction(tx_id, parent_id, self, base_root)
        self._active[tx_id] = tx
        return tx

    def snapshot(self) -> StateSnapshot:
        return StateSnapshot(
            self.committed.root,
            self.fingerprint,
            self.committed.generation,
            "committed",
        )

    def restore(self, snapshot: StateSnapshot) -> StateSnapshot:
        if not isinstance(snapshot, StateSnapshot):
            raise RestoreRefused("not-a-state-snapshot")
        ok, reason = snapshot.verify(self.fingerprint)
        if not ok:
            raise RestoreRefused(reason)
        generation = max(self.committed.generation, snapshot.generation) + 1
        self.committed = StateSnapshot(
            snapshot.root, self.fingerprint, generation, "restored"
        )
        self.restore_count += 1
        return self.committed

    def _record_obstruction(self, record: ObstructionRecord) -> None:
        self.obstructions.add(record)

    def _verify(
        self,
        verifier: Callable[[MathNode], VerificationWitness],
        node: MathNode,
    ) -> VerificationWitness:
        if not callable(verifier):
            raise CommitRejected("verifier-not-callable")
        try:
            witness = verifier(node)
        except Exception as exc:  # fail closed on any verifier failure
            raise CommitRejected(
                f"verifier-exception:{type(exc).__name__}:"
                f"{bounded_text(str(exc), 80)}"
            ) from None
        if not isinstance(witness, VerificationWitness):
            raise CommitRejected("missing-verification-witness")
        if witness.verified is not True:
            raise CommitRejected("unverified-result")
        if witness.kernel_fingerprint != self.fingerprint:
            raise CommitRejected("kernel-fingerprint-mismatch")
        return witness

    def _apply_commit(
        self,
        tx: Transaction,
        name: str,
        node: MathNode,
        witness: VerificationWitness,
    ) -> CommitRecord:
        old = self.committed
        new_root = pmap_insert(old.root, name, node)
        new_snapshot = StateSnapshot(
            new_root,
            self.fingerprint,
            old.generation + 1,
            f"commit:{tx.tx_id}:{name}",
        )
        record = CommitRecord(
            tx.tx_id,
            name,
            node.id,
            witness.checker,
            witness.proof_digest,
            witness.kernel_fingerprint,
            old.digest,
            new_snapshot.digest,
        )
        self.committed = new_snapshot
        self.commits.append(record)
        return record

    def active_count(self) -> int:
        return len(self._active)

    def live_stats(self) -> dict[str, int]:
        return {
            "interner_live_nodes": self.interner.live_count(),
            "interner_live_bytes": self.interner.live_bytes(),
            "committed_entries": pmap_count(self.committed.root),
            "committed_reachable_nodes": len(self.committed.reachable()),
        }


# ---------------------------------------------------------------------------
# Prototype measurements
# ---------------------------------------------------------------------------


def _regression(xs: list[float], ys: list[float]) -> dict[str, float]:
    n = len(xs)
    if n == 0:
        return {"n": 0, "slope": 0.0, "intercept": 0.0}
    if n == 1:
        return {"n": 1, "slope": 0.0, "intercept": float(ys[0])}
    mx = sum(xs) / n
    my = sum(ys) / n
    denom = sum((x - mx) ** 2 for x in xs)
    if denom == 0:
        return {"n": n, "slope": 0.0, "intercept": float(my)}
    slope = sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / denom
    intercept = my - slope * mx
    return {"n": n, "slope": slope, "intercept": intercept}


def _base_tree(engine: TransactionEngine, depth: int = 48) -> MathNode:
    tx = engine.begin(estimate_bytes=0)
    node = tx.node("base_leaf", "shared-base", ())
    for index in range(depth):
        node = tx.node("unary", f"base:{index}", (node,))
    tx.write("base", node)
    tx.commit_verified(
        "base",
        lambda n: VerificationWitness(
            "prototype-base-check",
            sha256_text("base:" + n.id),
            engine.fingerprint,
        ),
    )
    tx.finish()
    return node


def _spec_chain(
    tx: Transaction, base: MathNode, tag: str, depth: int
) -> MathNode:
    node = tx.node("attempt_leaf", tag, (base,))
    for index in range(depth):
        node = tx.node("unary", f"{tag}:{index}", (node,))
    return node


def _failure_case(
    engine: TransactionEngine,
    base: MathNode,
    n: int,
    depth: int,
    ledger_cap: int,
) -> dict[str, Any]:
    baseline_nodes = engine.interner.live_count()
    baseline_bytes = engine.interner.live_bytes()
    max_record_bytes = 0
    max_ledger_bytes = 0
    max_ledger_records = 0
    discarded_nodes_total = 0
    peak_live = baseline_nodes
    t0 = time.perf_counter()
    for index in range(n):
        tx = engine.begin(estimate_bytes=0)
        node = _spec_chain(tx, base, f"fail-{n}-{index}", depth)
        tx.write("attempt", node)
        peak_live = max(peak_live, engine.interner.live_count())
        record = tx.rollback(
            "FWD_CERT_NOMATCH",
            detail="bounded explicit linear certificate construction failed",
            residual="uniform:FWD_CERT_NOMATCH",
        )
        del node, tx
        discarded_nodes_total += record.statistics.get("discarded_nodes", 0)
        max_record_bytes = max(max_record_bytes, record.byte_size)
        max_ledger_bytes = max(max_ledger_bytes, engine.obstructions.bytes)
        max_ledger_records = max(max_ledger_records, len(engine.obstructions))
    elapsed = time.perf_counter() - t0
    end_nodes = engine.interner.live_count()
    end_bytes = engine.interner.live_bytes()
    return {
        "n": n,
        "baseline_live_nodes": baseline_nodes,
        "end_live_nodes": end_nodes,
        "live_node_delta": end_nodes - baseline_nodes,
        "baseline_live_bytes": baseline_bytes,
        "end_live_bytes": end_bytes,
        "live_byte_delta": end_bytes - baseline_bytes,
        "peak_live_nodes": peak_live,
        "discarded_nodes_total": discarded_nodes_total,
        "max_obstruction_bytes": max_record_bytes,
        "ledger_records": len(engine.obstructions),
        "ledger_bytes": engine.obstructions.bytes,
        "max_ledger_bytes": max_ledger_bytes,
        "max_ledger_records": max_ledger_records,
        "ledger_occurrences": engine.obstructions.occurrences(
            engine.obstructions.records()[0].obstruction_id
        ) if engine.obstructions.records() else 0,
        "ledger_evicted": engine.obstructions.evicted,
        "elapsed_s": round(elapsed, 6),
    }


def _commit_case(engine: TransactionEngine, base: MathNode, n: int) -> dict[str, Any]:
    start_nodes = len(engine.committed.reachable())
    start_committed_nodes = engine.interner.live_count()
    t0 = time.perf_counter()
    for index in range(n):
        tx = engine.begin(estimate_bytes=0)
        node = _spec_chain(tx, base, f"commit-{n}-{index}", 8)
        tx.write("result", node)
        tx.commit_verified(
            "result",
            lambda nd: VerificationWitness(
                "prototype-kernel-check",
                sha256_text("proof:" + nd.id),
                engine.fingerprint,
            ),
        )
        tx.finish()
    elapsed = time.perf_counter() - t0
    reachable = engine.committed.reachable()
    return {
        "n": n,
        "committed_entries": pmap_count(engine.committed.root),
        "committed_reachable_nodes": len(reachable),
        "retained_node_growth": len(reachable) - start_nodes,
        "interner_live_nodes": engine.interner.live_count(),
        "interner_growth": engine.interner.live_count() - start_committed_nodes,
        "commits": len(engine.commits),
        "elapsed_s": round(elapsed, 6),
    }


def _verified_commit_rejections(engine: TransactionEngine, base: MathNode) -> dict[str, Any]:
    tx = engine.begin(estimate_bytes=0)
    node = _spec_chain(tx, base, "reject-attempt", 4)
    tx.write("result", node)
    committed_digest = engine.committed.digest
    commits_before = len(engine.commits)
    rejected = 0
    reasons: list[str] = []

    def bad_false(_node: MathNode) -> Any:
        return False

    def bad_none(_node: MathNode) -> Any:
        return None

    def bad_raise(_node: MathNode) -> Any:
        raise RuntimeError("checker crashed")

    def bad_digest(_node: MathNode) -> Any:
        return VerificationWitness("checker", "not-a-digest", engine.fingerprint)

    def bad_fingerprint(_node: MathNode) -> Any:
        return VerificationWitness("checker", "0" * 64, "other-kernel")

    for verifier in (
        bad_false,
        bad_none,
        bad_raise,
        bad_digest,
        bad_fingerprint,
    ):
        try:
            tx.commit_verified("result", verifier)
        except (CommitRejected, TransactionInvariantError) as exc:
            rejected += 1
            reasons.append(bounded_text(str(exc), 80))
    unchanged = (
        engine.committed.digest == committed_digest
        and len(engine.commits) == commits_before
    )
    tx.rollback("COMMIT_REJECTED", detail="unverified result rejected")
    return {
        "rejected_attempts": rejected,
        "expected_rejections": 5,
        "committed_unchanged": unchanged,
        "reasons": reasons,
    }


def _snapshot_isolation_case(engine: TransactionEngine, base: MathNode) -> dict[str, Any]:
    snap0 = engine.snapshot()
    root0 = snap0.reachable()
    tx1 = engine.begin(estimate_bytes=0)
    tx2 = engine.begin(estimate_bytes=0)
    tx1.write_expr("tx1_a", "isolated_expr", "tx1-a", (base,))
    tx2.write_expr("tx2_b", "isolated_expr", "tx2-b", (base,))
    tx1_sees_own = tx1.get("tx1_a") is not None
    tx1_sees_tx2 = tx1.get("tx2_b") is not None
    tx2_sees_own = tx2.get("tx2_b") is not None
    tx2_sees_tx1 = tx2.get("tx1_a") is not None
    # A snapshot taken of tx1's speculative state survives tx1's rollback.
    snap1 = tx1.snapshot()
    snap1_nodes = snap1.reachable()
    tx1.rollback("ISOLATED_FAILURE", detail="tx1 rolled back")
    tx2_still_reads = tx2.get("tx2_b") is not None and tx2.get("base") is base
    committed_digest_same = engine.committed.digest == snap0.digest
    tx2_nodes = tx2.snapshot().reachable()
    shared_base_with_snap0 = len(set(root0) & set(tx2_nodes))
    shared_tx1_snapshot = len(set(root0) & set(snap1_nodes))
    tx2.rollback("ISOLATED_FAILURE", detail="tx2 rolled back")
    return {
        "tx1_sees_own": tx1_sees_own,
        "tx1_sees_tx2": tx1_sees_tx2,
        "tx2_sees_own": tx2_sees_own,
        "tx2_sees_tx1": tx2_sees_tx1,
        "tx2_isolation_after_tx1_rollback": tx2_still_reads,
        "committed_digest_unchanged": committed_digest_same,
        "snap0_reachable_nodes": len(root0),
        "tx2_reachable_nodes": len(tx2_nodes),
        "tx1_snapshot_reachable_nodes": len(snap1_nodes),
        "shared_base_nodes_snap0_tx2": shared_base_with_snap0,
        "shared_base_nodes_snap0_tx1_snapshot": shared_tx1_snapshot,
        "snapshot_survived_rollback": len(snap1_nodes) > len(root0),
    }


def _cache_and_weak_case() -> dict[str, Any]:
    interner = WeakInterner()
    cache = BoundedCache(max_entries=64, max_bytes=64 * 1024)
    created_nodes: list[MathNode] = []
    for index in range(2000):
        node, _ = interner.intern("cache_entry", f"entry-{index}", ())
        created_nodes.append(node)
        cache.put(f"k{index}", node)
    # Drop the local list; only the bounded cache may still reference nodes.
    created_nodes.clear()
    del node
    live_with_cache = interner.live_count()
    cache_entries = len(cache)
    cache_bytes = cache.bytes()
    evictions = cache.evictions
    too_large_ok = not cache.put("oversize", object(), 128 * 1024)
    cache.clear()
    live_after_clear = interner.live_count()
    return {
        "insertions": 2000,
        "cache_entries": cache_entries,
        "cache_max_entries": cache.max_entries,
        "cache_bytes": cache_bytes,
        "cache_max_bytes": cache.max_bytes,
        "evictions": evictions,
        "too_large_refused": too_large_ok,
        "interner_live_with_cache": live_with_cache,
        "interner_live_after_cache_clear": live_after_clear,
        "interner_peak_live": interner.peak_live,
    }


def _admission_case() -> dict[str, Any]:
    scheduler = ResourceScheduler(budget_bytes=1_000_000)
    engine = TransactionEngine(scheduler=scheduler, fingerprint="admission-kernel")
    tx1 = engine.begin(estimate_bytes=400_000)
    tx2 = engine.begin(estimate_bytes=400_000)
    try:
        engine.begin(estimate_bytes=300_000)
    except AdmissionRefused:
        pass
    used_peak = scheduler.used_bytes
    tx1.rollback("BUDGET_TEST", detail="release t1")
    tx3 = engine.begin(estimate_bytes=300_000)
    admitted_after_release = scheduler.used_bytes
    tx2.rollback("BUDGET_TEST", detail="release t2")
    tx3.finish()
    available_at_end = scheduler.available_bytes()
    live_info = HostMemoryGate.read_meminfo()
    available_live = live_info.get("MemAvailable")
    cap_4g = 4 << 30
    legacy = HostMemoryGate.evaluate(
        cap_4g, available_live, policy="legacy_3x"
    )
    reserve = HostMemoryGate.evaluate(
        cap_4g, available_live, policy="reserve",
        reserve_bytes=DEFAULT_RESERVE_BYTES,
    )
    synthetic_refuse_legacy = HostMemoryGate.evaluate(
        cap_4g, 3 * cap_4g - 1, policy="legacy_3x"
    )
    synthetic_refuse_reserve = HostMemoryGate.evaluate(
        cap_4g, cap_4g + DEFAULT_RESERVE_BYTES - 1, policy="reserve"
    )
    unknown_refuse = HostMemoryGate.evaluate(cap_4g, None, policy="legacy_3x")
    return {
        "budget_bytes": scheduler.budget_bytes,
        "refused_admissions": scheduler.refusals,
        "scheduler_refusals": scheduler.refusals,
        "peak_reserved_bytes": scheduler.peak_bytes,
        "used_after_two_admissions": used_peak,
        "used_after_release_and_admit": admitted_after_release,
        "available_at_end": available_at_end,
        "reservations": scheduler.reservations,
        "live_mem_available_bytes": available_live,
        "live_cap_4g_legacy": legacy,
        "live_cap_4g_reserve": reserve,
        "synthetic_legacy_refuse": synthetic_refuse_legacy["verdict"],
        "synthetic_reserve_refuse": synthetic_refuse_reserve["verdict"],
        "unknown_available_refuse": unknown_refuse["verdict"],
    }


def _restore_case(
    engine: TransactionEngine, base: MathNode, iterations: int
) -> dict[str, Any]:
    snapshot = engine.snapshot()
    baseline_nodes = len(snapshot.reachable())
    baseline_interner = engine.interner.live_count()
    verified = 0
    deltas: list[int] = []
    max_abs_delta = 0
    t0 = time.perf_counter()
    for cycle in range(1, iterations + 1):
        tx_fail = engine.begin(estimate_bytes=0)
        node = _spec_chain(tx_fail, base, f"restore-fail-{cycle}", 8)
        tx_fail.write("attempt", node)
        tx_fail.rollback("RESTORE_FAILURE", detail=f"cycle {cycle}")
        del node, tx_fail
        tx_ok = engine.begin(estimate_bytes=0)
        node_ok = _spec_chain(tx_ok, base, f"restore-ok-{cycle}", 8)
        tx_ok.write("result", node_ok)
        tx_ok.commit_verified(
            "result",
            lambda nd: VerificationWitness(
                "prototype-kernel-check",
                sha256_text("restore-proof:" + nd.id),
                engine.fingerprint,
            ),
        )
        tx_ok.finish()
        del node_ok, tx_ok
        engine.restore(snapshot)
        ok, _ = engine.committed.verify(engine.fingerprint)
        if ok and engine.committed.digest == snapshot.digest:
            verified += 1
        live_nodes = engine.interner.live_count()
        delta = live_nodes - baseline_interner
        deltas.append(delta)
        max_abs_delta = max(max_abs_delta, abs(delta))
    elapsed = time.perf_counter() - t0
    xs = [float(i + 1) for i in range(len(deltas))]
    reg = _regression(xs, [float(d) for d in deltas])
    return {
        "iterations": iterations,
        "verified": verified,
        "baseline_reachable_nodes": baseline_nodes,
        "baseline_interner_live_nodes": baseline_interner,
        "end_interner_live_nodes": engine.interner.live_count(),
        "final_delta_nodes": deltas[-1] if deltas else 0,
        "max_abs_delta_nodes": max_abs_delta,
        "delta_nodes_slope": reg["slope"],
        "snapshot_restore_verified": verified == iterations,
        "elapsed_s": round(elapsed, 6),
        "committed_entries_after_restore": pmap_count(engine.committed.root),
    }


def run_benchmark(
    *,
    n_list: Sequence[int] = (1, 10, 100, 1000, 10000),
    spec_depth: int = 12,
    commit_n: int = 100,
    restore_iterations: int = 100,
    ledger_records: int = DEFAULT_LEDGER_RECORDS,
) -> dict[str, Any]:
    started = time.perf_counter()
    gc_was_enabled = gc.isenabled()
    gc_stats_before = [dict(row) for row in gc.get_stats()]
    gc.disable()
    try:
        # 1. Failure rollback scaling.
        engine = TransactionEngine(
            fingerprint="prototype-bench-kernel",
            ledger_records=ledger_records,
        )
        base = _base_tree(engine)
        fail_cases = [
            _failure_case(engine, base, n, spec_depth, ledger_records)
            for n in n_list
        ]
        fail_scaling = _regression(
            [float(row["n"]) for row in fail_cases],
            [float(row["live_byte_delta"]) for row in fail_cases],
        )
        fail_node_scaling = _regression(
            [float(row["n"]) for row in fail_cases],
            [float(row["live_node_delta"]) for row in fail_cases],
        )

        # 2. Verified commit growth.
        engine_commit = TransactionEngine(
            fingerprint="prototype-bench-kernel",
            ledger_records=ledger_records,
        )
        base_commit = _base_tree(engine_commit)
        commit_case = _commit_case(engine_commit, base_commit, commit_n)

        # 3. Verification gate rejection.
        engine_reject = TransactionEngine(
            fingerprint="prototype-bench-kernel",
            ledger_records=ledger_records,
        )
        base_reject = _base_tree(engine_reject)
        rejection = _verified_commit_rejections(engine_reject, base_reject)

        # 4. Snapshot isolation and structural sharing.
        engine_iso = TransactionEngine(
            fingerprint="prototype-bench-kernel",
            ledger_records=ledger_records,
        )
        base_iso = _base_tree(engine_iso)
        isolation = _snapshot_isolation_case(engine_iso, base_iso)

        # 5. Repeated snapshot restore.
        engine_restore = TransactionEngine(
            fingerprint="prototype-bench-kernel",
            ledger_records=ledger_records,
        )
        base_restore = _base_tree(engine_restore)
        restore = _restore_case(engine_restore, base_restore, restore_iterations)

        # 6. Bounded caches and weak interning.
        cache_case = _cache_and_weak_case()

        # 7. Resource-aware admission and host policy.
        admission_case = _admission_case()

        gc_stats_after = [dict(row) for row in gc.get_stats()]
        gc_collections_delta = sum(
            int(after.get("collections", 0)) - int(before.get("collections", 0))
            for before, after in zip(gc_stats_before, gc_stats_after)
        )
        return {
            "schema": SCHEMA_BENCH,
            "input": {
                "n_list": list(n_list),
                "spec_depth": spec_depth,
                "commit_n": commit_n,
                "restore_iterations": restore_iterations,
                "ledger_records": ledger_records,
                "gc_disabled_during_measurement": True,
                "gc_was_enabled": gc_was_enabled,
            },
            "failure_rollback": {
                "cases": fail_cases,
                "live_byte_slope": fail_scaling["slope"],
                "live_node_slope": fail_node_scaling["slope"],
                "uniform_obstruction": {
                    "ledger_records": len(engine.obstructions),
                    "ledger_bytes": engine.obstructions.bytes,
                    "occurrences": engine.obstructions.occurrences(
                        engine.obstructions.records()[0].obstruction_id
                    ) if engine.obstructions.records() else 0,
                    "max_obstruction_bytes": engine.obstructions.max_record_bytes,
                    "ledger_max_bytes_bound": ledger_records
                    * MAX_OBSTRUCTION_BYTES,
                },
            },
            "verified_commit": commit_case,
            "commit_rejection": rejection,
            "snapshot_isolation": isolation,
            "restore": restore,
            "cache_and_weak_interning": cache_case,
            "admission": admission_case,
            "gc": {
                "disabled_during_measurement": True,
                "collections_delta": gc_collections_delta,
                "forced_gc_calls": 0,
            },
            "elapsed_s": round(time.perf_counter() - started, 6),
        }
    finally:
        if gc_was_enabled:
            gc.enable()


# ---------------------------------------------------------------------------
# Integration with the existing T11.126.6 benchmark and memory policy
# ---------------------------------------------------------------------------


def _load_failed_construction_tool():
    path = ROOT / "tools" / "failed_construction_benchmark.py"
    spec = importlib.util.spec_from_file_location(
        "failed_construction_benchmark", path
    )
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def ingest_failed_construction_report(
    report_path: Path | str = DEFAULT_REPORT,
) -> dict[str, Any]:
    """Ingest the real T11.126.6 report into transaction semantics.

    Every case summary becomes a persistent DAG node over a shared report
    schema node.  Failure attempts emit compact obstruction records carrying
    the measured failure counts/live deltas.  Cases are committed through the
    verified-commit gate only when their actual measured fields pass the
    independent checks (not merely a stored flag).
    """
    path = Path(report_path)
    report = json.loads(path.read_text(encoding="utf-8"))
    fcb = _load_failed_construction_tool()
    if report.get("schema") != fcb.SCHEMA:
        raise TransactionInvariantError(
            f"unexpected report schema: {report.get('schema')!r}"
        )
    done = report.get("done") or {}
    fingerprint = str(done.get("kernel_fp") or "")
    if not fingerprint:
        raise TransactionInvariantError("report missing kernel_fp")
    gate = report.get("gate") or {}
    if not gate.get("passed"):
        raise RestoreRefused("report gate did not pass")
    if done.get("errors") != 0 or done.get("kernel_fp_unchanged") != 1:
        raise RestoreRefused("report has errors or kernel fingerprint change")

    engine = TransactionEngine(
        fingerprint=fingerprint,
        ledger_records=DEFAULT_LEDGER_RECORDS,
    )
    shared_tx = engine.begin(estimate_bytes=0)
    schema_node = shared_tx.node(
        "benchmark_report_schema", report.get("schema", ""), ()
    )
    shared_tx.write("schema", schema_node)
    shared_tx.commit_verified(
        "schema",
        lambda node: VerificationWitness(
            "failed_construction_report_schema_check",
            sha256_text("schema:" + node.id),
            engine.fingerprint,
        ),
    )
    shared_tx.finish()

    cases = report.get("cases") or {}
    committed_cases = 0
    rejected_cases = 0
    obstruction_cases = 0
    failure_events_represented = 0
    max_obstruction_bytes = 0
    min_obstruction_bytes = MAX_OBSTRUCTION_BYTES
    max_abandoned_live_delta = 0
    max_legitimate_live_delta = 0
    live_delta_tolerance = int(fcb.TOLERANCES["max_total_live_bytes"])
    max_fail_msg_len = 0
    restored_verified = 0
    restore_cycles = 0
    case_rows: list[dict[str, Any]] = []

    def case_ok(case: dict[str, Any]) -> tuple[bool, str]:
        if not case.get("failure_steps_classified", False):
            return False, "failure-steps-unclassified"
        if int(case.get("fail_class_bad", 0)) != 0:
            return False, "fail-class-bad"
        if int(case.get("success_bad", 0)) != 0:
            return False, "success-bad"
        if int(case.get("success_checked", 0)) != int(case.get("success_count", 0)):
            return False, "success-not-checked"
        if int(case.get("success_total", 0)) != int(case.get("success_count", 0)):
            return False, "success-total-mismatch"
        if int(case.get("max_fail_msg_len", 0)) > int(
            fcb.TOLERANCES["max_fail_message_bytes"]
        ):
            return False, "failure-message-unbounded"
        for prefix in (case.get("fail_prefix_counts") or {}):
            if prefix not in fcb.ALLOWED_FAIL_PREFIXES:
                return False, f"failure-prefix-not-allowed:{prefix}"
        if case.get("kind") == "fail" and int(case.get("retained_thms", 0)) != 0:
            return False, "failed-case-retained-theorems"
        kind = str(case.get("kind", ""))
        live_delta = int(case.get("live_delta_bytes", 0))
        if kind in ("fail", "mixed_drop"):
            if live_delta > live_delta_tolerance:
                return False, "live-delta-over-tolerance"
        elif kind == "mixed_retain":
            retained = int(case.get("retained_thms", 0))
            if retained <= 0:
                return False, "retained-case-no-theorems"
            if live_delta > retained * int(
                fcb.TOLERANCES["max_legit_bytes_per_retained_theorem"]
            ):
                return False, "legitimate-growth-over-tolerance"
        if kind == "restore":
            restoration = case.get("restoration") or {}
            if int(restoration.get("verified_count", 0)) != int(
                restoration.get("restore_count", 0)
            ):
                return False, "restore-not-verified"
            if int(case.get("snapshot_verified", 0)) != 1:
                return False, "final-snapshot-not-verified"
            if abs(int(restoration.get("max_abs_delta_bytes", 0))) > int(
                fcb.TOLERANCES["max_restore_abs_delta_bytes"]
            ):
                return False, "restore-delta-over-tolerance"
        return True, "ok"

    for case_name in sorted(
        cases, key=lambda k: (str(cases[k].get("kind")), int(cases[k].get("n", 0)), k)
    ):
        case = cases[case_name]
        kind = str(case.get("kind", ""))
        fail_count = int(case.get("fail_count", 0))
        success_count = int(case.get("success_count", 0))
        live_delta = int(case.get("live_delta_bytes", 0))
        if kind == "mixed_retain":
            max_legitimate_live_delta = max(max_legitimate_live_delta, live_delta)
        else:
            max_abandoned_live_delta = max(max_abandoned_live_delta, live_delta)
        max_fail_msg_len = max(max_fail_msg_len, int(case.get("max_fail_msg_len", 0)))
        failure_events_represented += fail_count
        if kind == "restore":
            restoration = case.get("restoration") or {}
            restore_cycles += int(restoration.get("restore_count", 0))
            restored_verified += int(restoration.get("verified_count", 0))
        summary_bits = {
            "case": case_name,
            "kind": kind,
            "n": int(case.get("n", 0)),
            "steps": int(case.get("steps", 0)),
            "fail_count": fail_count,
            "success_count": success_count,
            "fail_prefix_counts": case.get("fail_prefix_counts"),
            "max_fail_msg_len": int(case.get("max_fail_msg_len", 0)),
            "live_delta_bytes": live_delta,
            "begin_live_bytes": int(case.get("begin_live_bytes", 0)),
            "end_live_bytes": int(case.get("end_live_bytes", 0)),
            "retained_thms": int(case.get("retained_thms", 0)),
            "retained_tree_nodes": int(case.get("retained_tree_nodes", 0)),
            "snapshot_verified": int(case.get("snapshot_verified", 0)),
            "failure_steps_classified": bool(case.get("failure_steps_classified")),
            "fail_class_bad": int(case.get("fail_class_bad", 0)),
            "success_bad": int(case.get("success_bad", 0)),
        }
        summary_digest = sha256_bytes(canonical_json_bytes(summary_bits))
        tx = engine.begin(estimate_bytes=0)
        if success_count > 0:
            digest_node = tx.node("report_digest", summary_digest, ())
            case_node = tx.node(
                "benchmark_case_summary",
                case_name,
                (schema_node, digest_node),
            )
            tx.write(case_name, case_node)
            ok, reason = case_ok(case)
            if ok:
                tx.commit_verified(
                    case_name,
                    lambda node, digest=summary_digest: VerificationWitness(
                        "failed_construction_report_case_check",
                        digest,
                        engine.fingerprint,
                    ),
                )
                committed_cases += 1
            else:
                rejected_cases += 1
                case_rows.append({"case": case_name, "verifiable": False, "reason": reason})
        if fail_count > 0:
            obstruction_cases += 1
            prefix_counts = case.get("fail_prefix_counts") or {}
            obstruction_class = (
                sorted(prefix_counts, key=lambda p: (-int(prefix_counts[p]), p))[0]
                if prefix_counts
                else fcb.EXPECTED_FAIL_PREFIX
            )
            record = tx.rollback(
                obstruction_class,
                detail=f"report case {case_name} failures={fail_count}",
                residual=summary_digest,
                context={
                    "case": case_name,
                    "kind": kind,
                    "n": int(case.get("n", 0)),
                },
                extra_statistics={
                    "measured_fail_count": fail_count,
                    "measured_live_delta_bytes": max(0, live_delta),
                    "measured_max_fail_msg_len": int(case.get("max_fail_msg_len", 0)),
                    "measured_case_alloc_bytes": max(
                        0, int(case.get("case_alloc_bytes", 0))
                    ),
                    "measured_success_bad": int(case.get("success_bad", 0)),
                },
            )
            max_obstruction_bytes = max(max_obstruction_bytes, record.byte_size)
            min_obstruction_bytes = min(min_obstruction_bytes, record.byte_size)
            ok_v, reason_v = record.verify()
            if not ok_v:
                raise TransactionInvariantError(f"obstruction invalid: {reason_v}")
        else:
            tx.finish()

    reachable = engine.committed.reachable()
    return {
        "schema": SCHEMA_INGEST,
        "report_path": str(path),
        "report_sha256": sha256_bytes(path.read_bytes()),
        "report_gate_passed": True,
        "kernel_fp": fingerprint,
        "cases_processed": len(cases),
        "committed_cases": committed_cases,
        "rejected_cases": rejected_cases,
        "obstruction_cases": obstruction_cases,
        "failure_events_represented": failure_events_represented,
        "obstruction_ledger_records": len(engine.obstructions),
        "obstruction_ledger_bytes": engine.obstructions.bytes,
        "obstruction_max_bytes": max_obstruction_bytes,
        "obstruction_min_bytes": min_obstruction_bytes if obstruction_cases else 0,
        "obstruction_bound_bytes": MAX_OBSTRUCTION_BYTES,
        "max_abandoned_live_delta_bytes": max_abandoned_live_delta,
        "max_legitimate_live_delta_bytes": max_legitimate_live_delta,
        "live_delta_tolerance_bytes": live_delta_tolerance,
        "legit_bytes_per_retained_theorem_tolerance": int(
            fcb.TOLERANCES["max_legit_bytes_per_retained_theorem"]
        ),
        "max_measured_fail_message_bytes": max_fail_msg_len,
        "restore_cycles": restore_cycles,
        "restore_verified": restored_verified,
        "restore_verification_complete": restore_cycles == restored_verified,
        "committed_entries": pmap_count(engine.committed.root),
        "committed_reachable_nodes": len(reachable),
        "shared_schema_node_id": schema_node.id,
        "structural_sharing": {
            "committed_entries": pmap_count(engine.committed.root),
            "reachable_nodes": len(reachable),
            "case_nodes_sharing_schema": sum(
                1
                for node in reachable.values()
                if node.op == "benchmark_case_summary"
                and any(child is schema_node for child in node.children)
            ),
        },
        "committed_digest": engine.committed.digest,
        "case_rows": case_rows,
    }


def summarize_benchmark(result: dict[str, Any]) -> str:
    lines: list[str] = []
    fr = result["failure_rollback"]
    lines.append(
        "failure rollback: "
        + " ".join(
            f"N={row['n']}:delta_nodes={row['live_node_delta']},"
            f"delta_bytes={row['live_byte_delta']},"
            f"discarded={row['discarded_nodes_total']},"
            f"obs_B={row['max_obstruction_bytes']}"
            for row in fr["cases"]
        )
    )
    obs = fr["uniform_obstruction"]
    lines.append(
        f"obstruction ledger: records={obs['ledger_records']} "
        f"bytes={obs['ledger_bytes']} occurrences={obs['occurrences']} "
        f"max_record_bytes={obs['max_obstruction_bytes']} "
        f"byte_slope={fr['live_byte_slope']:.3f} "
        f"node_slope={fr['live_node_slope']:.3f}"
    )
    vc = result["verified_commit"]
    lines.append(
        f"verified commit: n={vc['n']} entries={vc['committed_entries']} "
        f"reachable_nodes={vc['committed_reachable_nodes']} "
        f"retained_growth={vc['retained_node_growth']}"
    )
    rej = result["commit_rejection"]
    lines.append(
        f"verified commit rejection: {rej['rejected_attempts']}/"
        f"{rej['expected_rejections']} rejected "
        f"committed_unchanged={rej['committed_unchanged']}"
    )
    iso = result["snapshot_isolation"]
    lines.append(
        f"snapshot isolation: tx1_sees_tx2={iso['tx1_sees_tx2']} "
        f"tx2_sees_tx1={iso['tx2_sees_tx1']} "
        f"committed_unchanged={iso['committed_digest_unchanged']} "
        f"shared_base={iso['shared_base_nodes_snap0_tx2']}/"
        f"{iso['snap0_reachable_nodes']}"
    )
    rs = result["restore"]
    lines.append(
        f"snapshot restore: {rs['verified']}/{rs['iterations']} verified "
        f"final_delta_nodes={rs['final_delta_nodes']} "
        f"max_abs_delta={rs['max_abs_delta_nodes']} "
        f"slope={rs['delta_nodes_slope']:.3f}"
    )
    ca = result["cache_and_weak_interning"]
    lines.append(
        f"bounded cache: entries={ca['cache_entries']}/{ca['cache_max_entries']} "
        f"bytes={ca['cache_bytes']}/{ca['cache_max_bytes']} "
        f"evictions={ca['evictions']} "
        f"outer_live={ca['interner_live_after_cache_clear']}"
    )
    ad = result["admission"]
    lines.append(
        f"admission: refusals={ad['refused_admissions']} "
        f"peak={ad['peak_reserved_bytes']}/{ad['budget_bytes']} "
        f"live_legacy={ad['live_cap_4g_legacy']['verdict']} "
        f"live_reserve={ad['live_cap_4g_reserve']['verdict']}"
    )
    gc_info = result["gc"]
    lines.append(
        f"gc: disabled_during_measurement={gc_info['disabled_during_measurement']} "
        f"collections_delta={gc_info['collections_delta']} "
        f"forced_gc_calls={gc_info['forced_gc_calls']}"
    )
    return "\n".join(lines)


def summarize_ingest(result: dict[str, Any]) -> str:
    return "\n".join(
        [
            f"report: {result['report_path']} sha256={result['report_sha256']}",
            f"gate_passed={result['report_gate_passed']} "
            f"cases={result['cases_processed']} committed={result['committed_cases']} "
            f"rejected={result['rejected_cases']} obstruction_cases={result['obstruction_cases']}",
            f"failure_events_represented={result['failure_events_represented']} "
            f"ledger_records={result['obstruction_ledger_records']} "
            f"ledger_bytes={result['obstruction_ledger_bytes']} "
            f"obstruction_max_bytes={result['obstruction_max_bytes']}/"
            f"{result['obstruction_bound_bytes']}",
            f"max_abandoned_live_delta_bytes={result['max_abandoned_live_delta_bytes']} "
            f"tolerance={result['live_delta_tolerance_bytes']} "
            f"max_legitimate_live_delta_bytes={result['max_legitimate_live_delta_bytes']} "
            f"max_fail_msg_bytes={result['max_measured_fail_message_bytes']}",
            f"restore_verified={result['restore_verified']}/{result['restore_cycles']} "
            f"committed_entries={result['committed_entries']} "
            f"reachable_nodes={result['committed_reachable_nodes']}",
        ]
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    bench = sub.add_parser("bench", help="run the persistent transaction benchmark")
    bench.add_argument("--n-list", default="1,10,100,1000,10000")
    bench.add_argument("--spec-depth", type=int, default=12)
    bench.add_argument("--commit-n", type=int, default=100)
    bench.add_argument("--restore-iterations", type=int, default=100)
    bench.add_argument("--ledger-records", type=int, default=DEFAULT_LEDGER_RECORDS)
    bench.add_argument("--out", default="")
    ingest = sub.add_parser(
        "ingest-benchmark",
        help="ingest the T11.126.6 failed-construction report",
    )
    ingest.add_argument("--report", default=str(DEFAULT_REPORT))
    ingest.add_argument("--out", default="")
    args = parser.parse_args(argv)

    if args.command == "bench":
        try:
            n_list = [int(x) for x in args.n_list.split(",") if x.strip()]
        except ValueError:
            print("invalid --n-list", file=sys.stderr)
            return 2
        if not n_list or any(n <= 0 for n in n_list):
            print("--n-list values must be positive integers", file=sys.stderr)
            return 2
        result = run_benchmark(
            n_list=n_list,
            spec_depth=args.spec_depth,
            commit_n=args.commit_n,
            restore_iterations=args.restore_iterations,
            ledger_records=args.ledger_records,
        )
        print(summarize_benchmark(result))
        if args.out:
            out_path = Path(args.out)
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(
                json.dumps(result, indent=2, sort_keys=True) + "\n",
                encoding="utf-8",
            )
        return 0
    if args.command == "ingest-benchmark":
        result = ingest_failed_construction_report(args.report)
        print(summarize_ingest(result))
        if args.out:
            out_path = Path(args.out)
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(
                json.dumps(result, indent=2, sort_keys=True) + "\n",
                encoding="utf-8",
            )
        return 0
    return 2


if __name__ == "__main__":
    sys.exit(main())
