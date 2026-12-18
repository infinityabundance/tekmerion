//! Standalone lifecycle performance probe (T11.116.15 / XCII.739).
//!
//! Drives committed standalone tools read-only via `#[path]` modules and
//! records per-stage wall time, process CPU time, peak RSS, current RSS, and
//! counting-allocator deltas around real committed tool calls:
//!
//! * `sparse` mode: `tools/sparse_linear_cert.rs` on a committed
//!   `tekmerion-sparse-system/v1` fixture (input framing validation, canonical
//!   parse, canonical semantic rebuild, connected-block construction, exact
//!   adaptive certificate solve, canonical certificate emission, independent
//!   exact certificate adjudication, and certificate write/read replay);
//! * `incremental` mode: `tools/incremental_dsfb.rs` on a committed
//!   incremental-DSFB system + candidates fixture (input framing validation,
//!   canonical parse, universe normalization, relationship row construction,
//!   obstruction-directed discovery/certificate extraction, canonical
//!   certificate emission, independent `tools/native_arith_check.rs`
//!   adjudication, and evidence JSON/certificate write/read replay).
//!
//! Stages that do not apply to a mode are emitted with
//! `status="not_applicable"`, all numeric fields `null`, and an explicit
//! reason.  No value is guessed or synthesized.  CPU time comes from
//! `getrusage(RUSAGE_SELF)` via libc FFI; peak RSS from `/proc/self/status`
//! `VmHWM`; allocations from a process-local counting global allocator.
//! Cache-miss counters are not produced here: the capture driver records
//! cachegrind/perf availability separately and marks them unmeasured when the
//! host tool cannot run.
//!
//! This probe does not modify `src/**`, any frozen artifact, or an existing
//! standalone tool.  It makes no HOL Light, kernel, coverage, reserve or
//! soundness claim.

#![allow(dead_code)]

#[path = "sparse_linear_cert.rs"]
mod sparse;

#[path = "incremental_dsfb.rs"]
mod dsfb;

#[path = "native_arith_check.rs"]
mod native_check;

use std::alloc::{GlobalAlloc, Layout, System};
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

// ---------------------------------------------------------------------------
// Counting global allocator (process-local; all included tool code uses it)
// ---------------------------------------------------------------------------

struct CountingAlloc;

static ALLOC_COUNT: AtomicU64 = AtomicU64::new(0);
static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);
static DEALLOC_COUNT: AtomicU64 = AtomicU64::new(0);
static REALLOC_COUNT: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        DEALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        System.dealloc(ptr, layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        REALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        System.realloc(ptr, layout, new_size)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        System.alloc_zeroed(layout)
    }
}

#[global_allocator]
static GLOBAL_ALLOC: CountingAlloc = CountingAlloc;

// ---------------------------------------------------------------------------
// Process CPU/RSS measurement helpers
// ---------------------------------------------------------------------------

#[repr(C)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i64,
}

#[repr(C)]
struct Rusage {
    ru_utime: Timeval,
    ru_stime: Timeval,
    ru_maxrss: i64,
    rest: [i64; 14],
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

const RUSAGE_SELF: i32 = 0;

fn cpu_times() -> (f64, f64) {
    let mut usage: MaybeUninit<Rusage> = MaybeUninit::uninit();
    let rc = unsafe { getrusage(RUSAGE_SELF, usage.as_mut_ptr()) };
    if rc != 0 {
        return (0.0, 0.0);
    }
    let usage = unsafe { usage.assume_init() };
    let user = usage.ru_utime.tv_sec as f64 + usage.ru_utime.tv_usec as f64 / 1_000_000.0;
    let sys = usage.ru_stime.tv_sec as f64 + usage.ru_stime.tv_usec as f64 / 1_000_000.0;
    (user, sys)
}

fn proc_status_kb(key: &str) -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            let token = rest.split_whitespace().next()?;
            return token.parse().ok();
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Minimal deterministic JSON output
// ---------------------------------------------------------------------------

fn json_escape(text: &str) -> String {
    let mut out = String::new();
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
    out
}

fn json_string(text: &str) -> String {
    format!("\"{}\"", json_escape(text))
}

fn json_number_f64(value: f64) -> String {
    if value.is_finite() {
        format!("{}", value)
    } else {
        "null".to_string()
    }
}

#[derive(Clone)]
enum MetricValue {
    Int(i128),
    Float(f64),
    Bool(bool),
    Text(String),
}

impl MetricValue {
    fn to_json(&self) -> String {
        match self {
            MetricValue::Int(v) => v.to_string(),
            MetricValue::Float(v) => json_number_f64(*v),
            MetricValue::Bool(v) => v.to_string(),
            MetricValue::Text(v) => json_string(v),
        }
    }
}

struct Stage {
    stage: &'static str,
    status: &'static str,
    wall_s: Option<f64>,
    cpu_user_s: Option<f64>,
    cpu_sys_s: Option<f64>,
    peak_rss_kb: Option<u64>,
    rss_kb: Option<u64>,
    allocations: Option<u64>,
    alloc_bytes: Option<u64>,
    deallocations: Option<u64>,
    method: String,
    reason: Option<String>,
}

impl Stage {
    fn to_json(&self) -> String {
        let opt_f = |v: Option<f64>| match v {
            Some(x) => json_number_f64(x),
            None => "null".to_string(),
        };
        let opt_u = |v: Option<u64>| match v {
            Some(x) => x.to_string(),
            None => "null".to_string(),
        };
        let reason = match &self.reason {
            Some(r) => json_string(r),
            None => "null".to_string(),
        };
        format!(
            "{{\"stage\":{},\"status\":{},\"wall_s\":{},\"cpu_user_s\":{},\
             \"cpu_sys_s\":{},\"peak_rss_kb\":{},\"rss_kb\":{},\"allocations\":{},\
             \"alloc_bytes\":{},\"deallocations\":{},\"method\":{},\"reason\":{}}}",
            json_string(self.stage),
            json_string(self.status),
            opt_f(self.wall_s),
            opt_f(self.cpu_user_s),
            opt_f(self.cpu_sys_s),
            opt_u(self.peak_rss_kb),
            opt_u(self.rss_kb),
            opt_u(self.allocations),
            opt_u(self.alloc_bytes),
            opt_u(self.deallocations),
            json_string(&self.method),
            reason
        )
    }
}

struct Metric {
    metric: String,
    value: Option<MetricValue>,
    unit: String,
    status: &'static str,
    method: String,
    reason: Option<String>,
}

impl Metric {
    fn to_json(&self) -> String {
        let value = match &self.value {
            Some(v) => v.to_json(),
            None => "null".to_string(),
        };
        let reason = match &self.reason {
            Some(r) => json_string(r),
            None => "null".to_string(),
        };
        format!(
            "{{\"metric\":{},\"value\":{},\"unit\":{},\"status\":{},\
             \"source\":\"probe\",\"method\":{},\"reason\":{}}}",
            json_string(&self.metric),
            value,
            json_string(&self.unit),
            json_string(self.status),
            json_string(&self.method),
            reason
        )
    }
}

struct Snapshot {
    instant: Instant,
    cpu_user: f64,
    cpu_sys: f64,
    allocs: u64,
    alloc_bytes: u64,
    deallocs: u64,
}

struct Recorder {
    started: Instant,
    last: Snapshot,
    stages: Vec<Stage>,
    metrics: Vec<Metric>,
}

impl Recorder {
    fn new(started: Instant) -> Recorder {
        let (cpu_user, cpu_sys) = cpu_times();
        let snapshot = Snapshot {
            instant: Instant::now(),
            cpu_user,
            cpu_sys,
            allocs: ALLOC_COUNT.load(Ordering::Relaxed),
            alloc_bytes: ALLOC_BYTES.load(Ordering::Relaxed),
            deallocs: DEALLOC_COUNT.load(Ordering::Relaxed),
        };
        Recorder {
            started,
            last: snapshot,
            stages: Vec::new(),
            metrics: Vec::new(),
        }
    }

