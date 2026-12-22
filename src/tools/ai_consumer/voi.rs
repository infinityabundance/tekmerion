//! T11.129.7 — mathematical value-of-information query planning.
//!
//! Heuristic deterministic ranking:
//! `V(q) = sum_i w_i * Pr(q unlocks O_i) / ExpectedCost(q)`.
//! Weights, probabilities and costs are declared inputs. Zero cost is handled
//! explicitly without producing non-finite JSON. Predicted unlocks are kept
//! strictly separate from declared certified dependency implications.

use std::collections::BTreeMap;

use super::*;

#[derive(Clone, Debug)]
struct QueryScore {
    id: String,
    question: String,
    expected_cost: f64,
    numerator: f64,
    score: Option<f64>,
    score_kind: String,
    infinite_value: bool,
    predicted_unlocks: Vec<Json>,
    certified_implications: Vec<Json>,
}

fn score_json(query: &QueryScore, rank: usize) -> Json {
    jobj([
        ("query_id", jstr(query.id.clone())),
        ("rank", juint(rank as u64)),
        ("question", jstr(query.question.clone())),
        ("expected_cost", jnum(query.expected_cost)),
        ("zero_cost", jbool(query.expected_cost == 0.0)),
        ("numerator", jnum(query.numerator)),
        (
            "score",
            match query.score {
                Some(value) => jnum(value),
                None => Json::Null,
            },
        ),
        ("score_kind", jstr(query.score_kind.clone())),
        ("infinite_value", jbool(query.infinite_value)),
        (
            "predicted_unlocks",
            jarr(query.predicted_unlocks.clone()),
        ),
        (
            "certified_implications",
            jarr(query.certified_implications.clone()),
        ),
        (
            "prediction_and_certification_separation",
            jobj([
                ("predicted_unlocks_certified", jbool(false)),
                ("predicted_unlocks_basis", jstr("declared_heuristic_probabilities")),
                (
                    "certified_implications_basis",
                    jstr("declared_certified_dependency_implications"),
                ),
                (
                    "note",
                    jstr("Predicted unlocks are heuristic probabilities and are never merged into the certified dependency implication list."),
                ),
            ]),
        ),
    ])
}

