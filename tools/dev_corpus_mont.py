#!/usr/bin/env python3
"""Private synthesised Montgomery-reduction development corpus (T11.99.6, first half).

For each limb count ``n`` in ``4..9`` this script writes an AArch64 routine in
the *p256k1-style multiplier fold* coding style.  The routine maps one reduced
input ``a < p`` to ``z = a * 2^(-64 n) MOD p`` for an odd modulus

    p_n = 2^(64 n) - C_n ,      C_n = 0x100000000 + (2 n + 1)   (odd, small).

Because ``p_n = -C_n (mod 2^64)`` the Montgomery multiplier is
``m_n = C_n^(-1) (mod 2^64) = -p_n^(-1) (mod 2^64)``.  ``R = 2^(64 n)`` is a
power of two and ``p_n`` is odd, so ``gcd(R, p_n) = 1`` and ``R`` is invertible.

The instruction pattern is the exact generalisation of the shipped
``arm/secp256k1/bignum_demont_p256k1.S`` fold: one ``mul``/``umulh`` pair per
limb (the ``mul`` destination feeding a later ``umulh``), a subtract/borrow
chain across the limbs, and a terminal zero-subtract/``sbc`` chain.  The
constructor's ``decode_mont_multiplier_fold`` recognises precisely that shape.

The script is deterministic and uses only the Python standard library.  The
default invocation writes the ``.S`` sources, the HOL queries, the modulus
manifest and the ``dev_moduli.ml`` definition file.  ``--assemble`` additionally
runs ``clang --target=aarch64-linux-gnu -c`` and ``llvm-objdump -d`` and records
each object's sha256, instruction count and mnemonic histogram in the manifest.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

MASK64 = (1 << 64) - 1
WIDTHS = (4, 5, 6, 7, 8, 9)
# T11.100.1: special-form Montgomery moduli of the p384 shape.  Each is
#   p = 2^(64n) - (2^32 + ...) - 1
# i.e. a big power of two minus a *fixed* sparse shift pattern and one.  The
# shift terms make `u*p` expand into shifted copies of `u` (the atoms the
# certificate finder adds); the `-1` and the `-2^32` keep the modulus odd and
# `p == 2^32 - 1 (mod 2^64)`, so the same single-word multiplier fold applies.
SPECIAL_VARIANTS = {
    # C = 2^32 + 1 :  p = 2^(64n) - 2^32 - 1
    "s32": (1 << 32) + 1,
    # C = 2^32 + 2^15 + 1 :  p = 2^(64n) - 2^32 - 2^15 - 1
    "s15": (1 << 32) + (1 << 15) + 1,
}
SPECIAL_WIDTHS_BASE = WIDTHS
SPECIAL_WIDTHS = (5, 6, 7)  # a few widths for the special-form family
HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "research" / "dev-corpus" / "mont"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def modulus_constants(n: int) -> dict:
    """The modulus family and its Montgomery constants for limb count ``n``."""
    C = 0x100000000 + (2 * n + 1)
    if C % 2 != 1:
        raise SystemExit("internal: C must be odd")
    p = (1 << (64 * n)) - C
    m = pow(C, -1, 1 << 64)  # C^(-1) mod 2^64 = -p^(-1) mod 2^64
    if (C * m) & MASK64 != 1:
        raise SystemExit("internal: m*C != 1 mod 2^64")
    if (p * m) & MASK64 != MASK64:
        raise SystemExit("internal: p*m != -1 mod 2^64")
    R = 1 << (64 * n)
    if p % 2 != 1:
        raise SystemExit("internal: modulus must be odd")
    return {
        "n": n,
        "name": f"p_dev_n{n}",
        "modulus": p,
        "C": C,
        "small_C": 2 * n + 1,
        "m": m,
        "R": R,
    }


def special_modulus_constants(n: int, tag: str) -> dict:
    """A special-form modulus ``p = 2^(64n) - C`` with C a sparse shift sum.

    ``C`` is the p384-shaped ``2^32 + (sparse) + 1``; ``small_C = C - 2^32`` so
    the existing ``mov``/``orr`` constant idiom builds ``C`` exactly.  ``p`` is
    odd, ``p == 2^32 - 1 (mod 2^64)``, and ``m = C^(-1) (mod 2^64)``.
    """
    C = SPECIAL_VARIANTS[tag]
    small_C = C - (1 << 32)
    p = (1 << (64 * n)) - C
    m = pow(C, -1, 1 << 64)
    if p % 2 != 1:
        raise SystemExit("internal: special modulus must be odd")
    if (C * m) & MASK64 != 1 or (p * m) & MASK64 != MASK64:
        raise SystemExit("internal: special Montgomery constants inconsistent")
    return {
        "n": n,
        "name": f"p_dev_sf{tag}_n{n}",
        "modulus": p,
        "C": C,
        "small_C": small_C,
        "m": m,
        "R": 1 << (64 * n),
        "variant": tag,
    }


def build_instructions(n: int, m: int, small_C: int):
    """Return the ordered instruction list (mnemonic, operands, note)."""

    def d(i: int) -> str:
        return f"x{2 + i}"

    t = f"x{n + 2}"
    w = f"x{n + 3}"
    c = f"x{n + 4}"

    ins = []

    def emit(mnemonic: str, operands: str, note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    # Load the n input limbs, low word first (x1 is the input pointer, x0 z).
    i = 0
    while i + 1 < n:
        off = 8 * i
        mem = "[x1]" if off == 0 else f"[x1, #0x{off:x}]"
        emit("ldp", f"{d(i)}, {d(i + 1)}, {mem}", "input limbs")
        i += 2
    if i < n:
        off = 8 * i
        emit("ldr", f"{d(i)}, [x1, #0x{off:x}]", "input limb (odd width)")

    # m = C^(-1) mod 2^64 via movz + three movk (the shipped constant idiom).
    chunks = [(m >> (16 * k)) & 0xFFFF for k in range(4)]
    emit("movz", f"{w}, #0x{chunks[0]:x}", "w = m = -p^-1 mod 2^64")
    for k in range(1, 4):
        emit("movk", f"{w}, #0x{chunks[k]:x}, lsl #{16 * k}")
    # C = 0x100000000 + small_C, exactly the p256k1 mov/orr idiom.
    emit("mov", f"{c}, #0x{small_C:x}", "c = C = 2^64n - p")
    emit("orr", f"{c}, {c}, #0x100000000")

    # Per-limb multiplier fold: u_i = w*d_i, subtract high(u_i*C), carry the borrow.
    for i in range(n - 1):
        emit("mul", f"{d(i)}, {w}, {d(i)}", f"u_{i} = m*d_{i}")
        emit("umulh", f"{t}, {d(i)}, {c}", f"high(u_{i}*C)")
        op = "subs" if i == 0 else "sbcs"
        emit(op, f"{d(i + 1)}, {d(i + 1)}, {t}")
    emit("mul", f"{d(n - 1)}, {w}, {d(n - 1)}", f"u_{n - 1} = m*d_{n - 1}")
    emit("umulh", f"{t}, {d(n - 1)}, {c}", f"high(u_{n - 1}*C)")
    emit("sbcs", f"{d(0)}, {d(0)}, {t}", "fold the last high word into u_0")
    for j in range(1, n - 1):
        emit("sbcs", f"{d(j)}, {d(j)}, xzr")
    emit("sbc", f"{d(n - 1)}, {d(n - 1)}, xzr")

    # Store the n result limbs (x0 is the output pointer).
    i = 0
    while i + 1 < n:
        off = 8 * i
        mem = "[x0]" if off == 0 else f"[x0, #0x{off:x}]"
        emit("stp", f"{d(i)}, {d(i + 1)}, {mem}", "result limbs")
        i += 2
    if i < n:
        off = 8 * i
        emit("str", f"{d(i)}, [x0, #0x{off:x}]", "result limb (odd width)")

    emit("ret", "")
    return ins


def render_assembly(spec: dict, ins) -> str:
    n = spec["n"]
    lines = []
    lines.append("// Private synthesised Montgomery reduction development corpus.")
    lines.append("// T11.99.6: generated by tools/dev_corpus_mont.py (do not edit by hand).")
    lines.append("//")
    lines.append(f"// z[0..{n-1}] := a * 2^(-{64 * n}) MOD {spec['name']}")
    lines.append(f"// with {spec['name']} = 2^{64 * n} - 0x{spec['C']:x},")
    lines.append(f"// C = 0x{spec['C']:x} (odd), m = C^-1 MOD 2^64 = 0x{spec['m']:x}.")
    lines.append("//")
    lines.append("// ABI: x0 = z, x1 = a.  p256k1-style multiplier fold, one")
    lines.append("// mul/umulh pair per limb.")
    lines.append("")
    lines.append(".text")
    lines.append(".balign 4")
    lines.append(f".globl bignum_demont_dev_n{n}")
    lines.append(f".type bignum_demont_dev_n{n}, %function")
    lines.append(f"bignum_demont_dev_n{n}:")
    for mnemonic, operands, note in ins:
        text = f"\t{mnemonic}"
        if operands:
            text += f"\t{operands}"
        if note:
            text += f"\t// {note}"
        lines.append(text)
    lines.append(f".size bignum_demont_dev_n{n}, .-bignum_demont_dev_n{n}")
    lines.append("")
    lines.append('.section .note.GNU-stack,"",%progbits')
    lines.append("")
    return "\n".join(lines)


def render_query(spec: dict, executed: int) -> str:
    n = spec["n"]
    span = 4 * (executed + 1)  # executed fold plus the terminal ret
    exit_off = 4 * executed
    regs = "; ".join(f"X{2 + i}" for i in range(n + 3))  # X2 .. X(n+4)
    return (
        f"`!z x a pc.\n"
        f"        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n"
        f"        ==> ensures arm\n"
        f"             (\\s. aligned_bytes_loaded s (word pc) bignum_demont_dev_n{n}_mc /\\\n"
        f"                  read PC s = word pc /\\\n"
        f"                  C_ARGUMENTS [z; x] s /\\\n"
        f"                  bignum_from_memory (x,{n}) s = a)\n"
        f"             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n"
        f"                  (a < {spec['name']}\n"
        f"                   ==> bignum_from_memory (z,{n}) s =\n"
        f"                       (inverse_mod {spec['name']} (2 EXP {64 * n}) * a) MOD {spec['name']}))\n"
        f"             (MAYCHANGE [PC; {regs}] ,,\n"
        f"              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n"
        f"              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n"
    )


def render_dev_moduli(specs) -> str:
    lines = [
        "(* T11.99.6 private development-corpus modulus constants.",
        "   Generated by tools/dev_corpus_mont.py.  Each is an odd modulus",
        "   p = 2^(64n) - C, so R = 2^(64n) is invertible modulo p. *)",
        "open Hol_lib;;",
        "",
    ]
    for spec in specs:
        lines.append(
            f"let {spec['name']} = new_definition `{spec['name']} = {spec['modulus']}`;;"
        )
    lines.append("")
    return "\n".join(lines)


def disassemble(obj: Path):
    out = subprocess.run(
        ["llvm-objdump", "-d", str(obj)],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    instructions = []
    mnemonic_re = re.compile(
        r"^\s*[0-9a-f]+:\s+[0-9a-f]+\s+([a-z][a-z0-9.]*)\s*(.*?)(?:\s*//\s*=.*)?$"
    )
    for line in out.splitlines():
        m = mnemonic_re.match(line)
        if m:
            instructions.append((m.group(1), m.group(2).strip()))
    return instructions


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "--assemble",
        action="store_true",
        help="run clang and llvm-objdump, recording object digests and counts",
    )
    ap.add_argument(
        "--selfcheck",
        action="store_true",
        help="interpret each assembled object and verify z = a*R^-1 MOD p numerically",
    )
    ap.add_argument(
        "--trials",
        type=int,
        default=5000,
        help="random inputs per width for --selfcheck (default 5000)",
    )
    ap.add_argument(
        "--out",
        default=str(OUT),
        help="output directory (default: research/dev-corpus/mont)",
    )
    args = ap.parse_args(argv)

    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)

    base_specs = [modulus_constants(n) for n in SPECIAL_WIDTHS_BASE]
    special_specs = [
        special_modulus_constants(n, tag)
        for tag in SPECIAL_VARIANTS
        for n in SPECIAL_WIDTHS
    ]
    manifest = {
        "task": "T11.99.6 (first half) + T11.100.1 special-form extension",
        "scheme": "p256k1-style multiplier fold, one mul/umulh pair per limb",
        "modulus_family": "p_n = 2^(64n) - C_n, C_n = 0x100000000 + (2n+1) (odd)",
        "special_form_family": (
            "p_sf = 2^(64n) - C_sf, C_sf in {2^32+1, 2^32+2^24+1} "
            "(p384-shape sparse shift minus one; p_sf == 2^32-1 mod 2^64)"
        ),
        "montgomery_multiplier": "m_n = C_n^(-1) mod 2^64 = -p_n^(-1) mod 2^64",
        "factor": "R_n = 2^(64n); gcd(R_n, p_n) = 1 because p_n is odd",
        "widths": [],
        "special_form": [],
    }

    for spec in base_specs:
        entry = emit_spec(spec, out_dir, args.assemble, prefix="bignum_demont_dev",
                          query_prefix="query_dev")
        manifest["widths"].append(entry)
    for spec in special_specs:
        tag = spec["variant"]
        entry = emit_spec(spec, out_dir, args.assemble,
                          prefix=f"bignum_demont_sf{tag}",
                          query_prefix=f"query_sf{tag}")
        manifest["special_form"].append(entry)

    (out_dir / "dev_moduli.ml").write_text(render_dev_moduli(base_specs + special_specs))
    manifest_path = out_dir / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")

    # A compact, deterministic table for the receipt.
    print("n  modulus              C            m                  instr  exec  exit  span")
    for e in manifest["widths"] + manifest["special_form"]:
        print(
            "%d  %-20s 0x%-10x 0x%016x  %5d  %4d  0x%02x  0x%02x"
            % (
                e["n"],
                e["modulus_name"],
                e["C_decimal"],
                e["m_decimal"],
                e["instructions_total"],
                e["executed"],
                e["exit_offset"],
                e["code_span"],
            )
        )
    print(f"wrote {manifest_path}")
    if args.selfcheck:
        return selfcheck(base_specs + special_specs, out_dir, args.trials)
    return 0


def emit_spec(spec: dict, out_dir: Path, assemble: bool, prefix: str, query_prefix: str) -> dict:
    """Write one routine's source/query/manifest entry (optionally assembling)."""
    n = spec["n"]
    ins = build_instructions(n, spec["m"], spec["small_C"])
    executed = len(ins) - 1  # the final `ret` is the stop boundary
    assert ins[-1][0] == "ret"

    source = render_assembly(spec, ins)
    s_path = out_dir / f"{prefix}_n{n}.S"
    s_path.write_text(source)

    query = render_query(spec, executed)
    q_path = out_dir / f"{query_prefix}_n{n}.txt"
    q_path.write_text(query)

    theorem_suffix = spec["name"].upper()
    entry = {
        "n": n,
        "modulus_name": spec["name"],
        "modulus_decimal": str(spec["modulus"]),
        "modulus_hex": "0x%x" % spec["modulus"],
        "C_decimal": spec["C"],
        "C_hex": "0x%x" % spec["C"],
        "m_decimal": spec["m"],
        "m_hex": "0x%x" % spec["m"],
        "R_decimal": str(spec["R"]),
        "R_hex": "0x%x" % spec["R"],
        "odd_modulus": spec["modulus"] % 2 == 1,
        "m_times_C_mod_2_64": (spec["m"] * spec["C"]) & MASK64,
        "p_times_m_mod_2_64": (spec["modulus"] * spec["m"]) & MASK64,
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "theorem": f"{theorem_suffix}_CORRECT",
        "mc_name": f"{prefix}_n{n}_mc",
        "exec_name": f"{theorem_suffix}_EXEC",
        "instructions_total": len(ins),
        "executed": executed,
        "exit_offset": 4 * executed,
        "code_span": 4 * (executed + 1),
        "source_instruction_histogram": histogram(m for m, _, _ in ins),
    }
    if "variant" in spec:
        entry["variant"] = spec["variant"]

    if assemble:
        o_path = out_dir / f"{prefix}_n{n}.o"
        subprocess.run(
            ["clang", "--target=aarch64-linux-gnu", "-c", str(s_path), "-o", str(o_path)],
            check=True,
        )
        dis = disassemble(o_path)
        entry["object"] = o_path.name
        entry["object_sha256"] = sha256_file(o_path)
        entry["object_bytes"] = o_path.stat().st_size
        entry["disasm_instruction_count"] = len(dis)
        entry["disasm_histogram"] = histogram(m for m, _ in dis)
        if len(dis) != len(ins):
            raise SystemExit(
                f"n={n}: disassembly has {len(dis)} instructions, source has {len(ins)}"
            )
        if dis[-1][0] != "ret":
            raise SystemExit(f"n={n}: final instruction is {dis[-1][0]!r}, not ret")
    return entry


