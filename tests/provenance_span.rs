//! XCII.22 — verbatim-span provenance detector.
//!
//! The README claims the answers contain "no human proof text". That claim was
//! not test-enforced, and several routes knowingly emit a recogniser-gated
//! **port** of the upstream staged proof (see
//! `research/receipts/xcii22-provenance-audit.md`). This file makes the
//! distinction checkable.
//!
//! The detector:
//!
//! 1. isolates the applied proof body — the text after the last `(fun g ->`;
//! 2. normalises whitespace on every line (collapsing runs of whitespace);
//! 3. drops trivial lines: blank, comment (`(*…`/`*)…`/`*…`), a bare
//!    `THEN`/`(`/`)`/`);`/`;;`/`in`/`let`, or at most [`TRIVIAL_MAX_LEN`] chars;
//! 4. reports the longest common contiguous run of significant lines with a
//!    single upstream proof.
//!
//! A run of at least [`VERBATIM_THRESHOLD`] lines is a verbatim span. For the
//! 121 accepted tasks the largest structural run is 13 and the smallest ported
//! run is 61, so the threshold sits in a wide empty gap; the margin is recorded
//! in the audit.
//!
//! The committed fixtures under `tests/fixtures/provenance/` are small
//! normalised excerpts with SHA-256 digests, so CI never needs `.bench`. The
//! `TEKMERION_REAL_OBJECTS=1` test re-emits all accepted answers with the
//! current tree, runs the detector against the live corpus, and checks that the
//! result equals the ledger's `provenance` column.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::guard;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::sha256;

/// A line at most this long (after whitespace normalisation) carries no
/// provenance signal.
pub const TRIVIAL_MAX_LEN: usize = 8;

/// Consecutive significant lines at or above this length are a verbatim span.
pub const VERBATIM_THRESHOLD: usize = 15;

/// Window length used to index the corpus for foreign-file runs.
const INDEX_K: usize = 8;

const REAL_OBJECTS_ENV: &str = "TEKMERION_REAL_OBJECTS";
const BENCH_ROOT_ENV: &str = "TEKMERION_BENCH_ROOT";
const AUDIT_JSON_ENV: &str = "TEKMERION_AUDIT_JSON";

const COVERAGE: &str = "research/axis-a/coverage.csv";
const RECEIPT: &str = "research/receipts/xcii22-provenance-audit.md";

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture_root() -> PathBuf {
    repo().join("tests/fixtures/provenance")
}

fn bench_root() -> PathBuf {
    match std::env::var_os(BENCH_ROOT_ENV) {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => repo().join(".bench/s2n-bignum"),
    }
}

/// Collapse every run of whitespace to one space and trim the ends.
pub fn normalize_line(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A line that cannot by itself witness a shared proof text.
pub fn is_trivial(line: &str) -> bool {
    let s = line.trim();
    if s.is_empty() || s.len() <= TRIVIAL_MAX_LEN {
        return true;
    }
    if s.starts_with("(*") || s.starts_with("*)") || s.starts_with('*') {
        return true;
    }
    matches!(s, "THEN" | "(" | ")" | ");" | ";;" | "in" | "let")
}

/// The applied proof body: everything from the final `(fun g ->`.
pub fn applied_body(text: &str) -> &str {
    if let Some(at) = text.rfind("(fun g ->") {
        return &text[at..];
    }
    if let Some(at) = text.rfind("fun g ->") {
        return &text[at..];
    }
    text
}

/// The body's significant (normalised, non-trivial) lines.
pub fn significant_lines(text: &str) -> Vec<String> {
    applied_body(text)
        .lines()
        .map(normalize_line)
        .filter(|line| !is_trivial(line))
        .collect()
}

/// Longest common contiguous run of two line sequences.
pub fn longest_common_run(a: &[String], b: &[String]) -> usize {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    let mut previous = vec![0usize; b.len() + 1];
    let mut best = 0;
    for left in a {
        let mut current = vec![0usize; b.len() + 1];
        for (at, right) in b.iter().enumerate() {
            if left == right {
                let run = previous[at] + 1;
                current[at + 1] = run;
                if run > best {
                    best = run;
                }
            }
        }
        previous = current;
    }
    best
}

/// The provenance class of one emitted answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    Structural,
    Ported,
    Mixed,
    Unknown,
}

