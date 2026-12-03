//! `proof_dag` — content-address a recording-kernel raw stream (XCII.29).
//!
//! **Not on the native verdict path.**
//!
//! Subcommands:
//!
//! * `hash --raw S --internal I --leaves L [--json J] [--label L]`
//!   — scan a raw stream once, write the sorted internal and import index
//!   files, and report counts plus the in-order DAG digest.
//! * `merge --generated-internal GI --human-internal HI
//!          --generated-leaves GL --human-leaves HL [--json J] [--label L]`
//!   — stream both index pairs and report set, multiset, reverse and Jaccard
//!   overlap for internal nodes and for import leaves separately.
//!
//! Exit status: 0 on success, 1 on an input error, 2 on a usage error.

use std::path::PathBuf;
use std::process::ExitCode;

use tekmerion::tools::proof_dag::{self, CanonMode, HashedDag, SetStats};

fn usage() -> ! {
    eprintln!(
        "usage:\n  \
         proof_dag hash --raw S --internal I --leaves L [--json J] [--label L] \
         [--canon kept|free] [--sequence SEQ]\n  \
         proof_dag stats --raw S [--unique]\n  \
         proof_dag merge --generated-internal GI --human-internal HI \
         --generated-leaves GL --human-leaves HL [--json J] [--label L]"
    );
    std::process::exit(2)
}

fn arg_value(args: &[String], i: &mut usize, name: &str) -> String {
    if *i + 1 >= args.len() {
        eprintln!("missing value for {name}");
        usage();
    }
    *i += 1;
    args[*i].clone()
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn hash_json(label: &str, d: &HashedDag, canon: CanonMode) -> String {
    format!(
        "{{\n  \"label\": \"{}\",\n  \"canon\": \"{}\",\n  \"nodes\": {},\n  \
         \"internal_total\": {},\n  \"internal_distinct\": {},\n  \
         \"import_total\": {},\n  \"import_distinct\": {},\n  \
         \"dag_digest\": \"{}\",\n  \"root\": {}\n}}\n",
        json_escape(label),
        canon.name(),
        d.nodes,
        d.internal_total,
        d.internal_distinct,
        d.import_total,
        d.import_distinct,
        d.digest_hex(),
        d.root.map(|r| r.to_string()).unwrap_or_else(|| "null".into())
    )
}

fn set_json(s: &SetStats) -> String {
    format!(
        "{{\n    \"generated_total\": {},\n    \"generated_distinct\": {},\n    \
         \"human_total\": {},\n    \"human_distinct\": {},\n    \
         \"set_intersection\": {},\n    \"union_distinct\": {},\n    \
         \"overlap\": {:.9},\n    \"overlap_reverse\": {:.9},\n    \
         \"jaccard\": {:.9},\n    \"multiset_intersection\": {},\n    \
         \"multiset_overlap\": {:.9},\n    \"multiset_overlap_reverse\": {:.9}\n  }}",
        s.a_total,
        s.a_distinct,
        s.b_total,
        s.b_distinct,
        s.set_intersection,
        s.union_distinct(),
        s.overlap(),
        s.overlap_reverse(),
        s.jaccard(),
        s.multiset_intersection,
        s.multiset_overlap(),
        s.multiset_overlap_reverse()
    )
}

fn combine(a: &SetStats, b: &SetStats) -> SetStats {
    SetStats {
        a_total: a.a_total + b.a_total,
        a_distinct: a.a_distinct + b.a_distinct,
        b_total: a.b_total + b.b_total,
        b_distinct: a.b_distinct + b.b_distinct,
        set_intersection: a.set_intersection + b.set_intersection,
        multiset_intersection: a.multiset_intersection + b.multiset_intersection,
    }
}

fn merge_json(label: &str, internal: &SetStats, imports: &SetStats) -> String {
    let all = combine(internal, imports);
    format!(
        "{{\n  \"label\": \"{}\",\n  \"internal\": {},\n  \"imports\": {},\n  \"all\": {}\n}}\n",
        json_escape(label),
        set_json(internal),
        set_json(imports),
        set_json(&all)
    )
}

fn run_hash(args: &[String]) -> Result<(), String> {
    let mut raw: Option<PathBuf> = None;
    let mut internal: Option<PathBuf> = None;
    let mut leaves: Option<PathBuf> = None;
    let mut json: Option<PathBuf> = None;
    let mut sequence: Option<PathBuf> = None;
    let mut canon = CanonMode::Kept;
    let mut label = String::new();
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--raw" => raw = Some(PathBuf::from(arg_value(args, &mut i, "--raw"))),
            "--internal" => internal = Some(PathBuf::from(arg_value(args, &mut i, "--internal"))),
            "--leaves" => leaves = Some(PathBuf::from(arg_value(args, &mut i, "--leaves"))),
            "--json" => json = Some(PathBuf::from(arg_value(args, &mut i, "--json"))),
            "--sequence" => sequence = Some(PathBuf::from(arg_value(args, &mut i, "--sequence"))),
            "--canon" => {
                canon = match arg_value(args, &mut i, "--canon").as_str() {
                    "kept" | "names-kept" => CanonMode::Kept,
                    "free" | "free-renamed" => CanonMode::FreeRenamed,
                    other => {
                        eprintln!("unknown canonicalisation {other}");
                        usage()
                    }
                }
            }
            "--label" => label = arg_value(args, &mut i, "--label"),
            other => {
                eprintln!("unknown argument {other}");
                usage()
            }
        }
        i += 1;
    }
    let raw = raw.unwrap_or_else(|| usage());
    let internal = internal.unwrap_or_else(|| usage());
    let leaves = leaves.unwrap_or_else(|| usage());
    if label.is_empty() {
        label = raw.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    }

    let (d, seq) = proof_dag::hash_raw_file_mode(&raw, canon, sequence.is_some())?;
    let d: HashedDag = d;
    proof_dag::write_index(&internal, &d.internal)?;
    proof_dag::write_index(&leaves, &d.imports)?;
    if let Some(p) = sequence {
        use std::io::Write;
        let mut w = std::io::BufWriter::with_capacity(1 << 20,
            std::fs::File::create(&p).map_err(|e| format!("create sequence: {e}"))?);
        for t in seq {
            w.write_all(&t).map_err(|e| format!("write sequence: {e}"))?;
        }
        w.flush().map_err(|e| format!("write sequence: {e}"))?;
    }
    let text = hash_json(&label, &d, canon);
    if let Some(p) = json {
        std::fs::write(p, &text).map_err(|e| format!("write json: {e}"))?;
    }
    println!(
        "HASHED label={} canon={} nodes={} internal={} ({}) imports={} ({}) dag={}",
        label,
        canon.name(),
        d.nodes,
        d.internal_total,
        d.internal_distinct,
        d.import_total,
        d.import_distinct,
        d.digest_hex()
    );
    Ok(())
}

