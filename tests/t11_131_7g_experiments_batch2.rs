//! T11.131.7g integration tests: native ports of the second
//! `research/experiments` Python batch (XCII.655/664/666/669/672/684).
//! Fixtures were recorded from the Python prototypes; no Python is invoked by
//! these tests and no protected path or real experiment artifact is written.

#[path = "t11_131_7g_support/mod.rs"]
mod support;

use std::fs;
use std::path::Path;

use support::*;
use tekmerion::tools::experiment_identity::repo_root;
use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::sealed_common::json_indent2_sorted;
use tekmerion::tools::xcii655_generate;
use tekmerion::tools::xcii664_generate;
use tekmerion::tools::xcii666_generate;
use tekmerion::tools::xcii669_generate;
use tekmerion::tools::xcii669_sweep;
use tekmerion::tools::xcii672_generate;
use tekmerion::tools::xcii672_part_b;
use tekmerion::tools::xcii672_sweep;
use tekmerion::tools::xcii684_recheck;
use tekmerion::tools::xcii6_generator::{self as gen, FreezeCheck, FreezeRecord, PriorMode};
use tekmerion::tools::xcii6_sweep::{
    load_plan_cmadd, operator_prefix, parse_output_cmadd, parse_output_madd, write_manifest_cmadd,
};

fn parse_json(text: &str) -> J {
    py_json::parse(text, ParseOptions::relaxed()).unwrap()
}

fn fixture_json(rel: &str) -> J {
    parse_json(&fixture_text(rel))
}

fn freeze_from_fixture(value: &J) -> FreezeRecord {
    let checks = value
        .get("checks")
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .map(|c| FreezeCheck {
                    label: c.get("label").and_then(J::as_str).unwrap_or("").into(),
                    path: c.get("path").and_then(J::as_str).unwrap_or("").into(),
                    expected_sha256: c
                        .get("expected_sha256")
                        .and_then(J::as_str)
                        .unwrap_or("")
                        .into(),
                    live_sha256: c
                        .get("live_sha256")
                        .and_then(J::as_str)
                        .unwrap_or("")
                        .into(),
                    expected_bytes: c.get("expected_bytes").and_then(J::as_i64),
                    live_bytes: c.get("live_bytes").and_then(J::as_i64).unwrap_or(0),
                    match_ok: c.get("match").and_then(J::as_bool).unwrap_or(true),
                })
                .collect()
        })
        .unwrap_or_default();
    FreezeRecord {
        frozen_json: value
            .get("frozen_json")
            .and_then(J::as_str)
            .unwrap_or("")
            .into(),
        frozen_json_sha256: value
            .get("frozen_json_sha256")
            .and_then(J::as_str)
            .unwrap_or("")
            .into(),
        git_revision: value
            .get("git_revision")
            .and_then(J::as_str)
            .map(|s| s.to_string()),
        checks,
    }
}

struct ExpCase {
    name: &'static str,
    config: &'static gen::GeneratorConfig,
    bin_name: &'static str,
    kind: gen::GenKind,
    schedule_n: usize,
    has_register: bool,
    prior_mode: gen::PriorMode,
}

fn cases() -> Vec<ExpCase> {
    vec![
        ExpCase {
            name: "xcii655",
            config: &xcii655_generate::CONFIG,
            bin_name: "experiment_xcii655_generate_cmadd_variants",
            kind: gen::GenKind::Cmadd,
            schedule_n: 8,
            has_register: true,
            prior_mode: PriorMode::None,
        },
        ExpCase {
            name: "xcii664",
            config: &xcii664_generate::CONFIG,
            bin_name: "experiment_xcii664_generate_cmadd_variants",
            kind: gen::GenKind::Cmadd,
            schedule_n: 8,
            has_register: true,
            prior_mode: PriorMode::Single655,
        },
        ExpCase {
            name: "xcii666",
            config: &xcii666_generate::CONFIG,
            bin_name: "experiment_xcii666_generate_cmadd_variants",
            kind: gen::GenKind::Cmadd,
            schedule_n: 8,
            has_register: true,
            prior_mode: PriorMode::CmaddMulti,
        },
        ExpCase {
            name: "xcii669",
            config: &xcii669_generate::CONFIG,
            bin_name: "experiment_xcii669_generate_madd_variants",
            kind: gen::GenKind::Madd,
            schedule_n: 5,
            has_register: false,
            prior_mode: PriorMode::MaddMulti,
        },
        ExpCase {
            name: "xcii672",
            config: &xcii672_generate::CONFIG,
            bin_name: "experiment_xcii672_generate_madd_variants",
            kind: gen::GenKind::Madd,
            schedule_n: 5,
            has_register: false,
            prior_mode: PriorMode::MaddMulti,
        },
    ]
}

