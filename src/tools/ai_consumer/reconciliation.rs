//! T11.129.8 — multi-agent mathematical reconciliation.
//!
//! Reconciles independently generated derivations through formal comparison of
//! canonical propositions and native-checker verdicts: syntactic equality,
//! certified identity equivalence, genuine contradiction (both certified
//! propositions are syntactic negations), assumption differences,
//! combinability and unresolved obligations. Linguistic agreement is never
//! used as evidence.

use std::collections::BTreeSet;

use super::*;

#[derive(Clone, Debug)]
struct Derivation {
    id: String,
    agent: String,
    conclusion: Term,
    assumptions: BTreeSet<String>,
    certified: bool,
    invalid_evidence: bool,
    status: String,
    reasons: Vec<String>,
    certificate_sha256: Option<String>,
    theorem_digest: Option<String>,
    evidence_json: Vec<Json>,
}

fn normalize_term(term: &Term) -> Term {
    match term {
        Term::Not(inner) => match inner.as_ref() {
            Term::Not(double) => normalize_term(double),
            other => Term::not(normalize_term(other)).unwrap_or_else(|_| term.clone()),
        },
        _ => term.clone(),
    }
}

fn term_is_negation_of(left: &Term, right: &Term) -> bool {
    let left = normalize_term(left);
    let right = normalize_term(right);
    match &left {
        Term::Not(inner) => **inner == right,
        _ => match &right {
            Term::Not(inner) => **inner == left,
            _ => false,
        },
    }
}

fn pair_ids(left: &str, right: &str) -> Json {
    jarr([jstr(left), jstr(right)])
}

