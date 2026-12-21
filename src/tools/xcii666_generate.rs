//! Native port of `research/experiments/xcii666/generate_cmadd_variants.py`.

use std::path::Path;

use crate::tools::xcii6_generator::{self as gen, GenKind, GeneratorConfig, PriorMode};

pub const CONFIG: GeneratorConfig = GeneratorConfig {
    kind: GenKind::Cmadd,
    tool_name: "generate_cmadd_variants",
    experiment: "XCII.666",
    tag: "xcii666",
    seed_register: Some(6661),
    seed_reorder: 6662,
    seed_substitution: Some(6663),
    reorder_window: 3,
    reorder_target: 20,
    reorder_candidate_target: 200,
    endbr64_bytes: 4,
    task: "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT",
    theorem: "BIGNUM_CMADD_CORRECT",
    op_name: "cmadd",
    default_out_rel: ".bench/xcii666",
    default_manifest_rel: "research/experiments/xcii666/generator-manifest.json",
    default_s2n_rel: ".bench/s2n-bignum/x86/generic",
    original_src_rel: ".bench/s2n-bignum/x86/generic/bignum_cmadd.S",
    original_obj_rel: ".bench/s2n-bignum/x86/generic/bignum_cmadd.o",
    include_rel: ".bench/s2n-bignum/include",
    frozen_query_rel: ".bench/xcii522/cmadd.statement.txt",
    emit_rel: "target/release/emit_x86",
    frozen_json_rel: "research/sealed/frozen.json",
    cargo_lock_rel: "Cargo.lock",
    cap_tool_rel: "tools/cap.sh",
    ledger_rel: ".bench/xcii666/sessions.jsonl",
    expected_original_src_sha256: "01ac6659eab10b656c00859cd14ccd699d525aca3d06e7210913845973904abf",
    expected_original_obj_sha256: "88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1",
    expected_frozen_query_sha256: "662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8",
    expected_emitter_sha256: "02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29",
    expected_emit_sha256: None,
    expected_cargo_lock_sha256: "259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d",
    expected_baseline_answer_sha256: "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4",
    expected_baseline_answer_bytes: 249701,
    expected_ret_full: 0x83,
    expected_ret_stripped: 0x7f,
    prior_mode: PriorMode::CmaddMulti,
    prior_manifests: &[
        (
            "prior-xcii655",
            "research/experiments/xcii655/generator-manifest.json",
        ),
        (
            "prior-xcii664",
            "research/experiments/xcii664/generator-manifest.json",
        ),
    ],
    prior_madd_seeds: &[],
    prior_cmadd_seeds: &[],
    manifest_task: "XCII.666 fresh-seed held-out out-of-sample mutation test for x86.bignum_cmadd.BIGNUM_CMADD_CORRECT under the post-XCII.665 refrozen release engine (emission only)",
    fresh_seed_note: "distinct from madd dev seeds {464, 4641, 4661}, XCII.533/534 seeds {5331, 5332, 5333, 5334}, XCII.655 cmadd seeds {6551, 6552, 6553}, and XCII.664 cmadd seeds {6641, 6642, 6643}",
    prior_manifests_note: "object-digest dedupe against both the XCII.655 and XCII.664 generator manifests and the original object",
    reorder_description: "asm_mutations.generate_reorders with conservative independence checker, window 3, fresh held-out seed, object-digest dedupe against the original object and the XCII.655 and XCII.664 manifests",
    register_description: "all non-identity permutations of free roles i,h,r over {r10,r11,rbx} with matching 32-bit aliases (fixed ABI roles untouched)",
    substitution_description: "asm_mutations.generate_substitutions with forward dead-flag guard (all sound substitutions found)",
    emitter_cli_note: "same --task invocation as the sealed original (research/receipts/xcii635-cmadd-emitter.md and tests/tools_arith_derive.rs); --theorem/--op not needed",
    emit_timeout: "300",
    cap: "12G",
    layout_exit_delta: "exit = ret_stripped - 1",
    layout_entry_token: Some("pc + 0x1"),
};

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    gen::run_cli(&CONFIG, argv, root)
}
