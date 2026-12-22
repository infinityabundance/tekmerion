//! T11.129.3 — verifiable reasoning checkpoints.
//!
//! Accepts incomplete derivations with explicit holes, reports sound steps
//! separately from steps depending on unresolved holes, emits minimal repair
//! obligations `Γ ⊢ P2 ⇒ P3`, uses DSFB only as an explicitly untrusted bridge
//! heuristic, and checks batches so independent downstream branches remain
//! usable. Terms and premises reuse the native term grammar and, when premise
//! certificates are supplied, [`crate::tools::holes`] premises/search.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use super::*;
use crate::native::{Certificate, Step};
use crate::tools::holes;

#[derive(Clone, Debug)]
struct StepIn {
    id: String,
    rule: String,
    premises: Vec<String>,
    conclusion: Term,
    evidence_items: Vec<Json>,
}

#[derive(Clone, Debug)]
struct BranchIn {
    id: String,
    assumptions: Vec<String>,
    steps: Vec<StepIn>,
    root: Option<String>,
    depends_on: Vec<String>,
}

#[derive(Clone, Debug)]
struct StepEval {
    id: String,
    rule: String,
    premises: Vec<String>,
    conclusion: Term,
    status: String,
    blocking_holes: Vec<String>,
    reason: Option<String>,
    evidence_json: Vec<Json>,
    certificate_sha256: Option<String>,
    theorem_digest: Option<String>,
    verified_proposition: Option<String>,
}

impl StepEval {
    fn sound_json(&self) -> Json {
        jobj([
            ("id", jstr(self.id.clone())),
            ("rule", jstr(self.rule.clone())),
            ("conclusion", jstr(self.conclusion.render())),
            ("conclusion_digest", jstr(term_digest_hex(&self.conclusion))),
            (
                "goal_size",
                juint(holes::term_size(&self.conclusion) as u64),
            ),
        ])
    }

    fn depends_json(&self) -> Json {
        jobj([
            ("id", jstr(self.id.clone())),
            ("rule", jstr(self.rule.clone())),
            ("conclusion", jstr(self.conclusion.render())),
            ("conclusion_digest", jstr(term_digest_hex(&self.conclusion))),
            (
                "blocking_holes",
                jarr(self.blocking_holes.iter().cloned().map(Json::Str)),
            ),
            ("reason", jopt_str(self.reason.as_deref())),
        ])
    }

    fn hole_json(&self) -> Json {
        jobj([
            ("id", jstr(self.id.clone())),
            ("goal", jstr(self.conclusion.render())),
            ("goal_digest", jstr(term_digest_hex(&self.conclusion))),
            (
                "goal_size",
                juint(holes::term_size(&self.conclusion) as u64),
            ),
        ])
    }

    fn invalid_json(&self) -> Json {
        jobj([
            ("id", jstr(self.id.clone())),
            ("rule", jstr(self.rule.clone())),
            ("conclusion", jstr(self.conclusion.render())),
            ("reason", jopt_str(self.reason.as_deref())),
        ])
    }
}

fn parse_branch(value: &Json, default_id: &str) -> CResult<BranchIn> {
    obj(value, "derivation")?;
    let id = opt_str(value, "id")?.unwrap_or(default_id).to_string();
    let assumptions = opt_string_array(value, "assumptions")?;
    let root = opt_str(value, "root")?.map(str::to_string);
    let depends_on = opt_string_array(value, "depends_on")?;
    let steps_value = array_field(value, "steps")?;
    let mut steps = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, item) in steps_value.iter().enumerate() {
        obj(item, "step")?;
        let sid = opt_str(item, "id")?
            .map(str::to_string)
            .unwrap_or_else(|| format!("s{}", index + 1));
        if !seen.insert(sid.clone()) {
            return err("invalid-request", format!("duplicate step id {sid:?}"));
        }
        let rule = str_field(item, "rule")?.to_string();
        let premises = opt_string_array(item, "premises")?;
        let conclusion = parse_proposition_field(item, "conclusion")?;
        let mut evidence_items: Vec<Json> = Vec::new();
        if let Some(items) = opt_array_field(item, "evidence")? {
            evidence_items.extend(items.iter().cloned());
        } else if let Some(cert) = item.get("certificate") {
            if let Some(text) = cert.as_str() {
                let mut payload = jobj([("certificate", jstr(text))]);
                if let Some(sha) = item.get("sha256").and_then(Json::as_str) {
                    payload
                        .as_obj_mut()
                        .unwrap()
                        .insert("sha256".to_string(), jstr(sha));
                }
                evidence_items.push(payload);
            }
        } else if let Some(path) = item.get("certificate_path").and_then(Json::as_str) {
            let mut payload = jobj([("certificate_path", jstr(path))]);
            if let Some(sha) = item.get("sha256").and_then(Json::as_str) {
                payload
                    .as_obj_mut()
                    .unwrap()
                    .insert("sha256".to_string(), jstr(sha));
            }
            evidence_items.push(payload);
        }
        steps.push(StepIn {
            id: sid,
            rule,
            premises,
            conclusion,
            evidence_items,
        });
    }
    Ok(BranchIn {
        id,
        assumptions,
        steps,
        root,
        depends_on,
    })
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

