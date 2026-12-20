//! Coverage lattice builder (T11.131.2a port of `tools/coverage_lattice.py`).
//! **Not on the verdict path.**
//!
//! Derives, for every unsupported Axis A ledger row, the declared capability
//! set from the documented op/family mapping and prioritises capabilities by
//! `(unsupported targets requiring the capability) / (estimated effort)`. It is
//! a planning artefact: it never edits the ledger and never claims a target is
//! closable. Effort weights are declared judgements, not measurements.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::json::Json;
use crate::tools::sha256;

pub const VOCABULARY: &[(&str, i64, &str)] = &[
    (
        "carry-conservation",
        3,
        "limb-wise carry/borrow conserves the integer across the chain",
    ),
    (
        "operand-exhaustion",
        5,
        "every operand length/shape or recursive split is covered",
    ),
    (
        "padding",
        2,
        "partial top limb or packing words are shown ignored or bounded",
    ),
    (
        "product-channel",
        4,
        "64x64->128 low/high product decomposition and its sign",
    ),
    (
        "positional-weight",
        3,
        "schoolbook B^(i+j) weight / decoded index relation",
    ),
    (
        "nested-induction",
        6,
        "one or more loops, or nested loops, need inductive summaries",
    ),
    (
        "modular-reduction",
        5,
        "reduction modulo a fixed modulus (Montgomery/pseudo-Mersenne)",
    ),
    (
        "quotient-witness",
        6,
        "an existential quotient/remainder or modulus multiple is synthesised",
    ),
    (
        "lane-semantics",
        5,
        "vector/lane/word-parallel state (SIMD, Keccak lanes, AES round)",
    ),
    (
        "abi-region",
        2,
        "memory region, length and aliasing/overflow ABI conditions",
    ),
    (
        "relational",
        2,
        "boolean/select/conditional behaviour (compare, cneg, select)",
    ),
    (
        "range",
        3,
        "numeric range/overflow bound on a result (0 <= out < p, no wrap)",
    ),
];

pub fn cap_effort(name: &str) -> Option<i64> {
    VOCABULARY
        .iter()
        .find(|(cap, _, _)| *cap == name)
        .map(|(_, effort, _)| *effort)
}

pub fn cap_order(name: &str) -> Option<usize> {
    VOCABULARY.iter().position(|(cap, _, _)| *cap == name)
}

pub fn op_caps(op: &str) -> Option<&'static [&'static str]> {
    Some(match op {
        "aes" => &[
            "padding",
            "nested-induction",
            "lane-semantics",
            "abi-region",
            "range",
        ],
        "amontifier" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "amontmul" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "amontredc" => &[
            "carry-conservation",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "amontsqr" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "bitfield" => &["abi-region", "relational", "range"],
        "cdiv" => &["operand-exhaustion", "quotient-witness", "range"],
        "cmadd" => &["carry-conservation", "relational", "range"],
        "cmnegadd" => &["carry-conservation", "relational", "range"],
        "cmod" => &[
            "carry-conservation",
            "modular-reduction",
            "quotient-witness",
            "relational",
            "range",
        ],
        "cmul" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "relational",
            "range",
        ],
        "coprime" => &["operand-exhaustion", "quotient-witness", "relational"],
        "copy" => &["abi-region", "relational"],
        "curve25519" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "range",
        ],
        "deamont" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "demont" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "divmod10" => &["operand-exhaustion", "quotient-witness", "range"],
        "edwards25519" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "range",
        ],
        "emontredc" => &[
            "carry-conservation",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "inv" => &[
            "carry-conservation",
            "nested-induction",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "invsqrt" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "nested-induction",
            "modular-reduction",
            "range",
        ],
        "kmul" => &[
            "carry-conservation",
            "operand-exhaustion",
            "product-channel",
            "positional-weight",
            "nested-induction",
            "range",
        ],
        "ksqr" => &[
            "carry-conservation",
            "operand-exhaustion",
            "product-channel",
            "positional-weight",
            "nested-induction",
            "range",
        ],
        "madd" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "nested-induction",
            "range",
        ],
        "mldsa" => &[
            "product-channel",
            "nested-induction",
            "modular-reduction",
            "lane-semantics",
            "range",
        ],
        "mlkem" => &[
            "product-channel",
            "nested-induction",
            "modular-reduction",
            "lane-semantics",
            "range",
        ],
        "mod" => &[
            "carry-conservation",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "modexp" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "nested-induction",
            "modular-reduction",
            "range",
        ],
        "modifier" => &[
            "carry-conservation",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "modinv" => &[
            "carry-conservation",
            "nested-induction",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "montifier" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "montinv" => &[
            "carry-conservation",
            "nested-induction",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "montmul" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "montredc" => &[
            "carry-conservation",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "montsqr" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "mul" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "range",
        ],
        "muladd10" => &["carry-conservation", "product-channel", "range"],
        "mux16" => &["abi-region", "relational"],
        "negmodinv" => &[
            "carry-conservation",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "normalize" => &["carry-conservation", "relational", "range"],
        "optneg" => &["carry-conservation", "relational", "range"],
        "optsubadd" => &["carry-conservation", "relational", "range"],
        "p256" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "range",
        ],
        "p384" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "range",
        ],
        "p521" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "range",
        ],
        "secp256k1" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "range",
        ],
        "sha3" => &["nested-induction", "lane-semantics", "abi-region", "range"],
        "sm2" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "range",
        ],
        "sqr" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "range",
        ],
        "sqrt" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "nested-induction",
            "modular-reduction",
            "range",
        ],
        "tomont" => &[
            "carry-conservation",
            "product-channel",
            "positional-weight",
            "modular-reduction",
            "quotient-witness",
            "range",
        ],
        "word" => &[],
        _ => return None,
    })
}

