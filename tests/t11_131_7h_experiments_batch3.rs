//! T11.131.7h integration tests: native ports of the remaining
//! `research/experiments` Python batch (xcii691/692/703/704 widened cmadd
//! sweeps, xcii694/712 Montgomery classifiers, xcii695/708/710/713 reports,
//! xcii678 reserve classifier tests).  Fixtures were recorded from the Python
//! prototypes; no Python is invoked by these tests and no protected path or
//! real experiment artifact is written.

#[path = "t11_131_7h_support/mod.rs"]
mod support;

use std::fs;
use std::path::Path;

use support::*;
use tekmerion::tools::asm_mutations as am;
use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::sha256;
use tekmerion::tools::xcii691_generate;
use tekmerion::tools::xcii692_generate;
use tekmerion::tools::xcii704_generate;
use tekmerion::tools::xcii_widened_generator::{
    self as ws, Candidate, RoleMap, WError, WidenedConfig,
};

fn parse_json(text: &str) -> J {
    py_json::parse(text, ParseOptions::relaxed()).unwrap()
}

fn werr(error: WError) -> String {
    match error {
        WError::Die(m) | WError::Runtime(m) => m,
    }
}

fn role_map_from(value: &J) -> RoleMap {
    RoleMap {
        i: value.get("i").and_then(J::as_str).unwrap_or("").to_string(),
        h: value.get("h").and_then(J::as_str).unwrap_or("").to_string(),
        r: value.get("r").and_then(J::as_str).unwrap_or("").to_string(),
    }
}

fn assignment_projection(items: &[ws::Assignment]) -> J {
    J::arr(
        items
            .iter()
            .map(|a| {
                J::obj(vec![
                    ("role_map".to_string(), a.role_map.to_json()),
                    ("save_slot".to_string(), J::str(&a.save_slot)),
                ])
            })
            .collect(),
    )
}

fn spec_projection(specs: &[ws::Spec]) -> J {
    J::arr(
        specs
            .iter()
            .map(|s| {
                J::obj(vec![
                    ("meta".to_string(), s.meta.clone()),
                    (
                        "source_sha256".to_string(),
                        J::str(sha256::hex(s.source.as_bytes())),
                    ),
                    ("source_len".to_string(), J::int(s.source.len() as i64)),
                    (
                        "source_head".to_string(),
                        J::str(s.source.chars().take(120).collect::<String>()),
                    ),
                ])
            })
            .collect(),
    )
}

fn candidate_projection(c: &Candidate) -> J {
    J::obj(vec![
        ("id".to_string(), J::str(&c.id)),
        ("form".to_string(), J::str(&c.form)),
        ("kind".to_string(), J::str(&c.kind)),
        ("index".to_string(), J::int(c.index as i64)),
        ("original".to_string(), J::str(&c.original)),
        (
            "replacement".to_string(),
            J::arr(c.replacement.iter().map(|s| J::str(s)).collect()),
        ),
        (
            "required_dead_flags".to_string(),
            J::arr(c.required_dead_flags.iter().map(|s| J::str(s)).collect()),
        ),
        (
            "clobbered_regs".to_string(),
            J::arr(c.clobbered_regs.iter().map(|s| J::str(s)).collect()),
        ),
        ("equivalence".to_string(), J::str(&c.equivalence)),
        (
            "soundness_reason".to_string(),
            J::str(c.soundness_reason.clone().unwrap_or_default()),
        ),
    ])
}

fn candidate_from_json(value: &J) -> Candidate {
    Candidate {
        id: value
            .get("id")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string(),
        form: value
            .get("form")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string(),
        kind: value
            .get("kind")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string(),
        index: value.get("index").and_then(J::as_i64).unwrap_or(0) as usize,
        original: value
            .get("original")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string(),
        replacement: value
            .get("replacement")
            .and_then(J::as_arr)
            .map(|a| a.iter().filter_map(J::as_str).map(str::to_string).collect())
            .unwrap_or_default(),
        required_dead_flags: value
            .get("required_dead_flags")
            .and_then(J::as_arr)
            .map(|a| a.iter().filter_map(J::as_str).map(str::to_string).collect())
            .unwrap_or_default(),
        clobbered_regs: value
            .get("clobbered_regs")
            .and_then(J::as_arr)
            .map(|a| a.iter().filter_map(J::as_str).map(str::to_string).collect())
            .unwrap_or_default(),
        equivalence: value
            .get("equivalence")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string(),
        extra: Vec::new(),
        sound: None,
        soundness_reason: None,
    }
}

struct GenCase {
    tag: &'static str,
    config: &'static WidenedConfig,
}

fn gen_cases() -> Vec<GenCase> {
    vec![
        GenCase {
            tag: "xcii691",
            config: &xcii691_generate::CONFIG,
        },
        GenCase {
            tag: "xcii692",
            config: &xcii692_generate::CONFIG,
        },
        GenCase {
            tag: "xcii704",
            config: &xcii704_generate::CONFIG,
        },
    ]
}

