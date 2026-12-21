//! Native Rust port of `research/experiments/xcii555/make_permuted.py`
//! (T11.131.7f).

use std::fs;
use std::path::{Path, PathBuf};

pub const SRC_REL: &str = ".bench/s2n-bignum/arm/p256/bignum_demont_p256.S";
pub const OUT_REL: &str = ".bench/xcii555/demont_p256_perm.S";

pub const OLD: &str = "// Rotating registers for the intermediate windows (with repetitions)\n\n#define d0 x2\n#define d1 x3\n#define d2 x4\n#define d3 x5\n\n// Other temporaries\n\n#define u x6\n#define v x7\n#define w x8\n";

pub const NEW: &str = "// Rotating registers for the intermediate windows (with repetitions)\n//\n// XCII.555 clean-object permutation: the seven working registers are cyclically\n// shifted by +3 within the set {x2..x8}.  x0/x1 (the ABI argument roles) and the\n// `ret`/`pc` semantics are untouched.  The set {x2..x8} is invariant, so the\n// frozen demont_p256 statement's MAYCHANGE [PC; X2..X8] remains exact.\n\n#define d0 x5\n#define d1 x6\n#define d2 x7\n#define d3 x8\n\n// Other temporaries\n\n#define u x2\n#define v x3\n#define w x4\n";

pub fn render(root: &Path) -> Result<String, String> {
    let src: PathBuf = root.join(SRC_REL);
    let text = fs::read_to_string(&src)
        .map_err(|error| format!("cannot read {}: {error}", src.display()))?;
    let count = text.matches(OLD).count();
    if count != 1 {
        return Err(format!(
            "make_permuted: expected exactly one define block in {}, found {count}",
            src.display()
        ));
    }
    Ok(text.replace(OLD, NEW))
}

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    let mut stdout = false;
    for arg in argv {
        match arg.as_str() {
            "--stdout" => stdout = true,
            "-h" | "--help" => {
                println!("usage: make_permuted.py [-h] [--stdout]");
                println!();
                println!("XCII.555: generate the register-permuted ARM `demont_p256` source.");
                return 0;
            }
            other => {
                eprintln!("make_permuted.py: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let rendered = match render(root) {
        Ok(rendered) => rendered,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    if stdout {
        print!("{rendered}");
        return 0;
    }
    let out = root.join(OUT_REL);
    if let Some(parent) = out.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(error) = fs::write(&out, &rendered) {
        eprintln!("make_permuted: cannot write {}: {error}", out.display());
        return 1;
    }
    println!(
        "wrote {} ({} bytes)",
        out.display(),
        rendered.chars().count()
    );
    0
}
