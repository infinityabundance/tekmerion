//! T11.131.8e fifth batch: native Rust ports of 15 pending Python test files.
//!
//! Every test invokes native Rust binaries/library modules or bounded native
//! Rust probes compiled with `rustc`. No Python interpreter is required at
//! test time; temporary fixtures are bounded under the system temp directory
//! and no protected proof/answer path is opened.

#[path = "t11_131_8e_support/mod.rs"]
mod support;

#[path = "t11_131_8e_batch/assurance_lifecycle.rs"]
mod assurance_lifecycle;

#[path = "t11_131_8e_batch/dsfb_discovery.rs"]
mod dsfb_discovery;

#[path = "t11_131_8e_batch/failure_store.rs"]
mod failure_store;

#[path = "t11_131_8e_batch/research_scheduler.rs"]
mod research_scheduler;

#[path = "t11_131_8e_batch/tekmerion_api.rs"]
mod tekmerion_api;

#[path = "t11_131_8e_batch/todo_tracker.rs"]
mod todo_tracker;

#[path = "t11_131_8e_batch/todo_tracker_cli.rs"]
mod todo_tracker_cli;

#[path = "t11_131_8e_batch/incremental_dsfb.rs"]
mod incremental_dsfb;

#[path = "t11_131_8e_batch/instruction_sim_cache.rs"]
mod instruction_sim_cache;

#[path = "t11_131_8e_batch/lemma_cache.rs"]
mod lemma_cache;

#[path = "t11_131_8e_batch/lifecycle_perf_receipt.rs"]
mod lifecycle_perf_receipt;

#[path = "t11_131_8e_batch/linear_bound_cert.rs"]
mod linear_bound_cert;

#[path = "t11_131_8e_batch/marginal_cost.rs"]
mod marginal_cost;

#[path = "t11_131_8e_batch/math_state_snapshot.rs"]
mod math_state_snapshot;

#[path = "t11_131_8e_batch/mathematical_transaction.rs"]
mod mathematical_transaction;