#[test]
fn widened_generator_helpers_match_python_fixtures() {
    let repo = repo_root();
    let original_src = repo.join(".bench/s2n-bignum/x86/generic/bignum_cmadd.S");
    let original_obj = repo.join(".bench/s2n-bignum/x86/generic/bignum_cmadd.o");
    let include = repo.join(".bench/s2n-bignum/include");
    let original_text = fs::read_to_string(&original_src).unwrap();
    for case in gen_cases() {
        let fx = fixture_json(&format!("{}_generator.json", case.tag));
        let cfg = case.config;
        assert_eq!(
            cfg.experiment,
            fx.get("experiment").and_then(J::as_str).unwrap()
        );
        assert_eq!(cfg.tag, fx.get("tag").and_then(J::as_str).unwrap());
        assert_eq!(
            cfg.seed_register,
            fx.get("seed_register").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            cfg.seed_substitution,
            fx.get("seed_substitution").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            cfg.register_target as i64,
            fx.get("register_target").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            cfg.substitution_target as i64,
            fx.get("substitution_target").and_then(J::as_i64).unwrap()
        );
        let prior_seeds: Vec<i64> = cfg.prior_seeds.to_vec();
        let fixture_seeds: Vec<i64> = fx
            .get("prior_seeds")
            .and_then(J::as_arr)
            .unwrap()
            .iter()
            .filter_map(J::as_i64)
            .collect();
        assert_eq!(prior_seeds, fixture_seeds, "{} prior seeds", case.tag);
        let expected = fx.get("expected").unwrap();
        assert_eq!(
            cfg.expected_frozen_json_sha256,
            expected.get("frozen_json").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            cfg.expected_emitter_sha256,
            expected.get("emitter").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            cfg.expected_cargo_lock_sha256,
            expected.get("lock").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            ws::EXPECTED_BASELINE_ANSWER_SHA256,
            expected.get("baseline_sha").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            ws::EXPECTED_BASELINE_ANSWER_BYTES as i64,
            expected.get("baseline_bytes").and_then(J::as_i64).unwrap()
        );

        let frozen = fx.get("frozen_query_text").and_then(J::as_str).unwrap();
        let frozen_layout = fx.get("frozen_layout_plain").and_then(J::as_arr).unwrap();
        let plain_layout = ws::parse_frozen_layout_plain(frozen).unwrap();
        assert_eq!(plain_layout.0 as i64, frozen_layout[0].as_i64().unwrap());
        assert_eq!(plain_layout.1 as i64, frozen_layout[1].as_i64().unwrap());
        let q_layout = fx.get("query_layout").and_then(J::as_arr).unwrap();
        {
            let q = ws::parse_query_layout(frozen).unwrap();
            assert_eq!(q.0 as i64, q_layout[0].as_i64().unwrap());
            if q_layout.len() == 3 {
                assert_eq!(q.1 as i64, q_layout[1].as_i64().unwrap());
                assert_eq!(q.2 as i64, q_layout[2].as_i64().unwrap());
            } else {
                // XCII.691 Python exposes only the 2-tuple parse_frozen_layout.
                assert_eq!(q.1, 1);
                assert_eq!(q.2 as i64, q_layout[1].as_i64().unwrap());
            }
        }
        let generated_plain = ws::generate_query_plain(frozen, 0x82, 0x7f).unwrap();
        assert_eq!(
            generated_plain,
            fx.get("generated_plain").and_then(J::as_str).unwrap(),
            "{} plain query",
            case.tag
        );
        if cfg.statement_adaptation {
            let generated =
                ws::generate_query_adapted(frozen, 0x82, 0x7f, 2, &["R14".to_string()]).unwrap();
            assert_eq!(
                generated,
                fx.get("generated_adapted").and_then(J::as_str).unwrap(),
                "{} adapted query",
                case.tag
            );
            let _ = ws::generate_query_adapted(frozen, 0x80, 0x7e, 1, &[]).unwrap();
            let (match_text, names) = ws::parse_maychange_register_list(&generated).unwrap();
            assert_eq!(
                match_text,
                fx.get("adapted_maychange_match")
                    .and_then(J::as_str)
                    .unwrap()
            );
            let fixture_names: Vec<String> = fx
                .get("adapted_maychange_names")
                .and_then(J::as_arr)
                .unwrap()
                .iter()
                .filter_map(J::as_str)
                .map(str::to_string)
                .collect();
            assert_eq!(names, fixture_names);
            let err = ws::generate_query_adapted(frozen, 0x80, 0x7e, 1, &["bad;reg".to_string()])
                .unwrap_err();
            assert_eq!(
                werr(err),
                fx.get("invalid_maychange_error")
                    .and_then(J::as_str)
                    .unwrap(),
                "{} invalid maychange",
                case.tag
            );
        }

        // Original object layout (read-only objdump).
        let layout = ws::decode_layout_exact(&original_obj, cfg.statement_adaptation).unwrap();
        let layout_fx = fx.get("original_layout").unwrap();
        assert_eq!(
            layout.ret_full as i64,
            layout_fx.get("ret_full").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            layout.ret_stripped as i64,
            layout_fx.get("ret_stripped").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            layout.text_size as i64,
            layout_fx.get("text_size").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            layout.span as i64,
            layout_fx.get("span").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            layout.exit_label as i64,
            layout_fx.get("exit_label").and_then(J::as_i64).unwrap()
        );
        assert_eq!(
            layout.epilogue_pop_count as i64,
            layout_fx
                .get("epilogue_pop_count")
                .and_then(J::as_i64)
                .unwrap()
        );
        let pops: Vec<String> = layout_fx
            .get("epilogue_pops")
            .and_then(J::as_arr)
            .unwrap()
            .iter()
            .filter_map(J::as_str)
            .map(str::to_string)
            .collect();
        assert_eq!(layout.epilogue_pops, pops);
        assert_eq!(
            layout.instruction_count as i64,
            layout_fx
                .get("instruction_count")
                .and_then(J::as_i64)
                .unwrap()
        );
        if let Some(entry) = layout_fx.get("entry_label").and_then(J::as_i64) {
            assert_eq!(layout.entry_label as i64, entry, "{} entry_label", case.tag);
        }

        // Register pool, fresh assignments, specs, refusals.
        let pool = ws::decode_register_pool(&original_text, &original_obj).unwrap();
        assert_json_eq(
            &pool.to_json(),
            fx.get("pool").unwrap(),
            &format!("{} pool", case.tag),
        );
        let fresh = ws::fresh_register_assignments(&pool);
        assert_json_eq(
            &assignment_projection(&fresh),
            fx.get("fresh_assignments").unwrap(),
            &format!("{} fresh", case.tag),
        );
        let reg_specs =
            ws::register_permutation_specs(&original_text, cfg.seed_register, &pool).unwrap();
        assert_json_eq(
            &spec_projection(&reg_specs),
            fx.get("register_specs").unwrap(),
            &format!("{} register specs", case.tag),
        );
        for item in fx.get("rewrite_refusals").and_then(J::as_arr).unwrap() {
            let assignment = role_map_from(item.get("assignment").unwrap());
            let slot = item.get("save_slot").and_then(J::as_str).unwrap();
            let actual = ws::rewrite_cmadd_register_source(&original_text, &assignment, Some(slot));
            let expected_err = item.get("error").and_then(J::as_str);
            match (actual, expected_err) {
                (Err(e), Some(msg)) => assert_eq!(werr(e), msg, "{} rewrite refusal", case.tag),
                (Ok(_), None) => {}
                (Ok(_), Some(msg)) => panic!("{} expected refusal {msg}", case.tag),
                (Err(e), None) => panic!("{} unexpected refusal {}", case.tag, werr(e)),
            }
        }

        // Plain preprocessed source and substitution catalogue.
        let plain = ws::preprocess_clean(&include, &original_src).unwrap();
        assert_eq!(
            sha256::hex(plain.as_bytes()),
            fx.get("plain_sha256").and_then(J::as_str).unwrap()
        );
        assert_eq!(
            plain.len() as i64,
            fx.get("plain_len").and_then(J::as_i64).unwrap()
        );
        let catalogue = ws::substitution_catalogue(&plain).unwrap();
        let cat_fx = fx.get("catalogue_projection").unwrap();
        assert_eq!(
            catalogue.items.len() as i64,
            cat_fx
                .get("counts")
                .unwrap()
                .get("items")
                .and_then(J::as_i64)
                .unwrap()
        );
        assert_eq!(
            catalogue.raw.len() as i64,
            cat_fx
                .get("counts")
                .unwrap()
                .get("raw")
                .and_then(J::as_i64)
                .unwrap()
        );
        assert_json_eq(
            &catalogue.forms,
            cat_fx.get("forms").unwrap(),
            &format!("{} catalogue forms", case.tag),
        );
        assert_json_eq(
            &catalogue.stage_reasons,
            cat_fx.get("stage_reasons").unwrap(),
            &format!("{} stage reasons", case.tag),
        );
        let sound_proj = J::arr(catalogue.sound.iter().map(candidate_projection).collect());
        assert_json_eq(
            &sound_proj,
            cat_fx.get("sound").unwrap(),
            &format!("{} sound candidates", case.tag),
        );
        let refused_proj = J::arr(catalogue.refused.iter().map(candidate_projection).collect());
        assert_json_eq(
            &refused_proj,
            cat_fx.get("refused").unwrap(),
            &format!("{} refused candidates", case.tag),
        );

        let items = am::parse(&plain);
        for case_manual in fx.get("manual_verify").and_then(J::as_arr).unwrap() {
            let cand = candidate_from_json(case_manual.get("candidate").unwrap());
            let (ok, reason) = ws::verify_substitution_candidate(&items, &cand).unwrap();
            assert_eq!(
                ok,
                case_manual.get("ok").and_then(J::as_bool).unwrap(),
                "{} manual verify {}",
                case.tag,
                case_manual.get("label").and_then(J::as_str).unwrap()
            );
            assert_eq!(
                reason,
                case_manual.get("reason").and_then(J::as_str).unwrap(),
                "{} manual verify reason",
                case.tag
            );
        }
        let subst_specs =
            ws::instruction_substitution_specs(&plain, cfg.seed_substitution).unwrap();
        assert_json_eq(
            &spec_projection(&subst_specs),
            fx.get("subst_specs").unwrap(),
            &format!("{} subst specs", case.tag),
        );

        for (label, expected) in fx.get("refusals").unwrap().as_obj().unwrap() {
            let input = match label.as_str() {
                "empty" => "",
                "at_close" => "REFUSED at close: something",
                "by_structure" => "REFUSED by structure: bad",
                "at_close_refused" => "REFUSED at close: refused (reason=x)",
                _ => panic!("unknown refusal label {label}"),
            };
            assert_eq!(
                ws::classify_refusal(input),
                expected.as_str().unwrap(),
                "{} classify_refusal {label}",
                case.tag
            );
        }

        // Prior manifest digest dedupe.
        let own_dir = repo.join("research/experiments").join(case.tag);
        let prior = ws::load_prior_digest_sources(&repo, &own_dir, None).unwrap();
        let prior_fx = fx.get("prior").unwrap();
        assert_eq!(
            prior.paths.len() as i64,
            prior_fx.get("paths_count").and_then(J::as_i64).unwrap(),
            "{} prior paths count",
            case.tag
        );
        let mut actual_paths: Vec<String> = prior.paths.iter().map(|p| ws::rel(&repo, p)).collect();
        actual_paths.sort();
        let fixture_paths: Vec<String> = prior_fx
            .get("paths")
            .and_then(J::as_arr)
            .unwrap()
            .iter()
            .filter_map(J::as_str)
            .map(str::to_string)
            .collect();
        assert_eq!(actual_paths, fixture_paths, "{} prior paths", case.tag);
        assert_eq!(
            prior.metadata.len() as i64,
            prior_fx.get("metadata_count").and_then(J::as_i64).unwrap()
        );
        let mut actual_meta: Vec<(String, i64)> = prior
            .metadata
            .iter()
            .map(|(p, m)| (p.clone(), m.digests_count as i64))
            .collect();
        actual_meta.sort();
        let fixture_meta: Vec<(String, i64)> = prior_fx
            .get("metadata")
            .and_then(J::as_obj)
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_i64().unwrap()))
            .collect();
        let mut fixture_meta_sorted = fixture_meta.clone();
        fixture_meta_sorted.sort();
        assert_eq!(
            actual_meta, fixture_meta_sorted,
            "{} prior metadata",
            case.tag
        );
        assert_eq!(
            prior.per_file.len() as i64,
            prior_fx.get("per_file_count").and_then(J::as_i64).unwrap()
        );
        let mut actual_per: Vec<(String, i64)> = prior
            .per_file
            .iter()
            .map(|(p, d)| (p.clone(), d.len() as i64))
            .collect();
        actual_per.sort();
        let fixture_per: Vec<(String, i64)> = prior_fx
            .get("per_file_counts")
            .and_then(J::as_obj)
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_i64().unwrap()))
            .collect();
        let mut fixture_per_sorted = fixture_per.clone();
        fixture_per_sorted.sort();
        assert_eq!(
            actual_per, fixture_per_sorted,
            "{} prior per_file",
            case.tag
        );
        assert_eq!(
            prior.sources.len() as i64,
            prior_fx.get("sources_count").and_then(J::as_i64).unwrap()
        );
        let actual_union: Vec<String> = prior.sources.keys().cloned().collect();
        let fixture_union: Vec<String> = prior_fx
            .get("sources_union_sorted")
            .and_then(J::as_arr)
            .unwrap()
            .iter()
            .filter_map(J::as_str)
            .map(str::to_string)
            .collect();
        assert_eq!(actual_union, fixture_union, "{} prior union", case.tag);
    }
}

fn freeze_from_fixture(value: &J) -> tekmerion::tools::xcii6_generator::FreezeRecord {
    use tekmerion::tools::xcii6_generator::{FreezeCheck, FreezeRecord};
    let checks = value
        .get("checks")
        .and_then(J::as_arr)
        .unwrap()
        .iter()
        .map(|c| FreezeCheck {
            label: c.get("label").and_then(J::as_str).unwrap().to_string(),
            path: c.get("path").and_then(J::as_str).unwrap().to_string(),
            expected_sha256: c
                .get("expected_sha256")
                .and_then(J::as_str)
                .unwrap()
                .to_string(),
            live_sha256: c
                .get("live_sha256")
                .and_then(J::as_str)
                .unwrap()
                .to_string(),
            expected_bytes: c.get("expected_bytes").and_then(J::as_i64),
            live_bytes: c.get("live_bytes").and_then(J::as_i64).unwrap(),
            match_ok: c.get("match").and_then(J::as_bool).unwrap(),
        })
        .collect();
    FreezeRecord {
        frozen_json: value
            .get("frozen_json")
            .and_then(J::as_str)
            .unwrap()
            .to_string(),
        frozen_json_sha256: value
            .get("frozen_json_sha256")
            .and_then(J::as_str)
            .unwrap()
            .to_string(),
        git_revision: value
            .get("git_revision")
            .and_then(J::as_str)
            .map(str::to_string),
        checks,
    }
}