fn invalid_eval(step: &StepIn, reason: impl Into<String>) -> StepEval {
    StepEval {
        id: step.id.clone(),
        rule: step.rule.clone(),
        premises: step.premises.clone(),
        conclusion: step.conclusion.clone(),
        status: "invalid".to_string(),
        blocking_holes: Vec::new(),
        reason: Some(reason.into()),
        evidence_json: Vec::new(),
        certificate_sha256: None,
        theorem_digest: None,
        verified_proposition: None,
    }
}

struct Evaluator<'a> {
    steps: BTreeMap<String, StepIn>,
    memo: BTreeMap<String, StepEval>,
    visiting: BTreeSet<String>,
    cache: &'a mut EvidenceCache,
    evidence_refused: &'a mut bool,
}

impl<'a> Evaluator<'a> {
    fn eval(&mut self, id: &str) -> StepEval {
        if let Some(found) = self.memo.get(id) {
            return found.clone();
        }
        let step = match self.steps.get(id).cloned() {
            Some(step) => step,
            None => {
                return StepEval {
                    id: id.to_string(),
                    rule: "missing".to_string(),
                    premises: Vec::new(),
                    conclusion: Term::Bool(false),
                    status: "invalid".to_string(),
                    blocking_holes: Vec::new(),
                    reason: Some("missing premise step".to_string()),
                    evidence_json: Vec::new(),
                    certificate_sha256: None,
                    theorem_digest: None,
                    verified_proposition: None,
                }
            }
        };
        if !self.visiting.insert(id.to_string()) {
            let eval = invalid_eval(&step, "cyclic step dependency");
            self.memo.insert(id.to_string(), eval.clone());
            return eval;
        }

        let result = if step.rule == "hole" {
            StepEval {
                id: step.id.clone(),
                rule: step.rule.clone(),
                premises: step.premises.clone(),
                conclusion: step.conclusion.clone(),
                status: "hole".to_string(),
                blocking_holes: vec![step.id.clone()],
                reason: None,
                evidence_json: Vec::new(),
                certificate_sha256: None,
                theorem_digest: None,
                verified_proposition: None,
            }
        } else {
            let premise_evals: Vec<StepEval> = step
                .premises
                .iter()
                .map(|premise| self.eval(premise))
                .collect();
            if let Some(bad) = premise_evals.iter().find(|p| p.status == "invalid") {
                invalid_eval(&step, format!("premise {:?} is invalid", bad.id))
            } else if premise_evals
                .iter()
                .any(|p| p.status == "hole" || p.status == "depends_on_hole")
            {
                let mut blocking: BTreeSet<String> = BTreeSet::new();
                for premise in &premise_evals {
                    for hole in &premise.blocking_holes {
                        blocking.insert(hole.clone());
                    }
                }
                StepEval {
                    id: step.id.clone(),
                    rule: step.rule.clone(),
                    premises: step.premises.clone(),
                    conclusion: step.conclusion.clone(),
                    status: "depends_on_hole".to_string(),
                    blocking_holes: blocking.into_iter().collect(),
                    reason: Some("depends on unresolved hole(s)".to_string()),
                    evidence_json: Vec::new(),
                    certificate_sha256: None,
                    theorem_digest: None,
                    verified_proposition: None,
                }
            } else {
                let conclusions: Vec<Term> =
                    premise_evals.iter().map(|p| p.conclusion.clone()).collect();
                match self.check_rule(&step, &conclusions) {
                    Ok((verified_cert, evidence_json)) => StepEval {
                        id: step.id.clone(),
                        rule: step.rule.clone(),
                        premises: step.premises.clone(),
                        conclusion: step.conclusion.clone(),
                        status: "sound".to_string(),
                        blocking_holes: Vec::new(),
                        reason: None,
                        evidence_json,
                        certificate_sha256: verified_cert
                            .as_ref()
                            .map(|v| v.certificate_sha256.clone()),
                        theorem_digest: verified_cert.as_ref().map(|v| v.theorem_digest.clone()),
                        verified_proposition: verified_cert
                            .as_ref()
                            .map(|v| v.proposition_render.clone()),
                    },
                    Err(reason) => invalid_eval(&step, reason),
                }
            }
        };
        self.visiting.remove(id);
        self.memo.insert(id.to_string(), result.clone());
        result
    }

