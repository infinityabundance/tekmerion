//! The in-answer `cmadd` proof construction (XCII.621-635).
//!
//! The decoded x86 `cmadd` shape (a principal multiply-accumulate loop followed
//! by the carry-propagation tail) is proved from two committed HOL libraries
//! and one route template under `tools/`:
//!
//! * `tools/cmadd_library_check.ml` -- the shared x86state lemmas, the
//!   `bytes`<->`bytes64` bridge, the pointwise frame/store rules and the
//!   keep-stepper tactics (XCII.621-625);
//! * `tools/cmadd_m1_library_check.ml` -- the arithmetic helpers, the
//!   `MIN p n = 1` capture tactic and the register lists for the exit routes
//!   (XCII.633-634);
//! * `tools/cmadd_tactic_template.ml` -- the full route tactic.  It carries
//!   placeholders for the seven statement roles (`p z c n x d a`), the
//!   execution-rule name and the decoded control-flow offsets, so the emitter
//!   fills it from the parsed statement rather than from a task name.
//!
//! As with `madd_library.rs`, no proof text is duplicated in Rust: the module
//! parses the committed scripts into `let ... ;;` phrases and emits them as a
//! `let ... in` chain in source order.  The library phrase parsing preserves
//! the exact source bytes (including the blank line between the library and the
//! bridge phrase), so reproducing the verified answer is byte-stable.
//!
//! The caller owns the fail-closed shape gate: it passes roles/offsets only
//! after the decoded plan has matched the sequential two-phase `cmadd` shape,
//! and an absent or malformed script is a typed error rather than a partial
//! answer.

use std::fs;
use std::path::Path;

/// The shared check script inlined as the outer `let ... in` chain.
pub const CMADD_LIBRARY_SCRIPT: &str = "tools/cmadd_library_check.ml";
/// The XCII.634 helper script inlined after the outer library.
pub const CMADD_M1_LIBRARY_SCRIPT: &str = "tools/cmadd_m1_library_check.ml";
/// The route tactic template with `@@CMADD_*@@` placeholders.
pub const CMADD_TACTIC_TEMPLATE: &str = "tools/cmadd_tactic_template.ml";

/// The statement roles the `cmadd` route binds.  They are read from the parsed
/// statement (`C_ARGUMENTS` for the five word variables and the two remaining
/// `num` bignum values), never from the task id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmaddRoles {
    pub p: String,
    pub z: String,
    pub c: String,
    pub n: String,
    pub x: String,
    pub d: String,
    pub a: String,
}

/// The decoded names and offsets the route template needs.
#[derive(Debug, Clone, Copy)]
pub struct CmaddTacticParams<'a> {
    pub roles: &'a CmaddRoles,
    pub exec: &'a str,
    pub principal_head: i64,
    pub principal_test: i64,
    pub tail_head: i64,
    pub tail_test: i64,
    /// Address of the decoder's pre-loop guard target (the zero-trip exit
    /// point asserted before the guard's conditional branch is stepped).
    pub guard_target: i64,
}

/// Parse a committed script of `let ... ;;` phrases into the exact `let ... in`
/// chain the answer needs.
///
/// The script is the source bytes with each top-level phrase terminator ` in`
/// written as `;;`.  Every phrase's text is otherwise preserved verbatim,
/// including internal newlines and any blank lines between phrases; the parser
/// refuses an unterminated phrase or a non-`let` line after the first phrase so
/// a malformed script cannot silently change the emitted answer.
pub fn let_chain_from_script(script: &str) -> Result<String, String> {
    let lines: Vec<&str> = script.split_inclusive('\n').collect();
    let mut index = 0;
    // The script header is a leading comment; the first phrase starts at the
    // first line beginning with `let `.
    while index < lines.len() && !lines[index].starts_with("let ") {
        index += 1;
    }
    if index == lines.len() {
        return Err("script contains no `let` phrase".to_string());
    }
    let mut out = String::new();
    while index < lines.len() {
        let line = lines[index];
        if !line.starts_with("let ") {
            return Err(format!(
                "expected a top-level `let` phrase at line {}, found {line:?}",
                index + 1
            ));
        }
        let mut block = String::new();
        loop {
            if index >= lines.len() {
                return Err("unterminated `let` phrase (missing `;;`)".to_string());
            }
            let line = lines[index];
            index += 1;
            let (body, newline) = match line.strip_suffix('\n') {
                Some(body) => (body, "\n"),
                None => (line, ""),
            };
            if let Some(body) = body.strip_suffix(";;") {
                block.push_str(body);
                let _ = newline;
                break;
            }
            block.push_str(line);
        }
        out.push_str(&block);
        out.push_str(" in\n");
        // Preserve blank lines between phrases as they appear in the script.
        while index < lines.len() && lines[index].trim().is_empty() {
            out.push_str(lines[index]);
            index += 1;
        }
    }
    Ok(out)
}

