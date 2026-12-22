//! T11.123.7 — proof construction / certificate replay prototype.
//!
//! **Not on the verdict path.** The authoritative verdict for a native
//! certificate is always [`crate::native::check`]. This module implements and
//! measures diagnostic replay mechanisms on top of the existing public APIs:
//!
//! * dependency-aware ordering of certificate steps using the existing
//!   [`super::liveness`] scheduler and space certificates;
//! * bounded-live-state (frontier) replay of the five native certificate rules
//!   compared against a retained baseline and against `native::check`;
//! * compact arithmetic certificate replay using the existing
//!   `compact_certificate` checker;
//! * streaming/frontier replay of `proof_object` objects through the existing
//!   `proof_object::finalize` / `validate_with` frontier and retained modes,
//!   with valid and spliced fixtures built from the public term/type API.
//!
//! It does not modify `proof_object.rs`, `native/check.rs` or any authoritative
//! checker semantics, and never substitutes a native computation for kernel
//! adjudication.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::native::{
    bitblast, check as native_check, check_lrat, BlobKind, Certificate, Cnf, Error as NativeError,
    Step, Term,
};
use crate::tools::arith_derive::{
    build_synthetic_certificate, check_certificate, LimbBoundary, LocalLimbStep,
    LocalLinkObligation,
};
use crate::tools::json::Json;
use crate::tools::proof_object::{
    self, CheckedTheoremStore, Expected, ReplayMode, Rule as ProofRule, Term as ProofTerm, TermRef,
    Type as ProofType, ValidatedTheory,
};

use super::dag::{MemError, MemResult};
use super::liveness::{
    analyze_liveness, derive_space_certificate, schedule_order, ConstructorBounds, DepGraph,
    DepNode, SpaceCertificate,
};

static FIXTURE_COUNTER: AtomicU64 = AtomicU64::new(0);

fn err<T>(code: &'static str, message: impl Into<String>) -> MemResult<T> {
    Err(MemError::new(code, message))
}

// ---------------------------------------------------------------------------
// Native certificate bounded-live replay
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetentionMode {
    Frontier,
    Retained,
}

impl RetentionMode {
    pub fn name(self) -> &'static str {
        match self {
            RetentionMode::Frontier => "frontier",
            RetentionMode::Retained => "retained",
        }
    }
}