impl Provenance {
    pub fn as_str(self) -> &'static str {
        match self {
            Provenance::Structural => "structural",
            Provenance::Ported => "ported",
            Provenance::Mixed => "mixed",
            Provenance::Unknown => "unknown",
        }
    }
}

/// Classify from the run against the task's own upstream proof and the best
/// run against any *other* upstream proof in the same architecture.
///
/// The same-routine span is decisive: upstream proofs share long generic stages
/// (every Montgomery answer matches a `*_montj*` proof too), so a foreign match
/// cannot cancel a port. `Mixed` is reserved for the genuinely contradictory
/// case where the foreign routine is a *longer* match than the task's own
/// upstream proof while that proof is also long.
pub fn classify(own_run: usize, other_run: Option<usize>) -> Provenance {
    let own_long = own_run >= VERBATIM_THRESHOLD;
    let other_long = other_run.is_some_and(|run| run >= VERBATIM_THRESHOLD);
    if own_long && other_long && other_run.is_some_and(|run| run > own_run) {
        Provenance::Mixed
    } else if own_long {
        Provenance::Ported
    } else if other_long {
        // A long span with a different routine is not structural evidence and
        // is not the task's own upstream proof either: report it as undecided.
        Provenance::Unknown
    } else {
        Provenance::Structural
    }
}

// --- corpus -----------------------------------------------------------------

fn arch_tag(arch: &str) -> u8 {
    if arch == "x86" {
        1
    } else {
        0
    }
}

fn fnv_window(lines: &[String]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for line in lines {
        for byte in line.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= u64::from(b'\n');
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

struct Corpus {
    files: BTreeMap<String, Vec<String>>,
    index: HashMap<(u8, u64), Vec<(String, usize)>>,
}

impl Corpus {
    fn load(root: &Path) -> Result<Corpus, String> {
        let mut files = BTreeMap::new();
        for arch in ["arm", "x86"] {
            let dir = root.join(arch).join("proofs");
            let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            for entry in entries {
                let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("ml") {
                    continue;
                }
                let name = match path.file_name().and_then(|n| n.to_str()) {
                    Some(n) => n.to_string(),
                    None => continue,
                };
                let text =
                    fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                files.insert(format!("{arch}/{name}"), significant_lines(&text));
            }
        }
        if files.is_empty() {
            return Err(format!("{}: no upstream proofs found", root.display()));
        }
        let mut index: HashMap<(u8, u64), Vec<(String, usize)>> = HashMap::new();
        for (file, lines) in &files {
            if lines.len() < INDEX_K {
                continue;
            }
            let tag = arch_tag(file.split('/').next().unwrap_or("arm"));
            for at in 0..=lines.len() - INDEX_K {
                let hash = fnv_window(&lines[at..at + INDEX_K]);
                index
                    .entry((tag, hash))
                    .or_default()
                    .push((file.clone(), at));
            }
        }
        Ok(Corpus { files, index })
    }

    /// Best contiguous run against any file except `own`, using the 8-line
    /// index; runs shorter than [`INDEX_K`] in foreign files are not measured
    /// because they are far below the decision threshold.
    fn best_other(&self, body: &[String], arch: &str, own: &str) -> Option<(String, usize)> {
        if body.len() < INDEX_K {
            return None;
        }
        let tag = arch_tag(arch);
        let mut best: Option<(String, usize)> = None;
        for at in 0..=body.len() - INDEX_K {
            let window = &body[at..at + INDEX_K];
            let Some(candidates) = self.index.get(&(tag, fnv_window(window))) else {
                continue;
            };
            for (file, pos) in candidates {
                if file == own {
                    continue;
                }
                let lines = &self.files[file];
                if &lines[*pos..*pos + INDEX_K] != window {
                    continue;
                }
                let mut before = 0;
                while at > before
                    && *pos > before
                    && body[at - before - 1] == lines[*pos - before - 1]
                {
                    before += 1;
                }
                let mut after = INDEX_K;
                while at + after < body.len()
                    && *pos + after < lines.len()
                    && body[at + after] == lines[*pos + after]
                {
                    after += 1;
                }
                let run = before + after;
                let longer = match best.as_ref() {
                    None => true,
                    Some((_, len)) => run > *len,
                };
                if longer {
                    best = Some((file.clone(), run));
                }
            }
        }
        best
    }
}

// --- fixtures ---------------------------------------------------------------

struct Fixture {
    id: String,
    arch: String,
    task: String,
    kind: String,
    answer: String,
    upstream: String,
    answer_sha256: String,
    upstream_sha256: String,
    excerpt_run: usize,
}

fn field<'a>(value: &'a Json, key: &str) -> &'a Json {
    value
        .get(key)
        .unwrap_or_else(|| panic!("fixture manifest entry has no {key:?}"))
}

