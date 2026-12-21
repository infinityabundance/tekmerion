//! Native Rust port of `research/experiments/xcii548/run_generation.py`
//! (T11.131.7f).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::asm_mutations as am;
use crate::tools::generate_variants::{self as gv, GeneratorPaths, SpecSource};
use crate::tools::py_json::{self, ParseOptions, J};

pub const SEED_REGISTER: i64 = 5334;
pub const SEED_SCHEDULE: i64 = 5335;
pub const SEED_SUBSTITUTION: i64 = 5336;
pub const EXPERIMENT: &str = "XCII.548";
pub const OUT_ROOT_REL: &str = ".bench/xcii548";
pub const MANIFEST_REL: &str = "research/experiments/xcii548/generator-manifest.json";
pub const PRIOR_DIRS: &[&str] = &[
    "research/experiments/xcii464",
    "research/experiments/xcii533",
    "research/experiments/xcii534",
];
pub const SCHEDULE_CANDIDATES: usize = 5000;

fn collect_json_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    children.sort();
    for path in children {
        if path.is_dir() {
            collect_json_files(&path, out);
        } else if path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.ends_with(".json"))
            .unwrap_or(false)
            && path.is_file()
        {
            out.push(path);
        }
    }
}

pub fn prior_manifest_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in PRIOR_DIRS {
        let base = root.join(dir);
        if !base.is_dir() {
            continue;
        }
        let mut found = Vec::new();
        collect_json_files(&base, &mut found);
        found.sort();
        files.extend(found);
    }
    files
}

