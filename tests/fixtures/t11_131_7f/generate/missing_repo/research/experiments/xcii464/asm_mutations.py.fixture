#!/usr/bin/env python3
"""Conservative assembly mutation helpers for XCII.464.

The inputs are the *preprocessed* s2n-bignum assembly (plain Intel syntax, no
GNU cpp directives).  The module:

* parses instruction lines and models register / flag / memory effects,
* decides pairwise independence conservatively,
* enumerates sound schedule reorderings (adjacent swaps and small window
  moves) within runs of instructions bounded by labels, directives and
  control-flow,
* finds ``xor r,r`` <-> ``mov r,0`` and ``lea`` -> ``mov``/``add`` substitution
  sites, guarded by a forward ``flags dead before read`` scan.

Nothing here weakens the checks: an operation is emitted only when the
conservative test says it is safe.
"""

import random
import re

ALL_FLAGS = frozenset({"CF", "PF", "AF", "ZF", "SF", "OF"})

REGS64 = (
    "rax rbx rcx rdx rsi rdi rbp rsp r8 r9 r10 r11 r12 r13 r14 r15".split()
)
REG_RE = re.compile(r"\b(" + "|".join(sorted(REGS64, key=len, reverse=True)) + r")\b")

# Traditional 32/16/8-bit aliases, in case the source ever uses them.
ALIASES = {
    "eax": "rax", "ax": "rax", "al": "rax", "ah": "rax",
    "ebx": "rbx", "bx": "rbx", "bl": "rbx", "bh": "rbx",
    "ecx": "rcx", "cx": "rcx", "cl": "rcx", "ch": "rcx",
    "edx": "rdx", "dx": "rdx", "dl": "rdx", "dh": "rdx",
    "esi": "rsi", "si": "rsi", "sil": "rsi",
    "edi": "rdi", "di": "rdi", "dil": "rdi",
    "ebp": "rbp", "bp": "rbp", "bpl": "rbp",
    "esp": "rsp", "sp": "rsp", "spl": "rsp",
    "r8d": "r8", "r8w": "r8", "r8b": "r8",
    "r9d": "r9", "r9w": "r9", "r9b": "r9",
    "r10d": "r10", "r10w": "r10", "r10b": "r10",
    "r11d": "r11", "r11w": "r11", "r11b": "r11",
    "r12d": "r12", "r12w": "r12", "r12b": "r12",
    "r13d": "r13", "r13w": "r13", "r13b": "r13",
    "r14d": "r14", "r14w": "r14", "r14b": "r14",
    "r15d": "r15", "r15w": "r15", "r15b": "r15",
}

# Mnemonics that overwrite every arithmetic flag with a defined value.
FULL_FLAG_WRITERS = frozenset(
    {"add", "sub", "adc", "sbb", "cmp", "test", "xor", "and", "or", "neg"}
)

CC_FLAGS = {
    "o": {"OF"}, "no": {"OF"},
    "b": {"CF"}, "c": {"CF"}, "nae": {"CF"},
    "ae": {"CF"}, "nb": {"CF"}, "nc": {"CF"},
    "e": {"ZF"}, "z": {"ZF"},
    "ne": {"ZF"}, "nz": {"ZF"},
    "be": {"CF", "ZF"}, "na": {"CF", "ZF"},
    "a": {"CF", "ZF"}, "nbe": {"CF", "ZF"},
    "s": {"SF"}, "ns": {"SF"},
    "l": {"SF", "OF"}, "nge": {"SF", "OF"},
    "ge": {"SF", "OF"}, "nl": {"SF", "OF"},
    "le": {"SF", "OF", "ZF"}, "ng": {"SF", "OF", "ZF"},
    "g": {"SF", "OF", "ZF"}, "nle": {"SF", "OF", "ZF"},
    "p": {"PF"}, "pe": {"PF"},
    "np": {"PF"}, "po": {"PF"},
}


def _regs(text):
    found = set()
    for token in REG_RE.findall(text):
        found.add(token)
    for token in re.findall(r"\b([a-z][a-z0-9]{1,3})\b", text.lower()):
        if token in ALIASES:
            found.add(ALIASES[token])
    return found


def _is_control(mnem):
    return mnem.startswith("j") or mnem in {"call", "ret", "retq", "loop"}


def _flags_read(mnem):
    if mnem.startswith("cmov"):
        return set(CC_FLAGS.get(mnem[4:], ALL_FLAGS))
    if mnem.startswith("j") and mnem not in {"jmp"}:
        return set(CC_FLAGS.get(mnem[1:], ALL_FLAGS))
    if mnem in {"adc", "sbb", "rcl", "rcr"}:
        return {"CF"}
    if mnem in {"loope", "loopne", "loopz", "loopnz"}:
        return {"ZF"}
    return set()