/// Reconcile derivations from multiple agents or sessions.
pub fn reconcile(request: &Json) -> CResult<Json> {
    obj(request, "reconciliation request")?;
    let items = array_field(request, "derivations")?;
    let mut cache = EvidenceCache::new();
    let mut derivations: Vec<Derivation> = Vec::new();
    let mut invalid_evidence_count: u64 = 0;
    let mut seen_ids = BTreeSet::new();

    for (index, item) in items.iter().enumerate() {
        obj(item, "derivation")?;
        let id = opt_str(item, "id")?
            .map(str::to_string)
            .unwrap_or_else(|| format!("d{}", index + 1));
        if !seen_ids.insert(id.clone()) {
            return err("invalid-request", format!("duplicate derivation id {id:?}"));
        }
        let agent = opt_str(item, "agent")?.unwrap_or("unknown").to_string();
        let conclusion = parse_proposition_field(item, "conclusion")?;
        let assumptions: BTreeSet<String> =
            opt_string_array(item, "assumptions")?.into_iter().collect();
        let evidence_items = opt_array_field(item, "evidence")?.unwrap_or(&[]);
        let resolved = resolve_evidence_list(evidence_items, &mut cache)?;
        let mut verified: Option<VerifiedCertificate> = None;
        let mut refused = false;
        let mut mismatch = false;
        let mut evidence_json = Vec::new();
        for ev in &resolved {
            if ev.is_refused() {
                refused = true;
            }
            if let Some(cert) = &ev.verified {
                if cert.proposition == conclusion {
                    if verified.is_none() {
                        verified = Some(cert.clone());
                    }
                } else {
                    mismatch = true;
                }
            }
            evidence_json.push(ev.to_json(Some(&conclusion)));
        }
        let mut reasons = Vec::new();
        if refused {
            reasons.push("evidence-refused".to_string());
        }
        if mismatch {
            reasons.push("evidence-proposition-mismatch".to_string());
        }
        let invalid_evidence = refused || mismatch;
        if invalid_evidence {
            invalid_evidence_count += 1;
        }
        let certified = verified.is_some();
        if !certified && !invalid_evidence {
            reasons.push("no-verified-native-certificate".to_string());
        }
        let status = if certified {
            "certified"
        } else if invalid_evidence {
            "invalid_evidence"
        } else {
            "unresolved"
        }
        .to_string();
        derivations.push(Derivation {
            id,
            agent,
            conclusion,
            assumptions,
            certified,
            invalid_evidence,
            status,
            reasons,
            certificate_sha256: verified.as_ref().map(|v| v.certificate_sha256.clone()),
            theorem_digest: verified.as_ref().map(|v| v.theorem_digest.clone()),
            evidence_json,
        });
    }

    let derivation_json: Vec<Json> = derivations
        .iter()
        .map(|item| {
            jobj([
                ("id", jstr(item.id.clone())),
                ("agent", jstr(item.agent.clone())),
                ("conclusion", jstr(item.conclusion.render())),
                ("conclusion_digest", jstr(term_digest_hex(&item.conclusion))),
                ("status", jstr(item.status.clone())),
                ("certified", jbool(item.certified)),
                (
                    "assumptions",
                    jarr(item.assumptions.iter().cloned().map(Json::Str)),
                ),
                ("reasons", jarr(item.reasons.iter().cloned().map(Json::Str))),
                (
                    "certificate_sha256",
                    match &item.certificate_sha256 {
                        Some(sha) => jstr(sha.clone()),
                        None => Json::Null,
                    },
                ),
                (
                    "theorem_digest",
                    match &item.theorem_digest {
                        Some(digest) => jstr(digest.clone()),
                        None => Json::Null,
                    },
                ),
                ("evidence", jarr(item.evidence_json.clone())),
            ])
        })
        .collect();

    let mut pairs: Vec<Json> = Vec::new();
    let mut contradictions: Vec<Json> = Vec::new();
    let mut assumption_differences: Vec<Json> = Vec::new();
    let mut unresolved_obligations: Vec<Json> = Vec::new();
    let mut certified_equivalence_pairs: u64 = 0;
    let mut syntactic_equivalence_pairs: u64 = 0;
    let mut genuine_contradictions: u64 = 0;
    let mut combinable_all = !derivations.is_empty();

    for left in &derivations {
        if !left.certified {
            unresolved_obligations.push(jobj([
                ("kind", jstr("unverified_derivation")),
                ("derivation", jstr(left.id.clone())),
                ("reason", jstr(left.reasons.join("; "))),
            ]));
        }
    }

    for i in 0..derivations.len() {
        for j in (i + 1)..derivations.len() {
            let left = &derivations[i];
            let right = &derivations[j];
            let syntactic_equal = left.conclusion == right.conclusion;
            let normalized_equal =
                normalize_term(&left.conclusion) == normalize_term(&right.conclusion);
            let syntactic_negation = term_is_negation_of(&left.conclusion, &right.conclusion);
            if syntactic_equal {
                syntactic_equivalence_pairs += 1;
            }
            let both_certified = left.certified && right.certified;
            let certified_equivalence =
                both_certified && (syntactic_equal || normalized_equal) && !syntactic_negation;
            if certified_equivalence {
                certified_equivalence_pairs += 1;
            }
            let equivalence_status = if syntactic_negation && both_certified {
                "genuine_contradiction"
            } else if syntactic_negation {
                "unresolved_contradiction_claim"
            } else if both_certified && syntactic_equal {
                "certified_identity"
            } else if both_certified && normalized_equal {
                "certified_normalised_identity"
            } else if syntactic_equal {
                "syntactic_only_unverified"
            } else if both_certified {
                "different_certified_propositions"
            } else {
                "unverified_difference"
            };
            let contradiction_status = if syntactic_negation && both_certified {
                "genuine_certified_contradiction"
            } else if syntactic_negation {
                "contradiction_claim_unverified_derivation"
            } else {
                "none"
            };
            if contradiction_status == "genuine_certified_contradiction" {
                genuine_contradictions += 1;
                contradictions.push(jobj([
                    ("left", jstr(left.id.clone())),
                    ("right", jstr(right.id.clone())),
                    ("left_agent", jstr(left.agent.clone())),
                    ("right_agent", jstr(right.agent.clone())),
                    ("status", jstr(contradiction_status)),
                    (
                        "propositions",
                        jarr([
                            jstr(left.conclusion.render()),
                            jstr(right.conclusion.render()),
                        ]),
                    ),
                ]));
                unresolved_obligations.push(jobj([
                    ("kind", jstr("contradiction_resolution")),
                    (
                        "pair",
                        pair_ids(&left.id, &right.id),
                    ),
                    (
                        "reason",
                        jstr("both certificates are accepted and their conclusions are syntactic negations; derivations cannot be combined"),
                    ),
                ]));
            } else if syntactic_negation {
                unresolved_obligations.push(jobj([
                    ("kind", jstr("contradiction_not_certified")),
                    ("pair", pair_ids(&left.id, &right.id)),
                    (
                        "reason",
                        jstr("conclusions are syntactic negations but at least one derivation lacks a verified native certificate; no genuine certified contradiction is claimed"),
                    ),
                ]));
            } else if both_certified && !syntactic_equal && !normalized_equal {
                unresolved_obligations.push(jobj([
                    ("kind", jstr("equivalence_not_established")),
                    ("pair", pair_ids(&left.id, &right.id)),
                    (
                        "reason",
                        jstr("syntactically different certified propositions and no equivalence certificate in the native fragment"),
                    ),
                ]));
            }

            let common: Vec<String> = left
                .assumptions
                .intersection(&right.assumptions)
                .cloned()
                .collect();
            let only_left: Vec<String> = left
                .assumptions
                .difference(&right.assumptions)
                .cloned()
                .collect();
            let only_right: Vec<String> = right
                .assumptions
                .difference(&left.assumptions)
                .cloned()
                .collect();
            let assumptions_equal = only_left.is_empty() && only_right.is_empty();
            if !assumptions_equal {
                assumption_differences.push(jobj([
                    ("left", jstr(left.id.clone())),
                    ("right", jstr(right.id.clone())),
                    ("common", jarr(common.iter().cloned().map(Json::Str))),
                    ("only_left", jarr(only_left.iter().cloned().map(Json::Str))),
                    (
                        "only_right",
                        jarr(only_right.iter().cloned().map(Json::Str)),
                    ),
                ]));
                unresolved_obligations.push(jobj([
                    ("kind", jstr("assumption_difference")),
                    ("pair", pair_ids(&left.id, &right.id)),
                    ("only_left", jarr(only_left.iter().cloned().map(Json::Str))),
                    (
                        "only_right",
                        jarr(only_right.iter().cloned().map(Json::Str)),
                    ),
                ]));
            }

            let pair_combinable = both_certified && !syntactic_negation;
            if !pair_combinable {
                combinable_all = false;
            }
            let combinability_status = if syntactic_negation && both_certified {
                "not_combinable_genuine_contradiction"
            } else if syntactic_negation {
                "not_combinable_unverified_contradiction"
            } else if both_certified {
                "combinable_certified"
            } else {
                "not_combinable_unverified"
            };
            pairs.push(jobj([
                ("left", jstr(left.id.clone())),
                ("right", jstr(right.id.clone())),
                ("syntactic_equal", jbool(syntactic_equal)),
                ("normalized_equal", jbool(normalized_equal)),
                ("formal_contradiction_claim", jbool(syntactic_negation)),
                ("equivalence_status", jstr(equivalence_status)),
                ("certified_equivalence", jbool(certified_equivalence)),
                ("contradiction_status", jstr(contradiction_status)),
                ("genuine_contradiction", jbool(contradiction_status == "genuine_certified_contradiction")),
                (
                    "assumptions",
                    jobj([
                        ("equal", jbool(assumptions_equal)),
                        ("common", jarr(common.into_iter().map(Json::Str))),
                        ("only_left", jarr(only_left.into_iter().map(Json::Str))),
                        ("only_right", jarr(only_right.into_iter().map(Json::Str))),
                    ]),
                ),
                ("combinable", jbool(pair_combinable)),
                ("combinability_status", jstr(combinability_status)),
                (
                    "basis",
                    jstr("canonical Term equality/negation and native::check verdicts; no linguistic consensus is used"),
                ),
            ]));
        }
    }

    let certified_count = derivations.iter().filter(|d| d.certified).count() as u64;
    let unresolved_count = derivations
        .iter()
        .filter(|d| d.status == "unresolved")
        .count() as u64;
    let invalid_count = derivations
        .iter()
        .filter(|d| d.status == "invalid_evidence")
        .count() as u64;
    if genuine_contradictions > 0 {
        combinable_all = false;
    }
    let combinability_status = if derivations.is_empty() {
        "no_derivations"
    } else if genuine_contradictions > 0 {
        "contradiction_present"
    } else if certified_count != derivations.len() as u64 {
        "unverified_present"
    } else {
        "all_certified_consistent"
    };

    let ok = invalid_evidence_count == 0;
    Ok(jobj([
        ("schema", jstr(RECONCILIATION_SCHEMA)),
        ("operation", jstr("check")),
        ("task", jstr("reconciliation")),
        ("ok", jbool(ok)),
        (
            "method",
            jstr("formal reconciliation over canonical native Terms and native::check certificate verdicts; equivalence and contradiction are syntactic/formal, not linguistic consensus"),
        ),
        ("derivations", jarr(derivation_json)),
        ("pairs", jarr(pairs)),
        (
            "summary",
            jobj([
                ("derivations_count", juint(derivations.len() as u64)),
                ("certified_count", juint(certified_count)),
                ("unresolved_count", juint(unresolved_count)),
                ("invalid_evidence_count", juint(invalid_count)),
                (
                    "syntactic_equivalence_pairs",
                    juint(syntactic_equivalence_pairs),
                ),
                (
                    "certified_equivalence_pairs",
                    juint(certified_equivalence_pairs),
                ),
                (
                    "genuine_contradictions",
                    juint(genuine_contradictions),
                ),
                ("combinable", jbool(combinable_all)),
                ("combinability_status", jstr(combinability_status)),
                ("contradictions", jarr(contradictions)),
                ("assumption_differences", jarr(assumption_differences)),
                ("unresolved_obligations", jarr(unresolved_obligations)),
            ]),
        ),
        (
            "limitations",
            jarr([
                jstr("Equivalence is certified only for identical (or double-negation-normalised) canonical propositions with accepted certificates; different certified propositions are not claimed equivalent."),
                jstr("Because native::check is sound, two accepted certificates cannot prove syntactically negated propositions; genuine_certified_contradiction is a defensive inconsistency detector, while syntactic-negation claims with an unverified side are reported honestly as contradiction_claim_unverified_derivation with an unresolved obligation."),
                jstr("Syntactic equality without verified certificates is reported as syntactic_only_unverified, never as certified equivalence."),
            ]),
        ),
    ]))
}