struct SweepCase {
    tag: &'static str,
    config: &'static tekmerion::tools::xcii_widened_sweep::WidenedSweepConfig,
}

fn sweep_cases() -> Vec<SweepCase> {
    vec![
        SweepCase {
            tag: "xcii691",
            config: &tekmerion::tools::xcii691_sweep::CONFIG,
        },
        SweepCase {
            tag: "xcii692",
            config: &tekmerion::tools::xcii692_sweep::CONFIG,
        },
        SweepCase {
            tag: "xcii704",
            config: &tekmerion::tools::xcii704_sweep::CONFIG,
        },
    ]
}

#[test]
fn widened_sweep_plan_parse_and_manifest_match_python_fixtures() {
    use tekmerion::tools::xcii6_sweep::parse_output_cmadd;
    use tekmerion::tools::xcii_widened_sweep::{
        freeze_variants, load_plan_adapted, load_plan_old, load_plan_old_adapted, operator_prefix,
        verify_baseline_704, write_manifest_new, write_manifest_old,
    };
    let repo = repo_root();
    for case in sweep_cases() {
        let fx = fixture_json(&format!("{}_sweep.json", case.tag));
        let cfg = case.config;
        assert_eq!(
            cfg.operators,
            &fx.get("operators")
                .and_then(J::as_arr)
                .unwrap()
                .iter()
                .filter_map(J::as_str)
                .collect::<Vec<_>>()[..]
        );
        let manifest_path = repo
            .join("research/experiments")
            .join(case.tag)
            .join("generator-manifest.json");
        let (data, plan) = if cfg.new_style {
            load_plan_adapted(&manifest_path, cfg.operators).unwrap()
        } else if cfg.adaptation_fields {
            load_plan_old_adapted(&manifest_path, cfg.operators).unwrap()
        } else {
            load_plan_old(&manifest_path, cfg.operators).unwrap()
        };
        assert_eq!(
            plan.len() as i64,
            fx.get("manifest_plan_len").and_then(J::as_i64).unwrap(),
            "{} plan len",
            case.tag
        );
        assert_json_eq(
            &J::arr(plan.clone()),
            fx.get("manifest_plan").unwrap(),
            &format!("{} manifest plan", case.tag),
        );
        let ordered = operator_prefix(&plan, cfg.operators);
        let keys: Vec<J> = ordered
            .iter()
            .map(|row| {
                J::arr(vec![
                    J::str(row.get("operator").and_then(J::as_str).unwrap_or("")),
                    J::int(row.get("index").and_then(J::as_i64).unwrap_or(0)),
                ])
            })
            .collect();
        assert_json_eq(
            &J::arr(keys),
            fx.get("operator_prefix_keys").unwrap(),
            &format!("{} operator prefix", case.tag),
        );

        for case_parse in fx.get("parse_output_cases").and_then(J::as_arr).unwrap() {
            let name = case_parse.get("name").and_then(J::as_str).unwrap();
            let text = case_parse.get("text").and_then(J::as_str).unwrap();
            let parsed = parse_output_cmadd(text);
            assert_json_eq(
                &parsed,
                case_parse.get("expected").unwrap(),
                &format!("{} parse_output {name}", case.tag),
            );
        }

        // write_manifest parity on a temp root with the fixture's fixed relative layout.
        let wm = fx.get("write_manifest").unwrap();
        let root = temp_dir(&format!("wm-{}", case.tag));
        let write_file = |rel: &str, text: &str| {
            let path = root.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
        };
        let gen_rel = wm
            .get("generator_manifest_rel")
            .and_then(J::as_str)
            .unwrap();
        let gen_text = wm
            .get("generator_manifest_text")
            .and_then(J::as_str)
            .unwrap();
        write_file(gen_rel, gen_text);
        let log_rel = wm.get("log_rel").and_then(J::as_str).unwrap();
        let log_text = wm.get("log_text").and_then(J::as_str).unwrap();
        write_file(log_rel, log_text);
        let gen_path = root.join(gen_rel);
        let gen_data = parse_json(gen_text);
        let synthetic_plan = wm.get("plan").and_then(J::as_arr).unwrap().to_vec();
        let rows = wm.get("rows").and_then(J::as_arr).unwrap().to_vec();
        assert_eq!(
            gen_data.get("experiment").and_then(J::as_str),
            Some(data.get("experiment").and_then(J::as_str).unwrap_or(""))
        );
        let freeze_before = freeze_from_fixture(wm.get("freeze_before").unwrap());
        let freeze_after = freeze_from_fixture(wm.get("freeze_after").unwrap());
        let stop = wm.get("stop").and_then(J::as_str).unwrap();
        let ledger = wm.get("ledger_info").unwrap().clone();
        let variant_rel = wm.get("variant_manifest_rel").and_then(J::as_str).unwrap();
        let out_path = root.join(variant_rel);
        let manifest = if cfg.new_style {
            let sweep_freeze_rel = wm.get("sweep_freeze_rel").and_then(J::as_str).unwrap();
            let sweep_freeze_text = wm.get("sweep_freeze_text").and_then(J::as_str).unwrap();
            write_file(sweep_freeze_rel, sweep_freeze_text);
            write_manifest_new(
                cfg,
                &root,
                &out_path,
                &gen_path,
                &gen_data,
                &synthetic_plan,
                &rows,
                stop,
                &freeze_before,
                &freeze_after,
                true,
                ledger,
                &root.join(sweep_freeze_rel),
            )
            .unwrap()
        } else {
            write_manifest_old(
                cfg,
                &root,
                &out_path,
                &gen_path,
                &gen_data,
                &synthetic_plan,
                &rows,
                stop,
                &freeze_before,
                &freeze_after,
                true,
                ledger,
            )
            .unwrap()
        };
        assert_json_eq(
            &manifest,
            wm.get("manifest").unwrap(),
            &format!("{} write_manifest result", case.tag),
        );
        let actual_text = fs::read_to_string(&out_path).unwrap();
        assert_eq!(
            actual_text,
            wm.get("written_text").and_then(J::as_str).unwrap(),
            "{} write_manifest bytes",
            case.tag
        );

        if case.tag == "xcii704" {
            assert_json_eq(
                &freeze_variants(&plan),
                fx.get("freeze_variants_projection").unwrap(),
                "xcii704 freeze_variants",
            );
            let mut baseline_data = J::obj(vec![(
                "baseline_original".to_string(),
                fx.get("baseline_original").unwrap().clone(),
            )]);
            if let Some(members) = baseline_data.as_obj_mut() {
                if let Some(J::Obj(bmembers)) = members
                    .iter_mut()
                    .find(|(k, _)| k == "baseline_original")
                    .map(|(_, v)| v)
                {
                    let answer_rel = format!(".bench/t11_131_7h/wm/xcii704/original.answer");
                    let src = repo.join(".bench/xcii704/answer/original.answer");
                    let dst = root.join(&answer_rel);
                    fs::create_dir_all(dst.parent().unwrap()).unwrap();
                    fs::copy(&src, &dst).unwrap();
                    for (k, v) in bmembers.iter_mut() {
                        if k == "answer" {
                            *v = J::str(&answer_rel);
                        }
                    }
                }
            }
            let matched = verify_baseline_704(&root, &baseline_data).unwrap();
            assert_eq!(matched.get("match").and_then(J::as_bool), Some(true));
            assert_eq!(
                matched.get("sha256").and_then(J::as_str),
                fx.get("baseline_original")
                    .unwrap()
                    .get("answer_sha256")
                    .and_then(J::as_str)
            );
            let missing = verify_baseline_704(
                &root,
                &J::obj(vec![(
                    "baseline_original".to_string(),
                    J::obj(vec![("answer".to_string(), J::str("missing.answer"))]),
                )]),
            )
            .unwrap();
            assert_eq!(missing.get("match").and_then(J::as_bool), Some(false));
            assert_eq!(missing.get("sha256"), Some(&J::Null));
        }
        let _ = fs::remove_dir_all(&root);
    }
}

#[test]
fn xcii695_reports_match_python_fixtures() {
    use tekmerion::tools::xcii695_reports::{
        build_optimisation_report, build_scaling_report, render_optimisation_md, render_scaling_md,
    };
    let repo = repo_root();
    let fx = fixture_json("xcii695_reports.json");
    let opt = build_optimisation_report(&repo).unwrap();
    let opt_fx = fx.get("optimisation").unwrap();
    assert_json_eq(
        &opt,
        opt_fx.get("report").unwrap(),
        "xcii695 optimisation report",
    );
    assert_eq!(
        render_optimisation_md(&opt),
        opt_fx.get("md").and_then(J::as_str).unwrap(),
        "xcii695 optimisation markdown"
    );
    let scaling = build_scaling_report(&repo).unwrap();
    let scaling_fx = fx.get("scaling").unwrap();
    assert_json_eq(
        &scaling,
        scaling_fx.get("report").unwrap(),
        "xcii695 scaling report",
    );
    assert_eq!(
        render_scaling_md(&scaling),
        scaling_fx.get("md").and_then(J::as_str).unwrap(),
        "xcii695 scaling markdown"
    );
}

