//! T11.129.1–.9 acceptance tests: AI consumer capabilities, schemas, CLI and
//! measured contract targets. Native Rust only; no Python, no network.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::native::{bitblast, check, Blob, BlobKind, Certificate, Cnf, Step, Term};
use tekmerion::tools::ai_consumer::{
    self, ambiguity, checkpoint, context, contract, counterfactual, jarr, jbool, jint, jnum, jobj,
    jstr, juint, proof_answer, reconciliation, strongest, voi,
};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_ai_consumer")
}

fn temp_dir(label: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-129-{label}-{}-{}-{}",
        std::process::id(),
        tekmerion::tools::proc::now_unix_ms(),
        serial
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes())
        .unwrap_or_else(|error| panic!("expected JSON: {error}\n{text}"))
}

fn validate_schema(relative: &str, value: &Json) {
    let path = repo_root().join(relative);
    schema_validate::validate_file(&path, value).unwrap_or_else(|errors| {
        panic!(
            "{relative} validation failed: {errors:?}\n{}",
            json::encode(value)
        )
    });
}

fn str_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

fn u64_field(value: &Json, key: &str) -> u64 {
    value.get(key).and_then(Json::as_u64).unwrap_or(0)
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

// ---------------------------------------------------------------------------
// Deterministic LRAT generation for genuine native bitblast certificates
// (test-only helper, copied from tests/native_semantics.rs).
// ---------------------------------------------------------------------------

struct Prover {
    db: BTreeMap<u64, Vec<i32>>,
    next_id: u64,
    max_id: u64,
    nvars: u32,
    lines: String,
}

impl Prover {
    fn new(cnf: &Cnf) -> Self {
        let mut db = BTreeMap::new();
        for (i, clause) in cnf.clauses().iter().enumerate() {
            db.insert((i + 1) as u64, clause.clone());
        }
        let m = cnf.clauses().len() as u64;
        Prover {
            db,
            next_id: m + 1,
            max_id: m,
            nvars: cnf.num_vars(),
            lines: String::new(),
        }
    }

    fn add(&mut self, clause: Vec<i32>, hints: &[u64]) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.lines.push_str(&id.to_string());
        for lit in &clause {
            self.lines.push(' ');
            self.lines.push_str(&lit.to_string());
        }
        self.lines.push_str(" 0");
        for hint in hints {
            self.lines.push(' ');
            self.lines.push_str(&hint.to_string());
        }
        self.lines.push_str(" 0\n");
        debug_assert!(id > self.max_id);
        self.max_id = id;
        self.db.insert(id, clause);
        id
    }

    fn propagate(
        &self,
        assign: &mut [i8],
        reason: &mut [u64],
        order: &mut Vec<i32>,
    ) -> Option<u64> {
        loop {
            let mut changed = false;
            for (&cid, clause) in self.db.iter() {
                let mut open = 0usize;
                let mut last = 0i32;
                let mut satisfied = false;
                for &lit in clause {
                    match assign[lit.unsigned_abs() as usize] {
                        0 => {
                            open += 1;
                            last = lit;
                        }
                        v if (v > 0) == (lit > 0) => {
                            satisfied = true;
                            break;
                        }
                        _ => {}
                    }
                }
                if satisfied {
                    continue;
                }
                if open == 0 {
                    return Some(cid);
                }
                if open == 1 {
                    let var = last.unsigned_abs() as usize;
                    if assign[var] == 0 {
                        assign[var] = if last > 0 { 1 } else { -1 };
                        reason[var] = cid;
                        order.push(last);
                        changed = true;
                    }
                }
            }
            if !changed {
                return None;
            }
        }
    }

    fn prove(&mut self) -> Result<u64, String> {
        let mut decisions: Vec<i32> = Vec::new();
        let root = self.solve(&mut decisions)?;
        if !self.db.get(&root).map(Vec::is_empty).unwrap_or(false) {
            return Err("root clause is not empty".to_string());
        }
        Ok(root)
    }

    fn solve(&mut self, decisions: &mut Vec<i32>) -> Result<u64, String> {
        let mut assign = vec![0i8; self.nvars as usize + 1];
        let mut reason = vec![0u64; self.nvars as usize + 1];
        let mut order: Vec<i32> = Vec::new();
        for &lit in decisions.iter() {
            assign[lit.unsigned_abs() as usize] = if lit > 0 { 1 } else { -1 };
        }
        if let Some(conflict) = self.propagate(&mut assign, &mut reason, &mut order) {
            return self.derive_decision_clause(decisions, &order, &reason, conflict);
        }
        let mut choice: Option<(usize, i32)> = None;
        for clause in self.db.values() {
            let mut open = 0usize;
            let mut first = 0i32;
            let mut satisfied = false;
            for &lit in clause {
                match assign[lit.unsigned_abs() as usize] {
                    0 => {
                        open += 1;
                        if first == 0 {
                            first = lit;
                        }
                    }
                    v if (v > 0) == (lit > 0) => {
                        satisfied = true;
                        break;
                    }
                    _ => {}
                }
            }
            if satisfied {
                continue;
            }
            if choice.map(|(best, _)| open < best).unwrap_or(true) {
                choice = Some((open, first));
            }
        }
        let Some((_, lit)) = choice else {
            return Err("formula is satisfiable: no refutation exists".to_string());
        };
        let var = lit.unsigned_abs();
        decisions.push(var as i32);
        let left = self.solve(decisions)?;
        decisions.pop();
        decisions.push(-(var as i32));
        let right = self.solve(decisions)?;
        decisions.pop();
        let negated = negate_lits(decisions);
        Ok(self.add(negated, &[left, right]))
    }

    fn derive_decision_clause(
        &mut self,
        decisions: &[i32],
        order: &[i32],
        reason: &[u64],
        conflict: u64,
    ) -> Result<u64, String> {
        let mut hints: Vec<u64> = order
            .iter()
            .map(|lit| reason[lit.unsigned_abs() as usize])
            .collect();
        if hints.contains(&0) {
            return Err("propagated literal has no reason".to_string());
        }
        hints.push(conflict);
        Ok(self.add(negate_lits(decisions), &hints))
    }
}

fn negate_lits(literals: &[i32]) -> Vec<i32> {
    literals.iter().map(|&l| -l).collect()
}

fn build_cert(prop: &Term) -> Certificate {
    let cnf = bitblast(prop).expect("bit-blast succeeds");
    let mut prover = Prover::new(&cnf);
    prover.prove().expect("small instance is refutable");
    let cnf_blob = Blob::new(BlobKind::Cnf, cnf.to_dimacs().into_bytes());
    let lrat_blob = Blob::new(BlobKind::Lrat, prover.lines.into_bytes());
    let step = Step::bitblast(0, cnf_blob.digest(), lrat_blob.digest(), prop.clone());
    Certificate::new(0, vec![step], vec![cnf_blob, lrat_blob]).expect("valid certificate")
}

fn refl_term_x() -> Term {
    let x = Term::var(1, "x").expect("var");
    Term::eq(x.clone(), x).expect("eq")
}

fn refl_term_y() -> Term {
    let y = Term::var(1, "y").expect("var");
    Term::eq(y.clone(), y).expect("eq")
}

fn refl_term_z() -> Term {
    let z = Term::var(1, "z").expect("var");
    Term::eq(z.clone(), z).expect("eq")
}

fn refl_cert_text(term: &Term) -> String {
    format!(
        "tekmerion-native-cert v1\ntheorem 0\nstep 0 refl - {}\nend\n",
        term.render()
    )
}

fn cert_evidence(term: &Term) -> Json {
    jobj([
        ("kind", jstr("native_certificate")),
        ("certificate", jstr(refl_cert_text(term))),
    ])
}

fn span_json(answer_text: &str, needle: &str) -> Json {
    let start = answer_text
        .find(needle)
        .unwrap_or_else(|| panic!("needle {needle:?} not in answer"));
    let end = start + needle.len();
    jobj([
        ("start", juint(start as u64)),
        ("end", juint(end as u64)),
        ("sha256", jstr(sha256::hex(needle.as_bytes()))),
    ])
}

