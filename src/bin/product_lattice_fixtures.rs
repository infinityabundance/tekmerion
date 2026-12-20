//! `product_lattice_fixtures` native CLI (T11.131.7a port of
//! `tools/product_lattice_fixtures.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::product_lattice_fixtures::run_cli(&argv).clamp(0, 255) as u8)
}