fn number(value: &Json, key: &str) -> usize {
    match field(value, key) {
        Json::Num(n) => *n as usize,
        other => panic!("fixture field {key:?} is not a number: {other:?}"),
    }
}

fn text(value: &Json, key: &str) -> String {
    field(value, key)
        .as_str()
        .unwrap_or_else(|| panic!("fixture field {key:?} is not a string"))
        .to_string()
}

fn load_fixtures() -> Vec<Fixture> {
    let path = fixture_root().join("manifest.json");
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let parsed = json::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(
        number(&parsed, "threshold"),
        VERBATIM_THRESHOLD,
        "fixture manifest threshold disagrees with the detector"
    );
    assert_eq!(
        number(&parsed, "trivial_max_len"),
        TRIVIAL_MAX_LEN,
        "fixture manifest trivial-line bound disagrees with the detector"
    );
    let entries = parsed
        .get("entries")
        .and_then(Json::as_array)
        .unwrap_or_else(|| panic!("{}: entries array missing", path.display()));
    entries
        .iter()
        .map(|entry| Fixture {
            id: text(entry, "id"),
            arch: text(entry, "arch"),
            task: text(entry, "task"),
            kind: text(entry, "class"),
            answer: text(entry, "answer"),
            upstream: text(entry, "upstream"),
            answer_sha256: text(entry, "answer_sha256"),
            upstream_sha256: text(entry, "upstream_sha256"),
            excerpt_run: number(entry, "excerpt_run"),
        })
        .collect()
}

fn fixture_pair(entry: &Fixture) -> (Vec<String>, Vec<String>) {
    let root = fixture_root();
    let answer_path = root.join(&entry.answer);
    let upstream_path = root.join(&entry.upstream);
    let answer = fs::read(&answer_path).unwrap_or_else(|e| panic!("{}: {e}", answer_path.display()));
    let upstream =
        fs::read(&upstream_path).unwrap_or_else(|e| panic!("{}: {e}", upstream_path.display()));
    assert_eq!(
        sha256::hex(&answer),
        entry.answer_sha256,
        "{}: answer excerpt digest drift",
        entry.id
    );
    assert_eq!(
        sha256::hex(&upstream),
        entry.upstream_sha256,
        "{}: upstream excerpt digest drift",
        entry.id
    );
    (
        significant_lines(&String::from_utf8_lossy(&answer)),
        significant_lines(&String::from_utf8_lossy(&upstream)),
    )
}

#[test]
fn detector_flags_every_ported_fixture() {
    let fixtures = load_fixtures();
    let mut checked = 0;
    for entry in &fixtures {
        if entry.kind != "ported" {
            continue;
        }
        assert!(
            entry.task.starts_with(&format!("{}.", entry.arch)),
            "{}: fixture arch and task disagree",
            entry.id
        );
        let (answer, upstream) = fixture_pair(entry);
        let run = longest_common_run(&answer, &upstream);
        assert_eq!(
            run, entry.excerpt_run,
            "{}: recorded excerpt run disagrees",
            entry.id
        );
        assert!(
            run >= VERBATIM_THRESHOLD,
            "{}: ported fixture run {run} < threshold {VERBATIM_THRESHOLD}",
            entry.id
        );
        checked += 1;
    }
    assert!(checked > 0, "the fixture manifest has no ported entry");
}

