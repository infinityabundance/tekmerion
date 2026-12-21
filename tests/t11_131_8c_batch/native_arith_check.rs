//! Ported `tests/test_native_arith_check.py` (T11.131.8c).
//!
//! Compiles the standalone native exact linear-certificate checker with
//! `rustc` into a temporary directory, runs its built-in unit tests, and
//! exercises the command-line checker on the committed montmul width-4
//! certificate plus positive, negative and adversarial variants. No Python
//! interpreter, HOL Light or proof file is used.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use tekmerion::tools::sha256;

use crate::support::*;

const DIGEST_PREFIX: &str = "digest=sha256:";

struct ArithTools {
    _tmp: TempDir,
    binary: PathBuf,
    test_binary: PathBuf,
    fixture_path: PathBuf,
    fixture_text: String,
}

fn rustc_executable() -> String {
    if Command::new("rustc")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
    {
        return "rustc".to_string();
    }
    let fallback =
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cargo/bin/rustc");
    fallback.to_string_lossy().into_owned()
}

fn compile(rustc: &str, tool: &Path, output: &Path, test_mode: bool) {
    let mut command = Command::new(rustc);
    command.arg("--edition=2021").current_dir(repo_root());
    if test_mode {
        command.arg("--test");
    }
    command.arg("-O").arg(tool).arg("-o").arg(output);
    let result = command
        .output()
        .unwrap_or_else(|error| panic!("spawning rustc: {error}"));
    assert!(
        result.status.success(),
        "rustc {:?} failed\nstdout:\n{}\nstderr:\n{}",
        tool,
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

fn tools() -> &'static ArithTools {
    static TOOLS: OnceLock<ArithTools> = OnceLock::new();
    TOOLS.get_or_init(|| {
        let tmp = TempDir::new("native-arith");
        let binary = tmp.path().join("native_arith_check");
        let test_binary = tmp.path().join("native_arith_check_test");
        let tool = repo_root().join("tools/native_arith_check.rs");
        let rustc = rustc_executable();
        compile(&rustc, &tool, &binary, false);
        compile(&rustc, &tool, &test_binary, true);
        let fixture_path = repo_root().join("research/fixtures/native-arith/montmul_n4.cert");
        let fixture_text =
            fs::read_to_string(&fixture_path).expect("committed montmul certificate");
        ArithTools {
            _tmp: tmp,
            binary,
            test_binary,
            fixture_path,
            fixture_text,
        }
    })
}

fn run_binary(args: &[&str]) -> Run {
    let tools = tools();
    let mut command = Command::new(&tools.binary);
    command.args(args);
    output_to_run(
        command
            .output()
            .unwrap_or_else(|error| panic!("running native_arith_check: {error}")),
    )
}

fn verify_text(text: &str) -> Run {
    let tmp = TempDir::new("native-arith-case");
    let path = tmp.path().join("case.cert");
    fs::write(&path, text).unwrap();
    run_binary(&["verify", path.to_str().unwrap()])
}

fn assert_refused(text: &str, kind: Option<&str>) -> Run {
    let result = verify_text(text);
    assert_ne!(
        result.code, 0,
        "unexpected accept: {} {}",
        result.stdout, result.stderr
    );
    let combined = result.combined();
    assert!(combined.contains("REFUSED "), "{combined}");
    if let Some(kind) = kind {
        assert!(
            combined.contains(&format!("REFUSED {kind}:")),
            "expected refusal kind {kind} in {combined}"
        );
    }
    result
}

fn payload_and_digest(text: &str) -> (String, String) {
    let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
    assert!(
        !lines.is_empty() && lines.last().unwrap().starts_with(DIGEST_PREFIX),
        "digest line required"
    );
    lines.pop();
    let payload = lines.concat();
    let digest = sha256::hex(payload.as_bytes());
    (payload, digest)
}

fn seal_payload(payload: &str) -> String {
    let digest = sha256::hex(payload.as_bytes());
    format!("{payload}{DIGEST_PREFIX}{digest}\n")
}

fn reseal(text: &str) -> String {
    let (payload, _) = payload_and_digest(text);
    seal_payload(&payload)
}

fn run_canonicalize(path: &Path) -> Run {
    run_binary(&["canonicalize", path.to_str().unwrap()])
}

#[test]
fn test_rust_unit_tests_pass() {
    let tools = tools();
    let result = Command::new(&tools.test_binary)
        .output()
        .expect("run native_arith_check unit tests");
    let run = output_to_run(result);
    assert_eq!(run.code, 0, "{}", run.combined());
    assert!(
        run.stdout.contains("test result: ok. 9 passed; 0 failed"),
        "{}",
        run.stdout
    );
}

#[test]
fn test_committed_montmul_fixture_verifies() {
    let tools = tools();
    let (payload, expected_digest) = payload_and_digest(&tools.fixture_text);
    let result = run_binary(&["verify", tools.fixture_path.to_str().unwrap()]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(
        result.stdout.trim(),
        format!(
            "VERIFIED kind=scaled-linear-identity facts=124 nonzero_coeffs=116 atoms=224 scale=1 payload_bytes=21944 digest={expected_digest}"
        )
    );
    assert_eq!(payload.as_bytes().len(), 21944);
    assert!(tools
        .fixture_text
        .contains(&format!("digest=sha256:{expected_digest}\n")));
}

#[test]
fn test_canonicalize_roundtrip() {
    let tools = tools();
    let result = run_canonicalize(&tools.fixture_path);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(result.stdout, tools.fixture_text);
    let tampered = reseal(
        &tools
            .fixture_text
            .replacen("coeff=f0 1\n", "coeff=f0 2\n", 1),
    );
    let tmp = TempDir::new("native-arith-canon");
    let path = tmp.path().join("tampered.cert");
    fs::write(&path, tampered).unwrap();
    let refused = run_canonicalize(&path);
    assert_ne!(refused.code, 0, "{}", refused.combined());
    assert!(
        refused.stderr.contains("REFUSED identity_mismatch:"),
        "{}",
        refused.stderr
    );
}

#[test]
fn test_wrong_coefficient_refused_after_digest_reseal() {
    let tools = tools();
    let tampered = reseal(
        &tools
            .fixture_text
            .replacen("coeff=f0 1\n", "coeff=f0 2\n", 1),
    );
    assert_refused(&tampered, Some("identity_mismatch"));
}

#[test]
fn test_wrong_scale_refused_after_digest_reseal() {
    let tools = tools();
    let tampered = reseal(&tools.fixture_text.replacen("scale=1\n", "scale=2\n", 1));
    assert_refused(&tampered, Some("identity_mismatch"));
    let zero_scale = reseal(&tools.fixture_text.replacen("scale=1\n", "scale=0\n", 1));
    assert_refused(&zero_scale, Some("malformed"));
}

#[test]
fn test_missing_fact_or_term_refused() {
    let tools = tools();
    let mut lines: Vec<String> = tools
        .fixture_text
        .split_inclusive('\n')
        .map(str::to_string)
        .collect();
    assert!(lines.last().unwrap().starts_with(DIGEST_PREFIX));
    lines.pop();
    let mut found = false;
    for line in lines.iter_mut() {
        if line.starts_with("fact=f2 ") {
            let fields: Vec<&str> = line.trim_end_matches('\n').split(' ').collect();
            assert!(fields.len() > 2);
            *line = format!("{}\n", fields[..fields.len() - 1].join(" "));
            found = true;
            break;
        }
    }
    assert!(found, "fact=f2 not found");
    assert_refused(&seal_payload(&lines.concat()), Some("identity_mismatch"));

    let mut lines: Vec<String> = tools
        .fixture_text
        .split_inclusive('\n')
        .map(str::to_string)
        .collect();
    assert!(lines.last().unwrap().starts_with(DIGEST_PREFIX));
    lines.pop();
    let mut found = false;
    if let Some(position) = lines.iter().position(|line| line.starts_with("coeff=f2 ")) {
        lines.remove(position);
        found = true;
    }
    assert!(found, "coeff=f2 not found");
    assert_refused(&seal_payload(&lines.concat()), Some("malformed"));
}

#[test]
fn test_tampered_digest_and_body_refused() {
    let tools = tools();
    let text = &tools.fixture_text;
    let digest_line = text.lines().last().unwrap();
    let replacement = if digest_line.ends_with('0') { "1" } else { "0" };
    let (payload, _) = payload_and_digest(text);
    let tampered = format!(
        "{}{}{}\n",
        payload,
        &digest_line[..digest_line.len() - 1],
        replacement
    );
    assert_refused(&tampered, Some("digest_mismatch"));
    let body_tampered = text.replacen("t0_0=1/1", "t0_0=2/1", 1);
    assert_refused(&body_tampered, Some("digest_mismatch"));
}

#[test]
fn test_malformed_and_adversarial_format_refused() {
    let tools = tools();
    let text = &tools.fixture_text;
    let uppercase_digest = {
        let body = &text[..text.len() - 65];
        let hex = &text[text.len() - 65..text.len() - 1];
        format!("{}{}\n", body, hex.to_uppercase())
    };
    let cases: Vec<(&str, String)> = vec![
        (
            "wrong header",
            text.replacen(
                "tekmerion-native-arith-cert/v1",
                "tekmerion-native-arith-cert/v2",
                1,
            ),
        ),
        (
            "wrong claim",
            text.replacen("claim=scaled-linear-identity", "claim=other", 1),
        ),
        ("crlf", text.replace('\n', "\r\n")),
        (
            "missing trailing newline",
            text[..text.len() - 1].to_string(),
        ),
        (
            "blank line",
            text.replacen(
                "claim=scaled-linear-identity\n",
                "claim=scaled-linear-identity\n\n",
                1,
            ),
        ),
        ("extra trailing line", format!("{text}extra=1\n")),
        ("uppercase digest", uppercase_digest),
        ("unsorted atoms", text.replacen("acarry_0_7=", "zzz=", 1)),
        (
            "non-sequential fact",
            text.replacen("fact=f1 ", "fact=f2 ", 1),
        ),
        (
            "coeff names unknown fact",
            text.replacen("coeff=f1 ", "coeff=f9 ", 1),
        ),
        (
            "leading-zero coefficient",
            text.replacen("coeff=f0 1\n", "coeff=f0 01\n", 1),
        ),
        (
            "negative zero coefficient",
            text.replacen("coeff=f0 1\n", "coeff=f0 -0\n", 1),
        ),
        (
            "plus coefficient",
            text.replacen("coeff=f0 1\n", "coeff=f0 +1\n", 1),
        ),
        (
            "unreduced rational",
            text.replacen("t0_0=1/1", "t0_0=2/2", 1),
        ),
        ("zero term", text.replacen("t0_0=1/1", "t0_0=0/1", 1)),
        (
            "double space",
            text.replacen("target 0/1 ", "target 0/1  ", 1),
        ),
        ("tab", text.replacen("target 0/1 ", "target\t0/1 ", 1)),
    ];
    for (name, tampered) in cases {
        let result = assert_refused(&tampered, None);
        assert!(
            result.combined().contains("REFUSED "),
            "{name}: {}",
            result.combined()
        );
    }
}

#[test]
fn test_no_identity_bypass_with_valid_digest() {
    let tools = tools();
    let text = &tools.fixture_text;
    let mutated = [
        text.replacen("target 0/1 ", "target 1/1 ", 1),
        text.replacen("coeff=f3 ", "coeff=f3 1", 1),
        text.replacen("fact=f0 0/1 t0_0=1/1", "fact=f0 0/1 t0_0=2/1", 1),
    ];
    for (index, case) in mutated.iter().enumerate() {
        let sealed = reseal(case);
        let result = assert_refused(&sealed, None);
        assert!(
            result.stderr.contains("identity_mismatch:")
                || result.stderr.contains("malformed:")
                || result.stderr.contains("non_canonical:"),
            "case {index}: {}",
            result.stderr
        );
    }
    let false_identity = seal_payload(
        "tekmerion-native-arith-cert/v1\n\
         claim=scaled-linear-identity\n\
         scale=1\n\
         target 0/1 x=2/1\n\
         fact=f0 0/1 x=1/1\n\
         coeff=f0 1\n",
    );
    let result = assert_refused(&false_identity, Some("identity_mismatch"));
    assert!(
        result.stderr.contains("term x: lhs=2/1 rhs=1/1"),
        "{}",
        result.stderr
    );
}

#[test]
fn test_missing_file_refused() {
    let result = run_binary(&["verify", "/nonexistent/native-arith.cert"]);
    assert_ne!(result.code, 0);
    assert!(
        result.stderr.contains("REFUSED io_error:"),
        "{}",
        result.stderr
    );
}
