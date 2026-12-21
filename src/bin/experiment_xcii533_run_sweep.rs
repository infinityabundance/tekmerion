//! Native port of `research/experiments/xcii533/run_sweep.py`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let root = tekmerion::tools::experiment_identity::repo_root();
    let config = &tekmerion::tools::experiment_sweep::CONFIG_533;
    let code = tekmerion::tools::experiment_sweep::run_sweep_cli(
        config,
        |path, repo| tekmerion::tools::xcii533_freeze::check_freeze(Some(path), repo, None),
        &argv,
        &root,
    );
    ExitCode::from(code.clamp(0, 255) as u8)
}
