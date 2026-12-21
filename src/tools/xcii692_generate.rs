//! Native port of `research/experiments/xcii692/generate_cmadd_variants.py`.

use std::path::Path;

use crate::tools::xcii_widened_generator::{self as widened, WidenedConfig};

pub const PRIOR_SEEDS: [i64; 23] = [
    464, 4641, 4661, 5331, 5332, 5333, 5334, 5335, 5336, 6551, 6552, 6553, 6641, 6642, 6643, 6661,
    6662, 6663, 6691, 6692, 6721, 6911, 6912,
];

pub const CONFIG: WidenedConfig = WidenedConfig {
    experiment: "XCII.692",
    tag: "xcii692",
    tool_name: "generate_cmadd_variants",
    seed_register: 6921,
    seed_substitution: 6922,
    seed_substitution_active: false,
    prior_seeds: &PRIOR_SEEDS,
    register_target: 8,
    substitution_target: 8,
    expected_frozen_json_sha256: "420c538d321763b9046a969223902787b0227e26d3cdb1128d7cfef18f755c08",
    expected_emitter_sha256: "74c8c699cbb15f24f59e1f4fd2edab1b3fca53bcfc86cdca456fc66b826a023e",
    expected_cargo_lock_sha256: "1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1",
    default_out_rel: ".bench/xcii692",
    default_manifest_rel: "research/experiments/xcii692/generator-manifest.json",
    operators: &["register_permutation"],
    statement_adaptation: true,
    manifest_task: "XCII.692 fresh-seed register-role/frame independent cmadd population for x86.bignum_cmadd.BIGNUM_CMADD_CORRECT under the refrozen current-HEAD release engine (emission only)",
    fresh_seed_note: "seed 6921 distinct from all prior madd/cmadd seeds in the experiment manifests and the brief: {464, 4641, 4661, 5331-5336, 6551-6553, 6641-6643, 6661-6663, 6691, 6692, 6721, 6911, 6912}",
    prior_manifests_note: "object-digest dedupe against every JSON manifest with object digests under research/experiments/xcii*/ (excluding xcii692, including xcii691) and the original object",
    register_description: "fresh ABI-safe register permutations over the decoded pool {r10,r11} + one callee-saved save slot chosen from {rbx,r12,r13,r14,r15}, rebinding the entry push/pop and 32-bit aliases; assignments outside the original, the prior exhaustive five over {r10,r11,rbx}, and the XCII.691 selected objects; variant statements adapt the post-push entry offset and widen MAYCHANGE conservatively",
    substitution_description: "",
};

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    widened::run_cli(&CONFIG, argv, root)
}
