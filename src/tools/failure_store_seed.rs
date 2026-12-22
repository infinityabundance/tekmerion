//! Native `seed-real` ingestion (T11.131.2b port of
//! `dev/failure_store/store.py::seed_real`).
//!
//! Reads the committed refusal + receipts from `repo_root`, recomputes source
//! digests, parses recorded artifact digests, and writes the deterministic
//! content-addressed records through `FailureStore::put`. **Not on the verdict
//! path; no Python runtime dependency.**

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::failure_store::{
    classify, FailureStore, StoreError, SCHEMA_DIAGNOSIS, SCHEMA_EVENT, SCHEMA_LINK,
    SCHEMA_NEGATIVE,
};
use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::measurement_regex::Regex;
use crate::tools::sha256;

pub const X86_REFUSAL: &str =
    "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json";
pub const RECEIPT_455: &str = "research/receipts/xcii455-modular-close.md";
pub const RECEIPT_456: &str = "research/receipts/xcii456-cmadd-tail-channel.md";
pub const RECEIPT_457: &str = "research/receipts/xcii457-cmadd-sequential.md";
pub const RECEIPT_460: &str = "research/receipts/xcii460-sibling-transfer.md";
pub const RECEIPT_464: &str = "research/receipts/xcii464-register-mutations.md";
pub const RECEIPT_474: &str = "research/receipts/xcii474-kernel-variant-checks.md";
pub const RECEIPT_482: &str = "research/receipts/xcii482-loop-identity-transfer.md";
pub const REPLAY_455: &str = "tools/n25519_reduce_replay.py";

/// The recorded digest of `src/tools/emit.rs` when XCII.474 wrote that record.
pub const EMIT_RS_RECORDED_SHA256: &str =
    "9b61a4092bf2b24d479dd8582c1f39b1a2c20be964caf0dd775053e19dfe4468";

fn s(text: &str) -> Json {
    Json::Str(text.to_string())
}

fn obj(pairs: Vec<(&str, Json)>) -> Json {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Json::Obj(map)
}

fn arr(items: Vec<Json>) -> Json {
    Json::Arr(items)
}

fn jb(value: bool) -> Json {
    Json::Bool(value)
}

fn opt_str(value: Option<&str>) -> Json {
    match value {
        Some(text) => s(text),
        None => Json::Null,
    }
}

fn retired_digest(repo_root: &Path, relative: &str) -> Option<String> {
    let bytes = fs::read(repo_root.join("research/rust-port-deletions.json")).ok()?;
    let doc = json::parse(&bytes).ok()?;
    let deletions = doc.get("deletions").and_then(Json::as_array)?;
    for entry in deletions {
        if entry.get_str("status") != Some("retired") {
            continue;
        }
        if entry.get_str("path") == Some(relative) {
            return entry.get_str("sha256").map(str::to_string);
        }
    }
    None
}

fn source_digest(repo_root: &Path, relative: &str) -> Result<String, StoreError> {
    match sha256::hex_file(&repo_root.join(relative)) {
        Ok(digest) => Ok(digest),
        Err(error) => match retired_digest(repo_root, relative) {
            Some(digest) => Ok(digest),
            None => Err(StoreError(format!("cannot hash {relative}: {error}"))),
        },
    }
}

fn source(repo_root: &Path, relative: &str, role: &str) -> Result<Json, StoreError> {
    let digest = source_digest(repo_root, relative)?;
    Ok(obj(vec![
        ("role", s(role)),
        ("path", s(relative)),
        ("sha256", s(&digest)),
    ]))
}

fn read_text(repo_root: &Path, relative: &str) -> Result<String, StoreError> {
    fs::read_to_string(repo_root.join(relative))
        .map_err(|error| StoreError(format!("cannot read {relative}: {error}")))
}

fn digest_items(text: &str) -> Result<Vec<(String, String)>, StoreError> {
    let table = Regex::new(r"\|\s*`([^`]+)`[^|]*\|\s*`([0-9a-f]{64})`\s*\|")
        .map_err(|error| StoreError(error))?;
    let inline =
        Regex::new(r"`([^`]+)`,\s*sha256\s*`([0-9a-f]{64})`").map_err(|error| StoreError(error))?;
    let mut found: Vec<(String, String)> = Vec::new();
    let mut insert = |path: String, digest: String| {
        if let Some(slot) = found.iter_mut().find(|(existing, _)| *existing == path) {
            slot.1 = digest;
        } else {
            found.push((path, digest));
        }
    };
    for regex in [&table, &inline] {
        for matched in regex.find_iter(text) {
            let path = matched.group(text, 1).unwrap_or("").to_string();
            let digest = matched.group(text, 2).unwrap_or("").to_string();
            insert(path, digest);
        }
    }
    Ok(found)
}

fn section(text: &str, start: &str, end: &str) -> Result<String, StoreError> {
    let Some(begin) = text.find(start) else {
        return Err(StoreError(format!(
            "section {} not found",
            gov_util::py_repr(start)
        )));
    };
    let after = begin + start.len();
    let Some(finish_rel) = text[after..].find(end) else {
        return Err(StoreError(format!(
            "section end {} not found after {}",
            gov_util::py_repr(end),
            gov_util::py_repr(start)
        )));
    };
    Ok(text[begin..after + finish_rel].to_string())
}

fn command(text: &str, needle: &str) -> Result<String, StoreError> {
    let lines = gov_util::splitlines_py(text);
    let mut index = 0usize;
    while index < lines.len() {
        if let Some(rest) = lines[index].strip_prefix("$ ") {
            let mut parts = vec![rest.trim().to_string()];
            let mut following = index + 1;
            while following < lines.len()
                && lines[following].starts_with("    ")
                && !lines[following].trim().is_empty()
            {
                parts.push(lines[following].trim().to_string());
                following += 1;
            }
            let value = parts.join(" ");
            if value.contains(needle) {
                return Ok(value);
            }
            index = following;
            continue;
        }
        index += 1;
    }
    Err(StoreError(format!(
        "command containing {} not found",
        gov_util::py_repr(needle)
    )))
}

fn ev(source_path: &str, detail: &str) -> Json {
    obj(vec![("source", s(source_path)), ("detail", s(detail))])
}

fn dep(obligation: &str, description: &str) -> Json {
    obj(vec![
        ("obligation", s(obligation)),
        ("description", s(description)),
    ])
}

fn cost(
    wall_millis: Option<i64>,
    memory_bytes: Option<i64>,
    steps: Option<i64>,
    note: Option<&str>,
) -> Json {
    let opt = |value: Option<i64>| match value {
        Some(v) => Json::Int(v),
        None => Json::Null,
    };
    let mut pairs = vec![
        ("wall_millis", opt(wall_millis)),
        ("memory_bytes", opt(memory_bytes)),
        ("steps", opt(steps)),
    ];
    if let Some(note) = note {
        pairs.push(("note", s(note)));
    }
    obj(pairs)
}

