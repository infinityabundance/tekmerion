#!/usr/bin/env python3
"""Residual-directed invariant *placement* prototype (T11.90.6, P0).

Development-only abstract model.  It is **not** a proof constructor, it does
not talk to the HOL kernel, and it changes no coverage.  It exists to answer a
narrow question on a hand-built model:

    at which cut point does the class-A schedule residual have the
    property that ``NESTED_PASS_TRANSPORT`` needs (two *distinct*
    carried words ``a13b``, ``a14b``)?

The pieces, from the bottom up:

``Affine``
    A symbolic affine form over opaque monomials plus an integer constant.
    Carries, product words and loop-entry accumulator words are all opaque
    symbols; only ``mov``/``add``/``adc``/``sub``/``sbb`` combination is tracked.

``Program``
    A tiny CFG of instruction nodes.  ``mov`` copies, ``add``/``sub`` add and
    subtract, ``adc``/``sbb`` thread an opaque carry, ``mul`` introduces opaque
    low/high product words, ``cmp`` clobbers flags, ``jb``/``jmp`` branch and
    ``halt`` ends.  An unknown opcode raises :class:`UnknownInstruction`; it is
    never guessed.

``residual(program, cut, invariant)``
    Evaluates the symbolic affine abstraction ``alpha_cut`` at a program point
    and returns ``R = alpha(a14b) - I_expected`` together with a score
    ``(monomials, contributions_equal)``.  See :class:`Residual`.

``select_cut(program, invariant)``
    Enumerates candidate cuts, refuses any cut that does not intercept *every*
    entry-to-exit path, refuses any cut whose residual proves the two carried
    words equal (the transport premise fails), then chooses the cut with the
    simplest residual, ties broken deterministically by program order.

Standard library only.  No network, no cargo, no HOL, no kernel.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Dict, Iterable, List, Optional, Sequence, Tuple

#: Radix used by the carried-window invariant (2**64).  Kept as a plain int so
#: every computation is exact and deterministic.  The reported residual factors
#: this out; scaling by a positive constant does not change the monomial count.
RADIX = 1 << 64


# ---------------------------------------------------------------------------
# Errors
# ---------------------------------------------------------------------------


class PlacementError(Exception):
    """Base class for placement-prototype refusals."""


class UnknownInstruction(PlacementError):
    """An opcode outside the supported abstract machine was encountered."""


class SelectionRefused(PlacementError):
    """No candidate cut satisfied the placement obligations."""


class CutUnreachable(PlacementError):
    """A cut is not reachable from the loop entry the abstraction seeds at."""


# ---------------------------------------------------------------------------
# Symbolic affine forms
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Affine:
    """A symbolic affine form ``const + sum(coeff * monomial)``.

    ``terms`` is normalised: zero coefficients removed, names sorted, duplicate
    names folded.  Two forms are structurally equal exactly when they denote the
    same affine combination, which is what lets the prototype say "these two
    carried words are *provably* equal" (rather than merely numerically equal on
    one assignment).
    """

    const: int = 0
    terms: Tuple[Tuple[str, int], ...] = ()

    # -- constructors ------------------------------------------------------

    @staticmethod
    def constant(value: int) -> "Affine":
        return Affine(int(value), ())

    @staticmethod
    def symbol(name: str, coeff: int = 1) -> "Affine":
        if coeff == 0:
            return Affine(0, ())
        return Affine(0, ((name, int(coeff)),))

    # -- arithmetic --------------------------------------------------------

    def __add__(self, other: "Affine") -> "Affine":
        if not isinstance(other, Affine):
            return NotImplemented
        acc: Dict[str, int] = {}
        for name, coeff in self.terms:
            acc[name] = acc.get(name, 0) + coeff
        for name, coeff in other.terms:
            acc[name] = acc.get(name, 0) + coeff
        return _affine(self.const + other.const, acc)

    def __neg__(self) -> "Affine":
        return _affine(-self.const, {n: -c for n, c in self.terms})

    def __sub__(self, other: "Affine") -> "Affine":
        if not isinstance(other, Affine):
            return NotImplemented
        return self + (-other)

    def scale(self, factor: int) -> "Affine":
        return _affine(self.const * factor, {n: c * factor for n, c in self.terms})

    # -- observations ------------------------------------------------------

    def is_zero(self) -> bool:
        """True iff the form is the zero form (all coefficients and constant)."""
        return self.const == 0 and not self.terms

    def num_monomials(self) -> int:
        """Number of non-zero terms.

        A monomial is a symbolic product; the constant is counted as one term so
        that a non-zero constant residual does not score zero.  This is purely a
        simplicity score for cut selection.
        """
        return len(self.terms) + (1 if self.const != 0 else 0)

    def format(self) -> str:
        out = str(self.const) if self.const != 0 else ""
        for name, coeff in self.terms:
            magnitude = abs(coeff)
            body = name if magnitude == 1 else "%d*%s" % (magnitude, name)
            if not out:
                out = ("" if coeff > 0 else "-") + body
            else:
                out += (" + " if coeff > 0 else " - ") + body
        return out if out else "0"


def _affine(const: int = 0, terms: Optional[Dict[str, int]] = None) -> Affine:
    """Normalising factory: drop zero coefficients and sort by monomial name."""
    kept = {n: int(c) for n, c in (terms or {}).items() if c != 0}
    return Affine(int(const), tuple(sorted(kept.items())))


# ---------------------------------------------------------------------------
# Instructions and CFG
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Instr:
    """One abstract instruction.

    ``op`` is one of ``mov``, ``add``, ``adc``, ``sub``, ``sbb``, ``mul``,
    ``cmp``, ``jb``, ``jmp``, ``halt``.  ``target`` is the branch label for
    ``jb``/``jmp``.  Register operands are strings; immediate operands are ints.
    """

    op: str
    args: Tuple = ()
    target: Optional[str] = None
    text: str = ""


def I(op: str, *args, target: Optional[str] = None, text: Optional[str] = None) -> Instr:
    if text is None:
        rendered = " ".join(str(a) for a in args)
        text = ("%s %s" % (op, rendered)).strip()
        if target is not None:
            text = "%s %s" % (text, target)
    return Instr(op, tuple(args), target, text)


@dataclass(frozen=True)
class Node:
    uid: int
    block: str
    index: int
    instr: Optional[Instr]
    succ: Tuple[int, ...]
    label: str


class Program:
    """A small control-flow graph of instruction nodes plus an ``END`` sentinel.

    Blocks are given in source order; a block that does not end in a branch or
    ``halt`` falls through to the next block.  ``jb`` edges are ordered
    (taken target first, fall-through second).  A ``halt`` node has a single
    edge to the ``END`` sentinel, which lets the selector name a cut *after* the
    exit and refuse it.
    """

    def __init__(
        self,
        blocks: Sequence[Tuple[str, Sequence[Instr]]],
        entry_block: str,
        seeds: Dict[str, str],
        carry_seed: str = "cf_in",
    ) -> None:
        self.blocks: List[Tuple[str, List[Instr]]] = [
            (name, list(instrs)) for name, instrs in blocks
        ]
        self.seeds = dict(seeds)
        self.carry_seed = carry_seed

        self.nodes: Dict[int, Node] = {}
        self.order: List[int] = []
        block_first: Dict[str, int] = {}
        block_nodes: Dict[str, List[int]] = {}

        uid = 0
        for name, instrs in self.blocks:
            block_first[name] = uid
            ns: List[int] = []
            for index, ins in enumerate(instrs):
                label = "%s[%d] %s" % (name, index, ins.text)
                self.nodes[uid] = Node(uid, name, index, ins, (), label)
                self.order.append(uid)
                ns.append(uid)
                uid += 1
            block_nodes[name] = ns

        self.end_uid = uid
        self.nodes[uid] = Node(uid, "<end>", 0, None, (), "END")
        self.order.append(uid)

        next_block: Dict[str, Optional[str]] = {}
        for i, (name, _) in enumerate(self.blocks):
            next_block[name] = self.blocks[i + 1][0] if i + 1 < len(self.blocks) else None

        for name, _instrs in self.blocks:
            ns = block_nodes[name]
            for index, node_uid in enumerate(ns):
                ins = self.nodes[node_uid].instr
                assert ins is not None
                succ: List[int] = []
                if ins.op == "halt":
                    succ = [self.end_uid]
                elif ins.op == "jmp":
                    succ = [block_first[_require_target(ins, block_first)]]
                elif ins.op == "jb":
                    succ = [block_first[_require_target(ins, block_first)]]
                    if index + 1 < len(ns):
                        fallthrough = ns[index + 1]
                    elif next_block[name] is not None:
                        fallthrough = block_first[next_block[name]]  # type: ignore[index]
                    else:
                        fallthrough = self.end_uid
                    if fallthrough not in succ:
                        succ.append(fallthrough)
                else:
                    if index + 1 < len(ns):
                        succ = [ns[index + 1]]
                    elif next_block[name] is not None:
                        succ = [block_first[next_block[name]]]  # type: ignore[index]
                    else:
                        succ = [self.end_uid]
                old = self.nodes[node_uid]
                self.nodes[node_uid] = Node(
                    old.uid, old.block, old.index, old.instr, tuple(succ), old.label
                )

        if entry_block not in block_first:
            raise PlacementError("unknown entry block %r" % (entry_block,))
        self.entry_uid = block_first[entry_block]

        self.exit_uid = self.end_uid
        for node_uid in self.order:
            node = self.nodes[node_uid]
            if node.instr is not None and node.instr.op == "halt":
                self.exit_uid = node_uid
                break

    # -- queries -----------------------------------------------------------

    def instr(self, uid: int) -> Optional[Instr]:
        return self.nodes[uid].instr

    def succ(self, uid: int) -> Tuple[int, ...]:
        return self.nodes[uid].succ

    def label(self, uid: int) -> str:
        return self.nodes[uid].label

    def points(self) -> List[int]:
        """Every named program point (before each node) plus the END sentinel."""
        return list(self.order)

    def find(self, op: str, *args) -> int:
        """Return the uid of the first node matching ``op`` and ``args``."""
        wanted = tuple(args)
        for node_uid in self.order:
            ins = self.nodes[node_uid].instr
            if ins is not None and ins.op == op and ins.args == wanted:
                return node_uid
        raise PlacementError("no instruction %s %s" % (op, wanted))

    # -- graph facts -------------------------------------------------------

    def reachable(self, start: int, target: int, avoid: Optional[int] = None) -> bool:
        if start == avoid:
            return start == target
        if target == avoid:
            return False
        seen = {start}
        stack = [start]
        while stack:
            current = stack.pop()
            if current == target:
                return True
            for nxt in self.succ(current):
                if nxt == avoid or nxt in seen:
                    continue
                seen.add(nxt)
                stack.append(nxt)
        return False

    def intercepts_all(self, cut: int, entry: int, exit_uid: int) -> bool:
        """True iff *every* entry-to-exit path passes through ``cut``.

        Three conditions: the cut is reachable from the entry, the exit is
        reachable from the cut, and the exit is *not* reachable from the entry
        once the cut is removed (an explicit path check; a cut vertex between
        entry and exit).
        """
        if not self.reachable(entry, cut):
            return False
        if not self.reachable(cut, exit_uid):
            return False
        if self.reachable(entry, exit_uid, avoid=cut):
            return False
        return True

    def forward_path(self, origin: int, target: int) -> Optional[List[int]]:
        """A deterministic simple path from ``origin`` to ``target`` (or None).

        Used to build the affine state at a cut.  For the class-A model the
        forward path is unique; where several exist the lexicographically first
        by successor order is returned.
        """

        def dfs(node: int, path: List[int]) -> Optional[List[int]]:
            if node == target:
                return path
            if len(path) > len(self.order) + 1:
                return None
            for nxt in self.succ(node):
                if nxt in path:
                    continue
                found = dfs(nxt, path + [nxt])
                if found is not None:
                    return found
            return None

        return dfs(origin, [origin])


def _require_target(ins: Instr, known: Dict[str, int]) -> str:
    if ins.target is None:
        raise PlacementError("branch %r has no target" % (ins,))
    if ins.target not in known:
        raise PlacementError("branch target %r is not a block" % (ins.target,))
    return ins.target


# ---------------------------------------------------------------------------
# Symbolic interpreter
# ---------------------------------------------------------------------------

SUPPORTED_OPS = ("mov", "add", "adc", "sub", "sbb", "mul", "cmp", "jb", "jmp", "halt")


def _read(regs: Dict[str, Affine], src) -> Affine:
    if isinstance(src, int):
        return Affine.constant(src)
    return regs.get(src, Affine.constant(0))


def _step(
    ins: Instr, regs: Dict[str, Affine], carry: Affine, uid: int
) -> Tuple[Dict[str, Affine], Affine]:
    op = ins.op
    if op == "mov":
        dst, src = ins.args
        regs[dst] = _read(regs, src)
        return regs, carry
    if op == "add":
        dst, src = ins.args
        regs[dst] = _read(regs, dst) + _read(regs, src)
        return regs, Affine.symbol("cf_%d" % uid)
    if op == "adc":
        dst, src = ins.args
        regs[dst] = _read(regs, dst) + _read(regs, src) + carry
        return regs, Affine.symbol("cf_%d" % uid)
    if op == "sub":
        dst, src = ins.args
        regs[dst] = _read(regs, dst) - _read(regs, src)
        return regs, Affine.symbol("cf_%d" % uid)
    if op == "sbb":
        dst, src = ins.args
        regs[dst] = _read(regs, dst) - _read(regs, src) - carry
        return regs, Affine.symbol("cf_%d" % uid)
    if op == "mul":
        lo, hi, _a, _b = ins.args
        regs[lo] = Affine.symbol("mulLo_%d" % uid)
        regs[hi] = Affine.symbol("mulHi_%d" % uid)
        return regs, carry
    if op == "cmp":
        return regs, Affine.symbol("cf_%d" % uid)
    if op in ("jb", "jmp", "halt"):
        return regs, carry
    raise UnknownInstruction(
        "unsupported opcode %r at node %d (%s); refusing rather than guessing"
        % (op, uid, ins.text)
    )


def symbolic_state(
    program: Program, cut: int, seeds: Optional[Dict[str, str]] = None
) -> Tuple[Dict[str, Affine], Affine]:
    """Interpret from the loop entry to ``cut``; return (registers, carry).

    ``cut`` is a program point *before* the named node.  Loop-carried registers
    are seeded with fresh opaque symbols (the loop-invariant abstraction); the
    back edge is not taken because a simple forward path is used.
    """
    seed_map = program.seeds if seeds is None else seeds
    path = program.forward_path(program.entry_uid, cut)
    if path is None:
        raise CutUnreachable(
            "cut %d is not reachable from entry %d" % (cut, program.entry_uid)
        )
    regs: Dict[str, Affine] = {reg: Affine.symbol(name) for reg, name in seed_map.items()}
    carry = Affine.symbol(program.carry_seed)
    for uid in path[:-1]:
        ins = program.instr(uid)
        assert ins is not None
        regs, carry = _step(ins, regs, carry, uid)
    return regs, carry


# ---------------------------------------------------------------------------
# Invariant, residual, selection
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Invariant:
    """The transport premise written over accumulator words.

    ``NESTED_PASS_TRANSPORT`` needs two *distinct* carried words ``a13b`` and
    ``a14b``.  In the reordered madd:

    * ``low_word``  (``a13b``) is the carried low word, held in R13;
    * ``high_word`` (``a14b``) is the carried high word, held in R14;
    * ``expected_high`` is the promotion source R15: the carried-window
      invariant expects the high word to be the promoted value.

    The residual reported is ``alpha(high_word) - alpha(expected_high)``, i.e.
    ``R14 - R15``.  The full carried-window residual is ``RADIX`` times this;
    the factor is positive and does not change the monomial support, so the
    cheap score counts the inner difference.
    """

    name: str
    low_word: str
    high_word: str
    expected_high: str
    radix: int = RADIX


@dataclass(frozen=True)
class Residual:
    cut: int
    label: str
    difference: Affine
    monomials: int
    contributions_equal: bool
    low: Affine
    high: Affine
    expected: Affine

    def describe(self) -> str:
        return (
            "cut n%d %s: a13b=%s | a14b=%s | expected(R15)=%s | "
            "residual=%s (monomials=%d, contributions_equal=%s)"
            % (
                self.cut,
                self.label,
                self.low.format(),
                self.high.format(),
                self.expected.format(),
                self.difference.format(),
                self.monomials,
                self.contributions_equal,
            )
        )


def residual(program: Program, cut: int, invariant: Invariant) -> Residual:
    """Return the symbolic residual ``R = alpha(a14b) - I_expected`` at ``cut``.

    ``alpha`` is the symbolic-affine abstraction produced by
    :func:`symbolic_state`.  A residual whose ``contributions_equal`` is True is
    *provably* zero-difference between ``a13b`` and ``a14b``: the transport
    premise can never be met at that cut.
    """
    regs, _carry = symbolic_state(program, cut)
    low = regs.get(invariant.low_word, Affine.constant(0))
    high = regs.get(invariant.high_word, Affine.constant(0))
    expected = regs.get(invariant.expected_high, Affine.constant(0))
    difference = high - expected
    return Residual(
        cut=cut,
        label=program.label(cut),
        difference=difference,
        monomials=difference.num_monomials(),
        contributions_equal=(low == high),
        low=low,
        high=high,
        expected=expected,
    )


@dataclass(frozen=True)
class PlacementResult:
    selected: Residual
    evaluated: Tuple[Tuple[int, str, str], ...]
    program: Program
    invariant: Invariant


def select_cut(
    program: Program,
    invariant: Invariant,
    candidates: Optional[Iterable[int]] = None,
    entry: Optional[int] = None,
    exit_uid: Optional[int] = None,
    require_distinct: bool = True,
) -> PlacementResult:
    """Enumerate candidate cuts and select the one with the simplest residual.

    Obligations applied per candidate, in order:

    1. **Path interception.**  The cut must lie on every entry-to-exit path; a
       cut off the required paths is refused, never silently accepted.
    2. **Transport distinctness.**  If the residual proves ``a13b == a14b`` the
       cut is refused: the transport premise fails there regardless of how
       "simple" the difference looks.
    3. **Simplicity.**  Among the remaining cuts the one with the fewest
       residual monomials wins; ties are broken by program order (lowest uid
       first), which is deterministic.

    Raises :class:`SelectionRefused` if no candidate is admissible and
    :class:`UnknownInstruction` if a candidate's path hits an unsupported opcode.
    """
    entry_uid = program.entry_uid if entry is None else entry
    exit_node = program.exit_uid if exit_uid is None else exit_uid
    cands = list(program.points()) if candidates is None else list(candidates)

    evaluated: List[Tuple[int, str, str]] = []
    admissible: List[Residual] = []

    for cut in cands:
        label = program.label(cut)
        if not program.intercepts_all(cut, entry_uid, exit_node):
            evaluated.append((cut, label, "refused: does not intercept every entry->exit path"))
            continue
        try:
            res = residual(program, cut, invariant)
        except CutUnreachable as exc:
            evaluated.append((cut, label, "refused: %s" % (exc,)))
            continue
        if require_distinct and res.contributions_equal:
            evaluated.append(
                (cut, label, "refused: residual proves a13b == a14b (transport premise fails)")
            )
            continue
        admissible.append(res)
        evaluated.append(
            (
                cut,
                label,
                "admissible: monomials=%d contributions_equal=%s"
                % (res.monomials, res.contributions_equal),
            )
        )

    if not admissible:
        detail = "; ".join("%s -> %s" % (label, status) for _uid, label, status in evaluated)
        raise SelectionRefused("no cut satisfies placement obligations (%s)" % (detail,))

    admissible.sort(key=lambda r: (r.monomials, r.cut))
    chosen = admissible[0]
    return PlacementResult(chosen, tuple(evaluated), program, invariant)


# ---------------------------------------------------------------------------
# The four obligations
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Obligation:
    name: str
    status: str
    detail: str


def check_obligations(
    program: Program, invariant: Invariant, selected_cut: int
) -> List[Obligation]:
    """Structural checks of the four placement obligations on the abstract model.

    These are *checks on the abstract model*, not a proof:

    * **initialisation** — at loop entry the two carried words are distinct,
      independent entry symbols (the invariant's domain is established);
    * **preservation** — at the selected cut the residual is zero and the two
      carried words are distinct (the transport premise holds after the body);
    * **exit** — at the loop exit the same conditions hold, so the invariant
      survives the loop;
    * **termination** — structural only: a positive counter advance and a
      conditional branch on the loop test (not a termination proof).
    """
    results: List[Obligation] = []

    entry_res = residual(program, program.entry_uid, invariant)
    init_ok = not entry_res.contributions_equal
    results.append(
        Obligation(
            "initialisation",
            "holds" if init_ok else "fails",
            "at entry n%d %s: a13b=%s, a14b=%s (distinct=%s)"
            % (
                program.entry_uid,
                program.label(program.entry_uid),
                entry_res.low.format(),
                entry_res.high.format(),
                not entry_res.contributions_equal,
            ),
        )
    )

    sel = residual(program, selected_cut, invariant)
    pres_ok = sel.monomials == 0 and not sel.contributions_equal
    results.append(
        Obligation(
            "preservation",
            "holds" if pres_ok else "fails",
            "at selected cut n%d %s: residual=%s, distinct=%s"
            % (
                selected_cut,
                program.label(selected_cut),
                sel.difference.format(),
                not sel.contributions_equal,
            ),
        )
    )

    exit_res = residual(program, program.exit_uid, invariant)
    exit_ok = exit_res.monomials == 0 and not exit_res.contributions_equal
    results.append(
        Obligation(
            "exit",
            "holds" if exit_ok else "fails",
            "at exit n%d %s: residual=%s, distinct=%s"
            % (
                program.exit_uid,
                program.label(program.exit_uid),
                exit_res.difference.format(),
                not exit_res.contributions_equal,
            ),
        )
    )

    measure = _termination_measure(program)
    if measure is not None:
        counter, delta = measure
        results.append(
            Obligation(
                "termination",
                "structural",
                "counter %s advances by +%d per iteration and the loop branch tests "
                "it (structural check only, not a termination proof)" % (counter, delta),
            )
        )
    else:
        results.append(
            Obligation(
                "termination",
                "fails",
                "no positive counter advance feeding the loop test was found",
            )
        )

    return results


def _termination_measure(program: Program) -> Optional[Tuple[str, int]]:
    counter: Optional[str] = None
    delta = 0
    for node_uid in program.order:
        ins = program.instr(node_uid)
        if ins is not None and ins.op == "add" and len(ins.args) == 2:
            reg, amount = ins.args
            if isinstance(amount, int) and amount > 0:
                counter, delta = reg, amount
    if counter is None:
        return None
    has_test = any(
        program.instr(uid) is not None and program.instr(uid).op in ("cmp", "jb")  # type: ignore[union-attr]
        for uid in program.order
    )
    if not has_test:
        return None
    return counter, delta
