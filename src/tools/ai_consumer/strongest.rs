//! T11.129.5 — strongest certified answer available.
//!
//! When Γ ⊢ P has no direct certified candidate, searches the finite declared
//! candidate set for Γ ∧ A' ⊢ P (conditional results with the strongest/minimal
//! extra assumptions) and Γ ⊢ P' (declared useful weaker conclusions), ranks
//! them deterministically and never claims global optimality.

use std::collections::BTreeSet;

use super::*;

#[derive(Clone, Debug)]
struct Candidate {
    id: String,
    proposition: Term,
    extra_assumptions: BTreeSet<String>,
    relevance: f64,
    certificate: VerifiedCertificate,
    weaker_than_goal: bool,
}

impl Candidate {
    fn assumption_count(&self) -> usize {
        self.extra_assumptions.len()
    }

    fn assumptions_json(&self) -> Json {
        jarr(self.extra_assumptions.iter().cloned().map(Json::Str))
    }
}

fn candidate_json(candidate: &Candidate, minimal: Option<bool>) -> Json {
    let entailment_basis = if !candidate.weaker_than_goal && candidate.extra_assumptions.is_empty()
    {
        "native certificate proves the goal proposition directly; no extra assumptions".to_string()
    } else if !candidate.weaker_than_goal {
        "declared conditional assumptions; native certificate establishes the proposition; assumption entailment is declared, not separately machine-checked in the native fragment".to_string()
    } else {
        "native certificate establishes the weaker proposition; the weakening relation to the goal is declared, not machine-proved".to_string()
    };
    jobj([
        ("id", jstr(candidate.id.clone())),
        ("proposition", jstr(candidate.proposition.render())),
        (
            "proposition_digest",
            jstr(term_digest_hex(&candidate.proposition)),
        ),
        ("extra_assumptions", candidate.assumptions_json()),
        (
            "assumption_count",
            juint(candidate.assumption_count() as u64),
        ),
        (
            "minimal_over_declared_set",
            match minimal {
                Some(flag) => jbool(flag),
                None => Json::Null,
            },
        ),
        ("relevance", jnum(candidate.relevance)),
        (
            "certificate_sha256",
            jstr(candidate.certificate.certificate_sha256.clone()),
        ),
        (
            "theorem_digest",
            jstr(candidate.certificate.theorem_digest.clone()),
        ),
        ("proposition_match", jbool(true)),
        ("entailment_basis", jstr(entailment_basis)),
    ])
}