pub const CURVE_OPS: &[&str] = &[
    "edwards25519",
    "curve25519",
    "p256",
    "p384",
    "p521",
    "sm2",
    "secp256k1",
];

pub const SCALAR_FAMILY_TOKENS: &[&str] = &[
    "scalarmul",
    "ladderstep",
    "jscalarmul",
    "montjscalarmul",
    "pxscalarmul",
    "x25519",
    "scalarmulbase",
    "scalarmuldouble",
];

pub const BYTE_FAMILY_TOKENS: &[&str] = &[
    "encode",
    "decode",
    "tobytes",
    "frombytes",
    "unpack",
    "_byte",
    "row_from_table",
    "xts",
];

pub fn capabilities_for(op: &str, family: &str) -> Result<Vec<String>, String> {
    let Some(base) = op_caps(op) else {
        return Err(format!("no capability mapping for op {}", py_repr(op)));
    };
    let mut caps: std::collections::BTreeSet<String> =
        base.iter().map(|cap| (*cap).to_string()).collect();
    let add = |caps: &mut std::collections::BTreeSet<String>, name: &str| {
        caps.insert(name.to_string());
    };
    if SCALAR_FAMILY_TOKENS
        .iter()
        .any(|token| family.contains(token))
    {
        add(&mut caps, "nested-induction");
    }
    if BYTE_FAMILY_TOKENS
        .iter()
        .any(|token| family.contains(token))
    {
        add(&mut caps, "abi-region");
    }
    if family.contains("decode") || family.contains("use_hint") || family.contains("caddq") {
        add(&mut caps, "relational");
    }
    if family.contains("rej_uniform") {
        for cap in [
            "abi-region",
            "nested-induction",
            "operand-exhaustion",
            "quotient-witness",
        ] {
            add(&mut caps, cap);
        }
    }
    if family.contains("reduce") {
        for cap in ["modular-reduction", "range"] {
            add(&mut caps, cap);
        }
    }
    if ["tobytes", "frombytes", "unpack"]
        .iter()
        .any(|token| family.contains(token))
    {
        add(&mut caps, "padding");
    }
    if family.contains("pointwise_acc") {
        add(&mut caps, "nested-induction");
    }
    if family.contains("mulcache") {
        for cap in ["modular-reduction", "product-channel", "range"] {
            add(&mut caps, cap);
        }
    }
    if family.contains("divstep59") {
        for cap in ["operand-exhaustion", "quotient-witness", "range"] {
            add(&mut caps, cap);
        }
    }
    if family.contains("recip") {
        for cap in ["quotient-witness", "range"] {
            add(&mut caps, cap);
        }
    }
    if family.contains("25519")
        || family.contains("521")
        || matches!(op, "edwards25519" | "curve25519" | "p521")
    {
        add(&mut caps, "padding");
    }
    Ok(caps.into_iter().collect())
}

