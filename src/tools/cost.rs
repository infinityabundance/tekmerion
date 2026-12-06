//! The proof-synthesis cost model: a typed definition of `Cost(Π)`.
//!
//! The research position is `Π* = argmin_{Π ∈ P} Cost(Π)` over *admissible*
//! proofs of the exact specification. `Cost` is deliberately not a single
//! observable (wall time, line count, or bytes): it is a weighted sum of five
//! components,
//!
//! * [`CostModel::synthesis_time_ms`] — how long the proof took to find;
//! * [`CostModel::kernel_inferences`] — how much the trusted kernel must check;
//! * [`CostModel::certificate_bytes`] — the size of the proof object;
//! * [`CostModel::reusable_dependencies`] — shared lemmas in the proof closure;
//! * [`CostModel::peak_memory_kb`] — the largest resident set during synthesis.
//!
//! # The weights are a definition, not a law
//!
//! The `WEIGHT_*` constants are a **choice for comparison**, fixed so that two
//! proofs can be ordered reproducibly. They are not a universal truth: another
//! project may weight the same components differently and reach a different
//! `Π*`. What the definition buys is that the weights are *visible* here, as
//! integer constants, and cannot change silently. All arithmetic is integer
//! (never floating point), so results are exact and reproducible.
//!
//! Expansion is a trade-off, not a monotone improvement. A longer proof is
//! **not** cheaper by length alone: inlining a reusable lemma can cut synthesis
//! time and dependency overhead while growing the certificate and the kernel
//! inference count, and which of the two proofs is cheaper depends on the
//! weights. `tests/xcii186_cost_model.rs` pins one concrete such case so the
//! trade-off is observable rather than assumed.
//!
//! Nothing here is on the native verdict path: this module *orders* candidates;
//! it never decides whether a candidate is admissible.

/// Cost points charged per millisecond of synthesis time.
pub const WEIGHT_SYNTHESIS_MS: u128 = 10;
/// Cost points charged per kernel inference.
pub const WEIGHT_KERNEL_INFERENCE: u128 = 1_000;
/// Cost points charged per certificate byte.
pub const WEIGHT_CERTIFICATE_BYTE: u128 = 1;
/// Cost points charged per reusable dependency pulled into the proof closure.
pub const WEIGHT_REUSABLE_DEPENDENCY: u128 = 10_000;
/// Cost points charged per KiB of peak resident memory during synthesis.
pub const WEIGHT_PEAK_MEMORY_KB: u128 = 1;

/// One candidate proof's measured cost components.
///
/// Each field is a raw measurement; [`CostModel::total`] applies the weights.
/// Keeping the components separate is the point: a total alone would hide which
/// dimension a candidate traded away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CostModel {
    /// Wall-clock synthesis time, in milliseconds.
    pub synthesis_time_ms: u64,
    /// Number of kernel inferences the trusted checker must replay.
    pub kernel_inferences: u64,
    /// Size of the serialised certificate, in bytes.
    pub certificate_bytes: u64,
    /// Number of reusable (shared) dependencies in the proof closure.
    pub reusable_dependencies: u32,
    /// Peak resident memory during synthesis, in KiB.
    pub peak_memory_kb: u64,
}

impl CostModel {
    /// Total cost in integer cost points, the documented weighted sum:
    ///
    /// ```text
    /// synthesis_time_ms   * 10
    /// + kernel_inferences * 1000
    /// + certificate_bytes * 1
    /// + reusable_dependencies * 10000
    /// + peak_memory_kb    * 1
    /// ```
    ///
    /// Each term uses its `WEIGHT_*` constant. The arithmetic is `u128`: for any
    /// `u64`/`u32` input the result is far below `u128::MAX`, so it is exact and
    /// cannot overflow.
    pub fn total(&self) -> u128 {
        u128::from(self.synthesis_time_ms) * WEIGHT_SYNTHESIS_MS
            + u128::from(self.kernel_inferences) * WEIGHT_KERNEL_INFERENCE
            + u128::from(self.certificate_bytes) * WEIGHT_CERTIFICATE_BYTE
            + u128::from(self.reusable_dependencies) * WEIGHT_REUSABLE_DEPENDENCY
            + u128::from(self.peak_memory_kb) * WEIGHT_PEAK_MEMORY_KB
    }

    /// Render every component and the total on one line.
    ///
    /// The component names match the field names so a receipt can be read back
    /// into a [`CostModel`] without guessing which number is which.
    pub fn render(&self) -> String {
        format!(
            "synthesis_time_ms={} kernel_inferences={} certificate_bytes={} \
             reusable_dependencies={} peak_memory_kb={} total={}",
            self.synthesis_time_ms,
            self.kernel_inferences,
            self.certificate_bytes,
            self.reusable_dependencies,
            self.peak_memory_kb,
            self.total(),
        )
    }
}

/// Return the candidate with the lowest [`CostModel::total`].
///
/// Deterministic: on a tie the **first** candidate in slice order wins, because
/// `Iterator::min_by_key` returns the first minimum. `None` for an empty slice.
pub fn cheapest(candidates: &[CostModel]) -> Option<&CostModel> {
    candidates.iter().min_by_key(|candidate| candidate.total())
}