def _flags_written(mnem):
    if mnem in FULL_FLAG_WRITERS:
        return set(ALL_FLAGS)
    if mnem in {"inc", "dec"}:
        return set(ALL_FLAGS) - {"CF"}
    if mnem in {"mul", "imul"}:
        # CF/OF are defined; the rest are architecturally undefined.  Treat as
        # writing all flags for dependence, conservatively.
        return set(ALL_FLAGS)
    if mnem in {"shl", "sal", "shr", "sar", "rol", "ror", "rcl", "rcr"}:
        return set(ALL_FLAGS)
    return set()


def _split_operands(rest):
    out, depth, cur = [], 0, ""
    for ch in rest:
        if ch in "[(":
            depth += 1
        elif ch in "])":
            depth -= 1
        if ch == "," and depth == 0:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
    if cur.strip():
        out.append(cur.strip())
    return out


def _mem_parts(operand):
    """Return (base, index, scale, disp) for a memory operand, else None."""
    m = re.search(r"\[([^\]]*)\]", operand)
    if not m:
        return None
    inner = m.group(1).replace(" ", "")
    base = index = None
    scale = 1
    disp = 0
    for token in re.findall(r"[+-]?[^+-]+", inner):
        if not token:
            continue
        sign = -1 if token.startswith("-") else 1
        body = token.lstrip("+-")
        if "*" in body:
            a, b = body.split("*", 1)
            if a.isdigit():
                scale = sign * int(a)
                index = b
            elif b.isdigit():
                scale = sign * int(b)
                index = a
            else:
                return None
        elif REG_RE.fullmatch(body) or body.lower() in ALIASES:
            reg = ALIASES.get(body.lower(), body)
            if base is None:
                base = reg
            elif index is None:
                index = reg
            else:
                return None
        elif re.fullmatch(r"0x[0-9a-fA-F]+|\d+", body):
            disp += sign * int(body, 0)
        else:
            return None
    return base, index, scale, disp


def analyze(text):
    """Analyze one plain instruction line; return a dict or a fixed marker."""
    stripped = text.strip()
    if not stripped or stripped.startswith("#") or stripped.startswith("//"):
        return {"kind": "fixed", "text": text}
    if stripped.startswith("."):
        return {"kind": "fixed", "text": text}
    if stripped.endswith(":") and ":" not in stripped[:-1]:
        return {"kind": "fixed", "text": text}
    if ";" in stripped:
        # CFI bundles such as `push rbx ; .cfi_adjust_cfa_offset 8`.
        return {"kind": "fixed", "text": text}
    parts = stripped.split(None, 1)
    mnem = parts[0].lower()
    operands = _split_operands(parts[1]) if len(parts) > 1 else []

    info = {
        "kind": "instr",
        "text": text,
        "mnem": mnem,
        "operands": operands,
        "reads": set(),
        "writes": set(),
        "reads_flags": _flags_read(mnem),
        "writes_flags": _flags_written(mnem),
        "mem_read": False,
        "mem_write": False,
        "control": _is_control(mnem),
    }

    def read(op):
        info["reads"] |= _regs(op)
        if "[" in op:
            info["mem_read"] = True

    def write(op):
        info["writes"] |= _regs(op)
        if "[" in op:
            info["mem_write"] = True

    if mnem in {"mov", "movabs"}:
        if len(operands) >= 2:
            write(operands[0])
            read(operands[1])
    elif mnem in {"add", "sub", "adc", "sbb", "and", "or", "xor"}:
        if len(operands) >= 2:
            read(operands[0])
            write(operands[0])
            read(operands[1])
    elif mnem in {"cmp", "test"}:
        for op in operands[:2]:
            read(op)
    elif mnem in {"inc", "dec", "neg", "not"}:
        if operands:
            read(operands[0])
            write(operands[0])
    elif mnem == "lea":
        if len(operands) >= 2:
            write(operands[0])
            read(operands[1])
            # LEA computes an address; it does not access memory.
            info["mem_read"] = False
            info["mem_write"] = False
    elif mnem in {"mul", "imul"}:
        info["reads"].add("rax")
        info["writes"].add("rax")
        info["writes"].add("rdx")
        for op in operands[-1:]:
            read(op)
    elif mnem == "push":
        for op in operands[:1]:
            read(op)
        info["reads"].add("rsp")
        info["writes"].add("rsp")
        info["mem_write"] = True
    elif mnem == "pop":
        for op in operands[:1]:
            write(op)
        info["reads"].add("rsp")
        info["writes"].add("rsp")
        info["mem_read"] = True
    elif mnem.startswith("cmov"):
        if len(operands) >= 2:
            read(operands[0])
            write(operands[0])
            read(operands[1])
    elif mnem in {"call", "ret", "retq", "loop"} or mnem.startswith("j"):
        info["control"] = True
        info["reads"].add("rsp")
        info["writes"].add("rsp")
        if mnem in {"call"}:
            info["mem_write"] = True
        if mnem in {"ret", "retq"}:
            info["mem_read"] = True
    elif mnem in {"shl", "sal", "shr", "sar", "rol", "ror", "rcl", "rcr"}:
        if operands:
            read(operands[0])
            write(operands[0])
        if len(operands) >= 2:
            read(operands[1])
    else:
        # Unknown instruction: refuse to reorder or substitute it.
        info["control"] = True
    return info