#[test]
fn detector_clears_every_structural_fixture() {
    let fixtures = load_fixtures();
    let mut checked = 0;
    for entry in &fixtures {
        if entry.kind != "structural" {
            continue;
        }
        let (answer, upstream) = fixture_pair(entry);
        let run = longest_common_run(&answer, &upstream);
        assert_eq!(
            run, entry.excerpt_run,
            "{}: recorded excerpt run disagrees",
            entry.id
        );
        assert!(
            run < VERBATIM_THRESHOLD,
            "{}: structural fixture run {run} reached the verbatim threshold",
            entry.id
        );
        checked += 1;
    }
    assert!(checked > 0, "the fixture manifest has no structural entry");
}

#[test]
fn fixture_excerpts_are_normalised_significant_lines() {
    for entry in load_fixtures() {
        for path in [entry.answer, entry.upstream] {
            let full = fixture_root().join(&path);
            let bytes = fs::read(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()));
            let body = String::from_utf8_lossy(&bytes);
            for line in body.lines() {
                let normal = normalize_line(line);
                assert_eq!(
                    normal, line,
                    "{}: fixture line is not whitespace-normalised: {line:?}",
                    entry.id
                );
                assert!(
                    !is_trivial(line),
                    "{}: fixture line is trivial and must not be committed: {line:?}",
                    entry.id
                );
            }
        }
    }
}

#[test]
fn detector_flags_a_synthetic_verbatim_span() {
    let upstream: Vec<String> = (0..40)
        .map(|i| format!("SYNTHETIC_TACTIC_{i} THEN REWRITE_TAC[LEMMA_{i}]"))
        .collect();
    let mut answer = String::from("(fun g ->\n");
    for line in &upstream {
        answer.push_str(line);
        answer.push('\n');
    }
    answer.push_str("BRIDGE_ADD_REF_TAC p_256) g");
    let run = longest_common_run(&significant_lines(&answer), &significant_lines(&answer));
    let against_upstream = {
        let a = significant_lines(&answer);
        let mut b = upstream;
        b.push("UNRELATED".into());
        longest_common_run(&a, &b)
    };
    assert!(run >= VERBATIM_THRESHOLD, "self-comparison run {run}");
    assert!(
        against_upstream >= VERBATIM_THRESHOLD,
        "synthetic verbatim span run {against_upstream} not flagged"
    );
}

#[test]
fn detector_clears_a_synthetic_structural_body() {
    let upstream: Vec<String> = (0..40)
        .map(|i| format!("HUMAN_STEP_{i} THEN ACCUMULATE_TAC [{}]", i))
        .collect();
    let answer = String::from(
        "(fun g ->\n\
         MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`; `y:int64`] THEN\n\
         REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS] THEN\n\
         DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN\n\
         ENSURES_INIT_TAC \"s0\" THEN\n\
         TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_ADD_P256_EXEC [3;4;7;8] (1--8) THEN\n\
         ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN\n\
         BRIDGE_ADD_REF_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_256) g",
    );
    let run = longest_common_run(&significant_lines(&answer), &upstream);
    assert!(
        run < VERBATIM_THRESHOLD,
        "structural body was flagged with run {run}"
    );
}

// --- inference-profile guard (XCII.26) --------------------------------------

/// A generated proof body within this percentage of its human baseline is not
/// evidence of an independent derivation: a renamed port performs essentially
/// the human proof's primitive inferences.  This is the second detector, on the
/// kernel's inference profile rather than on contiguous text.
pub const NEAR_IDENTICAL_PCT: i64 = 5;