fn digest_ok(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn walk_object_digests(node: &J, out: &mut BTreeSet<String>) {
    match node {
        J::Obj(members) => {
            for (key, value) in members {
                if key == "object_sha256" {
                    if let J::Str(text) = value {
                        if digest_ok(text) {
                            out.insert(text.clone());
                        }
                    }
                }
                walk_object_digests(value, out);
            }
        }
        J::Arr(items) => {
            for value in items {
                walk_object_digests(value, out);
            }
        }
        J::IntKeyObj(members) => {
            for (_, value) in members {
                walk_object_digests(value, out);
            }
        }
        _ => {}
    }
}

pub fn dedupe_sources(
    root: &Path,
) -> Result<(Vec<(PathBuf, String, usize)>, BTreeSet<String>), String> {
    let mut sources = Vec::new();
    let mut combined: BTreeSet<String> = BTreeSet::new();
    for path in prior_manifest_files(root) {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(data) = py_json::parse(&text, ParseOptions::relaxed()) else {
            continue;
        };
        let mut local = BTreeSet::new();
        walk_object_digests(&data, &mut local);
        if !local.is_empty() {
            let sha = gv::sha256_file(&path)?;
            sources.push((path, sha, local.len()));
            combined.extend(local);
        }
    }
    Ok((sources, combined))
}

fn schedule_specs(plain_text: &str, seed: i64) -> Vec<J> {
    gv::schedule_reordering_specs_target(plain_text, seed, SCHEDULE_CANDIDATES)
}

fn substitution_specs(plain_text: &str, seed: i64) -> Vec<J> {
    gv::instruction_substitution_specs(plain_text, seed)
}

fn add_known(known: &mut BTreeSet<String>, block: &J) -> Result<(), String> {
    if let Some(variants) = block.get("variants").and_then(J::as_arr) {
        for variant in variants {
            if let Some(sha) = variant.get("object_sha256").and_then(J::as_str) {
                known.insert(sha.to_string());
            }
        }
    }
    Ok(())
}

fn run(root: &Path, paths: &GeneratorPaths) -> Result<(), String> {
    let (sources, mut known) = dedupe_sources(root)?;
    let prior_known_count = known.len();
    println!(
        "dedupe: {} recorded object digests from {} manifests",
        prior_known_count,
        sources.len()
    );
    let plain_text = gv::preprocess(paths, &paths.original_src)?;
    let _ = fs::create_dir_all(paths.bench.join("pre"));
    let pre_path = paths.bench.join("pre/original.clean.S");
    fs::write(&pre_path, &plain_text)
        .map_err(|error| format!("cannot write {}: {error}", pre_path.display()))?;
    let base_items = am::parse(&plain_text);

    let (base_ret_full, base_ret, base_text_size) = gv::decode_layout(&paths.original_obj)?;
    let baseline_answer = paths.ans_dir.join("original.answer");
    let (base_rc, base_out, base_err) =
        gv::run_emitter(paths, &paths.original_obj, &paths.query, &baseline_answer);
    let _ = fs::write(paths.log_dir.join("original.out"), &base_out);
    let _ = fs::write(paths.log_dir.join("original.err"), &base_err);

    let original_text = fs::read_to_string(&paths.original_src)
        .map_err(|error| format!("cannot read {}: {error}", paths.original_src.display()))?;

    let mut operators: Vec<(String, J)> = Vec::new();
    let register_block = gv::run_operator(
        paths,
        "register_permutation",
        "seeded register-role permutation (XCII.548 held-out, seed 5334, object-digest dedupe)",
        SpecSource::register(&original_text, SEED_REGISTER),
        None,
        base_text_size,
        base_ret,
        Some(&known),
    )?;
    add_known(&mut known, &register_block)?;
    operators.push(("register_permutation".to_string(), register_block));

    let schedule_block = gv::run_operator(
        paths,
        "schedule_reordering",
        "conservative independence-checked instruction reordering (XCII.548 held-out, seed 5335, object-digest dedupe)",
        SpecSource::from_static(schedule_specs(&plain_text, SEED_SCHEDULE)),
        Some(&base_items),
        base_text_size,
        base_ret,
        Some(&known),
    )?;
    add_known(&mut known, &schedule_block)?;
    operators.push(("schedule_reordering".to_string(), schedule_block));

    let subst_block = gv::run_operator(
        paths,
        "instruction_substitution",
        "xor->mov / lea->mov+add with dead-flag guard (XCII.548 held-out, seed 5336, object-digest dedupe)",
        SpecSource::from_static(substitution_specs(&plain_text, SEED_SUBSTITUTION)),
        Some(&base_items),
        base_text_size,
        base_ret,
        Some(&known),
    )?;
    add_known(&mut known, &subst_block)?;
    operators.push(("instruction_substitution".to_string(), subst_block));

    let order = [
        "register_permutation",
        "schedule_reordering",
        "instruction_substitution",
    ];
    let lookup = |name: &str| -> J {
        operators
            .iter()
            .find(|(op, _)| op == name)
            .map(|(_, block)| block.clone())
            .unwrap_or(J::Null)
    };
    let mut source_entries: Vec<J> = Vec::new();
    for (path, sha, count) in &sources {
        source_entries.push(J::obj(vec![
            ("path", J::str(paths.rel(path))),
            ("sha256", J::str(sha)),
            ("digest_count", J::uint(*count as u64)),
        ]));
    }
    let per_operator_members: Vec<(String, J)> = order
        .iter()
        .map(|op| {
            let block = lookup(op);
            let dedupe = block.get("dedupe").cloned().unwrap_or(J::Null);
            (
                (*op).to_string(),
                J::obj(vec![
                    (
                        "requested",
                        block.get("requested").cloned().unwrap_or(J::Null),
                    ),
                    ("new", dedupe.get("new").cloned().unwrap_or(J::Null)),
                    (
                        "repeated",
                        dedupe.get("repeated").cloned().unwrap_or(J::Null),
                    ),
                    (
                        "assembled",
                        block.get("assembled").cloned().unwrap_or(J::Null),
                    ),
                ]),
            )
        })
        .collect();

    let manifest = J::obj(vec![
        ("experiment", J::str(EXPERIMENT)),
        (
            "task",
            J::str("T11.93.1 combined held-out population: register 5334, schedule 5335, substitution 5336; mandatory object-digest dedupe (emission only)"),
        ),
        (
            "generator",
            J::str("research/experiments/xcii548/run_generation.py"),
        ),
        (
            "operators_order",
            J::arr(order.iter().map(|op| J::str(*op)).collect()),
        ),
        (
            "seeds",
            J::obj(vec![
                ("register_permutation", J::int(SEED_REGISTER)),
                ("schedule_reordering", J::int(SEED_SCHEDULE)),
                ("instruction_substitution", J::int(SEED_SUBSTITUTION)),
                ("reorder_window", J::uint(gv::REORDER_WINDOW as u64)),
            ]),
        ),
        (
            "role_order",
            J::arr(gv::ROLES.iter().map(|r| J::str(*r)).collect()),
        ),
        (
            "registers",
            J::arr(gv::REGISTERS.iter().map(|r| J::str(*r)).collect()),
        ),
        (
            "original_role_map",
            J::obj(
                gv::original_role_pairs()
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), J::str(v)))
                    .collect::<Vec<_>>(),
            ),
        ),
        (
            "fixed_abi",
            J::obj(vec![
                ("p", J::str("rdi")),
                ("z", J::str("rsi")),
                ("n", J::str("r8")),
                ("a", J::str("rax")),
                ("d", J::str("rdx")),
            ]),
        ),
        (
            "dedupe",
            J::obj(vec![
                ("mandatory", J::bool(true)),
                (
                    "prior_dirs",
                    J::arr(PRIOR_DIRS.iter().map(|d| J::str(*d)).collect()),
                ),
                ("sources", J::arr(source_entries)),
                (
                    "known_digest_count",
                    J::uint(prior_known_count as u64),
                ),
                ("per_operator", J::obj(per_operator_members)),
            ]),
        ),
        (
            "provenance",
            J::obj(vec![
                (
                    "original_source",
                    J::str(paths.rel(&paths.original_src)),
                ),
                (
                    "original_source_sha256",
                    J::str(gv::sha256_file(&paths.original_src)?),
                ),
                (
                    "original_object",
                    J::str(paths.rel(&paths.original_obj)),
                ),
                (
                    "original_object_sha256",
                    J::str(gv::sha256_file(&paths.original_obj)?),
                ),
                ("frozen_query", J::str(paths.rel(&paths.query))),
                (
                    "frozen_query_sha256",
                    J::str(gv::sha256_file(&paths.query)?),
                ),
                ("pass_close", J::str(paths.rel(&paths.pass_close))),
                (
                    "pass_close_sha256",
                    if paths.pass_close.is_file() {
                        J::str(gv::sha256_file(&paths.pass_close)?)
                    } else {
                        J::Null
                    },
                ),
                ("emitter", J::str(paths.rel(&paths.emit))),
                (
                    "emitter_sha256",
                    J::str(gv::sha256_file(&paths.emit)?),
                ),
                ("preprocessed_plain", J::str(paths.rel(&pre_path))),
                (
                    "preprocessed_sha256",
                    J::str(gv::sha256_file(&pre_path)?),
                ),
            ]),
        ),
        (
            "layout_derivation",
            J::obj(vec![
                (
                    "endbr64_bytes_stripped",
                    J::uint(gv::ENDBR64_BYTES),
                ),
                (
                    "original_ret_full_offset",
                    J::str(format!("0x{base_ret_full:x}")),
                ),
                (
                    "original_ret_stripped_offset",
                    J::str(format!("0x{base_ret:x}")),
                ),
                (
                    "original_text_size",
                    J::str(format!("0x{base_text_size:x}")),
                ),
                ("span_delta", J::str("span = ret_stripped + 1")),
                (
                    "exit_delta",
                    J::str("exit = ret_stripped - 10 (six fixed pops)"),
                ),
            ]),
        ),
        (
            "baseline_original",
            J::obj(vec![
                ("object", J::str(paths.rel(&paths.original_obj))),
                (
                    "object_sha256",
                    J::str(gv::sha256_file(&paths.original_obj)?),
                ),
                ("rc", J::int(base_rc as i64)),
                (
                    "answer_sha256",
                    if base_rc == 0 {
                        J::str(gv::sha256_file(&baseline_answer)?)
                    } else {
                        J::Null
                    },
                ),
                (
                    "answer_bytes",
                    if base_rc == 0 {
                        J::uint(
                            fs::metadata(&baseline_answer)
                                .map(|m| m.len())
                                .unwrap_or(0),
                        )
                    } else {
                        J::Null
                    },
                ),
            ]),
        ),
        ("operators", J::obj(operators.clone())),
        (
            "kernel_verdict",
            J::str("NOT RUN here — emission only; kernel sweep is separate"),
        ),
    ]);
    gv::write_manifest_file(&paths.manifest, &manifest)?;

    let mut total_new = 0i64;
    for op in order {
        let block = lookup(op);
        let dedupe = block.get("dedupe").cloned().unwrap_or(J::Null);
        let new_val = dedupe.get("new").and_then(J::as_i64);
        total_new += new_val.unwrap_or(0);
        let new_text = dedupe
            .get("new")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        let rep_text = dedupe
            .get("repeated")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        let assembled = block
            .get("assembled")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        let requested = block
            .get("requested")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        println!(
            "{op:26} new={new_text} repeated={rep_text} assembled={assembled} requested={requested}"
        );
    }
    println!("total new objects: {total_new}");
    println!("generator-manifest={}", paths.rel(&paths.manifest));
    Ok(())
}

pub fn run_cli(_argv: &[String], root: &Path) -> i32 {
    let mut paths = GeneratorPaths::new(root);
    let out_root = root.join(OUT_ROOT_REL);
    let manifest = root.join(MANIFEST_REL);
    paths.configure(
        Some(&out_root.to_string_lossy()),
        Some(&manifest.to_string_lossy()),
        None,
    );
    paths.experiment = EXPERIMENT.to_string();
    if let Err(message) = gv::check_inputs(&paths) {
        eprintln!("{}", gv::die_message(&message));
        return 2;
    }
    if let Err(error) = gv::ensure_dirs(&paths) {
        eprintln!("{error}");
        return 1;
    }
    gv::clean_stale(&paths);
    match run(root, &paths) {
        Ok(()) => 0,
        Err(error) => {
            if error.starts_with("preprocessing failed") {
                eprintln!("{}", gv::die_message(&error));
                2
            } else {
                eprintln!("{error}");
                1
            }
        }
    }
}