def clean_preprocessed(text):
    """Drop GNU cpp line markers and blank lines; neither affects the object."""
    kept = [
        line
        for line in text.splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ]
    return "\n".join(kept) + "\n"


def parse(text):
    return [analyze(line) for line in text.splitlines()]


def independent(a, b):
    if a["kind"] != "instr" or b["kind"] != "instr":
        return False
    if a["control"] or b["control"]:
        return False
    if a["writes"] & (b["reads"] | b["writes"]):
        return False
    if b["writes"] & a["reads"]:
        return False
    if a["writes_flags"] & (b["reads_flags"] | b["writes_flags"]):
        return False
    if b["writes_flags"] & a["reads_flags"]:
        return False
    if a["mem_write"] and (b["mem_read"] or b["mem_write"]):
        return False
    if b["mem_write"] and (a["mem_read"] or a["mem_write"]):
        return False
    return True


def _runs(items):
    """Yield (start, end) index ranges of contiguous reorderable instructions."""
    start = None
    for i, item in enumerate(items):
        ok = item["kind"] == "instr" and not item["control"]
        if ok and start is None:
            start = i
        elif not ok and start is not None:
            yield start, i
            start = None
    if start is not None:
        yield start, len(items)


def safe_moves(items, window=3):
    """Enumerate sound (run_start, run_len, i, j) moves on the current items."""
    moves = []
    for start, end in _runs(items):
        run = items[start:end]
        n = len(run)
        for i in range(n):
            for j in range(i + 1, min(n, i + window + 1)):
                if all(independent(run[i], run[k]) for k in range(i + 1, j + 1)):
                    moves.append((start, n, i, j))
            for j in range(max(0, i - window), i):
                if all(independent(run[i], run[k]) for k in range(j, i)):
                    moves.append((start, n, i, j))
    return moves


def apply_move(items, move):
    start, n, i, j = move
    run = items[start:start + n]
    item = run.pop(i)
    run.insert(j, item)
    return items[:start] + run + items[start + n:]


def render(items):
    return "\n".join(item["text"] for item in items) + "\n"


def deadness_ok(items, after_index):
    """True if no flag is read before a full flag writer, after ``after_index``."""
    for item in items[after_index:]:
        if item["kind"] != "instr":
            continue
        if item["control"]:
            return False
        if item["reads_flags"]:
            return False
        if item["mnem"] in FULL_FLAG_WRITERS:
            return True
    return False


def _indent(text):
    return text[: len(text) - len(text.lstrip())]


def substitution_sites(items):
    """Return the conservatively safe substitution sites on ``items``."""
    sites = []
    for index, item in enumerate(items):
        if item["kind"] != "instr" or item["control"]:
            continue
        mnem = item["mnem"]
        ops = item["operands"]
        indent = _indent(item["text"])
        if mnem == "xor" and len(ops) == 2:
            a, b = [o.strip().lower() for o in ops]
            if a == b and REG_RE.fullmatch(a) and a != "rsp":
                reg = ALIASES.get(a, a)
                if deadness_ok(items, index + 1):
                    sites.append({
                        "id": f"xor_to_mov:{index}",
                        "kind": "xor_to_mov",
                        "index": index,
                        "original": item["text"],
                        "replacement": [f"{indent}mov {reg}, 0"],
                        "reg": reg,
                    })
        elif mnem == "mov" and len(ops) == 2:
            dst = ops[0].strip().lower()
            src = ops[1].strip()
            if REG_RE.fullmatch(dst) and re.fullmatch(r"0|0x0", src.strip()) and dst != "rsp":
                reg = ALIASES.get(dst, dst)
                if deadness_ok(items, index + 1):
                    sites.append({
                        "id": f"mov_to_xor:{index}",
                        "kind": "mov_to_xor",
                        "index": index,
                        "original": item["text"],
                        "replacement": [f"{indent}xor {reg}, {reg}"],
                        "reg": reg,
                    })
        elif mnem == "lea" and len(ops) == 2:
            dst = ops[0].strip().lower()
            mem = _mem_parts(ops[1])
            if not REG_RE.fullmatch(dst) or mem is None:
                continue
            dst = ALIASES.get(dst, dst)
            base, mem_index, scale, disp = mem
            if dst in {"rsp", base, mem_index}:
                continue
            if scale not in {1, 2, 4, 8} or scale <= 0 or mem_index is None:
                continue
            replacement = [f"{indent}mov {dst}, {mem_index}"]
            for _ in range(scale.bit_length() - 1):
                replacement.append(f"{indent}add {dst}, {dst}")
            if base is not None:
                replacement.append(f"{indent}add {dst}, {base}")
            if disp:
                replacement.append(f"{indent}add {dst}, {disp}")
            if deadness_ok(items, index + 1):
                sites.append({
                    "id": f"lea_to_movadd:{index}",
                    "kind": "lea_to_movadd",
                    "index": index,
                    "original": item["text"],
                    "replacement": replacement,
                    "dest": dst,
                    "base": base,
                    "index_reg": mem_index,
                    "scale": scale,
                    "disp": disp,
                })
    return sites


