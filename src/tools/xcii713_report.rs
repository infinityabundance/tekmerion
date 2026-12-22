//! Native port of `research/experiments/xcii713/report.py` (T11.131.7h).

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::experiment_identity::repo_root;
use crate::tools::measurement_regex::{Regex, RegexOptions};
use crate::tools::py_json::J;
use crate::tools::sha256;

pub const INPUTS: [&str; 6] = [
    "tests/fixtures/xcii707/bignum_demont_dev_n4.dis",
    "tests/fixtures/xcii707/bignum_demont_x86_lg_n4.dis",
    "research/dev-corpus/mont/bignum_demont_dev_n4.o",
    "tests/xcii713_carry_bound_canonical.rs",
    "src/tools/arith_derive/relationship_discovery.rs",
    "src/tools/arith_derive/relational_canonical.rs",
];

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"))
}

fn read_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn collect_inputs(root: &Path) -> Result<J, String> {
    let mut members: Vec<(String, J)> = Vec::new();
    for relative in INPUTS {
        let path = root.join(relative);
        let data = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        members.push((
            relative.to_string(),
            J::obj(vec![
                ("bytes", J::int(data.len() as i64)),
                ("sha256", J::str(sha256_bytes(&data))),
            ]),
        ));
    }
    Ok(J::Obj(members))
}

#[derive(Debug, Clone)]
pub struct ParsedDemo {
    pub body: String,
    pub digest: String,
    pub fields: J,
}

fn compiled(pattern: &str, multiline: bool) -> Result<Regex, String> {
    Regex::new_with(
        pattern,
        RegexOptions {
            ignore_case: false,
            multiline,
            dotall: false,
        },
    )
}

pub fn parse_demo(text: &str) -> Result<ParsedDemo, String> {
    if !text.contains("report_canonical_sha256=") {
        return Err("rust-demo.txt has no report_canonical_sha256 line".to_string());
    }
    let (body, digest_line) = text
        .rsplit_once("report_canonical_sha256=")
        .expect("marker exists");
    let reported_digest = digest_line.trim().lines().next().unwrap_or("").to_string();
    if sha256_bytes(body.as_bytes()) != reported_digest {
        return Err("rust-demo.txt body does not match its reported digest".to_string());
    }
    let patterns: [(&str, &str, bool); 14] = [
        ("input_fixture", r"^(input_fixture=.*)$", true),
        ("input_fixture_x86", r"^(input_fixture_x86=.*)$", true),
        ("lifted_equations", r"lifted_equations=(\d+)", true),
        ("carry_recursions", r"carry_recursions=(\d+)", true),
        ("decoded_step", r"^(decoded_step=.*)$", true),
        ("decoded_fact", r"^(decoded_fact=.*)$", true),
        ("target", r"^(target=.*)$", true),
        ("obstruction", r"^(obstruction class=.*)$", true),
        ("closed", r"closed=(true|false)", true),
        ("minimal", r"minimal=(true|false)", true),
        ("relationships", r"relationships=(\d+)", true),
        (
            "canonical_transition_fingerprint",
            r"canonical_transition_fingerprint=([0-9a-f]+)",
            true,
        ),
        (
            "canonical_relation_fingerprint",
            r"canonical_relation_fingerprint=([0-9a-f]+)",
            true,
        ),
        (
            "canonical_emission_fingerprint",
            r"canonical_emission_fingerprint=([0-9a-f]+)",
            true,
        ),
    ];
    let mut fields: Vec<(String, J)> = Vec::new();
    for (key, pattern, multiline) in patterns {
        let re = compiled(pattern, multiline)?;
        let Some(found) = re.find(body) else {
            return Err(format!("rust-demo.txt is missing {key}"));
        };
        let value = found.group(body, 1).unwrap_or("").to_string();
        fields.push((key.to_string(), J::str(value)));
    }
    fields.push((
        "report_canonical_sha256".to_string(),
        J::str(reported_digest.clone()),
    ));
    fields.push((
        "body_bytes".to_string(),
        J::int(body.as_bytes().len() as i64),
    ));
    fields.push((
        "demo_file_sha256".to_string(),
        J::str(sha256_bytes(text.as_bytes())),
    ));
    Ok(ParsedDemo {
        body: body.to_string(),
        digest: reported_digest,
        fields: J::Obj(fields),
    })
}