    fn check_rule(
        &mut self,
        step: &StepIn,
        premises: &[Term],
    ) -> Result<(Option<VerifiedCertificate>, Vec<Json>), String> {
        match step.rule.as_str() {
            "refl" => {
                if !step.premises.is_empty() {
                    return Err("refl takes no premises".to_string());
                }
                match &step.conclusion {
                    Term::Eq { left, right, .. } if left == right => Ok((None, Vec::new())),
                    _ => Err("refl requires an equality with identical sides".to_string()),
                }
            }
            "sym" => {
                if premises.len() != 1 {
                    return Err("sym takes exactly one premise".to_string());
                }
                let (a, b) = as_eq(&premises[0])
                    .ok_or_else(|| "sym premise is not an equality".to_string())?;
                let (x, y) = as_eq(&step.conclusion)
                    .ok_or_else(|| "sym conclusion is not an equality".to_string())?;
                if x == b && y == a {
                    Ok((None, Vec::new()))
                } else {
                    Err("sym conclusion is not the premise with sides exchanged".to_string())
                }
            }
            "trans" => {
                if premises.len() != 2 {
                    return Err("trans takes exactly two premises".to_string());
                }
                let (a, b) = as_eq(&premises[0])
                    .ok_or_else(|| "trans first premise is not an equality".to_string())?;
                let (c, d) = as_eq(&premises[1])
                    .ok_or_else(|| "trans second premise is not an equality".to_string())?;
                if b != c {
                    return Err("trans premises do not share a middle term".to_string());
                }
                let (x, y) = as_eq(&step.conclusion)
                    .ok_or_else(|| "trans conclusion is not an equality".to_string())?;
                if x == a && y == d {
                    Ok((None, Vec::new()))
                } else {
                    Err("trans conclusion is not the outer pair".to_string())
                }
            }
            "congr" => {
                if premises.len() != 1 {
                    return Err("congr takes exactly one premise".to_string());
                }
                let (a, b) = as_eq(&premises[0])
                    .ok_or_else(|| "congr premise is not an equality".to_string())?;
                let (left, right) = as_eq(&step.conclusion)
                    .ok_or_else(|| "congr conclusion is not an equality".to_string())?;
                if congruent(a, b, left, right) {
                    Ok((None, Vec::new()))
                } else {
                    Err("congr does not replace exactly one operand of add/sub".to_string())
                }
            }
            "bitblast" => {
                if !step.premises.is_empty() {
                    return Err("bitblast takes no premises".to_string());
                }
                let resolved = resolve_evidence_list(&step.evidence_items, self.cache)
                    .map_err(|error| format!("invalid bitblast evidence: {error}"))?;
                let mut verified = None;
                let mut json = Vec::new();
                let mut refused = false;
                for ev in &resolved {
                    if ev.is_refused() {
                        refused = true;
                    }
                    if let Some(cert) = &ev.verified {
                        if cert.proposition == step.conclusion {
                            verified = Some(cert.clone());
                        } else {
                            refused = true;
                        }
                    }
                    json.push(ev.to_json(Some(&step.conclusion)));
                }
                if refused {
                    *self.evidence_refused = true;
                }
                match verified {
                    Some(cert) => Ok((Some(cert), json)),
                    None => Err("bitblast step requires a native certificate whose proposition matches the conclusion".to_string()),
                }
            }
            other => Err(format!("unknown rule {other:?}")),
        }
    }
}

fn topological_ids(branch: &BranchIn) -> Vec<String> {
    let by_id: BTreeMap<&str, &StepIn> = branch.steps.iter().map(|s| (s.id.as_str(), s)).collect();
    let mut visited = BTreeSet::new();
    let mut visiting = BTreeSet::new();
    let mut order = Vec::new();
    fn visit<'a>(
        id: &'a str,
        by_id: &BTreeMap<&'a str, &'a StepIn>,
        visited: &mut BTreeSet<String>,
        visiting: &mut BTreeSet<String>,
        order: &mut Vec<String>,
    ) {
        if visited.contains(id) || visiting.contains(id) {
            return;
        }
        visiting.insert(id.to_string());
        if let Some(step) = by_id.get(id) {
            for premise in &step.premises {
                visit(premise.as_str(), by_id, visited, visiting, order);
            }
        }
        visiting.remove(id);
        visited.insert(id.to_string());
        order.push(id.to_string());
    }
    for step in &branch.steps {
        visit(
            step.id.as_str(),
            &by_id,
            &mut visited,
            &mut visiting,
            &mut order,
        );
    }
    order
}

