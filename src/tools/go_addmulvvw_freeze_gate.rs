//! Native port of `tools/go_addmulvvw_freeze_gate.py` (T11.131.7a).
//!
//! Runs the concrete-instance gate runner for a statement and reports whether
//! freezing is permitted. **Not on the verdict path.**

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::gov_util;

fn repo_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

const USAGE: &str = "usage: go_addmulvvw_freeze_gate [-h] --statement STATEMENT\n\n\
Run the concrete-instance gate for a statement before freezing.\n\n\
options:\n  -h, --help           show this help message and exit\n  \
--statement STATEMENT  statement file to gate before freezing";

pub fn run_cli(argv: &[String]) -> i32 {
    let mut statement: Option<String> = None;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        if arg == "-h" || arg == "--help" {
            println!("{USAGE}");
            return 0;
        }
        if arg == "--statement" {
            let Some(value) = argv.get(i + 1) else {
                eprintln!("{USAGE}");
                eprintln!(
                    "go_addmulvvw_freeze_gate: error: argument --statement: expected one argument"
                );
                return 2;
            };
            statement = Some(value.clone());
            i += 2;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--statement=") {
            statement = Some(value.to_string());
            i += 1;
            continue;
        }
        eprintln!("{USAGE}");
        eprintln!("go_addmulvvw_freeze_gate: error: unrecognized arguments: {arg}");
        return 2;
    }
    let Some(statement_arg) = statement else {
        eprintln!("{USAGE}");
        eprintln!(
            "go_addmulvvw_freeze_gate: error: the following arguments are required: --statement"
        );
        return 2;
    };

    let input = Path::new(&statement_arg);
    let joined = if input.is_absolute() {
        input.to_path_buf()
    } else {
        gov_util::current_dir().join(input)
    };
    let statement = gov_util::realpath_py(&joined);

    let root = repo_root();
    let runner = root.join("tools/run_go_addmulvvw_concrete_gate.sh");
    let cmd = vec![
        runner.display().to_string(),
        "--freeze-check".to_string(),
        statement.display().to_string(),
    ];
    println!("$ {}", cmd.join(" "));
    use std::io::Write;
    let _ = std::io::stdout().flush();

    let status = Command::new(&cmd[0]).args(&cmd[1..]).status();
    match status {
        Ok(status) if status.success() => {
            println!(
                "FROZEN {}: concrete-instance gate PASS",
                statement.display()
            );
            0
        }
        Ok(status) => {
            let rc = status.code().unwrap_or(1);
            eprintln!(
                "REFUSED {}: concrete-instance gate FAIL (rc={rc}); not frozen",
                statement.display()
            );
            1
        }
        Err(error) => {
            eprintln!("go_addmulvvw_freeze_gate: cannot run {}: {error}", cmd[0]);
            1
        }
    }
}
