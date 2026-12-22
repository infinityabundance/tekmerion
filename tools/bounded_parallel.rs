//! Bounded deterministic internal parallelism prototype (T11.116.14).
//!
//! This standalone tool exercises a bounded worker pool with an explicit
//! memory budget over task-local arithmetic/discovery work inside the sealed
//! boundary:
//!
//! * independent modular prime solves for exact sparse linear certificates
//!   (`tools/sparse_linear_cert.rs` included read-only as a child module);
//! * independent connected matrix-block solves;
//! * obstruction-directed incremental candidate evaluations
//!   (`tools/incremental_dsfb.rs` included read-only as a child module);
//! * a deterministic portfolio of candidate strategies (schedules), where each
//!   strategy runs as an independent isolated task.
//!
//! Design constraints enforced by this prototype:
//!
//! * The worker count is bounded by an explicit plan computed from requested
//!   workers, aggregate memory budget, per-worker memory reservation, the
//!   hardware/available-memory safety factor and the decision-0010 16 GiB
//!   ceiling (`MAX_HEAVY_CAP_MB`).  The pool never spawns more than the
//!   planned worker count and never spawns more threads than tasks.
//! * Every task owns its input snapshot and all mutable work state.  Workers
//!   exchange no task knowledge: the only shared state is the task-index
//!   cursor, per-worker active/peak counters and the disjoint output slots.
//! * Results are collected by task index, so completion order cannot change
//!   result order, candidate selection, accepted order, certificate text or
//!   evidence digests.  A deterministic reverse-stagger test hook forces
//!   out-of-order completion to exercise this property.
//! * Every solver output is checked by the committed exact residual/identity
//!   verifier before it is reported; parallel results report the same
//!   certificate and evidence digests as their serial references.
//!
//! No file under `src/**` is modified.  No external crate is used; only the
//! committed `src/tools/arith_derive/exact_int.rs` is included read-only via
//! the existing tools.  No human proof path is read and no HOL Light, kernel,
//! coverage, reserve, soundness or hardware-independent speed claim is made.

#![allow(dead_code)]

#[path = "sparse_linear_cert.rs"]
mod sparse;

#[path = "incremental_dsfb.rs"]
mod dsfb;

use std::cmp::Ordering;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// JSON / filesystem helpers
// ---------------------------------------------------------------------------

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn opt_json_str(value: Option<&str>) -> String {
    match value {
        Some(v) => json_escape(v),
        None => "null".to_string(),
    }
}

fn read_text(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
}

fn peak_rss_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let number = rest.split_whitespace().next()?;
            return number.parse::<u64>().ok();
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Explicit worker/memory plan (bounded, fail-closed)
// ---------------------------------------------------------------------------

pub const MAX_HEAVY_CAP_MB: usize = 16384;
pub const HARD_MAX_WORKERS: usize = 16;
pub const DEFAULT_MEMORY_BUDGET_MB: usize = 4096;
pub const DEFAULT_PER_WORKER_MB: usize = 1024;
pub const DEFAULT_HEAVY_CAP_MB: usize = 4096;

#[derive(Clone, Debug)]
pub struct Plan {
    pub available_mb: usize,
    pub requested_workers: usize,
    pub max_workers: usize,
    pub memory_budget_mb: usize,
    pub per_worker_memory_mb: usize,
    pub heavy_cap_mb: usize,
    pub budget_workers: usize,
    pub memory_safe_workers: usize,
    pub hard_max_workers: usize,
    pub clamped: bool,
}

impl Plan {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"available_mb\":{},\"requested_workers\":{},\"max_workers\":{},\"memory_budget_mb\":{},\"per_worker_memory_mb\":{},\"heavy_cap_mb\":{},\"budget_workers\":{},\"memory_safe_workers\":{},\"hard_max_workers\":{},\"clamped\":{}}}",
            self.available_mb,
            self.requested_workers,
            self.max_workers,
            self.memory_budget_mb,
            self.per_worker_memory_mb,
            self.heavy_cap_mb,
            self.budget_workers,
            self.memory_safe_workers,
            self.hard_max_workers,
            self.clamped
        )
    }
}

fn available_memory_mb() -> Result<usize, String> {
    let text = std::fs::read_to_string("/proc/meminfo")
        .map_err(|error| format!("available-memory-unreadable: {error}"))?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemAvailable:") {
            let kb: usize = rest
                .split_whitespace()
                .next()
                .ok_or_else(|| {
                    "available-memory-unreadable: missing MemAvailable value".to_string()
                })?
                .parse()
                .map_err(|_| "available-memory-unreadable: bad MemAvailable value".to_string())?;
            return Ok(kb / 1024);
        }
    }
    Err("available-memory-unreadable: MemAvailable absent".to_string())
}

/// Bound concurrency from available RAM, an aggregate per-worker memory
/// reservation, an explicit budget, the 16 GiB ceiling and a hard worker cap.
/// Refuses rather than clamping past the budget or available-memory safety
/// factor; a requested worker count below the computed limit is honored.
pub fn compute_worker_plan(
    available_mb: usize,
    requested_workers: usize,
    memory_budget_mb: usize,
    per_worker_memory_mb: usize,
    heavy_cap_mb: usize,
    hard_max_workers: usize,
) -> Result<Plan, String> {
    if requested_workers == 0 {
        return Err("bad-requested-workers:0".to_string());
    }
    if memory_budget_mb == 0
        || per_worker_memory_mb == 0
        || heavy_cap_mb == 0
        || hard_max_workers == 0
    {
        return Err("bad-plan-parameter:zero".to_string());
    }
    if memory_budget_mb > MAX_HEAVY_CAP_MB {
        return Err(format!(
            "over-16G-cap: memory_budget_mb={memory_budget_mb} exceeds {MAX_HEAVY_CAP_MB}"
        ));
    }
    if heavy_cap_mb > MAX_HEAVY_CAP_MB {
        return Err(format!(
            "over-16G-cap: heavy_cap_mb={heavy_cap_mb} exceeds {MAX_HEAVY_CAP_MB}"
        ));
    }
    if per_worker_memory_mb > memory_budget_mb {
        return Err(format!(
            "per-worker-exceeds-budget: per_worker={per_worker_memory_mb} budget={memory_budget_mb}"
        ));
    }
    let required_mb = heavy_cap_mb.max(memory_budget_mb).saturating_mul(3);
    if available_mb < required_mb {
        return Err(format!(
            "insufficient-available-memory: available_mb={available_mb} required_mb={required_mb} (3x safety factor)"
        ));
    }
    let budget_workers = memory_budget_mb / per_worker_memory_mb;
    if budget_workers == 0 {
        return Err("worker-budget-zero".to_string());
    }
    let memory_safe_workers = available_mb / (3 * per_worker_memory_mb);
    if memory_safe_workers == 0 {
        return Err("memory-safe-workers-zero".to_string());
    }
    let limit = hard_max_workers
        .min(budget_workers)
        .min(memory_safe_workers);
    if limit == 0 {
        return Err("worker-limit-zero".to_string());
    }
    let (max_workers, clamped) = if requested_workers > limit {
        (limit, true)
    } else {
        (requested_workers, false)
    };
    Ok(Plan {
        available_mb,
        requested_workers,
        max_workers,
        memory_budget_mb,
        per_worker_memory_mb,
        heavy_cap_mb,
        budget_workers,
        memory_safe_workers,
        hard_max_workers,
        clamped,
    })
}

// ---------------------------------------------------------------------------
// Bounded deterministic worker pool
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub enum Stagger {
    None,
    /// Sleep `(tasks - 1 - index) * micros` before running a task so that
    /// higher-index tasks tend to complete first.  Completion order is not
    /// forced; production output keeps the natural worker schedule.
    ReverseMicros(u64),
    /// Test-only deterministic reverse scheduling: in addition to the same
    /// delays, tasks are claimed from the highest index down and publications
    /// are ordered strictly highest-to-lowest.  Used only by the built-in
    /// selftest and the explicit `--stagger-test` CLI test hook so that
    /// production scheduling/output is not changed by the test harness.
    TestReverseMicros(u64),
}

#[derive(Clone, Debug)]
pub struct PoolSummary {
    pub tasks: usize,
    pub spawned_workers: usize,
    pub max_active: usize,
    pub reserved_worker_memory_mb: usize,
    pub memory_budget_mb: usize,
    pub completion_order: Vec<usize>,
}

impl PoolSummary {
    pub fn empty(plan: &Plan) -> PoolSummary {
        PoolSummary {
            tasks: 0,
            spawned_workers: 0,
            max_active: 0,
            reserved_worker_memory_mb: 0,
            memory_budget_mb: plan.memory_budget_mb,
            completion_order: Vec::new(),
        }
    }