fn native_check_branch(branch: &BranchIn, evals: &BTreeMap<String, StepEval>, root: &str) -> Json {
    let all_convertible = branch.steps.iter().all(|step| {
        matches!(step.rule.as_str(), "refl" | "sym" | "trans" | "congr")
            && evals
                .get(&step.id)
                .map(|eval| eval.status == "sound")
                .unwrap_or(false)
    });
    if !all_convertible {
        return jobj([
            ("attempted", jbool(false)),
            (
                "accepted",
                jbool(false),
                ),
            (
                "reason",
                jstr("full certificate reconstruction is attempted only for complete refl/sym/trans/congr derivations; bitblast steps are checked through their native certificate evidence"),
            ),
        ]);
    }
    let order = topological_ids(branch);
    let mut id_map: BTreeMap<String, u32> = BTreeMap::new();
    for (index, id) in order.iter().enumerate() {
        id_map.insert(id.clone(), index as u32);
    }
    let by_id: BTreeMap<String, StepIn> = branch
        .steps
        .iter()
        .map(|step| (step.id.clone(), step.clone()))
        .collect();
    let mut native_steps = Vec::new();
    for id in &order {
        let Some(step) = by_id.get(id) else { continue };
        let new_id = *id_map.get(id).unwrap();
        let conclusion = step.conclusion.clone();
        let step_obj = match step.rule.as_str() {
            "refl" => Step::refl(new_id, conclusion),
            "sym" => {
                let premise = step
                    .premises
                    .first()
                    .and_then(|p| id_map.get(p))
                    .copied()
                    .unwrap_or(new_id);
                Step::sym(new_id, premise, conclusion)
            }
            "trans" => {
                let first = step
                    .premises
                    .first()
                    .and_then(|p| id_map.get(p))
                    .copied()
                    .unwrap_or(new_id);
                let second = step
                    .premises
                    .get(1)
                    .and_then(|p| id_map.get(p))
                    .copied()
                    .unwrap_or(new_id);
                Step::trans(new_id, first, second, conclusion)
            }
            "congr" => {
                let premise = step
                    .premises
                    .first()
                    .and_then(|p| id_map.get(p))
                    .copied()
                    .unwrap_or(new_id);
                Step::congr(new_id, premise, conclusion)
            }
            _ => Step::refl(new_id, conclusion),
        };
        native_steps.push(step_obj);
    }
    let theorem_id = match id_map.get(root) {
        Some(id) => *id,
        None => 0,
    };
    match Certificate::new(theorem_id, native_steps, Vec::new()) {
        Ok(cert) => match crate::native::check(&cert) {
            Ok(theorem) => jobj([
                ("attempted", jbool(true)),
                ("accepted", jbool(true)),
                ("proposition", jstr(theorem.render())),
                ("theorem_digest", jstr(theorem.digest().hex())),
                ("reason", Json::Null),
            ]),
            Err(error) => jobj([
                ("attempted", jbool(true)),
                ("accepted", jbool(false)),
                ("reason", jstr(format!("native checker refused: {error}"))),
            ]),
        },
        Err(error) => jobj([
            ("attempted", jbool(true)),
            ("accepted", jbool(false)),
            (
                "reason",
                jstr(format!("certificate construction refused: {error}")),
            ),
        ]),
    }
}