fn py_repr(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

pub fn blockers_for(op: &str, arch: &str, task: &str, family: &str) -> Vec<String> {
    let mut blockers: Vec<String> = Vec::new();
    if op == "madd" {
        if arch == "arm" {
            blockers.extend(
                ["T11.26.1", "T11.25.7", "T11.23.5"]
                    .iter()
                    .map(|s| (*s).to_string()),
            );
        } else {
            blockers.extend(["T11.26.2", "T11.23.5"].iter().map(|s| (*s).to_string()));
        }
    }
    if task.to_lowercase().contains("sealed") || family.to_lowercase().contains("sealed") {
        blockers.push("T11.23.10".to_string());
    }
    let mut seen = std::collections::BTreeSet::new();
    blockers.retain(|item| seen.insert(item.clone()));
    blockers
}

pub fn difficulty(caps: &[String]) -> i64 {
    caps.iter().filter_map(|cap| cap_effort(cap)).sum::<i64>()
}

pub fn ordered_caps(caps: &[String]) -> Vec<String> {
    let mut ordered = caps.to_vec();
    ordered.sort_by_key(|cap| cap_order(cap).unwrap_or(usize::MAX));
    ordered
}

pub fn read_rows(path: &Path) -> Result<Vec<BTreeMap<String, String>>, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    csv::parse_dicts(&text)
}

pub fn build(
    rows: &[BTreeMap<String, String>],
    expect_unsupported: Option<i64>,
) -> Result<Vec<BTreeMap<String, String>>, String> {
    let unsupported: Vec<&BTreeMap<String, String>> = rows
        .iter()
        .filter(|row| row.get("status").map(String::as_str) == Some("unsupported"))
        .collect();
    if let Some(expected) = expect_unsupported {
        if unsupported.len() as i64 != expected {
            return Err(format!(
                "refusing: expected {expected} unsupported rows, found {}",
                unsupported.len()
            ));
        }
    }
    let mut lattice = Vec::new();
    for row in unsupported {
        let op = row.get("op").cloned().unwrap_or_default();
        let family = row.get("family").cloned().unwrap_or_default();
        let task = row.get("task").cloned().unwrap_or_default();
        let arch = row.get("arch").cloned().unwrap_or_default();
        let caps =
            capabilities_for(&op, &family).map_err(|error| format!("refusing: {task}: {error}"))?;
        let unknown: Vec<&String> = caps
            .iter()
            .filter(|cap| cap_effort(cap).is_none())
            .collect();
        if !unknown.is_empty() {
            let mut sorted = unknown.clone();
            sorted.sort();
            let list: Vec<String> = sorted.iter().map(|cap| py_repr(cap)).collect();
            return Err(format!(
                "refusing: {task}: capabilities outside vocabulary [{}]",
                list.join(", ")
            ));
        }
        if caps.is_empty() {
            return Err(format!("refusing: {task}: empty capability set"));
        }
        let ordered = ordered_caps(&caps);
        let mut out = BTreeMap::new();
        out.insert("task".to_string(), task.clone());
        out.insert("arch".to_string(), arch.clone());
        out.insert("op".to_string(), op.clone());
        out.insert("family".to_string(), family.clone());
        out.insert("required_capabilities".to_string(), ordered.join(";"));
        out.insert(
            "blocked_by".to_string(),
            blockers_for(&op, &arch, &task, &family).join(";"),
        );
        out.insert("est_difficulty".to_string(), difficulty(&caps).to_string());
        lattice.push(out);
    }
    lattice.sort_by(|a, b| {
        (
            a.get("op").cloned().unwrap_or_default(),
            a.get("arch").cloned().unwrap_or_default(),
            a.get("task").cloned().unwrap_or_default(),
        )
            .cmp(&(
                b.get("op").cloned().unwrap_or_default(),
                b.get("arch").cloned().unwrap_or_default(),
                b.get("task").cloned().unwrap_or_default(),
            ))
    });
    Ok(lattice)
}

pub const COLUMNS: &[&str] = &[
    "task",
    "arch",
    "op",
    "family",
    "required_capabilities",
    "blocked_by",
    "est_difficulty",
];