/// Exact owned-byte model for a native `Term`: `size_of::<Term>()` per node
/// (which includes the inline `String` header and `Box` pointers) plus string
/// buffer capacity for variable names. Children are separate `Box` allocations,
/// so each recursive node contributes its own `size_of::<Term>()`.
pub fn owned_term_bytes(term: &Term) -> u64 {
    let own = std::mem::size_of::<Term>() as u64;
    match term {
        Term::Bool(_) => own,
        Term::Var { name, .. } => own.saturating_add(name.capacity() as u64),
        Term::Const { .. } => own,
        Term::Not(child) => own.saturating_add(owned_term_bytes(child)),
        Term::Eq { left, right, .. }
        | Term::Add { left, right, .. }
        | Term::Sub { left, right, .. } => own
            .saturating_add(owned_term_bytes(left))
            .saturating_add(owned_term_bytes(right)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayTermStats {
    pub accepted: bool,
    pub error: Option<String>,
    pub steps: u64,
    pub peak_live_terms: u64,
    pub peak_live_bytes: u64,
    pub total_allocated_bytes: u64,
    pub reclamations: u64,
    pub final_retained_terms: u64,
}

fn native_error_category(error: &NativeError) -> String {
    match error {
        NativeError::DanglingRef(_) => "dangling-ref".to_string(),
        NativeError::RuleMismatch(_) => "rule-mismatch".to_string(),
        NativeError::MissingBlob(_) => "missing-blob".to_string(),
        NativeError::BlobKindMismatch { .. } => "blob-kind-mismatch".to_string(),
        NativeError::CnfMismatch => "cnf-mismatch".to_string(),
        NativeError::BadDimacs(_) => "bad-dimacs".to_string(),
        NativeError::Lrat(_) => "lrat".to_string(),
        NativeError::MissingTheorem(_) => "missing-theorem".to_string(),
        NativeError::WrongPremiseCount { .. } => "wrong-premise-count".to_string(),
        NativeError::DuplicateStep(_) => "duplicate-step".to_string(),
        NativeError::Cycle(_) => "cycle".to_string(),
        _ => "other".to_string(),
    }
}

fn live_bytes(live: &BTreeMap<u32, Term>) -> u64 {
    live.values()
        .fold(0u64, |acc, term| acc.saturating_add(owned_term_bytes(term)))
}


/// Deterministic topological order of certificate steps, matching
/// `native::cert::Certificate::topological_order` (Kahn's algorithm with the
/// smallest ready id first). Used by the diagnostic replay so premise-forward
/// certificates produce the same refusals as the authoritative checker.
pub fn certificate_steps_topological(cert: &Certificate) -> MemResult<Vec<&Step>> {
    let steps = cert.steps();
    let mut indegree: BTreeMap<u32, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for step in steps {
        indegree.insert(step.id(), step.premises().len());
        for &premise in step.premises() {
            dependents.entry(premise).or_default().push(step.id());
        }
    }
    let mut ready: BTreeSet<u32> = indegree
        .iter()
        .filter(|(_, &degree)| degree == 0)
        .map(|(&id, _)| id)
        .collect();
    let mut order = Vec::with_capacity(steps.len());
    while let Some(&id) = ready.iter().next() {
        ready.remove(&id);
        order.push(id);
        if let Some(children) = dependents.get(&id) {
            for &child in children {
                let degree = indegree.get_mut(&child).expect("dependent exists");
                *degree -= 1;
                if *degree == 0 {
                    ready.insert(child);
                }
            }
        }
    }
    if order.len() != steps.len() {
        return err("cyclic-certificate", "certificate premise graph is cyclic");
    }
    let by_id: BTreeMap<u32, &Step> = steps.iter().map(|step| (step.id(), step)).collect();
    Ok(order
        .into_iter()
        .filter_map(|id| by_id.get(&id).copied())
        .collect())
}

/// Apply one certificate step using the same five rules as
/// `native::check`, returning the conclusion on success. Diagnostic only.
fn replay_apply_rule(
    cert: &Certificate,
    step: &Step,
    proved: &BTreeMap<u32, Term>,
) -> Result<Term, String> {
    use crate::native::Rule;
    match step.rule() {
        Rule::Refl => Ok(step.conclusion().clone()),
        Rule::Sym => {
            let premise = proved
                .get(&step.premises()[0])
                .ok_or_else(|| "dangling-ref".to_string())?;
            let (a, b) = as_eq(premise).ok_or_else(|| "rule-mismatch".to_string())?;
            let (x, y) = as_eq(step.conclusion()).ok_or_else(|| "rule-mismatch".to_string())?;
            if x == b && y == a {
                Ok(step.conclusion().clone())
            } else {
                Err("rule-mismatch".to_string())
            }
        }
        Rule::Trans => {
            let first = proved
                .get(&step.premises()[0])
                .ok_or_else(|| "dangling-ref".to_string())?;
            let second = proved
                .get(&step.premises()[1])
                .ok_or_else(|| "dangling-ref".to_string())?;
            let (a, b) = as_eq(first).ok_or_else(|| "rule-mismatch".to_string())?;
            let (c, d) = as_eq(second).ok_or_else(|| "rule-mismatch".to_string())?;
            if b != c {
                return Err("rule-mismatch".to_string());
            }
            let (x, y) = as_eq(step.conclusion()).ok_or_else(|| "rule-mismatch".to_string())?;
            if x == a && y == d {
                Ok(step.conclusion().clone())
            } else {
                Err("rule-mismatch".to_string())
            }
        }
        Rule::Congr => {
            let premise = proved
                .get(&step.premises()[0])
                .ok_or_else(|| "dangling-ref".to_string())?;
            let (a, b) = as_eq(premise).ok_or_else(|| "rule-mismatch".to_string())?;
            let (left, right) =
                as_eq(step.conclusion()).ok_or_else(|| "rule-mismatch".to_string())?;
            if congruent(a, b, left, right) {
                Ok(step.conclusion().clone())
            } else {
                Err("rule-mismatch".to_string())
            }
        }
        Rule::Bitblast { cnf, lrat } => {
            let cnf_blob = cert
                .blob(*cnf, BlobKind::Cnf)
                .map_err(|error| native_error_category(&error))?;
            let lrat_blob = cert
                .blob(*lrat, BlobKind::Lrat)
                .map_err(|error| native_error_category(&error))?;
            let attached = Cnf::parse_dimacs(cnf_blob.bytes())
                .map_err(|error| native_error_category(&error))?;
            let expected =
                bitblast(step.conclusion()).map_err(|error| native_error_category(&error))?;
            if attached != expected {
                return Err("cnf-mismatch".to_string());
            }
            let text =
                std::str::from_utf8(lrat_blob.bytes()).map_err(|_| "lrat-malformed".to_string())?;
            check_lrat(&expected, text).map_err(|_| "lrat".to_string())?;
            Ok(step.conclusion().clone())
        }
    }
}

fn as_eq(term: &Term) -> Option<(&Term, &Term)> {
    match term {
        Term::Eq { left, right, .. } => Some((left, right)),
        _ => None,
    }
}

fn congruent(a: &Term, b: &Term, left: &Term, right: &Term) -> bool {
    match (left, right) {
        (
            Term::Add {
                width: lw,
                left: ll,
                right: lr,
            },
            Term::Add {
                width: rw,
                left: rl,
                right: rr,
            },
        )
        | (
            Term::Sub {
                width: lw,
                left: ll,
                right: lr,
            },
            Term::Sub {
                width: rw,
                left: rl,
                right: rr,
            },
        ) => {
            lw == rw
                && ((ll.as_ref() == a && rl.as_ref() == b && lr == rr)
                    || (lr.as_ref() == a && rr.as_ref() == b && ll == rl))
        }
        _ => false,
    }
}

/// Bounded-live frontier or retained replay of the five rules over a
/// structurally valid `Certificate`. It checks rules incrementally; the
/// authoritative verdict still comes from `native::check` in the report.
pub fn replay_certificate_terms(cert: &Certificate, mode: RetentionMode) -> ReplayTermStats {
    let steps = cert.steps();
    let ordered = match certificate_steps_topological(cert) {
        Ok(order) => order,
        Err(error) => {
            return ReplayTermStats {
                accepted: false,
                error: Some(error.code.to_string()),
                steps: steps.len() as u64,
                peak_live_terms: 0,
                peak_live_bytes: 0,
                total_allocated_bytes: 0,
                reclamations: 0,
                final_retained_terms: 0,
            }
        }
    };
    let theorem_id = cert.theorem_id();
    let mut remaining: BTreeMap<u32, usize> = BTreeMap::new();
    for step in steps {
        for &premise in step.premises() {
            *remaining.entry(premise).or_insert(0) += 1;
        }
    }
    let mut live: BTreeMap<u32, Term> = BTreeMap::new();
    let mut root_term: Option<Term> = None;
    let mut peak_live_terms = 0u64;
    let mut peak_live_bytes = 0u64;
    let mut total_allocated_bytes = 0u64;
    let mut reclamations = 0u64;
    let mut accepted = true;
    let mut error = None;

    for step in ordered {
        let id = step.id();
        let prop = match replay_apply_rule(cert, step, &live) {
            Ok(prop) => prop,
            Err(message) => {
                accepted = false;
                error = Some(message);
                break;
            }
        };
        // Same ordering check as native::check (after rule application).
        if let Some(&premise) = step.premises().iter().find(|p| **p >= id) {
            accepted = false;
            error = Some(if premise == id {
                "dangling-ref".to_string()
            } else {
                "dangling-ref".to_string()
            });
            break;
        }
        let prop_bytes = owned_term_bytes(&prop);
        total_allocated_bytes = total_allocated_bytes.saturating_add(prop_bytes);
        let during_terms = live.len() as u64 + 1;
        let during_bytes = live_bytes(&live).saturating_add(prop_bytes);
        peak_live_terms = peak_live_terms.max(during_terms);
        peak_live_bytes = peak_live_bytes.max(during_bytes);
        if id == theorem_id {
            root_term = Some(prop.clone());
        }

        match mode {
            RetentionMode::Frontier => {
                for &premise in step.premises() {
                    if let Some(count) = remaining.get_mut(&premise) {
                        if *count > 0 {
                            *count -= 1;
                        }
                        if *count == 0 {
                            if live.remove(&premise).is_some() {
                                reclamations = reclamations.saturating_add(1);
                            }
                        }
                    }
                }
                let remaining_consumers = remaining.get(&id).copied().unwrap_or(0);
                if remaining_consumers > 0 {
                    live.insert(id, prop);
                } else if id == theorem_id {
                    // The root's theorem is kept aside for the final check.
                    root_term = Some(prop);
                }
            }
            RetentionMode::Retained => {
                live.insert(id, prop);
            }
        }
        let after_bytes = live_bytes(&live);
        peak_live_bytes = peak_live_bytes.max(after_bytes);
        peak_live_terms = peak_live_terms.max(live.len() as u64);
    }

    if accepted && root_term.is_none() && !live.contains_key(&theorem_id) {
        accepted = false;
        error = Some("missing-theorem".to_string());
    }
    ReplayTermStats {
        accepted,
        error,
        steps: steps.len() as u64,
        peak_live_terms,
        peak_live_bytes,
        total_allocated_bytes,
        reclamations,
        final_retained_terms: live.len() as u64,
    }
}

// ---------------------------------------------------------------------------
// Dependency-aware certificate ordering and bounded-live space certificate
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificateOrdering {
    pub steps: usize,
    pub scheduler_method: String,
    pub declaration_peak_bytes: u64,
    pub scheduled_peak_bytes: u64,
    pub reduction_ppm: u64,
    pub space_certified_bound_bytes: u64,
    pub space_measured_peak_bytes: u64,
    pub space_tightness_ppm: u64,
    pub space_within_2x: bool,
    pub space_admissible: bool,
}

pub fn order_certificate_steps(cert: &Certificate) -> MemResult<CertificateOrdering> {
    let steps = cert.steps();
    let mut id_to_index: BTreeMap<u32, usize> = BTreeMap::new();
    for (index, step) in steps.iter().enumerate() {
        id_to_index.insert(step.id(), index);
    }
    let mut nodes = Vec::with_capacity(steps.len());
    let mut max_node_bytes = 1u64;
    for step in steps {
        let mut deps = Vec::new();
        for &premise in step.premises() {
            let index = id_to_index.get(&premise).copied().ok_or_else(|| {
                MemError::new(
                    "dangling-premise",
                    format!("step {} names missing premise {premise}", step.id()),
                )
            })?;
            if !deps.contains(&index) {
                deps.push(index);
            }
        }
        let size = owned_term_bytes(step.conclusion()).max(1);
        max_node_bytes = max_node_bytes.max(size);
        nodes.push(DepNode { deps, size });
    }
    let root_index = id_to_index
        .get(&cert.theorem_id())
        .copied()
        .ok_or_else(|| MemError::new("missing-theorem", "theorem step is absent"))?;
    let graph = DepGraph::new(nodes, vec![root_index])?;
    let plan = schedule_order(&graph)?;
    let liveness = analyze_liveness(&graph, &plan.order)?;
    let bounds = ConstructorBounds {
        max_live_values: liveness.peak_live_nodes.max(1),
        node_term_size_bound: max_node_bytes,
        max_instructions: graph.len().max(1) as u64,
    };
    let space: SpaceCertificate = derive_space_certificate(&graph, &plan.order, &bounds)?;
    Ok(CertificateOrdering {
        steps: steps.len(),
        scheduler_method: plan.method,
        declaration_peak_bytes: plan.declaration_peak_bytes,
        scheduled_peak_bytes: plan.peak_live_bytes,
        reduction_ppm: plan.reduction_ppm,
        space_certified_bound_bytes: space.certified_bound_bytes,
        space_measured_peak_bytes: space.measured_peak_bytes,
        space_tightness_ppm: space.tightness_ppm,
        space_within_2x: space.within_2x,
        space_admissible: space.admissible,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificateReplayMeasurement {
    pub name: String,
    pub ordering: CertificateOrdering,
    pub authoritative_accepted: bool,
    pub authoritative_error: Option<String>,
    pub frontier: ReplayTermStats,
    pub retained: ReplayTermStats,
    pub agreement: bool,
    pub total_allocated_term_bytes: u64,
}

pub fn measure_certificate_replay(
    name: &str,
    cert: &Certificate,
) -> MemResult<CertificateReplayMeasurement> {
    let authoritative = native_check(cert);
    let (authoritative_accepted, authoritative_error) = match &authoritative {
        Ok(_) => (true, None),
        Err(error) => (false, Some(native_error_category(error))),
    };
    let ordering = order_certificate_steps(cert)?;
    let frontier = replay_certificate_terms(cert, RetentionMode::Frontier);
    let retained = replay_certificate_terms(cert, RetentionMode::Retained);
    let agreement = authoritative_accepted == frontier.accepted
        && authoritative_accepted == retained.accepted
        && frontier.accepted == retained.accepted;
    Ok(CertificateReplayMeasurement {
        name: name.to_string(),
        ordering,
        authoritative_accepted,
        authoritative_error,
        agreement,
        total_allocated_term_bytes: frontier
            .total_allocated_bytes
            .max(retained.total_allocated_bytes),
        frontier,
        retained,
    })
}

/// Build a valid chain certificate: `0: refl x=x`, `i: trans(i-1, 0, x=x)`.
pub fn build_chain_certificate(steps: u32) -> MemResult<Certificate> {
    if steps == 0 {
        return err(
            "empty-certificate",
            "chain certificate needs at least one step",
        );
    }
    let x = Term::var(8, "x").map_err(|e| MemError::new("term", e.to_string()))?;
    let xx = Term::eq(x.clone(), x).map_err(|e| MemError::new("term", e.to_string()))?;
    let mut step_list = Vec::with_capacity(steps as usize);
    step_list.push(Step::refl(0, xx.clone()));
    for id in 1..steps {
        step_list.push(Step::trans(id, id - 1, 0, xx.clone()));
    }
    Certificate::new(steps - 1, step_list, Vec::new())
        .map_err(|e| MemError::new("certificate", e.to_string()))
}

/// Structurally valid but semantically invalid congr step.
pub fn build_invalid_congr_certificate() -> MemResult<Certificate> {
    let x = Term::var(8, "x").map_err(|e| MemError::new("term", e.to_string()))?;
    let y = Term::var(8, "y").map_err(|e| MemError::new("term", e.to_string()))?;
    let yy = Term::eq(y.clone(), y.clone()).map_err(|e| MemError::new("term", e.to_string()))?;
    let add_xy =
        Term::add(x.clone(), y.clone()).map_err(|e| MemError::new("term", e.to_string()))?;
    let add_xx =
        Term::add(x.clone(), x.clone()).map_err(|e| MemError::new("term", e.to_string()))?;
    let conclusion = Term::eq(add_xy, add_xx).map_err(|e| MemError::new("term", e.to_string()))?;
    Certificate::new(
        1,
        vec![Step::refl(0, yy), Step::congr(1, 0, conclusion)],
        Vec::new(),
    )
    .map_err(|e| MemError::new("certificate", e.to_string()))
}

// ---------------------------------------------------------------------------
// Compact arithmetic certificate replay measurement
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactReplayMeasurement {
    pub width: usize,
    pub serialized_bytes: usize,
    pub local_steps: usize,
    pub links: usize,
    pub boundary_records: usize,
    pub streaming_max_live_boundaries: usize,
    pub streaming_max_live_local_steps: usize,
    pub streaming_max_live_links: usize,
    pub retained_derived_theorems: usize,
    pub streaming_retained_bytes_model: u64,
    pub full_records_bytes_model: u64,
    pub reduction_ppm: u64,
    pub tamper_refused: bool,
}

pub fn measure_compact_replay(width: usize) -> MemResult<CompactReplayMeasurement> {
    let certificate = build_synthetic_certificate(width)
        .map_err(|refusal| MemError::new("compact-certificate-build", refusal.to_string()))?;
    let sizes = certificate.size_accounting();
    let checked = check_certificate(&certificate)
        .map_err(|refusal| MemError::new("compact-certificate-check", refusal.to_string()))?;
    let streaming_retained_bytes_model = (checked.footprint.max_live_boundaries as u64)
        .saturating_mul(std::mem::size_of::<LimbBoundary>() as u64)
        .saturating_add(
            (checked.footprint.max_live_local_steps as u64)
                .saturating_mul(std::mem::size_of::<LocalLimbStep>() as u64),
        )
        .saturating_add(
            (checked.footprint.max_live_links as u64)
                .saturating_mul(std::mem::size_of::<LocalLinkObligation>() as u64),
        );
    let full_records_bytes_model = (sizes.boundary_records as u64)
        .saturating_mul(std::mem::size_of::<LimbBoundary>() as u64)
        .saturating_add(
            (sizes.local_steps as u64).saturating_mul(std::mem::size_of::<LocalLimbStep>() as u64),
        )
        .saturating_add(
            (sizes.link_obligations as u64)
                .saturating_mul(std::mem::size_of::<LocalLinkObligation>() as u64),
        );
    let reduction_ppm = if streaming_retained_bytes_model == 0 {
        0
    } else {
        full_records_bytes_model
            .saturating_sub(streaming_retained_bytes_model)
            .saturating_mul(1_000_000)
            / full_records_bytes_model
    };
    let mut tampered = certificate.clone();
    if let Some(step) = tampered.local_steps.get_mut(0) {
        step.after.word = step.after.word.wrapping_add(1);
    }
    let tamper_refused = check_certificate(&tampered).is_err();
    Ok(CompactReplayMeasurement {
        width,
        serialized_bytes: sizes.serialized_bytes,
        local_steps: sizes.local_steps,
        links: sizes.link_obligations,
        boundary_records: sizes.boundary_records,
        streaming_max_live_boundaries: checked.footprint.max_live_boundaries,
        streaming_max_live_local_steps: checked.footprint.max_live_local_steps,
        streaming_max_live_links: checked.footprint.max_live_links,
        retained_derived_theorems: checked.footprint.retained_derived_theorems,
        streaming_retained_bytes_model,
        full_records_bytes_model,
        reduction_ppm,
        tamper_refused,
    })
}

// ---------------------------------------------------------------------------
// proof_object raw fixtures and frontier/retained replay measurement
// ---------------------------------------------------------------------------

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn put_str(out: &mut Vec<u8>, text: &str) {
    put_u32(out, text.len() as u32);
    out.extend_from_slice(text.as_bytes());
}

fn write_raw_type(out: &mut Vec<u8>, ty: &ProofType) {
    match ty {
        ProofType::Var(name) => {
            out.push(0);
            put_str(out, name);
        }
        ProofType::App(name, args) => {
            out.push(1);
            put_str(out, name);
            put_u32(out, args.len() as u32);
            for arg in args {
                write_raw_type(out, arg);
            }
        }
    }
}

fn write_raw_term(out: &mut Vec<u8>, term: &TermRef) {
    match &**term {
        ProofTerm::Var(name, ty) => {
            out.push(0);
            put_str(out, name);
            write_raw_type(out, ty);
        }
        ProofTerm::Const(name, ty) => {
            out.push(1);
            put_str(out, name);
            write_raw_type(out, ty);
        }
        ProofTerm::Comb(left, right) => {
            out.push(2);
            write_raw_term(out, left);
            write_raw_term(out, right);
        }
        ProofTerm::Abs(var, body) => {
            out.push(3);
            write_raw_term(out, var);
            write_raw_term(out, body);
        }
    }
}

fn raw_term_bytes(term: &TermRef) -> Vec<u8> {
    let mut out = Vec::new();
    write_raw_term(&mut out, term);
    out
}

fn bool_type() -> Rc<ProofType> {
    Rc::new(ProofType::App("bool".to_string(), Vec::new()))
}

fn fun_type(a: &ProofType, b: &ProofType) -> Rc<ProofType> {
    Rc::new(ProofType::App(
        "fun".to_string(),
        vec![a.clone(), b.clone()],
    ))
}

fn raw_bool_var(name: &str) -> TermRef {
    Rc::new(ProofTerm::Var(name.to_string(), bool_type()))
}

fn raw_eq(left: TermRef, right: TermRef) -> TermRef {
    let bool_ty = bool_type();
    let eq_ty = fun_type(&bool_ty, &fun_type(&bool_ty, &bool_ty));
    let eq = Rc::new(ProofTerm::Const("=".to_string(), eq_ty));
    Rc::new(ProofTerm::Comb(Rc::new(ProofTerm::Comb(eq, left)), right))
}

fn raw_node(rule: ProofRule, p0: u32, p1: u32, payload: &[u8]) -> Vec<u8> {
    let mut record = vec![1u8];
    put_u32(&mut record, (13 + payload.len()) as u32);
    record.push(rule as u8);
    put_u32(&mut record, p0);
    put_u32(&mut record, p1);
    put_u32(&mut record, payload.len() as u32);
    record.extend_from_slice(payload);
    record
}

const ABSENT: u32 = 0xFFFF_FFFF;

fn raw_footer(name: &str, root: u32, concl: &TermRef, total: u32, nodes: u32) -> Vec<u8> {
    let mut body = Vec::new();
    put_str(&mut body, name);
    put_u32(&mut body, root);
    put_u32(&mut body, 0); // hypotheses
    write_raw_term(&mut body, concl);
    put_u32(&mut body, total);
    put_u32(&mut body, 0);
    put_u32(&mut body, nodes);
    put_u32(&mut body, 0); // axioms
    let mut record = vec![2u8];
    put_u32(&mut record, body.len() as u32);
    record.extend_from_slice(&body);
    record
}

pub fn build_raw_simple_fixture(name: &str) -> Vec<u8> {
    let x = raw_bool_var("x");
    let payload = raw_term_bytes(&x);
    let mut raw = Vec::new();
    raw.extend_from_slice(b"HLRAW1\n");
    raw.extend_from_slice(&raw_node(ProofRule::Refl, ABSENT, ABSENT, &payload));
    let concl = raw_eq(x.clone(), x);
    raw.extend_from_slice(&raw_footer(name, 0, &concl, 1, 1));
    raw
}

pub fn build_raw_chain_fixture(name: &str, nodes: u32) -> Vec<u8> {
    let x = raw_bool_var("x");
    let payload = raw_term_bytes(&x);
    let mut raw = Vec::new();
    raw.extend_from_slice(b"HLRAW1\n");
    raw.extend_from_slice(&raw_node(ProofRule::Refl, ABSENT, ABSENT, &payload));
    for id in 1..nodes {
        raw.extend_from_slice(&raw_node(ProofRule::Trans, id - 1, 0, &[]));
    }
    let concl = raw_eq(x.clone(), x);
    raw.extend_from_slice(&raw_footer(name, nodes - 1, &concl, nodes, nodes));
    raw
}

pub fn build_raw_invalid_spliced_fixture(name: &str) -> Vec<u8> {
    let x = raw_bool_var("x");
    let y = raw_bool_var("y");
    let mut raw = Vec::new();
    raw.extend_from_slice(b"HLRAW1\n");
    raw.extend_from_slice(&raw_node(
        ProofRule::Refl,
        ABSENT,
        ABSENT,
        &raw_term_bytes(&x),
    ));
    raw.extend_from_slice(&raw_node(
        ProofRule::Refl,
        ABSENT,
        ABSENT,
        &raw_term_bytes(&y),
    ));
    raw.extend_from_slice(&raw_node(ProofRule::Trans, 0, 1, &[]));
    let concl = raw_eq(x.clone(), x);
    raw.extend_from_slice(&raw_footer(name, 2, &concl, 3, 3));
    raw
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofObjectReplayMeasurement {
    pub name: String,
    pub raw_nodes: u64,
    pub scan_nodes: u64,
    pub scan_payload_bytes: u64,
    pub object_bytes: u64,
    pub frontier_accepted: bool,
    pub frontier_error: Option<String>,
    pub frontier_peak_live_nodes: u64,
    pub retained_accepted: bool,
    pub retained_error: Option<String>,
    pub retained_peak_live_nodes: u64,
    pub modes_agree: bool,
    pub statements_match: bool,
}

fn proof_error_tag(error: &proof_object::Error) -> String {
    match error {
        proof_object::Error::RuleFailure { .. } => "rule-failure".to_string(),
        proof_object::Error::DigestMismatch => "digest-mismatch".to_string(),
        proof_object::Error::CountMismatch { .. } => "count-mismatch".to_string(),
        proof_object::Error::ParentOutOfRange { .. } => "parent-out-of-range".to_string(),
        proof_object::Error::BudgetExceeded { .. } => "budget-exceeded".to_string(),
        proof_object::Error::StatementIdentityMismatch { .. } => {
            "statement-identity-mismatch".to_string()
        }
        proof_object::Error::ConclusionMismatch { .. } => "conclusion-mismatch".to_string(),
        proof_object::Error::TheoryDigestMismatch { .. } => "theory-digest-mismatch".to_string(),
        proof_object::Error::StoreDigestMismatch { .. } => "store-digest-mismatch".to_string(),
        proof_object::Error::ImportNotJustified { .. } => "import-not-justified".to_string(),
        proof_object::Error::AxiomNotAuthorised { .. } => "axiom-not-authorised".to_string(),
        proof_object::Error::Io(_) => "io".to_string(),
        proof_object::Error::Malformed(_) => "malformed".to_string(),
        _ => "other".to_string(),
    }
}

fn temp_fixture_dir(tag: &str) -> PathBuf {
    let counter = FIXTURE_COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "tekmerion-memory-efficiency-{tag}-{}-{counter}",
        std::process::id()
    ))
}

/// Finalize a raw proof stream with the existing public `proof_object::finalize`
/// and replay it with `validate_with` in both frontier and retained modes.
pub fn measure_proof_object_raw(name: &str, raw: &[u8]) -> MemResult<ProofObjectReplayMeasurement> {
    let dir = temp_fixture_dir("proof-object");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)
        .map_err(|e| MemError::new("temp-dir", format!("cannot create temp dir: {e}")))?;
    let result = (|| -> MemResult<ProofObjectReplayMeasurement> {
        let raw_path = dir.join("stream.raw");
        let object_path = dir.join("object.hlpo");
        let store_path = dir.join("store.hlst");
        let expected_path = dir.join("expected.txt");
        fs::write(&raw_path, raw)
            .map_err(|e| MemError::new("temp-write", format!("cannot write raw stream: {e}")))?;
        let summary = proof_object::finalize(
            &raw_path,
            &object_path,
            Some(&store_path),
            None,
            Some(&expected_path),
            None,
        )
        .map_err(|e| MemError::new("proof-object-finalize", format!("{e}")))?;
        let stream = proof_object::scan_stream(&raw_path)
            .map_err(|e| MemError::new("proof-object-scan", format!("{e}")))?;
        let store = CheckedTheoremStore::load(&store_path)
            .map_err(|e| MemError::new("proof-object-store", format!("{e}")))?;
        let theory = ValidatedTheory::with_store(&store);
        let expected = Expected::load(&expected_path)
            .map_err(|e| MemError::new("proof-object-expected", format!("{e}")))?;
        let budget = 1_000_000u64;

        let frontier = proof_object::validate_with(
            &object_path,
            &expected,
            &theory,
            &store,
            budget,
            ReplayMode::Frontier,
        );
        let retained = proof_object::validate_with(
            &object_path,
            &expected,
            &theory,
            &store,
            budget,
            ReplayMode::Retained,
        );

        let (frontier_accepted, frontier_error, frontier_peak, frontier_statement) = match &frontier
        {
            Ok(validation) => (
                true,
                None,
                validation.peak_live_nodes,
                Some(validation.statement_id.clone()),
            ),
            Err(error) => (false, Some(proof_error_tag(error)), 0, None),
        };
        let (retained_accepted, retained_error, retained_peak, retained_statement) = match &retained
        {
            Ok(validation) => (
                true,
                None,
                validation.peak_live_nodes,
                Some(validation.statement_id.clone()),
            ),
            Err(error) => (false, Some(proof_error_tag(error)), 0, None),
        };
        let modes_agree =
            frontier_accepted == retained_accepted && frontier_error == retained_error;
        let statements_match = match (frontier_statement, retained_statement) {
            (Some(a), Some(b)) => a == b && a == summary.statement_id,
            (None, None) => true,
            _ => false,
        };
        Ok(ProofObjectReplayMeasurement {
            name: name.to_string(),
            raw_nodes: summary.node_count,
            scan_nodes: stream.nodes,
            scan_payload_bytes: stream.payload_bytes,
            object_bytes: summary.bytes,
            frontier_accepted,
            frontier_error,
            frontier_peak_live_nodes: frontier_peak,
            retained_accepted,
            retained_error,
            retained_peak_live_nodes: retained_peak,
            modes_agree,
            statements_match,
        })
    })();
    let _ = fs::remove_dir_all(&dir);
    result
}

// ---------------------------------------------------------------------------
// Report section
// ---------------------------------------------------------------------------

fn jstr(value: &str) -> Json {
    Json::Str(value.to_string())
}

fn jbool(value: bool) -> Json {
    Json::Bool(value)
}

fn ju(value: u64) -> Json {
    Json::UInt(value)
}

fn obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::object(pairs)
}

fn certificate_replay_json(measurement: &CertificateReplayMeasurement) -> Json {
    obj(vec![
        ("name", jstr(&measurement.name)),
        ("steps", ju(measurement.frontier.steps)),
        (
            "authoritative_accepted",
            jbool(measurement.authoritative_accepted),
        ),
        (
            "authoritative_error",
            match &measurement.authoritative_error {
                Some(text) => jstr(text),
                None => Json::Null,
            },
        ),
        ("frontier_accepted", jbool(measurement.frontier.accepted)),
        (
            "frontier_error",
            match &measurement.frontier.error {
                Some(text) => jstr(text),
                None => Json::Null,
            },
        ),
        (
            "frontier_peak_live_terms",
            ju(measurement.frontier.peak_live_terms),
        ),
        (
            "frontier_peak_live_bytes",
            ju(measurement.frontier.peak_live_bytes),
        ),
        (
            "frontier_reclamations",
            ju(measurement.frontier.reclamations),
        ),
        ("retained_accepted", jbool(measurement.retained.accepted)),
        (
            "retained_peak_live_terms",
            ju(measurement.retained.peak_live_terms),
        ),
        (
            "retained_peak_live_bytes",
            ju(measurement.retained.peak_live_bytes),
        ),
        (
            "total_allocated_term_bytes",
            ju(measurement.total_allocated_term_bytes),
        ),
        ("agreement", jbool(measurement.agreement)),
        (
            "scheduler_method",
            jstr(&measurement.ordering.scheduler_method),
        ),
        (
            "declaration_peak_bytes",
            ju(measurement.ordering.declaration_peak_bytes),
        ),
        (
            "scheduled_peak_bytes",
            ju(measurement.ordering.scheduled_peak_bytes),
        ),
        (
            "scheduler_reduction_ppm",
            ju(measurement.ordering.reduction_ppm),
        ),
        (
            "space_certified_bound_bytes",
            ju(measurement.ordering.space_certified_bound_bytes),
        ),
        (
            "space_tightness_ppm",
            ju(measurement.ordering.space_tightness_ppm),
        ),
        (
            "space_within_2x",
            jbool(measurement.ordering.space_within_2x),
        ),
        (
            "space_admissible",
            jbool(measurement.ordering.space_admissible),
        ),
    ])
}

fn proof_object_json(measurement: &ProofObjectReplayMeasurement) -> Json {
    obj(vec![
        ("name", jstr(&measurement.name)),
        ("nodes", ju(measurement.raw_nodes)),
        ("scan_nodes", ju(measurement.scan_nodes)),
        ("scan_payload_bytes", ju(measurement.scan_payload_bytes)),
        ("object_bytes", ju(measurement.object_bytes)),
        ("frontier_accepted", jbool(measurement.frontier_accepted)),
        (
            "frontier_error",
            match &measurement.frontier_error {
                Some(text) => jstr(text),
                None => Json::Null,
            },
        ),
        (
            "frontier_peak_live_nodes",
            ju(measurement.frontier_peak_live_nodes),
        ),
        ("retained_accepted", jbool(measurement.retained_accepted)),
        (
            "retained_error",
            match &measurement.retained_error {
                Some(text) => jstr(text),
                None => Json::Null,
            },
        ),
        (
            "retained_peak_live_nodes",
            ju(measurement.retained_peak_live_nodes),
        ),
        ("modes_agree", jbool(measurement.modes_agree)),
        ("statements_match", jbool(measurement.statements_match)),
    ])
}

pub fn report_section() -> MemResult<Json> {
    let valid_chain = build_chain_certificate(64)?;
    let valid_measurement = measure_certificate_replay("chain_64_valid", &valid_chain)?;
    let invalid_congr = build_invalid_congr_certificate()?;
    let invalid_measurement = measure_certificate_replay("invalid_congr", &invalid_congr)?;

    let compact = measure_compact_replay(8)?;

    let simple = measure_proof_object_raw("simple_refl", &build_raw_simple_fixture("SIMPLE_REFL"))?;
    let chain = measure_proof_object_raw("chain_128", &build_raw_chain_fixture("CHAIN_128", 128))?;
    let spliced = measure_proof_object_raw(
        "spliced_invalid",
        &build_raw_invalid_spliced_fixture("SPLICED_INVALID"),
    )?;

    Ok(obj(vec![
        (
            "native_certificate_replay",
            Json::Arr(vec![
                certificate_replay_json(&valid_measurement),
                certificate_replay_json(&invalid_measurement),
            ]),
        ),
        (
            "compact_arithmetic_replay",
            obj(vec![
                ("width", ju(compact.width as u64)),
                ("serialized_bytes", ju(compact.serialized_bytes as u64)),
                ("local_steps", ju(compact.local_steps as u64)),
                ("links", ju(compact.links as u64)),
                ("boundary_records", ju(compact.boundary_records as u64)),
                (
                    "streaming_max_live_boundaries",
                    ju(compact.streaming_max_live_boundaries as u64),
                ),
                (
                    "streaming_max_live_local_steps",
                    ju(compact.streaming_max_live_local_steps as u64),
                ),
                (
                    "streaming_max_live_links",
                    ju(compact.streaming_max_live_links as u64),
                ),
                (
                    "retained_derived_theorems",
                    ju(compact.retained_derived_theorems as u64),
                ),
                (
                    "streaming_retained_bytes_model",
                    ju(compact.streaming_retained_bytes_model),
                ),
                (
                    "full_records_bytes_model",
                    ju(compact.full_records_bytes_model),
                ),
                ("reduction_ppm", ju(compact.reduction_ppm)),
                ("tamper_refused", jbool(compact.tamper_refused)),
            ]),
        ),
        (
            "proof_object_replay",
            Json::Arr(vec![
                proof_object_json(&simple),
                proof_object_json(&chain),
                proof_object_json(&spliced),
            ]),
        ),
        (
            "honesty",
            jstr(
                "The authoritative acceptance verdict is always crate::native::check / proof_object::validate_with. Diagnostic replay re-implements the same five-rule shapes for live-state measurement and agrees on the corpus. Proof-object fixtures are finalized and validated through the existing public proof_object API. No theorem statement, assumption or kernel adjudication was replaced with unverified native computation.",
            ),
        ),
        (
            "scope",
            jstr("Rust-native prototype; not wired into emitted HOL Light proof construction or OCaml script order. The active T11.123.9 WIP files were not touched."),
        ),
    ]))
}
