//! `experiment_xcii694_classify_montmul_rows` — native port of
//! `research/experiments/xcii694/classify_montmul_rows.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let code = tekmerion::tools::montmul_classify::build_classification_cli(
        tekmerion::tools::montmul_classify::Variant::Xcii694,
        &argv,
    );
    ExitCode::from(code.clamp(0, 255) as u8)
}