fn parse_premises(request: &Json) -> CResult<(Vec<holes::Premise>, Vec<Json>)> {
    let items = match opt_array_field(request, "premises")? {
        Some(items) => items,
        None => return Ok((Vec::new(), Vec::new())),
    };
    let mut premises = Vec::new();
    let mut notes = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let reference = opt_str(item, "id")?
            .map(str::to_string)
            .unwrap_or_else(|| format!("p{}", index + 1));
        let (bytes, locator) = if let Some(text) = item.get("certificate").and_then(Json::as_str) {
            (text.as_bytes().to_vec(), "inline".to_string())
        } else if let Some(path) = item.get("certificate_path").and_then(Json::as_str) {
            if is_protected_path(path) {
                notes.push(jobj([
                    ("id", jstr(reference)),
                    ("status", jstr("refused")),
                    ("reason", jstr("protected path refused")),
                ]));
                continue;
            }
            match fs::read(Path::new(path)) {
                Ok(bytes) => (bytes, path.to_string()),
                Err(error) => {
                    notes.push(jobj([
                        ("id", jstr(reference)),
                        ("status", jstr("missing")),
                        (
                            "reason",
                            jstr(format!("unreadable premise certificate: {error}")),
                        ),
                    ]));
                    continue;
                }
            }
        } else {
            notes.push(jobj([
                ("id", jstr(reference)),
                ("status", jstr("missing")),
                ("reason", jstr("no premise certificate supplied")),
            ]));
            continue;
        };
        let text = match std::str::from_utf8(&bytes) {
            Ok(text) => text,
            Err(error) => {
                notes.push(jobj([
                    ("id", jstr(reference)),
                    ("status", jstr("refused")),
                    ("reason", jstr(format!("not UTF-8: {error}"))),
                ]));
                continue;
            }
        };
        let cert = match Certificate::parse(text) {
            Ok(cert) => cert,
            Err(error) => {
                notes.push(jobj([
                    ("id", jstr(reference)),
                    ("status", jstr("refused")),
                    (
                        "reason",
                        jstr(format!("certificate parse refused: {error}")),
                    ),
                ]));
                continue;
            }
        };
        if let Err(error) = crate::native::check(&cert) {
            notes.push(jobj([
                ("id", jstr(reference)),
                ("status", jstr("refused")),
                ("reason", jstr(format!("native checker refused: {error}"))),
            ]));
            continue;
        }
        match holes::Premise::from_certificate(&cert) {
            Ok(premise) => {
                premises.push(premise);
                notes.push(jobj([
                    ("id", jstr(reference)),
                    ("status", jstr("premise_ready")),
                    (
                        "locator",
                        jstr(format!("{}#sha256={}", locator, sha256::hex(&bytes))),
                    ),
                ]));
            }
            Err(error) => notes.push(jobj([
                ("id", jstr(reference)),
                ("status", jstr("not_bitblast_premise")),
                ("reason", jstr(error.to_string())),
            ])),
        }
    }
    Ok((premises, notes))
}

struct BranchResult {
    id: String,
    depends_on: Vec<String>,
    usable: bool,
    output: Json,
}