#[test]
fn xcii708_report_matches_python_fixture() {
    use tekmerion::tools::xcii708_report::{build_report, render_json, render_md};
    let repo = repo_root();
    let fx = fixture_json("xcii708_report.json");
    let report = build_report(&repo).unwrap();
    assert_json_eq(&report, fx.get("report").unwrap(), "xcii708 report");
    assert_eq!(
        render_md(&report),
        fx.get("md").and_then(J::as_str).unwrap(),
        "xcii708 markdown"
    );
    assert_eq!(
        render_json(&report),
        fx.get("json").and_then(J::as_str).unwrap(),
        "xcii708 json"
    );
}

#[test]
fn xcii710_event_trace_and_upstream_match_python_fixtures() {
    use tekmerion::tools::xcii710_reports::{measure_upstream, render_ml, render_upstream};
    let repo = repo_root();
    let fx = fixture_json("xcii710.json");
    let repo_str = repo.to_string_lossy().replace('\\', "/");
    for (name, entry) in fx.get("instances").unwrap().as_obj().unwrap() {
        let instance_text =
            fs::read_to_string(repo.join("research/experiments/xcii710").join(name)).unwrap();
        let instance = parse_json(&instance_text);
        let rendered = render_ml(&instance, &repo)
            .unwrap()
            .replace(&repo_str, "<REPO>");
        assert_eq!(
            rendered,
            entry.get("ml_norm").and_then(J::as_str).unwrap(),
            "xcii710 render_ml {name}"
        );
    }
    let root = temp_dir("xcii710-synthetic");
    let syn_rel = "synthetic-problems.json";
    let syn_text = fx
        .get("synthetic_problems_text")
        .and_then(J::as_str)
        .unwrap();
    fs::write(root.join(syn_rel), syn_text).unwrap();
    let report = measure_upstream(&root.join(syn_rel)).unwrap();
    assert_json_eq(
        &report,
        fx.get("synthetic_report").unwrap(),
        "xcii710 synthetic upstream report",
    );
    assert_eq!(
        render_upstream(&report),
        fx.get("synthetic_rendered").and_then(J::as_str).unwrap(),
        "xcii710 synthetic upstream rendered"
    );
    let _ = fs::remove_dir_all(&root);

    // Read-only CLI check against the committed loop_select_ct.ml.
    let out = run_bin(
        "experiment_xcii710_gen_event_trace",
        &[
            "--instance",
            "research/experiments/xcii710/instance_loop_select.json",
            "--out",
            "research/experiments/xcii710/loop_select_ct.ml",
            "--check",
        ],
        &repo,
        &[],
    );
    assert_eq!(
        rc(&out),
        0,
        "gen_event_trace --check stderr: {}",
        stderr(&out)
    );
    assert!(stdout(&out).contains("gen_event_trace: OK"));
}

#[test]
fn xcii713_report_and_demo_parsing_match_python_fixture() {
    use tekmerion::tools::xcii713_report::{
        build_document, parse_demo, render_json, verify_fixture_binding,
    };
    let repo = repo_root();
    let fx = fixture_json("xcii713.json");
    let built = build_document(&repo).unwrap();
    assert_json_eq(
        &built.document,
        fx.get("document").unwrap(),
        "xcii713 document",
    );
    assert_eq!(
        render_json(&built.document),
        {
            let mut text = fx.get("document").unwrap().dumps_pretty(2, true, true);
            text.push('\n');
            text
        },
        "xcii713 json render"
    );
    assert_eq!(
        built.markdown,
        fx.get("md").and_then(J::as_str).unwrap(),
        "xcii713 markdown"
    );
    let demo_text =
        fs::read_to_string(repo.join("research/experiments/xcii713/rust-demo.txt")).unwrap();
    let parsed = parse_demo(&demo_text).unwrap();
    let valid = fx.get("parse_valid").unwrap();
    assert_eq!(parsed.body, valid.get("body").and_then(J::as_str).unwrap());
    assert_eq!(
        parsed.digest,
        valid.get("digest").and_then(J::as_str).unwrap()
    );
    assert_json_eq(
        &parsed.fields,
        valid.get("fields").unwrap(),
        "xcii713 demo fields",
    );
    let problems = verify_fixture_binding(&repo, &parsed.fields).unwrap();
    assert_eq!(
        J::arr(problems.iter().map(|s| J::str(s)).collect()),
        *fx.get("fixture_binding_problems").unwrap(),
        "xcii713 fixture binding problems"
    );
    let tampered = demo_text.replace("lifted_equations=6", "lifted_equations=7");
    assert_eq!(
        parse_demo(&tampered).unwrap_err(),
        fx.get("tampered_error").and_then(J::as_str).unwrap()
    );
    assert_eq!(
        parse_demo("no digest marker").unwrap_err(),
        "rust-demo.txt has no report_canonical_sha256 line"
    );
    let readme = fs::read_to_string(repo.join("research/experiments/xcii713/README.md")).unwrap();
    for command in [
        "cargo test --offline",
        "deterministic_carry_bound_report_and_digest",
        "experiment_xcii713_report -- --check",
        "cargo test --offline --test xcii713_carry_bound_canonical",
    ] {
        assert!(readme.contains(command), "xcii713 README missing {command}");
        assert!(
            built.markdown.contains(command),
            "xcii713 markdown missing {command}"
        );
    }
    // Read-only CLI check against committed report.json/report.md.
    let out = run_bin("experiment_xcii713_report", &["--check"], &repo, &[]);
    assert_eq!(rc(&out), 0, "xcii713 --check stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("experiment_xcii713_report: check=ok demo_sha256="));
}

fn row_by_task<'a>(rows: &'a [J], task: &str) -> Option<&'a J> {
    rows.iter()
        .find(|r| r.get("task").and_then(J::as_str) == Some(task))
}

fn expect_str_map(value: &J) -> std::collections::BTreeMap<String, i64> {
    value
        .as_obj()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_i64().unwrap()))
        .collect()
}