/// Search the finite declared candidate set for the strongest certified answer.
pub fn strongest(request: &Json) -> CResult<Json> {
    obj(request, "strongest-answer request")?;
    let goal = parse_proposition_field(request, "goal")?;
    let context_assumptions = match request.get("context") {
        Some(value) if !value.is_null() => {
            obj(value, "context")?;
            opt_string_array(value, "assumptions")?
        }
        _ => opt_string_array(request, "assumptions")?,
    };
    let candidate_values = array_field(request, "candidates")?;
    let mut cache = EvidenceCache::new();
    let mut direct: Vec<Candidate> = Vec::new();
    let mut conditional: Vec<Candidate> = Vec::new();
    let mut weaker: Vec<Candidate> = Vec::new();
    let mut rejected: Vec<Json> = Vec::new();
    let mut refused_evidence_rejected: u64 = 0;

    for (index, item) in candidate_values.iter().enumerate() {
        obj(item, "candidate")?;
        let id = opt_str(item, "id")?
            .map(str::to_string)
            .unwrap_or_else(|| format!("c{}", index + 1));
        let proposition = parse_proposition_field(item, "proposition")?;
        let extra_assumptions: BTreeSet<String> = opt_string_array(item, "extra_assumptions")?
            .into_iter()
            .collect();
        let relevance = opt_f64(item, "relevance")?.unwrap_or(0.5);
        if relevance < 0.0 {
            return err(
                "invalid-request",
                format!("candidate {id:?} relevance must be non-negative"),
            );
        }
        let weaker_than = match opt_str(item, "weaker_than")? {
            Some(text) => Some(parse_term_str(text)?),
            None => None,
        };
        let evidence_items = opt_array_field(item, "evidence")?.unwrap_or(&[]);
        let resolved = resolve_evidence_list(evidence_items, &mut cache)?;
        let mut verified: Option<VerifiedCertificate> = None;
        let mut refused = false;
        let mut mismatch = false;
        for ev in &resolved {
            if ev.is_refused() {
                refused = true;
                refused_evidence_rejected += 1;
            }
            if let Some(cert) = &ev.verified {
                if cert.proposition == proposition {
                    if verified.is_none() {
                        verified = Some(cert.clone());
                    }
                } else {
                    mismatch = true;
                }
            }
        }
        let Some(certificate) = verified else {
            let reason = if refused {
                "evidence-refused-by-native-checker-or-policy"
            } else if mismatch {
                "evidence-proposition-mismatch"
            } else {
                "no-verified-native-certificate-for-candidate"
            };
            rejected.push(jobj([
                ("id", jstr(id)),
                ("reason", jstr(reason)),
                ("proposition", jstr(proposition.render())),
            ]));
            continue;
        };
        let candidate = Candidate {
            id: id.clone(),
            proposition: proposition.clone(),
            extra_assumptions: extra_assumptions.clone(),
            relevance,
            certificate,
            weaker_than_goal: false,
        };
        if proposition == goal && extra_assumptions.is_empty() {
            direct.push(candidate);
        } else if proposition == goal {
            conditional.push(candidate);
        } else if weaker_than.as_ref() == Some(&goal) {
            let mut weak = candidate;
            weak.weaker_than_goal = true;
            weaker.push(weak);
        } else {
            rejected.push(jobj([
                ("id", jstr(id)),
                ("reason", jstr("not_goal_or_declared_weaker_conclusion")),
                ("proposition", jstr(proposition.render())),
            ]));
        }
    }

    // Deterministic ordering.
    direct.sort_by(|a, b| {
        b.relevance
            .total_cmp(&a.relevance)
            .then_with(|| a.id.cmp(&b.id))
    });
    conditional.sort_by(|a, b| {
        a.assumption_count()
            .cmp(&b.assumption_count())
            .then_with(|| b.relevance.total_cmp(&a.relevance))
            .then_with(|| a.id.cmp(&b.id))
    });
    weaker.sort_by(|a, b| {
        b.relevance
            .total_cmp(&a.relevance)
            .then_with(|| a.assumption_count().cmp(&b.assumption_count()))
            .then_with(|| a.id.cmp(&b.id))
    });

    // Minimal assumption sets over the finite declared conditional set.
    let mut conditional_json = Vec::new();
    for (index, candidate) in conditional.iter().enumerate() {
        let minimal = !conditional.iter().enumerate().any(|(other_index, other)| {
            other_index != index
                && other.extra_assumptions.len() < candidate.extra_assumptions.len()
                && other
                    .extra_assumptions
                    .is_subset(&candidate.extra_assumptions)
        });
        conditional_json.push(candidate_json(candidate, Some(minimal)));
    }
    let weaker_json: Vec<Json> = weaker
        .iter()
        .map(|candidate| candidate_json(candidate, None))
        .collect();
    let direct_json: Vec<Json> = direct
        .iter()
        .map(|candidate| candidate_json(candidate, None))
        .collect();

    let best_conditional = conditional_json.first().cloned();
    let best_weaker = weaker_json.first().cloned();
    let selected_direct = direct_json.first().cloned();
    let outcome = if !direct.is_empty() {
        "established_direct"
    } else if !conditional.is_empty() {
        "strongest_available_conditional"
    } else if !weaker.is_empty() {
        "weaker_conclusion_available"
    } else {
        "unresolved"
    };
    let selected = selected_direct
        .clone()
        .or_else(|| best_conditional.clone())
        .or_else(|| best_weaker.clone());

    let bounded_optimal = !direct.is_empty() || !conditional.is_empty() || !weaker.is_empty();
    let optimality = jobj([
        ("scope", jstr("finite_declared_candidate_set")),
        ("declared_candidate_count", juint(candidate_values.len() as u64)),
        (
            "ranked_conditional_count",
            juint(conditional.len() as u64),
        ),
        ("ranked_weaker_count", juint(weaker.len() as u64)),
        ("bounded_optimal", jbool(bounded_optimal)),
        ("globally_optimal_claimed", jbool(false)),
        (
            "statement",
            jstr("Optimality is bounded to the finite declared candidate set; existence of a bounded best ranked result is not a claim of global optimality over undeclared results, and no global optimality proof is supplied."),
        ),
    ]);

    Ok(jobj([
        ("schema", jstr(STRONGEST_SCHEMA)),
        ("operation", jstr("discover")),
        ("task", jstr("strongest")),
        ("ok", jbool(true)),
        ("goal", term_object(&goal)),
        (
            "context",
            jobj([
                (
                    "assumptions",
                    jarr(context_assumptions.iter().cloned().map(Json::Str)),
                ),
            ]),
        ),
        ("outcome", jstr(outcome)),
        ("direct_established", jbool(!direct.is_empty())),
        ("selected", match selected {
            Some(value) => value,
            None => Json::Null,
        }),
        (
            "best_direct",
            selected_direct.unwrap_or(Json::Null),
        ),
        ("ranked_direct", jarr(direct_json)),
        (
            "best_conditional",
            best_conditional.unwrap_or(Json::Null),
        ),
        ("ranked_conditional", jarr(conditional_json)),
        ("best_weaker_conclusion", best_weaker.unwrap_or(Json::Null)),
        ("ranked_weaker_conclusion", jarr(weaker_json)),
        ("rejected", jarr(rejected)),
        (
            "refused_evidence_rejected_count",
            juint(refused_evidence_rejected),
        ),
        ("optimality", optimality),
        (
            "limitations",
            jarr([
                jstr("Candidate entailment under extra assumptions and the weaker-conclusion relation are declared metadata; the native certificate checks each candidate proposition itself."),
                jstr("Only finite declared candidates are searched; no global optimality over undeclared mathematics is claimed."),
                jstr("Invalid or unverified candidate certificates are rejected and never ranked as certified."),
            ]),
        ),
    ]))
}