def histogram(items):
    counts = {}
    for item in items:
        counts[item] = counts.get(item, 0) + 1
    return dict(sorted(counts.items()))


# ---------------------------------------------------------------------------
# Numeric self-check: interpret the assembled object's own disassembly.
# ---------------------------------------------------------------------------


def split_operands(text: str):
    """Split an operand list on commas that are not inside brackets."""
    parts, depth, cur = [], 0, []
    for ch in text:
        if ch == "[":
            depth += 1
        elif ch == "]":
            depth -= 1
        if ch == "," and depth == 0:
            parts.append("".join(cur).strip())
            cur = []
        else:
            cur.append(ch)
    tail = "".join(cur).strip()
    if tail:
        parts.append(tail)
    return parts


def parse_imm(tok: str) -> int:
    tok = tok.strip()
    if tok.startswith("#"):
        tok = tok[1:]
    return int(tok, 0)


def parse_mem(tok: str):
    """Parse ``[xN]`` or ``[xN, #imm]`` into (base_register, offset)."""
    tok = tok.strip()
    assert tok.startswith("[") and tok.endswith("]"), tok
    inner = tok[1:-1]
    pieces = [p.strip() for p in inner.split(",")]
    base = pieces[0]
    off = 0
    if len(pieces) > 1:
        off = parse_imm(pieces[1])
    return base, off


