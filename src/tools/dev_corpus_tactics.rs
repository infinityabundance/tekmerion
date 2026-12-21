//! Native port of `research/dev-corpus/mont/gen_tactics.py` (T11.131.6).
//! **Not on the verdict path.**

use std::fs;
use std::path::PathBuf;

use crate::tools::corpus_util::power_of_two_decimal;
use crate::tools::gen_tactics_snippets as snippets;
use crate::tools::gov_util;
use crate::tools::sha256;

pub const WIDTHS: [usize; 6] = [4, 5, 6, 7, 8, 9];
pub const VARIANTS: [&str; 4] = ["base", "profile", "opt", "opt_profile"];

fn root_dir() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

pub fn default_template_path() -> PathBuf {
    root_dir().join("research/dev-corpus/mont/montmul_n4_base.tactic")
}

pub fn default_template() -> Result<String, String> {
    fs::read_to_string(default_template_path())
        .map_err(|error| format!("cannot read montmul_n4_base.tactic: {error}"))
}

fn rep(s: &str, old: &str, new: &str, count: usize) -> Result<String, String> {
    let got = s.matches(old).count();
    if got != count {
        return Err(format!(
            "expected {count} got {got} for {}",
            gov_util::py_repr(old)
        ));
    }
    Ok(s.replace(old, new))
}

fn replace_once(text: &str, old: &str, new: &str, what: &str) -> Result<String, String> {
    let got = text.matches(old).count();
    if got != 1 {
        return Err(format!(
            "variant transform: expected 1 occurrence for {what}, got {got}"
        ));
    }
    Ok(text.replace(old, new))
}

fn b_pow(k: usize) -> String {
    power_of_two_decimal(64 * k as u32)
}

pub fn power_block(n: usize) -> String {
    let lines: Vec<String> = (1..=n)
        .map(|k| {
            let val = b_pow(k);
            let exp = 64 * k;
            format!(
                "  let p{k} = prove(`(&2:real) pow {exp} = &{val}`,\n      REWRITE_TAC[REAL_OF_NUM_POW; ARITH_RULE `2 EXP {exp} = {val}`]) in"
            )
        })
        .collect();
    format!("{}\n", lines.join("\n"))
}

fn outer_weighted(xs: &[String]) -> String {
    let mut parts = vec![xs[0].clone()];
    for k in 1..xs.len() {
        parts.push(format!("&{}*{}", b_pow(k), xs[k]));
    }
    parts.join(" + ")
}

pub fn digit_block(n: usize) -> String {
    let xs: Vec<String> = (0..n).map(|k| format!("x{k}")).collect();
    let params = xs
        .iter()
        .map(|x| format!("{x}:real"))
        .collect::<Vec<_>>()
        .join(" ");
    let outer = outer_weighted(&xs);
    let mut chain = format!("x{}", n - 1);
    for k in (0..=(n - 2)).rev() {
        chain = format!("if i = {k} then x{k} else {chain}");
    }
    format!(
        "  let digit{n} = prove(\n    `!{params}.\n       ({outer}) =\n       sum (0..{}) (\\i. (&18446744073709551616:real) pow i *\n          ({chain}))`,\n    REPEAT GEN_TAC THEN\n    CONV_TAC (RAND_CONV (DEPTH_CONV (EXPAND_SUM_CONV THENC TRY_CONV BETA_CONV))) THEN\n    CONV_TAC NUM_REDUCE_CONV THEN\n    SIMP_TAC[COND_CLAUSES] THEN\n    REWRITE_TAC[real_pow] THEN\n    CONV_TAC REAL_RING) in\n",
        n - 1
    )
}