struct EventArgs<'a> {
    recorded_at: &'a str,
    attempt: &'a str,
    parent: Option<&'a str>,
    obligation: &'a str,
    context: &'a str,
    backend: &'a str,
    before: Json,
    outcome: Json,
    operation: Json,
    dependencies: Vec<Json>,
    cost: Json,
    provenance: Vec<Json>,
    retention_tier: &'a str,
    retention_artifact: Option<&'a str>,
    replay: Json,
    observation: Json,
    note: &'a str,
}

fn event(a: EventArgs<'_>) -> Result<Json, StoreError> {
    let derived = classify(&a.outcome)?;
    Ok(obj(vec![
        ("schema", s(SCHEMA_EVENT)),
        ("record_class", s("observation")),
        ("recorded_at", s(a.recorded_at)),
        ("attempt", s(a.attempt)),
        ("parent", opt_str(a.parent)),
        ("obligation", s(a.obligation)),
        ("context", s(a.context)),
        ("backend", s(a.backend)),
        ("before", a.before),
        ("outcome", a.outcome),
        ("operation", a.operation),
        ("dependencies", arr(a.dependencies)),
        ("cost", a.cost),
        ("provenance", arr(a.provenance)),
        (
            "retention",
            obj(vec![
                ("tier", s(a.retention_tier)),
                ("artifact", opt_str(a.retention_artifact)),
            ]),
        ),
        ("replay", a.replay),
        ("observation", a.observation),
        (
            "epistemic",
            obj(vec![
                ("category", s(derived.category)),
                ("logical_invalidity", jb(derived.logical_invalidity)),
                ("note", s(a.note)),
            ]),
        ),
    ]))
}

fn diagnosis(
    of: &str,
    kind: &str,
    confidence: &str,
    relation: &str,
    supersedes: Option<&str>,
    evidence: Vec<Json>,
    rationale: &str,
) -> Json {
    obj(vec![
        ("schema", s(SCHEMA_DIAGNOSIS)),
        ("record_class", s("diagnosis")),
        ("of", s(of)),
        ("kind", s(kind)),
        ("confidence", s(confidence)),
        ("relation", s(relation)),
        ("supersedes", opt_str(supersedes)),
        ("evidence", arr(evidence)),
        ("rationale", s(rationale)),
    ])
}

fn link(
    from: &str,
    to: &str,
    kind: &str,
    status: &str,
    evidence: Vec<Json>,
    note: Option<&str>,
) -> Json {
    let mut pairs = vec![
        ("schema", s(SCHEMA_LINK)),
        ("record_class", s("link")),
        ("from", s(from)),
        ("to", s(to)),
        ("kind", s(kind)),
        ("status", s(status)),
        ("evidence", arr(evidence)),
    ];
    if let Some(note) = note {
        pairs.push(("note", s(note)));
    }
    obj(pairs)
}

fn negative(
    kind: &str,
    statement: &str,
    domain: &str,
    events: Vec<&str>,
    attempts: i64,
    weight: i64,
    evidence: Vec<Json>,
) -> Json {
    obj(vec![
        ("schema", s(SCHEMA_NEGATIVE)),
        ("record_class", s("negative-knowledge")),
        ("kind", s(kind)),
        ("statement", s(statement)),
        ("domain", s(domain)),
        ("authority", s("empirical_strategy_failure")),
        ("evidence", arr(evidence)),
        ("attempts", Json::Int(attempts)),
        (
            "events",
            arr(events.into_iter().map(s).collect::<Vec<Json>>()),
        ),
        ("scheduling_weight", Json::Int(weight)),
    ])
}

fn json_field_or(value: &Json, key: &str, default: Json) -> Json {
    match value.get(key) {
        Some(found) => found.clone(),
        None => default,
    }
}

fn json_field(value: &Json, key: &str) -> Json {
    match value.get(key) {
        Some(found) => found.clone(),
        None => Json::Null,
    }
}

struct Counts {
    added: i64,
    duplicate: i64,
}

fn put(
    store: &FailureStore,
    kind: &str,
    body: &Json,
    counts: &mut Counts,
) -> Result<String, StoreError> {
    let (record_id, added) = store.put(kind, body)?;
    if added {
        counts.added += 1;
    } else {
        counts.duplicate += 1;
    }
    Ok(record_id)
}