/// True when `generated` is more than [`NEAR_IDENTICAL_PCT`] away from `human`
/// (in either direction).  Integer arithmetic, so the boundary is exact.
pub fn profile_is_clearly_different(human: i64, generated: i64) -> bool {
    assert!(human > 0, "human baseline must be positive");
    (generated - human).abs() * 100 > human * NEAR_IDENTICAL_PCT
}

#[test]
fn inference_profile_guard_flags_near_identical_and_clears_independent() {
    // Within the bar in both directions would be flagged as possible laundering.
    assert!(!profile_is_clearly_different(1_000_000, 1_020_000));
    assert!(!profile_is_clearly_different(1_000_000, 980_000));
    // Exactly 5% is still "near identical"; the threshold is strict.
    assert!(!profile_is_clearly_different(1_000_000, 1_050_000));
    // Just past the bar is clearly different, in both directions.
    assert!(profile_is_clearly_different(1_000_000, 1_050_001));
    assert!(profile_is_clearly_different(1_000_000, 949_999));
}

/// Hermetic: reads only committed numbers.  A task labelled `structural` whose
/// generated proof-body profile is within 5% of its human baseline fails the
/// guard, because the contiguous-text detector cannot see a renamed port but the
/// kernel's inference count can.
#[test]
fn structural_profiles_are_not_near_identical_to_the_human_baseline() {
    let audit_text =
        fs::read_to_string(repo().join("research/receipts/xcii22-provenance-audit.json"))
            .expect("xcii22 audit json");
    let audit = json::parse(audit_text.as_bytes()).expect("audit parses");
    let profiles = audit
        .get("inference_profiles")
        .and_then(|p| p.get("tasks"))
        .and_then(Json::as_array)
        .expect("inference_profiles.tasks");
    let audited: BTreeMap<String, String> = audit
        .get("tasks")
        .and_then(Json::as_array)
        .expect("audit tasks")
        .iter()
        .map(|entry| {
            (
                entry
                    .get("task")
                    .and_then(Json::as_str)
                    .expect("task")
                    .to_string(),
                entry
                    .get("provenance")
                    .and_then(Json::as_str)
                    .expect("provenance")
                    .to_string(),
            )
        })
        .collect();

    let mut seen = BTreeSet::new();
    for entry in profiles {
        let task = entry
            .get("task")
            .and_then(Json::as_str)
            .expect("profile task");
        let provenance = entry
            .get("provenance")
            .and_then(Json::as_str)
            .expect("profile provenance");
        let human = match entry.get("human_body") {
            Some(Json::Num(n)) => *n as i64,
            _ => panic!("{task}: missing human_body"),
        };
        let generated = match entry.get("generated_body") {
            Some(Json::Num(n)) => *n as i64,
            _ => panic!("{task}: missing generated_body"),
        };
        assert_eq!(
            audited.get(task).map(String::as_str),
            Some(provenance),
            "{task}: inference profile provenance disagrees with the audit task entry"
        );
        if provenance == "structural" {
            assert!(
                profile_is_clearly_different(human, generated),
                "{task}: labelled structural but its generated proof body ({generated}) \
                 is within {NEAR_IDENTICAL_PCT}% of the human baseline ({human}); possible laundering"
            );
        }
        seen.insert(task.to_string());
    }
    for required in [
        "arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT",
        "arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT",
    ] {
        assert!(
            seen.contains(required),
            "{required}: missing inference profile in xcii22-provenance-audit.json"
        );
    }
}

// --- opt-in audit over the live corpus --------------------------------------

fn csv_rows(rel: &str) -> Vec<Vec<String>> {
    let text = fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            line.split(',')
                .map(|field| field.trim().trim_matches('"').to_string())
                .collect()
        })
        .collect()
}

