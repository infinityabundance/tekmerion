//! T11.131.8g final batch: native Rust ports of the last 10 pending Python
//! test files.
//!
//! Every test invokes native Rust binaries/library modules or bounded native
//! Rust probes compiled with `rustc`. No Python interpreter is required at
//! test time; temporary fixtures are bounded under the system temp directory
//! and no protected proof/answer path is opened.

#[path = "t11_131_8g_support/mod.rs"]
mod support;

#[path = "t11_131_8g_batch/attempt_ledger.rs"]
mod attempt_ledger;

#[path = "t11_131_8g_batch/research_dashboard.rs"]
mod research_dashboard;

#[path = "t11_131_8g_batch/sealed_preflight.rs"]
mod sealed_preflight;

#[path = "t11_131_8g_batch/sealed_spend_gate.rs"]
mod sealed_spend_gate;

#[path = "t11_131_8g_batch/sparse_linear_cert.rs"]
mod sparse_linear_cert;

#[path = "t11_131_8g_batch/t11_118_5_void_attempt2.rs"]
mod t11_118_5_void_attempt2;

#[path = "t11_131_8g_batch/tekmerion_api_extensions.rs"]
mod tekmerion_api_extensions;

#[path = "t11_131_8g_batch/template_provenance.rs"]
mod template_provenance;

#[path = "t11_131_8g_batch/tiered_exact_arith.rs"]
mod tiered_exact_arith;

#[path = "t11_131_8g_batch/variant_target_manifest.rs"]
mod variant_target_manifest;
