//! `dev_corpus_mont_gen_mont_help_widths` native CLI (T11.131.6 port of
//! `research/dev-corpus/mont/gen_mont_help_widths.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::dev_corpus_generators::run_gen_mont_help_widths(&argv).clamp(0, 255)
            as u8,
    )
}
