//! Axis A: rank the unsupported functional-correctness tasks by family.
//!
//! usage: axis_a_families [<coverage-fc.csv> [<out.csv>]]
//!
//! Input is the official evaluator's own coverage table (one row per
//! functional-correctness task, with `status` either `OK` or `unsupported`).
//! Output is one row per family, sorted by `priority`.
//!
//! Two kinds of column are kept apart on purpose:
//!
//! * **measured**: `unsupported`, `solved`, `routines`, `arms` — counted from the
//!   coverage table;
//! * **declared judgement**: `weight` and `rationale` — a triage weight, not a
//!   measurement. `priority = unsupported * weight` is an ordering device, and the
//!   receipt says so.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Default)]
struct Row {
    unsupported: usize,
    solved: usize,
    routines: BTreeSet<String>,
    arms: BTreeSet<String>,
}

struct Family {
    tier: u8,
    weight: usize,
    rationale: &'static str,
}

/// The longest matching verb wins, so `montmul` is not bucketed as `mul` and
/// `montsqr` is not bucketed as `sqr`. Conditional/constant-time variants are
/// kept in their own families: `optneg` is not `neg`, and `cmul` is not `mul`.
const VERBS: &[(&str, &str)] = &[
    ("montsqr", "bignum/montsqr"),
    ("montmul", "bignum/montmul"),
    ("montinv", "bignum/montinv"),
    ("montredc", "bignum/montredc"),
    ("montifier", "bignum/montifier"),
    ("emontredc", "bignum/redc"),
    ("demont", "bignum/demont"),
    ("deamont", "bignum/demont"),
    ("tomont", "bignum/tomont"),
    ("amontsqr", "bignum/montsqr"),
    ("amontmul", "bignum/montmul"),
    ("amontredc", "bignum/redc"),
    ("amontifier", "bignum/tomont"),
    ("negmodinv", "bignum/inv"),
    ("modinv", "bignum/inv"),
    ("modexp", "bignum/modexp"),
    ("modoptneg", "bignum/mod"),
    ("modsub", "bignum/mod"),
    ("modadd", "bignum/mod"),
    ("moddouble", "bignum/mod"),
    ("modifier", "bignum/mod"),
    ("mod", "bignum/mod"),
    ("invsqrt", "bignum/invsqrt"),
    ("sqrt", "bignum/sqrt"),
    ("inv", "bignum/inv"),
    ("ksqr", "bignum/sqr"),
    ("kmul", "bignum/mul"),
    ("cmul", "bignum/cmul"),
    ("madd", "bignum/mul"),
    ("muladd10", "bignum/mul"),
    ("muladd", "bignum/mul"),
    ("sqr", "bignum/sqr"),
    ("mul", "bignum/mul"),
    ("optsubadd", "bignum/opt-arith"),
    ("optsub", "bignum/opt-arith"),
    ("optadd", "bignum/opt-arith"),
    ("optneg", "bignum/conditional"),
    ("cmnegadd", "bignum/cm"),
    ("cmadd", "bignum/cm"),
    ("cmod", "bignum/cm"),
    ("add", "bignum/add"),
    ("sub", "bignum/sub"),
    ("neg", "bignum/neg"),
    ("double", "bignum/double"),
    ("half", "bignum/half"),
    ("triple", "bignum/triple"),
    ("littleendian", "bignum/byte-order"),
    ("bigendian", "bignum/byte-order"),
    ("fromlebytes", "bignum/byte-order"),
    ("tolebytes", "bignum/byte-order"),
    ("normalize", "bignum/normalize"),
    ("digit", "bignum/digit"),
    ("digitsize", "bignum/digit"),
    ("divmod10", "bignum/divide"),
    ("cdiv", "bignum/divide"),
    ("bitfield", "bignum/bitfield"),
    ("bitsize", "bignum/bits"),
    ("iszero", "bignum/predicate"),
    ("nonzero", "bignum/predicate"),
    ("coprime", "bignum/predicate"),
    ("even", "bignum/predicate"),
    ("odd", "bignum/predicate"),
    ("pow2", "bignum/bits"),
    ("shr", "bignum/bits"),
    ("shl", "bignum/bits"),
    ("copy", "bignum/copy"),
    ("mux16", "bignum/select"),
    ("mux", "bignum/select"),
    ("lt", "bignum/compare"),
    ("le", "bignum/compare"),
    ("gt", "bignum/compare"),
    ("ge", "bignum/compare"),
    ("eq", "bignum/compare"),
    ("cld", "bignum/bits"),
    ("clz", "bignum/bits"),
    ("ctd", "bignum/bits"),
    ("ctz", "bignum/bits"),
    ("of", "bignum/predicate"),
];

