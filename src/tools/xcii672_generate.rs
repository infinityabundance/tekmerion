//! Native port of `research/experiments/xcii672/generate_madd_variants.py`.

use std::path::Path;

use crate::tools::xcii6_generator::{self as gen, GenKind, GeneratorConfig, PriorMode};

pub const PRIOR_MADD: &[i64] = &[464, 4641, 4661, 5331, 5332, 5333, 5334, 5335, 5336, 6692];
pub const PRIOR_CMADD: &[i64] = &[6551, 6552, 6553, 6641, 6642, 6643, 6661, 6662, 6663];

pub const CONFIG: GeneratorConfig = GeneratorConfig {
    kind: GenKind::Madd,
    tool_name: "generate_madd_variants",
    experiment: "XCII.672",
    tag: "xcii672",
    seed_register: None,
    seed_reorder: 6721,
    seed_substitution: None,
    reorder_window: 3,
    reorder_target: 20,
    reorder_candidate_target: 200,
    endbr64_bytes: 4,
    task: "x86.bignum_madd.BIGNUM_MADD_CORRECT",
    theorem: "BIGNUM_MADD_CORRECT",
    op_name: "madd",
    default_out_rel: ".bench/xcii672",
    default_manifest_rel: "research/experiments/xcii672/generator-manifest.json",
    default_s2n_rel: ".bench/s2n-bignum/x86/generic",
    original_src_rel: ".bench/s2n-bignum/x86/generic/bignum_madd.S",
    original_obj_rel: ".bench/s2n-bignum/x86/generic/bignum_madd.o",
    include_rel: ".bench/s2n-bignum/include",
    frozen_query_rel: ".bench/xcii339/x86madd/query.txt",
    emit_rel: "target/release/emit_x86",
    frozen_json_rel: "research/sealed/frozen.json",
    cargo_lock_rel: "Cargo.lock",
    cap_tool_rel: "tools/cap.sh",
    ledger_rel: ".bench/xcii672/sessions.jsonl",
    expected_original_src_sha256: "731e447230bccb2bdcb5c914cd89917d7245a99858d7c09cb9950c657c345a4e",
    expected_original_obj_sha256: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80",
    expected_frozen_query_sha256: "2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18",
    expected_emitter_sha256: "03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446",
    expected_emit_sha256: Some("ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3"),
    expected_cargo_lock_sha256: "259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d",
    expected_baseline_answer_sha256: "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927",
    expected_baseline_answer_bytes: 169177,
    expected_ret_full: 0x92,
    expected_ret_stripped: 0x8e,
    prior_mode: PriorMode::MaddMulti,
    prior_manifests: &[
        (
            "prior-xcii464-manifest",
            "research/experiments/xcii464/manifest.json",
        ),
        (
            "prior-xcii533-variant",
            "research/experiments/xcii533/variant-manifest.json",
        ),
        (
            "prior-xcii534-generator",
            "research/experiments/xcii534/generator-manifest.json",
        ),
        (
            "prior-xcii548-generator",
            "research/experiments/xcii548/generator-manifest.json",
        ),
        (
            "prior-xcii669-generator",
            "research/experiments/xcii669/generator-manifest.json",
        ),
        (
            "prior-xcii669-variant",
            "research/experiments/xcii669/variant-manifest.json",
        ),
    ],
    prior_madd_seeds: PRIOR_MADD,
    prior_cmadd_seeds: PRIOR_CMADD,
    manifest_task: "XCII.672 fresh-seed x86.bignum_madd.BIGNUM_MADD_CORRECT schedule-reordering population (emission only)",
    fresh_seed_note: "distinct from prior madd seeds {464, 4641, 4661, 5331, 5332, 5333, 5334, 5335, 5336, 6692} (XCII.533 also 5333; XCII.534/548 use 5334; XCII.548 uses 5335/5336; XCII.669 uses 6692) and cmadd seeds {6551, 6552, 6553, 6641, 6642, 6643, 6661, 6662, 6663}",
    prior_manifests_note: "object-digest dedupe against the original object and every selected object digest in the XCII.464 manifest, XCII.533 variant manifest, XCII.534 generator manifest, XCII.548 generator manifest, XCII.669 generator manifest and XCII.669 variant manifest",
    reorder_description: "asm_mutations.generate_reorders with conservative independence checker, window 3, fresh seed 6721, object-digest dedupe against the original object and the XCII.464/533/534/548/669 manifests",
    register_description: "",
    substitution_description: "",
    emitter_cli_note: "",
    emit_timeout: "300",
    cap: "8G",
    layout_exit_delta: "exit = ret_stripped - 10 (six fixed pops)",
    layout_entry_token: None,
};

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    gen::run_cli(&CONFIG, argv, root)
}
