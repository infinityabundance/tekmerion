//! T11.131.8d fourth batch: native Rust ports of 15 pending Python test files.
//!
//! Every test invokes native Rust binaries/library modules, POSIX shell
//! scripts or bounded native Rust probes compiled with `rustc`. No Python
//! interpreter is required at test time; temporary fixtures are bounded under
//! the system temp directory and no protected proof/answer path is opened.

#[path = "t11_131_8d_support/mod.rs"]
mod support;

#[path = "t11_131_8d_batch/bound_observation_fixture.rs"]
mod bound_observation_fixture;

#[path = "t11_131_8d_batch/synthetic_compiler.rs"]
mod synthetic_compiler;

#[path = "t11_131_8d_batch/acceleration_policy.rs"]
mod acceleration_policy;

#[path = "t11_131_8d_batch/answer_version.rs"]
mod answer_version;

#[path = "t11_131_8d_batch/attempt_budget.rs"]
mod attempt_budget;

#[path = "t11_131_8d_batch/bounded_parallel.rs"]
mod bounded_parallel;

#[path = "t11_131_8d_batch/bridge_fwd_cert.rs"]
mod bridge_fwd_cert;

#[path = "t11_131_8d_batch/cap_rss.rs"]
mod cap_rss;

#[path = "t11_131_8d_batch/coverage_frontier.rs"]
mod coverage_frontier;

#[path = "t11_131_8d_batch/dependency_closure.rs"]
mod dependency_closure;

#[path = "t11_131_8d_batch/dsfb_discovery.rs"]
mod dsfb_discovery;

#[path = "t11_131_8d_batch/engine_prediction.rs"]
mod engine_prediction;

#[path = "t11_131_8d_batch/evidence_store.rs"]
mod evidence_store;

#[path = "t11_131_8d_batch/failed_construction.rs"]
mod failed_construction;

#[path = "t11_131_8d_batch/hf_direct_sync.rs"]
mod hf_direct_sync;