/// Check one or more incomplete derivations, with dependency-aware batch
/// usability and untrusted DSFB bridge proposals.
pub fn check_checkpoints(request: &Json) -> CResult<Json> {
    obj(request, "checkpoint request")?;
    let branch_values: Vec<Json> = if let Some(items) = opt_array_field(request, "derivations")? {
        items.to_vec()
    } else if let Some(single) = request.get("derivation") {
        vec![single.clone()]
    } else {
        return err(
            "invalid-request",
            "checkpoint request requires derivations or derivation",
        );
    };

    let mut branches = Vec::new();
    for (index, value) in branch_values.iter().enumerate() {
        let default_id = format!("d{}", index + 1);
        branches.push(parse_branch(value, &default_id)?);
    }

    let (premises, premise_notes) = parse_premises(request)?;
    let mut cache = EvidenceCache::new();
    let mut evidence_refused = false;
    let mut results: Vec<BranchResult> = Vec::new();

    for branch in &branches {
        let steps_map: BTreeMap<String, StepIn> = branch
            .steps
            .iter()
            .map(|step| (step.id.clone(), step.clone()))
            .collect();
        let mut evaluator = Evaluator {
            steps: steps_map,
            memo: BTreeMap::new(),
            visiting: BTreeSet::new(),
            cache: &mut cache,
            evidence_refused: &mut evidence_refused,
        };
        let evals: Vec<StepEval> = branch
            .steps
            .iter()
            .map(|step| evaluator.eval(&step.id))
            .collect();
        let eval_map: BTreeMap<String, StepEval> = evals
            .iter()
            .map(|eval| (eval.id.clone(), eval.clone()))
            .collect();
        let root = branch
            .root
            .clone()
            .or_else(|| branch.steps.last().map(|step| step.id.clone()))
            .unwrap_or_default();
        let root_eval = eval_map.get(&root).cloned();
        let root_status = root_eval
            .as_ref()
            .map(|eval| eval.status.clone())
            .unwrap_or_else(|| "invalid".to_string());
        let has_holes = evals
            .iter()
            .any(|eval| eval.status == "hole" || eval.status == "depends_on_hole");
        let all_sound = !evals.is_empty() && evals.iter().all(|eval| eval.status == "sound");
        let native_check = native_check_branch(branch, &eval_map, &root);
        let native_accepted = native_check
            .get("accepted")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let convertible = branch
            .steps
            .iter()
            .all(|step| matches!(step.rule.as_str(), "refl" | "sym" | "trans" | "congr"));
        let native_or_evidence_accepted = if convertible {
            native_accepted
        } else {
            all_sound
        };
        let usable_base = all_sound && !has_holes && native_or_evidence_accepted;

        let sound_steps: Vec<Json> = evals
            .iter()
            .filter(|eval| eval.status == "sound")
            .map(StepEval::sound_json)
            .collect();
        let depends_steps: Vec<Json> = evals
            .iter()
            .filter(|eval| eval.status == "depends_on_hole")
            .map(StepEval::depends_json)
            .collect();
        let hole_steps: Vec<Json> = evals
            .iter()
            .filter(|eval| eval.status == "hole")
            .map(StepEval::hole_json)
            .collect();
        let invalid_steps: Vec<Json> = evals
            .iter()
            .filter(|eval| eval.status == "invalid")
            .map(StepEval::invalid_json)
            .collect();

        // Minimal repair obligations: direct hole goals plus implications from
        // an available premise conclusion to each blocked step conclusion.
        let mut obligations: Vec<Json> = Vec::new();
        let mut seen_rendered: BTreeSet<String> = BTreeSet::new();
        let context_text = if branch.assumptions.is_empty() {
            "∅".to_string()
        } else {
            format!("{{{}}}", branch.assumptions.join(", "))
        };
        for eval in evals.iter().filter(|eval| eval.status == "hole") {
            let rendered = format!("Γ ⊢ {}", eval.conclusion.render());
            if seen_rendered.insert(rendered.clone()) {
                obligations.push(jobj([
                    ("kind", jstr("hole_goal")),
                    (
                        "context",
                        jarr(branch.assumptions.iter().cloned().map(Json::Str)),
                    ),
                    ("context_rendering", jstr(context_text.clone())),
                    ("goal", jstr(eval.conclusion.render())),
                    ("goal_digest", jstr(term_digest_hex(&eval.conclusion))),
                    ("rendered", jstr(rendered)),
                    ("hole", jstr(eval.id.clone())),
                    ("blocked_step", Json::Null),
                    (
                        "blocking_holes",
                        jarr([Json::Str(eval.id.clone())].into_iter()),
                    ),
                    ("minimal", jbool(true)),
                    ("proved", jbool(false)),
                    (
                        "note",
                        jstr("minimal repair obligation; not proved by this checkpoint"),
                    ),
                ]));
            }
        }
        for eval in evals.iter().filter(|eval| eval.status == "depends_on_hole") {
            let mut sound_premises: Vec<Term> = Vec::new();
            let mut unsound_premises: Vec<Term> = Vec::new();
            for premise_id in &eval.premises {
                if let Some(premise) = eval_map.get(premise_id) {
                    if premise.status == "sound" {
                        sound_premises.push(premise.conclusion.clone());
                    } else if premise.status == "hole" || premise.status == "depends_on_hole" {
                        unsound_premises.push(premise.conclusion.clone());
                    }
                }
            }
            let from_term = sound_premises
                .first()
                .cloned()
                .or_else(|| unsound_premises.first().cloned());
            if let Some(from_term) = from_term {
                let rendered = format!("Γ ⊢ {} ⇒ {}", from_term.render(), eval.conclusion.render());
                if seen_rendered.insert(rendered.clone()) {
                    obligations.push(jobj([
                        ("kind", jstr("implication")),
                        (
                            "context",
                            jarr(branch.assumptions.iter().cloned().map(Json::Str)),
                        ),
                        ("context_rendering", jstr(context_text.clone())),
                        ("from", jstr(from_term.render())),
                        ("from_digest", jstr(term_digest_hex(&from_term))),
                        ("to", jstr(eval.conclusion.render())),
                        ("to_digest", jstr(term_digest_hex(&eval.conclusion))),
                        ("rendered", jstr(rendered)),
                        ("hole", Json::Null),
                        ("blocked_step", jstr(eval.id.clone())),
                        (
                            "blocking_holes",
                            jarr(eval.blocking_holes.iter().cloned().map(Json::Str)),
                        ),
                        ("minimal", jbool(true)),
                        ("proved", jbool(false)),
                        (
                            "note",
                            jstr(
                                "minimal repair obligation Γ⊢P2⇒P3; not proved by this checkpoint",
                            ),
                        ),
                    ]));
                }
            }
        }

        // Untrusted DSFB bridge proposals.
        let sound_terms: Vec<(String, Term)> = evals
            .iter()
            .filter(|eval| eval.status == "sound")
            .map(|eval| (eval.id.clone(), eval.conclusion.clone()))
            .collect();
        let mut bridge_proposals: Vec<Json> = Vec::new();
        for hole_eval in evals.iter().filter(|eval| eval.status == "hole") {
            let goal = &hole_eval.conclusion;
            if let Some((left, right)) = as_eq(goal) {
                if left == right {
                    bridge_proposals.push(jobj([
                        ("hole", jstr(hole_eval.id.clone())),
                        ("goal", jstr(goal.render())),
                        ("heuristic", jstr("dsfb_structural_refl_bridge")),
                        ("proposal", jstr("close hole by refl")),
                        ("trusted", jbool(false)),
                        ("claimed_proved", jbool(false)),
                        ("requires_native_verification", jbool(true)),
                        ("native_check_accepted", jbool(false)),
                        (
                            "note",
                            jstr("DSFB heuristic proposal only; never counted as proved until a certificate is accepted by native::check"),
                        ),
                    ]));
                } else {
                    let mut edges: Vec<(Term, Term, String)> = Vec::new();
                    for (id, term) in &sound_terms {
                        if let Some((a, b)) = as_eq(term) {
                            edges.push((a.clone(), b.clone(), id.clone()));
                            edges.push((b.clone(), a.clone(), id.clone()));
                        }
                    }
                    let mut proposed = false;
                    for (mid_left, mid_mid, premise_a) in &edges {
                        if mid_left != left {
                            continue;
                        }
                        for (mid_mid2, mid_right, premise_b) in &edges {
                            if mid_mid2 == mid_mid && mid_right == right {
                                let bridge_term =
                                    Term::eq(left.clone(), right.clone()).map_err(|error| {
                                        ConsumerError::new("invalid-term", error.to_string())
                                    })?;
                                bridge_proposals.push(jobj([
                                    ("hole", jstr(hole_eval.id.clone())),
                                    ("goal", jstr(goal.render())),
                                    ("heuristic", jstr("dsfb_residual_bridge_transitivity")),
                                    ("middle", jstr(mid_mid.render())),
                                    (
                                        "premises",
                                        jarr([jstr(premise_a.clone()), jstr(premise_b.clone())]),
                                    ),
                                    ("proposed_proposition", jstr(bridge_term.render())),
                                    ("trusted", jbool(false)),
                                    ("claimed_proved", jbool(false)),
                                    ("requires_native_verification", jbool(true)),
                                    ("native_check_accepted", jbool(false)),
                                    (
                                        "note",
                                        jstr("DSFB heuristic bridge proposal; requires native certificate verification and is never counted as proved here"),
                                    ),
                                ]));
                                proposed = true;
                                break;
                            }
                        }
                        if proposed {
                            break;
                        }
                    }
                    if !proposed {
                        for (id, term) in &sound_terms {
                            if term == goal {
                                bridge_proposals.push(jobj([
                                    ("hole", jstr(hole_eval.id.clone())),
                                    ("goal", jstr(goal.render())),
                                    ("heuristic", jstr("dsfb_available_premise_match")),
                                    ("premise", jstr(id.clone())),
                                    ("trusted", jbool(false)),
                                    ("claimed_proved", jbool(false)),
                                    ("requires_native_verification", jbool(true)),
                                    ("native_check_accepted", jbool(false)),
                                    (
                                        "note",
                                        jstr("matching available sound proposition; heuristic suggestion only"),
                                    ),
                                ]));
                                break;
                            }
                        }
                    }
                }
            }
            if !premises.is_empty() {
                let pterm = holes::PTerm::hole(goal.clone());
                let residual = pterm.residual(&premises);
                let outcome = holes::search(goal, &premises, holes::Policy::Residual, 64);
                let verdict = outcome.verify(&premises);
                let (accepted, verdict_label) = match verdict {
                    holes::Verdict::Accepted {
                        proposition,
                        digest,
                    } => (true, format!("accepted:{proposition}:{digest}")),
                    holes::Verdict::Rejected { error } => (false, format!("rejected:{error}")),
                    holes::Verdict::Incomplete { holes: count } => {
                        (false, format!("incomplete:holes={count}"))
                    }
                };
                bridge_proposals.push(jobj([
                    ("hole", jstr(hole_eval.id.clone())),
                    ("goal", jstr(goal.render())),
                    ("heuristic", jstr("dsfb_search_with_native_premises")),
                    ("trusted", jbool(false)),
                    ("claimed_proved", jbool(false)),
                    ("requires_native_verification", jbool(true)),
                    ("native_check_accepted", jbool(accepted)),
                    ("search_verdict", jstr(verdict_label)),
                    (
                        "residual",
                        jobj([
                            ("holes", juint(residual.holes as u64)),
                            (
                                "hole_type_complexity",
                                juint(residual.hole_type_complexity as u64),
                            ),
                            (
                                "failure_pairs",
                                juint(residual.failure_pairs.len() as u64),
                            ),
                            ("size", juint(residual.size as u64)),
                        ]),
                    ),
                    (
                        "note",
                        jstr("DSFB search proposal is untrusted; native_check_accepted only records the independent native verdict on the proposed derivation"),
                    ),
                ]));
            }
        }

        let branch_json = jobj([
            ("id", jstr(branch.id.clone())),
            (
                "assumptions",
                jarr(branch.assumptions.iter().cloned().map(Json::Str)),
            ),
            ("root", jstr(root.clone())),
            ("root_status", jstr(root_status.clone())),
            (
                "status",
                jstr(if usable_base {
                    "complete_usable"
                } else if has_holes {
                    "incomplete_with_holes"
                } else if all_sound {
                    "sound_but_not_accepted"
                } else {
                    "invalid_or_blocked"
                }),
            ),
            ("usable", jbool(usable_base)),
            ("partially_usable", jbool(!sound_steps.is_empty())),
            ("complete", jbool(!has_holes)),
            ("has_holes", jbool(has_holes)),
            ("native_check", native_check),
            ("sound_steps", jarr(sound_steps)),
            ("depends_on_hole_steps", jarr(depends_steps)),
            ("hole_steps", jarr(hole_steps)),
            ("invalid_steps", jarr(invalid_steps)),
            ("repair_obligations", jarr(obligations)),
            ("dsfb_bridge_proposals", jarr(bridge_proposals)),
        ]);
        results.push(BranchResult {
            id: branch.id.clone(),
            depends_on: branch.depends_on.clone(),
            usable: usable_base,
            output: branch_json,
        });
    }

    // Dependency-aware batch usability fixpoint.
    let mut usability: BTreeMap<String, bool> = results
        .iter()
        .map(|result| (result.id.clone(), result.usable))
        .collect();
    let mut blockers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    loop {
        let mut changed = false;
        let snapshot = usability.clone();
        for result in &results {
            if !snapshot.get(&result.id).copied().unwrap_or(false) {
                continue;
            }
            let blocking: Vec<String> = result
                .depends_on
                .iter()
                .filter(|dep| !snapshot.get(*dep).copied().unwrap_or(false))
                .cloned()
                .collect();
            if !blocking.is_empty() {
                usability.insert(result.id.clone(), false);
                blockers.insert(result.id.clone(), blocking);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut branch_outputs = Vec::new();
    let mut usable_count: u64 = 0;
    let mut partially_usable_count: u64 = 0;
    let mut blocked_count: u64 = 0;
    for result in &results {
        let usable = usability.get(&result.id).copied().unwrap_or(false);
        let blocked = blockers.get(&result.id).cloned().unwrap_or_default();
        if usable {
            usable_count += 1;
        }
        if result
            .output
            .get("partially_usable")
            .and_then(Json::as_bool)
            .unwrap_or(false)
        {
            partially_usable_count += 1;
        }
        if !blocked.is_empty() {
            blocked_count += 1;
        }
        let mut output = result.output.clone();
        if let Some(map) = output.as_obj_mut() {
            map.insert("usable".to_string(), jbool(usable));
            map.insert(
                "blocked_by_dependency".to_string(),
                jarr(blocked.iter().cloned().map(Json::Str)),
            );
            if !blocked.is_empty() {
                map.insert("status".to_string(), jstr("blocked_by_dependency"));
            }
        }
        branch_outputs.push(output);
    }

    let ok = !evidence_refused;
    Ok(jobj([
        ("schema", jstr(CHECKPOINT_SCHEMA)),
        ("operation", jstr("reason")),
        ("task", jstr("checkpoint")),
        ("ok", jbool(ok)),
        ("derivations", jarr(branch_outputs)),
        (
            "batch_summary",
            jobj([
                ("total", juint(results.len() as u64)),
                ("usable", juint(usable_count)),
                ("partially_usable", juint(partially_usable_count)),
                ("blocked_by_dependency", juint(blocked_count)),
                (
                    "independent_branches_usable",
                    juint(usable_count),
                ),
            ]),
        ),
        (
            "dsfb",
            jobj([
                ("trusted", jbool(false)),
                (
                    "policy",
                    jstr("DSFB is used only as an explicitly untrusted heuristic to propose bridging relationships; proposals are never counted as proved unless a native certificate is accepted"),
                ),
                ("premise_notes", jarr(premise_notes)),
                (
                    "evidence_cache",
                    cache.stats_json(),
                ),
            ]),
        ),
        (
            "limitations",
            jarr([
                jstr("A partial derivation is never reported proved; only sound steps are reported and holes/repair obligations remain open."),
                jstr("DSFB bridge proposals are heuristic and untrusted even when a separate native search accepts a proposal."),
                jstr("Batch usability propagates only declared depends_on edges; independent branches stay usable when another branch has holes."),
            ]),
        ),
    ]))
}