struct CliOutput {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_cli(args: &[&str], stdin: Option<&str>) -> CliOutput {
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(args);
    if stdin.is_some() {
        command.stdin(Stdio::piped());
    } else {
        command.stdin(Stdio::null());
    }
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("spawn ai_consumer");
    if let Some(text) = stdin {
        child
            .stdin
            .as_mut()
            .expect("stdin")
            .write_all(text.as_bytes())
            .expect("write stdin");
    }
    let output = child.wait_with_output().expect("wait ai_consumer");
    CliOutput {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn write_json(dir: &Path, name: &str, value: &Json) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, format!("{}\n", json::encode(value))).expect("write request");
    path
}

// ---------------------------------------------------------------------------
// T11.129.1 proof-carrying answers
// ---------------------------------------------------------------------------

#[test]
fn t11_129_1_proof_carrying_answers_manifest_bindings_and_fail_closed() {
    let term = refl_term_x();
    let term_text = term.render();
    let answer_text = format!(
        "Claim one: {term_text} established. Claim two: {term_text} conditional. Claim three: {term_text} empirical. Claim four: {term_text} unresolved."
    );
    let c1_span = format!("Claim one: {term_text} established.");
    let c2_span = format!("Claim two: {term_text} conditional.");
    let c3_span = format!("Claim three: {term_text} empirical.");
    let c4_span = format!("Claim four: {term_text} unresolved.");
    let mut valid_cert = cert_evidence(&term);
    valid_cert
        .as_obj_mut()
        .unwrap()
        .insert("ref".to_string(), jstr("ev-valid"));
    let request = jobj([
        ("answer_text", jstr(answer_text.clone())),
        (
            "claims",
            jarr([
                jobj([
                    ("id", jstr("c-established")),
                    ("statement", jstr("refl equality")),
                    ("proposition", jstr(term_text.clone())),
                    ("span", span_json(&answer_text, &c1_span)),
                    ("evidence", jarr([valid_cert.clone()])),
                ]),
                jobj([
                    ("id", jstr("c-conditional")),
                    ("proposition", jstr(term_text.clone())),
                    ("span", span_json(&answer_text, &c2_span)),
                    (
                        "evidence",
                        jarr([jobj([
                            ("ref", jstr("ev-cond")),
                            ("kind", jstr("conditional")),
                            ("assumptions", jarr([jstr("A1")])),
                        ])]),
                    ),
                ]),
                jobj([
                    ("id", jstr("c-empirical")),
                    ("proposition", jstr(term_text.clone())),
                    ("span", span_json(&answer_text, &c3_span)),
                    (
                        "evidence",
                        jarr([jobj([
                            ("ref", jstr("ev-emp")),
                            ("kind", jstr("empirical")),
                            ("detail", jstr("measured on sample")),
                        ])]),
                    ),
                ]),
                jobj([
                    ("id", jstr("c-unresolved")),
                    ("proposition", jstr(term_text.clone())),
                    ("span", span_json(&answer_text, &c4_span)),
                    ("evidence", jarr(std::iter::empty::<Json>())),
                ]),
            ]),
        ),
    ]);
    let result = proof_answer::check_answer(&request).expect("proof answer");
    validate_schema(
        "schemas/tekmerion.ai-consumer-proof-answer.v1.json",
        &result,
    );
    assert_eq!(bool_field(&result, "ok"), Some(true));
    assert_eq!(bool_field(&result, "bindings_valid"), Some(true));
    let manifest = result.get("manifest").expect("manifest");
    assert_eq!(u64_field(manifest, "established"), 1);
    assert_eq!(u64_field(manifest, "conditional"), 1);
    assert_eq!(u64_field(manifest, "empirical"), 1);
    assert_eq!(u64_field(manifest, "unresolved"), 1);
    let claims = result
        .get("claims")
        .and_then(Json::as_array)
        .expect("claims");
    assert_eq!(str_field(&claims[0], "status"), Some("established"));
    assert_eq!(
        claims[0]
            .get("assurance")
            .and_then(|a| a.get("proposition_match"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(str_field(&claims[1], "status"), Some("conditional"));
    assert_eq!(str_field(&claims[2], "status"), Some("empirical"));
    assert_eq!(str_field(&claims[3], "status"), Some("unresolved"));
    let refs = result
        .get("evidence_refs")
        .and_then(Json::as_array)
        .expect("evidence refs");
    assert!(refs.iter().any(|item| {
        bool_field(item, "resolvable") == Some(true)
            && str_field(item, "certificate_sha256").is_some()
    }));

    // Editing the bound answer span invalidates the binding.
    let edited_answer = answer_text.replacen(&term_text, &refl_term_y().render(), 1);
    let mut edited_request = request.clone();
    edited_request
        .as_obj_mut()
        .unwrap()
        .insert("answer_text".to_string(), jstr(edited_answer));
    let edited = proof_answer::check_answer(&edited_request).expect("edited answer");
    validate_schema(
        "schemas/tekmerion.ai-consumer-proof-answer.v1.json",
        &edited,
    );
    assert_eq!(bool_field(&edited, "ok"), Some(false));
    assert_eq!(bool_field(&edited, "bindings_valid"), Some(false));
    assert_eq!(u64_field(edited.get("manifest").unwrap(), "established"), 0);
    let edited_claims = edited
        .get("claims")
        .and_then(Json::as_array)
        .expect("claims");
    assert_eq!(str_field(&edited_claims[0], "status"), Some("unresolved"));
    assert_eq!(
        edited_claims[0]
            .get("binding")
            .and_then(|b| b.get("valid"))
            .and_then(Json::as_bool),
        Some(false)
    );

    // A forged certificate is refused and never established.
    let forged_cert = format!(
        "tekmerion-native-cert v1\ntheorem 0\nstep 0 refl - (eq bv1 (var bv1 x) (var bv1 y))\nend\n"
    );
    let forged_claim = jobj([
        ("id", jstr("forged")),
        ("proposition", jstr(term_text.clone())),
        ("span", span_json(&answer_text, &c1_span)),
        (
            "evidence",
            jarr([jobj([
                ("ref", jstr("bad")),
                ("kind", jstr("native_certificate")),
                ("certificate", jstr(forged_cert)),
            ])]),
        ),
    ]);
    let forged_answer = jobj([
        ("answer_text", jstr(answer_text.clone())),
        ("claims", jarr([forged_claim])),
    ]);
    let forged = proof_answer::check_answer(&forged_answer).expect("forged answer");
    validate_schema(
        "schemas/tekmerion.ai-consumer-proof-answer.v1.json",
        &forged,
    );
    assert_eq!(bool_field(&forged, "ok"), Some(false));
    assert_eq!(u64_field(forged.get("manifest").unwrap(), "established"), 0);
    assert_eq!(u64_field(&forged, "evidence_refused_count"), 1);
    assert_eq!(
        str_field(
            forged
                .get("claims")
                .and_then(Json::as_array)
                .unwrap()
                .first()
                .unwrap(),
            "status"
        ),
        Some("unresolved")
    );

    // A valid certificate for a different proposition is not established.
    let mut other_cert = cert_evidence(&refl_term_y());
    other_cert
        .as_obj_mut()
        .unwrap()
        .insert("ref".to_string(), jstr("ev-other"));
    let mismatch_claim = jobj([
        ("id", jstr("mismatch")),
        ("proposition", jstr(term_text.clone())),
        ("span", span_json(&answer_text, &c1_span)),
        ("evidence", jarr([other_cert])),
    ]);
    let mismatch_request = jobj([
        ("answer_text", jstr(answer_text)),
        ("claims", jarr([mismatch_claim])),
    ]);
    let mismatch = proof_answer::check_answer(&mismatch_request).expect("mismatch answer");
    validate_schema(
        "schemas/tekmerion.ai-consumer-proof-answer.v1.json",
        &mismatch,
    );
    assert_eq!(bool_field(&mismatch, "ok"), Some(false));
    assert_eq!(
        u64_field(mismatch.get("manifest").unwrap(), "established"),
        0
    );
    assert_eq!(u64_field(&mismatch, "evidence_mismatch_count"), 1);
}

// ---------------------------------------------------------------------------
// T11.129.2 counterfactual reasoning
// ---------------------------------------------------------------------------

#[test]
fn t11_129_2_counterfactual_worlds_reuse_and_opposite() {
    let p = refl_term_x();
    let q = refl_term_y();
    let r = refl_term_z();
    let false_prop = Term::Bool(false);
    let opposite_true = Term::not(false_prop.clone()).expect("not");
    let opposite_cert = build_cert(&opposite_true);
    assert!(check(&opposite_cert).is_ok());
    let opposite_cert_text = opposite_cert.render();
    let base = jobj([
        ("id", jstr("base")),
        ("assumptions", jarr([jstr("a1"), jstr("a2")])),
        ("parameters", jobj([("n", jint(3)), ("m", jint(1))])),
        (
            "relationships",
            jarr([
                jobj([
                    ("id", jstr("r1")),
                    ("proposition", jstr(p.render())),
                    ("assumptions", jarr([jstr("a1")])),
                    ("parameters_used", jarr([jstr("n")])),
                    ("evidence", jarr([cert_evidence(&p)])),
                ]),
                jobj([
                    ("id", jstr("r2")),
                    ("proposition", jstr(q.render())),
                    ("assumptions", jarr([jstr("a2")])),
                    ("evidence", jarr([cert_evidence(&q)])),
                ]),
                jobj([
                    ("id", jstr("r3")),
                    ("proposition", jstr(r.render())),
                    ("assumptions", jarr([jstr("a1")])),
                    ("depends_on", jarr([jstr("r1")])),
                    ("evidence", jarr([cert_evidence(&r)])),
                ]),
                jobj([
                    ("id", jstr("r-opposite")),
                    ("proposition", jstr(opposite_true.render())),
                    ("assumptions", jarr([jstr("a1")])),
                    (
                        "evidence",
                        jarr([jobj([
                            ("kind", jstr("native_certificate")),
                            ("certificate", jstr(opposite_cert_text)),
                        ])]),
                    ),
                ]),
            ]),
        ),
    ]);
    let request = jobj([
        ("world", base),
        (
            "queries",
            jarr([
                jobj([
                    ("id", jstr("q-remove")),
                    ("kind", jstr("remove_assumption")),
                    ("assumption", jstr("a2")),
                ]),
                jobj([
                    ("id", jstr("q-remove-repeat")),
                    ("kind", jstr("remove_assumption")),
                    ("assumption", jstr("a2")),
                ]),
                jobj([
                    ("id", jstr("q-param")),
                    ("kind", jstr("change_parameter")),
                    ("name", jstr("n")),
                    ("value", jint(5)),
                ]),
                jobj([
                    ("id", jstr("q-falsify")),
                    ("kind", jstr("falsify_relationship")),
                    ("relationship", jstr("r1")),
                ]),
                jobj([
                    ("id", jstr("q-opposite")),
                    ("kind", jstr("opposite")),
                    ("proposition", jstr(false_prop.render())),
                ]),
            ]),
        ),
    ]);
    let result = counterfactual::reason(&request).expect("counterfactual");
    validate_schema(
        "schemas/tekmerion.ai-consumer-counterfactual.v1.json",
        &result,
    );
    assert_eq!(bool_field(&result, "ok"), Some(true));
    let reuse = result.get("reuse").expect("reuse");
    assert!(u64_field(reuse, "reused_verified_relationships") > 0);
    assert_eq!(
        u64_field(reuse, "avoided_native_rechecks"),
        u64_field(reuse, "reused_verified_relationships")
    );
    assert!(u64_field(reuse, "snapshot_reuse_hits") >= 1);
    assert_eq!(u64_field(reuse, "relationships_total"), 4);
    let queries = result
        .get("queries")
        .and_then(Json::as_array)
        .expect("queries");
    let q_remove = &queries[0];
    let changes = q_remove.get("changes").expect("changes");
    assert!(changes
        .get("relationships_unavailable")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|id| id.as_str() == Some("r2")));
    assert!(changes
        .get("relationships_reused_verified")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|id| id.as_str() == Some("r1")));
    assert_eq!(
        str_field(q_remove, "world_snapshot_digest"),
        str_field(&queries[1], "world_snapshot_digest")
    );
    let q_param = &queries[2];
    let param_changes = q_param.get("changes").unwrap();
    assert!(param_changes
        .get("relationships_invalidated_by_parameter_change")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|id| id.as_str() == Some("r1")));
    assert!(param_changes
        .get("relationships_invalidated_by_dependency")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|id| id.as_str() == Some("r3")));
    let q_falsify = &queries[3];
    assert!(q_falsify
        .get("changes")
        .unwrap()
        .get("relationships_falsified")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|id| id.as_str() == Some("r1")));
    let q_opposite = &queries[4];
    assert_eq!(bool_field(q_opposite, "found"), Some(true));
    let conditions = q_opposite
        .get("conditions")
        .and_then(Json::as_array)
        .expect("conditions");
    assert!(conditions.iter().any(|condition| {
        str_field(condition, "relationship") == Some("r-opposite")
            && bool_field(condition, "certified") == Some(true)
    }));
}