fn run_merge(args: &[String]) -> Result<(), String> {
    let mut gi: Option<PathBuf> = None;
    let mut hi: Option<PathBuf> = None;
    let mut gl: Option<PathBuf> = None;
    let mut hl: Option<PathBuf> = None;
    let mut json: Option<PathBuf> = None;
    let mut label = String::new();
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--generated-internal" => {
                gi = Some(PathBuf::from(arg_value(args, &mut i, "--generated-internal")))
            }
            "--human-internal" => {
                hi = Some(PathBuf::from(arg_value(args, &mut i, "--human-internal")))
            }
            "--generated-leaves" => {
                gl = Some(PathBuf::from(arg_value(args, &mut i, "--generated-leaves")))
            }
            "--human-leaves" => hl = Some(PathBuf::from(arg_value(args, &mut i, "--human-leaves"))),
            "--json" => json = Some(PathBuf::from(arg_value(args, &mut i, "--json"))),
            "--label" => label = arg_value(args, &mut i, "--label"),
            other => {
                eprintln!("unknown argument {other}");
                usage()
            }
        }
        i += 1;
    }
    let gi = gi.unwrap_or_else(|| usage());
    let hi = hi.unwrap_or_else(|| usage());
    let gl = gl.unwrap_or_else(|| usage());
    let hl = hl.unwrap_or_else(|| usage());
    if label.is_empty() {
        label = "proof_dag".to_string();
    }

    let internal = proof_dag::merge_files(&gi, &hi)?;
    let imports = proof_dag::merge_files(&gl, &hl)?;
    let text = merge_json(&label, &internal, &imports);
    if let Some(p) = json {
        std::fs::write(p, &text).map_err(|e| format!("write json: {e}"))?;
    }
    let all = combine(&internal, &imports);
    println!(
        "MERGED label={} internal_distinct={} shared={} overlap={:.9} jaccard={:.9} \
         multiset_overlap={:.9} imports_distinct={} imports_overlap={:.9} all_overlap={:.9}",
        label,
        internal.a_distinct,
        internal.set_intersection,
        internal.overlap(),
        internal.jaccard(),
        internal.multiset_overlap(),
        imports.a_distinct,
        imports.overlap(),
        all.overlap()
    );
    Ok(())
}

fn run_stats(args: &[String]) -> Result<(), String> {
    let mut raw: Option<PathBuf> = None;
    let mut unique = false;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--raw" => raw = Some(PathBuf::from(arg_value(args, &mut i, "--raw"))),
            "--unique" => unique = true,
            other => {
                eprintln!("unknown argument {other}");
                usage()
            }
        }
        i += 1;
    }
    let raw = raw.unwrap_or_else(|| usage());
    let f = std::fs::File::open(&raw).map_err(|e| format!("open: {e}"))?;
    let s = proof_dag::raw_stats_full(std::io::BufReader::with_capacity(1 << 20, f), unique)?;
    let names = [
        "REFL",
        "TRANS",
        "MK_COMB",
        "ABS",
        "BETA",
        "ASSUME",
        "EQ_MP",
        "DEDUCT_ANTISYM_RULE",
        "INST_TYPE",
        "INST",
        "new_axiom",
        "new_basic_definition",
        "typedef_abs",
        "typedef_rep",
        "IMPORT",
    ];
    for (rule, count, bytes) in s.per_rule {
        let name = names.get(rule as usize).copied().unwrap_or("?");
        println!("RULE {name} nodes={count} bytes={bytes}");
    }
    if unique {
        println!("UNIQUE payloads={} first_occurrence_bytes={}", s.unique_payloads, s.unique_bytes);
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        usage();
    }
    let result = match args[1].as_str() {
        "hash" => run_hash(&args),
        "merge" => run_merge(&args),
        "stats" => run_stats(&args),
        "-h" | "--help" => {
            usage();
        }
        other => {
            eprintln!("unknown subcommand {other}");
            usage()
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("proof_dag: {e}");
            ExitCode::from(1)
        }
    }
}
