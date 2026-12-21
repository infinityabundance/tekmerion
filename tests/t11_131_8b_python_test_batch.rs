//! T11.131.8b second batch: native Rust ports of pending Python test files.
//!
//! The ported test files cover structural cache bounds
//! (`test_bridge_cache_retention`), arithmetic boundary auditing and width
//! instantiation (`test_arith_boundary`, `test_generic_width_instantiation`),
//! rate and experiment reports (`test_rate_confidence_report`,
//! `test_xcii710_event_trace`), sealed/preregistration invariants and joins
//! (`test_t111120_final_prereg`, `test_t111121_outcome_labels`,
//! `test_evidence_source_identity`, `test_current_evidence_certificate_join`,
//! `test_t11_118_6_spent_eligibility`), isolation/selection
//! (`test_dev_jail`, `test_select_sealed_targets`), and sealed-clean/mutation
//! evidence (`test_concrete_counterexample`, `test_sealed_clean_batch`,
//! `test_xcii771_mutation_survivors`).
//!
//! Every test invokes native Rust binaries or modules. No Python interpreter is
//! required at test time, and temporary fixtures are bounded under the system
//! temp directory.

#[path = "t11_131_8b_support/mod.rs"]
mod support;

#[path = "t11_131_8b_batch/bridge_cache_retention.rs"]
mod bridge_cache_retention;

#[path = "t11_131_8b_batch/arith_boundary.rs"]
mod arith_boundary;

#[path = "t11_131_8b_batch/rate_confidence_report.rs"]
mod rate_confidence_report;

#[path = "t11_131_8b_batch/xcii710_event_trace.rs"]
mod xcii710_event_trace;

#[path = "t11_131_8b_batch/generic_width_instantiation.rs"]
mod generic_width_instantiation;

#[path = "t11_131_8b_batch/prereg_invariants.rs"]
mod prereg_invariants;

#[path = "t11_131_8b_batch/evidence_source_identity.rs"]
mod evidence_source_identity;

#[path = "t11_131_8b_batch/current_evidence_certificate_join.rs"]
mod current_evidence_certificate_join;

#[path = "t11_131_8b_batch/spent_eligibility.rs"]
mod spent_eligibility;

#[path = "t11_131_8b_batch/dev_jail.rs"]
mod dev_jail;

#[path = "t11_131_8b_batch/select_sealed_targets.rs"]
mod select_sealed_targets;

#[path = "t11_131_8b_batch/concrete_counterexample.rs"]
mod concrete_counterexample;

#[path = "t11_131_8b_batch/sealed_clean.rs"]
mod sealed_clean;

#[path = "t11_131_8b_batch/xcii771_mutation_survivors.rs"]
mod xcii771_mutation_survivors;