    pub fn to_json(&self) -> String {
        let order = self
            .completion_order
            .iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{{\"tasks\":{},\"spawned_workers\":{},\"max_active\":{},\"reserved_worker_memory_mb\":{},\"memory_budget_mb\":{},\"completion_order\":[{}]}}",
            self.tasks,
            self.spawned_workers,
            self.max_active,
            self.reserved_worker_memory_mb,
            self.memory_budget_mb,
            order
        )
    }
}

pub struct PoolRun<O> {
    pub results: Vec<O>,
    pub summary: PoolSummary,
}

/// Run `tasks` through a scoped worker pool bounded by `plan.max_workers`.
///
/// Each task input is owned and moved into exactly one worker invocation; the
/// closure builds all mutable state locally.  Outputs are written into
/// disjoint slots and returned in task-index order regardless of completion
/// order.  When `max_workers == 1` or there is at most one task, work runs
/// inline without spawning threads.
pub fn run_pool<I, O, F>(
    tasks: Vec<I>,
    plan: &Plan,
    stagger: Stagger,
    f: F,
) -> Result<PoolRun<O>, String>
where
    I: Send,
    O: Send,
    F: Fn(usize, I) -> O + Sync,
{
    if plan.max_workers == 0 {
        return Err("worker-limit-zero".to_string());
    }
    if plan.max_workers.saturating_mul(plan.per_worker_memory_mb) > plan.memory_budget_mb {
        return Err(format!(
            "memory-budget-exceeded: {} workers x {} MB > {} MB",
            plan.max_workers, plan.per_worker_memory_mb, plan.memory_budget_mb
        ));
    }
    let n = tasks.len();
    if n == 0 {
        return Ok(PoolRun {
            results: Vec::new(),
            summary: PoolSummary::empty(plan),
        });
    }
    let serial = plan.max_workers <= 1 || n == 1;
    let spawned_workers = if serial { 0 } else { plan.max_workers.min(n) };
    let reserved_worker_memory_mb = if serial {
        plan.per_worker_memory_mb
    } else {
        spawned_workers.saturating_mul(plan.per_worker_memory_mb)
    };
    if reserved_worker_memory_mb > plan.memory_budget_mb {
        return Err(format!(
            "memory-budget-exceeded: reserved {reserved_worker_memory_mb} MB > {} MB",
            plan.memory_budget_mb
        ));
    }

    let items: Mutex<Vec<Option<I>>> = Mutex::new(tasks.into_iter().map(Some).collect());
    let results: Mutex<Vec<Option<O>>> = Mutex::new((0..n).map(|_| None).collect());
    let completion: Mutex<Vec<usize>> = Mutex::new(Vec::with_capacity(n));
    let cursor = AtomicUsize::new(0);
    let active = AtomicUsize::new(0);
    let max_active = AtomicUsize::new(0);
    let reverse_stagger = matches!(stagger, Stagger::TestReverseMicros(_));
    let next_complete = AtomicUsize::new(n.saturating_sub(1));
    let claimed = AtomicUsize::new(0);

    let delay_for = |index: usize| -> u64 {
        match stagger {
            Stagger::None => 0,
            Stagger::ReverseMicros(micros) | Stagger::TestReverseMicros(micros) => {
                (n - 1 - index) as u64 * micros
            }
        }
    };

    if serial {
        for index in 0..n {
            let delay = delay_for(index);
            if delay > 0 {
                std::thread::sleep(Duration::from_micros(delay));
            }
            let input = items
                .lock()
                .map_err(|_| "pool-mutex-poisoned".to_string())?
                .get_mut(index)
                .and_then(|slot| slot.take())
                .ok_or_else(|| "pool-task-missing".to_string())?;
            active.fetch_add(1, AtomicOrdering::SeqCst);
            max_active.fetch_max(1, AtomicOrdering::SeqCst);
            let output = f(index, input);
            results
                .lock()
                .map_err(|_| "pool-mutex-poisoned".to_string())?[index] = Some(output);
            completion
                .lock()
                .map_err(|_| "pool-mutex-poisoned".to_string())?
                .push(index);
            active.fetch_sub(1, AtomicOrdering::SeqCst);
        }
    } else {
        std::thread::scope(|scope| {
            for _ in 0..spawned_workers {
                scope.spawn(|| loop {
                    let raw_index = cursor.fetch_add(1, AtomicOrdering::Relaxed);
                    if raw_index >= n {
                        break;
                    }
                    let index = if reverse_stagger {
                        n - 1 - raw_index
                    } else {
                        raw_index
                    };
                    let input = {
                        let mut guard = match items.lock() {
                            Ok(guard) => guard,
                            Err(_) => return,
                        };
                        match guard.get_mut(index).and_then(|slot| slot.take()) {
                            Some(input) => input,
                            None => return,
                        }
                    };
                    let now_active = active.fetch_add(1, AtomicOrdering::SeqCst) + 1;
                    max_active.fetch_max(now_active, AtomicOrdering::SeqCst);
                    if reverse_stagger {
                        // Test-only deterministic hook: wait until every planned
                        // worker holds its first task before any task proceeds.
                        // This makes max_active deterministic under host load
                        // without changing production (ReverseMicros) scheduling.
                        claimed.fetch_add(1, AtomicOrdering::SeqCst);
                        while claimed.load(AtomicOrdering::SeqCst) < spawned_workers {
                            std::thread::yield_now();
                        }
                    }
                    let delay = delay_for(index);
                    if delay > 0 {
                        std::thread::sleep(Duration::from_micros(delay));
                    }
                    let output = f(index, input);
                    if let Ok(mut guard) = results.lock() {
                        guard[index] = Some(output);
                    }
                    if reverse_stagger {
                        while next_complete.load(AtomicOrdering::SeqCst) != index {
                            std::thread::yield_now();
                        }
                    }
                    if let Ok(mut guard) = completion.lock() {
                        guard.push(index);
                    }
                    if reverse_stagger && index > 0 {
                        next_complete.store(index - 1, AtomicOrdering::SeqCst);
                    }
                    active.fetch_sub(1, AtomicOrdering::SeqCst);
                });
            }
        });
    }

    let mut results_vec = results
        .lock()
        .map_err(|_| "pool-mutex-poisoned".to_string())?
        .iter_mut()
        .map(|slot| slot.take())
        .collect::<Vec<_>>();
    if results_vec.iter().any(|slot| slot.is_none()) {
        return Err("pool-task-result-missing".to_string());
    }
    let final_results = results_vec
        .drain(..)
        .map(|slot| slot.expect("checked nonempty"))
        .collect::<Vec<O>>();
    let completion_order = completion
        .lock()
        .map_err(|_| "pool-mutex-poisoned".to_string())?
        .clone();
    Ok(PoolRun {
        results: final_results,
        summary: PoolSummary {
            tasks: n,
            spawned_workers,
            max_active: max_active.load(AtomicOrdering::SeqCst),
            reserved_worker_memory_mb,
            memory_budget_mb: plan.memory_budget_mb,
            completion_order,
        },
    })
}

fn merge_pool_summaries(plan: &Plan, summaries: &[PoolSummary]) -> PoolSummary {
    let mut out = PoolSummary::empty(plan);
    for summary in summaries {
        out.tasks += summary.tasks;
        out.spawned_workers = out.spawned_workers.max(summary.spawned_workers);
        out.max_active = out.max_active.max(summary.max_active);
        out.reserved_worker_memory_mb = out
            .reserved_worker_memory_mb
            .max(summary.reserved_worker_memory_mb);
        if !summary.completion_order.is_empty() {
            out.completion_order = summary.completion_order.clone();
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Exact small-modulus helpers for the parallel modular path
// ---------------------------------------------------------------------------

fn mod_sub(a: u64, b: u64, p: u64) -> u64 {
    if a >= b {
        a - b
    } else {
        a + p - b
    }
}

fn mod_mul(a: u64, b: u64, p: u64) -> u64 {
    ((a as u128 * b as u128) % p as u128) as u64
}

fn mod_pow(mut base: u64, mut exp: u64, p: u64) -> u64 {
    let mut out = 1u64;
    base %= p;
    while exp > 0 {
        if exp & 1 == 1 {
            out = mod_mul(out, base, p);
        }
        base = mod_mul(base, base, p);
        exp >>= 1;
    }
    out
}

fn mod_inv(a: u64, p: u64) -> Option<u64> {
    if a == 0 {
        return None;
    }
    Some(mod_pow(a, p - 2, p))
}

fn exact_mod_u64(value: &sparse::ExactInt, p: u64) -> u64 {
    if value.is_zero() {
        return 0;
    }
    let text = value.to_string();
    let bytes = text.as_bytes();
    let start = if bytes.first() == Some(&b'-') { 1 } else { 0 };
    let mut acc = 0u64;
    for &byte in &bytes[start..] {
        let digit = (byte - b'0') as u64;
        acc = ((acc as u128 * 10 + digit as u128) % p as u128) as u64;
    }
    if value.is_negative() && acc != 0 {
        p - acc
    } else {
        acc
    }
}

// ---------------------------------------------------------------------------
// Sparse linear certificate workloads
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct SparseOutcome {
    pub digest: String,
    pub evidence_digest: String,
    pub certificate_text: String,
    pub scale: String,
    pub nonzero_coeffs: usize,
    pub blocks: usize,
    pub primes_used: usize,
    pub primes_evaluated: usize,
    pub windows: usize,
    pub fallback_used: bool,
    pub pool: PoolSummary,
}

fn digest_from_cert_text(text: &str) -> Result<(String, String), String> {
    let marker = "digest=sha256:";
    let pos = text
        .rfind(marker)
        .ok_or_else(|| "certificate has no digest line".to_string())?;
    let digest = text[pos + marker.len()..].trim_end().to_string();
    let payload = text[..pos].to_string();
    if digest.len() != 64 || !digest.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("malformed certificate digest {digest:?}"));
    }
    Ok((payload, digest))
}

fn sparse_evidence_digest(certificate_text: &str) -> String {
    let mut canonical = String::from("tekmerion.bounded-parallel.sparse-evidence/v1\n");
    canonical.push_str(certificate_text);
    sparse::sha256_hex(canonical.as_bytes())
}

fn sparse_outcome_from_lambda(
    system: &sparse::System,
    lambda: &[sparse::Rational],
    primes_used: usize,
    primes_evaluated: usize,
    windows: usize,
    fallback_used: bool,
    pool: PoolSummary,
) -> Result<SparseOutcome, String> {
    let scaled = sparse::rational_to_scaled(&system.matrix, lambda)
        .map_err(|refusal| refusal.to_string())?;
    let _ =
        sparse::verify_forms_identity(&system.target, &system.facts, &scaled.scale, &scaled.coeffs)
            .map_err(|refusal| refusal.to_string())?;
    let text =
        sparse::certificate_text(&system.target, &system.facts, &scaled.scale, &scaled.coeffs);
    let (_payload, digest) = digest_from_cert_text(&text)?;
    let evidence_digest = sparse_evidence_digest(&text);
    let blocks = sparse::connected_blocks_pub(&system.matrix).len();
    Ok(SparseOutcome {
        digest,
        evidence_digest,
        certificate_text: text,
        scale: scaled.scale.to_string(),
        nonzero_coeffs: scaled.nonzero_coeffs,
        blocks,
        primes_used,
        primes_evaluated,
        windows,
        fallback_used,
        pool,
    })
}

pub fn sparse_serial_outcome(
    system: &sparse::System,
    algorithm: sparse::Algorithm,
    limits: sparse::Limits,
    plan: &Plan,
) -> Result<SparseOutcome, String> {
    let (solution, stats) = sparse::solve_system(system, algorithm, false, limits)
        .map_err(|refusal| refusal.to_string())?;
    let _ = sparse::verify_forms_identity(
        &system.target,
        &system.facts,
        &solution.scale,
        &solution.coeffs,
    )
    .map_err(|refusal| refusal.to_string())?;
    let text = sparse::certificate_text(
        &system.target,
        &system.facts,
        &solution.scale,
        &solution.coeffs,
    );
    let (_payload, digest) = digest_from_cert_text(&text)?;
    let evidence_digest = sparse_evidence_digest(&text);
    Ok(SparseOutcome {
        digest,
        evidence_digest,
        certificate_text: text,
        scale: solution.scale.to_string(),
        nonzero_coeffs: solution.nonzero_coeffs,
        blocks: stats.blocks,
        primes_used: stats.primes_used,
        primes_evaluated: stats.primes_used,
        windows: 0,
        fallback_used: stats.fallback_used,
        pool: PoolSummary::empty(plan),
    })
}

enum ModularWindowOutcome {
    Solved {
        lambda: Vec<sparse::Rational>,
        primes_used: usize,
        primes_evaluated: usize,
        windows: usize,
        pool: PoolSummary,
    },
    NeedExact {
        detail: String,
        primes_evaluated: usize,
        windows: usize,
        pool: PoolSummary,
    },
    Exhausted {
        detail: String,
        primes_evaluated: usize,
        windows: usize,
        pool: PoolSummary,
    },
}

fn solve_modular_windowed(
    matrix: &sparse::MatrixSystem,
    limits: sparse::Limits,
    plan: &Plan,
    stagger: Stagger,
) -> Result<ModularWindowOutcome, String> {
    let cols_count = matrix.cols;
    let rows_count = matrix.rows;
    if cols_count == 0 {
        return Ok(ModularWindowOutcome::Solved {
            lambda: Vec::new(),
            primes_used: 0,
            primes_evaluated: 0,
            windows: 0,
            pool: PoolSummary::empty(plan),
        });
    }
    if rows_count == 0 {
        return Ok(ModularWindowOutcome::Solved {
            lambda: vec![sparse::Rational::zero(); cols_count],
            primes_used: 0,
            primes_evaluated: 0,
            windows: 0,
            pool: PoolSummary::empty(plan),
        });
    }
    let primes = sparse::primes_61();
    let max_primes = limits.max_primes.min(primes.len());
    let mut residues = vec![sparse::ExactInt::zero(); cols_count];
    let mut modulus = sparse::ExactInt::one();
    let mut primes_used = 0usize;
    let mut primes_evaluated = 0usize;
    let mut windows = 0usize;
    let mut bad_or_degenerate = 0usize;
    let mut summaries: Vec<PoolSummary> = Vec::new();
    let window_size = plan.max_workers.max(1);
    let mut next = 0usize;
    while next < max_primes {
        let window_end = (next + window_size).min(max_primes);
        let tasks: Vec<(usize, u64, sparse::MatrixSystem)> = (next..window_end)
            .map(|index| (index, primes[index], matrix.clone()))
            .collect();
        windows += 1;
        let run = run_pool(tasks, plan, stagger, |_task, (index, p, owned_matrix)| {
            let outcome = sparse::modular_solve_prime_task(&owned_matrix, p, limits)
                .map_err(|refusal| refusal.to_string());
            (index, p, outcome)
        })?;
        primes_evaluated += run.summary.tasks;
        summaries.push(run.summary);
        for (_index, p, outcome) in run.results {
            let prime_result = match outcome {
                Ok(value) => value,
                Err(detail) => return Err(format!("parallel modular task failed: {detail}")),
            };
            let solution = match prime_result {
                sparse::PrimeSolve::Solved(solution) => solution,
                sparse::PrimeSolve::BadPrime => continue,
                sparse::PrimeSolve::RankDeficient | sparse::PrimeSolve::Inconsistent => {
                    bad_or_degenerate += 1;
                    if bad_or_degenerate >= 3 {
                        return Ok(ModularWindowOutcome::NeedExact {
                            detail: "rank deficient or inconsistent modulo three primes"
                                .to_string(),
                            primes_evaluated,
                            windows,
                            pool: merge_pool_summaries(plan, &summaries),
                        });
                    }
                    continue;
                }
            };
            let p_exact = sparse::ExactInt::from_u128(p as u128);
            let m_mod = exact_mod_u64(&modulus, p);
            let Some(inv_m) = mod_inv(m_mod, p) else {
                continue;
            };
            for j in 0..cols_count {
                let x_mod = exact_mod_u64(&residues[j], p);
                let difference = mod_sub(solution[j], x_mod, p);
                let t = mod_mul(difference, inv_m, p);
                let add = modulus.mul(&sparse::ExactInt::from_u128(t as u128));
                residues[j] = residues[j].add(&add);
            }
            modulus = modulus.mul(&p_exact);
            primes_used += 1;

            let integer_candidate: Vec<sparse::Rational> = residues
                .iter()
                .map(|r| {
                    sparse::Rational::from_exact_int(sparse::signed_representative_pub(r, &modulus))
                })
                .collect();
            if sparse::candidate_is_exact_pub(matrix, &integer_candidate) {
                return Ok(ModularWindowOutcome::Solved {
                    lambda: integer_candidate,
                    primes_used,
                    primes_evaluated,
                    windows,
                    pool: merge_pool_summaries(plan, &summaries),
                });
            }
            let half_modulus = modulus
                .div_floor(&sparse::ExactInt::from_i64(2))
                .ok_or_else(|| "modulus halving failed".to_string())?;
            let bound = sparse::isqrt_floor_pub(&half_modulus);
            if !bound.is_zero() {
                let mut rational_candidate = Vec::with_capacity(cols_count);
                let mut all_ok = true;
                for residue in &residues {
                    match sparse::rational_reconstruct_pub(residue, &modulus, &bound) {
                        Some(value) => rational_candidate.push(value),
                        None => {
                            all_ok = false;
                            break;
                        }
                    }
                }
                if all_ok && sparse::candidate_is_exact_pub(matrix, &rational_candidate) {
                    return Ok(ModularWindowOutcome::Solved {
                        lambda: rational_candidate,
                        primes_used,
                        primes_evaluated,
                        windows,
                        pool: merge_pool_summaries(plan, &summaries),
                    });
                }
            }
        }
        next = window_end;
    }
    Ok(ModularWindowOutcome::Exhausted {
        detail: format!(
            "no exact candidate verified after {primes_used} primes (max_primes={max_primes})"
        ),
        primes_evaluated,
        windows,
        pool: merge_pool_summaries(plan, &summaries),
    })
}

pub fn sparse_modular_parallel_outcome(
    system: &sparse::System,
    limits: sparse::Limits,
    plan: &Plan,
    stagger: Stagger,
) -> Result<SparseOutcome, String> {
    match solve_modular_windowed(&system.matrix, limits, plan, stagger)? {
        ModularWindowOutcome::Solved {
            lambda,
            primes_used,
            primes_evaluated,
            windows,
            pool,
        } => sparse_outcome_from_lambda(
            system,
            &lambda,
            primes_used,
            primes_evaluated,
            windows,
            false,
            pool,
        ),
        ModularWindowOutcome::NeedExact { detail, .. } => {
            let mut outcome =
                sparse_serial_outcome(system, sparse::Algorithm::Markowitz, limits, plan)?;
            outcome.fallback_used = true;
            outcome.evidence_digest = {
                let mut canonical = String::from("tekmerion.bounded-parallel.sparse-evidence/v1\n");
                canonical.push_str(&outcome.certificate_text);
                sparse::sha256_hex(canonical.as_bytes())
            };
            let _ = detail;
            Ok(outcome)
        }
        ModularWindowOutcome::Exhausted { detail, .. } => {
            Err(format!("modular-parallel exhausted: {detail}"))
        }
    }
}

pub fn sparse_blocks_parallel_outcome(
    system: &sparse::System,
    algorithm: sparse::Algorithm,
    limits: sparse::Limits,
    plan: &Plan,
    stagger: Stagger,
) -> Result<SparseOutcome, String> {
    let matrix = &system.matrix;
    if matrix.rows != matrix.row_entries.len() || matrix.rows != matrix.rhs.len() {
        return Err("dimension_mismatch: matrix shape is inconsistent".to_string());
    }
    if matrix
        .row_entries
        .iter()
        .any(|row| row.keys().any(|&c| c >= matrix.cols))
    {
        return Err("dimension_mismatch: sparse row references an out-of-range column".to_string());
    }
    let blocks = sparse::connected_blocks_pub(matrix);
    let mut tasks: Vec<(usize, Vec<usize>, sparse::MatrixSystem)> = Vec::new();
    for (block_index, (block_rows, block_cols)) in blocks.iter().enumerate() {
        if block_cols.is_empty() {
            for &row_index in block_rows {
                if !matrix.rhs[row_index].is_zero() {
                    return Err(format!(
                        "inconsistent: zero row block contains nonzero rhs at row {row_index}"
                    ));
                }
            }
            continue;
        }
        if block_rows.is_empty() {
            continue;
        }
        let sub = sparse::submatrix_pub(matrix, block_rows, block_cols);
        tasks.push((block_index, block_cols.clone(), sub));
    }
    let run = run_pool(tasks, plan, stagger, |_task, (_bi, block_cols, sub)| {
        let mut stats = sparse::SolveStats::default();
        let solution = sparse::solve_core_with_algorithm_pub(&sub, algorithm, limits, &mut stats)
            .map_err(|refusal| refusal.to_string())?;
        Ok::<(Vec<usize>, Vec<sparse::Rational>), String>((block_cols, solution))
    })?;
    let mut lambda = vec![sparse::Rational::zero(); matrix.cols];
    for result in run.results {
        let (block_cols, solution) = result?;
        for (local, &global_col) in block_cols.iter().enumerate() {
            lambda[global_col] = solution[local].clone();
        }
    }
    sparse_outcome_from_lambda(system, &lambda, 0, 0, 0, false, run.summary)
}

// ---------------------------------------------------------------------------
// Incremental DSFB workloads (parallel candidate evaluation and strategies)
// ---------------------------------------------------------------------------

fn row_dot_parallel(a: &dsfb::Row, b: &dsfb::Row) -> (dsfb::Rational, u64) {
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut total = dsfb::Rational::zero();
    for (col, value) in small {
        if let Some(other) = large.get(col) {
            total = total.add(&value.mul(other));
        }
    }
    (total, small.len() as u64)
}

fn cmp_rat(a: &dsfb::Rational, b: &dsfb::Rational) -> Ordering {
    let lhs = a.numerator().mul(b.denominator());
    let rhs = b.numerator().mul(a.denominator());
    lhs.cmp(&rhs)
}

fn abs_rat(value: &dsfb::Rational) -> dsfb::Rational {
    if value.numerator().is_negative() {
        value.neg()
    } else {
        value.clone()
    }
}

fn cmp_abs_ratio(a: &dsfb::Rational, a_weight: u64, b: &dsfb::Rational, b_weight: u64) -> Ordering {
    let other_weight = dsfb::Rational::from_i64(b_weight as i64)
        .numerator()
        .clone();
    let self_weight = dsfb::Rational::from_i64(a_weight as i64)
        .numerator()
        .clone();
    let lhs = a.numerator().abs().mul(&other_weight);
    let rhs = b.numerator().abs().mul(&self_weight);
    let left = lhs.mul(b.denominator());
    let right = rhs.mul(a.denominator());
    left.cmp(&right)
}

#[derive(Clone, Debug)]
pub struct IncrementalOutcome {
    pub run: dsfb::RunResult,
    pub digest: Option<String>,
    pub evidence_digest: String,
    pub pool: PoolSummary,
    pub step_summaries: Vec<PoolSummary>,
}

fn incremental_evidence(run: &dsfb::RunResult) -> String {
    let mut canonical = String::from("tekmerion.bounded-parallel.incremental-evidence/v1\n");
    if let Some(cert) = &run.certificate {
        canonical.push_str(&format!(
            "certificate_digest={}\nscale={}\nnonzero_coeffs={}\nfacts={}\n",
            cert.digest,
            cert.scale,
            cert.nonzero_coeffs,
            cert.facts.len()
        ));
    } else {
        canonical.push_str("certificate=null\n");
    }
    canonical.push_str(&format!(
        "accepted={:?}\nrejected_irrelevant={}\nfinal_rank={}\nfinal_nullspace_dim={}\nwitness_checked={}\nops_total_terms={}\nops_row_reductions={}\nops_dot_terms={}\nops_candidate_scores={}\nops_candidates_accepted={}\nops_candidates_rejected_irrelevant={}\nops_exact_verifications={}\nrefusal={}\n",
        run.accepted,
        run.rejected_irrelevant,
        run.final_rank,
        run.final_nullspace_dim,
        run.witness_checked,
        run.ops.total_terms(),
        run.ops.row_reductions,
        run.ops.dot_terms,
        run.ops.candidate_scores,
        run.ops.candidates_accepted,
        run.ops.candidates_rejected_irrelevant,
        run.ops.exact_verifications,
        match &run.refusal {
            Some(refusal) => refusal.to_string(),
            None => "none".to_string(),
        }
    ));
    for step in &run.steps {
        canonical.push_str(&format!(
            "step={} witness={} witness_lead={} selected={:?} selected_cost={} selected_dot={} rank_after={} nullspace_after={} in_span_after={} evaluations=[",
            step.step,
            step.witness,
            step.witness_lead,
            step.selected,
            step.selected_cost,
            step.selected_dot.canonical_token(),
            step.rank_after,
            step.nullspace_dim_after,
            step.target_in_span_after
        ));
        for eval in &step.evaluations {
            canonical.push_str(&format!(
                "c{}:cost={}:dot={}:outcome={};",
                eval.candidate,
                eval.cost,
                eval.dot.canonical_token(),
                eval.outcome
            ));
        }
        canonical.push_str("]\n");
    }
    dsfb::sha256_hex(canonical.as_bytes())
}

fn finalise_incremental_certificate(
    universe: &dsfb::Universe,
    base: &dsfb::ParsedBase,
    target_row: &dsfb::Row,
    state: &mut dsfb::IncrementalState,
    accepted_forms: &[dsfb::Form],
) -> Result<dsfb::CertificateResult, dsfb::Refusal> {
    let lambda = state.extract_lambda(target_row)?;
    let (scale, coeffs) = dsfb::rational_lambda_to_scaled(&lambda)?;
    let mut facts = base.facts.clone();
    facts.extend(accepted_forms.iter().cloned());
    if facts.len() != state.original_rows.len() || coeffs.len() != facts.len() {
        return Err(dsfb::Refusal::DimensionMismatch {
            expected_rows: facts.len(),
            expected_cols: 1,
            actual_rows: coeffs.len(),
            actual_cols: 1,
            detail: "final forms, original rows and coefficients disagree".to_string(),
        });
    }
    let rebuilt_rows: Vec<dsfb::Row> = facts
        .iter()
        .map(|fact| universe.row_of_form(fact))
        .collect();
    if rebuilt_rows != state.original_rows {
        return Err(dsfb::Refusal::VerificationFailed {
            detail: "incremental original rows differ from the original full system forms"
                .to_string(),
        });
    }
    let forms_terms_checked = dsfb::verify_forms_identity(&base.target, &facts, &scale, &coeffs)?;
    let residual_rows =
        dsfb::verify_matrix_residual(universe.cols, &rebuilt_rows, target_row, &scale, &coeffs)?;
    state.ops.exact_verifications += 1;
    let text = dsfb::certificate_text(&base.target, &facts, &scale, &coeffs);
    let (_payload, digest) = digest_from_cert_text(&text)
        .map_err(|detail| dsfb::Refusal::VerificationFailed { detail })?;
    let payload_bytes =
        text.rfind("digest=sha256:")
            .ok_or_else(|| dsfb::Refusal::VerificationFailed {
                detail: "certificate text missing digest".to_string(),
            })?;
    let nonzero_coeffs = coeffs.iter().filter(|value| !value.is_zero()).count();
    Ok(dsfb::CertificateResult {
        scale,
        coeffs,
        nonzero_coeffs,
        digest,
        payload_bytes,
        text,
        residual_rows,
        facts,
        forms_terms_checked,
    })
}

pub fn run_incremental_parallel(
    base_text: &str,
    candidate_text: &str,
    schedule: dsfb::Schedule,
    max_steps: usize,
    mode: dsfb::EngineMode,
    plan: &Plan,
    stagger: Stagger,
) -> Result<IncrementalOutcome, String> {
    let prepared = dsfb::prepare(base_text, candidate_text).map_err(|r| r.to_string())?;
    let universe = prepared.universe;
    let base = prepared.base;
    let candidates = prepared.candidates;
    let target_row = universe.row_of_form(&base.target);
    let candidate_rows: Vec<dsfb::Row> = candidates
        .iter()
        .map(|candidate| universe.row_of_form(&candidate.form))
        .collect();
    let mut state = dsfb::IncrementalState::empty(universe.cols, &target_row);
    for fact in &base.facts {
        state.add_original_row(universe.row_of_form(fact));
    }
    let initial_rank = state.rank();
    let initial_nullspace_dim = state.nullspace_dim();
    let initial_in_span = state.target_in_span();
    let mut remaining: std::collections::BTreeSet<usize> = (0..candidates.len()).collect();
    let mut accepted: Vec<usize> = Vec::new();
    let mut accepted_forms: Vec<dsfb::Form> = Vec::new();
    let mut steps: Vec<dsfb::StepRecord> = Vec::new();
    let mut rejected_irrelevant = 0u64;
    let mut witness_checked = 0u64;
    let mut refusal: Option<dsfb::Refusal> = None;
    let mut certificate: Option<dsfb::CertificateResult> = None;
    let mut full_rebuild_ops = dsfb::Ops::default();
    let mut step_summaries: Vec<PoolSummary> = Vec::new();

    loop {
        if state.target_in_span() {
            break;
        }
        if steps.len() >= max_steps {
            let witness = state
                .obstruction_witness()
                .map(|w| w.render(&universe))
                .unwrap_or_else(|| "none".to_string());
            refusal = Some(dsfb::Refusal::Exhausted {
                stage: "step_limit".to_string(),
                detail: format!("max steps {max_steps} reached; {witness}"),
            });
            break;
        }
        let Some(witness) = state.obstruction_witness() else {
            refusal = Some(dsfb::Refusal::VerificationFailed {
                detail: "target out of span but no obstruction witness exists".to_string(),
            });
            break;
        };
        if !witness.satisfies(&state.original_rows, &target_row) {
            refusal = Some(dsfb::Refusal::VerificationFailed {
                detail: "obstruction witness failed exact A v = 0, e^T v = 1 check".to_string(),
            });
            break;
        }
        witness_checked += 1;
        state.ops.witness_checks += 1;
        let witness_text = witness.render(&universe);

        let remaining_indices: Vec<usize> = remaining.iter().cloned().collect();
        let task_meta: Vec<(usize, u64)> = remaining_indices
            .iter()
            .map(|&candidate_index| (candidate_index, candidates[candidate_index].cost))
            .collect();
        let tasks: Vec<(usize, u64, dsfb::Row, dsfb::Row)> = remaining_indices
            .iter()
            .map(|&candidate_index| {
                (
                    candidate_index,
                    candidates[candidate_index].cost,
                    candidate_rows[candidate_index].clone(),
                    witness.vector.clone(),
                )
            })
            .collect();
        let run = run_pool(
            tasks,
            plan,
            stagger,
            |_task, (_idx, _cost, row, witness_vector)| row_dot_parallel(&row, &witness_vector),
        )?;
        step_summaries.push(run.summary.clone());

        let mut evaluations = Vec::new();
        let mut relevant: Vec<(usize, dsfb::Rational)> = Vec::new();
        for ((candidate_index, cost), (dot, work)) in
            task_meta.into_iter().zip(run.results.into_iter())
        {
            state.ops.candidate_scores += 1;
            state.ops.dot_terms += work;
            if dot.is_zero() {
                rejected_irrelevant += 1;
                state.ops.candidates_rejected_irrelevant += 1;
                evaluations.push(dsfb::CandidateEval {
                    candidate: candidate_index,
                    cost,
                    dot,
                    outcome: "irrelevant".to_string(),
                });
            } else {
                evaluations.push(dsfb::CandidateEval {
                    candidate: candidate_index,
                    cost,
                    dot: dot.clone(),
                    outcome: "relevant".to_string(),
                });
                relevant.push((candidate_index, dot));
            }
        }
        if relevant.is_empty() {
            let detail = "target is outside the exact span of the current facts and no remaining candidate has r^T v != 0".to_string();
            refusal = Some(dsfb::Refusal::Inconsistent {
                detail,
                witness: witness_text,
            });
            steps.push(dsfb::StepRecord {
                step: steps.len(),
                witness: witness.render(&universe),
                witness_lead: witness.lead,
                evaluations,
                selected: None,
                selected_cost: 0,
                selected_dot: dsfb::Rational::zero(),
                rank_after: state.rank(),
                nullspace_dim_after: state.nullspace_dim(),
                target_in_span_after: state.target_in_span(),
            });
            break;
        }
        let selected = match schedule {
            dsfb::Schedule::Input => relevant
                .iter()
                .min_by_key(|(index, _)| *index)
                .map(|(index, dot)| (*index, dot.clone()))
                .expect("relevant nonempty"),
            dsfb::Schedule::Cost => relevant
                .iter()
                .min_by(|(a, adot), (b, bdot)| {
                    let ca = candidates[*a].cost;
                    let cb = candidates[*b].cost;
                    ca.cmp(&cb)
                        .then_with(|| cmp_rat(&abs_rat(bdot), &abs_rat(adot)))
                        .then_with(|| a.cmp(b))
                })
                .map(|(index, dot)| (*index, dot.clone()))
                .expect("relevant nonempty"),
            dsfb::Schedule::Effect => relevant
                .iter()
                .min_by(|(a, adot), (b, bdot)| {
                    cmp_rat(&abs_rat(bdot), &abs_rat(adot))
                        .then_with(|| candidates[*a].cost.cmp(&candidates[*b].cost))
                        .then_with(|| a.cmp(b))
                })
                .map(|(index, dot)| (*index, dot.clone()))
                .expect("relevant nonempty"),
            dsfb::Schedule::Ratio => relevant
                .iter()
                .min_by(|(a, adot), (b, bdot)| {
                    cmp_abs_ratio(
                        &abs_rat(bdot),
                        candidates[*b].cost,
                        &abs_rat(adot),
                        candidates[*a].cost,
                    )
                    .then_with(|| candidates[*a].cost.cmp(&candidates[*b].cost))
                    .then_with(|| a.cmp(b))
                })
                .map(|(index, dot)| (*index, dot.clone()))
                .expect("relevant nonempty"),
        };
        let (selected_index, selected_dot) = selected;
        let selected_cost = candidates[selected_index].cost;
        for evaluation in evaluations.iter_mut() {
            if evaluation.candidate == selected_index {
                evaluation.outcome = "selected".to_string();
            }
        }
        let row = candidate_rows[selected_index].clone();
        let status = match mode {
            dsfb::EngineMode::Incremental => state.add_original_row(row),
            dsfb::EngineMode::FullRecompute => {
                let mut rows = state.original_rows.clone();
                rows.push(row);
                let mut fresh =
                    dsfb::IncrementalState::full_recompute(universe.cols, &target_row, &rows);
                full_rebuild_ops.merge_from(&fresh.ops);
                fresh.ops = state.ops.clone();
                state = fresh;
                dsfb::AddStatus::Independent {
                    pivot: state.basis.last().map(|r| r.pivot).unwrap_or(0),
                    rank: state.rank(),
                    nullspace_dim: state.nullspace_dim(),
                }
            }
        };
        if let dsfb::AddStatus::Dependent { .. } = status {
            refusal = Some(dsfb::Refusal::VerificationFailed {
                detail: format!(
                    "selected candidate c{selected_index} had r^T v != 0 but reduced to a dependent row"
                ),
            });
            break;
        }
        state.ops.candidates_accepted += 1;
        remaining.remove(&selected_index);
        accepted.push(selected_index);
        accepted_forms.push(candidates[selected_index].form.clone());
        steps.push(dsfb::StepRecord {
            step: steps.len(),
            witness: witness_text,
            witness_lead: witness.lead,
            evaluations,
            selected: Some(selected_index),
            selected_cost,
            selected_dot,
            rank_after: state.rank(),
            nullspace_dim_after: state.nullspace_dim(),
            target_in_span_after: state.target_in_span(),
        });
    }

    if refusal.is_none() && state.target_in_span() {
        match finalise_incremental_certificate(
            &universe,
            &base,
            &target_row,
            &mut state,
            &accepted_forms,
        ) {
            Ok(result) => certificate = Some(result),
            Err(error) => refusal = Some(error),
        }
    }

    let mut total_ops = state.ops.clone();
    total_ops.merge_from(&full_rebuild_ops);
    let run = dsfb::RunResult {
        cols: universe.cols,
        base_rows: base.facts.len(),
        initial_rank,
        initial_nullspace_dim,
        initial_in_span,
        accepted,
        steps,
        rejected_irrelevant,
        certificate,
        refusal,
        ops: total_ops,
        final_rank: state.rank(),
        final_nullspace_dim: state.nullspace_dim(),
        witness_checked,
    };
    let digest = run.certificate.as_ref().map(|cert| cert.digest.clone());
    let evidence_digest = incremental_evidence(&run);
    let pool = merge_pool_summaries(plan, &step_summaries);
    Ok(IncrementalOutcome {
        run,
        digest,
        evidence_digest,
        pool,
        step_summaries,
    })
}

pub fn incremental_serial_reference(
    base_text: &str,
    candidate_text: &str,
    schedule: dsfb::Schedule,
    max_steps: usize,
    mode: dsfb::EngineMode,
    plan: &Plan,
) -> Result<IncrementalOutcome, String> {
    let prepared = dsfb::prepare(base_text, candidate_text).map_err(|r| r.to_string())?;
    let run = dsfb::run_with_mode(prepared, schedule, max_steps, mode);
    let digest = run.certificate.as_ref().map(|cert| cert.digest.clone());
    let evidence_digest = incremental_evidence(&run);
    Ok(IncrementalOutcome {
        run,
        digest,
        evidence_digest,
        pool: PoolSummary::empty(plan),
        step_summaries: Vec::new(),
    })
}

#[derive(Clone, Debug)]
pub struct StrategyOutcome {
    pub schedule: String,
    pub digest: Option<String>,
    pub evidence_digest: String,
    pub accepted: Vec<usize>,
    pub ops_total_terms: u64,
    pub verified: bool,
    pub refusal: Option<String>,
}

impl StrategyOutcome {
    fn from_run(schedule: dsfb::Schedule, run: &dsfb::RunResult) -> StrategyOutcome {
        StrategyOutcome {
            schedule: schedule.name().to_string(),
            digest: run.certificate.as_ref().map(|cert| cert.digest.clone()),
            evidence_digest: incremental_evidence(run),
            accepted: run.accepted.clone(),
            ops_total_terms: run.ops.total_terms(),
            verified: run.refusal.is_none() && run.certificate.is_some(),
            refusal: run.refusal.as_ref().map(|r| r.to_string()),
        }
    }
}

pub fn run_strategies_parallel(
    base_text: &str,
    candidate_text: &str,
    schedules: &[dsfb::Schedule],
    max_steps: usize,
    mode: dsfb::EngineMode,
    plan: &Plan,
    stagger: Stagger,
) -> Result<(Vec<StrategyOutcome>, PoolSummary), String> {
    let tasks: Vec<(usize, dsfb::Schedule, String, String)> = schedules
        .iter()
        .enumerate()
        .map(|(index, schedule)| {
            (
                index,
                *schedule,
                base_text.to_string(),
                candidate_text.to_string(),
            )
        })
        .collect();
    let run = run_pool(
        tasks,
        plan,
        stagger,
        |_task, (_index, schedule, base, cand)| {
            let result = dsfb::prepare(&base, &cand).map(|prepared| {
                let run = dsfb::run_with_mode(prepared, schedule, max_steps, mode);
                (schedule, run)
            });
            result
        },
    )?;
    let mut outcomes = Vec::with_capacity(run.results.len());
    for result in run.results {
        let (schedule, run_result) = result.map_err(|r| r.to_string())?;
        outcomes.push(StrategyOutcome::from_run(schedule, &run_result));
    }
    Ok((outcomes, run.summary))
}

// ---------------------------------------------------------------------------
// Timing statistics
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Sample {
    pub min_ms: f64,
    pub median_ms: f64,
    pub mean_ms: f64,
    pub p95_ms: f64,
    pub max_ms: f64,
    pub iterations: usize,
}

impl Sample {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"iterations\":{},\"min_ms\":{:.6},\"median_ms\":{:.6},\"mean_ms\":{:.6},\"p95_ms\":{:.6},\"max_ms\":{:.6}}}",
            self.iterations, self.min_ms, self.median_ms, self.mean_ms, self.p95_ms, self.max_ms
        )
    }
}

