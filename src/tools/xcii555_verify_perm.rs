//! Native Rust port of `research/experiments/xcii555/evidence/verify_perm.py`
//! (T11.131.7f).

use std::path::Path;
use std::process::Command;

use crate::tools::gov_util;

pub const BASELINE_REL: &str = ".bench/xcii555/reasm_baseline.o";
pub const PERMUTED_REL: &str = ".bench/xcii555/demont_p256_perm.o";

fn perm_register(reg: &str) -> Option<&'static str> {
    Some(match reg {
        "x2" => "x5",
        "x3" => "x6",
        "x4" => "x7",
        "x5" => "x8",
        "x6" => "x2",
        "x7" => "x3",
        "x8" => "x4",
        _ => return None,
    })
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Apply the +3 cyclic register permutation on whole-register tokens.
pub fn rename(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == 'x' && i + 1 < chars.len() {
            let prev_word = i > 0 && is_word_char(chars[i - 1]);
            let candidate: String = chars[i..=i + 1].iter().collect();
            let next_word = i + 2 < chars.len() && is_word_char(chars[i + 2]);
            if !prev_word && !next_word {
                if let Some(replacement) = perm_register(&candidate) {
                    out.push_str(replacement);
                    i += 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Parse instruction text from `llvm-objdump -d --no-show-raw-insn` output.
pub fn parse_instructions(output: &str) -> Vec<String> {
    let mut seq = Vec::new();
    for line in gov_util::splitlines_py(output) {
        let trimmed_start = line.trim_start();
        let Some(colon) = trimmed_start.find(':') else {
            continue;
        };
        let addr = &trimmed_start[..colon];
        if addr.is_empty() || !addr.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let after = &trimmed_start[colon + 1..];
        // `:\s*(.*?)\s*$` — leading/trailing whitespace stripped.
        let text = after.trim().to_string();
        seq.push(text);
    }
    seq
}

pub fn instructions(path: &Path) -> Result<Vec<String>, String> {
    let output = Command::new("llvm-objdump")
        .arg("-d")
        .arg("--no-show-raw-insn")
        .arg(path)
        .output()
        .map_err(|error| format!("llvm-objdump failed: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "llvm-objdump failed on {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(parse_instructions(&String::from_utf8_lossy(&output.stdout)))
}

pub fn run_cli(_argv: &[String], root: &Path) -> i32 {
    let base = match instructions(&root.join(BASELINE_REL)) {
        Ok(seq) => seq,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let perm = match instructions(&root.join(PERMUTED_REL)) {
        Ok(seq) => seq,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let renamed: Vec<String> = base.iter().map(|x| rename(x)).collect();

    if base.len() != perm.len() {
        println!(
            "FAIL length baseline={} permuted={}",
            base.len(),
            perm.len()
        );
        return 1;
    }
    let mut mismatches = 0usize;
    for (i, (a, b)) in renamed.iter().zip(perm.iter()).enumerate() {
        if a != b {
            mismatches += 1;
            println!(
                "FAIL instr {}: renamed-baseline={} permuted={}",
                i + 1,
                gov_util::py_repr(a),
                gov_util::py_repr(b)
            );
        }
    }
    if mismatches > 0 {
        println!("FAIL mismatches={mismatches}");
        return 1;
    }

    let joined = perm.join("\n");
    if !joined.contains("[x1]") || !joined.contains("[x0]") {
        eprintln!("AssertionError: x0/x1 argument roles changed");
        return 1;
    }
    let last = perm.last().map(String::as_str).unwrap_or("");
    if last != "ret" {
        eprintln!(
            "AssertionError: last instruction is not ret: {}",
            gov_util::py_repr(last)
        );
        return 1;
    }
    let first = perm.first().map(String::as_str).unwrap_or("");
    if !first.starts_with("ldp\tx5, x6, [x1]") {
        eprintln!(
            "AssertionError: unexpected first instr: {}",
            gov_util::py_repr(first)
        );
        return 1;
    }

    println!("OK instructions={} mismatches=0", perm.len());
    println!("OK first=: {first}");
    println!("OK last=: {last}");
    println!("OK argument_roles=x0,x1 intact; ret intact");
    0
}
