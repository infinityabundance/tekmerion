//! T11.131.8f sixth batch: native Rust ports of 15 pending Python test files.
//!
//! Every test invokes native Rust binaries/library modules or bounded native
//! Rust probes compiled with `rustc`. No Python interpreter is required at
//! test time; temporary fixtures are bounded under the system temp directory
//! and no protected proof/answer path is opened.

#[path = "t11_131_8f_support/mod.rs"]
mod support;

#[path = "t11_131_8f_batch/mem_policy.rs"]
mod mem_policy;

#[path = "t11_131_8f_batch/memory_ledger.rs"]
mod memory_ledger;

#[path = "t11_131_8f_batch/modular_arith.rs"]
mod modular_arith;

#[path = "t11_131_8f_batch/mont_help_preloaded_image.rs"]
mod mont_help_preloaded_image;

#[path = "t11_131_8f_batch/mutation_harness.rs"]
mod mutation_harness;

#[path = "t11_131_8f_batch/pending_repair_ledger.rs"]
mod pending_repair_ledger;

#[path = "t11_131_8f_batch/product_lattice.rs"]
mod product_lattice;

#[path = "t11_131_8f_batch/rate_stats.rs"]
mod rate_stats;

#[path = "t11_131_8f_batch/reserve_populations.rs"]
mod reserve_populations;

#[path = "t11_131_8f_batch/reserve_scope.rs"]
mod reserve_scope;

#[path = "t11_131_8f_batch/rss_sampler.rs"]
mod rss_sampler;

#[path = "t11_131_8f_batch/sampled_mutation.rs"]
mod sampled_mutation;

#[path = "t11_131_8f_batch/sealed_clean_image.rs"]
mod sealed_clean_image;

#[path = "t11_131_8f_batch/sealed_clean_tomont.rs"]
mod sealed_clean_tomont;

#[path = "t11_131_8f_batch/sealed_perf_gate.rs"]
mod sealed_perf_gate;