fn summarise(mut values: Vec<f64>) -> Sample {
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    let n = values.len();
    let min_ms = values[0];
    let max_ms = values[n - 1];
    let mean_ms = values.iter().sum::<f64>() / n as f64;
    let median_ms = if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    };
    let p95_index = ((n as f64 - 1.0) * 0.95).round() as usize;
    let p95_ms = values[p95_index.min(n - 1)];
    Sample {
        min_ms,
        median_ms,
        mean_ms,
        p95_ms,
        max_ms,
        iterations: n,
    }
}

fn strategy_outcome_json(outcome: &StrategyOutcome) -> String {
    let accepted = outcome
        .accepted
        .iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"schedule\":{},\"digest\":{},\"evidence_digest\":{},\"accepted\":[{}],\"ops_total_terms\":{},\"verified\":{},\"refusal\":{}}}",
        json_escape(&outcome.schedule),
        opt_json_str(outcome.digest.as_deref()),
        json_escape(&outcome.evidence_digest),
        accepted,
        outcome.ops_total_terms,
        outcome.verified,
        opt_json_str(outcome.refusal.as_deref())
    )
}

// ---------------------------------------------------------------------------
// CLI argument parsing helpers
// ---------------------------------------------------------------------------

struct Options {
    workers: usize,
    memory_budget_mb: usize,
    per_worker_memory_mb: usize,
    heavy_cap_mb: usize,
    hard_max_workers: usize,
    available_mb: Option<usize>,
    stagger_micros: u64,
    iterations: usize,
    warmup: usize,
    json: bool,
    mode: String,
    algorithm: String,
    schedule: String,
    schedules: Vec<String>,
    candidates: Option<String>,
    max_steps: usize,
    engine_mode: String,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            workers: 1,
            memory_budget_mb: DEFAULT_MEMORY_BUDGET_MB,
            per_worker_memory_mb: DEFAULT_PER_WORKER_MB,
            heavy_cap_mb: DEFAULT_HEAVY_CAP_MB,
            hard_max_workers: HARD_MAX_WORKERS,
            available_mb: None,
            stagger_micros: 0,
            iterations: 3,
            warmup: 1,
            json: false,
            mode: "modular-parallel".to_string(),
            algorithm: "auto".to_string(),
            schedule: "cost".to_string(),
            schedules: vec![
                "input".to_string(),
                "cost".to_string(),
                "effect".to_string(),
                "ratio".to_string(),
            ],
            candidates: None,
            max_steps: usize::MAX,
            engine_mode: "incremental".to_string(),
        }
    }
}

