//! T11.131.8a first batch: native Rust ports of pending Python test files.
//!
//! The ported test files cover already-ported core subsystems:
//! governance (`test_todo_lint`, `test_commit_attribution`), reference API and
//! claims (`test_claim_range`, `test_supersession`, `test_claim_assessment`),
//! sealed/evidence (`test_extract_sealed_queries`, `test_sealed_verdict_wording`,
//! `test_sealed_bench_schema`, `test_answer_self_containment`,
//! `test_t11_118_8_ots_status`, `test_clean_provenance_status`) and measurement/
//! reports (`test_tomont_memory_diagnosis`, `test_session_budget`,
//! `test_xcii713_report`, `test_xcii708_report`).
//!
//! Every test invokes native Rust binaries or modules. No Python interpreter is
//! required at test time, and temporary fixtures are bounded under the system
//! temp directory.

#[path = "t11_131_8a_support/mod.rs"]
mod support;

#[path = "t11_131_8a_batch/todo_governance.rs"]
mod todo_governance;

#[path = "t11_131_8a_batch/reference_claims.rs"]
mod reference_claims;

#[path = "t11_131_8a_batch/sealed_evidence.rs"]
mod sealed_evidence;

#[path = "t11_131_8a_batch/measurement_reports.rs"]
mod measurement_reports;