#[test]
fn generator_constants_and_helpers_match_python_fixtures() {
    let repo = repo_root();
    for case in cases() {
        let fx = fixture_json(&format!("{}_generator.json", case.name));
        let cfg = case.config;
        assert_eq!(
            cfg.experiment,
            fx.get("experiment").and_then(J::as_str).unwrap()
        );
        assert_eq!(cfg.tag, fx.get("tag").and_then(J::as_str).unwrap());
        assert_eq!(
            cfg.seed_reorder,
            fx.get("seed_reorder").and_then(J::as_i64).unwrap()
        );
        if let Some(value) = fx.get("seed_register").and_then(J::as_i64) {
            assert_eq!(cfg.seed_register, Some(value));
        }
        if let Some(value) = fx.get("seed_substitution").and_then(J::as_i64) {
            assert_eq!(cfg.seed_substitution, Some(value));
        }
        assert_eq!(
            cfg.reorder_target as i64,
            fx.get("reorder_target").and_then(J::as_i64).unwrap()
        );
        let expected = fx.get("expected").unwrap();
        assert_eq!(
            cfg.expected_original_src_sha256,
            expected.get("src").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            cfg.expected_original_obj_sha256,
            expected.get("obj").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            cfg.expected_frozen_query_sha256,
            expected.get("query").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            cfg.expected_emitter_sha256,
            expected.get("emitter").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            cfg.expected_emit_sha256,
            expected.get("emit").and_then(J::as_str)
        );
        assert_eq!(
            cfg.expected_cargo_lock_sha256,
            expected.get("lock").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            cfg.expected_baseline_answer_sha256,
            expected.get("baseline_sha").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            cfg.expected_baseline_answer_bytes as i64,
            expected.get("baseline_bytes").and_then(J::as_i64).unwrap()
        );
        assert_eq!(cfg.prior_mode, case.prior_mode);

        let frozen_text = fx.get("frozen_query_text").and_then(J::as_str).unwrap();
        let layout = gen::parse_frozen_layout(case.kind, frozen_text).unwrap();
        let expected_layout = fx.get("frozen_layout").and_then(J::as_arr).unwrap();
        assert_eq!(layout.0 as i64, expected_layout[0].as_i64().unwrap());
        assert_eq!(layout.1 as i64, expected_layout[1].as_i64().unwrap());
        let (new_span, new_exit) = match case.kind {
            gen::GenKind::Cmadd => (0x81u64, 0x7Fu64),
            gen::GenKind::Madd => (0x91u64, 0x86u64),
        };
        let generated = gen::generate_query(case.kind, frozen_text, new_span, new_exit).unwrap();
        assert_eq!(
            generated,
            fx.get("generated_query").and_then(J::as_str).unwrap(),
            "{} generated query",
            case.name
        );
        // derive_layout against the real read-only object.
        let obj_path = repo.join(cfg.original_obj_rel);
        let derived = gen::derive_layout(case.kind, &obj_path).unwrap();
        let derived_fx = fx.get("derived_layout").unwrap();
        assert_eq!(
            derived.ret_full as i64,
            derived_fx.get("ret_full").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            derived.ret_stripped as i64,
            derived_fx.get("ret_stripped").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            derived.text_size as i64,
            derived_fx.get("text_size").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            derived.span as i64,
            derived_fx.get("span").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            derived.exit_label as i64,
            derived_fx.get("exit_label").and_then(J::as_i64).unwrap()
        );

        let plain = fx.get("plain_text").and_then(J::as_str).unwrap();
        let specs = gen::schedule_reordering_specs(
            cfg,
            plain,
            cfg.seed_reorder,
            cfg.reorder_window,
            case.schedule_n,
        );
        assert_eq!(
            J::arr(specs),
            fx.get("schedule_specs").unwrap().clone(),
            "{} schedule specs",
            case.name
        );

        if case.has_register {
            let original = fx.get("original_source_text").and_then(J::as_str).unwrap();
            let reg =
                gen::register_permutation_specs(original, cfg.seed_register.unwrap()).unwrap();
            assert_eq!(
                J::arr(reg),
                fx.get("register_specs").unwrap().clone(),
                "{} register specs",
                case.name
            );
            let subst = gen::instruction_substitution_specs(plain, cfg.seed_substitution.unwrap());
            assert_eq!(
                J::arr(subst),
                fx.get("substitution_specs").unwrap().clone(),
                "{} substitution specs",
                case.name
            );
            let original = fx.get("original_source_text").and_then(J::as_str).unwrap();
            for (label, code) in [
                (
                    "identity",
                    gen::rewrite_cmadd_source(
                        original,
                        &[
                            ("i".into(), "r10".into()),
                            ("h".into(), "r11".into()),
                            ("r".into(), "rbx".into()),
                        ],
                    )
                    .unwrap_err(),
                ),
                (
                    "bad_keys",
                    gen::rewrite_cmadd_source(
                        original,
                        &[("i".into(), "r10".into()), ("h".into(), "r11".into())],
                    )
                    .unwrap_err(),
                ),
                (
                    "bad_values",
                    gen::rewrite_cmadd_source(
                        original,
                        &[
                            ("i".into(), "r10".into()),
                            ("h".into(), "r11".into()),
                            ("r".into(), "r12".into()),
                        ],
                    )
                    .unwrap_err(),
                ),
            ] {
                let message = match code {
                    gen::GenError::Die(m) | gen::GenError::Runtime(m) => m,
                };
                assert_eq!(
                    message,
                    fx.get("errors")
                        .unwrap()
                        .get(label)
                        .and_then(J::as_str)
                        .unwrap(),
                    "{} rewrite error {}",
                    case.name,
                    label
                );
            }
        }
        let parse_err = gen::parse_frozen_layout(case.kind, "no layout here").unwrap_err();
        let parse_msg = match parse_err {
            gen::GenError::Die(m) | gen::GenError::Runtime(m) => m,
        };
        assert_eq!(
            parse_msg,
            fx.get("errors")
                .unwrap()
                .get("parse_no_layout")
                .and_then(J::as_str)
                .unwrap()
        );
        for (input, expected) in fx.get("refusals").unwrap().as_obj().unwrap() {
            assert_eq!(
                gen::classify_refusal(case.kind, input),
                expected.as_str().unwrap(),
                "{} classify_refusal {input:?}",
                case.name
            );
        }

        let paths = gen::Paths::new(cfg, &repo);
        let prior = gen::load_prior(cfg, &paths).unwrap();
        let prior_fx = fx.get("prior").unwrap();
        if let Some(union) = prior_fx.get("union") {
            let expected_union: Vec<String> = union
                .as_arr()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect();
            let actual_union: Vec<String> = prior.union.iter().cloned().collect();
            assert_eq!(actual_union, expected_union, "{} prior union", case.name);
            if let Some(per) = prior_fx.get("per_manifest") {
                for (kind, digests) in per.as_obj().unwrap() {
                    let actual = prior
                        .per_manifest
                        .iter()
                        .find(|(k, _)| k == kind)
                        .map(|(_, d)| d.iter().cloned().collect::<Vec<_>>())
                        .unwrap_or_default();
                    let expected: Vec<String> = digests
                        .as_arr()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_string())
                        .collect();
                    assert_eq!(actual, expected, "{} prior {kind}", case.name);
                }
            }
        } else if let Some(digests) = prior_fx.get("digests") {
            let expected: Vec<String> = digests
                .as_arr()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect();
            let actual: Vec<String> = prior.union.iter().cloned().collect();
            assert_eq!(actual, expected, "{} prior digests", case.name);
        }
    }
}