fn parse_usize(token: &str, label: &str) -> Result<usize, String> {
    token
        .parse::<usize>()
        .map_err(|_| format!("invalid {label}: {token:?}"))
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut opts = Options::default();
    let mut index = 0usize;
    while index < args.len() {
        let flag = args[index].as_str();
        let take = |index: &mut usize, label: &str| -> Result<String, String> {
            *index += 1;
            if *index >= args.len() {
                return Err(format!("missing value for {label}"));
            }
            Ok(args[*index].clone())
        };
        match flag {
            "--workers" => {
                let value = take(&mut index, "--workers")?;
                opts.workers = parse_usize(&value, "--workers")?;
            }
            "--memory-budget-mb" => {
                let value = take(&mut index, "--memory-budget-mb")?;
                opts.memory_budget_mb = parse_usize(&value, "--memory-budget-mb")?;
            }
            "--per-worker-memory-mb" => {
                let value = take(&mut index, "--per-worker-memory-mb")?;
                opts.per_worker_memory_mb = parse_usize(&value, "--per-worker-memory-mb")?;
            }
            "--heavy-cap-mb" => {
                let value = take(&mut index, "--heavy-cap-mb")?;
                opts.heavy_cap_mb = parse_usize(&value, "--heavy-cap-mb")?;
            }
            "--hard-max-workers" => {
                let value = take(&mut index, "--hard-max-workers")?;
                opts.hard_max_workers = parse_usize(&value, "--hard-max-workers")?;
            }
            "--available-memory-mb" => {
                let value = take(&mut index, "--available-memory-mb")?;
                opts.available_mb = Some(parse_usize(&value, "--available-memory-mb")?);
            }
            "--stagger-test" => {
                let value = take(&mut index, "--stagger-test")?;
                opts.stagger_micros = parse_usize(&value, "--stagger-test")? as u64;
            }
            "--iterations" => {
                let value = take(&mut index, "--iterations")?;
                opts.iterations = parse_usize(&value, "--iterations")?;
                if opts.iterations == 0 {
                    return Err("invalid --iterations: must be positive".to_string());
                }
            }
            "--warmup" => {
                let value = take(&mut index, "--warmup")?;
                opts.warmup = parse_usize(&value, "--warmup")?;
            }
            "--mode" => {
                let value = take(&mut index, "--mode")?;
                match value.as_str() {
                    "serial" | "modular-parallel" | "blocks-parallel" | "incremental"
                    | "full_recompute" | "full-recompute" => opts.mode = value,
                    other => return Err(format!("unknown mode {other:?}")),
                }
            }
            "--algorithm" => {
                let value = take(&mut index, "--algorithm")?;
                if sparse::Algorithm::parse(&value).is_none() && value != "legacy" {
                    return Err(format!("unknown algorithm {value:?}"));
                }
                opts.algorithm = value;
            }
            "--schedule" => {
                let value = take(&mut index, "--schedule")?;
                if dsfb::Schedule::parse(&value).is_none() {
                    return Err(format!("unknown schedule {value:?}"));
                }
                opts.schedule = value;
            }
            "--schedules" => {
                let value = take(&mut index, "--schedules")?;
                let mut parsed = Vec::new();
                for token in value.split(',') {
                    if dsfb::Schedule::parse(token).is_none() {
                        return Err(format!("unknown schedule {token:?}"));
                    }
                    parsed.push(token.to_string());
                }
                if parsed.is_empty() {
                    return Err("empty --schedules list".to_string());
                }
                opts.schedules = parsed;
            }
            "--candidates" => {
                opts.candidates = Some(take(&mut index, "--candidates")?);
            }
            "--max-steps" => {
                let value = take(&mut index, "--max-steps")?;
                opts.max_steps = parse_usize(&value, "--max-steps")?;
            }
            "--engine-mode" => {
                let value = take(&mut index, "--engine-mode")?;
                match value.as_str() {
                    "incremental" | "full_recompute" | "full-recompute" => opts.engine_mode = value,
                    other => return Err(format!("unknown engine mode {other:?}")),
                }
            }
            "--json" => opts.json = true,
            other => return Err(format!("unknown option {other:?}")),
        }
        index += 1;
    }
    Ok(opts)
}