fn family_of(routine: &str) -> String {
    if let Some(rest) = routine.strip_prefix("bignum_") {
        for (verb, family) in VERBS {
            if rest.starts_with(verb) {
                // A verb must be followed by a separator (`_` or end), so `mod`
                // does not swallow `modifier` before the longer entry is tried.
                let boundary =
                    rest.len() == verb.len() || rest.as_bytes().get(verb.len()) == Some(&b'_');
                if boundary {
                    return (*family).to_string();
                }
            }
        }
        // The long tail is a bucket, not a family claim.
        let head = rest.split('_').next().unwrap_or(rest);
        return format!("bignum/other({head})");
    }
    if routine.starts_with("common") {
        return "common".to_string();
    }
    if routine.starts_with("aes") {
        return "aes".to_string();
    }
    if routine.starts_with("sha3") {
        return "sha3".to_string();
    }
    for prefix in [
        "edwards25519",
        "curve25519",
        "secp256k1",
        "p256",
        "p384",
        "p521",
        "sm2",
        "mlkem",
        "mldsa",
        "word",
    ] {
        if routine.starts_with(prefix) {
            return format!("curve/{prefix}");
        }
    }
    format!("other/{routine}")
}

/// A triage weight. This is a **judgement**, stated so it can be argued with, not
/// a measurement.
fn family(family: &str) -> Family {
    match family {
        // The same carry-chain recogniser class as the three solved operations.
        "bignum/double" | "bignum/half" | "bignum/triple" => Family {
            tier: 3,
            weight: 3,
            rationale: "carry-chain extension of the solved add/sub/neg recogniser",
        },
        "bignum/byte-order" | "bignum/copy" | "bignum/select" | "bignum/compare"
        | "bignum/predicate" | "bignum/bits" | "bignum/bitfield" | "bignum/digit"
        | "bignum/normalize" | "bignum/divide" => Family {
            tier: 3,
            weight: 3,
            rationale: "predicate/selection/representation: no arithmetic certificate needed",
        },
        "bignum/mod" | "bignum/tomont" | "bignum/demont" => Family {
            tier: 3,
            weight: 3,
            rationale: "modular reduction on the solved carry-chain shape",
        },
        "bignum/add" | "bignum/sub" | "bignum/neg" => Family {
            tier: 3,
            weight: 3,
            rationale: "the recogniser already solves every plain routine in this family",
        },
        "bignum/conditional" | "bignum/opt-arith" | "bignum/cm" => Family {
            tier: 3,
            weight: 3,
            rationale: "select/constant-time variant of a solved arithmetic shape",
        },
        "bignum/cmul" => Family {
            tier: 2,
            weight: 2,
            rationale: "constant-time multiply: the mul certificate plus a select layer",
        },
        // New, bounded certificate families.
        "bignum/mul" | "bignum/sqr" | "bignum/montmul" | "bignum/montsqr" | "bignum/redc"
        | "bignum/montredc" | "bignum/montifier" | "bignum/inv" | "bignum/montinv" => Family {
            tier: 2,
            weight: 2,
            rationale: "polynomial/Montgomery certificate family; bounded column identities",
        },
        "bignum/sqrt" | "bignum/invsqrt" | "bignum/modexp" => Family {
            tier: 1,
            weight: 1,
            rationale: "needs an inverse/square-root certificate plus a bound argument",
        },
        "common" => Family {
            tier: 2,
            weight: 2,
            rationale: "shared lemmas; may compose rather than need a new recogniser",
        },
        family if family.starts_with("curve/") => Family {
            tier: 1,
            weight: 1,
            rationale: "compositional verification (calls, loops, invariants)",
        },
        family if family.starts_with("bignum/other") => Family {
            tier: 2,
            weight: 2,
            rationale: "unclassified bignum verb; triage before committing",
        },
        _ => Family {
            tier: 1,
            weight: 1,
            rationale: "long-term / out of the arithmetic compiler's scope",
        },
    }
}

