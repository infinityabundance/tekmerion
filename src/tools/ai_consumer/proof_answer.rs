//! T11.129.1 — proof-carrying answers.
//!
//! Verifies individual mathematical claims in an answer against the real
//! native checker, binds each claim to an answer span, emits an assurance
//! manifest distinguishing established/conditional/empirical/unresolved, and
//! detects edits that invalidate a span binding. A claim is `established` only
//! when a parsed native certificate is accepted by [`crate::native::check`] and
//! its theorem proposition is exactly the claim's canonical proposition.

use std::collections::BTreeMap;

use super::*;

#[derive(Clone, Debug)]
struct BindingCheck {
    start: u64,
    end: u64,
    expected_sha256: Option<String>,
    observed_sha256: Option<String>,
    valid: bool,
    reason: String,
}

impl BindingCheck {
    fn to_json(&self) -> Json {
        jobj([
            ("start", juint(self.start)),
            ("end", juint(self.end)),
            ("expected_sha256", jopt_str(self.expected_sha256.as_deref())),
            ("observed_sha256", jopt_str(self.observed_sha256.as_deref())),
            ("valid", jbool(self.valid)),
            ("reason", jstr(self.reason.clone())),
        ])
    }
}

fn evaluate_binding(answer_text: &str, claim: &Json) -> CResult<BindingCheck> {
    let span_json = req_field(claim, "span")?;
    let start = u64_field(span_json, "start")?;
    let end = u64_field(span_json, "end")?;
    let expected =
        evidence_string_field(span_json, &["sha256", "expected_sha256", "binding_sha256"])?;
    let bound_text = evidence_string_field(span_json, &["text", "excerpt", "bound_text"])?;

    let start_usize = usize::try_from(start).unwrap_or(usize::MAX);
    let end_usize = usize::try_from(end).unwrap_or(usize::MAX);
    if start > end || end_usize > answer_text.len() || start_usize > answer_text.len() {
        return Ok(BindingCheck {
            start,
            end,
            expected_sha256: expected,
            observed_sha256: None,
            valid: false,
            reason: "span-out-of-range".to_string(),
        });
    }
    if !answer_text.is_char_boundary(start_usize) || !answer_text.is_char_boundary(end_usize) {
        return Ok(BindingCheck {
            start,
            end,
            expected_sha256: expected,
            observed_sha256: None,
            valid: false,
            reason: "span-not-on-utf8-boundary".to_string(),
        });
    }
    let excerpt = &answer_text[start_usize..end_usize];
    let observed = sha256::hex(excerpt.as_bytes());
    if let Some(bound) = bound_text.as_deref() {
        if bound != excerpt {
            return Ok(BindingCheck {
                start,
                end,
                expected_sha256: expected,
                observed_sha256: Some(observed),
                valid: false,
                reason: "answer-edited-span-text-mismatch".to_string(),
            });
        }
    }
    if let Some(expected_digest) = expected.as_deref() {
        if !expected_digest.eq_ignore_ascii_case(&observed) {
            return Ok(BindingCheck {
                start,
                end,
                expected_sha256: expected,
                observed_sha256: Some(observed),
                valid: false,
                reason: "answer-edited-span-digest-mismatch".to_string(),
            });
        }
        return Ok(BindingCheck {
            start,
            end,
            expected_sha256: expected,
            observed_sha256: Some(observed),
            valid: true,
            reason: "binding-verified".to_string(),
        });
    }
    Ok(BindingCheck {
        start,
        end,
        expected_sha256: None,
        observed_sha256: Some(observed),
        valid: true,
        reason: "computed-binding-no-prior-digest".to_string(),
    })
}

