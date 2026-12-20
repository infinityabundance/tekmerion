//! `dev_corpus_ct_loop_gen_loop_select` native CLI (T11.131.6 port of
//! `research/dev-corpus/ct-loop/gen_loop_select.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(
        tekmerion::tools::dev_corpus_generators::run_gen_loop_select(&argv).clamp(0, 255) as u8,
    )
}