#[test]
fn generator_missing_input_and_seed_refusals_match_python_fixtures() {
    let refusals = fixture_json("refusals.json");
    for case in cases() {
        let root = temp_dir(&format!("gen-refusal-{}", case.name));
        let missing = &refusals.get(&format!("{}_generator", case.name)).unwrap();
        let expected = missing.get("missing_input").unwrap();
        let out = run_bin(case.bin_name, &[], &root, &[]);
        assert_eq!(
            rc(&out),
            expected.get("rc").and_then(J::as_i64).unwrap() as i32
        );
        let expected_stderr = expected
            .get("stderr")
            .and_then(J::as_str)
            .unwrap()
            .replace("<ROOT>/", &format!("{}/", root.display()));
        assert_eq!(stderr(&out), expected_stderr, "{} missing input", case.name);
        if case.kind == gen::GenKind::Madd {
            for (label, seed) in [("bad_seed", "999"), ("prior_seed", "464")] {
                let expected = missing.get(label).unwrap();
                let out = run_bin(
                    case.bin_name,
                    &["--seed-reorder", seed, "--out-root", root.to_str().unwrap()],
                    &root,
                    &[],
                );
                assert_eq!(
                    rc(&out),
                    expected.get("rc").and_then(J::as_i64).unwrap() as i32
                );
                assert_eq!(
                    stderr(&out),
                    expected.get("stderr").and_then(J::as_str).unwrap(),
                    "{} {}",
                    case.name,
                    label
                );
            }
        }
        let _ = fs::remove_dir_all(&root);
    }
}

