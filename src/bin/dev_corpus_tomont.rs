//! `dev_corpus_tomont` native CLI (T11.131.6d port of `tools/dev_corpus_tomont.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::dev_corpus_tomont::run_cli(&argv).clamp(0, 255) as u8)
}
