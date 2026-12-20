//! `rss_sampler` native CLI (T11.131.3 port of `tools/rss_sampler.py`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(tekmerion::tools::rss_sampler::run(&args).clamp(0, 255) as u8)
}