pub fn seed_real(store: &FailureStore, repo_root: &Path) -> Result<(i64, i64), StoreError> {
    let refusal_text = read_text(repo_root, X86_REFUSAL)?;
    let refusal = json::parse(&refusal_text.as_bytes())
        .map_err(|error| StoreError(format!("invalid refusal JSON: {error}")))?;
    let receipt_455 = read_text(repo_root, RECEIPT_455)?;
    let receipt_456 = read_text(repo_root, RECEIPT_456)?;
    let receipt_457 = read_text(repo_root, RECEIPT_457)?;
    let receipt_460 = read_text(repo_root, RECEIPT_460)?;
    let section_13 = section(&receipt_460, "## 13.", "## 14.")?;

    let digests_455 = digest_items(&receipt_455)?;
    let digests_456 = digest_items(&receipt_456)?;
    let digests_457 = digest_items(&receipt_457)?;
    let manifest_re =
        Regex::new(r"(object|answer)=(\S+)\s+sha256=([0-9a-f]{64})").map_err(StoreError)?;
    let mut manifest_460: BTreeMap<String, (String, String)> = BTreeMap::new();
    for matched in manifest_re.find_iter(&section_13) {
        let key = matched.group(&section_13, 1).unwrap_or("").to_string();
        let path = matched.group(&section_13, 2).unwrap_or("").to_string();
        let digest = matched.group(&section_13, 3).unwrap_or("").to_string();
        manifest_460.insert(key, (path, digest));
    }
    let peak_re = Regex::new(r"sampled_group_peak_rss_kb=(\d+)").map_err(StoreError)?;
    let peak_match = peak_re
        .find(&section_13)
        .and_then(|matched| matched.group(&section_13, 1))
        .and_then(|text| text.parse::<i64>().ok());

    let mut counts = Counts {
        added: 0,
        duplicate: 0,
    };

    let provenance_refusal = vec![source(repo_root, X86_REFUSAL, "observation")?];
    let provenance_455 = vec![source(repo_root, RECEIPT_455, "receipt")?];
    let provenance_456 = vec![source(repo_root, RECEIPT_456, "receipt")?];
    let provenance_457 = vec![source(repo_root, RECEIPT_457, "receipt")?];
    let provenance_460 = vec![source(repo_root, RECEIPT_460, "receipt")?];
    let provenance_464 = vec![source(repo_root, RECEIPT_464, "observation")?];

    let bench_items = |items: &[(String, String)]| -> Vec<Json> {
        items
            .iter()
            .filter(|(path, _)| path.starts_with(".bench/"))
            .map(|(path, digest)| obj(vec![("path", s(path)), ("sha256", s(digest))]))
            .collect()
    };
    let artifacts_455 = bench_items(&digests_455);
    let artifacts_456 = bench_items(&digests_456);
    let artifacts_457 = bench_items(&digests_457);
    let mut artifacts_460: Vec<Json> = Vec::new();
    for key in ["object", "answer"] {
        if let Some((path, digest)) = manifest_460.get(key) {
            artifacts_460.push(obj(vec![("path", s(path)), ("sha256", s(digest))]));
        }
    }

    // 1. x86 madd strict-admission refusal: a policy/assurance gate.
    let refusal_task = json_field_or(&refusal, "task", s("x86.bignum_madd.BIGNUM_MADD_CORRECT"));
    let refusal_reason = json_field_or(&refusal, "reason", s("no-audited-answer-identity"));
    let provenance_refusal_sha = provenance_refusal[0]
        .get("sha256")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let body_x86_refusal = event(EventArgs {
        recorded_at: "2026-12-10",
        attempt: "x86.bignum_madd.BIGNUM_MADD_CORRECT/strict-admission",
        parent: None,
        obligation: "strict admission of a sealed observation for x86.bignum_madd.BIGNUM_MADD_CORRECT",
        context: "x86; task x86.bignum_madd.BIGNUM_MADD_CORRECT; sealed-capture strict-admission gate",
        backend: "sealed_capture strict-admission / adjudicate",
        before: obj(vec![
            (
                "state",
                s("no audited answer identity is available to the strict-admission gate; the observation is null"),
            ),
            ("task", refusal_task),
        ]),
        outcome: obj(vec![
            ("type", s("policy_refusal")),
            ("violation", refusal_reason),
            (
                "detail",
                s("the gate refused before any observation; refusal.json records status=refused and observation=null"),
            ),
        ]),
        operation: obj(vec![
            ("name", s("strict-admission")),
            (
                "detail",
                s("admit a sealed observation only when its answer identity is audited"),
            ),
        ]),
        dependencies: vec![dep(
            "audited answer identity",
            "strict admission requires an answer identity that the audit accepts",
        )],
        cost: cost(None, None, None, Some("not recorded in refusal.json")),
        provenance: provenance_refusal,
        retention_tier: "structured",
        retention_artifact: Some(X86_REFUSAL),
        replay: obj(vec![
            ("status", s("artifact-retained")),
            (
                "artifacts",
                arr(vec![obj(vec![
                    ("path", s(X86_REFUSAL)),
                    ("sha256", s(&provenance_refusal_sha)),
                ])]),
            ),
            (
                "note",
                s("refusal.json is itself the retained observation; no kernel run, theorem or verdict is implied"),
            ),
        ]),
        observation: obj(vec![
            ("status", json_field(&refusal, "status")),
            ("reason", json_field(&refusal, "reason")),
            ("observation", json_field(&refusal, "observation")),
            ("task", json_field(&refusal, "task")),
        ]),
        note: "a policy refusal withholds assurance; it is not a false theorem. The arm madd observation is a checked control and is not ingested as a failure.",
    })?;
    let event_x86_refusal = put(store, "event", &body_x86_refusal, &mut counts)?;

    // 2. n25519 coarse modular-reduction residual (before xcii455's refinement).
    let body_n25519_coarse = event(EventArgs {
        recorded_at: "2026-12-10",
        attempt: "x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT/close",
        parent: None,
        obligation: "structural close of NatMulAddMod (a*b+c) MOD n_25519",
        context: "n_25519 = 2^252 + d; four limbs; x86; query and object digests are quoted in xcii455 §1",
        backend: "emit_x86 NatMulAddMod close",
        before: obj(vec![
            (
                "state",
                s("no structural close is registered; the refusal names a modular reduction of the product-plus-addend"),
            ),
            (
                "previous_residual",
                s("modular reduction of the product-plus-addend"),
            ),
        ]),
        outcome: obj(vec![
            ("type", s("residual")),
            (
                "residual",
                s("modular-reduction-of-product-plus-addend"),
            ),
            (
                "detail",
                s("the decoded conclusion is NatMulAddMod over n_25519; no structural close existed before the xcii455 refinement"),
            ),
        ]),
        operation: obj(vec![
            ("name", s("modular-reduction-close")),
            (
                "detail",
                s("emit_x86 --op madd close for BIGNUM_MADD_N25519_CORRECT and its _alt sibling"),
            ),
        ]),
        dependencies: vec![
            dep(
                "BIGNUM_MADD_N25519_CORRECT",
                "the decoded NatMulAddMod conclusion over n_25519",
            ),
            dep(
                "BIGNUM_MADD_N25519_ALT_CORRECT",
                "the sibling conclusion, refused by the same close",
            ),
        ],
        cost: cost(None, None, None, Some("the refusal records no cost; emit_x86 exits rc=1")),
        provenance: provenance_455.clone(),
        retention_tier: "diagnostic",
        retention_artifact: Some(RECEIPT_455),
        replay: obj(vec![
            ("status", s("command-recorded-not-run")),
            (
                "command",
                s(&command(&receipt_455, "--theorem BIGNUM_MADD_N25519_CORRECT")?),
            ),
            ("artifacts", arr(artifacts_455.clone())),
            (
                "note",
                s("the command and .bench digests are quoted from xcii455 §1 and §7; they were not re-run in this item (no cargo, no .bench guarantee)"),
            ),
        ]),
        observation: obj(vec![
            ("emitter_exit", Json::Int(1)),
            ("answer_written", jb(false)),
            (
                "named_residual",
                s("modular reduction of the product-plus-addend"),
            ),
            ("kernel_run", jb(false)),
        ]),
        note: "a typed residual names a discrepancy; it does not establish that the proposition is false. No answer means no sealed adjudication.",
    })?;
    let event_n25519_coarse = put(store, "event", &body_n25519_coarse, &mut counts)?;

    // 3. REDUCE_STEP_ARITH: the smaller named residual introduced by xcii455.
    let replay_455_sha = source_digest(repo_root, REPLAY_455)?;
    let mut provenance_reduce = provenance_455.clone();
    provenance_reduce.push(source(repo_root, REPLAY_455, "replay-script")?);
    let body_reduce_step = event(EventArgs {
        recorded_at: "2026-12-10",
        attempt: "x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT/close-refined",
        parent: Some(&event_n25519_coarse),
        obligation: "per-round conditional modular-reduction lemma REDUCE_STEP_ARITH",
        context: "n_25519 = 2^252 + d; single conditional round with q = m DIV 2^252; five-round application; four limbs",
        backend: "emit_x86 NatMulAddMod close (refined residual)",
        before: obj(vec![
            (
                "state",
                s("the coarse modular-reduction residual is replaced by a named per-round conditional value lemma and its five-round application"),
            ),
            (
                "previous_residual",
                s("modular reduction of the product-plus-addend"),
            ),
        ]),
        outcome: obj(vec![
            ("type", s("residual")),
            ("residual", s("REDUCE_STEP_ARITH")),
            (
                "statement",
                s("q = m DIV 2^252, lo = m MOD 2^252, p = q*d, p < n implies (if lo < p then lo + n - p else lo - p) = m MOD n"),
            ),
            (
                "detail",
                s("the composition law MOD_STEP and the ring steps RING_HIGH, RING_LOW, MOD_ADD_SELF are kernel-checked; what remains is the per-round value selection and its bounds, the five-round application, and the instruction-level x86 simulation"),
            ),
        ]),
        operation: obj(vec![
            ("name", s("modular-reduction-close")),
            (
                "detail",
                s("name the strictly smaller residual in the emitter refusal"),
            ),
        ]),
        dependencies: vec![
            dep(
                "MOD_STEP",
                "kernel-checked Horner composition law (xcii455 §4)",
            ),
            dep(
                "RING_HIGH",
                "kernel-checked direct-subtraction ring identity",
            ),
            dep(
                "RING_LOW",
                "kernel-checked carry-through-m+n ring identity",
            ),
            dep("MOD_ADD_SELF", "kernel-checked +n idempotence"),
        ],
        cost: cost(
            None,
            None,
            None,
            Some("the arithmetic replay covers 200005 cases (xcii455 §3); no target-specific HOL proof was authored"),
        ),
        provenance: provenance_reduce,
        retention_tier: "diagnostic",
        retention_artifact: Some(RECEIPT_455),
        replay: obj(vec![
            ("status", s("command-recorded-not-run")),
            ("command", s("python3 tools/n25519_reduce_replay.py")),
            (
                "artifacts",
                arr(vec![obj(vec![
                    ("path", s(REPLAY_455)),
                    ("sha256", s(&replay_455_sha)),
                ])]),
            ),
            (
                "note",
                s("the replay reproduces the arithmetic function of the reduction (xcii455 §3), not the failure observation and not a theorem; it was not re-run in this item"),
            ),
        ]),
        observation: obj(vec![
            ("residual", s("REDUCE_STEP_ARITH")),
            (
                "kernel_checked_dependencies",
                arr(vec![
                    s("MOD_STEP"),
                    s("RING_HIGH"),
                    s("RING_LOW"),
                    s("MOD_ADD_SELF"),
                ]),
            ),
            ("replay_cases", Json::Int(200005)),
            ("kernel_run", jb(false)),
        ]),
        note: "the residual is smaller and named; it remains a mathematical residual, not a refutation. No theorem was proved in this item.",
    })?;
    let event_reduce_step = put(store, "event", &body_reduce_step, &mut counts)?;

    // 4. cmadd memory-destination blanket refusal (before xcii456).
    let body_cmadd_memdest = event(EventArgs {
        recorded_at: "2026-12-10",
        attempt: "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/lift-before-xcii456",
        parent: None,
        obligation: "carry recurrence over a memory destination in the x86 typed lift",
        context: "x86 cmadd; second loop stores with adc qword ptr [rsi+r10*8], r11; 64-bit limbs",
        backend: "arith_derive typed lift (pre-xcii456)",
        before: obj(vec![
            (
                "state",
                s("a memory destination was blanket-refused by the typed lift; the old named two-phase gap test asserted the refusal"),
            ),
            (
                "previous_test",
                s("a_memory_destination_carry_propagation_is_the_named_two_phase_gap"),
            ),
        ]),
        outcome: obj(vec![
            ("type", s("unsupported_semantics")),
            (
                "operation",
                s("read-modify-write memory destination (adc qword ptr [addr], reg)"),
            ),
            (
                "detail",
                s("no stored-limb address, SSA phase, or memory carry recurrence was available; the destination could not be lifted"),
            ),
        ]),
        operation: obj(vec![
            ("name", s("stored-limb-lift")),
            (
                "detail",
                s("lift a memory destination as a typed read-modify-write equation"),
            ),
        ]),
        dependencies: vec![dep(
            "BIGNUM_CMADD_CORRECT",
            "the variable-length madd routine with a stored tail",
        )],
        cost: cost(
            None,
            None,
            None,
            Some("not recorded; the refusal is a lift-level capability gap"),
        ),
        provenance: provenance_456.clone(),
        retention_tier: "structured",
        retention_artifact: Some(RECEIPT_456),
        replay: obj(vec![
            ("status", s("not-recorded")),
            (
                "reason",
                s("the blanket refusal was removed by xcii456 and no runnable pre-fix revision or command is retained in the receipt; the receipt records the change, not a replay"),
            ),
        ]),
        observation: obj(vec![
            (
                "refusal",
                s("memory destination unsupported by the typed lift"),
            ),
            (
                "superseded_test",
                s("a_memory_destination_carry_propagation_is_the_named_two_phase_gap"),
            ),
            ("kernel_run", jb(false)),
        ]),
        note: "unsupported functionality is a capability gap, not a false theorem; no kernel verdict follows.",
    })?;
    let event_cmadd_memdest = put(store, "event", &body_cmadd_memdest, &mut counts)?;

    // 5. cmadd sequential-phase assembly gap (xcii456 outcome).
    let body_cmadd_gap = event(EventArgs {
        recorded_at: "2026-12-10",
        attempt: "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/close-after-xcii456",
        parent: Some(&event_cmadd_memdest),
        obligation: "sequential assembly of the principal transition with the stored-limb tail",
        context: "x86 cmadd; principal loop counter RCX, tail loop counter RDI; phases are disjoint CFG regions and nested=[]",
        backend: "emit_x86 madd close after the stored-limb channel",
        before: obj(vec![(
            "state",
            s("the tail phase composes to mem[...]@1 + 2^64*c1 = mem[...]@0 + r11@0 + c0, but the principal transition and the tail are not assembled; nested=[] prevents the candidate path"),
        )]),
        outcome: obj(vec![
            ("type", s("residual")),
            (
                "residual",
                s("sequential-assembly-of-principal-transition-and-stored-limb-tail"),
            ),
            (
                "detail",
                s("the stored-limb tail composes as its own typed recurrence; what remains is channelling the principal terminal accumulator and carry into the tail entry and linking the stored-limb phases across the two loops"),
            ),
        ]),
        operation: obj(vec![
            ("name", s("variable-length-madd-close")),
            (
                "detail",
                s("emit_x86 --op cmadd close for BIGNUM_CMADD_CORRECT"),
            ),
        ]),
        dependencies: vec![
            dep(
                "stored-limb channel",
                "typed base + index*stride address and SSA phase (xcii456 §1)",
            ),
            dep(
                "BIGNUM_CMADD_CORRECT",
                "the two-phase variable-length madd routine",
            ),
        ],
        cost: cost(
            None,
            None,
            None,
            Some("emit_x86 exits rc=1 and writes no answer; no cost is recorded"),
        ),
        provenance: provenance_456.clone(),
        retention_tier: "diagnostic",
        retention_artifact: Some(RECEIPT_456),
        replay: obj(vec![
            ("status", s("command-recorded-not-run")),
            (
                "command",
                s(&command(&receipt_456, "--theorem BIGNUM_CMADD_CORRECT")?),
            ),
            ("artifacts", arr(artifacts_456.clone())),
            (
                "note",
                s("the command and digests are quoted from xcii456 §4.3; not re-run in this item"),
            ),
        ]),
        observation: obj(vec![
            ("emitter_exit", Json::Int(1)),
            ("answer_written", jb(false)),
            (
                "route_lines",
                arr(vec![
                    s("reason=variable-arith form=madd phases=2 direction=down counter=RCX"),
                    s("reason=sequential-phase index=1 counter=RDI relation=mem[rsi@0+r10@0*8]@1 + 2 EXP 64*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0"),
                ]),
            ),
            ("named_gap", s("sequential assembly (T11.77.22)")),
            ("kernel_run", jb(false)),
        ]),
        note: "the gap is a typed residual; the routine is not refuted and no kernel verdict exists.",
    })?;
    let event_cmadd_gap = put(store, "event", &body_cmadd_gap, &mut counts)?;

    // 6. cmadd sequential assembly established (xcii457), still no answer.
    let body_cmadd_established = event(EventArgs {
        recorded_at: "2026-12-10",
        attempt: "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/close-after-xcii457",
        parent: Some(&event_cmadd_gap),
        obligation: "kernel instantiation of the assembled cmadd phase recurrences",
        context: "x86 cmadd; disjoint phases ordered from the decoded CFG as 0 -> 1; handoff binds accumulator r11, carry c3 -> c0, stored limb",
        backend: "emit_x86 madd close after the sequential assembler",
        before: obj(vec![(
            "state",
            s("the disjoint phases are ordered by the decoded control flow (0 -> 1); every crossing quantity is checked and bound; nested is no longer required for the assembly"),
        )]),
        outcome: obj(vec![
            ("type", s("residual")),
            (
                "residual",
                s("kernel-instantiation-over-decoded-bounds-and-terminal-bridge"),
            ),
            (
                "detail",
                s("what remains is the kernel instantiation of each phase recurrence over its own decoded bound plus the terminal stored-limb/accumulator bridge, not the phase assembly"),
            ),
        ]),
        operation: obj(vec![
            ("name", s("variable-length-madd-close")),
            (
                "detail",
                s("emit_x86 --op cmadd close after the sequential assembler"),
            ),
        ]),
        dependencies: vec![
            dep(
                "sequential-phase assembler",
                "CFG-derived ordering and checked handoff (xcii457 §1)",
            ),
            dep(
                "stored-limb channel",
                "the xcii456 tail recurrence",
            ),
        ],
        cost: cost(
            None,
            None,
            None,
            Some("emit_x86 exits rc=1 and writes no answer; no cost is recorded"),
        ),
        provenance: provenance_457.clone(),
        retention_tier: "diagnostic",
        retention_artifact: Some(RECEIPT_457),
        replay: obj(vec![
            ("status", s("command-recorded-not-run")),
            (
                "command",
                s(&command(&receipt_457, "--theorem BIGNUM_CMADD_CORRECT")?),
            ),
            ("artifacts", arr(artifacts_457.clone())),
            (
                "note",
                s("the command and digests are quoted from xcii457 §2.3; not re-run in this item. No answer file was written."),
            ),
        ]),
        observation: obj(vec![
            ("emitter_exit", Json::Int(1)),
            ("answer_written", jb(false)),
            (
                "route_lines",
                arr(vec![
                    s("reason=sequential-handoff from=0 to=1 bindings=[accumulator:r11->r11@0 (64 bits); carry:c3->c0 (64 bits); stored-limb:mem[rsi + r10*8]->mem[rsi + r10*8] (64 bits)]"),
                    s("reason=sequential-assembly order=[0,1] handoffs=1"),
                ]),
            ),
            (
                "named_gap",
                s("kernel instantiation of each recurrence and the terminal bridge"),
            ),
            ("kernel_run", jb(false)),
            ("kernel_verdict", s("absent")),
        ]),
        note: "the assembly is established at the typed/certificate level; no kernel verdict is claimed and no theorem is proved.",
    })?;
    let event_cmadd_established = put(store, "event", &body_cmadd_established, &mut counts)?;

    // 7. variant-A kernel tactic exception / exit conservation (§13).
    let variant_answer_sha = match manifest_460.get("answer") {
        Some((_, digest)) if !digest.is_empty() => s(digest),
        _ => Json::Null,
    };
    let body_variant_tactic = event(EventArgs {
        recorded_at: "2026-12-10",
        attempt: "x86.bignum_madd.BIGNUM_MADD_CORRECT/variantA-sealed-11G",
        parent: None,
        obligation: "sealed adjudication of the renamed variant-A bignum_madd answer",
        context: "x86; variant A renames all eight internal roles; sealed run made at an explicitly recorded 11G cap",
        backend: "sealed_capture / HOL Light kernel tactic",
        before: obj(vec![
            (
                "state",
                s("a sealed run of the variant-A answer was started; the post-store conservation gate was not closed"),
            ),
            ("answer_sha256", variant_answer_sha),
        ]),
        outcome: obj(vec![
            ("type", s("backend_exception")),
            (
                "diagnostic",
                s("EXIT_CONSERVATION_UNCLOSED: post-store conservation; ===TACTIC EXCEPTION=== Failure(\"hd\")"),
            ),
            (
                "detail",
                s("the kernel close raised a tactic exception; the adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)"),
            ),
        ]),
        operation: obj(vec![
            ("name", s("sealed-kernel-close")),
            (
                "detail",
                s("run the sealed adjudication on the variant-A answer"),
            ),
        ]),
        dependencies: vec![
            dep(
                "post-store conservation",
                "the exit-conservation gate the close must discharge",
            ),
            dep(
                "variant-A object",
                "the all-eight-role renamed x86 implementation object",
            ),
        ],
        cost: cost(
            None,
            peak_match.map(|peak| peak * 1024),
            None,
            Some("sampled_group_peak_rss_kb is quoted from the capped run in xcii460 §13; wall time and steps are not recorded"),
        ),
        provenance: provenance_460.clone(),
        retention_tier: "diagnostic",
        retention_artifact: Some(RECEIPT_460),
        replay: obj(vec![
            ("status", s("command-recorded-not-run")),
            (
                "command",
                s(&command(
                    &section_13,
                    "--object .bench/s2n-bignum/x86/generic/bignum_madd_variant.o",
                )?),
            ),
            ("artifacts", arr(artifacts_460.clone())),
            (
                "note",
                s("the command and manifest digests are quoted from xcii460 §13; not re-run in this item"),
            ),
        ]),
        observation: obj(vec![
            (
                "exit_conservation",
                s("EXIT_CONSERVATION_UNCLOSED: post-store conservation"),
            ),
            ("tactic_exception", s("Failure(\"hd\")")),
            (
                "sealed",
                s("REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)"),
            ),
            ("kernel_verdict", s("absent")),
        ]),
        note: "a kernel tactic exception is an implementation/tactic fault, not a mathematical refutation; no kernel verdict is claimed.",
    })?;
    let event_variant_tactic = put(store, "event", &body_variant_tactic, &mut counts)?;

    // 8. variant-A order fix, sealed run withheld by the resource gate (§14).
    let body_order_fix = event(EventArgs {
        recorded_at: "2026-12-10",
        attempt: "x86.bignum_madd.BIGNUM_MADD_CORRECT/variantA-sealed-after-order-fix",
        parent: Some(&event_variant_tactic),
        obligation: "sealed adjudication after the invariant-window order fix",
        context: "x86; variant A; inner invariant window rendered in base-power (significance) order instead of register-token order",
        backend: "sealed_capture / HOL Light kernel tactic (withheld)",
        before: obj(vec![(
            "state",
            s("the §13 reading attributed the failure to exit-stability subgoal indexing; the indices were already the decoded post-store first-write states"),
        )]),
        outcome: obj(vec![
            ("type", s("resource_exhausted")),
            (
                "limit",
                obj(vec![
                    ("resource", s("memory")),
                    (
                        "limit",
                        s("AGENTS.md §7a three-times-cap rule for the 11G sealed run"),
                    ),
                    (
                        "observed",
                        s("available memory was below the threshold; the sealed run was withheld and recorded as a resource decision"),
                    ),
                ]),
            ),
            (
                "detail",
                s("the invariant-window order fix was applied and its regression test passes, but the sealed kernel run was not started"),
            ),
        ]),
        operation: obj(vec![
            ("name", s("sealed-kernel-close")),
            (
                "detail",
                s("run the sealed adjudication after the significance-order fix"),
            ),
        ]),
        dependencies: vec![
            dep(
                "significance-ordered invariant window",
                "inner_summary_lowered_with sorts LHS summands by base-power degree (xcii460 §14.1)",
            ),
            dep(
                "resource gate",
                "three times the cap must be available before the run",
            ),
        ],
        cost: cost(
            None,
            None,
            None,
            Some("the sealed run was not started; no cost was incurred"),
        ),
        provenance: provenance_460.clone(),
        retention_tier: "structured",
        retention_artifact: Some(RECEIPT_460),
        replay: obj(vec![
            ("status", s("not-recorded")),
            (
                "reason",
                s("the sealed run was withheld, so there is no observation to replay; xcii460 §14.4 quotes the ready-to-run command but it was not executed"),
            ),
        ]),
        observation: obj(vec![
            (
                "order_fix",
                s("inner_summary_lowered_with retains each LHS summand with its base-power degree and stably sorts by degree ascending"),
            ),
            (
                "regression_test",
                s("a_renamed_accumulator_invariant_is_in_significance_order passes"),
            ),
            ("sealed_run", s("withheld by the resource gate")),
            ("kernel_verdict", s("absent")),
        ]),
        note: "resource exhaustion is an operational limit; it neither refutes nor confirms the proposition. No kernel verdict is claimed.",
    })?;
    let event_order_fix = put(store, "event", &body_order_fix, &mut counts)?;

    // 9. schedule-reordering outer-composition residual.
    let sched_object_sha = "dd0d3ee3b7ca7d2a2512d083518098a2d71834f6bab2ce20bb8360b3126cde2f";
    let sched_query_sha = "2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18";
    let sched_refusal =
        "the outer contract refuses: the rbx loop is not contained in the rbx loop's CFG region";
    let body_sched_residual = event(EventArgs {
        recorded_at: "2026-12-11",
        attempt: "x86.bignum_madd.BIGNUM_MADD_CORRECT/schedule_reordering_000/outer-composition",
        parent: None,
        obligation: "compose the scheduled (reordered) bignum_madd outer loop",
        context: "x86; variable-length madd; schedule_reordering variants 000, 016, 035-041 (9 of 50); outer/inner loop composition",
        backend: "emit_x86 / arith_derive::OuterIndexRelation::derive",
        before: obj(vec![(
            "state",
            s("emitter at staging 0066ee0; the outer contract refused before emission"),
        )]),
        outcome: obj(vec![
            ("type", s("residual")),
            ("residual", s(sched_refusal)),
        ]),
        operation: obj(vec![
            ("name", s("outer-composition")),
            (
                "detail",
                s("derive the outer index relation from the decoded step stream"),
            ),
        ]),
        dependencies: vec![dep(
            "loop identity",
            "the outer and inner counters resolve to distinct nested CFG regions",
        )],
        cost: cost(None, None, None, None),
        provenance: provenance_464.clone(),
        retention_tier: "diagnostic",
        retention_artifact: None,
        replay: obj(vec![
            ("status", s("command-recorded-not-run")),
            (
                "command",
                s("./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --query .bench/xcii464/query/schedule_reordering_000.query --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_000.o --mode answer --out /tmp/sched000.answer"),
            ),
        ]),
        observation: obj(vec![
            ("object_sha256", s(sched_object_sha)),
            ("query_sha256", s(sched_query_sha)),
            ("refusal", s(sched_refusal)),
            ("status", s("refused")),
            (
                "variants",
                arr(vec![
                    s("000"),
                    s("016"),
                    s("035"),
                    s("036"),
                    s("037"),
                    s("038"),
                    s("039"),
                    s("040"),
                    s("041"),
                ]),
            ),
        ]),
        note: "a typed composition residual; it names a missing decoded fact, not a false theorem",
    })?;
    let event_sched_residual = put(store, "event", &body_sched_residual, &mut counts)?;

    // 10. schedule-reordering kernel tactic exception.
    let body_sched_kernel = event(EventArgs {
        recorded_at: "2026-12-11",
        attempt: "x86.bignum_madd.BIGNUM_MADD_CORRECT/schedule_reordering_000/kernel",
        parent: None,
        obligation: "kernel-check the emitted schedule-reordered madd candidate",
        context: "x86; schedule_reordering variant 000; sealed capture under HOL Light",
        backend: "tools/sealed_capture.sh (HOL Light x86 model)",
        before: obj(vec![(
            "state",
            s("the candidate emits (168731 B, sha256 41effe8f...) after the loop/counter/bound generalisation"),
        )]),
        outcome: obj(vec![
            ("type", s("backend_exception")),
            ("diagnostic", s("Failure(\"hd\")")),
        ]),
        operation: obj(vec![
            ("name", s("sealed-capture")),
            (
                "detail",
                s("replay the emitted answer against the object in the kernel"),
            ),
        ]),
        dependencies: vec![dep(
            "schedule-independent proof script",
            "the generated tactic stepping must match the decoded instruction order",
        )],
        cost: cost(None, None, None, None),
        provenance: vec![
            source(repo_root, RECEIPT_474, "command-shape")?,
            obj(vec![
                ("role", s("generator")),
                ("path", s("src/tools/emit.rs")),
                ("sha256", s(EMIT_RS_RECORDED_SHA256)),
            ]),
        ],
        retention_tier: "diagnostic",
        retention_artifact: None,
        replay: obj(vec![
            ("status", s("command-recorded-not-run")),
            (
                "command",
                s(concat!(
                    "tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 --statement .bench/xcii464/query/schedule_reordering_000.query --library-dir .bench/xcii34/gen --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_000.o --answer .bench/xcii464/answer/schedule_reordering_000.generated.answer --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 --workdir ",
                    env!("CARGO_MANIFEST_DIR"),
                    "/.bench/xcii482/sealed_000c"
                )),
            ),
        ]),
        observation: obj(vec![
            (
                "answer_sha256",
                s("41effe8f610fb49ba00ddf78894b15a448cb019295fad03e98c7783cd2e816ae"),
            ),
            (
                "baseline",
                s("variant 001, same family, closes: status=checked hyp=0 frees=0 axiom_mask=1,2,3; strict admission refused by ObjectMismatch"),
            ),
            ("exception", s("Failure(\"hd\")")),
            (
                "newly_emitted_checked",
                obj(vec![
                    ("000", s("Failure(\"hd\")")),
                    ("016", s("Failure(\"hd\")")),
                    ("035", s("Failure(\"hd\")")),
                    ("036", s("Failure(\"hd\")")),
                    ("037", s("Failure(\"tryfind\")/Failure(\"dest_eq\")")),
                    ("038", s("Failure(\"tryfind\")/Failure(\"dest_eq\")")),
                    ("039", s("Failure(\"tryfind\")/Failure(\"dest_eq\")")),
                    ("040", s("Failure(\"tryfind\")/Failure(\"dest_eq\")")),
                    ("041", s("Failure(\"tryfind\")/Failure(\"dest_eq\")")),
                ]),
            ),
            ("object_sha256", s(sched_object_sha)),
            ("status", s("tactic-exception")),
            ("variant", s("000")),
        ]),
        note: "a tactic fault in the emitted proof script; it is not a refutation of the theorem",
    })?;
    let event_sched_kernel = put(store, "event", &body_sched_kernel, &mut counts)?;

    // Appended diagnoses (never edits to the observations above).
    let body_diag_x86 = diagnosis(
        &event_x86_refusal,
        "assurance_refusal",
        "high",
        "confirms",
        None,
        vec![ev(
            X86_REFUSAL,
            "status=refused, reason=no-audited-answer-identity",
        )],
        "the observation is a strict-admission policy refusal; the reason string is the whole finding and no mathematical claim follows",
    );
    let _ = put(store, "diagnosis", &body_diag_x86, &mut counts)?;
    let body_diag_coarse = diagnosis(
        &event_n25519_coarse,
        "mathematical_residual",
        "medium",
        "confirms",
        None,
        vec![ev(
            RECEIPT_455,
            "§5 names the residual; §7 shows rc=1 and no answer file",
        )],
        "a named modular-reduction residual; the emitter wrote no answer so no sealed adjudication exists",
    );
    let _ = put(store, "diagnosis", &body_diag_coarse, &mut counts)?;
    let body_diag_refined = diagnosis(
        &event_reduce_step,
        "mathematical_residual",
        "medium",
        "confirms",
        None,
        vec![ev(
            RECEIPT_455,
            "§3 replay over 200005 cases; §4 kernel-checked lemmas",
        )],
        "the residual is strictly smaller and named; the replay confirms the arithmetic function, not the machine-checked lemma",
    );
    let _ = put(store, "diagnosis", &body_diag_refined, &mut counts)?;
    let body_diag_memdest = diagnosis(
        &event_cmadd_memdest,
        "semantic_gap",
        "high",
        "confirms",
        None,
        vec![ev(
            RECEIPT_456,
            "§1.1 removes the blanket refusal; §3 names the typed refusals",
        )],
        "a typed-lift capability gap, replaced by the stored-limb channel; it was never a claim about the routine's correctness",
    );
    let _ = put(store, "diagnosis", &body_diag_memdest, &mut counts)?;
    let body_diag_gap = diagnosis(
        &event_cmadd_gap,
        "semantic_gap",
        "high",
        "confirms",
        None,
        vec![ev(
            RECEIPT_456,
            "§4.3 REFUSED at close with the sequential assembly sentence",
        )],
        "the remaining gap is phase assembly, not arithmetic; the answer is absent and no kernel verdict exists",
    );
    let _ = put(store, "diagnosis", &body_diag_gap, &mut counts)?;
    let body_diag_established = diagnosis(
        &event_cmadd_established,
        "mathematical_residual",
        "medium",
        "confirms",
        None,
        vec![ev(
            RECEIPT_457,
            "§2.3 sequential-assembly order=[0,1] handoffs=1; no answer",
        )],
        "the assembly is established at the typed/certificate level; the remaining residual is kernel instantiation and no answer was emitted",
    );
    let _ = put(store, "diagnosis", &body_diag_established, &mut counts)?;
    let body_diag_tactic_initial = diagnosis(
        &event_variant_tactic,
        "implementation_defect",
        "medium",
        "confirms",
        None,
        vec![ev(
            RECEIPT_460,
            "§13 addendum: EXIT_CONSERVATION_UNCLOSED and Failure(\"hd\")",
        )],
        "the §13 reading attributed the tactic exception to exit-stability subgoal indexing derived from the original accumulator letters",
    );
    let diag_tactic_initial = put(store, "diagnosis", &body_diag_tactic_initial, &mut counts)?;
    let body_diag_tactic_corrected = diagnosis(
        &event_variant_tactic,
        "representation_mismatch",
        "high",
        "supersedes",
        Some(&diag_tactic_initial),
        vec![
            ev(
                RECEIPT_460,
                "§14.1 root cause; §14.6 supersedes the §13 diagnosis",
            ),
            ev(
                RECEIPT_460,
                "the significance-order regression test passes",
            ),
        ],
        "§14 corrects §13: the stability indices were already the decoded post-store first-write states; the blocker was the inner invariant's accumulator-window order",
    );
    let _ = put(store, "diagnosis", &body_diag_tactic_corrected, &mut counts)?;
    let body_diag_order_fix = diagnosis(
        &event_order_fix,
        "resource_exhaustion",
        "high",
        "confirms",
        None,
        vec![ev(
            RECEIPT_460,
            "§14.4 records available memory below three times the cap",
        )],
        "the sealed run was withheld by the resource gate; the order fix is unverified by a kernel run and no verdict is claimed",
    );
    let _ = put(store, "diagnosis", &body_diag_order_fix, &mut counts)?;
    let body_diag_sched_kernel = diagnosis(
        &event_sched_kernel,
        "tactic_failure",
        "high",
        "confirms",
        None,
        vec![
            ev(
                "src/tools/emit.rs",
                "the X86_VACCSTEP_KEEP_TAC / simulation stepping is generated from the step stream and is sensitive to the exact instruction order",
            ),
            ev(
                RECEIPT_464,
                "the schedule operator was recorded as emission-level only; no kernel verdict was claimed for it",
            ),
        ],
        "Emission transferred to all nine schedules, but the generated proof script still encodes the original instruction order. The baseline variant 001 closes, so the kernel is sound and the object is checkable; the residual is in the candidate, not the kernel. A schedule-independent proof-script generator (out of the allowed file scope) is still required.",
    );
    let _ = put(store, "diagnosis", &body_diag_sched_kernel, &mut counts)?;
    let body_diag_sched_residual = diagnosis(
        &event_sched_residual,
        "abstraction_gap",
        "high",
        "corrects",
        None,
        vec![
            ev(
                "src/tools/arith_derive/eliminate.rs",
                "loop_of_counter took the first counter update and its innermost loop, so one register carrying two counters returned one region for both",
            ),
            ev(
                "src/tools/shape.rs",
                "test_register inspected only the instruction immediately before the branch, so a scheduled flag-preserving mov hid the cmp and the outer phase fell back to the inner counter",
            ),
        ],
        "The refusal was not a genuine non-nesting. A register reused across the two loops made the first-update lookup return the same innermost loop for both counters, and the phase counter was mis-selected when a flag-preserving instruction sat between the compare and its branch. The mechanism is loop/test selection by adjacency rather than by CFG structure.",
    );
    let _ = put(store, "diagnosis", &body_diag_sched_residual, &mut counts)?;

    // Causal / structural links.
    let body_link = link(
        &event_n25519_coarse,
        &event_reduce_step,
        "refines",
        "established",
        vec![ev(
            RECEIPT_455,
            "§5 replaces the coarse residual with REDUCE_STEP_ARITH and its application",
        )],
        None,
    );
    let _ = put(store, "link", &body_link, &mut counts)?;
    let body_link = link(
        &event_cmadd_memdest,
        &event_cmadd_gap,
        "resolved_by",
        "established",
        vec![ev(
            RECEIPT_456,
            "§1.1 stored-limb address/read/write composes the tail recurrence; §4.3 relation",
        )],
        None,
    );
    let _ = put(store, "link", &body_link, &mut counts)?;
    let body_link = link(
        &event_cmadd_gap,
        &event_cmadd_established,
        "resolved_by",
        "established",
        vec![ev(
            RECEIPT_457,
            "§2.3 order=[0,1] handoffs=1; the assembly no longer requires nested",
        )],
        None,
    );
    let _ = put(store, "link", &body_link, &mut counts)?;
    let body_link = link(
        &event_cmadd_established,
        &event_cmadd_gap,
        "depends_on",
        "established",
        vec![ev(
            RECEIPT_457,
            "the assembler composes the xcii456 stored-limb channel; it does not replace it",
        )],
        None,
    );
    let _ = put(store, "link", &body_link, &mut counts)?;
    let body_link = link(
        &event_variant_tactic,
        &event_order_fix,
        "resolved_by",
        "hypothesis",
        vec![ev(
            RECEIPT_460,
            "§14.1 root-cause fix and passing regression test",
        )],
        Some("the root cause is fixed at the emitter level, but no sealed kernel run was made; the resolution is not independently established"),
    );
    let _ = put(store, "link", &body_link, &mut counts)?;
    let body_link = link(
        &event_order_fix,
        &event_variant_tactic,
        "caused_by",
        "hypothesis",
        vec![ev(
            RECEIPT_460,
            "§14 is the follow-up task to the §13 tactic exception",
        )],
        Some("task sequencing is documented; mechanistic causality is not proved"),
    );
    let _ = put(store, "link", &body_link, &mut counts)?;
    let body_link = link(
        &event_sched_residual,
        &event_sched_kernel,
        "refines",
        "established",
        vec![ev(
            RECEIPT_482,
            "the loop-identity refusal no longer occurs; the same schedules now emit and fail at the kernel tactic stage",
        )],
        Some("the original outer-composition residual is refined to the remaining schedule-sensitive kernel tactic failure"),
    );
    let _ = put(store, "link", &body_link, &mut counts)?;

    // Negative knowledge: empirical only, zero certified impossibilities.
    let body_negative = negative(
        "semantic_gap",
        "a memory destination without a typed stored-limb address cannot be lifted into the carry recurrence",
        "x86 typed lift: memory destination without a typed stored-limb address",
        vec![&event_cmadd_memdest],
        1,
        1,
        vec![ev(
            RECEIPT_456,
            "§1 replaces the blanket refusal with a typed channel",
        )],
    );
    let _ = put(store, "negative", &body_negative, &mut counts)?;
    let body_negative = negative(
        "semantic_gap",
        "requiring a nested phase pair leaves disjoint sequential phases unassembled in the madd answer path",
        "x86 madd answer path: nested-only phase assembly",
        vec![&event_cmadd_gap],
        1,
        1,
        vec![ev(
            RECEIPT_457,
            "§1 the block is deliberately not gated on plan.nested",
        )],
    );
    let _ = put(store, "negative", &body_negative, &mut counts)?;
    let body_negative = negative(
        "representation_mismatch",
        "register-token order is not significance order for a renamed accumulator window",
        "positional invariant renderer: register-token iteration order",
        vec![&event_variant_tactic, &event_order_fix],
        1,
        2,
        vec![ev(
            RECEIPT_460,
            "§14.1 the token order produced B*mid + low + B^2*high",
        )],
    );
    let _ = put(store, "negative", &body_negative, &mut counts)?;

    store.write_index()?;
    Ok((counts.added, counts.duplicate))
}
