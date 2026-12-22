//! T11.129.2 — certified counterfactual reasoning.
//!
//! Worlds are content-addressed immutable snapshots. A child world is derived
//! from a parent snapshot by a declared delta (assumption removal, parameter
//! change, relationship falsification); unchanged verified relationships are
//! inherited and reused without re-running the native checker. Relationship
//! statuses distinguish reuse from assumption/parameter/dependency changes.

use std::collections::{BTreeMap, BTreeSet};

use super::*;

#[derive(Clone, Debug)]
struct Relationship {
    id: String,
    proposition: Term,
    assumptions: BTreeSet<String>,
    parameters_used: BTreeSet<String>,
    depends_on: BTreeSet<String>,
    established: bool,
    invalid_evidence: bool,
    verified: Option<VerifiedCertificate>,
    evidence_json: Vec<Json>,
}

impl Relationship {
    fn to_json(&self, status: &str) -> Json {
        jobj([
            ("id", jstr(self.id.clone())),
            ("proposition", jstr(self.proposition.render())),
            (
                "proposition_digest",
                jstr(term_digest_hex(&self.proposition)),
            ),
            ("status", jstr(status)),
            (
                "established",
                jbool(status == "established" || status == "reused_verified"),
            ),
            (
                "assumptions",
                jarr(self.assumptions.iter().cloned().map(Json::Str)),
            ),
            (
                "parameters_used",
                jarr(self.parameters_used.iter().cloned().map(Json::Str)),
            ),
            (
                "depends_on",
                jarr(self.depends_on.iter().cloned().map(Json::Str)),
            ),
            (
                "certificate_sha256",
                match &self.verified {
                    Some(verified) => jstr(verified.certificate_sha256.clone()),
                    None => Json::Null,
                },
            ),
            (
                "theorem_digest",
                match &self.verified {
                    Some(verified) => jstr(verified.theorem_digest.clone()),
                    None => Json::Null,
                },
            ),
            ("evidence", jarr(self.evidence_json.clone())),
        ])
    }
}

fn parse_parameters(world: &Json) -> CResult<BTreeMap<String, Json>> {
    match world.get("parameters") {
        None | Some(Json::Null) => Ok(BTreeMap::new()),
        Some(Json::Obj(map)) => Ok(map.clone()),
        Some(_) => err("invalid-request", "world.parameters must be an object"),
    }
}

fn build_relationships(
    items: &[Json],
    cache: &mut EvidenceCache,
) -> CResult<(Vec<Relationship>, bool)> {
    let mut out = Vec::new();
    let mut any_refused = false;
    let mut seen = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        obj(item, "relationship")?;
        let id = opt_str(item, "id")?
            .map(str::to_string)
            .unwrap_or_else(|| format!("r{}", index + 1));
        if !seen.insert(id.clone()) {
            return err(
                "invalid-request",
                format!("duplicate relationship id {id:?}"),
            );
        }
        let proposition = parse_proposition_field(item, "proposition")?;
        let assumptions: BTreeSet<String> =
            opt_string_array(item, "assumptions")?.into_iter().collect();
        let parameters_used: BTreeSet<String> = opt_string_array(item, "parameters_used")?
            .into_iter()
            .collect();
        let depends_on: BTreeSet<String> =
            opt_string_array(item, "depends_on")?.into_iter().collect();
        let evidence_items = opt_array_field(item, "evidence")?.unwrap_or(&[]);
        let resolved = resolve_evidence_list(evidence_items, cache)?;
        let mut established = false;
        let mut invalid_evidence = false;
        let mut verified: Option<VerifiedCertificate> = None;
        let mut evidence_json = Vec::new();
        for ev in &resolved {
            if ev.is_refused() {
                invalid_evidence = true;
                any_refused = true;
            }
            if let Some(cert) = &ev.verified {
                if cert.proposition == proposition {
                    established = true;
                    if verified.is_none() {
                        verified = Some(cert.clone());
                    }
                } else {
                    invalid_evidence = true;
                }
            }
            evidence_json.push(ev.to_json(Some(&proposition)));
        }
        out.push(Relationship {
            id,
            proposition,
            assumptions,
            parameters_used,
            depends_on,
            established,
            invalid_evidence,
            verified,
            evidence_json,
        });
    }
    Ok((out, any_refused))
}