fn resolve_plan(opts: &Options) -> Result<Plan, String> {
    let available_mb = match opts.available_mb {
        Some(value) => value,
        None => available_memory_mb()?,
    };
    compute_worker_plan(
        available_mb,
        opts.workers,
        opts.memory_budget_mb,
        opts.per_worker_memory_mb,
        opts.heavy_cap_mb,
        opts.hard_max_workers,
    )
}

fn stagger_from(opts: &Options) -> Stagger {
    if opts.stagger_micros > 0 {
        // `--stagger-test` is the explicit test hook; production paths use
        // `Stagger::None` and keep the natural schedule.
        Stagger::TestReverseMicros(opts.stagger_micros)
    } else {
        Stagger::None
    }
}

fn parse_algorithm(token: &str) -> Result<sparse::Algorithm, String> {
    sparse::Algorithm::parse(token).ok_or_else(|| format!("unknown algorithm {token:?}"))
}

fn parse_engine_mode(token: &str) -> Result<dsfb::EngineMode, String> {
    match token {
        "incremental" => Ok(dsfb::EngineMode::Incremental),
        "full_recompute" | "full-recompute" => Ok(dsfb::EngineMode::FullRecompute),
        other => Err(format!("unknown engine mode {other:?}")),
    }
}

fn sparse_solve_outcome_json(
    context: &str,
    mode: &str,
    opts: &Options,
    plan: &Plan,
    system: &sparse::System,
    outcome: &SparseOutcome,
    serial_auto: &SparseOutcome,
    serial_modular: Option<&SparseOutcome>,
) -> String {
    let modular_equal = serial_modular
        .map(|reference| {
            reference.digest == outcome.digest
                && reference.evidence_digest == outcome.evidence_digest
        })
        .unwrap_or(true);
    let auto_equal = serial_auto.digest == outcome.digest
        && serial_auto.evidence_digest == outcome.evidence_digest;
    let serial_modular_digest = serial_modular.map(|s| s.digest.as_str());
    let serial_modular_evidence = serial_modular.map(|s| s.evidence_digest.as_str());
    let rss = peak_rss_kb()
        .map(|v| v.to_string())
        .unwrap_or_else(|| "null".to_string());
    format!(
        "{{\"schema\":\"tekmerion.bounded-parallel-sparse/1\",\"context\":{},\"mode\":{},\"workers_requested\":{},\"workers_effective\":{},\"plan\":{},\"rows\":{},\"cols\":{},\"nnz\":{},\"blocks\":{},\"primes_used\":{},\"primes_evaluated\":{},\"windows\":{},\"fallback_used\":{},\"scale\":{},\"nonzero_coeffs\":{},\"digest\":{},\"evidence_digest\":{},\"verified\":true,\"serial_auto_digest\":{},\"serial_auto_evidence_digest\":{},\"serial_modular_digest\":{},\"serial_modular_evidence_digest\":{},\"digests_equal_auto\":{},\"evidence_equal_auto\":{},\"digests_equal_modular\":{},\"evidence_equal_modular\":{},\"pool\":{},\"process_peak_rss_kb\":{}}}",
        json_escape(context),
        json_escape(mode),
        opts.workers,
        plan.max_workers,
        plan.to_json(),
        system.matrix.rows,
        system.matrix.cols,
        system.matrix.nnz(),
        outcome.blocks,
        outcome.primes_used,
        outcome.primes_evaluated,
        outcome.windows,
        outcome.fallback_used,
        json_escape(&outcome.scale),
        outcome.nonzero_coeffs,
        json_escape(&outcome.digest),
        json_escape(&outcome.evidence_digest),
        json_escape(&serial_auto.digest),
        json_escape(&serial_auto.evidence_digest),
        opt_json_str(serial_modular_digest),
        opt_json_str(serial_modular_evidence),
        auto_equal,
        auto_equal,
        modular_equal,
        modular_equal,
        outcome.pool.to_json(),
        rss
    )
}

fn incremental_outcome_json(
    context: &str,
    opts: &Options,
    plan: &Plan,
    schedule: dsfb::Schedule,
    outcome: &IncrementalOutcome,
    reference: &IncrementalOutcome,
) -> String {
    let steps = outcome.run.steps.len();
    let accepted = outcome
        .run
        .accepted
        .iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let digests_equal = outcome.digest == reference.digest;
    let evidence_equal = outcome.evidence_digest == reference.evidence_digest;
    let verified = outcome.run.refusal.is_none() && outcome.run.certificate.is_some();
    let refusal = outcome
        .run
        .refusal
        .as_ref()
        .map(|r| r.to_string())
        .unwrap_or_default();
    format!(
        "{{\"schema\":\"tekmerion.bounded-parallel-incremental/1\",\"context\":{},\"schedule\":{},\"workers_requested\":{},\"workers_effective\":{},\"plan\":{},\"cols\":{},\"base_rows\":{},\"accepted\":[{}],\"steps\":{},\"rejected_irrelevant\":{},\"ops_total_terms\":{},\"digest\":{},\"evidence_digest\":{},\"reference_digest\":{},\"reference_evidence_digest\":{},\"digests_equal\":{},\"evidence_equal\":{},\"verified\":{},\"refusal\":{},\"pool\":{},\"process_peak_rss_kb\":{}}}",
        json_escape(context),
        json_escape(schedule.name()),
        opts.workers,
        plan.max_workers,
        plan.to_json(),
        outcome.run.cols,
        outcome.run.base_rows,
        accepted,
        steps,
        outcome.run.rejected_irrelevant,
        outcome.run.ops.total_terms(),
        opt_json_str(outcome.digest.as_deref()),
        json_escape(&outcome.evidence_digest),
        opt_json_str(reference.digest.as_deref()),
        json_escape(&reference.evidence_digest),
        digests_equal,
        evidence_equal,
        verified,
        if refusal.is_empty() {
            "null".to_string()
        } else {
            json_escape(&refusal)
        },
        outcome.pool.to_json(),
        peak_rss_kb()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "null".to_string())
    )
}

// ---------------------------------------------------------------------------
// Selftest
// ---------------------------------------------------------------------------

fn sample_system_text(blocks: usize) -> String {
    let mut facts = Vec::new();
    let mut target_terms: Vec<(String, i64)> = Vec::new();
    for block in 0..blocks {
        let a = format!("a{block}_0");
        let b = format!("a{block}_1");
        // 2x2 full-rank block: [2 1; 1 3]; target = 2*f0 + (-1)*f1.
        facts.push(format!("fact=f{} 0/1 {a}=2/1 {b}=1/1", facts.len()));
        facts.push(format!("fact=f{} 0/1 {a}=1/1 {b}=3/1", facts.len()));
        // 2*(2a+b) - (a+3b) = 3a - b
        target_terms.push((a, 3));
        target_terms.push((b, -1));
    }
    target_terms.sort();
    let mut target = String::from("0/1");
    for (atom, coeff) in target_terms {
        target.push_str(&format!(" {atom}={coeff}/1"));
    }
    // Rebuild atoms from all facts to get dimensions.
    let mut atom_set = std::collections::BTreeSet::new();
    for line in &facts {
        for token in line.split_whitespace().skip(2) {
            if let Some((atom, _)) = token.split_once('=') {
                atom_set.insert(atom.to_string());
            }
        }
    }
    let lines = vec![
        "tekmerion-sparse-system/v1".to_string(),
        "claim=A-transpose-lambda-e".to_string(),
        format!("dims={}x{}", facts.len(), atom_set.len()),
        format!("target {target}"),
    ];
    let mut out = lines.join("\n");
    out.push('\n');
    out.push_str(&facts.join("\n"));
    out.push('\n');
    out
}

fn sample_incremental_texts() -> (String, String) {
    let base = "\
tekmerion-sparse-system/v1
claim=A-transpose-lambda-e
dims=2x2
target 0/1 y=1/1
fact=f0 0/1 x=1/1
fact=f1 0/1 x=2/1
";
    let candidates = "\
tekmerion-incremental-candidates/v1
claim=obstruction-directed-relationships
count=3
candidate=c0 cost=1 0/1 z=1/1
candidate=c1 cost=5 0/1 x=1/1 y=1/1
candidate=c2 cost=2 0/1 y=1/1
";
    (base.to_string(), candidates.to_string())
}