fn parse_line(line: &str) -> Option<(String, String, String)> {
    let mut parts = line.split(',');
    let id = parts.next()?.trim();
    let _category = parts.next()?.trim();
    let status = parts.next()?.trim();
    if id.is_empty() {
        return None;
    }
    Some((id.to_string(), status.to_string(), line.to_string()))
}

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let input = arguments
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".bench/xliii-axisA/logs/coverage-fc.csv"));
    let output = arguments.next().map(PathBuf::from);

    let text = match std::fs::read_to_string(&input) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("AXIS_A_FAIL cannot read {}: {error}", input.display());
            return ExitCode::FAILURE;
        }
    };

    let mut rows: BTreeMap<String, Row> = BTreeMap::new();
    let mut total = 0usize;
    let mut solved = 0usize;
    for (index, line) in text.lines().enumerate() {
        if index == 0 && line.starts_with("problem_id") {
            continue;
        }
        let Some((id, status, _raw)) = parse_line(line) else {
            continue;
        };
        total += 1;
        let mut segments = id.split('.');
        let arch = segments.next().unwrap_or("?");
        let routine = segments.next().unwrap_or("?");
        let family = family_of(routine);
        let row = rows.entry(family).or_default();
        row.routines.insert(format!("{arch}/{routine}"));
        row.arms.insert(arch.to_string());
        if status == "OK" {
            row.solved += 1;
            solved += 1;
        } else {
            row.unsupported += 1;
        }
    }

    let mut ranked: Vec<(String, Row)> = rows.into_iter().collect();
    ranked.sort_by(|(family_a, row_a), (family_b, row_b)| {
        let priority_a = row_a.unsupported * family(family_a).weight;
        let priority_b = row_b.unsupported * family(family_b).weight;
        priority_b
            .cmp(&priority_a)
            .then_with(|| row_b.unsupported.cmp(&row_a.unsupported))
            .then_with(|| family_a.cmp(family_b))
    });

    let mut out =
        String::from("family,tier,weight,unsupported,solved,routines,arms,priority,rationale\n");
    let mut unsupported_total = 0usize;
    for (name, row) in &ranked {
        let f = family(name);
        let priority = row.unsupported * f.weight;
        unsupported_total += row.unsupported;
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            name,
            f.tier,
            f.weight,
            row.unsupported,
            row.solved,
            row.routines.len(),
            row.arms.len(),
            priority,
            f.rationale
        ));
    }

    println!(
        "AXIS_A_FAMILIES tasks={total} solved={solved} unsupported={unsupported_total} families={}",
        ranked.len()
    );
    println!("family\ttier\tweight\tunsupported\tsolved\troutines\tarms\tpriority");
    for (name, row) in &ranked {
        let f = family(name);
        println!(
            "{name}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            f.tier,
            f.weight,
            row.unsupported,
            row.solved,
            row.routines.len(),
            row.arms.len(),
            row.unsupported * f.weight
        );
    }

    if let Some(path) = output {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(error) = std::fs::write(&path, out.as_bytes()) {
            eprintln!("AXIS_A_FAIL cannot write {}: {error}", path.display());
            return ExitCode::FAILURE;
        }
        println!("AXIS_A_OK wrote {}", path.display());
    }

    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::family_of;

    #[test]
    fn the_longest_verb_wins() {
        assert_eq!(family_of("bignum_montmul_p256"), "bignum/montmul");
        assert_eq!(family_of("bignum_montsqr_p384"), "bignum/montsqr");
        assert_eq!(family_of("bignum_montinv_p256"), "bignum/montinv");
        assert_eq!(family_of("bignum_mul_p521"), "bignum/mul");
        assert_eq!(family_of("bignum_sqr_8_16"), "bignum/sqr");
        assert_eq!(family_of("bignum_invsqrt_p25519"), "bignum/invsqrt");
        assert_eq!(family_of("bignum_inv_p256"), "bignum/inv");
    }

    #[test]
    fn conditional_variants_are_not_the_plain_operation() {
        assert_eq!(family_of("bignum_optneg_p25519"), "bignum/conditional");
        assert_eq!(family_of("bignum_optsubadd"), "bignum/opt-arith");
        assert_eq!(family_of("bignum_cmul_p256"), "bignum/cmul");
        assert_eq!(family_of("bignum_cmod"), "bignum/cm");
        assert_eq!(family_of("bignum_neg_p521"), "bignum/neg");
        assert_eq!(family_of("bignum_add_p256k1"), "bignum/add");
    }

    #[test]
    fn the_generic_routine_lands_in_its_plain_family() {
        assert_eq!(family_of("bignum_add"), "bignum/add");
        assert_eq!(family_of("bignum_sub"), "bignum/sub");
    }

    #[test]
    fn non_bignum_routines_are_grouped_by_family() {
        assert_eq!(
            family_of("edwards25519_scalarmuldouble"),
            "curve/edwards25519"
        );
        assert_eq!(family_of("p521_jscalarmul_alt"), "curve/p521");
        assert_eq!(family_of("aes_xts_encrypt"), "aes");
        assert_eq!(family_of("common_overlap"), "common");
        assert_eq!(family_of("mystery_routine"), "other/mystery_routine");
    }

    #[test]
    fn the_measured_coverage_table_adds_up() {
        let path = std::path::PathBuf::from("../.bench/xliii-axisA/logs/coverage-fc.csv");
        if !path.is_file() {
            // The bench tree is not committed; the test is skipped, not failed.
            return;
        }
        let text = std::fs::read_to_string(&path).expect("coverage table");
        let mut solved = 0usize;
        let mut unsupported = 0usize;
        for line in text.lines().skip(1) {
            let mut parts = line.split(',');
            parts.next();
            parts.next();
            match parts.next() {
                Some("OK") => solved += 1,
                Some("unsupported") => unsupported += 1,
                _ => {}
            }
        }
        assert_eq!((solved, unsupported), (36, 862));
    }
}