pub fn verify_fixture_binding(root: &Path, fields: &J) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    let bindings = [
        (
            "input_fixture",
            "tests/fixtures/xcii707/bignum_demont_dev_n4.dis",
        ),
        (
            "input_fixture_x86",
            "tests/fixtures/xcii707/bignum_demont_x86_lg_n4.dis",
        ),
    ];
    for (key, relative) in bindings {
        let raw = fields
            .get(key)
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let data = fs::read(root.join(relative)).map_err(|error| format!("{relative}: {error}"))?;
        let expected = format!("bytes={} sha256={}", data.len(), sha256_bytes(&data));
        if !raw.ends_with(&expected) {
            problems.push(format!(
                "{key}: expected suffix {expected:?}, found {raw:?}"
            ));
        }
    }
    Ok(problems)
}

pub struct ReportDocument {
    pub document: J,
    pub body: String,
    pub markdown: String,
}

pub fn build_document(root: &Path) -> Result<ReportDocument, String> {
    let here = root.join("research/experiments/xcii713");
    let demo_text = read_text(&here.join("rust-demo.txt"))?;
    let parsed = parse_demo(&demo_text)?;
    let problems = verify_fixture_binding(root, &parsed.fields)?;
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    let sources = collect_inputs(root)?;
    let document = J::obj(vec![
        ("experiment", J::str("XCII.713")),
        ("task", J::str("T11.113.5")),
        (
            "scope",
            J::str("development-corpus concrete carry-bound instance and canonical relational form; no coverage, synthesis or kernel-proof claim"),
        ),
        ("sources", sources),
        (
            "demo",
            J::obj(vec![
                (
                    "path",
                    J::str("research/experiments/xcii713/rust-demo.txt"),
                ),
                ("body_sha256", J::str(parsed.digest.clone())),
                ("fields", parsed.fields),
            ]),
        ),
    ]);
    let markdown = render_markdown(&document, &parsed.body, root)?;
    Ok(ReportDocument {
        document,
        body: parsed.body,
        markdown,
    })
}