pub fn prod_block(n: usize) -> String {
    let xs: Vec<String> = (0..n).map(|k| format!("x{k}")).collect();
    let ys: Vec<String> = (0..n).map(|k| format!("y{k}")).collect();
    let params = xs
        .iter()
        .chain(ys.iter())
        .map(|x| format!("{x}:real"))
        .collect::<Vec<_>>()
        .join(" ");
    let lhs = format!(
        "({}) *\n       ({})",
        outer_weighted(&xs),
        outer_weighted(&ys)
    );
    let mut terms = Vec::new();
    for k in 0..(2 * n - 1) {
        let lo = k.saturating_sub(n - 1);
        let hi = k.min(n - 1);
        let mut pairs = Vec::new();
        for i in lo..=hi {
            let j = k - i;
            pairs.push(format!("x{i}*y{j}"));
        }
        let inner = pairs.join(" + ");
        if k == 0 {
            terms.push(inner);
        } else {
            terms.push(format!("&{}*({inner})", b_pow(k)));
        }
    }
    let rhs = terms.join(" +\n       ");
    format!(
        "  let prod{n} = prove(\n    `!{params}.\n       {lhs} =\n       {rhs}`,\n    REPEAT GEN_TAC THEN\n    REWRITE_TAC[digit{n}] THEN\n    REWRITE_TAC[SUM_MUL_SUM_WEIGHTED] THEN\n    CONV_TAC (DEPTH_CONV (EXPAND_SUM_CONV THENC TRY_CONV BETA_CONV)) THEN\n    CONV_TAC NUM_REDUCE_CONV THEN\n    SIMP_TAC[COND_CLAUSES] THEN\n    REWRITE_TAC[real_pow] THEN\n    CONV_TAC REAL_RING) in\n"
    )
}

pub fn generate_base_with_template(template: &str, n: usize) -> Result<String, String> {
    if !WIDTHS.contains(&n) {
        return Err(format!(
            "width {n} is outside the constructed range (4, 5, 6, 7, 8, 9)"
        ));
    }
    if n == 4 {
        return Ok(template.to_string());
    }
    let start = template
        .find("  let p1 = prove(")
        .ok_or_else(|| "template missing p1".to_string())?;
    let end = template
        .find("  let VW_M = prove(")
        .ok_or_else(|| "template missing VW_M".to_string())?;
    let mut s = format!(
        "{}{}{}{}{}",
        &template[..start],
        power_block(n),
        digit_block(n),
        prod_block(n),
        &template[end..]
    );
    let table: &[(&str, &str, usize)] = match n {
        5 => snippets::BASE_REPLACEMENTS_5,
        6 => snippets::BASE_REPLACEMENTS_6,
        7 => snippets::BASE_REPLACEMENTS_7,
        8 => snippets::BASE_REPLACEMENTS_8,
        9 => snippets::BASE_REPLACEMENTS_9,
        _ => unreachable!(),
    };
    for (old, new, count) in table {
        s = rep(&s, old, new, *count)?;
    }
    Ok(s)
}

fn instrument_profile(mut text: String) -> Result<String, String> {
    for (index, (old, new)) in snippets::PROFILE_REPLACEMENTS.iter().enumerate() {
        let what = match index {
            0 => "prof definition",
            1 => "derive start",
            2 => "after nths",
            3 => "after splits",
            4 => "after cells",
            5 => "after pins",
            6 => "after lows",
            7 => "after bnds",
            8 => "before rounds",
            9 => "after round data",
            10 => "after rounds",
            11 => "after pcells",
            12 => "after rows",
            13 => "after prod",
            14 => "after final hyps",
            15 => "correction cell entries",
            16 => "correction add entries",
            17 => "correction before apply",
            18 => "correction done",
            19 => "final tactic",
            20 => "correction start",
            21 => "linear_prove prove",
            _ => "profile transform",
        };
        text = replace_once(&text, old, new, what)?;
    }
    Ok(text)
}

fn optimise(mut text: String) -> Result<String, String> {
    for (index, (old, new)) in snippets::OPT_REPLACEMENTS.iter().enumerate() {
        if index == 0 {
            // Python: `if old_scan in text:` (n=9 already carries the lazy scan).
            if text.contains(old) {
                text = replace_once(&text, old, new, "boundary lazy scan")?;
            }
            continue;
        }
        let what = match index {
            1 => "remove late split_ths",
            2 => "early split_ths",
            3 => "cell_derived count",
            4 => "pin count",
            5 => "bnds counts",
            6 => "top zeros counter",
            7 => "top zeros print",
            8 => "derived total counts",
            9 => "pop assumptions",
            _ => "optimise transform",
        };
        text = replace_once(&text, old, new, what)?;
    }
    Ok(text)
}

pub fn generate_tactic_with_template(
    template: &str,
    n: usize,
    variant: &str,
) -> Result<String, String> {
    let text = generate_base_with_template(template, n)?;
    match variant {
        "base" => Ok(text),
        "profile" => instrument_profile(text),
        "opt" => optimise(text),
        "opt_profile" => optimise(text).and_then(instrument_profile),
        other => Err(format!("unknown variant {}", gov_util::py_repr(other))),
    }
}