fn split_task(task: &str) -> Option<(String, String, String)> {
    let (arch, rest) = task.split_once('.')?;
    let (base, _theorem) = rest.split_once('.')?;
    let body = base.strip_prefix("bignum_")?;
    for op in [
        "montmul", "montsqr", "add", "sub", "neg", "double", "triple", "half", "sqr", "mul",
    ] {
        if let Some(family) = body.strip_prefix(op).and_then(|r| r.strip_prefix('_')) {
            if !family.is_empty() {
                return Some((arch.to_string(), op.to_string(), family.to_string()));
            }
        }
    }
    None
}

fn collect_spent_ids(dir: &Path, ids: &mut BTreeSet<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect_spent_ids(&path, ids);
        } else if kind.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let Ok(parsed) = json::parse(&bytes) else {
                continue;
            };
            if let Some(spent) = parsed.get("spent").and_then(Json::as_obj) {
                for (id, reason) in spent {
                    if reason.as_str().is_some() {
                        ids.insert(id.clone());
                    }
                }
            }
        }
    }
}

/// An emission permit assembled from the disclosed spent manifests under
/// `research/`. It permits answers the official evaluator has already accepted;
/// it does not claim a new result. See [`RECEIPT`].
fn union_spent_manifest(dir: &Path) -> PathBuf {
    let mut ids = BTreeSet::new();
    collect_spent_ids(&repo().join("research"), &mut ids);
    assert!(!ids.is_empty(), "no disclosed spent manifest under research/");
    let mut spent = BTreeMap::new();
    for id in ids {
        spent.insert(
            id,
            Json::Str("XCII.22 provenance audit emission permit.".to_string()),
        );
    }
    let mut obj = BTreeMap::new();
    obj.insert(
        "decision".to_string(),
        Json::Str(format!(
            "XCII.22 provenance audit ({RECEIPT}): union of the disclosed spent manifests under research/, used only to emit answers the official evaluator already accepted."
        )),
    );
    obj.insert("spent".to_string(), Json::Obj(spent));
    let path = dir.join("spent-union.json");
    fs::write(&path, json::encode(&Json::Obj(obj))).unwrap_or_else(|e| {
        panic!("{}: {e}", path.display());
    });
    path
}

fn emit_answer(task: &str, policy: &guard::GuardPolicy) -> Result<String, String> {
    let (arch, op, _family) = split_task(task).ok_or_else(|| format!("unparsed task {task}"))?;
    let root = repo();
    let info = match arch.as_str() {
        "arm" => tekmerion::tools::emit::build_arm(&op, task, policy, &root).map(|i| i.tactic),
        "x86" => tekmerion::tools::emit::build_x86(&op, task, policy, &root).map(|i| i.tactic),
        other => return Err(format!("unknown arch {other}")),
    }
    .map_err(|e| format!("{task}: {e}"))?;
    tekmerion::tools::emit::inlined_answer(&info, &root).map_err(|e| format!("{task}: {e}"))
}