#[test]
fn sweep_plans_parse_output_and_manifests_match_python_fixtures() {
    // cmadd load_plan / operator_prefix
    let (data, plan) = load_plan_cmadd(&fixtures().join("cmadd_sweep_generator.json")).unwrap();
    let ordered = operator_prefix(&plan);
    let expected = fixture_json("cmadd_load_plan_expected.json");
    assert_eq!(
        data.get("experiment").cloned().unwrap(),
        expected.get("data_experiment").cloned().unwrap()
    );
    assert_eq!(J::arr(plan.clone()), expected.get("plan").cloned().unwrap());
    assert_eq!(J::arr(ordered), expected.get("ordered").cloned().unwrap());

    // parse_output cases
    for case in fixture_json("cmadd_parse_output_cases.json")
        .as_arr()
        .unwrap()
    {
        let text = case.get("text").and_then(J::as_str).unwrap();
        assert_eq!(
            parse_output_cmadd(text),
            case.get("expected").cloned().unwrap(),
            "cmadd parse_output {}",
            case.get("name").and_then(J::as_str).unwrap()
        );
    }
    for case in fixture_json("madd_parse_output_cases.json")
        .as_arr()
        .unwrap()
    {
        let text = case.get("text").and_then(J::as_str).unwrap();
        assert_eq!(
            parse_output_madd(text),
            case.get("expected").cloned().unwrap(),
            "madd parse_output {}",
            case.get("name").and_then(J::as_str).unwrap()
        );
    }

    // cmadd write_manifest
    {
        let fx = fixture_json("cmadd_write_manifest_expected.json");
        let root = temp_dir("cmadd-manifest");
        let gm = root.join("research/experiments/xcii655/generator-manifest.json");
        fs::create_dir_all(gm.parent().unwrap()).unwrap();
        fs::copy(fixtures().join("cmadd_sweep_generator.json"), &gm).unwrap();
        let (data, plan) = load_plan_cmadd(&gm).unwrap();
        let rows = fx.get("rows").and_then(J::as_arr).unwrap().to_vec();
        let freeze = freeze_from_fixture(fx.get("freeze").unwrap());
        let ledger = fx.get("ledger").cloned().unwrap();
        let path = root.join("out.json");
        write_manifest_cmadd(
            &path,
            &root,
            &gm,
            &data,
            &plan,
            &rows,
            fx.get("stop").and_then(J::as_str).unwrap(),
            &freeze,
            &freeze,
            true,
            ledger,
        )
        .unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            fixture_bytes("cmadd_write_manifest_manifest.json")
        );
        let _ = fs::remove_dir_all(&root);
    }

    // 669 write_manifest
    {
        let fx = fixture_json("madd669_write_manifest_expected.json");
        let root = temp_dir("669-manifest");
        let gm = root.join("research/experiments/xcii669/generator-manifest.json");
        fs::create_dir_all(gm.parent().unwrap()).unwrap();
        fs::copy(fixtures().join("madd_sweep_generator.json"), &gm).unwrap();
        let plan_path = root.join(".bench/xcii669/part_a_plan.json");
        fs::create_dir_all(plan_path.parent().unwrap()).unwrap();
        fs::write(
            &plan_path,
            fx.get("part_a_plan_text").and_then(J::as_str).unwrap(),
        )
        .unwrap();
        let data = parse_json(&fs::read_to_string(&gm).unwrap());
        let items = fx.get("items").and_then(J::as_arr).unwrap().to_vec();
        let rows = fx.get("rows").and_then(J::as_arr).unwrap().to_vec();
        let part_a_plan = fx.get("part_a_plan").cloned().unwrap();
        let freeze = freeze_from_fixture(fx.get("freeze").unwrap());
        let ledger = fx.get("ledger").cloned().unwrap();
        let path = root.join("out.json");
        xcii669_sweep::write_manifest_669(
            &path,
            &root,
            &gm,
            &data,
            &plan_path,
            &part_a_plan,
            &items,
            &rows,
            fx.get("stop").and_then(J::as_str).unwrap(),
            &freeze,
            &freeze,
            true,
            ledger,
        )
        .unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            fixture_bytes("madd669_write_manifest_manifest.json")
        );
        let _ = fs::remove_dir_all(&root);
    }

    // 672 write_manifest
    {
        let fx = fixture_json("madd672_write_manifest_expected.json");
        let root = temp_dir("672-manifest");
        let gm = root.join("research/experiments/xcii672/generator-manifest.json");
        fs::create_dir_all(gm.parent().unwrap()).unwrap();
        fs::copy(fixtures().join("madd_sweep_generator.json"), &gm).unwrap();
        let (data, items) = xcii672_sweep::load_fresh_plan(&gm).unwrap();
        assert_eq!(J::arr(items.clone()), fx.get("items").cloned().unwrap());
        let rows = fx.get("rows").and_then(J::as_arr).unwrap().to_vec();
        let freeze = freeze_from_fixture(fx.get("freeze").unwrap());
        let ledger = fx.get("ledger").cloned().unwrap();
        let path = root.join("out.json");
        xcii672_sweep::write_manifest(
            &path,
            &root,
            &gm,
            &data,
            &items,
            &rows,
            fx.get("stop").and_then(J::as_str).unwrap(),
            &freeze,
            &freeze,
            true,
            ledger,
        )
        .unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            fixture_bytes("madd672_write_manifest_manifest.json")
        );
        let _ = fs::remove_dir_all(&root);
    }

    // part_b derive from real committed manifests and synthetic write_manifest
    {
        let repo = repo_root();
        let (rows, _d669, _d670) = xcii672_part_b::derive_part_b_rows(&repo).unwrap();
        let expected = fixture_json("part_b_rows_expected.json");
        let expected_rows = expected.as_arr().unwrap();
        assert_eq!(rows.len(), expected_rows.len());
        for (row, exp) in rows.iter().zip(expected_rows) {
            let part = row.get("part").and_then(J::as_str).unwrap();
            let idx = row.get("index").and_then(J::as_i64).unwrap();
            assert_eq!(
                exp.get("tag").and_then(J::as_str).unwrap(),
                format!("{part}_{idx:03}")
            );
            for key in [
                "part",
                "index",
                "source_index",
                "seed",
                "object",
                "object_sha256",
                "object_bytes",
                "query",
                "query_sha256",
                "answer_sha256",
                "answer_bytes",
                "checked",
                "kernel_status",
                "admission_class",
            ] {
                assert_eq!(
                    row.get(key),
                    exp.get(key),
                    "part_b row {part}_{idx:03} field {key}"
                );
            }
        }
        let fx = fixture_json("part_b_write_manifest_expected.json");
        let root = temp_dir("partb-manifest");
        fs::create_dir_all(root.join("research/experiments/xcii669")).unwrap();
        fs::create_dir_all(root.join("research/experiments/xcii670")).unwrap();
        fs::write(
            root.join("research/experiments/xcii669/variant-manifest.json"),
            "{\"variants\":[]}\n",
        )
        .unwrap();
        fs::write(
            root.join("research/experiments/xcii670/variant-manifest.json"),
            "{\"kernel_rerun\":{\"variants\":[]}}\n",
        )
        .unwrap();
        let rows = fx.get("rows").and_then(J::as_arr).unwrap().to_vec();
        let results = fx.get("results").and_then(J::as_arr).unwrap().to_vec();
        let freeze = freeze_from_fixture(fx.get("freeze").unwrap());
        let ledger = fx.get("ledger").cloned().unwrap();
        let path = root.join("out.json");
        xcii672_part_b::write_manifest(
            &path, &root, &rows, &results, &freeze, &freeze, true, ledger,
        )
        .unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            fixture_bytes("part_b_write_manifest_manifest.json")
        );
        let _ = fs::remove_dir_all(&root);
    }
}