fn read_script(repo: &Path, rel: &str) -> Result<String, String> {
    let path = repo.join(rel);
    fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Inline a committed library script as its exact `let ... in` chain.
pub fn cmadd_library_from_repo(repo: &Path, rel: &str) -> Result<String, String> {
    let source = read_script(repo, rel)?;
    let_chain_from_script(&source)
}

fn hex_offset(name: &str, value: i64) -> Result<String, String> {
    if value < 0 {
        return Err(format!("{name} offset is negative: {value}"));
    }
    Ok(format!("{value:x}"))
}

/// Expand the committed route template with the decoded roles, execution
/// constant and control-flow offsets.
pub fn cmadd_route_tactic_from_repo(
    repo: &Path,
    params: &CmaddTacticParams<'_>,
) -> Result<String, String> {
    let template = read_script(repo, CMADD_TACTIC_TEMPLATE)?;
    let roles = params.roles;
    let replacements = [
        ("@@CMADD_P@@", roles.p.as_str()),
        ("@@CMADD_Z@@", roles.z.as_str()),
        ("@@CMADD_C@@", roles.c.as_str()),
        ("@@CMADD_N@@", roles.n.as_str()),
        ("@@CMADD_X@@", roles.x.as_str()),
        ("@@CMADD_D@@", roles.d.as_str()),
        ("@@CMADD_A@@", roles.a.as_str()),
    ];
    let mut text = template;
    for (placeholder, value) in replacements {
        text = text.replace(placeholder, value);
    }
    let exec = params.exec;
    let head = hex_offset("principal head", params.principal_head)?;
    let test = hex_offset("principal test", params.principal_test)?;
    let tail_head = hex_offset("tail head", params.tail_head)?;
    let tail_test = hex_offset("tail test", params.tail_test)?;
    let guard_target = hex_offset("guard target", params.guard_target)?;
    let dynamic = [
        ("@@CMADD_EXEC@@", exec),
        ("@@CMADD_HEAD@@", head.as_str()),
        ("@@CMADD_TEST@@", test.as_str()),
        ("@@CMADD_TAIL_HEAD@@", tail_head.as_str()),
        ("@@CMADD_TAIL_TEST@@", tail_test.as_str()),
        ("@@CMADD_TRIP@@", guard_target.as_str()),
    ];
    for (placeholder, value) in dynamic {
        text = text.replace(placeholder, value);
    }
    if text.contains("@@CMADD_") {
        return Err("route template still contains an unexpanded placeholder".to_string());
    }
    Ok(text)
}

/// Assemble the complete judged answer from the two committed libraries, the
/// role-bound register lists and the expanded route tactic.
///
/// The layout matches the verified XCII.634 artifact byte for byte:
///
/// ```text
/// (
/// <library let..in chain>
/// (
///
/// <m1 library let..in chain>
/// <role-bound register lists>
/// let bridge_notes_enabled = ref false
/// in
/// (fun g -> try (<tactic>) g with ...)
/// )
///
/// )
/// ```
pub fn cmadd_assembled_answer_from_repo(
    repo: &Path,
    roles: &CmaddRoles,
    tactic: &str,
) -> Result<String, String> {
    let library = cmadd_library_from_repo(repo, CMADD_LIBRARY_SCRIPT)?;
    let m1 = cmadd_library_from_repo(repo, CMADD_M1_LIBRARY_SCRIPT)?;
    // The template is fully expanded by cmadd_route_tactic_from_repo; refuse a
    // stray placeholder rather than serialising a non-compiling answer.
    if tactic.contains("@@CMADD_") {
        return Err("the cmadd tactic still contains an unexpanded placeholder".to_string());
    }
    let registers = format!(
        "let CMADD_R0_REGS = CMADD_REGS @ [`(memory :> bytes (word {z},8 * {p}))`] in\n\
         let CMADD_R1_REGS = CMADD_REGS @\n  \
           [`(memory :> bytes (word {z},8 * ({n} + 1)))`;\n   \
            `(memory :> bytes64 (word_add (word {z}) (word (8 * {n}))))`] in\n\
         let CMADD_R2_REGS = CMADD_REGS @\n  \
           [`(memory :> bytes (word {z},8 * {p}))`;\n   \
            `(memory :> bytes64 (word_add (word {z}) (word (8 * {n}))))`] in\n",
        z = roles.z,
        p = roles.p,
        n = roles.n
    );
    let mut out = String::new();
    out.push_str("(\n");
    out.push_str(&library);
    out.push_str("(\n\n");
    out.push_str(&m1);
    out.push_str(&registers);
    out.push_str("let bridge_notes_enabled = ref false\nin\n");
    out.push_str("(fun g ->\n  try\n    (");
    out.push_str(tactic);
    out.push_str(
        ") g\n  with e ->\n    \
         Printf.printf \"ANSWER_EXCEPTION: %s\\n%!\" (Printexc.to_string e);\n    \
         raise e)\n)\n\n)\n",
    );
    Ok(out)
}