def simulate(instructions, n: int, a: int, in_ptr: int, out_ptr: int) -> int:
    """Run one input through the decoded instruction list; return the output."""
    mask = MASK64
    regs = {f"x{i}": 0 for i in range(31)}
    regs["x0"] = out_ptr
    regs["x1"] = in_ptr
    mem = {}
    for i in range(n):
        mem[in_ptr + 8 * i] = (a >> (64 * i)) & mask

    carry = 1  # ARM C flag (1 = no borrow); irrelevant before the first flags write

    def get(reg):
        if reg == "xzr":
            return 0
        return regs[reg]

    def setreg(reg, value):
        if reg != "xzr":
            regs[reg] = value & mask

    for mnemonic, operand_text in instructions:
        ops = split_operands(operand_text)
        if mnemonic == "ret":
            break
        if mnemonic == "ldp":
            base, off = parse_mem(ops[2])
            base_val = get(base)
            setreg(ops[0], mem.get(base_val + off, 0))
            setreg(ops[1], mem.get(base_val + off + 8, 0))
        elif mnemonic == "ldr":
            base, off = parse_mem(ops[1])
            setreg(ops[0], mem.get(get(base) + off, 0))
        elif mnemonic == "stp":
            base, off = parse_mem(ops[2])
            base_val = get(base)
            mem[base_val + off] = get(ops[0])
            mem[base_val + off + 8] = get(ops[1])
        elif mnemonic == "str":
            base, off = parse_mem(ops[1])
            mem[get(base) + off] = get(ops[0])
        elif mnemonic in ("mov", "movz"):
            setreg(ops[0], parse_imm(ops[1]))
        elif mnemonic == "movk":
            shift = 0
            if len(ops) > 2 and ops[2].startswith("lsl"):
                shift = parse_imm(ops[2].split()[1])
            cur = get(ops[0])
            imm = parse_imm(ops[1]) & 0xFFFF
            setreg(ops[0], (cur & ~(0xFFFF << shift)) | (imm << shift))
        elif mnemonic == "orr":
            setreg(ops[0], get(ops[1]) | parse_imm(ops[2]))
        elif mnemonic == "mul":
            setreg(ops[0], get(ops[1]) * get(ops[2]))
        elif mnemonic == "umulh":
            setreg(ops[0], (get(ops[1]) * get(ops[2])) >> 64)
        elif mnemonic in ("subs", "sbcs", "sbc"):
            borrow_in = 0 if carry else 1
            if mnemonic == "subs":
                borrow_in = 0
            lhs = get(ops[1])
            rhs = get(ops[2])
            total = rhs + borrow_in
            result = lhs - total
            carry = 1 if lhs >= total else 0
            setreg(ops[0], result)
        else:
            raise SystemExit(f"selfcheck: unsupported instruction {mnemonic!r}")

    return sum(mem.get(out_ptr + 8 * i, 0) << (64 * i) for i in range(n))


def selfcheck(specs, out_dir: Path, trials: int) -> int:
    import random

    rng = random.Random(581)  # deterministic
    failures = 0
    for spec in specs:
        n = spec["n"]
        if spec["name"].startswith("p_dev_sf"):
            prefix = f"bignum_demont_sf{spec['variant']}"
        else:
            prefix = "bignum_demont_dev"
        obj = out_dir / f"{prefix}_n{n}.o"
        if not obj.exists():
            raise SystemExit(f"selfcheck: {obj} missing; run --assemble first")
        instructions = disassemble(obj)
        p = spec["modulus"]
        rinv = pow(spec["R"], -1, p)
        ok = 0
        for _ in range(trials):
            a = rng.randrange(0, p)
            got = simulate(instructions, n, a, in_ptr=0x20000, out_ptr=0x10000)
            want = (a * rinv) % p
            if got == want:
                ok += 1
            else:
                failures += 1
                print(f"n={n} MISMATCH a={a:#x} got={got:#x} want={want:#x}")
                break
        print(f"n={n} instructions={len(instructions)} trials={trials} ok={ok}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
