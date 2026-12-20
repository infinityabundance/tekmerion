//! Native port of `tools/proof_dag_build.py` (T11.131.7a).
//!
//! Builds a proof-DAG recording driver for one theorem from a drop-in source
//! file and writes it to the caller's scratch path. **Not on the verdict
//! path.** No file under source or proof trees is written.

use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn find_let_assignment(text: &str, start: usize) -> Option<usize> {
    // Python: re.compile(r"^let [A-Z][A-Z0-9_]* = ", re.M).search(text, start)
    let bytes = text.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        let line_start = i == 0 || bytes[i - 1] == b'\n';
        if line_start && bytes[i..].starts_with(b"let ") {
            let mut j = i + 4;
            if j < bytes.len() && bytes[j].is_ascii_uppercase() {
                j += 1;
                while j < bytes.len()
                    && (bytes[j].is_ascii_uppercase()
                        || bytes[j].is_ascii_digit()
                        || bytes[j] == b'_')
                {
                    j += 1;
                }
                if bytes[j..].starts_with(b" = ") {
                    return Some(i);
                }
            }
        }
        i += 1;
    }
    None
}

fn fail(message: &str) -> i32 {
    eprintln!("proof_dag_build: {message}");
    1
}

pub fn run_cli(argv: &[String]) -> i32 {
    if argv.len() < 4 {
        return fail(&format!(
            "not enough values to unpack (expected 4, got {})",
            argv.len()
        ));
    }
    let mode = argv[0].as_str();
    let arch = &argv[1];
    let base = &argv[2];
    let theorem = &argv[3];
    let (answer, out_path) = if mode == "gen" {
        if argv.len() < 6 {
            return fail(&format!(
                "not enough values to unpack (expected 7, got {})",
                argv.len() + 1
            ));
        }
        let answer_path = Path::new(&argv[4]);
        let answer = match fs::read_to_string(answer_path) {
            Ok(text) => text,
            Err(error) => {
                return fail(&format!(
                    "cannot read answer {}: {error}",
                    answer_path.display()
                ))
            }
        };
        (Some(answer), argv[5].clone())
    } else {
        if argv.len() < 5 {
            return fail(&format!(
                "not enough values to unpack (expected 5, got {})",
                argv.len()
            ));
        }
        (None, argv[4].clone())
    };

    let root = repo_root();
    let src = root
        .join(".bench")
        .join("dropin")
        .join(arch)
        .join("proofs")
        .join(format!("{base}.ml"));
    let text = match fs::read_to_string(&src) {
        Ok(text) => text,
        Err(error) => return fail(&format!("cannot read {}: {error}", src.display())),
    };

    if text.contains("proof_record_begin") || text.contains("proof_export") {
        eprintln!("refusing: {} is already instrumented", src.display());
        return 1;
    }

    let theorem_marker = format!("let {theorem} = ");
    let Some(th_start) = text.find(&theorem_marker) else {
        eprintln!("ValueError: substring not found");
        return 1;
    };
    let Some(rel_prove) = text[th_start..].find("prove") else {
        eprintln!("ValueError: substring not found");
        return 1;
    };
    let prove_at = th_start + rel_prove;
    let opening = &text[th_start..prove_at];
    let head = &text[..th_start];

    let Some(rel_sub) = find_let_assignment(&text, th_start + theorem_marker.len()) else {
        eprintln!("cannot find end of {theorem} in {}", src.display());
        return 1;
    };
    let sub = &text[rel_sub..];
    let theorem_text = &text[th_start..rel_sub];

    let begin = format!(
        "let proofdag_inf_begin_{base} = inference_count ();;\n\
         let proofdag_begin_{base} = proof_record_begin ();;\n"
    );
    let export = format!(
        "let proofdag_export_{base} = proof_export \"{theorem}\" {theorem};;\n\
         Printf.printf \"PROOF_INF_BODY %d\\n%!\" (inference_count () - proofdag_inf_begin_{base});;\n\
         Printf.printf \"PROOF_DAG_NODES %d\\n%!\" (proof_node_count ());;\n"
    );

    let (middle, body_text) = if mode == "gen" {
        let Some(rel_j) = text[th_start..].find('`') else {
            eprintln!("ValueError: substring not found");
            return 1;
        };
        let j = th_start + rel_j;
        let Some(rel_k) = text[j + 1..].find('`') else {
            eprintln!("ValueError: substring not found");
            return 1;
        };
        let k = j + 1 + rel_k;
        let query_literal = &text[j..=k];
        let answer = answer.unwrap_or_default();
        let hoisted = format!("let {base}_emitted_tactic = {answer};;\n");
        let body = format!("{opening}prove\n ({query_literal},\n {base}_emitted_tactic);;\n");
        (format!("{hoisted}{begin}"), body)
    } else {
        (begin, theorem_text.to_string())
    };

    let out = format!("{head}{middle}{body_text}{export}{sub}");
    let out_file = Path::new(&out_path);
    if let Err(error) = fs::write(out_file, out.as_bytes()) {
        return fail(&format!("cannot write {}: {error}", out_file.display()));
    }
    println!(
        "wrote {out_path}: {} bytes mode={mode} theorem={theorem}",
        out.len()
    );
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_next_uppercase_let_at_line_start() {
        let text = "let A = x\nlet DEMO = prove here\nlet NEXT_1 = y\n";
        assert_eq!(find_let_assignment(text, 0), Some(0));
        assert_eq!(
            find_let_assignment(text, "let DEMO = ".len()),
            Some(text.find("let NEXT_1 = ").unwrap())
        );
    }
}
