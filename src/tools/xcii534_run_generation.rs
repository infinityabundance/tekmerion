//! Native Rust port of `research/experiments/xcii534/run_generation.py`
//! (T11.131.7f).

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::asm_mutations as am;
use crate::tools::generate_variants::{self as gv, GeneratorPaths, SpecSource};
use crate::tools::py_json::J;

pub const SEED: i64 = 5334;
pub const EXPERIMENT: &str = "XCII.534";
pub const OUT_ROOT_REL: &str = ".bench/xcii534";
pub const MANIFEST_REL: &str = "research/experiments/xcii534/generator-manifest.json";

pub fn dedupe_sources(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    let dir = root.join("research/experiments/xcii464");
    if let Ok(entries) = fs::read_dir(&dir) {
        let mut found: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with("variant-manifest") && n.ends_with(".json"))
                        .unwrap_or(false)
            })
            .collect();
        found.sort();
        paths.extend(found);
    }
    let candidate = root.join("research/experiments/xcii533/variant-manifest.json");
    if candidate.is_file() {
        paths.push(candidate);
    }
    Ok(paths)
}

fn run(root: &Path, paths: &GeneratorPaths) -> Result<(), String> {
    let sources = dedupe_sources(root)?;
    let known = gv::load_object_digests(&sources)?;
    println!(
        "dedupe: {} recorded object digests from {} manifests",
        known.len(),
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

    let block = gv::run_operator(
        paths,
        "schedule_reordering",
        "conservative independence-checked instruction reordering (XCII.534 held-out, seed 5334, object-digest dedupe)",
        SpecSource::from_static(gv::schedule_reordering_specs(&plain_text, SEED)),
        Some(&base_items),
        base_text_size,
        base_ret,
        Some(&known),
    )?;

    let mut source_entries: Vec<J> = Vec::new();
    for source in &sources {
        source_entries.push(J::obj(vec![
            ("path", J::str(paths.rel(source))),
            ("sha256", J::str(gv::sha256_file(source)?)),
            (
                "digest_count",
                J::uint(gv::load_object_digests(std::slice::from_ref(source))?.len() as u64),
            ),
        ]));
    }
    let dedupe_block = block.get("dedupe").cloned().unwrap_or(J::Null);
    let new_count = dedupe_block.get("new").cloned().unwrap_or(J::Null);
    let repeated_count = dedupe_block.get("repeated").cloned().unwrap_or(J::Null);

    let provenance_members: Vec<(String, J)> = vec![
        (
            "original_source".to_string(),
            J::str(paths.rel(&paths.original_src)),
        ),
        (
            "original_source_sha256".to_string(),
            J::str(gv::sha256_file(&paths.original_src)?),
        ),
        (
            "original_object".to_string(),
            J::str(paths.rel(&paths.original_obj)),
        ),
        (
            "original_object_sha256".to_string(),
            J::str(gv::sha256_file(&paths.original_obj)?),
        ),
        ("frozen_query".to_string(), J::str(paths.rel(&paths.query))),
        (
            "frozen_query_sha256".to_string(),
            J::str(gv::sha256_file(&paths.query)?),
        ),
        (
            "pass_close".to_string(),
            J::str(paths.rel(&paths.pass_close)),
        ),
        (
            "pass_close_sha256".to_string(),
            if paths.pass_close.is_file() {
                J::str(gv::sha256_file(&paths.pass_close)?)
            } else {
                J::Null
            },
        ),
        (
            "preprocessed_plain".to_string(),
            J::str(paths.rel(&pre_path)),
        ),
        (
            "preprocessed_sha256".to_string(),
            J::str(gv::sha256_file(&pre_path)?),
        ),
    ];

    let manifest = J::obj(vec![
        ("experiment", J::str(EXPERIMENT)),
        (
            "task",
            J::str("T11.92.12 held-out schedule_reordering population, seed 5334, mandatory object-digest dedupe (emission only)"),
        ),
        (
            "generator",
            J::str("research/experiments/xcii534/run_generation.py"),
        ),
        (
            "operators_order",
            J::arr(vec![J::str("schedule_reordering")]),
        ),
        (
            "seeds",
            J::obj(vec![
                ("schedule_reordering", J::int(SEED)),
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
                ("sources", J::arr(source_entries)),
                (
                    "known_digest_count",
                    J::uint(known.len() as u64),
                ),
                ("new", new_count.clone()),
                ("repeated", repeated_count.clone()),
            ]),
        ),
        ("provenance", J::obj(provenance_members)),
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
        (
            "operators",
            J::obj(vec![("schedule_reordering", block.clone())]),
        ),
        (
            "kernel_verdict",
            J::str("NOT RUN here — emission only; kernel sweep is separate"),
        ),
    ]);
    gv::write_manifest_file(&paths.manifest, &manifest)?;
    let new_text = new_count.py_str();
    let rep_text = repeated_count.py_str();
    let assembled = block.get("assembled").and_then(J::as_i64).unwrap_or(0);
    let known_count = dedupe_block
        .get("known_digest_count")
        .and_then(J::as_i64)
        .unwrap_or(0);
    println!("new={new_text} repeated={rep_text} known={known_count} assembled={assembled}");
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