    fn finish_measured(&mut self, stage: &'static str, method: &str) {
        // Snapshot before allocating the Stage struct / formatting method.
        let now = Instant::now();
        let (cpu_user, cpu_sys) = cpu_times();
        let allocs = ALLOC_COUNT.load(Ordering::Relaxed);
        let alloc_bytes = ALLOC_BYTES.load(Ordering::Relaxed);
        let deallocs = DEALLOC_COUNT.load(Ordering::Relaxed);
        let peak_rss = proc_status_kb("VmHWM:");
        let rss = proc_status_kb("VmRSS:");
        let wall = now.duration_since(self.last.instant).as_secs_f64();
        let d_user = (cpu_user - self.last.cpu_user).max(0.0);
        let d_sys = (cpu_sys - self.last.cpu_sys).max(0.0);
        let d_alloc = allocs.saturating_sub(self.last.allocs);
        let d_bytes = alloc_bytes.saturating_sub(self.last.alloc_bytes);
        let d_deallocs = deallocs.saturating_sub(self.last.deallocs);
        self.last = Snapshot {
            instant: now,
            cpu_user,
            cpu_sys,
            allocs,
            alloc_bytes,
            deallocs,
        };
        self.stages.push(Stage {
            stage,
            status: "measured",
            wall_s: Some(wall),
            cpu_user_s: Some(d_user),
            cpu_sys_s: Some(d_sys),
            peak_rss_kb: peak_rss,
            rss_kb: rss,
            allocations: Some(d_alloc),
            alloc_bytes: Some(d_bytes),
            deallocations: Some(d_deallocs),
            method: method.to_string(),
            reason: None,
        });
    }

    fn not_applicable(&mut self, stage: &'static str, reason: &str) {
        let now = Instant::now();
        let (cpu_user, cpu_sys) = cpu_times();
        self.last = Snapshot {
            instant: now,
            cpu_user,
            cpu_sys,
            allocs: ALLOC_COUNT.load(Ordering::Relaxed),
            alloc_bytes: ALLOC_BYTES.load(Ordering::Relaxed),
            deallocs: DEALLOC_COUNT.load(Ordering::Relaxed),
        };
        self.stages.push(Stage {
            stage,
            status: "not_applicable",
            wall_s: None,
            cpu_user_s: None,
            cpu_sys_s: None,
            peak_rss_kb: None,
            rss_kb: None,
            allocations: None,
            alloc_bytes: None,
            deallocations: None,
            method: "not applicable".to_string(),
            reason: Some(reason.to_string()),
        });
    }

    fn metric_int(&mut self, name: &str, value: i128, unit: &str, method: &str) {
        self.metrics.push(Metric {
            metric: name.to_string(),
            value: Some(MetricValue::Int(value)),
            unit: unit.to_string(),
            status: "measured",
            method: method.to_string(),
            reason: None,
        });
    }

    fn metric_u64(&mut self, name: &str, value: u64, unit: &str, method: &str) {
        self.metric_int(name, value as i128, unit, method);
    }

    fn metric_float(&mut self, name: &str, value: f64, unit: &str, method: &str) {
        self.metrics.push(Metric {
            metric: name.to_string(),
            value: Some(MetricValue::Float(value)),
            unit: unit.to_string(),
            status: "measured",
            method: method.to_string(),
            reason: None,
        });
    }

    fn metric_bool(&mut self, name: &str, value: bool, unit: &str, method: &str) {
        self.metrics.push(Metric {
            metric: name.to_string(),
            value: Some(MetricValue::Bool(value)),
            unit: unit.to_string(),
            status: "measured",
            method: method.to_string(),
            reason: None,
        });
    }

    fn metric_text(&mut self, name: &str, value: &str, unit: &str, method: &str) {
        self.metrics.push(Metric {
            metric: name.to_string(),
            value: Some(MetricValue::Text(value.to_string())),
            unit: unit.to_string(),
            status: "measured",
            method: method.to_string(),
            reason: None,
        });
    }

    fn metric_unmeasured(&mut self, name: &str, unit: &str, method: &str, reason: &str) {
        self.metrics.push(Metric {
            metric: name.to_string(),
            value: None,
            unit: unit.to_string(),
            status: "unmeasured",
            method: method.to_string(),
            reason: Some(reason.to_string()),
        });
    }