fn run_selftest() -> Result<String, String> {
    let mut checks: Vec<(String, bool, String)> = Vec::new();
    let mut check = |name: &str, ok: bool, detail: String| {
        checks.push((name.to_string(), ok, detail));
    };

    let plan4 = compute_worker_plan(43 * 1024, 4, 4096, 1024, 4096, 16)?;
    check(
        "plan_bounds_requested_4",
        plan4.max_workers == 4
            && plan4.max_workers * plan4.per_worker_memory_mb <= plan4.memory_budget_mb,
        plan4.to_json(),
    );
    let plan1 = compute_worker_plan(43 * 1024, 1, 4096, 1024, 4096, 16)?;
    let plan2 = compute_worker_plan(43 * 1024, 2, 4096, 1024, 4096, 16)?;
    let plan100 = compute_worker_plan(43 * 1024, 100, 4096, 1024, 4096, 16)?;
    check(
        "plan_clamps_and_caps",
        plan1.max_workers == 1
            && plan2.max_workers == 2
            && plan100.max_workers == 4
            && plan100.clamped,
        format!(
            "1={} 2={} 100={} clamped={}",
            plan1.max_workers, plan2.max_workers, plan100.max_workers, plan100.clamped
        ),
    );
    let over_heavy_cap = compute_worker_plan(64 * 1024, 4, 4096, 1024, 16385, 16).is_err();
    let over_budget = compute_worker_plan(64 * 1024, 4, 16385, 1024, 16384, 16).is_err();
    let low_mem = compute_worker_plan(12287, 4, 4096, 1024, 4096, 16).is_err();
    let low_mem_allow = compute_worker_plan(12288, 4, 4096, 1024, 4096, 16).is_ok();
    let bad_per_worker = compute_worker_plan(64 * 1024, 4, 4096, 8192, 4096, 16).is_err();
    let zero_workers = compute_worker_plan(64 * 1024, 0, 4096, 1024, 4096, 16).is_err();
    check(
        "plan_refusals_fail_closed",
        over_heavy_cap
            && over_budget
            && low_mem
            && low_mem_allow
            && bad_per_worker
            && zero_workers,
        format!(
            "over_heavy_cap={} over_budget={} low_mem={} low_mem_allow={} bad_per_worker={} zero_workers={}",
            over_heavy_cap, over_budget, low_mem, low_mem_allow, bad_per_worker, zero_workers
        ),
    );

    // Pool determinism, completion-order independence, isolation, bounds.
    let task_count = 16usize;
    let make_output =
        |index: usize, (task_index, sentinel): (usize, String)| -> (usize, String, String, u64) {
            let local = format!("local:{task_index}:{sentinel}:{index}");
            let digest = dsfb::sha256_hex(local.as_bytes());
            (task_index, sentinel, digest, local.len() as u64)
        };
    let serial_tasks: Vec<(usize, String)> = (0..task_count)
        .map(|i| (i, format!("task-local-sentinel-{i}")))
        .collect();
    let serial_run = run_pool(serial_tasks, &plan1, Stagger::None, make_output)?;
    let parallel_tasks: Vec<(usize, String)> = (0..task_count)
        .map(|i| (i, format!("task-local-sentinel-{i}")))
        .collect();
    let parallel_run = run_pool(
        parallel_tasks,
        &plan4,
        Stagger::TestReverseMicros(500),
        make_output,
    )?;
    let same = serial_run.results == parallel_run.results;
    let ascending: Vec<usize> = (0..task_count).collect();
    let reordered = parallel_run.summary.completion_order != ascending;
    check(
        "pool_deterministic_under_out_of_order_completion",
        same && reordered
            && parallel_run.summary.max_active <= 4
            && parallel_run.summary.max_active >= 2,
        format!(
            "same={same} reordered={reordered} within_bounds={} spawned={}",
            parallel_run.summary.max_active >= 2 && parallel_run.summary.max_active <= 4,
            parallel_run.summary.spawned_workers
        ),
    );
    let isolated = parallel_run.results.iter().enumerate().all(
        |(i, (task_index, sentinel, _digest, _len))| {
            *task_index == i && *sentinel == format!("task-local-sentinel-{i}")
        },
    );
    let unique_digests: std::collections::BTreeSet<&str> = parallel_run
        .results
        .iter()
        .map(|(_, _, digest, _)| digest.as_str())
        .collect();
    let isolated_again_tasks: Vec<(usize, String)> = (0..task_count)
        .map(|i| (i, format!("task-local-sentinel-{i}")))
        .collect();
    let isolated_again = run_pool(isolated_again_tasks, &plan4, Stagger::None, make_output)?;
    check(
        "pool_task_local_state_no_cross_worker_leak",
        isolated
            && unique_digests.len() == task_count
            && isolated_again.results == parallel_run.results,
        format!(
            "isolated={isolated} unique_digests={} repeat_equal={}",
            unique_digests.len(),
            isolated_again.results == parallel_run.results
        ),
    );
    check(
        "pool_memory_reservation_within_budget",
        parallel_run.summary.reserved_worker_memory_mb <= plan4.memory_budget_mb
            && parallel_run.summary.spawned_workers <= plan4.max_workers
            && serial_run.summary.max_active <= 1,
        format!(
            "reserved={} budget={} spawned={} max_workers={} serial_max_active={}",
            parallel_run.summary.reserved_worker_memory_mb,
            plan4.memory_budget_mb,
            parallel_run.summary.spawned_workers,
            plan4.max_workers,
            serial_run.summary.max_active
        ),
    );

    // Sparse modular / block equivalence on self-contained generated systems.
    let system_text = sample_system_text(1);
    let system = sparse::parse_system(&system_text).map_err(|r| r.to_string())?;
    let limits = sparse::Limits::default();
    let sparse_reference = sparse_serial_outcome(&system, sparse::Algorithm::Auto, limits, &plan1)?;
    let sparse_serial_mod =
        sparse_modular_parallel_outcome(&system, limits, &plan1, Stagger::None)?;
    let sparse_parallel_mod =
        sparse_modular_parallel_outcome(&system, limits, &plan4, Stagger::TestReverseMicros(200))?;
    let sparse_blocks_serial = sparse_blocks_parallel_outcome(
        &system,
        sparse::Algorithm::Auto,
        limits,
        &plan1,
        Stagger::None,
    )?;
    let sparse_blocks_parallel = sparse_blocks_parallel_outcome(
        &system,
        sparse::Algorithm::Auto,
        limits,
        &plan4,
        Stagger::TestReverseMicros(200),
    )?;
    check(
        "sparse_modular_parallel_equals_serial",
        sparse_reference.digest == sparse_parallel_mod.digest
            && sparse_serial_mod.digest == sparse_parallel_mod.digest
            && sparse_reference.evidence_digest == sparse_parallel_mod.evidence_digest
            && sparse_parallel_mod.pool.max_active <= plan4.max_workers,
        format!(
            "digest={} serial_mod={} auto={} workers_planned={}",
            sparse_parallel_mod.digest,
            sparse_serial_mod.digest,
            sparse_reference.digest,
            plan4.max_workers
        ),
    );
    check(
        "sparse_blocks_parallel_equals_serial",
        sparse_reference.digest == sparse_blocks_parallel.digest
            && sparse_blocks_serial.digest == sparse_blocks_parallel.digest
            && sparse_reference.evidence_digest == sparse_blocks_parallel.evidence_digest,
        format!(
            "digest={} serial={} blocks={}",
            sparse_blocks_parallel.digest,
            sparse_blocks_serial.digest,
            sparse_blocks_parallel.blocks
        ),
    );
    let multi_text = sample_system_text(4);
    let multi_system = sparse::parse_system(&multi_text).map_err(|r| r.to_string())?;
    let multi_serial = sparse_blocks_parallel_outcome(
        &multi_system,
        sparse::Algorithm::Auto,
        limits,
        &plan1,
        Stagger::None,
    )?;
    let multi_parallel = sparse_blocks_parallel_outcome(
        &multi_system,
        sparse::Algorithm::Auto,
        limits,
        &plan4,
        Stagger::TestReverseMicros(200),
    )?;
    check(
        "sparse_multi_block_parallel_equals_serial",
        multi_serial.digest == multi_parallel.digest
            && multi_serial.evidence_digest == multi_parallel.evidence_digest
            && multi_parallel.blocks == 4
            && multi_parallel.pool.max_active >= 2
            && multi_parallel.pool.max_active <= plan4.max_workers,
        format!(
            "digest={} blocks={} within_bounds={} spawned={}",
            multi_parallel.digest,
            multi_parallel.blocks,
            multi_parallel.pool.max_active >= 2
                && multi_parallel.pool.max_active <= plan4.max_workers,
            multi_parallel.pool.spawned_workers
        ),
    );

    // Incremental candidate evaluation and strategy portfolio equivalence.
    let (base_text, candidate_text) = sample_incremental_texts();
    let schedule = dsfb::Schedule::Cost;
    let inc_reference = incremental_serial_reference(
        &base_text,
        &candidate_text,
        schedule,
        usize::MAX,
        dsfb::EngineMode::Incremental,
        &plan1,
    )?;
    let inc_parallel = run_incremental_parallel(
        &base_text,
        &candidate_text,
        schedule,
        usize::MAX,
        dsfb::EngineMode::Incremental,
        &plan4,
        Stagger::TestReverseMicros(200),
    )?;
    check(
        "incremental_candidate_parallel_equals_serial",
        inc_reference.digest == inc_parallel.digest
            && inc_reference.evidence_digest == inc_parallel.evidence_digest
            && inc_parallel.run.refusal.is_none()
            && inc_parallel.run.certificate.is_some(),
        format!(
            "digest={:?} accepted={:?} workers_planned={}",
            inc_parallel.digest, inc_parallel.run.accepted, plan4.max_workers
        ),
    );
    let schedules = [
        dsfb::Schedule::Input,
        dsfb::Schedule::Cost,
        dsfb::Schedule::Effect,
        dsfb::Schedule::Ratio,
    ];
    let (strats_serial, _) = run_strategies_parallel(
        &base_text,
        &candidate_text,
        &schedules,
        usize::MAX,
        dsfb::EngineMode::Incremental,
        &plan1,
        Stagger::None,
    )?;
    let (strats_parallel, strat_pool) = run_strategies_parallel(
        &base_text,
        &candidate_text,
        &schedules,
        usize::MAX,
        dsfb::EngineMode::Incremental,
        &plan4,
        Stagger::TestReverseMicros(200),
    )?;
    let strategy_equal = strats_serial.len() == strats_parallel.len()
        && strats_serial
            .iter()
            .zip(strats_parallel.iter())
            .all(|(a, b)| {
                a.schedule == b.schedule
                    && a.digest == b.digest
                    && a.evidence_digest == b.evidence_digest
                    && a.accepted == b.accepted
            });
    check(
        "strategy_portfolio_ordered_equals_serial",
        strategy_equal
            && strat_pool.max_active >= 2
            && strat_pool.max_active <= plan4.max_workers
            && strat_pool.completion_order != (0..schedules.len()).collect::<Vec<_>>(),
        format!(
            "equal={} within_bounds={} reordered={}",
            strategy_equal,
            strat_pool.max_active >= 2 && strat_pool.max_active <= plan4.max_workers,
            strat_pool.completion_order != (0..schedules.len()).collect::<Vec<_>>()
        ),
    );

    let ok = checks.iter().all(|(_, ok, _)| *ok);
    let checks_json = checks
        .iter()
        .map(|(name, ok, detail)| {
            format!(
                "{{\"name\":{},\"ok\":{},\"detail\":{}}}",
                json_escape(name),
                ok,
                json_escape(detail)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    Ok(format!(
        "{{\"schema\":\"tekmerion.bounded-parallel-selftest/1\",\"ok\":{},\"checks\":{},\"results\":[{}]}}",
        ok,
        checks.len(),
        checks_json
    ))
}

// ---------------------------------------------------------------------------
// CLI subcommands
// ---------------------------------------------------------------------------

fn usage() {
    eprintln!(
        "usage:\n  bounded_parallel selftest --json\n  bounded_parallel plan --workers N [memory opts] --json\n  bounded_parallel solve <system> --mode serial|modular-parallel|blocks-parallel --workers N [--algorithm A] [--stagger-test US] [memory opts] --json\n  bounded_parallel incremental <system> --candidates FILE --schedule S --workers N [--engine-mode M] [--stagger-test US] [memory opts] --json\n  bounded_parallel strategies <system> --candidates FILE --schedules a,b,c --workers N [--stagger-test US] [memory opts] --json\n  bounded_parallel bench-sparse <system> --mode modular-parallel|blocks-parallel --workers N [--iterations I] [--warmup W] [memory opts] --json\n  bounded_parallel bench-incremental <system> --candidates FILE --schedule S --workers N [--iterations I] [--warmup W] [memory opts] --json\n  bounded_parallel bench-strategies <system> --candidates FILE --workers N [--iterations I] [--warmup W] [memory opts] --json"
    );
}

fn run_plan(args: &[String]) -> i32 {
    match parse_options(args).and_then(|opts| resolve_plan(&opts).map(|plan| (opts, plan))) {
        Ok((_opts, plan)) => {
            println!("{}", plan.to_json());
            0
        }
        Err(error) => {
            eprintln!("REFUSED plan: {error}");
            2
        }
    }
}

fn run_selftest_command() -> i32 {
    match run_selftest() {
        Ok(json) => {
            println!("{json}");
            0
        }
        Err(error) => {
            eprintln!("REFUSED selftest: {error}");
            1
        }
    }
}

fn run_solve(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("REFUSED malformed: missing command arguments");
        usage();
        return 2;
    }
    let system_path = &args[0];
    let opts = match parse_options(&args[1..]) {
        Ok(opts) => opts,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let plan = match resolve_plan(&opts) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("REFUSED plan: {error}");
            return 2;
        }
    };
    let system_text = match read_text(system_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("REFUSED io_error: {error}");
            return 2;
        }
    };
    let system = match sparse::parse_system(&system_text) {
        Ok(system) => system,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 1;
        }
    };
    let limits = sparse::Limits::default();
    let serial_auto = match sparse_serial_outcome(&system, sparse::Algorithm::Auto, limits, &plan) {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("REFUSED serial_auto: {error}");
            return 1;
        }
    };
    let serial_modular =
        sparse_serial_outcome(&system, sparse::Algorithm::Modular, limits, &plan).ok();
    let algorithm = match parse_algorithm(&opts.algorithm) {
        Ok(algorithm) => algorithm,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let stagger = stagger_from(&opts);
    let outcome = match opts.mode.as_str() {
        "serial" => sparse_serial_outcome(&system, algorithm, limits, &plan),
        "modular-parallel" => sparse_modular_parallel_outcome(&system, limits, &plan, stagger),
        "blocks-parallel" => {
            sparse_blocks_parallel_outcome(&system, algorithm, limits, &plan, stagger)
        }
        other => {
            eprintln!("REFUSED malformed: mode {other:?} is not a sparse mode");
            return 2;
        }
    };
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("REFUSED {error}");
            return 1;
        }
    };
    let auto_equal = outcome.digest == serial_auto.digest
        && outcome.evidence_digest == serial_auto.evidence_digest;
    let modular_equal = serial_modular
        .as_ref()
        .map(|reference| {
            outcome.digest == reference.digest
                && outcome.evidence_digest == reference.evidence_digest
        })
        .unwrap_or(true);
    let json = sparse_solve_outcome_json(
        &opts.mode,
        &opts.mode,
        &opts,
        &plan,
        &system,
        &outcome,
        &serial_auto,
        serial_modular.as_ref(),
    );
    println!("{json}");
    if auto_equal && modular_equal {
        0
    } else {
        eprintln!("REFUSED verification_failed: parallel digest differs from serial reference");
        1
    }
}