pub fn write_csv(path: &Path, lattice: &[BTreeMap<String, String>]) -> Result<(), String> {
    let mut out = String::new();
    let header: Vec<String> = COLUMNS.iter().map(|c| (*c).to_string()).collect();
    for (index, field) in header.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&csv::escape_field(field));
    }
    out.push_str("\r\n");
    for row in lattice {
        for (index, column) in COLUMNS.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&csv::escape_field(
                row.get(*column).map(String::as_str).unwrap_or(""),
            ));
        }
        out.push_str("\r\n");
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    fs::write(path, out).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

#[derive(Debug, Clone)]
pub struct Priority {
    pub capability: String,
    pub targets: i64,
    pub rarest: i64,
    pub frontier: i64,
    pub effort: i64,
    pub ratio: f64,
}

#[derive(Debug, Clone)]
pub struct Stats {
    pub rows: usize,
    pub per_op: BTreeMap<String, i64>,
    pub per_cap: BTreeMap<String, i64>,
    pub rarest: BTreeMap<String, i64>,
    pub frontier: BTreeMap<String, i64>,
    pub priorities: Vec<Priority>,
    pub blocked: BTreeMap<String, i64>,
    pub difficulty_hist: BTreeMap<i64, i64>,
}

pub fn summarise(lattice: &[BTreeMap<String, String>]) -> Stats {
    let mut per_op: BTreeMap<String, i64> = BTreeMap::new();
    let mut per_cap: BTreeMap<String, i64> = BTreeMap::new();
    let mut rows_caps: Vec<Vec<String>> = Vec::new();
    for row in lattice {
        *per_op
            .entry(row.get("op").cloned().unwrap_or_default())
            .or_insert(0) += 1;
        let caps: Vec<String> = row
            .get("required_capabilities")
            .cloned()
            .unwrap_or_default()
            .split(';')
            .map(str::to_string)
            .collect();
        for cap in &caps {
            *per_cap.entry(cap.clone()).or_insert(0) += 1;
        }
        rows_caps.push(caps);
    }
    let mut rarest: BTreeMap<String, i64> = BTreeMap::new();
    let mut frontier: BTreeMap<String, i64> = BTreeMap::new();
    for caps in &rows_caps {
        if caps.is_empty() {
            continue;
        }
        let minimum = caps
            .iter()
            .map(|cap| per_cap.get(cap).copied().unwrap_or(0))
            .min()
            .unwrap_or(0);
        let maximum = caps
            .iter()
            .map(|cap| cap_effort(cap).unwrap_or(0))
            .max()
            .unwrap_or(0);
        for cap in caps {
            if per_cap.get(cap).copied().unwrap_or(0) == minimum {
                *rarest.entry(cap.clone()).or_insert(0) += 1;
            }
            if cap_effort(cap).unwrap_or(0) == maximum {
                *frontier.entry(cap.clone()).or_insert(0) += 1;
            }
        }
    }
    let mut priorities: Vec<Priority> = VOCABULARY
        .iter()
        .map(|(cap, effort, _)| {
            let targets = per_cap.get(*cap).copied().unwrap_or(0);
            Priority {
                capability: (*cap).to_string(),
                targets,
                rarest: rarest.get(*cap).copied().unwrap_or(0),
                frontier: frontier.get(*cap).copied().unwrap_or(0),
                effort: *effort,
                ratio: targets as f64 / *effort as f64,
            }
        })
        .collect();
    priorities.sort_by(|a, b| {
        b.ratio
            .partial_cmp(&a.ratio)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.capability.cmp(&b.capability))
    });
    let mut blocked: BTreeMap<String, i64> = BTreeMap::new();
    for row in lattice {
        for item in row
            .get("blocked_by")
            .map(String::as_str)
            .unwrap_or("")
            .split(';')
        {
            if !item.is_empty() {
                *blocked.entry(item.to_string()).or_insert(0) += 1;
            }
        }
    }
    let mut difficulty_hist: BTreeMap<i64, i64> = BTreeMap::new();
    for row in lattice {
        let units = row
            .get("est_difficulty")
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(0);
        *difficulty_hist.entry(units).or_insert(0) += 1;
    }
    Stats {
        rows: lattice.len(),
        per_op,
        per_cap,
        rarest,
        frontier,
        priorities,
        blocked,
        difficulty_hist,
    }
}

fn sorted_desc_count(map: &BTreeMap<String, i64>) -> Vec<(String, i64)> {
    let mut items: Vec<(String, i64)> = map.iter().map(|(k, v)| (k.clone(), *v)).collect();
    items.sort_by(|a, b| (-a.1, &a.0).cmp(&(-b.1, &b.0)));
    items
}