    fn render(&self, mode: &str) -> String {
        let stages = self
            .stages
            .iter()
            .map(|s| s.to_json())
            .collect::<Vec<_>>()
            .join(",");
        let metrics = self
            .metrics
            .iter()
            .map(|m| m.to_json())
            .collect::<Vec<_>>()
            .join(",");
        let (cpu_user, cpu_sys) = cpu_times();
        let peak_rss = proc_status_kb("VmHWM:")
            .map(|v| v.to_string())
            .unwrap_or_else(|| "null".to_string());
        let wall = self.started.elapsed().as_secs_f64();
        format!(
            "{{\"schema\":\"tekmerion.lifecycle-perf-probe/v1\",\"mode\":{},\
             \"stages\":[{}],\"metrics\":[{}],\
             \"resource\":{{\"wall_s\":{},\"cpu_user_s\":{},\"cpu_sys_s\":{},\
             \"peak_rss_kb\":{},\"allocations\":{},\"alloc_bytes\":{},\"reallocations\":{}}}}}",
            json_string(mode),
            stages,
            metrics,
            json_number_f64(wall),
            json_number_f64(cpu_user),
            json_number_f64(cpu_sys),
            peak_rss,
            ALLOC_COUNT.load(Ordering::Relaxed),
            ALLOC_BYTES.load(Ordering::Relaxed),
            REALLOC_COUNT.load(Ordering::Relaxed)
        )
    }
}

// ---------------------------------------------------------------------------
// Exact bit length from canonical decimal representation
// ---------------------------------------------------------------------------

fn bit_length_decimal(text: &str) -> u64 {
    let trimmed = text.trim_start_matches('-');
    let mut digits: Vec<u8> = trimmed.bytes().map(|b| b - b'0').collect();
    if digits.is_empty() || digits.iter().all(|&d| d == 0) {
        return 0;
    }
    let mut bits = 0u64;
    while !digits.is_empty() && !(digits.len() == 1 && digits[0] == 0) {
        let mut carry = 0u32;
        let mut next = Vec::with_capacity(digits.len());
        for &d in &digits {
            let value = carry * 10 + d as u32;
            let q = value / 2;
            carry = value % 2;
            if !next.is_empty() || q != 0 {
                next.push(q as u8);
            }
        }
        digits = next;
        bits += 1;
    }
    bits
}

fn coefficient_bit_stats<T: std::fmt::Display>(values: &[T]) -> (u64, u64, u64) {
    let mut max_bits = 0u64;
    let mut min_bits = u64::MAX;
    let mut nonzero = 0u64;
    for value in values {
        let text = value.to_string();
        if text == "0" {
            continue;
        }
        nonzero += 1;
        let bits = bit_length_decimal(&text);
        if bits > max_bits {
            max_bits = bits;
        }
        if bits < min_bits {
            min_bits = bits;
        }
    }
    if nonzero == 0 {
        (0, 0, 0)
    } else {
        (max_bits, min_bits, nonzero)
    }
}

fn rational_bit_max(rational: &sparse::Rational) -> u64 {
    let num = bit_length_decimal(&rational.numerator().to_string());
    let den = bit_length_decimal(&rational.denominator().to_string());
    num.max(den)
}

fn dsfb_rational_bit_max(rational: &dsfb::Rational) -> u64 {
    let num = bit_length_decimal(&format!("{}", rational.numerator()));
    let den = bit_length_decimal(&format!("{}", rational.denominator()));
    num.max(den)
}

// ---------------------------------------------------------------------------
// Raw canonical text framing validation (no parse; "input_validation" stage)
// ---------------------------------------------------------------------------

fn validate_lf_document<'a>(text: &'a str, label: &str) -> Result<Vec<&'a str>, String> {
    if text.is_empty() {
        return Err(format!("{label}: empty input"));
    }
    if text.contains('\r') {
        return Err(format!("{label}: carriage return is not permitted"));
    }
    if !text.ends_with('\n') {
        return Err(format!("{label}: missing trailing newline"));
    }
    let body = &text[..text.len() - 1];
    let lines: Vec<&str> = body.split('\n').collect();
    for (index, line) in lines.iter().enumerate() {
        if line.is_empty() {
            return Err(format!("{label}: blank line at {}", index + 1));
        }
    }
    Ok(lines)
}

fn validate_system_framing(text: &str, label: &str) -> Result<(), String> {
    let lines = validate_lf_document(text, label)?;
    if lines.len() < 5 {
        return Err(format!("{label}: system document is too short"));
    }
    if lines[0] != sparse::SYSTEM_HEADER {
        return Err(format!("{label}: unexpected system header {:?}", lines[0]));
    }
    if lines[1] != sparse::SYSTEM_CLAIM {
        return Err(format!("{label}: unexpected system claim {:?}", lines[1]));
    }
    if !lines[2].starts_with("dims=") || lines[2].matches('x').count() != 1 {
        return Err(format!("{label}: bad dims line {:?}", lines[2]));
    }
    if !lines[3].starts_with("target ") {
        return Err(format!("{label}: expected target line"));
    }
    for (offset, line) in lines[4..].iter().enumerate() {
        let prefix = format!("fact=f{offset} ");
        if !line.starts_with(&prefix) {
            return Err(format!("{label}: expected fact line prefix {prefix:?}"));
        }
    }
    Ok(())
}