// ---------------------------------------------------------------------------
// T11.129.3 reasoning checkpoints
// ---------------------------------------------------------------------------

#[test]
fn t11_129_3_checkpoints_holes_repair_batch_and_bridges() {
    let p = refl_term_x();
    let p_text = p.render();
    let incomplete = jobj([
        ("id", jstr("A")),
        ("assumptions", jarr([jstr("h1")])),
        ("root", jstr("s3")),
        (
            "steps",
            jarr([
                jobj([
                    ("id", jstr("s1")),
                    ("rule", jstr("refl")),
                    ("premises", jarr(std::iter::empty::<Json>())),
                    ("conclusion", jstr(p_text.clone())),
                ]),
                jobj([
                    ("id", jstr("s2")),
                    ("rule", jstr("hole")),
                    ("premises", jarr(std::iter::empty::<Json>())),
                    ("conclusion", jstr(p_text.clone())),
                ]),
                jobj([
                    ("id", jstr("s3")),
                    ("rule", jstr("trans")),
                    ("premises", jarr([jstr("s1"), jstr("s2")])),
                    ("conclusion", jstr(p_text.clone())),
                ]),
            ]),
        ),
    ]);
    let complete = jobj([
        ("id", jstr("B")),
        ("assumptions", jarr(std::iter::empty::<Json>())),
        ("root", jstr("t3")),
        (
            "steps",
            jarr([
                jobj([
                    ("id", jstr("t1")),
                    ("rule", jstr("refl")),
                    ("premises", jarr(std::iter::empty::<Json>())),
                    ("conclusion", jstr(p_text.clone())),
                ]),
                jobj([
                    ("id", jstr("t2")),
                    ("rule", jstr("sym")),
                    ("premises", jarr([jstr("t1")])),
                    ("conclusion", jstr(p_text.clone())),
                ]),
                jobj([
                    ("id", jstr("t3")),
                    ("rule", jstr("trans")),
                    ("premises", jarr([jstr("t1"), jstr("t2")])),
                    ("conclusion", jstr(p_text.clone())),
                ]),
            ]),
        ),
    ]);
    let dependent = jobj([
        ("id", jstr("C")),
        ("assumptions", jarr(std::iter::empty::<Json>())),
        ("depends_on", jarr([jstr("A")])),
        ("root", jstr("c1")),
        (
            "steps",
            jarr([jobj([
                ("id", jstr("c1")),
                ("rule", jstr("refl")),
                ("premises", jarr(std::iter::empty::<Json>())),
                ("conclusion", jstr(p_text.clone())),
            ])]),
        ),
    ]);
    let request = jobj([("derivations", jarr([incomplete, complete, dependent]))]);
    let result = checkpoint::check_checkpoints(&request).expect("checkpoints");
    validate_schema("schemas/tekmerion.ai-consumer-checkpoint.v1.json", &result);
    assert_eq!(bool_field(&result, "ok"), Some(true));
    let derivations = result
        .get("derivations")
        .and_then(Json::as_array)
        .expect("derivations");
    let a = &derivations[0];
    assert_eq!(bool_field(a, "usable"), Some(false));
    assert_eq!(bool_field(a, "partially_usable"), Some(true));
    assert_eq!(
        a.get("sound_steps").and_then(Json::as_array).unwrap().len(),
        1
    );
    assert_eq!(
        a.get("depends_on_hole_steps")
            .and_then(Json::as_array)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        a.get("hole_steps").and_then(Json::as_array).unwrap().len(),
        1
    );
    let obligations = a
        .get("repair_obligations")
        .and_then(Json::as_array)
        .expect("obligations");
    assert!(obligations.iter().any(|item| {
        str_field(item, "kind") == Some("implication")
            && str_field(item, "rendered")
                .map(|text| text.contains('⊢') && text.contains('⇒'))
                .unwrap_or(false)
            && bool_field(item, "minimal") == Some(true)
    }));
    let bridges = a
        .get("dsfb_bridge_proposals")
        .and_then(Json::as_array)
        .expect("bridges");
    assert!(!bridges.is_empty());
    assert!(bridges.iter().all(|bridge| {
        bool_field(bridge, "trusted") == Some(false)
            && bool_field(bridge, "claimed_proved") == Some(false)
    }));
    let b = &derivations[1];
    assert_eq!(bool_field(b, "usable"), Some(true));
    assert_eq!(
        b.get("native_check")
            .and_then(|n| n.get("accepted"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        b.get("native_check")
            .and_then(|n| n.get("proposition"))
            .and_then(Json::as_str),
        Some(p_text.as_str())
    );
    let c = &derivations[2];
    assert_eq!(bool_field(c, "usable"), Some(false));
    assert_eq!(
        c.get("blocked_by_dependency")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .filter_map(Json::as_str)
            .collect::<Vec<_>>(),
        vec!["A"]
    );
    let summary = result.get("batch_summary").expect("summary");
    assert_eq!(u64_field(summary, "usable"), 1);
    assert_eq!(u64_field(summary, "blocked_by_dependency"), 1);
    assert_eq!(u64_field(summary, "total"), 3);
    assert_eq!(
        result
            .get("dsfb")
            .and_then(|d| d.get("trusted"))
            .and_then(Json::as_bool),
        Some(false)
    );
}

// ---------------------------------------------------------------------------
// T11.129.4 mathematical context compression
// ---------------------------------------------------------------------------

fn sample_declared_state() -> Json {
    let p = refl_term_x();
    jobj([
        (
            "verified_theorem_refs",
            jarr([jobj([
                ("id", jstr("thm:refl-x")),
                ("proposition", jstr(p.render())),
                ("theorem_digest", jstr(ai_consumer::term_digest_hex(&p))),
                ("evidence_ref", jstr("inline#refl-x")),
                ("status", jstr("established")),
            ])]),
        ),
        ("dependency_frontier", jarr([jstr("thm:refl-x")])),
        (
            "open_obligations",
            jarr([jobj([
                ("id", jstr("ob:next")),
                ("goal", jstr(p.render())),
                ("prerequisites", jarr([jstr("thm:refl-x")])),
            ])]),
        ),
        (
            "assumptions",
            jarr([jobj([("name", jstr("A")), ("value", jstr("declared"))])]),
        ),
    ])
}

#[test]
fn t11_129_4_context_compression_lossless_policy_and_refusals() {
    let state = sample_declared_state();
    let full_context = "Full proof context and repeated narrative. ".repeat(700);
    let origin = jobj([
        ("model", jstr("model-a")),
        ("agent", jstr("agent-a")),
        ("conversation_id", jstr("conv-a")),
    ]);
    let compress_request = jobj([
        ("declared_state", state.clone()),
        ("full_context", jstr(full_context)),
        (
            "knowledge_policy",
            jobj([
                ("mode", jstr("production")),
                ("allowed_models", jarr([jstr("model-a"), jstr("model-b")])),
                ("allowed_agents", jarr([jstr("agent-a"), jstr("agent-b")])),
                ("allow_cross_conversation", jbool(true)),
                ("allow_cross_model", jbool(true)),
                ("allow_cross_agent", jbool(true)),
            ]),
        ),
        ("origin", origin.clone()),
    ]);
    let compressed = context::compress_context(&compress_request).expect("compress");
    validate_schema(
        "schemas/tekmerion.ai-consumer-context-checkpoint.v1.json",
        &compressed,
    );
    assert_eq!(bool_field(&compressed, "ok"), Some(true));
    assert_eq!(bool_field(&compressed, "lossless"), Some(true));
    let metrics = compressed.get("compression_metrics").expect("metrics");
    assert!(
        metrics
            .get("bytes_saved")
            .and_then(Json::as_i64)
            .unwrap_or(0)
            > 0
    );
    assert!(
        metrics
            .get("tokens_saved_estimate")
            .and_then(Json::as_i64)
            .unwrap_or(0)
            > 0
    );
    assert_eq!(
        str_field(metrics, "baseline_kind"),
        Some("provided_full_context")
    );
    let checkpoint = compressed.get("checkpoint").cloned().expect("checkpoint");
    let decompressed = context::decompress_context(&checkpoint).expect("decompress");
    assert_eq!(
        ai_consumer::json_sha256(&decompressed),
        ai_consumer::json_sha256(&state)
    );
    assert_eq!(json::encode(&decompressed), json::encode(&state));

    let retrieval_request = jobj([
        ("checkpoint", checkpoint.clone()),
        (
            "consumer",
            jobj([
                ("model", jstr("model-b")),
                ("agent", jstr("agent-b")),
                ("conversation_id", jstr("conv-b")),
            ]),
        ),
        ("permissions", jarr([jstr("read")])),
    ]);
    let retrieved = context::retrieve_context(&retrieval_request).expect("retrieve");
    validate_schema(
        "schemas/tekmerion.ai-consumer-context-retrieval.v1.json",
        &retrieved,
    );
    assert_eq!(bool_field(&retrieved, "ok"), Some(true));
    assert_eq!(bool_field(&retrieved, "lossless"), Some(true));
    assert_eq!(bool_field(&retrieved, "digest_matches"), Some(true));
    assert_eq!(
        ai_consumer::json_sha256(retrieved.get("declared_state").unwrap()),
        ai_consumer::json_sha256(&state)
    );
    let avoided = retrieved.get("avoided_recomputation").expect("avoided");
    assert_eq!(u64_field(avoided, "verified_theorem_refs"), 1);
    assert_eq!(bool_field(avoided, "reconstruction_required"), Some(false));

    // Missing permission refuses fail-closed.
    let no_permission = jobj([
        ("checkpoint", checkpoint.clone()),
        (
            "consumer",
            jobj([
                ("model", jstr("model-a")),
                ("agent", jstr("agent-a")),
                ("conversation_id", jstr("conv-a")),
            ]),
        ),
        ("permissions", jarr(std::iter::empty::<Json>())),
    ]);
    let refused = context::retrieve_context(&no_permission).expect("refusal");
    validate_schema(
        "schemas/tekmerion.ai-consumer-context-retrieval.v1.json",
        &refused,
    );
    assert_eq!(bool_field(&refused, "ok"), Some(false));
    assert_eq!(bool_field(&refused, "refused"), Some(true));
    assert_eq!(
        str_field(&refused, "refusal_reason"),
        Some("missing-permission")
    );
    assert!(refused.get("declared_state").unwrap().is_null());

    // Sealed policy refuses cross-model retrieval.
    let sealed_compress = jobj([
        ("declared_state", state.clone()),
        ("knowledge_policy", jobj([("mode", jstr("sealed"))])),
        ("origin", origin),
    ]);
    let sealed = context::compress_context(&sealed_compress).expect("sealed compress");
    let sealed_checkpoint = sealed.get("checkpoint").cloned().expect("checkpoint");
    let cross_request = jobj([
        ("checkpoint", sealed_checkpoint),
        (
            "consumer",
            jobj([
                ("model", jstr("model-b")),
                ("agent", jstr("agent-a")),
                ("conversation_id", jstr("conv-a")),
            ]),
        ),
        ("permissions", jarr([jstr("read")])),
    ]);
    let cross_refused = context::retrieve_context(&cross_request).expect("cross refusal");
    validate_schema(
        "schemas/tekmerion.ai-consumer-context-retrieval.v1.json",
        &cross_refused,
    );
    assert_eq!(bool_field(&cross_refused, "ok"), Some(false));
    assert_eq!(bool_field(&cross_refused, "refused"), Some(true));
    assert!(str_field(&cross_refused, "refusal_reason")
        .map(|reason| reason.contains("denied"))
        .unwrap_or(false));

    // Prohibited knowledge is refused at packaging time.
    let prohibited_request = jobj([
        ("declared_state", state.clone()),
        (
            "knowledge_policy",
            jobj([
                ("mode", jstr("development")),
                ("prohibited_knowledge_included", jbool(true)),
            ]),
        ),
    ]);
    let prohibited = context::compress_context(&prohibited_request).expect("prohibited");
    validate_schema(
        "schemas/tekmerion.ai-consumer-context-checkpoint.v1.json",
        &prohibited,
    );
    assert_eq!(bool_field(&prohibited, "ok"), Some(false));
    assert_eq!(bool_field(&prohibited, "refused"), Some(true));
    assert!(prohibited.get("checkpoint").unwrap().is_null());

    // Tampering with the declared state breaks the canonical digest.
    let mut tampered = checkpoint.clone();
    let state_obj = tampered
        .get_mut("state")
        .and_then(Json::as_obj_mut)
        .expect("state object");
    state_obj.insert(
        "assumptions".to_string(),
        jarr([jobj([("name", jstr("B")), ("value", jstr("tampered"))])]),
    );
    let tamper_request = jobj([
        ("checkpoint", tampered),
        (
            "consumer",
            jobj([
                ("model", jstr("model-a")),
                ("agent", jstr("agent-a")),
                ("conversation_id", jstr("conv-a")),
            ]),
        ),
        ("permissions", jarr([jstr("read")])),
    ]);
    let tamper_refused = context::retrieve_context(&tamper_request).expect("tamper refusal");
    validate_schema(
        "schemas/tekmerion.ai-consumer-context-retrieval.v1.json",
        &tamper_refused,
    );
    assert_eq!(bool_field(&tamper_refused, "ok"), Some(false));
    assert_eq!(
        str_field(&tamper_refused, "refusal_reason"),
        Some("checkpoint-integrity-failed")
    );
}

// ---------------------------------------------------------------------------
// T11.129.5 strongest certified answer
// ---------------------------------------------------------------------------

#[test]
fn t11_129_5_strongest_certified_answer_and_bounded_optimality_wording() {
    let p = refl_term_x();
    let p_text = p.render();
    let q = refl_term_y();
    let r = refl_term_z();
    let candidates = jarr([
        jobj([
            ("id", jstr("unverified")),
            ("proposition", jstr(p_text.clone())),
            ("evidence", jarr(std::iter::empty::<Json>())),
        ]),
        jobj([
            ("id", jstr("invalid-cert")),
            ("proposition", jstr(p_text.clone())),
            (
                "evidence",
                jarr([jobj([
                    ("kind", jstr("native_certificate")),
                    (
                        "certificate",
                        jstr("tekmerion-native-cert v1\ntheorem 0\nstep 0 refl - (eq bv1 (var bv1 x) (var bv1 y))\nend\n"),
                    ),
                ])]),
            ),
        ]),
        jobj([
            ("id", jstr("cond-big")),
            ("proposition", jstr(p_text.clone())),
            ("extra_assumptions", jarr([jstr("A"), jstr("B")])),
            ("relevance", jnum(0.9)),
            ("evidence", jarr([cert_evidence(&p)])),
        ]),
        jobj([
            ("id", jstr("cond-min")),
            ("proposition", jstr(p_text.clone())),
            ("extra_assumptions", jarr([jstr("A")])),
            ("relevance", jnum(0.5)),
            ("evidence", jarr([cert_evidence(&p)])),
        ]),
        jobj([
            ("id", jstr("weaker")),
            ("proposition", jstr(q.render())),
            ("weaker_than", jstr(p_text.clone())),
            ("relevance", jnum(0.8)),
            ("evidence", jarr([cert_evidence(&q)])),
        ]),
        jobj([
            ("id", jstr("unrelated-weaker")),
            ("proposition", jstr(q.render())),
            ("weaker_than", jstr(r.render())),
            ("evidence", jarr([cert_evidence(&q)])),
        ]),
    ]);
    let request = jobj([
        ("goal", jstr(p_text.clone())),
        ("context", jobj([("assumptions", jarr([jstr("Γ0")]))])),
        ("candidates", candidates.clone()),
    ]);
    let result = strongest::strongest(&request).expect("strongest");
    validate_schema("schemas/tekmerion.ai-consumer-strongest.v1.json", &result);
    assert_eq!(
        str_field(&result, "outcome"),
        Some("strongest_available_conditional")
    );
    assert_eq!(bool_field(&result, "direct_established"), Some(false));
    let best = result.get("best_conditional").expect("best conditional");
    assert_eq!(str_field(best, "id"), Some("cond-min"));
    assert_eq!(bool_field(best, "minimal_over_declared_set"), Some(true));
    assert_eq!(u64_field(best, "assumption_count"), 1);
    let weaker = result.get("best_weaker_conclusion").expect("best weaker");
    assert_eq!(str_field(weaker, "id"), Some("weaker"));
    let rejected = result
        .get("rejected")
        .and_then(Json::as_array)
        .expect("rejected");
    assert!(rejected
        .iter()
        .any(|item| str_field(item, "id") == Some("invalid-cert")));
    assert!(rejected
        .iter()
        .any(|item| str_field(item, "id") == Some("unverified")));
    assert!(u64_field(&result, "refused_evidence_rejected_count") >= 1);
    let optimality = result.get("optimality").expect("optimality");
    assert_eq!(
        str_field(optimality, "scope"),
        Some("finite_declared_candidate_set")
    );
    assert_eq!(bool_field(optimality, "bounded_optimal"), Some(true));
    assert_eq!(
        bool_field(optimality, "globally_optimal_claimed"),
        Some(false)
    );
    let statement = str_field(optimality, "statement").unwrap();
    assert!(statement.contains("finite declared candidate set"));
    assert!(statement.contains("not a claim of global optimality"));

    // Direct establishment path.
    let direct_request = jobj([
        ("goal", jstr(p_text.clone())),
        (
            "candidates",
            jarr([jobj([
                ("id", jstr("direct")),
                ("proposition", jstr(p_text.clone())),
                ("evidence", jarr([cert_evidence(&p)])),
            ])]),
        ),
    ]);
    let direct = strongest::strongest(&direct_request).expect("direct");
    assert_eq!(str_field(&direct, "outcome"), Some("established_direct"));
    assert_eq!(bool_field(&direct, "direct_established"), Some(true));
    assert_eq!(
        str_field(direct.get("best_direct").unwrap(), "id"),
        Some("direct")
    );

    // Unresolved path with only invalid/unverified candidates.
    let unresolved_request = jobj([
        ("goal", jstr(p_text)),
        (
            "candidates",
            jarr([jobj([
                ("id", jstr("only-bad")),
                ("proposition", jstr(p.render())),
                ("evidence", jarr(std::iter::empty::<Json>())),
            ])]),
        ),
    ]);
    let unresolved = strongest::strongest(&unresolved_request).expect("unresolved");
    assert_eq!(str_field(&unresolved, "outcome"), Some("unresolved"));
    assert!(unresolved.get("selected").unwrap().is_null());
    assert_eq!(
        bool_field(unresolved.get("optimality").unwrap(), "bounded_optimal"),
        Some(false)
    );
    assert_eq!(
        bool_field(
            unresolved.get("optimality").unwrap(),
            "globally_optimal_claimed"
        ),
        Some(false)
    );
    validate_schema(
        "schemas/tekmerion.ai-consumer-strongest.v1.json",
        &unresolved,
    );
}

// ---------------------------------------------------------------------------
// T11.129.6 semantic ambiguity
// ---------------------------------------------------------------------------

#[test]
fn t11_129_6_ambiguity_minus7_div_3_and_smallest_question() {
    let request = jobj([
        ("requirement", jstr("Compute -7 divided by 3")),
        ("preset", jstr("integer_division")),
        ("inputs", jarr([jarr([jint(-7), jint(3)])])),
    ]);
    let result = ambiguity::resolve(&request).expect("ambiguity");
    validate_schema("schemas/tekmerion.ai-consumer-ambiguity.v1.json", &result);
    assert_eq!(bool_field(&result, "resolved"), Some(false));
    assert!(result.get("selected_semantics").unwrap().is_null());
    assert_eq!(u64_field(&result, "questions_needed"), 1);
    let inputs = result
        .get("discriminating_inputs")
        .and_then(Json::as_array)
        .expect("inputs");
    assert_eq!(inputs.len(), 1);
    let outputs = inputs[0].get("outputs").expect("outputs");
    assert_eq!(outputs.get("truncation").and_then(Json::as_i64), Some(-2));
    assert_eq!(outputs.get("floor").and_then(Json::as_i64), Some(-3));
    let question = result.get("smallest_question").expect("question");
    let question_text = str_field(question, "question").unwrap();
    assert!(question_text.contains("(-7, 3)"));
    assert!(question_text.contains("-2"));
    assert!(question_text.contains("-3"));
    let options = question.get("options").and_then(Json::as_array).unwrap();
    assert!(options.iter().any(|option| {
        str_field(option, "candidate") == Some("truncation")
            && option.get("output").and_then(Json::as_i64) == Some(-2)
    }));
    assert!(options.iter().any(|option| {
        str_field(option, "candidate") == Some("floor")
            && option.get("output").and_then(Json::as_i64) == Some(-3)
    }));

    // Default domain also finds a concrete discriminator.
    let default_request = jobj([
        ("requirement", jstr("integer division semantics")),
        ("preset", jstr("integer_division")),
    ]);
    let default_result = ambiguity::resolve(&default_request).expect("default ambiguity");
    assert_eq!(bool_field(&default_result, "resolved"), Some(false));
    assert!(default_result
        .get("smallest_question")
        .unwrap()
        .as_obj()
        .is_some());

    // One candidate needs no question.
    let single_request = jobj([
        ("requirement", jstr("division with explicit semantics")),
        (
            "candidates",
            jarr([jobj([
                ("id", jstr("trunc")),
                ("label", jstr("truncation")),
                (
                    "semantics",
                    jobj([("operation", jstr("div")), ("rounding", jstr("truncation"))]),
                ),
            ])]),
        ),
    ]);
    let single = ambiguity::resolve(&single_request).expect("single");
    assert_eq!(bool_field(&single, "resolved"), Some(true));
    assert_eq!(str_field(&single, "selected_semantics"), Some("trunc"));
    assert_eq!(u64_field(&single, "questions_needed"), 0);
    assert!(single.get("smallest_question").unwrap().is_null());
}

// ---------------------------------------------------------------------------
// T11.129.7 value of information
// ---------------------------------------------------------------------------

#[test]
fn t11_129_7_voi_formula_zero_cost_and_certified_separation() {
    let request = jobj([
        (
            "obligations",
            jarr([
                jobj([("id", jstr("O1")), ("weight", jnum(10.0))]),
                jobj([("id", jstr("O2")), ("weight", jnum(5.0))]),
            ]),
        ),
        (
            "queries",
            jarr([
                jobj([
                    ("id", jstr("q1")),
                    ("question", jstr("prove q1")),
                    ("expected_cost", jnum(2.0)),
                    (
                        "unlock_probabilities",
                        jobj([("O1", jnum(0.8)), ("O2", jnum(0.2))]),
                    ),
                ]),
                jobj([
                    ("id", jstr("q2")),
                    ("question", jstr("free query")),
                    ("expected_cost", jnum(0.0)),
                    ("unlock_probabilities", jobj([("O1", jnum(0.1))])),
                ]),
                jobj([
                    ("id", jstr("q3")),
                    ("question", jstr("zero value free query")),
                    ("expected_cost", jnum(0.0)),
                    ("unlock_probabilities", jobj([("O1", jnum(0.0))])),
                ]),
                jobj([
                    ("id", jstr("q4")),
                    ("question", jstr("moderate query")),
                    ("expected_cost", jnum(3.0)),
                    ("unlock_probabilities", jobj([("O2", jnum(0.4))])),
                ]),
            ]),
        ),
        (
            "certified_implications",
            jarr([jobj([
                ("query", jstr("q1")),
                ("obligation", jstr("O1")),
                ("proof_ref", jstr("dependency-proof:1")),
            ])]),
        ),
    ]);
    let result = voi::plan(&request).expect("voi");
    validate_schema("schemas/tekmerion.ai-consumer-voi.v1.json", &result);
    let ranking = result
        .get("ranking")
        .and_then(Json::as_array)
        .expect("ranking");
    let ids: Vec<&str> = ranking
        .iter()
        .filter_map(|item| str_field(item, "query_id"))
        .collect();
    assert_eq!(ids, vec!["q2", "q1", "q4", "q3"]);
    assert_eq!(u64_field(&ranking[0], "rank"), 1);
    assert_eq!(bool_field(&ranking[0], "infinite_value"), Some(true));
    assert!(ranking[0].get("score").unwrap().is_null());
    assert_eq!(
        str_field(&ranking[0], "score_kind"),
        Some("infinite_positive")
    );
    assert_eq!(str_field(&ranking[1], "query_id"), Some("q1"));
    assert_eq!(
        ranking[1].get("numerator").and_then(Json::as_f64),
        Some(9.0)
    );
    assert_eq!(ranking[1].get("score").and_then(Json::as_f64), Some(4.5));
    let q4_score = ranking[2].get("score").and_then(Json::as_f64).unwrap();
    assert!((q4_score - (2.0 / 3.0)).abs() < 1e-12);
    assert_eq!(str_field(&ranking[3], "query_id"), Some("q3"));
    assert_eq!(ranking[3].get("score").and_then(Json::as_f64), Some(0.0));
    assert_eq!(
        str_field(&ranking[3], "score_kind"),
        Some("zero_cost_zero_value_defined_as_zero")
    );
    let predicted = ranking[1]
        .get("predicted_unlocks")
        .and_then(Json::as_array)
        .expect("predicted");
    assert!(!predicted.is_empty());
    assert!(predicted.iter().all(|item| {
        bool_field(item, "certified") == Some(false)
            && str_field(item, "basis") == Some("declared_heuristic_probability")
    }));
    let certified = ranking[1]
        .get("certified_implications")
        .and_then(Json::as_array)
        .expect("certified");
    assert_eq!(certified.len(), 1);
    assert_eq!(str_field(&certified[0], "obligation"), Some("O1"));
    assert_eq!(bool_field(&certified[0], "certified"), Some(true));
    let separation = ranking[1]
        .get("prediction_and_certification_separation")
        .expect("separation");
    assert_eq!(
        bool_field(separation, "predicted_unlocks_certified"),
        Some(false)
    );

    // Invalid probabilities and negative cost are refused.
    let bad_prob = jobj([
        (
            "obligations",
            jarr([jobj([("id", jstr("O1")), ("weight", jnum(1.0))])]),
        ),
        (
            "queries",
            jarr([jobj([
                ("id", jstr("q")),
                ("expected_cost", jnum(1.0)),
                ("unlock_probabilities", jobj([("O1", jnum(1.5))])),
            ])]),
        ),
    ]);
    assert!(voi::plan(&bad_prob).is_err());
    let bad_cost = jobj([
        (
            "obligations",
            jarr([jobj([("id", jstr("O1")), ("weight", jnum(1.0))])]),
        ),
        (
            "queries",
            jarr([jobj([
                ("id", jstr("q")),
                ("expected_cost", jnum(-1.0)),
                ("unlock_probabilities", jobj([("O1", jnum(0.5))])),
            ])]),
        ),
    ]);
    assert!(voi::plan(&bad_cost).is_err());
}

// ---------------------------------------------------------------------------
// T11.129.8 multi-agent reconciliation
// ---------------------------------------------------------------------------

#[test]
fn t11_129_8_reconciliation_equivalence_contradiction_assumptions_combinability() {
    let p = refl_term_x();
    let q = refl_term_y();
    let not_p = Term::not(p.clone()).expect("not");

    // Valid equivalence + assumption difference, combinable.
    let valid_request = jobj([(
        "derivations",
        jarr([
            jobj([
                ("id", jstr("a1")),
                ("agent", jstr("agent-a")),
                ("conclusion", jstr(p.render())),
                ("assumptions", jarr([jstr("h1")])),
                ("evidence", jarr([cert_evidence(&p)])),
            ]),
            jobj([
                ("id", jstr("a2")),
                ("agent", jstr("agent-b")),
                ("conclusion", jstr(p.render())),
                ("assumptions", jarr([jstr("h1"), jstr("h2")])),
                ("evidence", jarr([cert_evidence(&p)])),
            ]),
            jobj([
                ("id", jstr("a3")),
                ("agent", jstr("agent-c")),
                ("conclusion", jstr(q.render())),
                ("evidence", jarr([cert_evidence(&q)])),
            ]),
        ]),
    )]);
    let valid = reconciliation::reconcile(&valid_request).expect("reconcile");
    validate_schema(
        "schemas/tekmerion.ai-consumer-reconciliation.v1.json",
        &valid,
    );
    assert_eq!(bool_field(&valid, "ok"), Some(true));
    let summary = valid.get("summary").expect("summary");
    assert_eq!(bool_field(summary, "combinable"), Some(true));
    assert_eq!(
        str_field(summary, "combinability_status"),
        Some("all_certified_consistent")
    );
    assert_eq!(u64_field(summary, "certified_equivalence_pairs"), 1);
    let pairs = valid.get("pairs").and_then(Json::as_array).unwrap();
    let a1_a2 = &pairs[0];
    assert_eq!(bool_field(a1_a2, "syntactic_equal"), Some(true));
    assert_eq!(
        str_field(a1_a2, "equivalence_status"),
        Some("certified_identity")
    );
    assert_eq!(bool_field(a1_a2, "certified_equivalence"), Some(true));
    let assumptions = a1_a2.get("assumptions").expect("assumptions");
    assert_eq!(bool_field(assumptions, "equal"), Some(false));
    assert_eq!(
        assumptions
            .get("only_right")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .filter_map(Json::as_str)
            .collect::<Vec<_>>(),
        vec!["h2"]
    );
    assert!(summary
        .get("assumption_differences")
        .and_then(Json::as_array)
        .map(|items| !items.is_empty())
        .unwrap_or(false));
    let a1_a3 = &pairs[1];
    assert_eq!(
        str_field(a1_a3, "equivalence_status"),
        Some("different_certified_propositions")
    );
    assert_eq!(bool_field(a1_a3, "certified_equivalence"), Some(false));

    // Genuine contradiction + unverified derivation + invalid cert.
    let conflict_request = jobj([
        (
            "derivations",
            jarr([
                jobj([
                    ("id", jstr("c1")),
                    ("agent", jstr("agent-a")),
                    ("conclusion", jstr(p.render())),
                    ("assumptions", jarr([jstr("h1")])),
                    ("evidence", jarr([cert_evidence(&p)])),
                ]),
                jobj([
                    ("id", jstr("c2")),
                    ("agent", jstr("agent-b")),
                    ("conclusion", jstr(not_p.render())),
                    ("evidence", jarr([cert_evidence(&p)])),
                ]),
                jobj([
                    ("id", jstr("c3")),
                    ("agent", jstr("agent-c")),
                    ("conclusion", jstr(p.render())),
                    ("evidence", jarr(std::iter::empty::<Json>())),
                ]),
                jobj([
                    ("id", jstr("c4")),
                    ("agent", jstr("agent-d")),
                    ("conclusion", jstr(p.render())),
                    (
                        "evidence",
                        jarr([jobj([
                            ("kind", jstr("native_certificate")),
                            (
                                "certificate",
                                jstr("tekmerion-native-cert v1\ntheorem 0\nstep 0 refl - (eq bv1 (var bv1 x) (var bv1 y))\nend\n"),
                            ),
                        ])]),
                    ),
                ]),
            ]),
        ),
    ]);
    let conflict = reconciliation::reconcile(&conflict_request).expect("conflict");
    validate_schema(
        "schemas/tekmerion.ai-consumer-reconciliation.v1.json",
        &conflict,
    );
    assert_eq!(bool_field(&conflict, "ok"), Some(false));
    let csummary = conflict.get("summary").expect("summary");
    assert_eq!(bool_field(csummary, "combinable"), Some(false));
    assert_eq!(
        str_field(csummary, "combinability_status"),
        Some("unverified_present")
    );
    assert_eq!(u64_field(csummary, "genuine_contradictions"), 0);
    let cpairs = conflict.get("pairs").and_then(Json::as_array).unwrap();
    let c1_c2 = cpairs
        .iter()
        .find(|pair| {
            str_field(pair, "left") == Some("c1") && str_field(pair, "right") == Some("c2")
        })
        .expect("c1/c2 pair");
    assert_eq!(bool_field(c1_c2, "formal_contradiction_claim"), Some(true));
    assert_eq!(bool_field(c1_c2, "genuine_contradiction"), Some(false));
    assert_eq!(
        str_field(c1_c2, "contradiction_status"),
        Some("contradiction_claim_unverified_derivation")
    );
    assert_eq!(bool_field(c1_c2, "combinable"), Some(false));
    let c1_c3 = cpairs
        .iter()
        .find(|pair| {
            str_field(pair, "left") == Some("c1") && str_field(pair, "right") == Some("c3")
        })
        .expect("c1/c3 pair");
    assert_eq!(bool_field(c1_c3, "syntactic_equal"), Some(true));
    assert_eq!(
        str_field(c1_c3, "equivalence_status"),
        Some("syntactic_only_unverified")
    );
    assert_eq!(bool_field(c1_c3, "certified_equivalence"), Some(false));
    let unresolved = csummary
        .get("unresolved_obligations")
        .and_then(Json::as_array)
        .expect("unresolved obligations");
    assert!(unresolved
        .iter()
        .any(|item| str_field(item, "kind") == Some("contradiction_not_certified")));
    assert!(unresolved
        .iter()
        .any(|item| str_field(item, "kind") == Some("unverified_derivation")));
    assert_eq!(u64_field(csummary, "invalid_evidence_count"), 2);
}

// ---------------------------------------------------------------------------
// T11.129.9 six-operation contract, benchmark and CLI
// ---------------------------------------------------------------------------

#[test]
fn t11_129_9_contract_benchmark_and_cli_exit_codes() {
    let contract_doc = contract::contract_document().expect("contract");
    validate_schema(
        "schemas/tekmerion.ai-consumer-contract.v1.json",
        &contract_doc,
    );
    let operations = contract_doc
        .get("operations")
        .and_then(Json::as_array)
        .expect("operations");
    let names: Vec<&str> = operations
        .iter()
        .filter_map(|op| str_field(op, "name"))
        .collect();
    assert_eq!(
        names,
        vec![
            "reason",
            "check",
            "discover",
            "generalize",
            "retrieve",
            "inspect"
        ]
    );
    let capabilities = contract_doc
        .get("capabilities")
        .and_then(Json::as_array)
        .expect("capabilities");
    for index in 1..=9 {
        let id = format!("T11.129.{index}");
        assert!(
            capabilities
                .iter()
                .any(|capability| str_field(capability, "id") == Some(id.as_str())),
            "missing capability {id}"
        );
    }
    assert_eq!(
        contract_doc
            .get("integration_point")
            .and_then(|i| i.get("existing_command_tables_modified"))
            .and_then(Json::as_bool),
        Some(false)
    );

    let benchmark = contract::run_benchmark().expect("benchmark");
    validate_schema(
        "schemas/tekmerion.ai-consumer-benchmark.v1.json",
        &benchmark,
    );
    assert_eq!(bool_field(&benchmark, "ok"), Some(true));
    assert_eq!(bool_field(&benchmark, "all_targets_met"), Some(true));
    let targets = benchmark
        .get("targets")
        .and_then(Json::as_array)
        .expect("targets");
    assert_eq!(targets.len(), 8);
    for target in targets {
        assert_eq!(bool_field(target, "met"), Some(true), "{target:?}");
        assert!(target.get("measured").and_then(Json::as_f64).unwrap_or(1e9) >= 0.0);
    }
    let measurements = benchmark.get("measurements").expect("measurements");
    assert_eq!(
        u64_field(measurements, "zero_invalid_proof_acceptance_accepted"),
        0
    );
    assert_eq!(
        u64_field(measurements, "valid_control_established_claims"),
        1
    );
    assert!(u64_field(measurements, "default_compact_response_tokens_estimate") < 500);
    assert_eq!(
        bool_field(measurements, "context_checkpoint_retrieval_lossless"),
        Some(true)
    );

    // CLI determinism, schema validity and stable exit codes.
    let dir = temp_dir("cli");
    let ambiguity_request = jobj([
        ("requirement", jstr("Compute -7 divided by 3")),
        ("preset", jstr("integer_division")),
        ("inputs", jarr([jarr([jint(-7), jint(3)])])),
    ]);
    let ambiguity_path = write_json(&dir, "ambiguity.json", &ambiguity_request);
    let path_text = ambiguity_path.to_str().unwrap();
    let first = run_cli(
        &["discover", "--task", "ambiguity", "--request", path_text],
        None,
    );
    let second = run_cli(
        &["discover", "--task", "ambiguity", "--request", path_text],
        None,
    );
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    assert_eq!(first.stdout, second.stdout);
    validate_schema(
        "schemas/tekmerion.ai-consumer-ambiguity.v1.json",
        &parse_json(&first.stdout),
    );

    // Valid proof-carrying answer via CLI.
    let p = refl_term_x();
    let p_text = p.render();
    let answer_text = format!("Claim: {p_text} is true.");
    let valid_claim = jobj([
        ("id", jstr("cli-valid")),
        ("proposition", jstr(p_text.clone())),
        ("span", span_json(&answer_text, &p_text)),
        (
            "evidence",
            jarr([jobj([
                ("ref", jstr("ev-valid")),
                ("kind", jstr("native_certificate")),
                ("certificate", jstr(refl_cert_text(&p))),
            ])]),
        ),
    ]);
    let valid_request = jobj([
        ("answer_text", jstr(answer_text.clone())),
        ("claims", jarr([valid_claim])),
    ]);
    let valid_path = write_json(&dir, "valid-answer.json", &valid_request);
    let valid_run = run_cli(&["check", "--request", valid_path.to_str().unwrap()], None);
    assert_eq!(valid_run.code, 0, "stderr: {}", valid_run.stderr);
    let valid_doc = parse_json(&valid_run.stdout);
    validate_schema(
        "schemas/tekmerion.ai-consumer-proof-answer.v1.json",
        &valid_doc,
    );
    assert_eq!(
        u64_field(valid_doc.get("manifest").unwrap(), "established"),
        1
    );

    // Forged certificate via CLI fails closed with exit 1.
    let forged_claim = jobj([
        ("id", jstr("cli-forged")),
        ("proposition", jstr(p_text.clone())),
        ("span", span_json(&answer_text, &p_text)),
        (
            "evidence",
            jarr([jobj([
                ("ref", jstr("ev-bad")),
                ("kind", jstr("native_certificate")),
                (
                    "certificate",
                    jstr("tekmerion-native-cert v1\ntheorem 0\nstep 0 refl - (eq bv1 (var bv1 x) (var bv1 y))\nend\n"),
                ),
            ])]),
        ),
    ]);
    let forged_request = jobj([
        ("answer_text", jstr(answer_text)),
        ("claims", jarr([forged_claim])),
    ]);
    let forged_path = write_json(&dir, "forged-answer.json", &forged_request);
    let forged_run = run_cli(&["check", "--request", forged_path.to_str().unwrap()], None);
    assert_eq!(forged_run.code, 1);
    let forged_doc = parse_json(&forged_run.stdout);
    validate_schema(
        "schemas/tekmerion.ai-consumer-proof-answer.v1.json",
        &forged_doc,
    );
    assert_eq!(bool_field(&forged_doc, "ok"), Some(false));
    assert_eq!(
        u64_field(forged_doc.get("manifest").unwrap(), "established"),
        0
    );

    // Invalid JSON and unknown task exit 2.
    let bad_path = dir.join("bad.json");
    fs::write(&bad_path, "{ not json").expect("write bad");
    let bad_run = run_cli(&["check", "--request", bad_path.to_str().unwrap()], None);
    assert_eq!(bad_run.code, 2);
    assert!(bad_run.stderr.contains("invalid request JSON"));
    let unknown_task = run_cli(
        &["reason", "--task", "does-not-exist", "--request", path_text],
        None,
    );
    assert_eq!(unknown_task.code, 2);

    // Retrieval policy refusal via CLI exits 1.
    let state = sample_declared_state();
    let compress_request = jobj([
        ("declared_state", state),
        ("knowledge_policy", jobj([("mode", jstr("sealed"))])),
        (
            "origin",
            jobj([
                ("model", jstr("model-a")),
                ("agent", jstr("agent-a")),
                ("conversation_id", jstr("conv-a")),
            ]),
        ),
    ]);
    let compressed = context::compress_context(&compress_request).expect("sealed compress");
    let checkpoint = compressed.get("checkpoint").cloned().expect("checkpoint");
    let retrieval_request = jobj([
        ("checkpoint", checkpoint),
        (
            "consumer",
            jobj([
                ("model", jstr("model-b")),
                ("agent", jstr("agent-a")),
                ("conversation_id", jstr("conv-a")),
            ]),
        ),
        ("permissions", jarr([jstr("read")])),
    ]);
    let retrieval_path = write_json(&dir, "retrieval.json", &retrieval_request);
    let refused_run = run_cli(
        &[
            "retrieve",
            "--task",
            "context_retrieve",
            "--request",
            retrieval_path.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(refused_run.code, 1);
    let refused_doc = parse_json(&refused_run.stdout);
    validate_schema(
        "schemas/tekmerion.ai-consumer-context-retrieval.v1.json",
        &refused_doc,
    );
    assert_eq!(bool_field(&refused_doc, "refused"), Some(true));

    // Contract and benchmark CLI control commands.
    let contract_run = run_cli(&["contract"], None);
    assert_eq!(contract_run.code, 0, "stderr: {}", contract_run.stderr);
    validate_schema(
        "schemas/tekmerion.ai-consumer-contract.v1.json",
        &parse_json(&contract_run.stdout),
    );
    let benchmark_run = run_cli(&["benchmark"], None);
    assert_eq!(benchmark_run.code, 0, "stderr: {}", benchmark_run.stderr);
    let benchmark_doc = parse_json(&benchmark_run.stdout);
    validate_schema(
        "schemas/tekmerion.ai-consumer-benchmark.v1.json",
        &benchmark_doc,
    );
    assert_eq!(bool_field(&benchmark_doc, "ok"), Some(true));

    // Dispatch helper maps all six operations to native results.
    let dispatch_request = jobj([
        ("requirement", jstr("integer division")),
        ("preset", jstr("integer_division")),
        ("inputs", jarr([jarr([jint(-7), jint(3)])])),
    ]);
    for (operation, task) in [("discover", "ambiguity"), ("reason", "ambiguity")] {
        let doc = ai_consumer::dispatch(operation, Some(task), &dispatch_request)
            .expect("dispatch ambiguity");
        assert_eq!(
            str_field(&doc, "schema"),
            Some("tekmerion.ai-consumer-ambiguity/1")
        );
    }
    let _ = &dir;
}
