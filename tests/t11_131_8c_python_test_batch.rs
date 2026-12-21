//! T11.131.8c third batch: native Rust ports of 15 pending Python test files.
//!
//! The ported tests cover the variant manifest and HF mirror map tools
//! (`test_variant_manifest`, `test_hf_mirror_map`), invariant placement and the
//! end-to-end demo (`test_placement`, `test_demo`), the cargo guard
//! (`test_cargo_guard`), strict self-containment admission and status
//! (`test_self_containment_admission`, `test_self_containment_status`),
//! doctrine progress (`test_doctrine_progress`), red-team pipeline and corpus
//! (`test_redteam_pipeline`, `test_redteam_corpus`), the native arithmetic
//! checker (`test_native_arith_check`), performance-ambitions reporting
//! (`test_performance_ambitions_report`), sealed report and population-3
//! preregistration (`test_sealed_report`), failure memory
//! (`test_failure_memory`), and default-deny proof access (`test_proof_access`).
//!
//! Every test invokes native Rust binaries or library modules (plus shell
//! scripts and `rustc` for the standalone checker). No Python interpreter is
//! required at test time; temporary fixtures are bounded under the system temp
//! directory and no protected proof/answer path is opened.

#[path = "t11_131_8c_support/mod.rs"]
mod support;

#[path = "t11_131_8c_batch/variant_manifest.rs"]
mod variant_manifest;

#[path = "t11_131_8c_batch/hf_mirror_map.rs"]
mod hf_mirror_map;

#[path = "t11_131_8c_batch/invariant_placement.rs"]
mod invariant_placement;

#[path = "t11_131_8c_batch/e2e_demo.rs"]
mod e2e_demo;

#[path = "t11_131_8c_batch/cargo_guard.rs"]
mod cargo_guard;

#[path = "t11_131_8c_batch/self_containment_admission.rs"]
mod self_containment_admission;

#[path = "t11_131_8c_batch/doctrine_progress.rs"]
mod doctrine_progress;

#[path = "t11_131_8c_batch/redteam_pipeline.rs"]
mod redteam_pipeline;

#[path = "t11_131_8c_batch/native_arith_check.rs"]
mod native_arith_check;

#[path = "t11_131_8c_batch/performance_ambitions_report.rs"]
mod performance_ambitions_report;

#[path = "t11_131_8c_batch/redteam_corpus.rs"]
mod redteam_corpus;

#[path = "t11_131_8c_batch/sealed_report.rs"]
mod sealed_report;

#[path = "t11_131_8c_batch/failure_memory.rs"]
mod failure_memory;

#[path = "t11_131_8c_batch/self_containment_status.rs"]
mod self_containment_status;

#[path = "t11_131_8c_batch/proof_access.rs"]
mod proof_access;