fn compute_statuses(
    relationships: &[Relationship],
    assumptions: &BTreeSet<String>,
    parameters: &BTreeMap<String, Json>,
    base_parameters: &BTreeMap<String, Json>,
    falsified: &BTreeSet<String>,
    changed_parameters: &BTreeSet<String>,
    base_mode: bool,
) -> BTreeMap<String, String> {
    let mut statuses: BTreeMap<String, String> = BTreeMap::new();
    for rel in relationships {
        let status = if base_mode {
            if rel.invalid_evidence {
                "invalid_evidence"
            } else if !rel.assumptions.is_subset(assumptions) {
                "unavailable_assumption"
            } else if rel
                .parameters_used
                .iter()
                .any(|name| !parameters.contains_key(name))
            {
                "unavailable_parameter_missing"
            } else if rel.established {
                "established"
            } else {
                "unresolved"
            }
        } else if falsified.contains(&rel.id) {
            "falsified"
        } else if !rel.assumptions.is_subset(assumptions) {
            "unavailable_assumption_removed"
        } else if rel.parameters_used.iter().any(|name| {
            changed_parameters.contains(name) && parameters.get(name) != base_parameters.get(name)
        }) {
            "invalidated_by_parameter_change"
        } else if rel.invalid_evidence {
            "invalid_evidence"
        } else if rel.established {
            "reused_verified"
        } else {
            "unresolved"
        }
        .to_string();
        statuses.insert(rel.id.clone(), status);
    }

    // Dependency propagation to a fixpoint. Direct causes are kept; only
    // relationships that otherwise look valid/unresolved inherit a dependency
    // failure.
    loop {
        let mut changed = false;
        let snapshot = statuses.clone();
        for rel in relationships {
            if rel.depends_on.is_empty() {
                continue;
            }
            let current = snapshot.get(&rel.id).cloned().unwrap_or_default();
            let replaceable = matches!(
                current.as_str(),
                "established" | "reused_verified" | "unresolved"
            );
            if !replaceable {
                continue;
            }
            let mut next = current.clone();
            for dep in &rel.depends_on {
                let dep_status = snapshot
                    .get(dep)
                    .cloned()
                    .unwrap_or_else(|| "missing_dependency".to_string());
                let dep_valid = if base_mode {
                    dep_status == "established"
                } else {
                    dep_status == "reused_verified"
                };
                if !dep_valid {
                    next = if matches!(
                        dep_status.as_str(),
                        "falsified"
                            | "invalidated_by_parameter_change"
                            | "unavailable_assumption_removed"
                            | "unavailable_assumption"
                            | "invalid_evidence"
                            | "missing_dependency"
                    ) {
                        "invalidated_by_dependency".to_string()
                    } else {
                        "depends_on_unresolved".to_string()
                    };
                    break;
                }
            }
            if next != current {
                statuses.insert(rel.id.clone(), next);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    statuses
}

fn relationship_array(relationships: &[Relationship], statuses: &BTreeMap<String, String>) -> Json {
    jarr(relationships.iter().map(|rel| {
        let status = statuses
            .get(&rel.id)
            .map(String::as_str)
            .unwrap_or("unknown");
        rel.to_json(status)
    }))
}

fn world_core(
    assumptions: &BTreeSet<String>,
    parameters: &BTreeMap<String, Json>,
    relationships: &[Relationship],
    statuses: &BTreeMap<String, String>,
) -> Json {
    let params = Json::Obj(parameters.clone());
    jobj([
        (
            "assumptions",
            jarr(assumptions.iter().cloned().map(Json::Str)),
        ),
        ("parameters", params),
        ("relationships", relationship_array(relationships, statuses)),
    ])
}

fn status_list(
    statuses: &BTreeMap<String, String>,
    predicate: impl Fn(&str) -> bool,
) -> Vec<String> {
    statuses
        .iter()
        .filter(|(_, status)| predicate(status.as_str()))
        .map(|(id, _)| id.clone())
        .collect()
}

fn json_ids(ids: &[String]) -> Json {
    jarr(ids.iter().cloned().map(Json::Str))
}

/// Answer counterfactual queries over content-addressed world snapshots.
pub fn reason(request: &Json) -> CResult<Json> {
    obj(request, "counterfactual request")?;
    let world = object_field(request, "world")?;
    let world_json = Json::Obj(world.clone());
    let base_assumptions: BTreeSet<String> = opt_string_array(&world_json, "assumptions")?
        .into_iter()
        .collect();
    let base_parameters = parse_parameters(&world_json)?;
    let relationship_items = opt_array_field(&world_json, "relationships")?.unwrap_or(&[]);
    let mut cache = EvidenceCache::new();
    let (relationships, any_refused) = build_relationships(relationship_items, &mut cache)?;

    let base_statuses = compute_statuses(
        &relationships,
        &base_assumptions,
        &base_parameters,
        &base_parameters,
        &BTreeSet::new(),
        &BTreeSet::new(),
        true,
    );
    let base_core = world_core(
        &base_assumptions,
        &base_parameters,
        &relationships,
        &base_statuses,
    );
    let base_digest = json_sha256(&base_core);

    let mut snapshots: BTreeMap<String, Json> = BTreeMap::new();
    snapshots.insert(base_digest.clone(), base_core.clone());
    let mut snapshot_reuse_hits: u64 = 0;
    let mut snapshot_inserts: u64 = 1;

    let base_world_json = core_world_output(
        &base_core,
        &base_digest,
        None,
        &jobj([("kind", jstr("base"))]),
        &base_statuses,
    );

    let queries = array_field(request, "queries")?;
    let mut query_outputs: Vec<Json> = Vec::new();
    let mut worlds_out: Vec<Json> = vec![base_world_json];
    let mut reused_verified_total: u64 = 0;
    let mut avoided_native_rechecks: u64 = 0;
    let mut worlds_created: u64 = 1;

    for (index, query) in queries.iter().enumerate() {
        obj(query, "query")?;
        let kind = str_field(query, "kind")?;
        let query_id = opt_str(query, "id")?
            .map(str::to_string)
            .unwrap_or_else(|| format!("q{}", index + 1));

        if kind == "opposite" {
            let proposition = parse_proposition_field(query, "proposition")?;
            let opposite = negate_proposition(&proposition)?;
            let mut conditions = Vec::new();
            for rel in &relationships {
                if rel.proposition == opposite {
                    let status = base_statuses
                        .get(&rel.id)
                        .map(String::as_str)
                        .unwrap_or("unknown");
                    conditions.push(jobj([
                        ("relationship", jstr(rel.id.clone())),
                        (
                            "assumptions",
                            jarr(rel.assumptions.iter().cloned().map(Json::Str)),
                        ),
                        ("base_status", jstr(status)),
                        ("certified", jbool(status == "established")),
                        (
                            "certificate_sha256",
                            match &rel.verified {
                                Some(verified) => jstr(verified.certificate_sha256.clone()),
                                None => Json::Null,
                            },
                        ),
                        (
                            "theorem_digest",
                            match &rel.verified {
                                Some(verified) => jstr(verified.theorem_digest.clone()),
                                None => Json::Null,
                            },
                        ),
                    ]));
                }
            }
            query_outputs.push(jobj([
                ("query_id", jstr(query_id)),
                ("kind", jstr(kind)),
                ("proposition", jstr(proposition.render())),
                ("opposite_proposition", jstr(opposite.render())),
                ("found", jbool(!conditions.is_empty())),
                ("conditions", jarr(conditions)),
                (
                    "semantics",
                    jstr("conditions are the declared assumption sets of relationships whose proposition is the syntactic negation of the query proposition; certified status requires a native-checked certificate for that relationship"),
                ),
            ]));
            continue;
        }

        let mut child_assumptions = base_assumptions.clone();
        let mut child_parameters = base_parameters.clone();
        let mut falsified: BTreeSet<String> = BTreeSet::new();
        let mut changed_parameters: BTreeSet<String> = BTreeSet::new();
        let delta;
        let mut removed_assumptions: Vec<String> = Vec::new();
        let mut parameter_changes: Vec<Json> = Vec::new();

        match kind {
            "remove_assumption" => {
                let assumption = str_field(query, "assumption")?.to_string();
                if child_assumptions.remove(&assumption) {
                    removed_assumptions.push(assumption.clone());
                }
                delta = jobj([("kind", jstr(kind)), ("assumption", jstr(assumption))]);
            }
            "change_parameter" => {
                let name = str_field(query, "name")?.to_string();
                let value = req_field(query, "value")?.clone();
                let old = child_parameters.insert(name.clone(), value.clone());
                let old_value = match old {
                    Some(value) => value,
                    None => Json::Null,
                };
                changed_parameters.insert(name.clone());
                parameter_changes.push(jobj([
                    ("name", jstr(name.clone())),
                    ("old", old_value.clone()),
                    ("new", value.clone()),
                ]));
                delta = jobj([
                    ("kind", jstr(kind)),
                    ("name", jstr(name)),
                    ("old", old_value),
                    ("new", value),
                ]);
            }
            "falsify_relationship" => {
                let id = str_field(query, "relationship")?.to_string();
                if !relationships.iter().any(|rel| rel.id == id) {
                    return err(
                        "unknown-relationship",
                        format!("falsify_relationship references unknown relationship {id:?}"),
                    );
                }
                falsified.insert(id.clone());
                delta = jobj([("kind", jstr(kind)), ("relationship", jstr(id))]);
            }
            other => {
                return err(
                    "unknown-query-kind",
                    format!("unknown counterfactual query kind {other:?}"),
                )
            }
        }

        let statuses = compute_statuses(
            &relationships,
            &child_assumptions,
            &child_parameters,
            &base_parameters,
            &falsified,
            &changed_parameters,
            false,
        );
        let core = world_core(
            &child_assumptions,
            &child_parameters,
            &relationships,
            &statuses,
        );
        let digest = json_sha256(&core);
        if snapshots.contains_key(&digest) {
            snapshot_reuse_hits += 1;
        } else {
            snapshots.insert(digest.clone(), core.clone());
            snapshot_inserts += 1;
        }
        worlds_created += 1;

        let reused = status_list(&statuses, |status| status == "reused_verified");
        let falsified_ids = status_list(&statuses, |status| status == "falsified");
        let unavailable = status_list(&statuses, |status| {
            status == "unavailable_assumption_removed"
        });
        let invalidated_param = status_list(&statuses, |status| {
            status == "invalidated_by_parameter_change"
        });
        let invalidated_dep =
            status_list(&statuses, |status| status == "invalidated_by_dependency");
        let unresolved = status_list(&statuses, |status| {
            status == "unresolved"
                || status == "depends_on_unresolved"
                || status == "invalid_evidence"
        });
        reused_verified_total += reused.len() as u64;
        avoided_native_rechecks += reused.len() as u64;

        let world_json = core_world_output(&core, &digest, Some(&base_digest), &delta, &statuses);
        worlds_out.push(world_json);

        query_outputs.push(jobj([
            ("query_id", jstr(query_id)),
            ("kind", jstr(kind)),
            ("delta", delta),
            ("parent_snapshot_digest", jstr(base_digest.clone())),
            ("world_snapshot_digest", jstr(digest)),
            (
                "changes",
                jobj([
                    (
                        "assumptions_removed",
                        jarr(removed_assumptions.iter().cloned().map(Json::Str)),
                    ),
                    ("assumptions_added", jarr(std::iter::empty::<Json>())),
                    ("parameter_changes", jarr(parameter_changes)),
                    ("relationships_falsified", json_ids(&falsified_ids)),
                    ("relationships_unavailable", json_ids(&unavailable)),
                    (
                        "relationships_invalidated_by_parameter_change",
                        json_ids(&invalidated_param),
                    ),
                    (
                        "relationships_invalidated_by_dependency",
                        json_ids(&invalidated_dep),
                    ),
                    ("relationships_reused_verified", json_ids(&reused)),
                    ("relationships_unresolved", json_ids(&unresolved)),
                    (
                        "relationship_statuses",
                        Json::Obj(
                            statuses
                                .clone()
                                .into_iter()
                                .map(|(k, v)| (k, Json::Str(v)))
                                .collect(),
                        ),
                    ),
                ]),
            ),
        ]));
    }

    let ok = !any_refused;
    Ok(jobj([
        ("schema", jstr(COUNTERFACTUAL_SCHEMA)),
        ("operation", jstr("reason")),
        ("task", jstr("counterfactual")),
        ("ok", jbool(ok)),
        (
            "semantics",
            jstr("content-addressed immutable world snapshots derived from the base snapshot; unchanged verified relationships are inherited and reused without re-running native::check; assumption removal, parameter change, falsification and dependency edges determine invalidated/unavailable statuses"),
        ),
        ("base_world", base_core_output_placeholder(&base_core, &base_digest, &base_statuses)),
        ("base_snapshot_digest", jstr(base_digest)),
        ("worlds", jarr(worlds_out)),
        ("queries", jarr(query_outputs)),
        (
            "reuse",
            jobj([
                ("relationships_total", juint(relationships.len() as u64)),
                ("reused_verified_relationships", juint(reused_verified_total)),
                ("avoided_native_rechecks", juint(avoided_native_rechecks)),
                ("native_certificate_verifications", juint(cache.native_checks)),
                ("evidence_cache_hits", juint(cache.hits)),
                ("evidence_cache_misses", juint(cache.misses)),
                ("snapshot_reuse_hits", juint(snapshot_reuse_hits)),
                ("snapshot_inserts", juint(snapshot_inserts)),
                ("worlds_created", juint(worlds_created)),
                (
                    "measurement_note",
                    jstr("reuse counts are bookkeeping over inherited verified relationship snapshots; each reused_verified relationship is one avoided native certificate re-check"),
                ),
            ]),
        ),
        (
            "limitations",
            jarr([
                jstr("Counterfactual worlds operate over the declared relationship catalogue; they do not discover new mathematical relationships."),
                jstr("Relationship evidence is accepted only when native::check accepts a certificate whose theorem proposition matches the relationship proposition."),
                jstr("Opposite conditions are reported only from relationships whose declared proposition is the syntactic negation of the queried proposition."),
            ]),
        ),
    ]))
}

fn base_core_output_placeholder(
    core: &Json,
    digest: &str,
    statuses: &BTreeMap<String, String>,
) -> Json {
    let _ = statuses;
    jobj([
        ("snapshot_digest", jstr(digest.to_string())),
        (
            "assumptions",
            core.get("assumptions").cloned().unwrap_or(Json::Null),
        ),
        (
            "parameters",
            core.get("parameters").cloned().unwrap_or(Json::Null),
        ),
        (
            "relationships",
            core.get("relationships").cloned().unwrap_or(Json::Null),
        ),
    ])
}

fn core_world_output(
    core: &Json,
    digest: &str,
    parent: Option<&str>,
    delta: &Json,
    _statuses: &BTreeMap<String, String>,
) -> Json {
    jobj([
        ("snapshot_digest", jstr(digest.to_string())),
        ("parent_snapshot_digest", jopt_str(parent)),
        ("delta", delta.clone()),
        (
            "assumptions",
            core.get("assumptions").cloned().unwrap_or(Json::Null),
        ),
        (
            "parameters",
            core.get("parameters").cloned().unwrap_or(Json::Null),
        ),
        (
            "relationships",
            core.get("relationships").cloned().unwrap_or(Json::Null),
        ),
    ])
}