pub fn generate_tactic(n: usize, variant: &str) -> Result<String, String> {
    let template = default_template()?;
    generate_tactic_with_template(&template, n, variant)
}

pub fn run_gen_tactics(argv: &[String]) -> i32 {
    let mut widths: Vec<i64> = Vec::new();
    let mut out: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut variant = "base".to_string();
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if let Some(value) = arg.strip_prefix("--width=") {
            match value.parse::<i64>() {
                Ok(v) => {
                    widths.push(v);
                    i += 1;
                }
                Err(_) => {
                    eprintln!("gen_tactics: error: argument --width: invalid int value: '{value}'");
                    return 2;
                }
            }
        } else if let Some(value) = arg.strip_prefix("--out=") {
            out = Some(PathBuf::from(value));
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--out-dir=") {
            out_dir = Some(PathBuf::from(value));
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--variant=") {
            variant = value.to_string();
            i += 1;
        } else if matches!(arg, "--width" | "--out" | "--out-dir" | "--variant") {
            if i + 1 >= argv.len() {
                eprintln!("gen_tactics: error: argument {arg}: expected one argument");
                return 2;
            }
            let value = argv[i + 1].clone();
            i += 2;
            match arg {
                "--width" => {
                    match value.parse::<i64>() {
                        Ok(v) => widths.push(v),
                        Err(_) => {
                            eprintln!("gen_tactics: error: argument --width: invalid int value: '{value}'");
                            return 2;
                        }
                    }
                }
                "--out" => out = Some(PathBuf::from(value)),
                "--out-dir" => out_dir = Some(PathBuf::from(value)),
                "--variant" => variant = value,
                _ => unreachable!(),
            }
        } else if arg == "-h" || arg == "--help" {
            println!("usage: gen_tactics [--width N ...] [--out FILE | --out-dir DIR] [--variant base|profile|opt|opt_profile]");
            return 0;
        } else {
            eprintln!("gen_tactics: error: unrecognized arguments: {arg}");
            return 2;
        }
    }
    if !VARIANTS.contains(&variant.as_str()) {
        eprintln!(
            "gen_tactics: error: argument --variant: invalid choice: '{}' (choose from 'base', 'profile', 'opt', 'opt_profile')",
            variant
        );
        return 2;
    }
    let widths_u: Vec<usize> = if widths.is_empty() {
        WIDTHS.to_vec()
    } else {
        let mut out_widths = Vec::new();
        for n in &widths {
            if !WIDTHS.contains(&(*n as usize)) || *n < 4 {
                eprintln!(
                    "gen_tactics: error: width {} is outside the (4, 5, 6, 7, 8, 9)",
                    n
                );
                return 2;
            }
            out_widths.push(*n as usize);
        }
        out_widths
    };
    if out.is_some() && (out_dir.is_some() || widths_u.len() != 1) {
        eprintln!("gen_tactics: error: --out requires exactly one --width and cannot be combined with --out-dir");
        return 2;
    }
    if let Some(dir) = &out_dir {
        if let Err(error) = fs::create_dir_all(dir) {
            eprintln!("gen_tactics: {error}");
            return 1;
        }
    }
    let template = match default_template() {
        Ok(text) => text,
        Err(error) => {
            eprintln!("gen_tactics: {error}");
            return 1;
        }
    };
    for n in widths_u {
        let text = match generate_tactic_with_template(&template, n, &variant) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("gen_tactics: {error}");
                return 1;
            }
        };
        let data = text.as_bytes();
        let digest = sha256::hex(data);
        if let Some(path) = &out {
            if let Err(error) = fs::write(path, data) {
                eprintln!("gen_tactics: {error}");
                return 1;
            }
            println!(
                "wrote {} {} bytes sha256={digest}",
                path.display(),
                data.len()
            );
        } else if let Some(dir) = &out_dir {
            let path = dir.join(format!("montmul_n{n}.tactic"));
            if let Err(error) = fs::write(&path, data) {
                eprintln!("gen_tactics: {error}");
                return 1;
            }
            println!(
                "wrote {} {} bytes sha256={digest}",
                path.display(),
                data.len()
            );
        } else {
            print!("{text}");
        }
    }
    0
}