#[test]
fn montmul_classifier_helpers_and_committed_outputs_match_python() {
    use std::collections::{BTreeMap, BTreeSet};
    use tekmerion::tools::csv;
    use tekmerion::tools::montmul_classify::{self as mc, Paths, Variant, CSV_COLUMNS, SCOPE_OPS};
    let repo = repo_root();
    // The committed XCII.694/XCII.712 outputs are historical experiment results
    // bound to the immutable 80-row unsupported scope captured at experiment
    // time. That population comes from a pinned manifest, never from the live
    // ledger (which later admitted two of those rows).
    let manifest_text =
        fs::read_to_string(repo.join("tests/fixtures/t11_131_7h/montmul_classifier_scope.json"))
            .unwrap();
    let manifest = parse_json(&manifest_text);
    let historical_tasks: Vec<String> = manifest
        .get("tasks")
        .and_then(J::as_arr)
        .expect("historical scope manifest tasks")
        .iter()
        .map(|v| v.as_str().expect("task id").to_string())
        .collect();
    assert_eq!(historical_tasks.len(), 80);
    let mut sorted_tasks = historical_tasks.clone();
    sorted_tasks.sort();
    assert_eq!(historical_tasks, sorted_tasks, "manifest task order");
    assert_eq!(
        historical_tasks.iter().collect::<BTreeSet<_>>().len(),
        80,
        "manifest task ids must be unique"
    );
    // Independent tamper pin: the fixture manifest bytes are fixed by this
    // digest (computed over newline-joined sorted task ids).
    assert_eq!(
        sha256::hex(format!("{}\n", historical_tasks.join("\n")).as_bytes()),
        "d3292e21cde2de3858a0ecb48377e2be7605947dfe167a73adf49ad84daf44e1"
    );
    let historical_scope: BTreeSet<String> = historical_tasks.into_iter().collect();

    // Live scope is derived from the coverage ledger authority for cross-check
    // only: every historical task is still in the ledger, and the difference
    // between the historical and live scope is exactly the set of historical
    // tasks the ledger now records as official_accepted.
    let coverage_text = fs::read_to_string(repo.join("research/axis-a/coverage.csv")).unwrap();
    let coverage_rows = csv::parse_dicts(&coverage_text).unwrap();
    let coverage_status: BTreeMap<String, String> = coverage_rows
        .iter()
        .filter(|row| SCOPE_OPS.contains(&row.get("op").map(|s| s.as_str()).unwrap_or("")))
        .map(|row| {
            (
                row.get("task").cloned().unwrap_or_default(),
                row.get("status").cloned().unwrap_or_default(),
            )
        })
        .collect();
    for task in &historical_scope {
        assert!(
            coverage_status.contains_key(task),
            "historical scope task {task} missing from live coverage ledger"
        );
    }
    let live_scope: BTreeSet<String> = coverage_status
        .iter()
        .filter(|(_, status)| status.as_str() != "official_accepted")
        .map(|(task, _)| task.clone())
        .collect();
    let admitted_from_historical: BTreeSet<String> = coverage_status
        .iter()
        .filter(|(task, status)| {
            historical_scope.contains(*task) && status.as_str() == "official_accepted"
        })
        .map(|(task, _)| task.clone())
        .collect();
    let expected_live: BTreeSet<String> = historical_scope
        .difference(&admitted_from_historical)
        .cloned()
        .collect();
    assert_eq!(
        live_scope, expected_live,
        "live unsupported scope must equal the historical scope minus admitted tasks"
    );
    for variant in [Variant::Xcii694, Variant::Xcii712] {
        let tag = variant.experiment().to_lowercase().replace('.', "");
        let fx = fixture_json(&format!("{tag}_classifier.json"));
        let exp_dir = repo.join("research/experiments").join(&tag);
        let doc_text = fs::read_to_string(exp_dir.join("classification.json")).unwrap();
        let doc = parse_json(&doc_text);
        assert_eq!(
            doc.get("schema").and_then(J::as_str),
            Some(variant.schema())
        );
        assert_eq!(
            doc.get("outcome").and_then(J::as_str),
            Some(variant.outcome())
        );
        assert_json_eq(
            doc.get("scope").unwrap(),
            fx.get("scope").unwrap(),
            &format!("{tag} scope"),
        );
        assert_json_eq(
            doc.get("counts").unwrap(),
            fx.get("counts").unwrap(),
            &format!("{tag} counts"),
        );
        assert_eq!(
            doc.get("outcome_summary").and_then(J::as_str),
            Some(variant.outcome_summary())
        );
        let rows = doc.get("rows").and_then(J::as_arr).unwrap();
        assert_eq!(rows.len(), 80);
        let tasks: Vec<String> = rows
            .iter()
            .map(|r| r.get("task").and_then(J::as_str).unwrap().to_string())
            .collect();
        let mut sorted_tasks = tasks.clone();
        sorted_tasks.sort();
        assert_eq!(tasks, sorted_tasks, "{tag} task order");
        assert_eq!(
            tasks.iter().cloned().collect::<BTreeSet<_>>(),
            historical_scope,
            "{tag} historical scope set"
        );
        let outcome = doc.get("outcome").and_then(J::as_str).unwrap();
        let scope = doc.get("scope").unwrap();
        let counts = doc.get("counts").unwrap();
        let emitted_count = scope.get("emitted").and_then(J::as_i64).unwrap();
        assert_eq!(scope.get("guard_refused").and_then(J::as_i64), Some(8));
        assert_eq!(
            scope.get("disclosed_development_rows").and_then(J::as_i64),
            Some(16)
        );
        let token_counts = expect_str_map(counts.get("by_refusal_token").unwrap());
        let idiom_counts = expect_str_map(counts.get("by_decoded_idiom").unwrap());
        assert_eq!(counts.get("dev_shape_matches").and_then(J::as_i64), Some(0));
        assert_eq!(
            counts
                .get("same_shape_kernel_constructor_true")
                .and_then(J::as_i64),
            Some(0)
        );
        if variant == Variant::Xcii694 {
            assert_eq!(outcome, "B");
            assert_eq!(emitted_count, 0);
            let expected: BTreeMap<String, i64> = [
                ("almost-montgomery-square-no-constructor", 2),
                ("guard-held-out:sm2", 8),
                ("montgomery-core-theorem-cheated", 12),
                ("montgomery-karatsuba-almost-unregistered", 8),
                ("montgomery-karatsuba-no-vector-product", 16),
                ("montgomery-word-no-nprime-multiply", 4),
                ("montgomery-x86-almost-unregistered", 2),
                ("montgomery-x86-no-nprime-multiply", 4),
                ("montgomery-x86-select-count", 4),
                ("no-nonoverlapping-shape", 1),
                ("op-token-not-registered", 1),
                ("unrecognised-postcondition-equality-shape", 14),
                ("variable-length-modifier-no-close", 3),
                ("x86-return-offset-mismatch", 1),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
            assert_eq!(token_counts, expected, "xcii694 refusal tokens");
            assert_eq!(
                idiom_counts,
                [
                    ("montgomery-karatsuba".to_string(), 12),
                    ("none".to_string(), 68)
                ]
                .into_iter()
                .collect()
            );
        } else {
            assert_eq!(outcome, "C");
            assert_eq!(emitted_count, 4);
            let expected: BTreeMap<String, i64> = [
                ("almost-montgomery-square-no-constructor", 2),
                ("emitted", 4),
                ("guard-held-out:sm2", 8),
                ("montgomery-core-theorem-cheated", 12),
                ("montgomery-karatsuba-almost-unregistered", 16),
                ("montgomery-karatsuba-no-vector-product", 16),
                ("montgomery-word-no-nprime-multiply", 4),
                ("montgomery-x86-almost-unregistered", 4),
                ("montgomery-x86-no-nprime-multiply", 4),
                ("montgomery-x86-select-count", 4),
                ("no-nonoverlapping-shape", 1),
                ("op-token-not-registered", 1),
                ("variable-length-modifier-no-close", 3),
                ("x86-return-offset-mismatch", 1),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
            assert_eq!(token_counts, expected, "xcii712 refusal tokens");
            assert!(!token_counts.contains_key("unrecognised-postcondition-equality-shape"));
            assert_eq!(
                idiom_counts,
                [
                    ("montgomery-karatsuba".to_string(), 12),
                    ("montgomery-word-carry".to_string(), 4),
                    ("none".to_string(), 64),
                ]
                .into_iter()
                .collect()
            );
        }
        // Query form parity across all 80 public queries, plus committed row cross-check.
        let mut query_by_task: BTreeMap<String, String> = BTreeMap::new();
        for case in fx.get("query_form_cases").and_then(J::as_arr).unwrap() {
            let task = case.get("task").and_then(J::as_str).unwrap();
            let query = case.get("query").and_then(J::as_str).unwrap();
            query_by_task.insert(task.to_string(), query.to_string());
            let actual = mc::parse_query_form(query).unwrap();
            assert_json_eq(
                &actual,
                case.get("form").unwrap(),
                &format!("{tag} parse_query_form {task}"),
            );
            let row = row_by_task(rows, task).unwrap();
            assert_json_eq(
                row.get("query_form").unwrap(),
                &actual,
                &format!("{tag} committed row query_form {task}"),
            );
        }
        assert_eq!(query_by_task.len(), 80);
        // Row pure helper parity from Python-recorded projections.
        for case in fx.get("row_cases").and_then(J::as_arr).unwrap() {
            let task = case.get("task").and_then(J::as_str).unwrap();
            let last_line = case.get("last_line").and_then(J::as_str).unwrap();
            let emitted = case.get("emitted").and_then(J::as_bool).unwrap();
            let result = J::obj(vec![
                ("last_line".to_string(), J::str(last_line)),
                ("emitted".to_string(), J::bool(emitted)),
                (
                    "route_reasons".to_string(),
                    case.get("route_reasons").unwrap().clone(),
                ),
            ]);
            let query_form = case.get("query_form").unwrap();
            let expected = case.get("expected").unwrap();
            let (plan, detail) = mc::parse_decoded_plan(&result, query_form).unwrap();
            assert_json_eq(
                &plan.clone().unwrap_or(J::Null),
                expected.get("plan").unwrap_or(&J::Null),
                &format!("{tag} parse_decoded_plan {task}"),
            );
            assert_eq!(
                J::arr(detail.iter().map(|s| J::str(s)).collect()),
                match expected.get("detail").unwrap() {
                    J::Null => J::arr(Vec::new()),
                    other => J::arr(vec![other.clone()]),
                },
                "{tag} decode detail {task}"
            );
            let (cls, token, message) = mc::classify_refusal(&result).unwrap();
            let exp_classify = expected.get("classify").and_then(J::as_arr).unwrap();
            assert_eq!(Some(cls.as_str()), exp_classify[0].as_str());
            assert_eq!(Some(token.as_str()), exp_classify[1].as_str());
            assert_eq!(Some(message.as_str()), exp_classify[2].as_str());
            let (rel_txt, req) = mc::missing_relation_for(
                case.get("refusal_token").and_then(J::as_str).unwrap(),
                case.get("query_shape_class").and_then(J::as_str).unwrap(),
            );
            let exp_rel = expected
                .get("missing_relation")
                .and_then(J::as_arr)
                .unwrap();
            assert_eq!(
                Some(rel_txt.as_str()),
                exp_rel[0].as_str(),
                "{tag} missing relation {task}"
            );
            assert_eq!(
                Some(req.as_str()),
                exp_rel[1].as_str(),
                "{tag} requirement {task}"
            );
            let plan_opt = if matches!(expected.get("plan").unwrap(), J::Null) {
                None
            } else {
                Some(expected.get("plan").unwrap())
            };
            let shape_key = mc::shape_key_for_plan(
                case.get("arch").and_then(J::as_str).unwrap(),
                plan_opt,
                query_form,
            );
            assert_eq!(
                J::arr(shape_key.into_iter().map(J::str).collect()),
                match expected.get("shape_key").unwrap() {
                    J::Null => J::arr(Vec::new()),
                    other => J::arr(vec![other.clone()]),
                },
                "{tag} shape_key {task}"
            );
            let dsm = mc::dev_shape_match_reason(
                plan_opt,
                case.get("refusal_token").and_then(J::as_str).unwrap(),
            );
            assert_eq!(
                Some(dsm.as_str()),
                expected.get("dev_shape_match_reason").and_then(J::as_str),
                "{tag} dev_shape_match_reason {task}"
            );
        }
        // Verdict validation exact reasons.
        for (key, func) in [
            (
                "checked_validation",
                mc::validate_checked_verdict as fn(&str, &str, &str) -> (bool, String),
            ),
            (
                "dev_validation",
                mc::validate_dev_verdict as fn(&str, &str, &str) -> (bool, String),
            ),
        ] {
            for case in fx.get(key).and_then(J::as_arr).unwrap() {
                let line = case.get("line").and_then(J::as_str).unwrap();
                let theorem = case.get("theorem").and_then(J::as_str).unwrap();
                let sha = case.get("object_sha256").and_then(J::as_str).unwrap();
                let (ok, reason) = func(line, theorem, sha);
                assert_eq!(
                    Some(ok),
                    case.get("ok").and_then(J::as_bool),
                    "{tag} {key} ok"
                );
                assert_eq!(
                    Some(reason.as_str()),
                    case.get("reason").and_then(J::as_str),
                    "{tag} {key} reason"
                );
            }
        }
        for case in fx.get("guard_cases").and_then(J::as_arr).unwrap() {
            let path = case.get("path").and_then(J::as_str).unwrap();
            assert_eq!(
                mc::proof_path_forbidden(path),
                case.get("forbidden").and_then(J::as_bool).unwrap(),
                "{tag} guard {path}"
            );
        }
        // Synthetic object resolution tree (no real s2n-bignum walk; includes a
        // proof-named directory that must be pruned without listing).
        let root = temp_dir(&format!("resolve-{tag}"));
        for rel in [
            ".bench/s2n-bignum/arm/other.o",
            ".bench/s2n-bignum/arm/sub/unique.o",
            ".bench/s2n-bignum/arm/unopt/unique_base.o",
            ".bench/s2n-bignum/arm/routine.o",
            ".bench/s2n-bignum/arm/routine_dir/routine.o",
            ".bench/s2n-bignum/arm/proofs/unique.o",
        ] {
            let path = root.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "synthetic").unwrap();
        }
        for case in fx.get("resolve_cases").and_then(J::as_arr).unwrap() {
            let task = case.get("task").and_then(J::as_str).unwrap();
            let theorem = case.get("theorem").and_then(J::as_str).unwrap();
            let bindings: BTreeMap<String, String> = case
                .get("bindings")
                .and_then(J::as_obj)
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string()))
                .collect();
            let mut paths = Paths::for_variant(&root, variant);
            paths.root = root.clone();
            paths.pub_dir = root.join(".bench/s2n-bignum");
            let actual = mc::resolve_object(&paths, task, "arm", theorem, &bindings);
            match (actual, case.get("error").and_then(J::as_str)) {
                (Ok((path, source)), None) => {
                    let rel_obj = path
                        .strip_prefix(&root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    assert_eq!(
                        Some(rel_obj.as_str()),
                        case.get("object").and_then(J::as_str)
                    );
                    assert_eq!(
                        Some(source.as_str()),
                        case.get("source").and_then(J::as_str)
                    );
                }
                (Err(error), Some(expected)) => {
                    assert_eq!(error, expected, "{tag} resolve error {task}")
                }
                (Ok(_), Some(expected)) => {
                    panic!("{tag} expected resolve error {expected} for {task}")
                }
                (Err(error), None) => panic!("{tag} unexpected resolve error {error} for {task}"),
            }
        }
        let _ = fs::remove_dir_all(&root);

        // Every refused row: guarded object, matching query digest, refused fields.
        for row in rows {
            let task = row.get("task").and_then(J::as_str).unwrap();
            let emitted = row.get("emitted").and_then(J::as_bool).unwrap();
            let refused_checks = |row: &J| {
                assert!(
                    !row.get("refusal_message")
                        .and_then(J::as_str)
                        .unwrap_or("")
                        .is_empty(),
                    "{tag} {task}"
                );
                assert!(
                    !row.get("missing_relation")
                        .and_then(J::as_str)
                        .unwrap_or("")
                        .is_empty(),
                    "{tag} {task}"
                );
                assert!(
                    !row.get("next_constructor_requirement")
                        .and_then(J::as_str)
                        .unwrap_or("")
                        .is_empty(),
                    "{tag} {task}"
                );
                let object = row.get("object").and_then(J::as_str).unwrap();
                assert!(object.starts_with(".bench/s2n-bignum/"), "{tag} {task}");
                assert!(!object.contains("/proofs/"), "{tag} {task}");
                assert!(repo.join(object).is_file(), "{tag} {task} object missing");
                let query = query_by_task.get(task).unwrap();
                assert_eq!(
                    row.get("query_sha256").and_then(J::as_str),
                    Some(sha256::hex(query.as_bytes()).as_str()),
                    "{tag} {task} query sha"
                );
                assert_eq!(
                    row.get("exit_code").and_then(J::as_i64),
                    Some(1),
                    "{tag} {task}"
                );
                assert_eq!(
                    row.get("emitted").and_then(J::as_bool),
                    Some(false),
                    "{tag} {task}"
                );
                assert_eq!(
                    row.get("dev_shape_match").and_then(J::as_bool),
                    Some(false),
                    "{tag} {task}"
                );
                assert_eq!(
                    row.get("same_shape_kernel_constructor")
                        .and_then(|v| v.get("present"))
                        .and_then(J::as_bool),
                    Some(false),
                    "{tag} {task}"
                );
            };
            if !emitted {
                refused_checks(row);
            } else {
                assert_eq!(
                    row.get("exit_code").and_then(J::as_i64),
                    Some(0),
                    "{tag} {task}"
                );
                assert_eq!(
                    row.get("refusal_class").and_then(J::as_str),
                    Some("emitted")
                );
                assert_eq!(
                    row.get("refusal_token").and_then(J::as_str),
                    Some("emitted")
                );
                assert!(row.get("answer_bytes").and_then(J::as_i64).unwrap_or(0) > 0);
                assert_eq!(
                    row.get("answer_sha256").and_then(J::as_str).unwrap().len(),
                    64
                );
                let plan = row.get("decoded_plan").unwrap();
                assert_eq!(
                    plan.get("idiom").and_then(J::as_str),
                    Some("montgomery-word-carry")
                );
                assert_eq!(plan.get("op").and_then(J::as_str), Some("sqr"));
                assert_eq!(plan.get("almost").and_then(J::as_bool), Some(true));
                assert!(row
                    .get("refusal_message")
                    .and_then(J::as_str)
                    .unwrap()
                    .contains("wrote "));
                assert!(row
                    .get("missing_relation")
                    .and_then(J::as_str)
                    .unwrap()
                    .contains("typed almost-Montgomery square"));
            }
        }
        // Representative verbatim outputs.
        if variant == Variant::Xcii694 {
            assert_eq!(
                row_by_task(rows, "arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT").unwrap().get("refusal_message").and_then(J::as_str).unwrap(),
                "REFUSED by structure: \"arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT\" (montmul) matches the non-`_alt` Karatsuba Montgomery route, whose only close cites a `<OP>_CORE_CORRECT` theorem that the benchmark `setup.ml` proves with CHEAT_TAC; an OK from it is not a proof, so no close is emitted (reason=montgomery-core-theorem-cheated)"
            );
            assert_eq!(
                row_by_task(rows, "arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT").unwrap().get("refusal_message").and_then(J::as_str).unwrap(),
                "refused: held-out marker \"sm2\" in task \"arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT\""
            );
            let x86row = row_by_task(rows, "x86.bignum_montmul.BIGNUM_MONTMUL_CORRECT").unwrap();
            assert_eq!(
                x86row.get("refusal_token").and_then(J::as_str),
                Some("x86-return-offset-mismatch")
            );
            assert!(x86row
                .get("refusal_message")
                .and_then(J::as_str)
                .unwrap()
                .contains("returns at offset 0x177"));
            assert_eq!(
                row_by_task(rows, "arm.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT")
                    .unwrap()
                    .get("refusal_token")
                    .and_then(J::as_str),
                Some("op-token-not-registered")
            );
            assert_eq!(
                row_by_task(
                    rows,
                    "arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT"
                )
                .unwrap()
                .get("refusal_token")
                .and_then(J::as_str),
                Some("unrecognised-postcondition-equality-shape")
            );
        } else {
            assert_eq!(
                row_by_task(rows, "arm.bignum_montsqr_p256.BIGNUM_AMONTSQR_P256_CORRECT").unwrap().get("refusal_message").and_then(J::as_str).unwrap(),
                "REFUSED by structure: \"arm.bignum_montsqr_p256.BIGNUM_AMONTSQR_P256_CORRECT\" (montsqr) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-karatsuba-almost-unregistered)"
            );
            assert_eq!(
                row_by_task(rows, "x86.bignum_montsqr_p256.BIGNUM_AMONTSQR_P256_CORRECT").unwrap().get("refusal_message").and_then(J::as_str).unwrap(),
                "REFUSED by structure: \"x86.bignum_montsqr_p256.BIGNUM_AMONTSQR_P256_CORRECT\" (montsqr) is not a recognised x86 Montgomery shape (montgomery-x86-almost-unregistered); no close is registered"
            );
            assert_eq!(
                row_by_task(rows, "arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT").unwrap().get("refusal_message").and_then(J::as_str).unwrap(),
                "refused: held-out marker \"sm2\" in task \"arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT\""
            );
            let emitted = row_by_task(
                rows,
                "arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT",
            )
            .unwrap();
            assert!(emitted
                .get("refusal_message")
                .and_then(J::as_str)
                .unwrap()
                .contains("wrote "));
            assert!(emitted
                .get("refusal_message")
                .and_then(J::as_str)
                .unwrap()
                .contains("bytes=3896"));
            assert!(emitted
                .get("route_reasons")
                .and_then(J::as_arr)
                .unwrap()
                .iter()
                .any(|line| {
                    line.as_str()
                        .map(|s| {
                            s.contains(
                                "reason=montgomery idiom=montgomery-word-carry op=sqr almost=true",
                            )
                        })
                        .unwrap_or(false)
                }));
            // 14 typed almost-square rows changed vs XCII.694; 66 unchanged.
            let old_doc = parse_json(
                &fs::read_to_string(repo.join("research/experiments/xcii694/classification.json"))
                    .unwrap(),
            );
            let old_rows = old_doc.get("rows").and_then(J::as_arr).unwrap();
            let mut changed = Vec::new();
            for task in &tasks {
                let old = row_by_task(old_rows, task).unwrap();
                let new = row_by_task(rows, task).unwrap();
                let old_pair = (
                    old.get("refusal_token").and_then(J::as_str),
                    old.get("emitted").and_then(J::as_bool),
                );
                let new_pair = (
                    new.get("refusal_token").and_then(J::as_str),
                    new.get("emitted").and_then(J::as_bool),
                );
                if old_pair != new_pair {
                    changed.push(task.clone());
                    assert_eq!(
                        old_pair.0,
                        Some("unrecognised-postcondition-equality-shape"),
                        "{task}"
                    );
                } else {
                    assert_eq!(old_pair, new_pair, "{task}");
                }
            }
            assert_eq!(changed.len(), 14);
            let emitted_changed: Vec<String> = changed
                .iter()
                .filter(|t| {
                    row_by_task(rows, t)
                        .unwrap()
                        .get("emitted")
                        .and_then(J::as_bool)
                        == Some(true)
                })
                .cloned()
                .collect();
            assert_eq!(
                emitted_changed,
                vec![
                    "arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT".to_string(),
                    "arm.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT".to_string(),
                    "x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT".to_string(),
                    "x86.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT".to_string(),
                ]
            );
            let mut by_new_token: BTreeMap<String, i64> = BTreeMap::new();
            for task in &changed {
                let token = row_by_task(rows, task)
                    .unwrap()
                    .get("refusal_token")
                    .and_then(J::as_str)
                    .unwrap()
                    .to_string();
                *by_new_token.entry(token).or_insert(0) += 1;
            }
            assert_eq!(
                by_new_token,
                [
                    ("emitted".to_string(), 4),
                    ("montgomery-karatsuba-almost-unregistered".to_string(), 8),
                    ("montgomery-x86-almost-unregistered".to_string(), 2),
                ]
                .into_iter()
                .collect()
            );
            // accepted production answers byte-identical to XCII.694 scratch answers when present.
            let old_dir = repo.join(".bench/xcii694/answers");
            if old_dir.is_dir() {
                let accepted = doc
                    .get("accepted_production_rows")
                    .and_then(J::as_arr)
                    .unwrap();
                assert_eq!(accepted.len(), 22);
                for row in accepted {
                    let task = row.get("task").and_then(J::as_str).unwrap();
                    let path = old_dir.join(format!("accepted__{}.ans", task.replace('/', "_")));
                    assert!(path.is_file(), "{task}");
                    let digest = sha256::hex_file(&path).unwrap();
                    assert_eq!(
                        row.get("answer_sha256").and_then(J::as_str),
                        Some(digest.as_str()),
                        "{task}"
                    );
                }
            }
        }
        // Dev witnesses: exact checked verdicts bound to object/receipt digests.
        let dev = doc.get("dev_constructor").unwrap();
        assert_eq!(
            dev.get("all_widths_kernel_checked").and_then(J::as_bool),
            Some(true)
        );
        let witnesses = dev.get("witnesses").and_then(J::as_arr).unwrap();
        let ns: Vec<i64> = witnesses
            .iter()
            .map(|w| w.get("n").and_then(J::as_i64).unwrap())
            .collect();
        assert_eq!(ns, vec![4, 5, 6, 7, 8, 9]);
        for witness in witnesses {
            let n = witness.get("n").and_then(J::as_i64).unwrap();
            let theorem = format!("BIGNUM_MONTMUL_DEV_N{n}_CORRECT");
            let object_path = repo.join(witness.get("object").and_then(J::as_str).unwrap());
            let object_sha = sha256::hex_file(&object_path).unwrap();
            assert_eq!(
                witness.get("object_sha256").and_then(J::as_str),
                Some(object_sha.as_str())
            );
            let receipt = repo.join(witness.get("verdict_receipt").and_then(J::as_str).unwrap());
            assert!(receipt.is_file());
            assert_eq!(
                witness.get("verdict_receipt_sha256").and_then(J::as_str),
                Some(sha256::hex_file(&receipt).unwrap().as_str())
            );
            let receipt_text = fs::read_to_string(&receipt).unwrap();
            let verdict_line = witness.get("verdict_line").and_then(J::as_str).unwrap();
            assert!(receipt_text.lines().any(|l| l == verdict_line));
            assert!(verdict_line
                .starts_with(&format!("===VERDICT=== status=checked theorem={theorem} ")));
            assert!(verdict_line.contains(&format!("object_sha256={object_sha}")));
            assert!(verdict_line.contains("hyp=0"));
            assert!(verdict_line.contains("frees=0"));
            assert!(verdict_line.contains("axiom_mask=1,2,3"));
        }
        // CSV header and row count.
        let csv_text = fs::read_to_string(exp_dir.join("classification.csv")).unwrap();
        let header = csv_text.lines().next().unwrap();
        assert_eq!(header, CSV_COLUMNS.join(","));
        let csv_rows = csv::parse_dicts(&csv_text).unwrap();
        assert_eq!(csv_rows.len(), 80);
    }
}