/// Verify a proof-carrying answer document and emit its assurance manifest.
pub fn check_answer(request: &Json) -> CResult<Json> {
    obj(request, "proof-answer request")?;
    let answer_text = str_field(request, "answer_text")?;
    let claims = array_field(request, "claims")?;
    let mut cache = EvidenceCache::new();

    let mut claim_outputs: Vec<Json> = Vec::new();
    let mut evidence_refs: Vec<Json> = Vec::new();
    let mut manifest = BTreeMap::new();
    manifest.insert("established", 0u64);
    manifest.insert("conditional", 0u64);
    manifest.insert("empirical", 0u64);
    manifest.insert("unresolved", 0u64);
    let mut bindings_valid = true;
    let mut evidence_refused_count: u64 = 0;
    let mut evidence_mismatch_count: u64 = 0;
    let mut invalid_establishments: u64 = 0;

    for (index, claim) in claims.iter().enumerate() {
        obj(claim, "claim")?;
        let id = opt_str(claim, "id")?
            .map(str::to_string)
            .unwrap_or_else(|| format!("claim-{}", index + 1));
        let statement = opt_str(claim, "statement")?.map(str::to_string);
        let proposition = parse_proposition_field(claim, "proposition")?;
        let binding = evaluate_binding(answer_text, claim)?;
        if !binding.valid {
            bindings_valid = false;
        }

        let evidence_items = opt_array_field(claim, "evidence")?.unwrap_or(&[]);
        let resolved = resolve_evidence_list(evidence_items, &mut cache)?;
        let refused = any_refused(&resolved);
        if refused {
            evidence_refused_count += 1;
        }

        let mut verified_match: Option<VerifiedCertificate> = None;
        let mut verified_mismatch = false;
        let mut has_conditional = false;
        let mut has_empirical = false;
        let mut conditional_assumptions: Vec<String> = Vec::new();
        let mut used_refs: Vec<String> = Vec::new();
        let mut verified_evidence_json: Vec<Json> = Vec::new();

        for item in &resolved {
            evidence_refs.push(compact_evidence_ref(&id, item));
            if let Some(verified) = &item.verified {
                if verified.proposition == proposition {
                    used_refs.push(item.reference.clone());
                    if verified_match.is_none() {
                        verified_match = Some(verified.clone());
                    }
                } else {
                    verified_mismatch = true;
                }
            }
            if item.is_conditional() {
                has_conditional = true;
                for assumption in &item.assumptions {
                    if !conditional_assumptions.contains(assumption) {
                        conditional_assumptions.push(assumption.clone());
                    }
                }
            }
            if item.is_empirical() {
                has_empirical = true;
            }
            verified_evidence_json.push(item.to_json(Some(&proposition)));
        }
        if verified_mismatch {
            evidence_mismatch_count += 1;
        }
        let binding_allows = binding.valid;
        let mut status = "unresolved";
        let mut reason = "no supporting evidence".to_string();
        let mut basis = "no machine-checkable evidence".to_string();

        if !binding_allows {
            status = "unresolved";
            reason = "answer span binding invalidated; claim cannot be established".to_string();
            basis = "binding invalid".to_string();
        } else if let Some(_verified) = &verified_match {
            status = "established";
            reason =
                "native checker accepted a certificate whose theorem proposition matches the claim"
                    .to_string();
            basis = "native::check accepted parsed certificate; canonical proposition equal; span binding valid".to_string();
        } else if has_conditional {
            status = "conditional";
            reason = "only declared conditional assumptions were supplied".to_string();
            basis = "declared conditional assumptions; not machine-checked by the native checker"
                .to_string();
        } else if has_empirical {
            status = "empirical";
            reason = "only declared empirical evidence was supplied".to_string();
            basis = "declared empirical observation; not a formal certificate".to_string();
        } else if verified_mismatch {
            status = "unresolved";
            reason =
                "evidence certificate proposition differs from the claim proposition".to_string();
            basis = "evidence proposition mismatch; not established".to_string();
        } else if refused {
            status = "unresolved";
            reason = "evidence artifact was refused".to_string();
            basis = "refused evidence artifact; not established".to_string();
        } else if evidence_items.is_empty() {
            status = "unresolved";
            reason = "no evidence supplied".to_string();
            basis = "missing evidence; not established".to_string();
        } else {
            status = "unresolved";
            reason = "no evidence kind is sufficient for establishment".to_string();
            basis = "unsupported evidence; not established".to_string();
        }

        if !binding.valid {
            status = "unresolved";
        }

        match status {
            "established" => *manifest.get_mut("established").unwrap() += 1,
            "conditional" => *manifest.get_mut("conditional").unwrap() += 1,
            "empirical" => *manifest.get_mut("empirical").unwrap() += 1,
            _ => *manifest.get_mut("unresolved").unwrap() += 1,
        }

        if status == "established" {
            let valid_establishment = binding.valid
                && verified_match
                    .as_ref()
                    .map(|verified| verified.proposition == proposition)
                    .unwrap_or(false);
            if !valid_establishment {
                invalid_establishments += 1;
            }
        }

        let (cert_sha, theorem_digest) = match &verified_match {
            Some(verified) => (
                Json::Str(verified.certificate_sha256.clone()),
                Json::Str(verified.theorem_digest.clone()),
            ),
            None => (Json::Null, Json::Null),
        };
        let assurance = jobj([
            ("level", jstr(status)),
            ("basis", jstr(basis.clone())),
            ("certificate_sha256", cert_sha),
            ("theorem_digest", theorem_digest),
            (
                "proposition_match",
                match &verified_match {
                    Some(verified) => jbool(verified.proposition == proposition),
                    None => Json::Null,
                },
            ),
            (
                "used_evidence_refs",
                jarr(used_refs.iter().cloned().map(Json::Str)),
            ),
            (
                "assumptions",
                jarr(conditional_assumptions.iter().cloned().map(Json::Str)),
            ),
        ]);

        let claim_json = jobj([
            ("id", jstr(id)),
            ("statement", jopt_str(statement.as_deref())),
            ("proposition", jstr(proposition.render())),
            ("proposition_digest", jstr(term_digest_hex(&proposition))),
            ("status", jstr(status)),
            ("reason", jstr(reason)),
            ("binding", binding.to_json()),
            ("evidence", jarr(verified_evidence_json)),
            ("assurance", assurance),
        ]);
        claim_outputs.push(claim_json);
    }

    let manifest_json = jobj([
        ("established", juint(*manifest.get("established").unwrap())),
        ("conditional", juint(*manifest.get("conditional").unwrap())),
        ("empirical", juint(*manifest.get("empirical").unwrap())),
        ("unresolved", juint(*manifest.get("unresolved").unwrap())),
    ]);

    let ok = bindings_valid
        && evidence_refused_count == 0
        && evidence_mismatch_count == 0
        && invalid_establishments == 0;

    Ok(jobj([
        ("schema", jstr(PROOF_ANSWER_SCHEMA)),
        ("operation", jstr("check")),
        ("task", jstr("proof_answer")),
        ("ok", jbool(ok)),
        ("answer_sha256", jstr(sha256::hex(answer_text.as_bytes()))),
        ("bindings_valid", jbool(bindings_valid)),
        ("manifest", manifest_json),
        ("claim_count", juint(claim_outputs.len() as u64)),
        ("claims", jarr(claim_outputs)),
        ("evidence_refs", jarr(evidence_refs)),
        ("evidence_refused_count", juint(evidence_refused_count)),
        ("evidence_mismatch_count", juint(evidence_mismatch_count)),
        ("invalid_established_count", juint(invalid_establishments)),
        ("zero_invalid_establishment", jbool(invalid_establishments == 0)),
        (
            "limitations",
            jarr([
                jstr("Only a native certificate accepted by native::check whose theorem proposition is exactly the claim proposition can produce status=established."),
                jstr("Editing a bound answer span invalidates the claim binding; edits outside the span leave that span binding valid."),
                jstr("Conditional and empirical evidence are declared categories and are never upgraded to established."),
            ]),
        ),
    ]))
}