fn render_markdown(document: &J, body: &str, root: &Path) -> Result<String, String> {
    let root_display = root.to_string_lossy();
    let sources = document.get("sources").cloned().unwrap_or(J::Null);
    let fields = document
        .get("demo")
        .and_then(|d| d.get("fields"))
        .cloned()
        .unwrap_or(J::Null);
    let get_str = |obj: &J, key: &str| -> String {
        obj.get(key).and_then(J::as_str).unwrap_or("").to_string()
    };
    let get_int = |obj: &J, key: &str| -> i64 { obj.get(key).and_then(J::as_i64).unwrap_or(0) };
    let mut lines: Vec<String> = vec![
        "# XCII.713 — deterministic carry-bound and canonical relational report".to_string(),
        String::new(),
        "Task T11.113.5. Generated by the native Rust `experiment_xcii713_report` tool."
            .to_string(),
        "from the captured Rust test output (`rust-demo.txt`) and the cited input".to_string(),
        "files. No coverage, synthesis or kernel-proof claim is made.".to_string(),
        String::new(),
        "## Sources".to_string(),
        String::new(),
        "| path | bytes | sha256 |".to_string(),
        "|---|---:|---|".to_string(),
    ];
    if let Some(members) = sources.as_obj() {
        let mut sorted: Vec<&(String, J)> = members.iter().collect();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        for (path, entry) in sorted {
            lines.push(format!(
                "| `{path}` | {} | `{}` |",
                get_int(entry, "bytes"),
                get_str(entry, "sha256")
            ));
        }
    }
    let body_digest = document
        .get("demo")
        .and_then(|d| d.get("body_sha256"))
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string();
    lines.extend(vec![
        String::new(),
        "## Parsed bindings".to_string(),
        String::new(),
        format!("- demo body sha256: `{body_digest}`"),
        format!(
            "- canonical transition fingerprint: `{}`",
            get_str(&fields, "canonical_transition_fingerprint")
        ),
        format!(
            "- canonical relation fingerprint: `{}`",
            get_str(&fields, "canonical_relation_fingerprint")
        ),
        format!(
            "- canonical emission fingerprint: `{}`",
            get_str(&fields, "canonical_emission_fingerprint")
        ),
        format!(
            "- lifted equations: {}; carry recursions: {}",
            get_str(&fields, "lifted_equations"),
            get_str(&fields, "carry_recursions")
        ),
        format!(
            "- closed={} minimal={} relationships={}",
            get_str(&fields, "closed"),
            get_str(&fields, "minimal"),
            get_str(&fields, "relationships")
        ),
        String::new(),
        "## Captured canonical report".to_string(),
        String::new(),
        "```text".to_string(),
        body.trim_end_matches('\n').to_string(),
        "```".to_string(),
        String::new(),
        "## Reproduce".to_string(),
        String::new(),
        "```sh".to_string(),
        format!("TEKMERION_CAP_LEDGER={root_display}/.bench/xcii713/sessions.jsonl \\"),
        "  tools/cap_cargo.sh --timeout 1200 6G -- cargo test --offline \\".to_string(),
        "  --test xcii713_carry_bound_canonical deterministic_carry_bound_report_and_digest -- --nocapture".to_string(),
        "cargo run --offline --quiet --bin experiment_xcii713_report -- --check".to_string(),
        "cargo test --offline --test xcii713_carry_bound_canonical".to_string(),
        "```".to_string(),
        String::new(),
    ]);
    Ok(lines.join("\n"))
}

pub fn render_json(document: &J) -> String {
    format!("{}\n", document.dumps_pretty(2, true, true))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = repo_root();
    let mut check = false;
    for arg in argv {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("usage: experiment_xcii713_report [-h] [--check]");
                return 0;
            }
            "--check" => check = true,
            other => {
                eprintln!("experiment_xcii713_report: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let built = match build_document(&root) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let json_text = render_json(&built.document);
    let md_text = built.markdown;
    let here = root.join("research/experiments/xcii713");
    let json_path = here.join("report.json");
    let md_path = here.join("report.md");
    if check {
        let mut ok = true;
        let json_ok = fs::read_to_string(&json_path)
            .map(|text| text == json_text)
            .unwrap_or(false);
        if !json_ok {
            println!(
                "experiment_xcii713_report: stale or missing {}",
                rel(&root, &json_path)
            );
            ok = false;
        }
        let md_ok = fs::read_to_string(&md_path)
            .map(|text| text == md_text)
            .unwrap_or(false);
        if !md_ok {
            println!(
                "experiment_xcii713_report: stale or missing {}",
                rel(&root, &md_path)
            );
            ok = false;
        }
        if ok {
            let digest = built
                .document
                .get("demo")
                .and_then(|d| d.get("body_sha256"))
                .and_then(J::as_str)
                .unwrap_or("");
            println!("experiment_xcii713_report: check=ok demo_sha256={digest}");
            return 0;
        }
        return 1;
    }
    if let Err(error) = fs::write(&json_path, json_text.as_bytes()) {
        eprintln!("{error}");
        return 1;
    }
    if let Err(error) = fs::write(&md_path, md_text.as_bytes()) {
        eprintln!("{error}");
        return 1;
    }
    println!(
        "experiment_xcii713_report: wrote {} bytes={} {} bytes={}",
        rel(&root, &json_path),
        json_text.as_bytes().len(),
        rel(&root, &md_path),
        md_text.as_bytes().len()
    );
    0
}

#[allow(dead_code)]
fn _unused(path: &Path) -> PathBuf {
    path.to_path_buf()
}