#[test]
fn xcii678_classify_reserve_tests_match_python() {
    use tekmerion::tools::classify_reserve::{build_classification, classify_query};
    use tekmerion::tools::sealed_common::json_indent2_sorted;
    let repo = repo_root();
    let fx = fixture_json("xcii678_test.json");
    let committed_text =
        fs::read_to_string(repo.join("research/experiments/xcii678/reserve-classification.json"))
            .unwrap();
    let committed = parse_json(&committed_text);
    assert_eq!(
        committed
            .get("counts")
            .and_then(|c| c.get("total"))
            .and_then(J::as_i64),
        Some(36)
    );
    assert_eq!(committed.get("rows").and_then(J::as_arr).unwrap().len(), 36);
    assert_eq!(
        committed
            .get("counts")
            .and_then(|c| c.get("in_scope"))
            .and_then(J::as_i64),
        Some(3)
    );
    assert_eq!(
        committed
            .get("counts")
            .and_then(|c| c.get("out_of_scope"))
            .and_then(J::as_i64),
        Some(33)
    );
    let expected_ids = vec![
        "x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT",
        "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT",
        "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT",
    ];
    let ids_to_vec = |v: &J| -> Vec<String> {
        v.as_arr()
            .unwrap()
            .iter()
            .filter_map(J::as_str)
            .map(str::to_string)
            .collect()
    };
    assert_eq!(
        ids_to_vec(committed.get("in_scope_ids_sorted").unwrap()),
        expected_ids
    );
    assert_eq!(
        ids_to_vec(committed.get("selected_ids").unwrap()),
        expected_ids
    );
    let counts = committed.get("counts").unwrap();
    let by_class = expect_str_map(counts.get("by_class").unwrap());
    assert_eq!(by_class.values().sum::<i64>(), 36);
    let classes: std::collections::BTreeSet<String> = ids_to_vec(committed.get("classes").unwrap())
        .into_iter()
        .collect();
    assert!(by_class.keys().all(|k| classes.contains(k)));
    for case in fx.get("classify_query_cases").and_then(J::as_arr).unwrap() {
        let (cls, reason) = classify_query(
            case.get("arch").and_then(J::as_str).unwrap(),
            case.get("query").and_then(J::as_str).unwrap(),
        )
        .unwrap();
        assert_eq!(Some(cls.as_str()), case.get("class").and_then(J::as_str));
        assert_eq!(
            Some(reason.as_str()),
            case.get("reason").and_then(J::as_str)
        );
    }
    // Fresh regeneration from the archived v2 reserve matches the Python-recorded
    // fresh digest (committed output predates the current coverage.csv digest).
    let fresh = build_classification(
        &repo,
        &repo.join("research/axis-a/sealed-reserve-v2.json"),
        Some("research/axis-a/sealed-reserve.json"),
    )
    .unwrap();
    let fresh_text = json_indent2_sorted(&fresh);
    assert_eq!(
        sha256::hex(fresh_text.as_bytes()),
        fx.get("fresh_sha256").and_then(J::as_str).unwrap()
    );
    let fresh_j = parse_json(&fresh_text);
    assert_json_eq(
        fresh_j.get("counts").unwrap(),
        fx.get("fresh_counts").unwrap(),
        "xcii678 fresh counts",
    );
    // Proof-path guard fails closed before reading.
    let err = build_classification(
        &repo,
        &repo.join(".bench/s2n-bignum/x86/proofs/bignum_deamont_p384.ml"),
        Some("research/axis-a/sealed-reserve.json"),
    )
    .unwrap_err();
    assert!(err.contains("forbidden path open"), "{err}");
    // No forbidden command strings in the native classifier source either.
    let source = include_str!("../src/tools/classify_reserve.rs");
    for forbidden in [
        "sealed_refusal_census",
        "subprocess",
        "os.system",
        "target/release",
        "--sealed-eval",
    ] {
        assert!(!source.contains(forbidden), "forbidden token {forbidden}");
    }
}