fn run_incremental_command(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("REFUSED malformed: missing command arguments");
        usage();
        return 2;
    }
    let system_path = &args[0];
    let opts = match parse_options(&args[1..]) {
        Ok(opts) => opts,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let Some(candidates_path) = opts.candidates.as_deref() else {
        eprintln!("REFUSED malformed: missing --candidates FILE");
        return 2;
    };
    let plan = match resolve_plan(&opts) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("REFUSED plan: {error}");
            return 2;
        }
    };
    let base_text = match read_text(system_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("REFUSED io_error: {error}");
            return 2;
        }
    };
    let candidate_text = match read_text(candidates_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("REFUSED io_error: {error}");
            return 2;
        }
    };
    let schedule = match dsfb::Schedule::parse(&opts.schedule) {
        Some(schedule) => schedule,
        None => {
            eprintln!("REFUSED malformed: unknown schedule {:?}", opts.schedule);
            return 2;
        }
    };
    let mode = match parse_engine_mode(&opts.engine_mode) {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let stagger = stagger_from(&opts);
    let reference = match incremental_serial_reference(
        &base_text,
        &candidate_text,
        schedule,
        opts.max_steps,
        mode,
        &plan,
    ) {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("REFUSED {error}");
            return 1;
        }
    };
    let outcome = match run_incremental_parallel(
        &base_text,
        &candidate_text,
        schedule,
        opts.max_steps,
        mode,
        &plan,
        stagger,
    ) {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("REFUSED {error}");
            return 1;
        }
    };
    let digests_equal = outcome.digest == reference.digest;
    let evidence_equal = outcome.evidence_digest == reference.evidence_digest;
    let json =
        incremental_outcome_json("incremental", &opts, &plan, schedule, &outcome, &reference);
    println!("{json}");
    if digests_equal && evidence_equal && outcome.run.refusal.is_none() {
        0
    } else {
        eprintln!("REFUSED verification_failed: parallel incremental result differs from serial");
        1
    }
}

fn run_strategies_command(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("REFUSED malformed: missing command arguments");
        usage();
        return 2;
    }
    let system_path = &args[0];
    let opts = match parse_options(&args[1..]) {
        Ok(opts) => opts,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let Some(candidates_path) = opts.candidates.as_deref() else {
        eprintln!("REFUSED malformed: missing --candidates FILE");
        return 2;
    };
    let plan = match resolve_plan(&opts) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("REFUSED plan: {error}");
            return 2;
        }
    };
    let base_text = match read_text(system_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("REFUSED io_error: {error}");
            return 2;
        }
    };
    let candidate_text = match read_text(candidates_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("REFUSED io_error: {error}");
            return 2;
        }
    };
    let mut schedules = Vec::new();
    for token in &opts.schedules {
        match dsfb::Schedule::parse(token) {
            Some(schedule) => schedules.push(schedule),
            None => {
                eprintln!("REFUSED malformed: unknown schedule {token:?}");
                return 2;
            }
        }
    }
    let mode = match parse_engine_mode(&opts.engine_mode) {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let stagger = stagger_from(&opts);
    let mut reference_outcomes = Vec::new();
    for schedule in &schedules {
        match incremental_serial_reference(
            &base_text,
            &candidate_text,
            *schedule,
            opts.max_steps,
            mode,
            &plan,
        ) {
            Ok(outcome) => reference_outcomes.push(outcome),
            Err(error) => {
                eprintln!("REFUSED {error}");
                return 1;
            }
        }
    }
    let (outcomes, pool) = match run_strategies_parallel(
        &base_text,
        &candidate_text,
        &schedules,
        opts.max_steps,
        mode,
        &plan,
        stagger,
    ) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("REFUSED {error}");
            return 1;
        }
    };
    let mut all_equal = outcomes.len() == reference_outcomes.len();
    let items = outcomes
        .iter()
        .zip(reference_outcomes.iter())
        .map(|(outcome, reference)| {
            all_equal &= outcome.digest == reference.digest
                && outcome.evidence_digest == reference.evidence_digest;
            format!(
                "{{\"schedule\":{},\"digest\":{},\"evidence_digest\":{},\"reference_digest\":{},\"reference_evidence_digest\":{},\"digests_equal\":{},\"evidence_equal\":{},\"accepted\":[{}],\"ops_total_terms\":{},\"verified\":{},\"refusal\":{}}}",
                json_escape(&outcome.schedule),
                opt_json_str(outcome.digest.as_deref()),
                json_escape(&outcome.evidence_digest),
                opt_json_str(reference.digest.as_deref()),
                json_escape(&reference.evidence_digest),
                outcome.digest == reference.digest,
                outcome.evidence_digest == reference.evidence_digest,
                outcome
                    .accepted
                    .iter()
                    .map(|i| i.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
                outcome.ops_total_terms,
                outcome.verified,
                opt_json_str(outcome.refusal.as_deref())
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let json = format!(
        "{{\"schema\":\"tekmerion.bounded-parallel-strategies/1\",\"workers_requested\":{},\"workers_effective\":{},\"plan\":{},\"schedules\":{},\"all_equal\":{},\"pool\":{},\"results\":[{}],\"process_peak_rss_kb\":{}}}",
        opts.workers,
        plan.max_workers,
        plan.to_json(),
        json_escape(&opts.schedules.join(",")),
        all_equal,
        pool.to_json(),
        items,
        peak_rss_kb()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "null".to_string())
    );
    println!("{json}");
    if all_equal {
        0
    } else {
        eprintln!("REFUSED verification_failed: parallel strategy differs from serial");
        1
    }
}

fn run_bench_sparse(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("REFUSED malformed: missing command arguments");
        usage();
        return 2;
    }
    let system_path = &args[0];
    let opts = match parse_options(&args[1..]) {
        Ok(opts) => opts,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let plan = match resolve_plan(&opts) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("REFUSED plan: {error}");
            return 2;
        }
    };
    let system_text = match read_text(system_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("REFUSED io_error: {error}");
            return 2;
        }
    };
    let system = match sparse::parse_system(&system_text) {
        Ok(system) => system,
        Err(refusal) => {
            eprintln!("REFUSED {refusal}");
            return 1;
        }
    };
    let limits = sparse::Limits::default();
    let serial_auto = match sparse_serial_outcome(&system, sparse::Algorithm::Auto, limits, &plan) {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("REFUSED serial_auto: {error}");
            return 1;
        }
    };
    let serial_modular =
        sparse_serial_outcome(&system, sparse::Algorithm::Modular, limits, &plan).ok();
    let algorithm = match parse_algorithm(&opts.algorithm) {
        Ok(algorithm) => algorithm,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let mode = opts.mode.as_str();
    if mode != "modular-parallel" && mode != "blocks-parallel" {
        eprintln!(
            "REFUSED malformed: bench-sparse mode must be modular-parallel or blocks-parallel"
        );
        return 2;
    }
    let mut samples = Vec::with_capacity(opts.iterations);
    let mut last_outcome: Option<SparseOutcome> = None;
    let mut max_active_overall = 0usize;
    let mut spawned_max = 0usize;
    let mut digest: Option<String> = None;
    for run_index in 0..(opts.warmup + opts.iterations) {
        let started = Instant::now();
        let result = match mode {
            "modular-parallel" => {
                sparse_modular_parallel_outcome(&system, limits, &plan, Stagger::None)
            }
            "blocks-parallel" => {
                sparse_blocks_parallel_outcome(&system, algorithm, limits, &plan, Stagger::None)
            }
            _ => unreachable!(),
        };
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        let outcome = match result {
            Ok(outcome) => outcome,
            Err(error) => {
                eprintln!("REFUSED {error}");
                return 1;
            }
        };
        let reference = if mode == "modular-parallel" {
            serial_modular.as_ref().unwrap_or(&serial_auto)
        } else {
            &serial_auto
        };
        if outcome.digest != reference.digest
            || outcome.evidence_digest != reference.evidence_digest
        {
            eprintln!(
                "REFUSED verification_failed: benchmark run digest {} differs from serial {}",
                outcome.digest, reference.digest
            );
            return 1;
        }
        max_active_overall = max_active_overall.max(outcome.pool.max_active);
        spawned_max = spawned_max.max(outcome.pool.spawned_workers);
        digest.get_or_insert_with(|| outcome.digest.clone());
        if run_index >= opts.warmup {
            samples.push(elapsed_ms);
        }
        last_outcome = Some(outcome);
    }
    let outcome = last_outcome.expect("iterations > 0");
    let summary = summarise(samples);
    let reference = if mode == "modular-parallel" {
        serial_modular.as_ref().unwrap_or(&serial_auto)
    } else {
        &serial_auto
    };
    let json = format!(
        "{{\"schema\":\"tekmerion.bounded-parallel-sparse-bench/1\",\"system\":{},\"mode\":{},\"workers_requested\":{},\"workers_effective\":{},\"plan\":{},\"warmup\":{},\"timing\":{},\"digest\":{},\"evidence_digest\":{},\"serial_digest\":{},\"serial_evidence_digest\":{},\"digests_equal\":{},\"verified\":true,\"blocks\":{},\"primes_used\":{},\"primes_evaluated\":{},\"windows\":{},\"fallback_used\":{},\"pool\":{},\"max_active_overall\":{},\"spawned_workers_max\":{},\"last_run_pool\":{},\"process_peak_rss_kb\":{}}}",
        json_escape(system_path),
        json_escape(mode),
        opts.workers,
        plan.max_workers,
        plan.to_json(),
        opts.warmup,
        summary.to_json(),
        json_escape(&outcome.digest),
        json_escape(&outcome.evidence_digest),
        json_escape(&reference.digest),
        json_escape(&reference.evidence_digest),
        outcome.digest == reference.digest && outcome.evidence_digest == reference.evidence_digest,
        outcome.blocks,
        outcome.primes_used,
        outcome.primes_evaluated,
        outcome.windows,
        outcome.fallback_used,
        outcome.pool.to_json(),
        max_active_overall,
        spawned_max,
        outcome.pool.to_json(),
        peak_rss_kb()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "null".to_string())
    );
    println!("{json}");
    0
}

fn run_bench_incremental(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("REFUSED malformed: missing command arguments");
        usage();
        return 2;
    }
    let system_path = &args[0];
    let opts = match parse_options(&args[1..]) {
        Ok(opts) => opts,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let Some(candidates_path) = opts.candidates.as_deref() else {
        eprintln!("REFUSED malformed: missing --candidates FILE");
        return 2;
    };
    let plan = match resolve_plan(&opts) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("REFUSED plan: {error}");
            return 2;
        }
    };
    let base_text = match read_text(system_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("REFUSED io_error: {error}");
            return 2;
        }
    };
    let candidate_text = match read_text(candidates_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("REFUSED io_error: {error}");
            return 2;
        }
    };
    let schedule = match dsfb::Schedule::parse(&opts.schedule) {
        Some(schedule) => schedule,
        None => {
            eprintln!("REFUSED malformed: unknown schedule {:?}", opts.schedule);
            return 2;
        }
    };
    let mode = match parse_engine_mode(&opts.engine_mode) {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let reference = match incremental_serial_reference(
        &base_text,
        &candidate_text,
        schedule,
        opts.max_steps,
        mode,
        &plan,
    ) {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("REFUSED {error}");
            return 1;
        }
    };
    let mut samples = Vec::with_capacity(opts.iterations);
    let mut last: Option<IncrementalOutcome> = None;
    let mut max_active_overall = 0usize;
    let mut spawned_max = 0usize;
    for run_index in 0..(opts.warmup + opts.iterations) {
        let started = Instant::now();
        let outcome = match run_incremental_parallel(
            &base_text,
            &candidate_text,
            schedule,
            opts.max_steps,
            mode,
            &plan,
            Stagger::None,
        ) {
            Ok(outcome) => outcome,
            Err(error) => {
                eprintln!("REFUSED {error}");
                return 1;
            }
        };
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        if outcome.digest != reference.digest
            || outcome.evidence_digest != reference.evidence_digest
        {
            eprintln!("REFUSED verification_failed: incremental benchmark digest differs");
            return 1;
        }
        max_active_overall = max_active_overall.max(outcome.pool.max_active);
        spawned_max = spawned_max.max(outcome.pool.spawned_workers);
        if run_index >= opts.warmup {
            samples.push(elapsed_ms);
        }
        last = Some(outcome);
    }
    let outcome = last.expect("iterations > 0");
    let summary = summarise(samples);
    let json = incremental_outcome_json(
        "bench-incremental",
        &opts,
        &plan,
        schedule,
        &outcome,
        &reference,
    );
    let extra = format!(
        "\"schema\":\"tekmerion.bounded-parallel-incremental-bench/1\",\"system\":{},\"candidates\":{},\"warmup\":{},\"timing\":{},\"max_active_overall\":{},\"spawned_workers_max\":{},",
        json_escape(system_path),
        json_escape(candidates_path),
        opts.warmup,
        summary.to_json(),
        max_active_overall,
        spawned_max
    );
    let patched = json.replacen(
        "\"schema\":\"tekmerion.bounded-parallel-incremental/1\",",
        &extra,
        1,
    );
    println!("{patched}");
    0
}