pub fn write_markdown(
    path: &Path,
    _lattice: &[BTreeMap<String, String>],
    stats: &Stats,
    source_hash: &str,
) -> Result<(), String> {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Coverage lattice (T11.23.8)".to_string());
    lines.push(String::new());
    lines.push(
        "Generated from `research/axis-a/coverage.csv` by `tools/coverage_lattice.py`.".to_string(),
    );
    lines.push(format!("Source SHA-256: `{source_hash}`."));
    lines.push(format!(
        "Rows: **{}** unsupported targets (one row each).",
        stats.rows
    ));
    lines.push(String::new());
    lines.push("## Method".to_string());
    lines.push(String::new());
    lines.push(
        "- `required_capabilities` is derived by the documented `OP_CAPS` and family rules in "
            .to_string()
            + "`tools/coverage_lattice.py`. It is not hand-typed per target.",
    );
    lines.push(format!(
        "- `est_difficulty` is the sum of the declared effort weights in the vocabulary; it is an {}",
        "**estimate**, not a measurement."
    ));
    lines.push([
        "- The counts below are computed from the CSV and its mapping. `targets` is the number of ",
        "unsupported rows that list the capability; `rarest` counts only rows in which that ",
        "capability is the least-common one (a sharper lower bound). Neither is a claim that a ",
        "target is closable.",
    ]
    .concat());
    lines.push(String::new());
    lines.push("## Declared vocabulary and effort weights".to_string());
    lines.push(String::new());
    lines.push("| capability | effort | rationale |".to_string());
    lines.push("|---|---:|---|".to_string());
    for (name, effort, why) in VOCABULARY {
        lines.push(format!("| `{name}` | {effort} | {why} |"));
    }
    lines.push(String::new());
    lines.push("## Count per operation".to_string());
    lines.push(String::new());
    lines.push("| op | unsupported targets |".to_string());
    lines.push("|---|---:|".to_string());
    for (op, count) in sorted_desc_count(&stats.per_op) {
        lines.push(format!("| `{op}` | {count} |"));
    }
    lines.push(String::new());
    lines.push("## Count per capability".to_string());
    lines.push(String::new());
    lines.push("| capability | targets | rarest rows | frontier rows | effort |".to_string());
    lines.push("|---|---:|---:|---:|---:|".to_string());
    let mut vocab_sorted: Vec<(&str, i64)> = VOCABULARY
        .iter()
        .map(|(name, _, _)| (*name, stats.per_cap.get(*name).copied().unwrap_or(0)))
        .collect();
    vocab_sorted.sort_by(|a, b| (-a.1, a.0).cmp(&(-b.1, b.0)));
    for (cap, targets) in vocab_sorted {
        lines.push(format!(
            "| `{cap}` | {targets} | {} | {} | {} |",
            stats.rarest.get(cap).copied().unwrap_or(0),
            stats.frontier.get(cap).copied().unwrap_or(0),
            cap_effort(cap).unwrap_or(0)
        ));
    }
    lines.push(String::new());
    lines.push("## Priority: targets / estimated effort".to_string());
    lines.push(String::new());
    lines.push("| rank | capability | targets | rarest | frontier | effort | ratio |".to_string());
    lines.push("|---:|---|---:|---:|---:|---:|---:|".to_string());
    for (index, item) in stats.priorities.iter().enumerate() {
        lines.push(format!(
            "| {} | `{}` | {} | {} | {} | {} | {:.2} |",
            index + 1,
            item.capability,
            item.targets,
            item.rarest,
            item.frontier,
            item.effort,
            item.ratio
        ));
    }
    lines.push(String::new());
    lines.push([
        "The ratio is the requested ordering device. `targets` is an upper bound on unlocked ",
        "targets (a shared capability is listed by many rows); `rarest` and `frontier` are ",
        "sharper lower bounds. `rarest` is 0 for a capability that is never the sole ",
        "bottleneck; `frontier` counts rows where it is the hardest required capability. ",
        "`padding` (effort 2) ranks above `product-channel` (effort 4) precisely because it is ",
        "cheap and shared, not because it is more fundamental.",
    ]
    .concat());
    lines.push(String::new());
    let mut frontier_order: Vec<&Priority> = stats
        .priorities
        .iter()
        .filter(|item| item.frontier != 0)
        .collect();
    frontier_order.sort_by(|a, b| (-a.frontier, &a.capability).cmp(&(-b.frontier, &b.capability)));
    lines.push(format!(
        "Read as *where the hard work is* (rows in which the capability is the highest-effort requirement), the order is: {}. This is the actionable companion to the ratio list: the ratio list says where a unit of effort has the widest reach, while the frontier list says which capability actually has to be built to close the largest number of hard targets.",
        frontier_order
            .iter()
            .map(|item| format!("`{}` ({})", item.capability, item.frontier))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    lines.push(String::new());
    lines.push("## Estimated difficulty distribution".to_string());
    lines.push(String::new());
    lines.push("| summed effort units | targets |".to_string());
    lines.push("|---:|---:|".to_string());
    for (units, count) in &stats.difficulty_hist {
        lines.push(format!("| {units} | {count} |"));
    }
    lines.push(String::new());
    lines.push("These are sums of the declared weights, not clock estimates.".to_string());
    lines.push(String::new());
    lines.push("## Blockers".to_string());
    lines.push(String::new());
    if !stats.blocked.is_empty() {
        lines.push("| TODO id | rows |".to_string());
        lines.push("|---|---:|".to_string());
        for (todo, count) in &stats.blocked {
            lines.push(format!("| `{todo}` | {count} |"));
        }
    } else {
        lines.push("No open TODO id is recorded for any row.".to_string());
    }
    lines.push(String::new());
    lines.push(
        [
            "`blocked_by` is populated only where TODO.md already names an open item. An empty ",
            "field means no single open id is on record, not that the row is unblocked. ",
            "`T11.23.10` (Tekmerion-Sealed) is a release gate, not a capability of an ordinary ",
            "s2n-bignum task; no ledger row is a sealed task, so it appears only if a future row ",
            "names one.",
        ]
        .concat(),
    );
    lines.push(String::new());
    lines.push("## Caveats".to_string());
    lines.push(String::new());
    lines.push(
        "- The lattice does not modify `coverage.csv` and does not mark any task closable."
            .to_string(),
    );
    lines.push(
        "- `est_difficulty` and the effort weights are declared judgements, not measurements."
            .to_string(),
    );
    lines.push(
        [
            "- The mapping is op/family-level. Two routines with the same op/family share a ",
            "capability set even if their instruction schedules differ; the decoded-schedule ",
            "invariant is a separate obligation (T11.26.1).",
        ]
        .concat(),
    );
    lines.push(
        [
            "- `rarest` allocates tied rows to every tied capability, so its column does not sum ",
            "to the row count.",
        ]
        .concat(),
    );
    lines.push(String::new());
    let text = lines.join("\n");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

pub fn print_summary(stats: &Stats) {
    println!("LATTICE_ROWS {}", stats.rows);
    println!("PER_OP");
    for (op, count) in sorted_desc_count(&stats.per_op) {
        println!("  {op}\t{count}");
    }
    println!("PER_CAPABILITY");
    for (cap, _, _) in VOCABULARY {
        println!(
            "  {cap}\ttargets={}\trarest={}",
            stats.per_cap.get(*cap).copied().unwrap_or(0),
            stats.rarest.get(*cap).copied().unwrap_or(0)
        );
    }
    println!("PRIORITY");
    for (index, item) in stats.priorities.iter().enumerate() {
        println!(
            "  {}\t{}\ttargets={}\trarest={}\tfrontier={}\teffort={}\tratio={:.2}",
            index + 1,
            item.capability,
            item.targets,
            item.rarest,
            item.frontier,
            item.effort,
            item.ratio
        );
    }
    println!("DIFFICULTY_HIST");
    for (units, count) in &stats.difficulty_hist {
        println!("  {units}\t{count}");
    }
    println!("BLOCKERS");
    for (todo, count) in &stats.blocked {
        println!("  {todo}\t{count}");
    }
}

pub struct BuildOutcome {
    pub stats: Stats,
    pub lattice: Vec<BTreeMap<String, String>>,
    pub source_hash: String,
}

pub fn run_build(
    repo_root: &Path,
    coverage: &Path,
    out_csv: &Path,
    out_md: &Path,
    expect_unsupported: Option<i64>,
) -> Result<BuildOutcome, String> {
    let _ = repo_root;
    let bytes = fs::read(coverage)
        .map_err(|error| format!("cannot read {}: {error}", coverage.display()))?;
    let source_hash = sha256::hex(&bytes);
    let rows = read_rows(coverage)?;
    let lattice = build(&rows, expect_unsupported)?;
    write_csv(out_csv, &lattice)?;
    let stats = summarise(&lattice);
    write_markdown(out_md, &lattice, &stats, &source_hash)?;
    Ok(BuildOutcome {
        stats,
        lattice,
        source_hash,
    })
}

pub fn run_cli(argv: &[String], repo_root: &Path) -> i32 {
    let default_coverage = repo_root.join("research/axis-a/coverage.csv");
    let default_csv = repo_root.join("research/axis-a/coverage-lattice.csv");
    let default_md = repo_root.join("research/axis-a/coverage-lattice.md");
    let mut coverage = default_coverage;
    let mut out_csv = default_csv;
    let mut out_md = default_md;
    let mut expect: Option<i64> = None;
    let mut print_stats = false;
    let mut index = 0;
    while index < argv.len() {
        let token = &argv[index];
        let mut take = |name: &str| -> Option<String> {
            index += 1;
            if index < argv.len() {
                Some(argv[index].clone())
            } else {
                eprintln!("coverage_lattice: {name} requires a value");
                None
            }
        };
        match token.as_str() {
            "--coverage" => match take("--coverage") {
                Some(value) => coverage = PathBuf::from(value),
                None => return 2,
            },
            "--out-csv" => match take("--out-csv") {
                Some(value) => out_csv = PathBuf::from(value),
                None => return 2,
            },
            "--out-md" => match take("--out-md") {
                Some(value) => out_md = PathBuf::from(value),
                None => return 2,
            },
            "--expect-unsupported" => match take("--expect-unsupported") {
                Some(value) => match value.parse::<i64>() {
                    Ok(number) => expect = Some(number),
                    Err(_) => {
                        eprintln!("coverage_lattice: --expect-unsupported must be an integer");
                        return 2;
                    }
                },
                None => return 2,
            },
            "--print-summary" => print_stats = true,
            other => {
                eprintln!("coverage_lattice: unrecognized argument {other}");
                return 2;
            }
        }
        index += 1;
    }
    match run_build(repo_root, &coverage, &out_csv, &out_md, expect) {
        Ok(outcome) => {
            if print_stats {
                print_summary(&outcome.stats);
            }
            0
        }
        Err(error) => {
            eprintln!("{error}");
            if error.starts_with("refusing:") {
                2
            } else {
                1
            }
        }
    }
}

/// Convert a JSON value from a parity fixture into a compact summary (used by
/// tests only).
pub fn summary_json(stats: &Stats) -> Json {
    Json::object([
        ("rows", Json::Int(stats.rows as i64)),
        (
            "per_op",
            Json::Obj(
                stats
                    .per_op
                    .iter()
                    .map(|(k, v)| (k.clone(), Json::Int(*v)))
                    .collect(),
            ),
        ),
        (
            "priorities",
            Json::array(stats.priorities.iter().map(|p| {
                Json::object([
                    ("capability", Json::Str(p.capability.clone())),
                    ("targets", Json::Int(p.targets)),
                    ("rarest", Json::Int(p.rarest)),
                    ("frontier", Json::Int(p.frontier)),
                    ("effort", Json::Int(p.effort)),
                    ("ratio", Json::Num(p.ratio)),
                ])
            })),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_are_derived_from_op_and_family() {
        let caps = capabilities_for("aes", "xts_decrypt").unwrap();
        let mut ordered = ordered_caps(&caps);
        assert_eq!(
            ordered,
            vec![
                "padding",
                "nested-induction",
                "lane-semantics",
                "abi-region",
                "range"
            ]
        );
        ordered.clear();
        assert!(capabilities_for("no-such-op", "x").is_err());
        let caps = capabilities_for("word", "divstep59").unwrap();
        assert_eq!(
            ordered_caps(&caps),
            vec!["operand-exhaustion", "quotient-witness", "range"]
        );
        assert_eq!(difficulty(&caps), 14);
        assert_eq!(
            blockers_for("madd", "arm", "arm.x", ""),
            vec!["T11.26.1", "T11.25.7", "T11.23.5"]
        );
        assert_eq!(
            blockers_for("madd", "x86", "x86.x", ""),
            vec!["T11.26.2", "T11.23.5"]
        );
    }
}