#[test]
fn widened_generator_assembled_variant_layout_and_prior_digest_match_python() {
    use tekmerion::tools::generate_variants::assemble;
    let repo = repo_root();
    let original_src = repo.join(".bench/s2n-bignum/x86/generic/bignum_cmadd.S");
    let original_obj = repo.join(".bench/s2n-bignum/x86/generic/bignum_cmadd.o");
    let include = repo.join(".bench/s2n-bignum/include");
    let original_text = fs::read_to_string(&original_src).unwrap();
    let pool = ws::decode_register_pool(&original_text, &original_obj).unwrap();
    let root = temp_dir("assemble-variants");
    for case in gen_cases() {
        let item = ws::fresh_register_assignments(&pool)
            .into_iter()
            .find(|a| a.save_slot == "r12")
            .unwrap();
        let rewritten =
            ws::rewrite_cmadd_register_source(&original_text, &item.role_map, Some("r12")).unwrap();
        let src = root.join(format!("{}_variant.S", case.tag));
        let obj = root.join(format!("{}_variant.o", case.tag));
        fs::write(&src, &rewritten.source).unwrap();
        let (ok, err) = assemble(&src, &obj, &include);
        assert!(ok, "{} assemble: {err}", case.tag);
        let layout = ws::decode_layout_exact(&obj, case.config.statement_adaptation).unwrap();
        assert_eq!(layout.epilogue_pop_count, 1, "{} pops", case.tag);
        assert_eq!(layout.ret_stripped, 0x81, "{} ret_stripped", case.tag);
        assert_eq!(layout.span, 0x82, "{} span", case.tag);
        assert_eq!(layout.exit_label, 0x7f, "{} exit", case.tag);
        if case.config.statement_adaptation {
            assert_eq!(layout.entry_label, 2, "{} entry", case.tag);
        }
    }
    // Prior manifest rewrite reproduces the recorded prior object digest.
    let prior = ws::rewrite_cmadd_register_source(
        &original_text,
        &RoleMap {
            i: "r11".into(),
            h: "r10".into(),
            r: "rbx".into(),
        },
        Some("rbx"),
    )
    .unwrap();
    let src = root.join("prior_variant.S");
    let obj = root.join("prior_variant.o");
    fs::write(&src, &prior.source).unwrap();
    let (ok, err) = assemble(&src, &obj, &include);
    assert!(ok, "prior assemble: {err}");
    let digest = sha256::hex_file(&obj).unwrap();
    assert_eq!(
        digest,
        "9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d"
    );
    let prior_digests =
        ws::load_prior_digest_sources(&repo, &repo.join("research/experiments/xcii691"), None)
            .unwrap();
    assert!(prior_digests.sources.contains_key(&digest));
    // XCII.704 seed 6923 selects 8 distinct prior-disjoint objects.
    let pool704 = ws::decode_register_pool(&original_text, &original_obj).unwrap();
    let specs = ws::register_permutation_specs(
        &original_text,
        xcii704_generate::CONFIG.seed_register,
        &pool704,
    )
    .unwrap();
    let prior704 =
        ws::load_prior_digest_sources(&repo, &repo.join("research/experiments/xcii704"), None)
            .unwrap();
    let original_sha = sha256::hex_file(&original_obj).unwrap();
    let mut selected = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (idx, spec) in specs.iter().enumerate() {
        if selected.len() >= 8 {
            break;
        }
        let src = root.join(format!("704_{idx:03}.S"));
        let obj = root.join(format!("704_{idx:03}.o"));
        fs::write(&src, &spec.source).unwrap();
        let (ok, err) = assemble(&src, &obj, &include);
        assert!(ok, "704 variant {idx} assemble: {err}");
        let digest = sha256::hex_file(&obj).unwrap();
        if digest == original_sha
            || prior704.sources.contains_key(&digest)
            || seen.contains(&digest)
        {
            continue;
        }
        seen.insert(digest.clone());
        selected.push(digest);
    }
    assert_eq!(selected.len(), 8);
    assert_eq!(
        selected
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        8
    );
    assert!(selected.iter().all(|d| !prior704.sources.contains_key(d)));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn xcii703_reemit_and_sweep_helpers_match_python_fixtures() {
    use tekmerion::tools::xcii6_sweep::parse_output_cmadd;
    use tekmerion::tools::xcii703::{classify_refusal, freeze_state};
    let repo = repo_root();
    let fx = fixture_json("xcii703.json");
    let actual_freeze = freeze_state(&repo).unwrap();
    let mut actual_norm = actual_freeze.clone();
    if let Some(members) = actual_norm.as_obj_mut() {
        for (k, v) in members.iter_mut() {
            if k == "git_revision" {
                *v = J::str("<REV>");
            }
        }
    }
    let mut expected_norm = fx.get("freeze_state").unwrap().clone();
    if let Some(members) = expected_norm.as_obj_mut() {
        for (k, v) in members.iter_mut() {
            if k == "git_revision" {
                *v = J::str("<REV>");
            }
        }
    }
    assert_json_eq(&actual_norm, &expected_norm, "xcii703 freeze_state");
    for case in fx.get("classify_refusal").and_then(J::as_arr).unwrap() {
        let text = case.get("text").and_then(J::as_str).unwrap();
        let (class, stripped) = classify_refusal(text);
        assert_eq!(Some(class), case.get("class").and_then(J::as_str));
        match (stripped, case.get("text_out")) {
            (Some(s), Some(J::Str(e))) => assert_eq!(&s, e),
            (None, Some(J::Null)) | (None, None) => {}
            other => panic!("classify_refusal output mismatch: {other:?}"),
        }
    }
    for case in fx.get("parse_output_cases").and_then(J::as_arr).unwrap() {
        let text = case.get("text").and_then(J::as_str).unwrap();
        assert_json_eq(
            &parse_output_cmadd(text),
            case.get("expected").unwrap(),
            "xcii703 parse_output",
        );
    }
    // Re-emission refuses on a frozen-engine mismatch before writing any
    // artifact (read-only check). Use an isolated temp root whose frozen.json
    // records stale engine/lock digests so the check stays independent of the
    // live repo's freeze state and of whether .bench variant objects exist; the
    // fixture's reemit_refusal pins the same rc=2 and stderr head.
    let root = temp_dir("reemit-freeze-mismatch");
    fs::create_dir_all(root.join("research/sealed")).unwrap();
    fs::create_dir_all(root.join("research/experiments/xcii691")).unwrap();
    fs::create_dir_all(root.join("target/release")).unwrap();
    fs::write(
        root.join("research/experiments/xcii691/generator-manifest.json"),
        "{}\n",
    )
    .unwrap();
    fs::write(root.join("target/release/emit"), b"stale emit\n").unwrap();
    fs::write(root.join("target/release/emit_x86"), b"stale emit_x86\n").unwrap();
    fs::write(root.join("Cargo.lock"), b"stale lock\n").unwrap();
    let stale_frozen = r#"{
  "cargo_lock": {"bytes": 0, "path": "Cargo.lock", "present": true, "sha256": "0000000000000000000000000000000000000000000000000000000000000000"},
  "engine_binaries": [
    {"bytes": 0, "name": "emit", "path": "target/release/emit", "present": true, "sha256": "0000000000000000000000000000000000000000000000000000000000000000"},
    {"bytes": 0, "name": "emit_x86", "path": "target/release/emit_x86", "present": true, "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}
  ]
}
"#;
    fs::write(root.join("research/sealed/frozen.json"), stale_frozen).unwrap();
    let git_dir = repo.join(".git");
    let git_dir_str = git_dir.to_string_lossy().into_owned();
    let out = run_bin(
        "experiment_xcii703_reemit_variants",
        &[],
        &root,
        &[("GIT_DIR", &git_dir_str)],
    );
    assert_eq!(rc(&out), 2);
    assert!(stderr(&out)
        .starts_with("reemit: frozen engine does not match research/sealed/frozen.json\n"));
    assert!(stdout(&out).is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn widened_cli_refusals_match_python() {
    let repo = repo_root();
    let fx = fixture_json("cli_refusals.json");
    for (tag, bin_name) in [
        ("xcii691", "experiment_xcii691_generate_cmadd_variants"),
        ("xcii692", "experiment_xcii692_generate_cmadd_variants"),
        ("xcii704", "experiment_xcii704_generate_cmadd_variants"),
    ] {
        let expected = fx.get("generators").unwrap().get(tag).unwrap();
        let freeze_stderr = expected
            .get("freeze")
            .unwrap()
            .get("stderr")
            .and_then(J::as_str)
            .unwrap();
        let inner = freeze_stderr
            .strip_prefix("generate_cmadd_variants: ")
            .and_then(|s| s.strip_suffix(" (refusing; nothing is fetched)\n"))
            .unwrap();
        let config = gen_cases()
            .into_iter()
            .find(|c| c.tag == tag)
            .unwrap()
            .config;
        let err = match ws::verify_frozen(config, &repo) {
            Err(e) => e,
            Ok(_) => panic!("{tag} expected frozen mismatch"),
        };
        assert_eq!(
            werr(err),
            inner,
            "{tag} freeze refusal message (library; CLI adds prefix)"
        );
        let out = run_bin(bin_name, &["--seed-register", "999"], &repo, &[]);
        assert_eq!(
            rc(&out),
            expected
                .get("bad_seed")
                .unwrap()
                .get("rc")
                .and_then(J::as_i64)
                .unwrap() as i32
        );
        assert_eq!(
            stderr(&out),
            expected
                .get("bad_seed")
                .unwrap()
                .get("stderr")
                .and_then(J::as_str)
                .unwrap(),
            "{tag} bad seed refusal"
        );
        let root = temp_dir(&format!("missing-input-{tag}"));
        let out = run_bin(bin_name, &[], &root, &[]);
        assert_eq!(rc(&out), 2);
        let expected_stderr = expected
            .get("missing_input_stderr")
            .and_then(J::as_str)
            .unwrap()
            .replace("<ROOT>/", &format!("{}/", root.display()));
        assert_eq!(stderr(&out), expected_stderr, "{tag} missing input");
        let _ = fs::remove_dir_all(&root);
    }
    // XCII.704 new-style sweep missing-manifest refusal in an empty temp root.
    let root = temp_dir("sweep-missing-manifest-704");
    let out = run_bin("experiment_xcii704_run_sweep", &[], &root, &[]);
    let expected = fx.get("sweep_missing_manifest_704").unwrap();
    assert_eq!(
        rc(&out),
        expected.get("rc").and_then(J::as_i64).unwrap() as i32
    );
    assert_eq!(
        stderr(&out),
        expected.get("stderr").and_then(J::as_str).unwrap()
    );
    let _ = fs::remove_dir_all(&root);
    // Old-style sweeps in an empty root fail reading the generator manifest rc=1.
    for bin_name in [
        "experiment_xcii691_run_sweep",
        "experiment_xcii692_run_sweep",
    ] {
        let root = temp_dir("sweep-missing-old");
        let out = run_bin(bin_name, &[], &root, &[]);
        assert_eq!(rc(&out), 1, "{bin_name}");
        assert!(
            stderr(&out).contains("cannot read"),
            "{bin_name}: {}",
            stderr(&out)
        );
        let _ = fs::remove_dir_all(&root);
    }
}
