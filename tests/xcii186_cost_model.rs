//! XCII.186 / T11.40.11 — the cost model is a typed, reproducible definition.
//!
//! These tests pin the integer weighted sum, the deterministic tie-break, the
//! rendered component names, and one certificate-size versus inference-count
//! trade-off. The last test makes the weights visible: it shows that the same
//! two candidates swap order under a different weighting, so no reader can
//! mistake the shipped weights for a universal law.

use tekmerion::tools::cost::{
    cheapest, CostModel, WEIGHT_CERTIFICATE_BYTE, WEIGHT_KERNEL_INFERENCE, WEIGHT_PEAK_MEMORY_KB,
    WEIGHT_REUSABLE_DEPENDENCY, WEIGHT_SYNTHESIS_MS,
};

/// Weighted sum with caller-supplied weights, used only to show that a
/// different weighting orders the same candidates differently.
fn weighted(
    m: &CostModel,
    synthesis: u128,
    inference: u128,
    certificate: u128,
    dependency: u128,
    memory: u128,
) -> u128 {
    u128::from(m.synthesis_time_ms) * synthesis
        + u128::from(m.kernel_inferences) * inference
        + u128::from(m.certificate_bytes) * certificate
        + u128::from(m.reusable_dependencies) * dependency
        + u128::from(m.peak_memory_kb) * memory
}

#[test]
fn total_is_the_documented_integer_weighted_sum() {
    let model = CostModel {
        synthesis_time_ms: 100,
        kernel_inferences: 20,
        certificate_bytes: 4_000,
        reusable_dependencies: 3,
        peak_memory_kb: 5_000,
    };

    let by_formula = 100 * WEIGHT_SYNTHESIS_MS
        + 20 * WEIGHT_KERNEL_INFERENCE
        + 4_000 * WEIGHT_CERTIFICATE_BYTE
        + 3 * WEIGHT_REUSABLE_DEPENDENCY
        + 5_000 * WEIGHT_PEAK_MEMORY_KB;
    assert_eq!(model.total(), by_formula);

    // Pinned under the shipped weights:
    // 100*10 + 20*1000 + 4000*1 + 3*10000 + 5000*1 = 60000.
    // If a weight changes, this literal must change: the weights are a
    // definition, not a hidden implementation detail.
    assert_eq!(model.total(), 60_000);
}

#[test]
fn cheapest_picks_lowest_total_and_first_on_a_tie() {
    let low = CostModel {
        synthesis_time_ms: 0,
        kernel_inferences: 1, // 1000
        certificate_bytes: 0,
        reusable_dependencies: 0,
        peak_memory_kb: 0,
    };
    let high = CostModel {
        synthesis_time_ms: 0,
        kernel_inferences: 2, // 2000
        certificate_bytes: 0,
        reusable_dependencies: 0,
        peak_memory_kb: 0,
    };
    let ordered = [high, low];
    assert_eq!(cheapest(&ordered), Some(&ordered[1]));

    let empty: [CostModel; 0] = [];
    assert_eq!(cheapest(&empty), None);

    // Two distinct models with the same total (10_000 each): the first in
    // slice order must win, deterministically.
    let tie_a = CostModel {
        synthesis_time_ms: 1_000, // 10_000
        kernel_inferences: 0,
        certificate_bytes: 0,
        reusable_dependencies: 0,
        peak_memory_kb: 0,
    };
    let tie_b = CostModel {
        synthesis_time_ms: 0,
        kernel_inferences: 10, // 10_000
        certificate_bytes: 0,
        reusable_dependencies: 0,
        peak_memory_kb: 0,
    };
    assert_eq!(tie_a.total(), tie_b.total());
    let tied = [tie_a, tie_b];
    assert_eq!(cheapest(&tied), Some(&tied[0]));
    assert_ne!(cheapest(&tied), Some(&tied[1]));
}

#[test]
fn render_names_every_component() {
    let model = CostModel {
        synthesis_time_ms: 7,
        kernel_inferences: 11,
        certificate_bytes: 13,
        reusable_dependencies: 17,
        peak_memory_kb: 19,
    };
    let rendered = model.render();
    assert_eq!(rendered.lines().count(), 1, "render must be one line");
    for name in [
        "synthesis_time_ms=",
        "kernel_inferences=",
        "certificate_bytes=",
        "reusable_dependencies=",
        "peak_memory_kb=",
    ] {
        assert!(rendered.contains(name), "missing {name} in {rendered}");
    }
    assert!(rendered.contains(&format!("total={}", model.total())));
}

#[test]
fn certificate_size_and_inference_count_trade_off_is_visible() {
    // `wide`: a large certificate but few inferences (inlined expansion).
    let wide = CostModel {
        synthesis_time_ms: 0,
        kernel_inferences: 10,
        certificate_bytes: 1_000_000,
        reusable_dependencies: 0,
        peak_memory_kb: 0,
    };
    // `deep`: a small certificate but many inferences (reuses structure).
    let deep = CostModel {
        synthesis_time_ms: 0,
        kernel_inferences: 500,
        certificate_bytes: 100,
        reusable_dependencies: 0,
        peak_memory_kb: 0,
    };

    // Under the shipped weights: 10*1000 + 1_000_000 = 1_010_000,
    // and 500*1000 + 100 = 500_100. The many-inference model is cheaper.
    assert_eq!(wide.total(), 1_010_000);
    assert_eq!(deep.total(), 500_100);
    let candidates = [wide, deep];
    assert_eq!(cheapest(&candidates), Some(&candidates[1]));

    // Under an inference-heavy weighting (1_000_000 per inference, 1 per
    // byte), the order flips even though `wide`'s certificate is 10_000x
    // larger: 10*1_000_000 + 1_000_000 = 11_000_000 versus
    // 500*1_000_000 + 100 = 500_000_100. The weights are therefore load-bearing
    // and visible, not silently hidden in `total`.
    let alt_wide = weighted(&wide, 0, 1_000_000, 1, 0, 0);
    let alt_deep = weighted(&deep, 0, 1_000_000, 1, 0, 0);
    assert_eq!(alt_wide, 11_000_000);
    assert_eq!(alt_deep, 500_000_100);
    assert!(alt_wide < alt_deep);
}