fn validate_candidates_framing(text: &str, label: &str) -> Result<(), String> {
    let lines = validate_lf_document(text, label)?;
    if lines.len() < 4 {
        return Err(format!("{label}: candidates document is too short"));
    }
    if lines[0] != dsfb::CANDIDATE_HEADER {
        return Err(format!(
            "{label}: unexpected candidates header {:?}",
            lines[0]
        ));
    }
    if lines[1] != dsfb::CANDIDATE_CLAIM {
        return Err(format!(
            "{label}: unexpected candidates claim {:?}",
            lines[1]
        ));
    }
    if !lines[2].starts_with("count=") {
        return Err(format!("{label}: expected count line"));
    }
    for (offset, line) in lines[3..].iter().enumerate() {
        let prefix = format!("candidate=c{offset} ");
        if !line.starts_with(&prefix) {
            return Err(format!("{label}: expected candidate prefix {prefix:?}"));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Sparse-linear-certificate lifecycle run
// ---------------------------------------------------------------------------

fn run_sparse(rec: &mut Recorder, system_path: &str, cert_out: Option<&str>) -> Result<(), String> {
    // input_validation
    let raw = std::fs::read(system_path).map_err(|error| format!("read {system_path}: {error}"))?;
    let text =
        String::from_utf8(raw.clone()).map_err(|_| format!("{system_path}: not valid UTF-8"))?;
    validate_system_framing(&text, system_path)?;
    let input_sha = sparse::sha256_hex(&raw);
    let input_bytes = raw.len();
    rec.finish_measured(
        "input_validation",
        "probe raw LF/header/claim/dims/target/fact framing validation + file read + SHA-256 (tools/lifecycle_perf_probe.rs)",
    );
    rec.metric_u64(
        "input_file_bytes",
        input_bytes as u64,
        "bytes",
        "probe file read",
    );
    rec.metric_text(
        "input_file_sha256",
        &input_sha,
        "sha256",
        "probe SHA-256 of input bytes",
    );

    // decode
    let system = match sparse::parse_system(&text) {
        Ok(value) => value,
        Err(refusal) => return Err(format!("sparse parse_system refused: {refusal}")),
    };
    rec.finish_measured(
        "decode",
        "tools/sparse_linear_cert.rs parse_system (canonical grammar/dims/forms parser)",
    );
    rec.metric_u64(
        "decoded_facts",
        system.facts.len() as u64,
        "facts",
        "parse_system",
    );
    rec.metric_u64(
        "decoded_atoms",
        system.atoms.len() as u64,
        "atoms",
        "parse_system",
    );

    // semantics_normalise
    let declared = (system.facts.len(), system.columns());
    let rebuilt =
        sparse::System::from_parts(system.target.clone(), system.facts.clone(), Some(declared))
            .map_err(|refusal| format!("System::from_parts refused: {refusal}"))?;
    if rebuilt.matrix.rows != system.matrix.rows
        || rebuilt.matrix.cols != system.matrix.cols
        || rebuilt.matrix.nnz() != system.matrix.nnz()
        || rebuilt.atoms != system.atoms
    {
        return Err("canonical semantics rebuild disagrees with decoded system".to_string());
    }
    let input_bit_max = {
        let mut maximum = rational_bit_max(system.target.constant());
        for (_, coeff) in system.target.terms() {
            maximum = maximum.max(rational_bit_max(coeff));
        }
        for fact in &system.facts {
            maximum = maximum.max(rational_bit_max(fact.constant()));
            for (_, coeff) in fact.terms() {
                maximum = maximum.max(rational_bit_max(coeff));
            }
        }
        maximum
    };
    rec.finish_measured(
        "semantics_normalise",
        "probe canonical System::from_parts rebuild and matrix/atom equality check",
    );
    rec.metric_u64(
        "input_coefficient_bit_length_max",
        input_bit_max,
        "bits",
        "max exact bit length over parsed target/fact rational numerators and denominators",
    );
    rec.metric_u64(
        "matrix_rows",
        system.matrix.rows as u64,
        "rows",
        "canonical MatrixSystem rows",
    );
    rec.metric_u64(
        "matrix_cols",
        system.matrix.cols as u64,
        "cols",
        "canonical MatrixSystem cols (facts)",
    );
    rec.metric_u64(
        "matrix_nnz",
        system.matrix.nnz(),
        "nonzeros",
        "MatrixSystem::nnz",
    );
    let density = if system.matrix.rows > 0 && system.matrix.cols > 0 {
        system.matrix.nnz() as f64 / (system.matrix.rows as f64 * system.matrix.cols as f64)
    } else {
        0.0
    };
    rec.metric_float(
        "matrix_density",
        density,
        "fraction_of_entries",
        "matrix_nnz / (matrix_rows * matrix_cols), exact integer counts",
    );

    // relationships_construct_canonicalise
    let blocks = sparse::connected_blocks_pub(&system.matrix);
    let mut covered_cols = 0usize;
    let mut max_block_rows = 0usize;
    let mut max_block_cols = 0usize;
    for (rows, cols) in &blocks {
        covered_cols += cols.len();
        max_block_rows = max_block_rows.max(rows.len());
        max_block_cols = max_block_cols.max(cols.len());
        let _ = sparse::submatrix_pub(&system.matrix, rows, cols);
    }
    if covered_cols != system.matrix.cols {
        return Err("connected block decomposition does not cover all columns".to_string());
    }
    rec.finish_measured(
        "relationships_construct_canonicalise",
        "tools/sparse_linear_cert.rs connected_blocks_pub + submatrix_pub canonical block decomposition",
    );
    rec.metric_u64(
        "blocks",
        blocks.len() as u64,
        "blocks",
        "connected_blocks_pub",
    );
    rec.metric_u64(
        "max_block_rows",
        max_block_rows as u64,
        "rows",
        "connected_blocks_pub",
    );
    rec.metric_u64(
        "max_block_cols",
        max_block_cols as u64,
        "cols",
        "connected_blocks_pub",
    );

    // certificate_eliminate_reconstruct
    let solution;
    let stats;
    match sparse::solve_system(
        &system,
        sparse::Algorithm::Auto,
        false,
        sparse::Limits::default(),
    ) {
        Ok((sol, st)) => {
            solution = sol;
            stats = st;
        }
        Err(refusal) => return Err(format!("sparse solve_system refused: {refusal}")),
    }
    let (coeff_bits_max, coeff_bits_min, coeff_nonzero) = coefficient_bit_stats(&solution.coeffs);
    let scale_bits = bit_length_decimal(&solution.scale.to_string());
    rec.finish_measured(
        "certificate_eliminate_reconstruct",
        "tools/sparse_linear_cert.rs solve_system(Algorithm::Auto) exact adaptive sparse elimination + scaling",
    );
    rec.metric_text("solver", &stats.solver, "name", "SolveStats.solver");
    rec.metric_bool(
        "solver_fallback_used",
        stats.fallback_used,
        "bool",
        "SolveStats.fallback_used",
    );
    rec.metric_u64(
        "solve_blocks",
        stats.blocks as u64,
        "blocks",
        "SolveStats.blocks",
    );
    rec.metric_u64("solve_rows", stats.rows as u64, "rows", "SolveStats.rows");
    rec.metric_u64("solve_cols", stats.cols as u64, "cols", "SolveStats.cols");
    rec.metric_u64(
        "solve_nnz_initial",
        stats.nnz_initial,
        "nonzeros",
        "SolveStats.nnz_initial",
    );
    rec.metric_u64(
        "eliminations",
        stats.eliminations,
        "operations",
        "SolveStats.eliminations",
    );
    rec.metric_u64("fill_ins", stats.fill_ins, "entries", "SolveStats.fill_ins");
    rec.metric_float(
        "fill_in_per_initial_nnz",
        if stats.nnz_initial > 0 {
            stats.fill_ins as f64 / stats.nnz_initial as f64
        } else {
            0.0
        },
        "ratio",
        "fill_ins / nnz_initial from SolveStats",
    );
    rec.metric_u64("pivots", stats.pivots, "pivots", "SolveStats.pivots");
    rec.metric_u64(
        "primes_used",
        stats.primes_used as u64,
        "primes",
        "SolveStats.primes_used",
    );
    rec.metric_u64(
        "reconstruction_attempts",
        stats.reconstruction_attempts,
        "attempts",
        "SolveStats.reconstruction_attempts",
    );
    rec.metric_u64(
        "exact_verification_passes",
        stats.exact_verification_passes,
        "passes",
        "SolveStats.exact_verification_passes",
    );
    rec.metric_u64(
        "markowitz_estimate",
        stats.markowitz_estimate,
        "work_estimate",
        "SolveStats.markowitz_estimate",
    );
    rec.metric_u64(
        "solution_nonzero_coeffs",
        solution.nonzero_coeffs as u64,
        "coefficients",
        "ScaledSolution.nonzero_coeffs",
    );
    rec.metric_u64(
        "certificate_scale_bit_length",
        scale_bits,
        "bits",
        "ExactInt::to_string exact bit length",
    );
    rec.metric_u64(
        "certificate_coefficient_bit_length_max",
        coeff_bits_max,
        "bits",
        "exact bit length of nonzero emitted certificate coefficients",
    );
    rec.metric_u64(
        "certificate_coefficient_bit_length_min",
        coeff_bits_min,
        "bits",
        "exact bit length of nonzero emitted certificate coefficients",
    );
    rec.metric_u64(
        "certificate_nonzero_coeffs",
        coeff_nonzero,
        "coefficients",
        "nonzero emitted certificate coefficients",
    );

    // obstruction_discovery_search (not applicable to supplied-system solve)
    rec.not_applicable(
        "obstruction_discovery_search",
        "sparse_linear_cert solves a supplied canonical system; no obstruction/candidate discovery search is performed (see incremental_dsfb run for that stage)",
    );

    // proof_emit
    let cert_text = sparse::certificate_text(
        &system.target,
        &system.facts,
        &solution.scale,
        &solution.coeffs,
    );
    let cert_sha = sparse::sha256_hex(cert_text.as_bytes());
    let cert_bytes = cert_text.len();
    rec.finish_measured(
        "proof_emit",
        "tools/sparse_linear_cert.rs certificate_text canonical payload + SHA-256 digest emission",
    );
    rec.metric_u64(
        "certificate_bytes",
        cert_bytes as u64,
        "bytes",
        "certificate_text length",
    );
    rec.metric_text(
        "certificate_sha256",
        &cert_sha,
        "sha256",
        "SHA-256 of full emitted certificate text",
    );

    // kernel_init_adjudicate
    let verified = match sparse::verify_certificate_text(&cert_text, Some(&system)) {
        Ok(value) => value,
        Err(refusal) => return Err(format!("verify_certificate_text refused: {refusal}")),
    };
    rec.finish_measured(
        "kernel_init_adjudicate",
        "tools/sparse_linear_cert.rs verify_certificate_text independent exact rational replay (isolated verifier, not HOL kernel)",
    );
    rec.metric_bool(
        "certificate_verified",
        true,
        "bool",
        "verify_certificate_text returned Ok",
    );
    rec.metric_text(
        "certificate_digest",
        &verified.digest,
        "sha256",
        "Verified.digest",
    );
    rec.metric_u64(
        "certificate_payload_bytes",
        verified.payload_bytes as u64,
        "bytes",
        "Verified.payload_bytes",
    );
    rec.metric_u64(
        "certificate_verified_facts",
        verified.facts as u64,
        "facts",
        "Verified.facts",
    );
    rec.metric_u64(
        "certificate_verified_atoms",
        verified.atoms as u64,
        "atoms",
        "Verified.atoms",
    );
    rec.metric_u64(
        "certificate_residual_rows",
        verified.residual_rows as u64,
        "rows",
        "Verified.residual_rows",
    );
    rec.metric_u64(
        "certificate_verified_nonzero_coeffs",
        verified.nonzero_coeffs as u64,
        "coefficients",
        "Verified.nonzero_coeffs",
    );

    // evidence_serialise_replay
    let (replay_ok, written_bytes) = if let Some(path) = cert_out {
        std::fs::write(path, cert_text.as_bytes())
            .map_err(|error| format!("write {path}: {error}"))?;
        let reread =
            std::fs::read_to_string(path).map_err(|error| format!("read back {path}: {error}"))?;
        if reread != cert_text {
            return Err("replayed certificate bytes differ from emitted certificate".to_string());
        }
        let parsed = sparse::parse_certificate(&reread)
            .map_err(|refusal| format!("replayed certificate parse refused: {refusal}"))?;
        let re_sha = sparse::sha256_hex(reread.as_bytes());
        (
            parsed.digest == verified.digest && re_sha == cert_sha,
            reread.len(),
        )
    } else {
        let parsed = sparse::parse_certificate(&cert_text)
            .map_err(|refusal| format!("certificate canonical parse refused: {refusal}"))?;
        (parsed.digest == verified.digest, cert_text.len())
    };
    if !replay_ok {
        return Err("certificate evidence replay/digest check failed".to_string());
    }
    rec.finish_measured(
        "evidence_serialise_replay",
        "probe certificate write + read-back + canonical parse_certificate digest replay",
    );
    rec.metric_u64(
        "evidence_replay_bytes",
        written_bytes as u64,
        "bytes",
        "replayed certificate bytes",
    );
    rec.metric_bool(
        "evidence_replay_ok",
        replay_ok,
        "bool",
        "byte equality + canonical parse digest replay",
    );

    // Cache misses are not a probe capability; record explicit unmeasured state.
    rec.metric_unmeasured(
        "cache_misses",
        "events",
        "none (perf/cachegrind unavailable on host; see capture tool_availability)",
        "cache-miss counters require perf or cachegrind, neither runs on this host; no cache-miss value is claimed",
    );

    Ok(())
}

// ---------------------------------------------------------------------------
// Incremental-DSFB lifecycle run
// ---------------------------------------------------------------------------

fn run_incremental(
    rec: &mut Recorder,
    system_path: &str,
    candidates_path: &str,
    cert_out: Option<&str>,
    evidence_out: Option<&str>,
) -> Result<(), String> {
    // input_validation
    let system_raw =
        std::fs::read(system_path).map_err(|error| format!("read {system_path}: {error}"))?;
    let candidates_raw = std::fs::read(candidates_path)
        .map_err(|error| format!("read {candidates_path}: {error}"))?;
    let system_text = String::from_utf8(system_raw.clone())
        .map_err(|_| format!("{system_path}: not valid UTF-8"))?;
    let candidates_text = String::from_utf8(candidates_raw.clone())
        .map_err(|_| format!("{candidates_path}: not valid UTF-8"))?;
    validate_system_framing(&system_text, system_path)?;
    validate_candidates_framing(&candidates_text, candidates_path)?;
    let system_sha = dsfb::sha256_hex(&system_raw);
    let candidates_sha = dsfb::sha256_hex(&candidates_raw);
    rec.finish_measured(
        "input_validation",
        "probe raw LF/header/claim/dims/target/fact and candidate framing validation + file reads + SHA-256 (tools/lifecycle_perf_probe.rs)",
    );
    rec.metric_u64(
        "system_file_bytes",
        system_raw.len() as u64,
        "bytes",
        "probe file read",
    );
    rec.metric_text(
        "system_file_sha256",
        &system_sha,
        "sha256",
        "probe SHA-256 of system bytes",
    );
    rec.metric_u64(
        "candidates_file_bytes",
        candidates_raw.len() as u64,
        "bytes",
        "probe file read",
    );
    rec.metric_text(
        "candidates_file_sha256",
        &candidates_sha,
        "sha256",
        "probe SHA-256 of candidates bytes",
    );

    // decode
    let base = match dsfb::parse_system(&system_text) {
        Ok(value) => value,
        Err(refusal) => return Err(format!("incremental parse_system refused: {refusal}")),
    };
    let candidates = match dsfb::parse_candidates(&candidates_text) {
        Ok(value) => value,
        Err(refusal) => return Err(format!("incremental parse_candidates refused: {refusal}")),
    };
    rec.finish_measured(
        "decode",
        "tools/incremental_dsfb.rs parse_system + parse_candidates canonical grammar parsers",
    );
    rec.metric_u64(
        "decoded_base_facts",
        base.facts.len() as u64,
        "facts",
        "ParsedBase.facts",
    );
    rec.metric_u64(
        "decoded_candidates",
        candidates.len() as u64,
        "candidates",
        "parse_candidates",
    );

    // semantics_normalise
    let universe = dsfb::Universe::build(&base, &candidates);
    rec.finish_measured(
        "semantics_normalise",
        "tools/incremental_dsfb.rs Universe::build canonical atom universe and column index",
    );
    rec.metric_u64(
        "universe_atoms",
        universe.atoms.len() as u64,
        "atoms",
        "Universe.atoms",
    );
    rec.metric_u64(
        "universe_cols",
        universe.cols as u64,
        "cols",
        "Universe.cols",
    );
    rec.metric_bool(
        "universe_has_constant_column",
        universe.include_constant,
        "bool",
        "Universe.include_constant",
    );

    // relationships_construct_canonicalise
    let target_row = universe.row_of_form(&base.target);
    let base_rows: Vec<dsfb::Row> = base
        .facts
        .iter()
        .map(|form| universe.row_of_form(form))
        .collect();
    let candidate_rows: Vec<dsfb::Row> = candidates
        .iter()
        .map(|candidate| universe.row_of_form(&candidate.form))
        .collect();
    let base_row_nnz: usize = base_rows.iter().map(|row| row.len()).sum();
    let candidate_row_nnz: usize = candidate_rows.iter().map(|row| row.len()).sum();
    let mut input_bit_max = 0u64;
    for form in std::iter::once(&base.target).chain(base.facts.iter()) {
        input_bit_max = input_bit_max.max(dsfb_rational_bit_max(form.constant()));
        for (_, coeff) in form.terms() {
            input_bit_max = input_bit_max.max(dsfb_rational_bit_max(coeff));
        }
    }
    for candidate in &candidates {
        input_bit_max = input_bit_max.max(dsfb_rational_bit_max(candidate.form.constant()));
        for (_, coeff) in candidate.form.terms() {
            input_bit_max = input_bit_max.max(dsfb_rational_bit_max(coeff));
        }
    }
    rec.finish_measured(
        "relationships_construct_canonicalise",
        "tools/incremental_dsfb.rs Universe::row_of_form for target/base/candidate relationship rows",
    );
    rec.metric_u64(
        "target_row_nnz",
        target_row.len() as u64,
        "nonzeros",
        "Universe::row_of_form",
    );
    rec.metric_u64(
        "base_relationship_row_nnz",
        base_row_nnz as u64,
        "nonzeros",
        "sum of Universe::row_of_form nonzeros over base facts",
    );
    rec.metric_u64(
        "candidate_relationship_row_nnz",
        candidate_row_nnz as u64,
        "nonzeros",
        "sum of Universe::row_of_form nonzeros over candidate rows",
    );
    rec.metric_u64(
        "input_coefficient_bit_length_max",
        input_bit_max,
        "bits",
        "max exact bit length over parsed base+candidate rational numerators and denominators",
    );

    // certificate_eliminate_reconstruct (not applicable here; inside discovery search)
    rec.not_applicable(
        "certificate_eliminate_reconstruct",
        "the incremental engine extracts the final certificate inside obstruction_discovery_search; independent elimination metrics are measured in the sparse_linear_cert fold4 run",
    );

    // obstruction_discovery_search
    let target = base.target.clone();
    let prepared = dsfb::Prepared {
        universe,
        base,
        candidates,
    };
    let result = dsfb::run_with_mode(
        prepared,
        dsfb::Schedule::Cost,
        usize::MAX,
        dsfb::EngineMode::Incremental,
    );
    if let Some(refusal) = &result.refusal {
        return Err(format!("incremental_dsfb refused: {refusal}"));
    }
    let certificate = match &result.certificate {
        Some(cert) => cert,
        None => return Err("incremental_dsfb produced no certificate".to_string()),
    };
    let (coeff_bits_max, coeff_bits_min, coeff_nonzero) =
        coefficient_bit_stats(&certificate.coeffs);
    let scale_bits = bit_length_decimal(&format!("{}", certificate.scale));
    rec.finish_measured(
        "obstruction_discovery_search",
        "tools/incremental_dsfb.rs run_with_mode(incremental, Schedule::Cost) obstruction-directed candidate search, basis updates, certificate extraction and exact verification",
    );
    rec.metric_u64(
        "candidates_accepted",
        result.accepted.len() as u64,
        "candidates",
        "RunResult.accepted",
    );
    rec.metric_u64(
        "candidates_rejected_irrelevant",
        result.rejected_irrelevant,
        "candidates",
        "RunResult.rejected_irrelevant",
    );
    rec.metric_u64(
        "discovery_steps",
        result.steps.len() as u64,
        "steps",
        "RunResult.steps",
    );
    rec.metric_u64(
        "final_rank",
        result.final_rank as u64,
        "rank",
        "RunResult.final_rank",
    );
    rec.metric_u64(
        "final_nullspace_dim",
        result.final_nullspace_dim as u64,
        "dimension",
        "RunResult.final_nullspace_dim",
    );
    rec.metric_u64(
        "witness_checks",
        result.witness_checked,
        "checks",
        "RunResult.witness_checked",
    );
    rec.metric_u64(
        "ops_total_terms",
        result.ops.total_terms(),
        "terms",
        "Ops::total_terms",
    );
    rec.metric_u64(
        "ops_row_reductions",
        result.ops.row_reductions,
        "operations",
        "Ops.row_reductions",
    );
    rec.metric_u64(
        "ops_row_reduce_terms",
        result.ops.reduce_terms,
        "terms",
        "Ops.reduce_terms",
    );
    rec.metric_u64(
        "ops_basis_updates",
        result.ops.basis_updates,
        "operations",
        "Ops.basis_updates",
    );
    rec.metric_u64(
        "ops_nullspace_updates",
        result.ops.nullspace_updates,
        "operations",
        "Ops.nullspace_updates",
    );
    rec.metric_u64(
        "ops_exact_verifications",
        result.ops.exact_verifications,
        "operations",
        "Ops.exact_verifications",
    );
    rec.metric_u64(
        "ops_full_recomputes",
        result.ops.full_recomputes,
        "operations",
        "Ops.full_recomputes",
    );
    rec.metric_u64(
        "certificate_nonzero_coeffs",
        certificate.nonzero_coeffs as u64,
        "coefficients",
        "CertificateResult.nonzero_coeffs",
    );
    rec.metric_u64(
        "certificate_coefficient_bit_length_max",
        coeff_bits_max,
        "bits",
        "exact bit length of nonzero emitted certificate coefficients",
    );
    rec.metric_u64(
        "certificate_coefficient_bit_length_min",
        coeff_bits_min,
        "bits",
        "exact bit length of nonzero emitted certificate coefficients",
    );
    rec.metric_u64(
        "certificate_scale_bit_length",
        scale_bits,
        "bits",
        "ExactInt canonical decimal exact bit length",
    );
    rec.metric_u64(
        "certificate_nonzero_coeffs_from_scan",
        coeff_nonzero,
        "coefficients",
        "nonzero emitted certificate coefficients",
    );

    // proof_emit
    let rebuilt = dsfb::certificate_text(
        &target,
        &certificate.facts,
        &certificate.scale,
        &certificate.coeffs,
    );
    if rebuilt != certificate.text {
        return Err(
            "reconstructed canonical certificate text differs from run certificate".to_string(),
        );
    }
    let cert_sha = dsfb::sha256_hex(certificate.text.as_bytes());
    let cert_bytes = certificate.text.len();
    rec.finish_measured(
        "proof_emit",
        "tools/incremental_dsfb.rs certificate_text canonical payload reconstruction checked byte-equal to produced certificate",
    );
    rec.metric_u64(
        "certificate_bytes",
        cert_bytes as u64,
        "bytes",
        "certificate text length",
    );
    rec.metric_u64(
        "certificate_payload_bytes",
        certificate.payload_bytes as u64,
        "bytes",
        "CertificateResult.payload_bytes",
    );
    rec.metric_text(
        "certificate_digest",
        &certificate.digest,
        "sha256",
        "CertificateResult.digest",
    );
    rec.metric_text(
        "certificate_sha256",
        &cert_sha,
        "sha256",
        "SHA-256 of full emitted certificate text",
    );
    rec.metric_u64(
        "certificate_forms_terms_checked",
        certificate.forms_terms_checked as u64,
        "terms",
        "CertificateResult.forms_terms_checked",
    );
    rec.metric_u64(
        "certificate_residual_rows",
        certificate.residual_rows as u64,
        "rows",
        "CertificateResult.residual_rows",
    );

    // kernel_init_adjudicate (independent exact verifier, not HOL kernel)
    let verified = match native_check::verify_text(&certificate.text) {
        Ok(value) => value,
        Err(refusal) => return Err(format!("native_arith_check verify_text refused: {refusal}")),
    };
    let digest_match = verified.digest == certificate.digest;
    if !digest_match {
        return Err(
            "independent native verifier digest differs from emitted certificate".to_string(),
        );
    }
    rec.finish_measured(
        "kernel_init_adjudicate",
        "tools/native_arith_check.rs verify_text independent exact identity/digest replay (isolated verifier, not HOL kernel)",
    );
    rec.metric_bool(
        "certificate_verified",
        true,
        "bool",
        "native_check::verify_text returned Ok",
    );
    rec.metric_bool(
        "independent_verifier_digest_match",
        digest_match,
        "bool",
        "native_arith_check digest equals emitted certificate digest",
    );
    rec.metric_text(
        "independent_verifier_scale",
        &verified.scale,
        "integer",
        "native_check::Verified.scale",
    );
    rec.metric_u64(
        "independent_verifier_facts",
        verified.facts as u64,
        "facts",
        "native_check::Verified.facts",
    );
    rec.metric_u64(
        "independent_verifier_atoms",
        verified.atoms as u64,
        "atoms",
        "native_check::Verified.atoms",
    );
    rec.metric_u64(
        "independent_verifier_payload_bytes",
        verified.payload_bytes as u64,
        "bytes",
        "native_check::Verified.payload_bytes",
    );

    // evidence_serialise_replay
    let evidence_json =
        dsfb::run_json(&result, dsfb::Schedule::Cost, dsfb::EngineMode::Incremental);
    let evidence_sha = dsfb::sha256_hex(evidence_json.as_bytes());
    let evidence_bytes = evidence_json.len();
    if let Some(path) = cert_out {
        std::fs::write(path, certificate.text.as_bytes())
            .map_err(|error| format!("write {path}: {error}"))?;
    }
    if let Some(path) = evidence_out {
        std::fs::write(path, evidence_json.as_bytes())
            .map_err(|error| format!("write {path}: {error}"))?;
    }
    let replay_ok = if let (Some(cert_path), Some(evidence_path)) = (cert_out, evidence_out) {
        let cert_read = std::fs::read_to_string(cert_path)
            .map_err(|error| format!("read back {cert_path}: {error}"))?;
        let evidence_read = std::fs::read_to_string(evidence_path)
            .map_err(|error| format!("read back {evidence_path}: {error}"))?;
        let cert_re_sha = dsfb::sha256_hex(cert_read.as_bytes());
        let evidence_re_sha = dsfb::sha256_hex(evidence_read.as_bytes());
        cert_read == certificate.text
            && evidence_read == evidence_json
            && cert_re_sha == cert_sha
            && evidence_re_sha == evidence_sha
    } else {
        !certificate.text.is_empty() && !evidence_json.is_empty()
    };
    if !replay_ok {
        return Err("evidence serialise/replay byte or digest mismatch".to_string());
    }
    rec.finish_measured(
        "evidence_serialise_replay",
        "tools/incremental_dsfb.rs run_json evidence + certificate write/read-back byte and SHA-256 replay (not a re-solve)",
    );
    rec.metric_u64(
        "evidence_json_bytes",
        evidence_bytes as u64,
        "bytes",
        "run_json evidence length",
    );
    rec.metric_text(
        "evidence_json_sha256",
        &evidence_sha,
        "sha256",
        "SHA-256 of serialized run_json evidence",
    );
    rec.metric_bool(
        "evidence_replay_ok",
        replay_ok,
        "bool",
        "byte equality + SHA-256 replay of written evidence/certificate",
    );

    rec.metric_unmeasured(
        "cache_misses",
        "events",
        "none (perf/cachegrind unavailable on host; see capture tool_availability)",
        "cache-miss counters require perf or cachegrind, neither runs on this host; no cache-miss value is claimed",
    );

    Ok(())
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn usage() -> i32 {
    eprintln!("usage:");
    eprintln!("  lifecycle_perf_probe sparse <system> [--cert-out PATH]");
    eprintln!(
        "  lifecycle_perf_probe incremental <system> <candidates> [--cert-out PATH] [--evidence-out PATH]"
    );
    2
}

fn main() {
    let started = Instant::now();
    let mut rec = Recorder::new(started);
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        std::process::exit(usage());
    }
    let mode = args[1].clone();
    let mut cert_out: Option<String> = None;
    let mut evidence_out: Option<String> = None;
    let mut positionals: Vec<String> = Vec::new();
    let mut index = 2usize;
    while index < args.len() {
        match args[index].as_str() {
            "--cert-out" => {
                index += 1;
                if index >= args.len() {
                    eprintln!("missing --cert-out value");
                    std::process::exit(2);
                }
                cert_out = Some(args[index].clone());
            }
            "--evidence-out" => {
                index += 1;
                if index >= args.len() {
                    eprintln!("missing --evidence-out value");
                    std::process::exit(2);
                }
                evidence_out = Some(args[index].clone());
            }
            other => positionals.push(other.to_string()),
        }
        index += 1;
    }
    rec.finish_measured(
        "environment_init",
        "probe process entry through argument parsing and measurement setup (std runtime, no external profiler attached)",
    );

    let result = match mode.as_str() {
        "sparse" => {
            if positionals.len() != 1 {
                std::process::exit(usage());
            }
            run_sparse(&mut rec, &positionals[0], cert_out.as_deref())
        }
        "incremental" => {
            if positionals.len() != 2 {
                std::process::exit(usage());
            }
            run_incremental(
                &mut rec,
                &positionals[0],
                &positionals[1],
                cert_out.as_deref(),
                evidence_out.as_deref(),
            )
        }
        _ => {
            std::process::exit(usage());
        }
    };
    if let Err(message) = result {
        eprintln!("lifecycle_perf_probe: REFUSED {message}");
        std::process::exit(1);
    }
    println!("{}", rec.render(&mode));
}