def apply_substitutions(items, chosen):
    """Apply chosen sites, tagging replacement items with their site id."""
    by_index = {site["index"]: site for site in chosen}
    out = []
    for index, item in enumerate(items):
        site = by_index.get(index)
        if site is None:
            out.append(item)
        else:
            for line in site["replacement"]:
                new = analyze(line)
                new["site"] = site["id"]
                out.append(new)
    return out


def substitutions_still_safe(items, chosen):
    """Re-check each substituted site's forward flag deadness in the result."""
    # Find the last item tagged with each site.
    last = {}
    for index, item in enumerate(items):
        tag = item.get("site")
        if tag:
            last[tag] = index
    for site in chosen:
        if last.get(site["id"]) is None:
            return False, site["id"]
        if not deadness_ok(items, last[site["id"]] + 1):
            return False, site["id"]
    return True, None


def site_metadata(site):
    """A small JSON-safe description of a substitution site."""
    meta = {
        "id": site["id"],
        "kind": site["kind"],
        "index": site["index"],
        "original": site["original"].strip(),
        "replacement": [line.strip() for line in site["replacement"]],
    }
    for key in ("reg", "dest", "base", "index_reg", "scale", "disp"):
        if key in site:
            meta[key] = site[key]
    return meta


def generate_reorders(items, seed, n_target, window=3):
    """Yield deterministic, sound schedules as {"source", "meta"} dicts.

    The first candidates are single moves on the base; if more are needed, a
    seeded random walk composes moves, re-checking independence on the current
    state before each application.
    """
    base_text = render(items)
    seen = {base_text}
    out = []

    level1 = []
    for move in safe_moves(items, window):
        start, n, i, j = move
        run = items[start:start + n]
        text = render(apply_move(items, move))
        if text in seen:
            continue
        seen.add(text)
        level1.append({
            "source": text,
            "meta": {
                "kind": "single",
                "operations": [{
                    "run_start": start,
                    "from": i,
                    "to": j,
                    "instruction": run[i]["text"].strip(),
                }],
            },
        })
    random.Random(seed).shuffle(level1)
    out.extend(level1)
    if len(out) >= n_target:
        return out

    rng = random.Random(seed ^ 0x9E3779B9)
    current = list(items)
    history = []
    attempts = 0
    while len(out) < n_target and attempts < 50000:
        attempts += 1
        moves = safe_moves(current, window)
        if not moves:
            current = list(items)
            history = []
            continue
        move = rng.choice(moves)
        start, n, i, j = move
        run = current[start:start + n]
        instruction = run[i]["text"].strip()
        current = apply_move(current, move)
        history = history + [{
            "run_start": start,
            "from": i,
            "to": j,
            "instruction": instruction,
        }]
        text = render(current)
        if text in seen:
            continue
        seen.add(text)
        out.append({
            "source": text,
            "meta": {"kind": "walk", "operations": list(history)},
        })
        if rng.random() < 0.10:
            current = list(items)
            history = []
    return out


def generate_substitutions(items, seed, n_target):
    """Yield deterministic safe substitution variants as {"source", "meta"}."""
    sites = substitution_sites(items)
    candidates = []
    for mask in range(1, 1 << len(sites)):
        chosen = [sites[k] for k in range(len(sites)) if mask & (1 << k)]
        candidate = apply_substitutions(items, chosen)
        ok, _bad = substitutions_still_safe(candidate, chosen)
        if not ok:
            continue
        candidates.append({
            "source": render(candidate),
            "meta": {
                "kind": "substitution",
                "mask": mask,
                "sites": [site_metadata(site) for site in chosen],
                "kinds": [site["kind"] for site in chosen],
            },
        })
    random.Random(seed).shuffle(candidates)
    return candidates
