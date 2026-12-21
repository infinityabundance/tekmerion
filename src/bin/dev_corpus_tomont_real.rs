//! `dev_corpus_tomont_real` native CLI (T11.131.6d port of `tools/dev_corpus_tomont_real.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::dev_corpus_tomont_real::run_cli(&argv).clamp(0, 255) as u8)
}