/// Rank unresolved obligations/queries by heuristic value of information.
pub fn plan(request: &Json) -> CResult<Json> {
    obj(request, "VOI planning request")?;
    let obligation_items = array_field(request, "obligations")?;
    let mut obligations: BTreeMap<String, f64> = BTreeMap::new();
    let mut obligation_json: Vec<Json> = Vec::new();
    for (index, item) in obligation_items.iter().enumerate() {
        obj(item, "obligation")?;
        let id = str_field(item, "id")?.to_string();
        if obligations.contains_key(&id) {
            return err("invalid-request", format!("duplicate obligation id {id:?}"));
        }
        let weight = f64_field(item, "weight")?;
        if weight < 0.0 {
            return err(
                "invalid-request",
                format!("obligation {id:?} weight must be non-negative"),
            );
        }
        obligations.insert(id.clone(), weight);
        obligation_json.push(jobj([
            ("id", jstr(id)),
            ("weight", jnum(weight)),
            ("index", juint(index as u64)),
        ]));
    }

    // Certified dependency implications are declared separately from heuristic
    // unlock predictions.
    let mut certified_map: BTreeMap<String, Vec<Json>> = BTreeMap::new();
    if let Some(items) = opt_array_field(request, "certified_implications")? {
        for (index, item) in items.iter().enumerate() {
            obj(item, "certified implication")?;
            let query = str_field(item, "query")?.to_string();
            let obligation = str_field(item, "obligation")?.to_string();
            let proof_ref = opt_str(item, "proof_ref")?.map(str::to_string);
            certified_map.entry(query).or_default().push(jobj([
                ("obligation", jstr(obligation)),
                ("basis", jstr("declared_certified_dependency_implication")),
                ("certified", jbool(true)),
                ("proof_ref", jopt_str(proof_ref.as_deref())),
            ]));
            let _ = index;
        }
    }

    let query_items = array_field(request, "queries")?;
    let mut scores: Vec<QueryScore> = Vec::new();
    let mut seen_queries = std::collections::BTreeSet::new();
    for (index, item) in query_items.iter().enumerate() {
        obj(item, "query")?;
        let id = opt_str(item, "id")?
            .map(str::to_string)
            .unwrap_or_else(|| format!("q{}", index + 1));
        if !seen_queries.insert(id.clone()) {
            return err("invalid-request", format!("duplicate query id {id:?}"));
        }
        let question = opt_str(item, "question")?
            .map(str::to_string)
            .unwrap_or_else(|| id.clone());
        let expected_cost = match item.get("expected_cost") {
            Some(_) => f64_field(item, "expected_cost")?,
            None => f64_field(item, "cost")?,
        };
        if expected_cost < 0.0 {
            return err(
                "invalid-request",
                format!("query {id:?} expected cost must be non-negative"),
            );
        }
        let mut probabilities: BTreeMap<String, f64> = BTreeMap::new();
        if let Some(value) = item.get("unlock_probabilities") {
            if !value.is_null() {
                obj(value, "unlock_probabilities")?;
                if let Some(map) = value.as_obj() {
                    for (obligation, prob_value) in map {
                        if !obligations.contains_key(obligation) {
                            return err(
                                "unknown-obligation",
                                format!(
                                    "query {id:?} references unknown obligation {obligation:?}"
                                ),
                            );
                        }
                        let probability = prob_value.as_f64().ok_or_else(|| {
                            ConsumerError::new(
                                "invalid-request",
                                format!("probability for {obligation:?} must be a number"),
                            )
                        })?;
                        if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
                            return err(
                                "invalid-request",
                                format!("probability for {obligation:?} must be in [0,1]"),
                            );
                        }
                        probabilities.insert(obligation.clone(), probability);
                    }
                }
            }
        }
        let mut numerator = 0.0f64;
        let mut predicted_unlocks = Vec::new();
        for (obligation, probability) in &probabilities {
            let weight = *obligations.get(obligation).unwrap_or(&0.0);
            let contribution = weight * probability;
            numerator += contribution;
            predicted_unlocks.push(jobj([
                ("obligation", jstr(obligation.clone())),
                ("weight", jnum(weight)),
                ("probability", jnum(*probability)),
                ("weighted_value", jnum(contribution)),
                ("basis", jstr("declared_heuristic_probability")),
                ("certified", jbool(false)),
            ]));
        }
        let (score, score_kind, infinite_value) = if expected_cost == 0.0 {
            if numerator > 0.0 {
                (None, "infinite_positive".to_string(), true)
            } else {
                (
                    Some(0.0),
                    "zero_cost_zero_value_defined_as_zero".to_string(),
                    false,
                )
            }
        } else {
            (Some(numerator / expected_cost), "finite".to_string(), false)
        };

        let mut certified_implications = certified_map.get(&id).cloned().unwrap_or_default();
        if let Some(items) = opt_array_field(item, "certified_implications")? {
            for implication in items {
                if let Some(text) = implication.as_str() {
                    certified_implications.push(jobj([
                        ("obligation", jstr(text.to_string())),
                        ("basis", jstr("declared_certified_dependency_implication")),
                        ("certified", jbool(true)),
                        ("proof_ref", Json::Null),
                    ]));
                } else {
                    obj(implication, "query certified implication")?;
                    let obligation = str_field(implication, "obligation")?.to_string();
                    let proof_ref = opt_str(implication, "proof_ref")?.map(str::to_string);
                    certified_implications.push(jobj([
                        ("obligation", jstr(obligation)),
                        ("basis", jstr("declared_certified_dependency_implication")),
                        ("certified", jbool(true)),
                        ("proof_ref", jopt_str(proof_ref.as_deref())),
                    ]));
                }
            }
        }
        certified_implications.sort_by(|a, b| {
            a.get("obligation")
                .and_then(Json::as_str)
                .cmp(&b.get("obligation").and_then(Json::as_str))
        });
        scores.push(QueryScore {
            id,
            question,
            expected_cost,
            numerator,
            score,
            score_kind,
            infinite_value,
            predicted_unlocks,
            certified_implications,
        });
    }

    scores.sort_by(|a, b| match (a.infinite_value, b.infinite_value) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => {
            let sa = if a.infinite_value {
                f64::INFINITY
            } else {
                a.score.unwrap_or(0.0)
            };
            let sb = if b.infinite_value {
                f64::INFINITY
            } else {
                b.score.unwrap_or(0.0)
            };
            sb.total_cmp(&sa).then_with(|| a.id.cmp(&b.id))
        }
    });

    let ranking: Vec<Json> = scores
        .iter()
        .enumerate()
        .map(|(index, score)| score_json(score, index + 1))
        .collect();

    Ok(jobj([
        ("schema", jstr(VOI_SCHEMA)),
        ("operation", jstr("reason")),
        ("task", jstr("voi")),
        ("ok", jbool(true)),
        (
            "formula",
            jstr("V(q)=sum_i w_i * Pr(q unlocks O_i) / ExpectedCost(q)"),
        ),
        (
            "obligations",
            jarr(obligation_json),
        ),
        ("ranking", jarr(ranking)),
        (
            "zero_cost_policy",
            jstr("cost=0 with positive numerator ranks first with score=null and infinite_value=true; cost=0 with zero numerator yields score=0 (0/0 handled as zero value); no non-finite number is emitted"),
        ),
        (
            "separation",
            jobj([
                ("predicted_unlocks_certified", jbool(false)),
                ("certified_implications_are_separate", jbool(true)),
                (
                    "note",
                    jstr("Predicted unlocks are declared heuristic probabilities; certified dependency implications are declared certified edges and are reported in a separate field."),
                ),
            ]),
        ),
        (
            "limitations",
            jarr([
                jstr("Probabilities, weights and costs are declared inputs; the planner performs no learning and certifies no probability."),
                jstr("Predicted unlocks are not certified dependency implications and are never merged into the certified field."),
                jstr("Ranking is deterministic over the declared obligations and queries only."),
            ]),
        ),
    ]))
}