fn run_bench_strategies(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("REFUSED malformed: missing command arguments");
        usage();
        return 2;
    }
    let system_path = &args[0];
    let opts = match parse_options(&args[1..]) {
        Ok(opts) => opts,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let Some(candidates_path) = opts.candidates.as_deref() else {
        eprintln!("REFUSED malformed: missing --candidates FILE");
        return 2;
    };
    let plan = match resolve_plan(&opts) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("REFUSED plan: {error}");
            return 2;
        }
    };
    let base_text = match read_text(system_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("REFUSED io_error: {error}");
            return 2;
        }
    };
    let candidate_text = match read_text(candidates_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("REFUSED io_error: {error}");
            return 2;
        }
    };
    let mut schedules = Vec::new();
    for token in &opts.schedules {
        match dsfb::Schedule::parse(token) {
            Some(schedule) => schedules.push(schedule),
            None => {
                eprintln!("REFUSED malformed: unknown schedule {token:?}");
                return 2;
            }
        }
    }
    let mode = match parse_engine_mode(&opts.engine_mode) {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("REFUSED malformed: {error}");
            return 2;
        }
    };
    let mut reference_outcomes = Vec::new();
    for schedule in &schedules {
        match incremental_serial_reference(
            &base_text,
            &candidate_text,
            *schedule,
            opts.max_steps,
            mode,
            &plan,
        ) {
            Ok(outcome) => reference_outcomes.push(outcome),
            Err(error) => {
                eprintln!("REFUSED {error}");
                return 1;
            }
        }
    }
    let mut samples = Vec::with_capacity(opts.iterations);
    let mut last: Option<(Vec<StrategyOutcome>, PoolSummary)> = None;
    let mut max_active_overall = 0usize;
    let mut spawned_max = 0usize;
    for run_index in 0..(opts.warmup + opts.iterations) {
        let started = Instant::now();
        let result = match run_strategies_parallel(
            &base_text,
            &candidate_text,
            &schedules,
            opts.max_steps,
            mode,
            &plan,
            Stagger::None,
        ) {
            Ok(result) => result,
            Err(error) => {
                eprintln!("REFUSED {error}");
                return 1;
            }
        };
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        for (outcome, reference) in result.0.iter().zip(reference_outcomes.iter()) {
            if outcome.digest != reference.digest
                || outcome.evidence_digest != reference.evidence_digest
            {
                eprintln!("REFUSED verification_failed: strategy benchmark digest differs");
                return 1;
            }
        }
        max_active_overall = max_active_overall.max(result.1.max_active);
        spawned_max = spawned_max.max(result.1.spawned_workers);
        if run_index >= opts.warmup {
            samples.push(elapsed_ms);
        }
        last = Some(result);
    }
    let (outcomes, pool) = last.expect("iterations > 0");
    let all_equal = outcomes.len() == reference_outcomes.len()
        && outcomes
            .iter()
            .zip(reference_outcomes.iter())
            .all(|(outcome, reference)| {
                outcome.digest == reference.digest
                    && outcome.evidence_digest == reference.evidence_digest
            });
    let summary = summarise(samples);
    let items = outcomes
        .iter()
        .map(strategy_outcome_json)
        .collect::<Vec<_>>()
        .join(",");
    let json = format!(
        "{{\"schema\":\"tekmerion.bounded-parallel-strategies-bench/1\",\"system\":{},\"candidates\":{},\"workers_requested\":{},\"workers_effective\":{},\"plan\":{},\"schedules\":{},\"warmup\":{},\"timing\":{},\"max_active_overall\":{},\"spawned_workers_max\":{},\"all_equal\":{},\"pool\":{},\"results\":[{}],\"process_peak_rss_kb\":{}}}",
        json_escape(system_path),
        json_escape(candidates_path),
        opts.workers,
        plan.max_workers,
        plan.to_json(),
        json_escape(&opts.schedules.join(",")),
        opts.warmup,
        summary.to_json(),
        max_active_overall,
        spawned_max,
        all_equal,
        pool.to_json(),
        items,
        peak_rss_kb()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "null".to_string())
    );
    println!("{json}");
    0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        std::process::exit(2);
    }
    let command = args[0].as_str();
    let rest = &args[1..];
    let code = match command {
        "selftest" => {
            if rest.is_empty() || rest == ["--json"] {
                run_selftest_command()
            } else {
                eprintln!("REFUSED malformed: unknown option {:?}", rest[0]);
                2
            }
        }
        "plan" => run_plan(rest),
        "solve" => run_solve(rest),
        "incremental" => run_incremental_command(rest),
        "strategies" => run_strategies_command(rest),
        "bench-sparse" => run_bench_sparse(rest),
        "bench-incremental" => run_bench_incremental(rest),
        "bench-strategies" => run_bench_strategies(rest),
        other => {
            eprintln!("REFUSED malformed: unknown command {other:?}");
            usage();
            2
        }
    };
    std::process::exit(code);
}

// ---------------------------------------------------------------------------
// Built-in Rust tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_is_bounded_and_fails_closed() {
        let plan = compute_worker_plan(43 * 1024, 4, 4096, 1024, 4096, 16).unwrap();
        assert_eq!(plan.max_workers, 4);
        assert!(plan.max_workers * plan.per_worker_memory_mb <= plan.memory_budget_mb);
        assert!(
            compute_worker_plan(43 * 1024, 99, 4096, 1024, 4096, 16)
                .unwrap()
                .clamped
        );
        assert!(compute_worker_plan(64 * 1024, 4, 16385, 1024, 16384, 16).is_err());
        assert!(compute_worker_plan(12287, 4, 4096, 1024, 4096, 16).is_err());
        assert!(compute_worker_plan(64 * 1024, 4, 4096, 8192, 4096, 16).is_err());
        assert!(compute_worker_plan(64 * 1024, 0, 4096, 1024, 4096, 16).is_err());
    }

    #[test]
    fn pool_is_deterministic_under_reverse_completion() {
        let plan = compute_worker_plan(43 * 1024, 4, 4096, 1024, 4096, 16).unwrap();
        let make_tasks =
            || -> Vec<(usize, String)> { (0..12usize).map(|i| (i, format!("r{i}"))).collect() };
        let run = |tasks: Vec<(usize, String)>, stagger: Stagger| {
            run_pool(tasks, &plan, stagger, |idx, (i, label)| {
                let value = dsfb::sha256_hex(format!("{i}:{label}:{idx}").as_bytes());
                (i, value)
            })
            .unwrap()
        };
        let serial_plan = compute_worker_plan(43 * 1024, 1, 4096, 1024, 4096, 16).unwrap();
        let serial = run_pool(
            make_tasks(),
            &serial_plan,
            Stagger::None,
            |idx, (i, label)| {
                let value = dsfb::sha256_hex(format!("{i}:{label}:{idx}").as_bytes());
                (i, value)
            },
        )
        .unwrap();
        let parallel = run_pool(
            make_tasks(),
            &plan,
            Stagger::TestReverseMicros(800),
            |idx, (i, label)| {
                let value = dsfb::sha256_hex(format!("{i}:{label}:{idx}").as_bytes());
                (i, value)
            },
        )
        .unwrap();
        assert_eq!(serial.results, parallel.results);
        assert!(parallel.summary.completion_order != (0..12).collect::<Vec<_>>());
        assert!(parallel.summary.max_active <= plan.max_workers);
        assert!(parallel.summary.max_active >= 2);
        assert_eq!(run(make_tasks(), Stagger::None).results, serial.results);
        // Production reverse-stagger delay remains valid but does not force a
        // synthetic completion order.
        let production = run_pool(
            make_tasks(),
            &plan,
            Stagger::ReverseMicros(800),
            |idx, (i, label)| {
                let value = dsfb::sha256_hex(format!("{i}:{label}:{idx}").as_bytes());
                (i, value)
            },
        )
        .unwrap();
        assert_eq!(serial.results, production.results);
        assert!(production.summary.max_active <= plan.max_workers);
    }

    #[test]
    fn max_active_never_exceeds_limit_under_any_scheduling() {
        let staggers = [
            Stagger::None,
            Stagger::ReverseMicros(50),
            Stagger::TestReverseMicros(50),
        ];
        for workers in 1..=4usize {
            let plan = compute_worker_plan(43 * 1024, workers, 4096, 1024, 4096, 16).unwrap();
            for stagger in staggers {
                let tasks: Vec<usize> = (0..16).collect();
                let run = run_pool(tasks, &plan, stagger, |_, i| {
                    std::thread::sleep(Duration::from_micros(20));
                    i
                })
                .unwrap();
                assert_eq!(run.results, (0..16).collect::<Vec<_>>());
                assert!(run.summary.max_active >= 1);
                assert!(
                    run.summary.max_active <= plan.max_workers,
                    "workers={workers} stagger={stagger:?} max_active={}",
                    run.summary.max_active
                );
                assert!(run.summary.spawned_workers <= plan.max_workers);
            }
        }
    }

    #[test]
    fn pool_task_local_state_does_not_leak() {
        let plan = compute_worker_plan(43 * 1024, 4, 4096, 1024, 4096, 16).unwrap();
        let tasks: Vec<usize> = (0..8).collect();
        let first = run_pool(tasks.clone(), &plan, Stagger::ReverseMicros(300), |_, i| {
            let mut local = vec![format!("sentinel-{i}")];
            local.push(format!("work-{i}"));
            (i, local.clone(), local.len())
        })
        .unwrap();
        let second = run_pool(tasks, &plan, Stagger::None, |_, i| {
            let mut local = vec![format!("sentinel-{i}")];
            local.push(format!("work-{i}"));
            (i, local.clone(), local.len())
        })
        .unwrap();
        assert_eq!(first.results, second.results);
        for (index, (i, local, len)) in first.results.iter().enumerate() {
            assert_eq!(*i, index);
            assert_eq!(local, &vec![format!("sentinel-{i}"), format!("work-{i}")]);
            assert_eq!(*len, 2);
        }
    }

    #[test]
    fn pool_reservation_and_bounds() {
        let plan = compute_worker_plan(43 * 1024, 4, 4096, 1024, 4096, 16).unwrap();
        let run = run_pool(
            (0..4).collect::<Vec<usize>>(),
            &plan,
            Stagger::None,
            |_, i| i * 2,
        )
        .unwrap();
        assert_eq!(run.results, vec![0, 2, 4, 6]);
        assert!(run.summary.spawned_workers <= plan.max_workers);
        assert!(run.summary.reserved_worker_memory_mb <= plan.memory_budget_mb);
        assert!(run.summary.max_active <= plan.max_workers);
        let mut bad = plan.clone();
        bad.max_workers = 8;
        assert!(run_pool(
            (0..8).collect::<Vec<usize>>(),
            &bad,
            Stagger::None,
            |_, i| i
        )
        .is_err());
    }

    #[test]
    fn modular_parallel_matches_serial_on_generated_system() {
        let text = sample_system_text(1);
        let system = sparse::parse_system(&text).unwrap();
        let plan1 = compute_worker_plan(43 * 1024, 1, 4096, 1024, 4096, 16).unwrap();
        let plan4 = compute_worker_plan(43 * 1024, 4, 4096, 1024, 4096, 16).unwrap();
        let limits = sparse::Limits::default();
        let serial =
            sparse_modular_parallel_outcome(&system, limits, &plan1, Stagger::None).unwrap();
        let parallel =
            sparse_modular_parallel_outcome(&system, limits, &plan4, Stagger::ReverseMicros(300))
                .unwrap();
        assert_eq!(serial.digest, parallel.digest);
        assert_eq!(serial.evidence_digest, parallel.evidence_digest);
        assert!(parallel.pool.max_active <= plan4.max_workers);
    }

    #[test]
    fn blocks_parallel_matches_serial_on_multi_block_system() {
        let system = sparse::parse_system(&sample_system_text(4)).unwrap();
        let plan1 = compute_worker_plan(43 * 1024, 1, 4096, 1024, 4096, 16).unwrap();
        let plan4 = compute_worker_plan(43 * 1024, 4, 4096, 1024, 4096, 16).unwrap();
        let limits = sparse::Limits::default();
        let serial = sparse_blocks_parallel_outcome(
            &system,
            sparse::Algorithm::Auto,
            limits,
            &plan1,
            Stagger::None,
        )
        .unwrap();
        let parallel = sparse_blocks_parallel_outcome(
            &system,
            sparse::Algorithm::Auto,
            limits,
            &plan4,
            Stagger::ReverseMicros(300),
        )
        .unwrap();
        assert_eq!(serial.digest, parallel.digest);
        assert_eq!(serial.evidence_digest, parallel.evidence_digest);
        assert_eq!(parallel.blocks, 4);
        assert!(parallel.pool.max_active >= 2);
    }

    #[test]
    fn incremental_parallel_matches_serial_and_deterministic() {
        let (base, candidates) = sample_incremental_texts();
        let plan1 = compute_worker_plan(43 * 1024, 1, 4096, 1024, 4096, 16).unwrap();
        let plan4 = compute_worker_plan(43 * 1024, 4, 4096, 1024, 4096, 16).unwrap();
        let schedule = dsfb::Schedule::Cost;
        let reference = incremental_serial_reference(
            &base,
            &candidates,
            schedule,
            usize::MAX,
            dsfb::EngineMode::Incremental,
            &plan1,
        )
        .unwrap();
        let parallel = run_incremental_parallel(
            &base,
            &candidates,
            schedule,
            usize::MAX,
            dsfb::EngineMode::Incremental,
            &plan4,
            Stagger::ReverseMicros(300),
        )
        .unwrap();
        assert_eq!(reference.digest, parallel.digest);
        assert_eq!(reference.evidence_digest, parallel.evidence_digest);
        assert!(parallel.run.certificate.is_some());
        assert!(parallel.pool.max_active <= plan4.max_workers);
    }

    #[test]
    fn cmp_helpers_match_exact_rational_order() {
        let a = dsfb::Rational::from_i64(-3);
        let b = dsfb::Rational::from_i64(2);
        assert_eq!(cmp_rat(&a, &b), Ordering::Less);
        assert_eq!(cmp_rat(&abs_rat(&a), &abs_rat(&b)), Ordering::Greater);
        let half = dsfb::Rational::new(
            dsfb::Rational::from_i64(1).numerator().clone(),
            dsfb::Rational::from_i64(2).numerator().clone(),
        )
        .unwrap();
        assert_eq!(cmp_rat(&half, &dsfb::Rational::from_i64(1)), Ordering::Less);
        assert_eq!(
            cmp_abs_ratio(&half, 1, &dsfb::Rational::from_i64(1), 2),
            Ordering::Equal
        );
    }

    #[test]
    fn selftest_reports_all_checks_ok() {
        let text = run_selftest().unwrap();
        assert!(text.contains("\"ok\":true"));
        assert!(text.contains("pool_deterministic_under_out_of_order_completion"));
    }
}
