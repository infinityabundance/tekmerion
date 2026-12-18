#!/usr/bin/env python3
"""Deterministic source emitter for the preloaded Mont_help image (T11.112.6).

The committed proof sources remain the origin:
  research/dev-corpus/shared/mont_telescopes.ml
  research/dev-corpus/mont/mont_help_extra.ml
  research/dev-corpus/mont/mont_help_widths.ml

From those files (and the committed canon/SHA-256 helpers in
tools/w1_hol_capture.ml) this script emits, deterministically, three OCaml
sources:

  gen   -- a generator linked against the *real* compiled Mont_help module.
           It runs the real kernel over every committed `prove` once and
           marshals the 118 exported theorem values into an image file while
           also writing a canonical semantic table (conclusion/hypotheses
           SHA-256 and axiom masks).
  check -- a verifier linked against the preloaded module.  It writes the same
           semantic table from the loaded image so the two tables can be
           compared byte-for-byte.
  loader -- the preloaded `Mont_help` module source.  It keeps the original
           non-theorem definitions (`term constants`, `mk_*` helpers) from
           mont_telescopes.ml verbatim, checks the image SHA-256 pinned in the
           generated source, unmarshals the pure HOL theorem values, checks
           the theorem count/name uniqueness and that no theorem carries an
           axiom id outside {1,2,3}, then binds every exported theorem under
           its original name.  It also carries the unmistakable
           TEKMERION_PRELOADED_IMAGE_MARKER_V1 marker so sealed/admitted
           capture paths can default-deny it (T11.114.3).

No input is read from .bench/** or from any human proof.  Output is a pure
function of the committed files (given --image and --sha256 for loader).
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
TELESCOPES = REPO / "research/dev-corpus/shared/mont_telescopes.ml"
EXTRA = REPO / "research/dev-corpus/mont/mont_help_extra.ml"
WIDTHS = REPO / "research/dev-corpus/mont/mont_help_widths.ml"
W1_CAPTURE = REPO / "tools/w1_hol_capture.ml"

THEOREM_RE = re.compile(r"(?m)^let\s+([A-Z][A-Z0-9_]*)\s*=\s*(?:prove|TAUT|mont_inst_select_mod|mont_inst_correction)\b")
PRELOADED_IMAGE_MARKER = "TEKMERION_PRELOADED_IMAGE_MARKER_V1"


def read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def theorem_names() -> list[str]:
    names: list[str] = []
    for path in (TELESCOPES, EXTRA, WIDTHS):
        names.extend(THEOREM_RE.findall(read_text(path)))
    if len(names) != len(set(names)):
        raise SystemExit("duplicate theorem binding name in committed sources")
    if not names:
        raise SystemExit("no theorem bindings found in committed sources")
    return names


def helper_prefix() -> str:
    """The non-theorem definitions from mont_telescopes.ml, verbatim."""
    text = read_text(TELESCOPES)
    marker = "open Hol_lib;;"
    start = text.index(marker)
    match = THEOREM_RE.search(text)
    if match is None:
        raise SystemExit("mont_telescopes.ml has no theorem binding")
    prefix = text[start : match.start()]
    lines = prefix.splitlines()
    while lines:
        line = lines[-1].strip()
        if line == "" or line.startswith("print_string") or line.startswith("(* ---------- basic lemmas"):
            lines.pop()
            continue
        break
    prefix = "\n".join(lines).rstrip() + "\n"
    if "prove(" in prefix or "TAUT" in prefix:
        raise SystemExit("non-theorem prefix unexpectedly contains a proof call")
    return prefix


def common_helpers() -> str:
    """canon, md5, sha256_hex and read_binary_file from the capture tool."""
    text = read_text(W1_CAPTURE)
    start = text.index("let canon s =")
    end = text.index("let is_space_char")
    snippet = text[start:end].rstrip() + "\n"
    for needle in ("let canon s =", "let sha256_hex", "let read_binary_file"):
        if needle not in snippet:
            raise SystemExit(f"tools/w1_hol_capture.ml helper slice missing {needle}")
    return snippet


def sem_print_block() -> str:
    return """  let sem_oc = open_out_bin sem_path in
  Printf.fprintf sem_oc "MONT_HELP_SEMANTICS_V1\\n";
  Printf.fprintf sem_oc "theorems=%d\\n" (List.length entries);
  Printf.fprintf sem_oc "axiom_capacity=%d\\n" (axiom_capacity ());
  List.iter (fun (id, dg, _) ->
    Printf.fprintf sem_oc "axiom=%d:%s\\n" id dg)
    (List.sort compare (axiom_registry ()));
  List.iter (fun (name, th) ->
    let cs = canon (string_of_term (concl th)) in
    let hs = String.concat "\\n"
      (List.map (fun t -> canon (string_of_term t)) (hyp th)) in
    Printf.fprintf sem_oc
      "thm=%s mask=%s hyps=%d concl_sha256=%s hyps_sha256=%s\\n"
      name
      (String.concat "," (List.map string_of_int (stamp_of th)))
      (List.length (hyp th))
      (sha256_hex cs)
      (sha256_hex hs)) entries;
  close_out sem_oc;