fn write_fake_frozen_root(root: &Path, manifest_rel: &str, manifest_fixture: &str) {
    let gm = root.join(manifest_rel);
    fs::create_dir_all(gm.parent().unwrap()).unwrap();
    fs::copy(fixtures().join(manifest_fixture), &gm).unwrap();
    fs::create_dir_all(root.join("research/sealed")).unwrap();
    fs::create_dir_all(root.join("target/release")).unwrap();
    let emit_x86 = root.join("target/release/emit_x86");
    let emit = root.join("target/release/emit");
    let lock = root.join("Cargo.lock");
    fs::write(&emit_x86, b"fake emit_x86\n").unwrap();
    fs::write(&emit, b"fake emit\n").unwrap();
    fs::write(&lock, b"fake lock\n").unwrap();
    let meta = |name: &str, path: &str, bytes: &[u8]| {
        J::obj(vec![
            ("name", J::str(name)),
            ("path", J::str(path)),
            ("bytes", J::uint(bytes.len() as u64)),
            ("sha256", J::str(tekmerion::tools::sha256::hex(bytes))),
        ])
    };
    let lock_bytes = fs::read(&lock).unwrap();
    let emit_x86_bytes = fs::read(&emit_x86).unwrap();
    let emit_bytes = fs::read(&emit).unwrap();
    let frozen = J::obj(vec![
        (
            "engine_binaries",
            J::arr(vec![
                meta("emit_x86", "target/release/emit_x86", &emit_x86_bytes),
                meta("emit", "target/release/emit", &emit_bytes),
            ]),
        ),
        (
            "cargo_lock",
            J::obj(vec![
                ("path", J::str("Cargo.lock")),
                ("bytes", J::uint(lock_bytes.len() as u64)),
                ("sha256", J::str(tekmerion::tools::sha256::hex(&lock_bytes))),
            ]),
        ),
    ]);
    fs::write(
        root.join("research/sealed/frozen.json"),
        format!("{}\n", frozen.dumps_pretty(2, false, true)),
    )
    .unwrap();
}

