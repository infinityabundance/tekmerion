//! Tekmerion-owned tooling. **Not on the native verdict path.**
//!
//! These modules replace the Python helpers used to build the assurance
//! receipts. They are ordinary Rust with no new dependencies, and
//! `native::check` never calls them.

pub mod arith_derive;
pub mod attempt_id;
pub mod attempt_lifecycle;
pub mod cegis;
pub mod certificate;
pub mod cfg;
pub mod challenge;
pub mod claim;
pub mod cli_config;
pub mod cli_support;
pub mod closed_loop;
pub mod config;
pub mod corpus;
pub mod cost;
pub mod coverage;
pub mod curve_check;
pub mod derive;
pub mod disasm;
pub mod doctor;
pub mod dropin;
pub mod emit;
pub mod estimator;
pub mod execution_event;
pub mod fail_open;
pub mod failure;
pub mod failure_explain;
pub mod fcdist;
pub mod forensics;
pub mod freeze;
pub mod guard;
pub mod holes;
pub mod inline_answer;
pub mod instrument;
pub mod json;
pub mod lowering;
pub mod lrat_trim;
pub mod mutate;
pub mod mutate_guard;
pub mod mutate_lifecycle;
pub mod mutate_native;
pub mod observability;
pub mod patch_wrapper;
pub mod postcond;
pub mod proc;
pub mod proof_dag;
pub mod proof_ir;
pub mod proof_object;
pub mod provenance;
pub mod refcheck;
pub mod residual;
pub mod run_traces_inject;
pub mod schema_validate;
pub mod script_gate;
pub mod sealed_court;
pub mod sha256;
pub mod shift_ir;
pub mod todo_inventory;
pub mod trace_conformance;
pub mod trust_cutset;
pub mod verdict;
pub mod verify;
