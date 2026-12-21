//! Native port of `research/experiments/xcii691/generate_cmadd_variants.py`.

use std::path::Path;

use crate::tools::xcii_widened_generator::{self as widened, WidenedConfig};

pub const PRIOR_SEEDS: [i64; 21] = [
    464, 4641, 4661, 5331, 5332, 5333, 5334, 5335, 5336, 6551, 6552, 6553, 6641, 6642, 6643, 6661,
    6662, 6663, 6691, 6692, 6721,
];

pub const CONFIG: WidenedConfig = WidenedConfig {
    experiment: "XCII.691",
    tag: "xcii691",
    tool_name: "generate_cmadd_variants",
    seed_register: 6911,
    seed_substitution: 6912,
    seed_substitution_active: true,
    prior_seeds: &PRIOR_SEEDS,
    register_target: 8,
    substitution_target: 8,
    expected_frozen_json_sha256: "2d85ce5e4afdabfe08062eaab84b2115b2891da899d29b8481d86866aaec9472",
    expected_emitter_sha256: "ce956482a7c5d2f76b12eb4bce0908f69e718d3dcc2621bd1ed84a4b299b6f2b",
    expected_cargo_lock_sha256: "1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1",
    default_out_rel: ".bench/xcii691",
    default_manifest_rel: "research/experiments/xcii691/generator-manifest.json",
    operators: &["register_permutation", "instruction_substitution"],
    statement_adaptation: false,
    manifest_task: "XCII.691 widened fresh-seed held-out mutation populations (register_permutation and instruction_substitution) for x86.bignum_cmadd.BIGNUM_CMADD_CORRECT under the refrozen current-HEAD release engine (emission only)",
    fresh_seed_note: "distinct from all prior madd/cmadd seeds in the experiment manifests and the brief: {464, 4641, 4661, 5331-5336, 6551-6553, 6641-6643, 6661-6663, 6691, 6692, 6721}",
    prior_manifests_note: "object-digest dedupe against every JSON manifest with object digests under research/experiments/xcii*/ (excluding xcii691) and the original object",
    register_description: "fresh ABI-safe permutations over the decoded pool {r10,r11} + one callee-saved save slot chosen from {rbx,r12,r13,r14,r15}, rebinding the entry push/pop and 32-bit aliases; assignments outside the original and the prior exhaustive five over {r10,r11,rbx}",
    substitution_description: "widened substitution catalogue (zeroing idioms, lea/add, sub/neg+add, test/and-or) with conservative CFG register/flag liveness; object-digest dedupe against the original object and every prior research/experiments/xcii* manifest",
};

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    widened::run_cli(&CONFIG, argv, root)
}