"""


def entry_lines() -> str:
    return "\n".join(
        f'  ("{name}", {name});' for name in theorem_names()
    )


def emit_gen() -> str:
    return (
        "(* generated by research/dev-corpus/mont/gen_mont_help_image.py; do not edit *)\n"
        "open Hol_lib;;\n"
        "open X25_prelude_arm;;\n"
        "open X25_defs;;\n"
        "open Dev_moduli;;\n"
        "open Mont_help;;\n\n"
        + common_helpers()
        + "\nlet entries : (string * thm) list = [\n"
        + entry_lines()
        + "\n];;\n\n"
        + "let () =\n"
        + '  if Array.length Sys.argv <> 3 then begin\n'
        + '    print_string "usage: mont_help_image_gen <image-out> <semantics-out>\\n";\n'
        + "    exit 2\n"
        + "  end;\n"
        + "  let image_path = Sys.argv.(1) and sem_path = Sys.argv.(2) in\n"
        + "  let oc = open_out_bin image_path in\n"
        + "  Marshal.to_channel oc entries [];\n"
        + "  close_out oc;\n"
        + sem_print_block()
        + '  print_string "MONT_HELP_IMAGE_WRITTEN\\n";\n'
        + "  flush stdout;;\n"
    )


def emit_check() -> str:
    return (
        "(* generated by research/dev-corpus/mont/gen_mont_help_image.py; do not edit *)\n"
        "open Hol_lib;;\n"
        "open X25_prelude_arm;;\n"
        "open X25_defs;;\n"
        "open Dev_moduli;;\n"
        "open Mont_help;;\n\n"
        + common_helpers()
        + "\nlet entries : (string * thm) list = [\n"
        + entry_lines()
        + "\n];;\n\n"
        + "let () =\n"
        + "  if Array.length Sys.argv <> 2 then begin\n"
        + '    print_string "usage: mont_help_image_check <semantics-out>\\n";\n'
        + "    exit 2\n"
        + "  end;\n"
        + "  let sem_path = Sys.argv.(1) in\n"
        + sem_print_block()
        + '  print_string "MONT_HELP_IMAGE_CHECK_OK\\n";\n'
        + "  flush stdout;;\n"
    )


def ocaml_string(value: str) -> str:
    out = []
    for ch in value:
        if ch == "\\":
            out.append("\\\\")
        elif ch == '"':
            out.append('\\"')
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\r":
            out.append("\\r")
        elif ch == "\t":
            out.append("\\t")
        else:
            out.append(ch)
    return '"' + "".join(out) + '"'


def emit_loader(image_path: str, image_sha256: str) -> str:
    names = theorem_names()
    bindings = "\n".join(
        f'let {name} : thm = mont_help_assoc_internal "{name}";;' for name in names
    )
    return (
        "(* generated preloaded Mont_help module by\n"
        "   research/dev-corpus/mont/gen_mont_help_image.py; do not edit.\n"
        "   TEKMERION_PRELOADED_IMAGE_MARKER_V1: this preloaded module loads\n"
        "   marshaled theorem values and bypasses kernel proof replay; it is\n"
        "   development-corpus only and must not be used for sealed, admitted,\n"
        "   official-evaluator or reserve captures.\n"
        "   The non-theorem definitions below are the verbatim committed prefix\n"
        "   of mont_telescopes.ml.  The theorem bindings are loaded from the\n"
        "   pinned, deterministically generated kernel image. *)\n"
        + helper_prefix()
        + "\n"
        + common_helpers()
        + "\nlet tekmerion_preloaded_image_marker = "
        + ocaml_string(PRELOADED_IMAGE_MARKER)
        + ";;\n"
        + "let mont_help_image_sha256 = " + ocaml_string(image_sha256) + ";;\n"
        + "let mont_help_image_path = " + ocaml_string(image_path) + ";;\n\n"
        + "let mont_help_image_bytes_internal =\n"
        + "  let bytes = read_binary_file mont_help_image_path in\n"
        + "  let got = sha256_hex bytes in\n"
        + "  if got <> mont_help_image_sha256 then\n"
        + '    failwith ("mont_help image digest mismatch: got=" ^ got ^ " expected=" ^ mont_help_image_sha256);\n'
        + "  bytes;;\n\n"
        + "let mont_help_entries_internal : (string * thm) list =\n"
        + "  Marshal.from_string mont_help_image_bytes_internal 0;;\n\n"
        + "let () =\n"
        + f"  let expected = {len(names)} in\n"
        + "  let n = List.length mont_help_entries_internal in\n"
        + "  if n <> expected then\n"
        + '    failwith ("mont_help image theorem count mismatch: " ^ string_of_int n ^ " expected " ^ string_of_int expected);\n'
        + "  let names = List.map fst mont_help_entries_internal in\n"
        + '  if List.length (List.sort_uniq compare names) <> n then\n'
        + '    failwith "mont_help image contains duplicate theorem names";\n'
        + "  List.iter (fun (name, th) ->\n"
        + "    List.iter (fun id ->\n"
        + "      if id < 1 || id > 3 then\n"
        + '        failwith ("mont_help image theorem " ^ name ^ " carries unexpected axiom id " ^ string_of_int id))\n'
        + "      (stamp_of th)) mont_help_entries_internal;;\n\n"
        + "let mont_help_assoc_internal name =\n"
        + "  match List.assoc_opt name mont_help_entries_internal with\n"
        + "  | Some th -> th\n"
        + '  | None -> failwith ("mont_help image missing theorem: " ^ name);;\n\n'
        + bindings
        + "\n"
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="mode", required=True)
    p_gen = sub.add_parser("gen")
    p_gen.add_argument("--out", required=True)
    p_gen.add_argument("--check", action="store_true", help="verify emitted output matches --expected")
    p_gen.add_argument("--expected")
    p_check = sub.add_parser("check")
    p_check.add_argument("--out", required=True)
    p_check.add_argument("--check", action="store_true", help="verify emitted output matches --expected")
    p_check.add_argument("--expected")
    p_loader = sub.add_parser("loader")
    p_loader.add_argument("--out", required=True)
    p_loader.add_argument("--image", required=True)
    p_loader.add_argument("--sha256", required=True)
    args = parser.parse_args(argv)

    if args.mode == "gen":
        text = emit_gen()
    elif args.mode == "check":
        text = emit_check()
    else:
        if not re.fullmatch(r"[0-9a-f]{64}", args.sha256):
            raise SystemExit("--sha256 must be 64 lowercase hex characters")
        if not args.image.startswith("/"):
            raise SystemExit("--image must be an absolute path (pinned in the generated module)")
        text = emit_loader(args.image, args.sha256)

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    if getattr(args, "check", False):
        expected = Path(args.expected) if args.expected else out
        if not expected.is_file():
            raise SystemExit(f"missing expected file {expected}")
        current = expected.read_text(encoding="utf-8")
        if current != text:
            raise SystemExit(f"generated source differs from {expected}")
        print(f"gen_mont_help_image: OK {out} sha256={__import__('hashlib').sha256(text.encode()).hexdigest()}")
        return 0
    out.write_text(text, encoding="utf-8")
    print(f"wrote {out} bytes={len(text.encode('utf-8'))}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