#[test]
fn sweep_refusals_match_python_fixtures() {
    let refusals = fixture_json("refusals.json");
    for short in ["xcii655", "xcii664", "xcii666"] {
        let root = temp_dir(&format!("sweep-refusal-{short}"));
        write_fake_frozen_root(
            &root,
            &format!("research/experiments/{short}/generator-manifest.json"),
            "cmadd_sweep_generator.json",
        );
        let out = run_bin(
            &format!("experiment_{short}_run_sweep"),
            &[
                "--results",
                ".bench/r.jsonl",
                "--write-manifest",
                ".bench/m.json",
            ],
            &root,
            &[],
        );
        let expected = refusals
            .get(&format!("{short}_sweep"))
            .unwrap()
            .get("freeze_mismatch")
            .unwrap();
        assert_eq!(
            rc(&out),
            expected.get("rc").and_then(J::as_i64).unwrap() as i32
        );
        assert_eq!(
            normalize_root(&stdout(&out), &root),
            expected.get("stdout").and_then(J::as_str).unwrap(),
            "{short} freeze stdout"
        );
        assert_eq!(
            normalize_root(&stderr(&out), &root),
            expected.get("stderr").and_then(J::as_str).unwrap(),
            "{short} freeze stderr"
        );
        let _ = fs::remove_dir_all(&root);
    }

    // 669 missing Part A plan
    {
        let root = temp_dir("669-missing-plan");
        let gm = root.join("research/experiments/xcii669/generator-manifest.json");
        fs::create_dir_all(gm.parent().unwrap()).unwrap();
        fs::copy(fixtures().join("madd_sweep_generator.json"), &gm).unwrap();
        let out = run_bin(
            "experiment_xcii669_run_sweep",
            &["--ledger", ".bench/xcii669/sessions.jsonl"],
            &root,
            &[],
        );
        let expected = refusals
            .get("xcii669_sweep")
            .unwrap()
            .get("missing_plan")
            .unwrap();
        assert_eq!(
            rc(&out),
            expected.get("rc").and_then(J::as_i64).unwrap() as i32
        );
        assert_eq!(
            stdout(&out),
            expected.get("stdout").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            normalize_root(&stderr(&out), &root),
            expected.get("stderr").and_then(J::as_str).unwrap()
        );
        let _ = fs::remove_dir_all(&root);
    }

    // 672 missing manifest and wrong count
    {
        let root = temp_dir("672-missing-manifest");
        let out = run_bin(
            "experiment_xcii672_run_sweep",
            &["--ledger", ".bench/xcii672/sessions.jsonl"],
            &root,
            &[],
        );
        let expected = refusals
            .get("xcii672_sweep")
            .unwrap()
            .get("missing_manifest")
            .unwrap();
        assert_eq!(
            rc(&out),
            expected.get("rc").and_then(J::as_i64).unwrap() as i32
        );
        assert_eq!(
            normalize_root(&stderr(&out), &root),
            expected.get("stderr").and_then(J::as_str).unwrap()
        );
        let gm = root.join("research/experiments/xcii672/generator-manifest.json");
        fs::create_dir_all(gm.parent().unwrap()).unwrap();
        fs::copy(fixtures().join("madd_sweep_generator.json"), &gm).unwrap();
        let out = run_bin(
            "experiment_xcii672_run_sweep",
            &["--ledger", ".bench/xcii672/sessions.jsonl"],
            &root,
            &[],
        );
        let expected = refusals
            .get("xcii672_sweep")
            .unwrap()
            .get("wrong_count")
            .unwrap();
        assert_eq!(
            rc(&out),
            expected.get("rc").and_then(J::as_i64).unwrap() as i32
        );
        assert_eq!(
            normalize_root(&stderr(&out), &root),
            expected.get("stderr").and_then(J::as_str).unwrap()
        );
        let _ = fs::remove_dir_all(&root);
    }
}

#[test]
fn xcii684_recheck_matches_python_document_and_stdout() {
    let repo = repo_root();
    let document = xcii684_recheck::build_recheck(&repo).unwrap();
    let text = json_indent2_sorted(&document);
    assert_eq!(text, fixture_text("xcii684_document.json"));
    let out = run_bin("experiment_xcii684_recheck_reserve_scope", &[], &repo, &[]);
    assert_eq!(rc(&out), 0, "{}", stderr(&out));
    assert_eq!(stdout(&out), fixture_text("xcii684_stdout.txt"));
    assert_eq!(stderr(&out), "");
}
