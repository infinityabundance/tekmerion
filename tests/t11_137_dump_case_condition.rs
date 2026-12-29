//! T11.137.6 / T11.137.8: branch case conditions in live bridge dumps.
//! Native Rust tests only; the bridge dump writer is OCaml and the parser is
//! exercised through the `branch_elim` CLI.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_branch_elim")
}

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_dump(path: &std::path::Path, mode: &str) -> Output {
    let output = Command::new(bin())
        .current_dir(repo_root())
        .args(["--mode", mode])
        .arg(path)
        .output()
        .expect("run branch_elim");
    Output {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes())
        .unwrap_or_else(|error| panic!("expected JSON: {error}\n{text}"))
}

fn source_header<'a>(doc: &'a Json) -> &'a Json {
    doc.get("source")
        .and_then(|s| s.get("header"))
        .expect("source.header")
}

fn temp_path(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "tekmerion_t11_137_case_{tag}_{}.txt",
        std::process::id()
    ))
}

fn split_first_line(text: &str) -> (&str, String) {
    let mut parts = text.splitn(2, '\n');
    let header = parts.next().expect("header");
    let body = parts.next().unwrap_or("").to_string();
    (header, body)
}

#[test]
fn bridge_source_emits_generic_bounded_case_conditions() {
    let source = fs::read_to_string(repo_root().join("tools/bridge_fwd_mont.ml"))
        .expect("read bridge_fwd_mont.ml");
    assert!(source.contains("let fwd_dump_max_case_atoms = 64;;"));
    assert!(source.contains("let fwd_dump_case_atoms : (term * string) list ref = ref [];;"));
    assert!(source.contains("let fwd_dump_case_atoms_of_extra extra ="));
    assert!(source.contains("fwd_dump_case_atoms := fwd_dump_case_atoms_of_extra extra;"));
    assert!(source.contains("case_conditions=%d"));
    assert!(source.contains("\"case %d %s\""));
    assert!(source.contains("case=%s case_conditions=%d"));
    assert!(
        source.matches("fwd_dump_case_atoms := [];").count() >= 3,
        "case atoms must be cleared in fwd_close_branch_tac paths"
    );
    // The extraction helper is generic: no routine, modulus or atom name
    // literals and it is guarded fail-closed by try-with.
    let start = source
        .find("let fwd_dump_max_case_atoms = 64;;")
        .expect("case helper start");
    let rest = &source[start..];
    let end = rest
        .find("(* ------------------------------------------------------------------------- *)")
        .expect("case helper end marker");
    let region = &rest[..end];
    for forbidden in [
        "p384", "p256", "p521", "tomont", "bignum", "carry_s", "sum_s", "mulhi", "mullo",
    ] {
        assert!(
            !region.contains(forbidden),
            "generic case helper region must not mention {forbidden}"
        );
    }
    assert!(region.contains("try"));
    assert!(region.contains("with _ ->"));
    // The header still begins with n_atoms= and carries the case tokens.
    let header_line = source
        .lines()
        .find(|line| line.contains("\"n_atoms=%d n_rows=%d n_bounds=%d bad=%d split=%d forced=%d tag=%s case=%s case_conditions=%d\""))
        .expect("header printf line");
    assert!(header_line.contains("\"n_atoms=%d"));
    assert!(header_line.contains("case=%s"));
    assert!(header_line.contains("case_conditions=%d"));
}

#[test]
fn branch_elim_exposes_case_header_and_accepts_case_lines() {
    let fixture = repo_root().join("tests/fixtures/t11_137_2/root_dump.txt");
    let original = fs::read_to_string(&fixture).expect("read root dump");

    // Existing committed dumps remain valid and simply omit the new tokens.
    let old = run_dump(&fixture, "rows");
    assert_eq!(old.code, 0, "stderr: {}", old.stderr);
    let old_doc = parse_json(&old.stdout);
    let old_header = source_header(&old_doc);
    assert!(old_header.get("n_atoms").is_some(), "old dump keeps header");
    assert!(
        old_header.get("case").is_none(),
        "old dump has no case token"
    );

    // Appending the new header tokens and a case line preserves validation
    // and exposes the tokens in the JSON source header.
    let (header, body) = split_first_line(&original);
    let modified = format!("{header} case=branch case_conditions=1\n{body}\ncase 0 1\n");
    let path = temp_path("branch");
    fs::write(&path, &modified).expect("write modified dump");
    let out = run_dump(&path, "rows");
    let _ = fs::remove_file(&path);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    let header_json = source_header(&doc);
    assert_eq!(
        header_json.get("case").and_then(Json::as_str),
        Some("branch")
    );
    assert_eq!(
        header_json.get("case_conditions").and_then(Json::as_str),
        Some("1")
    );
    assert_eq!(
        header_json.get("tag").and_then(Json::as_str),
        Some("root_state")
    );

    // Root is explicit too, and many case lines are ignored by the parser.
    let mut many_lines = String::new();
    for _ in 0..70 {
        many_lines.push_str("case 0 1\n");
    }
    let modified_root = format!("{header} case=root case_conditions=0\n{body}\n{many_lines}");
    let root_path = temp_path("root");
    fs::write(&root_path, &modified_root).expect("write root dump");
    let root_out = run_dump(&root_path, "rows");
    let _ = fs::remove_file(&root_path);
    assert_eq!(root_out.code, 0, "stderr: {}", root_out.stderr);
    let root_doc = parse_json(&root_out.stdout);
    let root_header = source_header(&root_doc);
    assert_eq!(root_header.get("case").and_then(Json::as_str), Some("root"));
    assert_eq!(
        root_header.get("case_conditions").and_then(Json::as_str),
        Some("0")
    );
}

#[test]
fn branch_elim_output_is_deterministic_with_case_conditions() {
    let fixture = repo_root().join("tests/fixtures/t11_137_2/root_dump.txt");
    let original = fs::read_to_string(&fixture).expect("read root dump");
    let (header, body) = split_first_line(&original);
    let modified = format!("{header} case=branch case_conditions=1\n{body}\ncase 0 1\n");
    let path = temp_path("determinism");
    fs::write(&path, &modified).expect("write modified dump");
    let first = run_dump(&path, "rows");
    let second = run_dump(&path, "rows");
    let _ = fs::remove_file(&path);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    assert_eq!(
        first.stdout, second.stdout,
        "branch_elim output must be deterministic with case conditions"
    );
}