#[test]
fn real_objects_audit_matches_the_ledger() {
    if std::env::var(REAL_OBJECTS_ENV).ok().as_deref() != Some("1") {
        return;
    }
    let rows = csv_rows(COVERAGE);
    let mut accepted: BTreeMap<String, String> = BTreeMap::new();
    for row in &rows[1..] {
        if row.get(4).map(String::as_str) == Some("official_accepted") {
            let provenance = row.get(6).cloned().unwrap_or_default();
            assert!(
                matches!(provenance.as_str(), "structural" | "ported" | "mixed"),
                "{}: accepted row has provenance {provenance:?}",
                row[0]
            );
            accepted.insert(row[0].clone(), provenance);
        }
    }
    assert_eq!(accepted.len(), 121, "accepted set is pinned at 121");

    let corpus = Corpus::load(&bench_root()).expect("live corpus loads");
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-xcii22-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let manifest = union_spent_manifest(&dir);
    let policy = guard::spent_policy(&manifest, &repo(), &guard::default_held_out())
        .expect("spent union policy");

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut tasks: Vec<Json> = Vec::new();
    let mut failures: Vec<String> = Vec::new();

    for (task, ledger) in &accepted {
        let (arch, op, family) =
            split_task(task).unwrap_or_else(|| panic!("unparsed task id {task}"));
        let own = format!("{arch}/bignum_{op}_{family}.ml");
        let answer = match emit_answer(task, &policy) {
            Ok(answer) => answer,
            Err(error) => {
                failures.push(format!("{task}: {error}"));
                let next = counts.get("unknown").copied().unwrap_or(0) + 1;
                counts.insert("unknown".to_string(), next);
                continue;
            }
        };
        let body = significant_lines(&answer);
        let own_lines = corpus
            .files
            .get(&own)
            .unwrap_or_else(|| panic!("{task}: missing upstream proof {own}"));
        let own_run = longest_common_run(&body, own_lines);
        let other = corpus.best_other(&body, &arch, &own);
        let other_run = other.as_ref().map(|(_, run)| *run);
        let provenance = classify(own_run, other_run);
        let next = counts.get(provenance.as_str()).copied().unwrap_or(0) + 1;
        counts.insert(provenance.as_str().to_string(), next);
        eprintln!(
            "provenance {task} ledger={ledger} decided={} own_run={own_run} other_run={other_run:?} own={own}",
            provenance.as_str()
        );
        assert_eq!(
            provenance.as_str(),
            ledger,
            "{task}: fresh classification disagrees with the ledger"
        );

        let mut entry = BTreeMap::new();
        entry.insert("task".to_string(), Json::Str(task.clone()));
        entry.insert("arch".to_string(), Json::Str(arch));
        entry.insert("ledger".to_string(), Json::Str(ledger.clone()));
        entry.insert(
            "provenance".to_string(),
            Json::Str(provenance.as_str().to_string()),
        );
        entry.insert("own_upstream".to_string(), Json::Str(own));
        entry.insert(
            "own_run".to_string(),
            Json::Num(own_run as f64),
        );
        entry.insert(
            "other_run".to_string(),
            match other_run {
                Some(run) => Json::Num(run as f64),
                None => Json::Null,
            },
        );
        entry.insert(
            "other_file".to_string(),
            match &other {
                Some((file, _)) => Json::Str(file.clone()),
                None => Json::Null,
            },
        );
        entry.insert(
            "nontrivial_lines".to_string(),
            Json::Num(body.len() as f64),
        );
        entry.insert(
            "answer_sha256".to_string(),
            Json::Str(sha256::hex(answer.as_bytes())),
        );
        tasks.push(Json::Obj(entry));
    }

    assert!(
        failures.is_empty(),
        "could not emit: {}",
        failures.join("; ")
    );
    assert_eq!(counts.get("structural"), Some(&94), "structural count");
    assert_eq!(counts.get("ported"), Some(&27), "ported count");
    assert_eq!(counts.get("mixed"), None, "no mixed answer was found");
    assert_eq!(counts.get("unknown"), None, "no task was undecided");

    if let Ok(path) = std::env::var(AUDIT_JSON_ENV) {
        let mut top = BTreeMap::new();
        top.insert(
            "schema".to_string(),
            Json::Str("xcii22-provenance-audit/v1".to_string()),
        );
        top.insert("threshold".to_string(), Json::Num(VERBATIM_THRESHOLD as f64));
        top.insert(
            "trivial_max_len".to_string(),
            Json::Num(TRIVIAL_MAX_LEN as f64),
        );
        top.insert(
            "receipt".to_string(),
            Json::Str(RECEIPT.to_string()),
        );
        let mut count_obj = BTreeMap::new();
        for name in ["structural", "ported", "mixed", "unknown"] {
            count_obj.insert(
                name.to_string(),
                Json::Num(*counts.get(name).unwrap_or(&0) as f64),
            );
        }
        top.insert("counts".to_string(), Json::Obj(count_obj));
        top.insert("tasks".to_string(), Json::Arr(tasks));
        fs::write(&path, format!("{}\n", json::encode(&Json::Obj(top))))
            .unwrap_or_else(|e| panic!("{path}: {e}"));
        eprintln!("wrote {path}");
    }

    let _ = fs::remove_dir_all(&dir);
}
