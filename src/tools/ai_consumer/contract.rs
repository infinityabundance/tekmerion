//! T11.129.9 — six-operation contract mapping and measured benchmark.
//!
//! Maps the T11.129 extensions onto reason/check/discover/generalize/retrieve/
//! inspect and measures actual latency against the aspirational targets on the
//! host. The benchmark is diagnostic only; timings are host- and profile-
//! dependent observations, not a proof of performance.

use std::collections::BTreeMap;
use std::time::Instant;

use super::*;
use crate::native::Value;

fn operation_entry(
    name: &str,
    description: &str,
    tasks: Vec<&str>,
    capabilities: Vec<&str>,
) -> Json {
    jobj([
        ("name", jstr(name)),
        ("description", jstr(description)),
        ("tasks", jarr(tasks.into_iter().map(|task| jstr(task)))),
        (
            "capabilities",
            jarr(capabilities.into_iter().map(|capability| jstr(capability))),
        ),
    ])
}

fn capability_entry(
    id: &str,
    title: &str,
    primary_operation: &str,
    primary_task: &str,
    operations: Vec<&str>,
    schema_path: &str,
) -> Json {
    jobj([
        ("id", jstr(id)),
        ("title", jstr(title)),
        ("primary_operation", jstr(primary_operation)),
        ("primary_task", jstr(primary_task)),
        (
            "operations",
            jarr(operations.into_iter().map(|operation| jstr(operation))),
        ),
        ("schema_path", jstr(schema_path)),
        ("implementation", jstr("native-rust")),
        ("verdict_authority", jstr("crate::native::check for established claims; all other levels are declared/heuristic")),
    ])
}

/// Six-operation integration contract document.
pub fn contract_document() -> CResult<Json> {
    let operations = vec![
        operation_entry(
            "reason",
            "Counterfactual worlds, checkpoints, strongest-available search, value-of-information planning and ambiguity discovery through explicit tasks.",
            vec![
                "counterfactual",
                "checkpoint",
                "strongest",
                "voi",
                "ambiguity",
                "context_compress",
                "contract",
            ],
            vec![
                "T11.129.2",
                "T11.129.3",
                "T11.129.5",
                "T11.129.6",
                "T11.129.7",
            ],
        ),
        operation_entry(
            "check",
            "Proof-carrying answer verification, incomplete-derivation checkpoints, multi-agent formal reconciliation and context operations.",
            vec![
                "proof_answer",
                "derivation",
                "checkpoint",
                "reconciliation",
                "context_compress",
                "context_retrieve",
                "contract",
            ],
            vec![
                "T11.129.1",
                "T11.129.3",
                "T11.129.4",
                "T11.129.8",
            ],
        ),
        operation_entry(
            "discover",
            "Semantic ambiguity discriminators/counterexamples, strongest certified nearby results and value-of-information ranking.",
            vec!["ambiguity", "counterexample", "strongest", "voi", "contract"],
            vec!["T11.129.5", "T11.129.6", "T11.129.7"],
        ),
        operation_entry(
            "generalize",
            "Compact lossless context checkpoints for external models and weaker/strongest certified conclusions.",
            vec!["context_compress", "strongest"],
            vec!["T11.129.4", "T11.129.5"],
        ),
        operation_entry(
            "retrieve",
            "Permission- and knowledge-policy-gated context checkpoint retrieval and declared known-fact lookup.",
            vec!["context_retrieve", "fact"],
            vec!["T11.129.4", "T11.129.9"],
        ),
        operation_entry(
            "inspect",
            "Inspect assurance manifests, checkpoint state, reconciliation results and this contract.",
            vec![
                "contract",
                "proof_answer",
                "checkpoint",
                "reconciliation",
            ],
            vec!["T11.129.1", "T11.129.8", "T11.129.9"],
        ),
    ];

    let capabilities = vec![
        capability_entry(
            "T11.129.1",
            "Proof-carrying answers",
            "check",
            "proof_answer",
            vec!["check", "inspect"],
            "schemas/tekmerion.ai-consumer-proof-answer.v1.json",
        ),
        capability_entry(
            "T11.129.2",
            "Certified counterfactual reasoning",
            "reason",
            "counterfactual",
            vec!["reason"],
            "schemas/tekmerion.ai-consumer-counterfactual.v1.json",
        ),
        capability_entry(
            "T11.129.3",
            "Verifiable reasoning checkpoints",
            "check",
            "derivation",
            vec!["check", "reason", "inspect"],
            "schemas/tekmerion.ai-consumer-checkpoint.v1.json",
        ),
        capability_entry(
            "T11.129.4",
            "Mathematical context compression",
            "generalize",
            "context_compress",
            vec!["generalize", "retrieve", "check", "reason"],
            "schemas/tekmerion.ai-consumer-context-checkpoint.v1.json",
        ),
        capability_entry(
            "T11.129.5",
            "Strongest certified answer available",
            "discover",
            "strongest",
            vec!["discover", "reason", "generalize"],
            "schemas/tekmerion.ai-consumer-strongest.v1.json",
        ),
        capability_entry(
            "T11.129.6",
            "Semantic ambiguity resolution",
            "discover",
            "ambiguity",
            vec!["discover", "reason"],
            "schemas/tekmerion.ai-consumer-ambiguity.v1.json",
        ),
        capability_entry(
            "T11.129.7",
            "Mathematical value-of-information query planning",
            "reason",
            "voi",
            vec!["reason", "discover"],
            "schemas/tekmerion.ai-consumer-voi.v1.json",
        ),
        capability_entry(
            "T11.129.8",
            "Multi-agent mathematical reconciliation",
            "check",
            "reconciliation",
            vec!["check", "reason", "inspect"],
            "schemas/tekmerion.ai-consumer-reconciliation.v1.json",
        ),
        capability_entry(
            "T11.129.9",
            "Six-operation contract integration and latency targets",
            "inspect",
            "contract",
            vec!["inspect", "retrieve", "benchmark"],
            "schemas/tekmerion.ai-consumer-contract.v1.json",
        ),
    ];

    let schema_paths = [
        "schemas/tekmerion.ai-consumer-ambiguity.v1.json",
        "schemas/tekmerion.ai-consumer-benchmark.v1.json",
        "schemas/tekmerion.ai-consumer-checkpoint.v1.json",
        "schemas/tekmerion.ai-consumer-context-checkpoint.v1.json",
        "schemas/tekmerion.ai-consumer-context-retrieval.v1.json",
        "schemas/tekmerion.ai-consumer-contract.v1.json",
        "schemas/tekmerion.ai-consumer-counterfactual.v1.json",
        "schemas/tekmerion.ai-consumer-fact-retrieval.v1.json",
        "schemas/tekmerion.ai-consumer-proof-answer.v1.json",
        "schemas/tekmerion.ai-consumer-reconciliation.v1.json",
        "schemas/tekmerion.ai-consumer-strongest.v1.json",
        "schemas/tekmerion.ai-consumer-voi.v1.json",
    ];

    let targets = vec![
        jobj([
            ("target_id", jstr("retrieve_known_fact")),
            ("metric", jstr("ms")),
            ("target", jnum(50.0)),
            ("operation", jstr("retrieve")),
            ("task", jstr("fact")),
        ]),
        jobj([
            ("target_id", jstr("cached_evidence_applicability")),
            ("metric", jstr("ms")),
            ("target", jnum(50.0)),
            ("operation", jstr("check")),
            ("task", jstr("proof_answer")),
        ]),
        jobj([
            ("target_id", jstr("simple_exact_arithmetic_verification")),
            ("metric", jstr("ms")),
            ("target", jnum(100.0)),
            ("operation", jstr("check")),
            ("task", jstr("arithmetic_eval")),
        ]),
        jobj([
            ("target_id", jstr("small_derivation")),
            ("metric", jstr("ms")),
            ("target", jnum(500.0)),
            ("operation", jstr("check")),
            ("task", jstr("derivation")),
        ]),
        jobj([
            ("target_id", jstr("common_counterexample")),
            ("metric", jstr("ms")),
            ("target", jnum(1000.0)),
            ("operation", jstr("discover")),
            ("task", jstr("counterexample")),
        ]),
        jobj([
            ("target_id", jstr("context_checkpoint_retrieval")),
            ("metric", jstr("ms")),
            ("target", jnum(100.0)),
            ("operation", jstr("retrieve")),
            ("task", jstr("context_retrieve")),
        ]),
        jobj([
            ("target_id", jstr("default_compact_response")),
            ("metric", jstr("tokens_estimate")),
            ("target", jnum(500.0)),
            ("operation", jstr("check")),
            ("task", jstr("proof_answer")),
            ("token_estimator", jstr("ceil(utf8_bytes/4) heuristic")),
        ]),
        jobj([
            ("target_id", jstr("zero_invalid_proof_acceptance")),
            ("metric", jstr("invalid_accepted")),
            ("target", jnum(0.0)),
            ("operation", jstr("check")),
            ("task", jstr("proof_answer")),
        ]),
    ];

    Ok(jobj([
        ("schema", jstr(CONTRACT_SCHEMA)),
        ("operation", jstr("inspect")),
        ("task", jstr("contract")),
        ("ok", jbool(true)),
        ("operations", jarr(operations)),
        ("capabilities", jarr(capabilities)),
        (
            "schemas",
            jarr(schema_paths.iter().map(|path| jstr(*path))),
        ),
        ("latency_targets", jarr(targets)),
        (
            "integration_point",
            jobj([
                (
                    "binary",
                    jstr("src/bin/ai_consumer.rs (subcommands: reason, check, discover, generalize, retrieve, inspect, benchmark, contract)"),
                ),
                (
                    "library",
                    jstr("src/tools/ai_consumer.rs and src/tools/ai_consumer/*; entry points dispatch(), contract::contract_document(), contract::run_benchmark()"),
                ),
                (
                    "existing_command_tables_modified",
                    jbool(false),
                ),
                (
                    "note",
                    jstr("Existing tekmerion/tekmerion_api command tables and snapshots are left unchanged; the six-operation adapter is a separate native binary/library contract. Additive integration can call tools::ai_consumer::dispatch without modifying existing CLI tables."),
                ),
            ]),
        ),
        (
            "authority",
            jobj([
                ("implementation", jstr("native-rust")),
                ("python_invoked", jbool(false)),
                ("network_used", jbool(false)),
                ("nondeterministic_fields_in_capability_results", jbool(false)),
                (
                    "benchmark_timing_note",
                    jstr("Benchmark timings are host- and build-profile-dependent observations recorded in the benchmark report; they are not mathematical claims."),
                ),
            ]),
        ),
        (
            "limitations",
            jarr(common_limitations().into_iter().map(Json::Str)),
        ),
    ]))
}

fn refl_certificate_text(term: &str) -> String {
    format!(
        "tekmerion-native-cert v1\ntheorem 0\nstep 0 refl - {}\nend\n",
        term
    )
}

fn elapsed_ms(start: Instant) -> f64 {
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    (ms * 1000.0).round() / 1000.0
}

fn target_entry_ms(id: &str, target: f64, measured: f64, method: &str) -> Json {
    jobj([
        ("target_id", jstr(id)),
        ("metric", jstr("ms")),
        ("target", jnum(target)),
        ("measured", jnum(measured)),
        ("met", jbool(measured <= target)),
        ("method", jstr(method)),
    ])
}

fn target_entry_count(id: &str, metric: &str, target: f64, measured: f64, method: &str) -> Json {
    jobj([
        ("target_id", jstr(id)),
        ("metric", jstr(metric)),
        ("target", jnum(target)),
        ("measured", jnum(measured)),
        ("met", jbool(measured <= target)),
        ("method", jstr(method)),
    ])
}

/// Run the actual measured benchmark for the T11.129.9 targets. Every value is
/// observed by executing the native capability path on this host.
pub fn run_benchmark() -> CResult<Json> {
    let mut measurements = BTreeMap::new();

    // 1. Retrieve known fact: declared catalog lookup.
    let mut catalog = Vec::new();
    for index in 0..128 {
        catalog.push(jobj([
            ("id", jstr(format!("fact-{index}"))),
            (
                "proposition",
                jstr(format!("(eq bv8 (var bv8 x) (var bv8 x))")),
            ),
            ("status", jstr("declared_fact")),
        ]));
    }
    let fact_request = jobj([("id", jstr("fact-100")), ("catalog", jarr(catalog))]);
    let start = Instant::now();
    let fact_result = context::retrieve_fact(&fact_request)?;
    let retrieve_ms = elapsed_ms(start);
    let fact_found = fact_result
        .get("found")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    measurements.insert("retrieve_known_fact_ms".to_string(), jnum(retrieve_ms));
    measurements.insert("retrieve_known_fact_found".to_string(), jbool(fact_found));

    // 2. Cached evidence applicability.
    let term_text = "(eq bv8 (var bv8 x) (var bv8 x))";
    let term = parse_proposition_field(&jobj([("p", jstr(term_text))]), "p")?;
    let cert_text = refl_certificate_text(term_text);
    let mut cache = EvidenceCache::new();
    cache
        .verify_text(&cert_text)
        .map_err(|reason| ConsumerError::new("benchmark-warmup-failed", reason))?;
    let start = Instant::now();
    let applicable = cache.apply_proposition(&term);
    let cached_ms = elapsed_ms(start);
    measurements.insert(
        "cached_evidence_applicability_ms".to_string(),
        jnum(cached_ms),
    );
    measurements.insert(
        "cached_evidence_applicability_hit".to_string(),
        jbool(applicable.is_some()),
    );

    // 3. Simple exact arithmetic verification via native Term::eval.
    let arithmetic_term =
        parse_term_str("(eq bv8 (add bv8 (const bv8 2) (const bv8 3)) (const bv8 5))")?;
    let env: BTreeMap<String, u64> = BTreeMap::new();
    let start = Instant::now();
    let value = arithmetic_term
        .eval(&env)
        .map_err(|error| ConsumerError::new("benchmark-arithmetic-failed", error.to_string()))?;
    let arithmetic_ms = elapsed_ms(start);
    let arithmetic_ok = matches!(value, Value::Bool(true));
    measurements.insert(
        "simple_exact_arithmetic_verification_ms".to_string(),
        jnum(arithmetic_ms),
    );
    measurements.insert(
        "simple_exact_arithmetic_result".to_string(),
        jbool(arithmetic_ok),
    );

    // 4. Small derivation checkpoint check.
    let derivation_request = jobj([(
        "derivations",
        jarr([jobj([
            ("id", jstr("bench-small")),
            ("assumptions", jarr(std::iter::empty::<Json>())),
            ("root", jstr("s3")),
            (
                "steps",
                jarr([
                    jobj([
                        ("id", jstr("s1")),
                        ("rule", jstr("refl")),
                        ("premises", jarr(std::iter::empty::<Json>())),
                        ("conclusion", jstr(term_text)),
                    ]),
                    jobj([
                        ("id", jstr("s2")),
                        ("rule", jstr("sym")),
                        ("premises", jarr([jstr("s1")])),
                        ("conclusion", jstr(term_text)),
                    ]),
                    jobj([
                        ("id", jstr("s3")),
                        ("rule", jstr("trans")),
                        ("premises", jarr([jstr("s1"), jstr("s2")])),
                        ("conclusion", jstr(term_text)),
                    ]),
                ]),
            ),
        ])]),
    )]);
    let start = Instant::now();
    let derivation_result = checkpoint::check_checkpoints(&derivation_request)?;
    let derivation_ms = elapsed_ms(start);
    let derivation_usable = derivation_result
        .get("derivations")
        .and_then(Json::as_array)
        .and_then(|items| items.first())
        .and_then(|item| item.get("usable"))
        .and_then(Json::as_bool)
        .unwrap_or(false);
    measurements.insert("small_derivation_ms".to_string(), jnum(derivation_ms));
    measurements.insert(
        "small_derivation_usable".to_string(),
        jbool(derivation_usable),
    );

    // 5. Common counterexample / discriminating-input search (-7 divided by 3).
    let ambiguity_request = jobj([
        ("requirement", jstr("Compute -7 divided by 3")),
        ("preset", jstr("integer_division")),
        ("inputs", jarr([jarr([jint(-7), jint(3)])])),
    ]);
    let start = Instant::now();
    let ambiguity_result = ambiguity::resolve(&ambiguity_request)?;
    let counterexample_ms = elapsed_ms(start);
    let counterexample_found = ambiguity_result
        .get("smallest_question")
        .map(|value| !value.is_null())
        .unwrap_or(false);
    measurements.insert(
        "common_counterexample_ms".to_string(),
        jnum(counterexample_ms),
    );
    measurements.insert(
        "common_counterexample_found".to_string(),
        jbool(counterexample_found),
    );

    // 6. Context checkpoint compression and retrieval latency.
    let declared_state = jobj([
        (
            "verified_theorem_refs",
            jarr([jobj([
                ("id", jstr("thm:refl-x")),
                ("proposition", jstr(term_text)),
                ("theorem_digest", jstr(term_digest_hex(&term))),
                ("evidence_ref", jstr("inline#refl-x")),
                ("status", jstr("established")),
            ])]),
        ),
        ("dependency_frontier", jarr([jstr("thm:refl-x")])),
        (
            "open_obligations",
            jarr([jobj([
                ("id", jstr("ob:next")),
                ("goal", jstr(term_text)),
                ("prerequisites", jarr(std::iter::empty::<Json>())),
            ])]),
        ),
        (
            "assumptions",
            jarr([jobj([("name", jstr("A")), ("value", jstr("declared"))])]),
        ),
    ]);
    let full_context = "Full proof context and redundant narrative. ".repeat(400);
    let compress_request = jobj([
        ("declared_state", declared_state.clone()),
        ("full_context", jstr(full_context)),
        (
            "knowledge_policy",
            jobj([
                ("mode", jstr("production")),
                ("allow_cross_conversation", jbool(true)),
                ("allow_cross_model", jbool(true)),
                ("allow_cross_agent", jbool(true)),
            ]),
        ),
        (
            "origin",
            jobj([
                ("model", jstr("model-a")),
                ("agent", jstr("agent-a")),
                ("conversation_id", jstr("conv-a")),
            ]),
        ),
    ]);
    let start = Instant::now();
    let compress_result = context::compress_context(&compress_request)?;
    let compress_ms = elapsed_ms(start);
    let checkpoint = compress_result
        .get("checkpoint")
        .cloned()
        .ok_or_else(|| ConsumerError::new("benchmark-compress-failed", "missing checkpoint"))?;
    let retrieval_request = jobj([
        ("checkpoint", checkpoint),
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
    let start = Instant::now();
    let retrieval_result = context::retrieve_context(&retrieval_request)?;
    let retrieval_ms = elapsed_ms(start);
    let retrieval_ok = retrieval_result
        .get("ok")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let retrieval_lossless = retrieval_result
        .get("lossless")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let bytes_saved = compress_result
        .get("compression_metrics")
        .and_then(|m| m.get("bytes_saved"))
        .and_then(Json::as_i64)
        .unwrap_or(0);
    measurements.insert(
        "context_checkpoint_compress_ms".to_string(),
        jnum(compress_ms),
    );
    measurements.insert(
        "context_checkpoint_retrieval_ms".to_string(),
        jnum(retrieval_ms),
    );
    measurements.insert(
        "context_checkpoint_retrieval_ok".to_string(),
        jbool(retrieval_ok),
    );
    measurements.insert(
        "context_checkpoint_retrieval_lossless".to_string(),
        jbool(retrieval_lossless),
    );
    measurements.insert("context_bytes_saved".to_string(), jint(bytes_saved));

    // 7. Default compact response token estimate.
    let valid_answer_text = format!("Claim: {} is true.", term_text);
    let span_start = valid_answer_text.find(term_text).unwrap_or(0) as u64;
    let span_end = span_start + term_text.len() as u64;
    let valid_claim = jobj([
        ("id", jstr("c-valid")),
        ("statement", jstr("x equals x")),
        ("proposition", jstr(term_text)),
        (
            "span",
            jobj([
                ("start", juint(span_start)),
                ("end", juint(span_end)),
                ("sha256", jstr(sha256::hex(term_text.as_bytes()))),
            ]),
        ),
        (
            "evidence",
            jarr([jobj([
                ("ref", jstr("ev-valid")),
                ("kind", jstr("native_certificate")),
                ("certificate", jstr(cert_text.clone())),
            ])]),
        ),
    ]);
    let valid_answer_request = jobj([
        ("answer_text", jstr(valid_answer_text.clone())),
        ("claims", jarr([valid_claim])),
    ]);
    let valid_answer_result = proof_answer::check_answer(&valid_answer_request)?;
    let valid_established = valid_answer_result
        .get("manifest")
        .and_then(|m| m.get("established"))
        .and_then(Json::as_u64)
        .unwrap_or(0);
    let compact = compact_default_response(&valid_answer_result);
    let compact_text = canonical_json(&compact);
    let compact_tokens = token_estimate(&compact_text);
    measurements.insert(
        "default_compact_response_bytes".to_string(),
        juint(compact_text.len() as u64),
    );
    measurements.insert(
        "default_compact_response_tokens_estimate".to_string(),
        juint(compact_tokens as u64),
    );
    measurements.insert(
        "valid_control_established_claims".to_string(),
        juint(valid_established),
    );

    // 8. Zero invalid proof acceptance: forged / mismatched / refused cases.
    let invalid_cases: Vec<(&str, Json)> = vec![
        (
            "malformed-refl-certificate",
            jobj([
                ("ref", jstr("bad1")),
                ("kind", jstr("native_certificate")),
                (
                    "certificate",
                    jstr(refl_certificate_text("(eq bv8 (var bv8 x) (var bv8 y))")),
                ),
            ]),
        ),
        (
            "digest-mismatch",
            jobj([
                ("ref", jstr("bad2")),
                ("kind", jstr("native_certificate")),
                ("certificate", jstr(cert_text.clone())),
                ("sha256", jstr("0".repeat(64))),
            ]),
        ),
        (
            "proposition-mismatch-valid-cert",
            jobj([
                ("ref", jstr("bad3")),
                ("kind", jstr("native_certificate")),
                (
                    "certificate",
                    jstr(refl_certificate_text("(eq bv8 (var bv8 y) (var bv8 y))")),
                ),
            ]),
        ),
        (
            "protected-path",
            jobj([
                ("ref", jstr("bad4")),
                ("kind", jstr("native_certificate")),
                ("certificate_path", jstr(".bench/ml_files/forged.cert")),
            ]),
        ),
        (
            "missing-evidence",
            jobj([
                ("ref", jstr("bad5")),
                ("kind", jstr("prose")),
                ("detail", jstr("unsupported claim")),
            ]),
        ),
    ];
    let mut invalid_accepted: u64 = 0;
    let mut invalid_cases_run: u64 = 0;
    for (label, evidence) in &invalid_cases {
        invalid_cases_run += 1;
        let claim = jobj([
            ("id", jstr(format!("invalid-{label}"))),
            ("statement", jstr("invalid claim")),
            ("proposition", jstr(term_text)),
            (
                "span",
                jobj([
                    ("start", juint(span_start)),
                    ("end", juint(span_end)),
                    ("sha256", jstr(sha256::hex(term_text.as_bytes()))),
                ]),
            ),
            ("evidence", jarr([evidence.clone()])),
        ]);
        let answer = jobj([
            ("answer_text", jstr(valid_answer_text.clone())),
            ("claims", jarr([claim])),
        ]);
        let result = proof_answer::check_answer(&answer)?;
        let established = result
            .get("manifest")
            .and_then(|m| m.get("established"))
            .and_then(Json::as_u64)
            .unwrap_or(0);
        invalid_accepted += established;
    }
    measurements.insert(
        "zero_invalid_proof_acceptance_cases".to_string(),
        juint(invalid_cases_run),
    );
    measurements.insert(
        "zero_invalid_proof_acceptance_accepted".to_string(),
        juint(invalid_accepted),
    );

    let targets = vec![
        target_entry_ms(
            "retrieve_known_fact",
            50.0,
            retrieve_ms,
            "declared catalog lookup through retrieve_fact",
        ),
        target_entry_ms(
            "cached_evidence_applicability",
            50.0,
            cached_ms,
            "content-addressed EvidenceCache::apply_proposition after one native verification",
        ),
        target_entry_ms(
            "simple_exact_arithmetic_verification",
            100.0,
            arithmetic_ms,
            "native Term::eval on closed bv8 equality 2+3=5; evaluator verdict, not a proof object",
        ),
        target_entry_ms(
            "small_derivation",
            500.0,
            derivation_ms,
            "checkpoint::check_checkpoints on 3-step refl/sym/trans derivation; native::check accepted",
        ),
        target_entry_ms(
            "common_counterexample",
            1000.0,
            counterexample_ms,
            "ambiguity::resolve discriminating input (-7,3) for integer division",
        ),
        target_entry_ms(
            "context_checkpoint_retrieval",
            100.0,
            retrieval_ms,
            "context::retrieve_context decompression/digest/policy check",
        ),
        target_entry_count(
            "default_compact_response",
            "tokens_estimate",
            500.0,
            compact_tokens as f64,
            "compact_default_response encoded bytes; ceil(bytes/4) heuristic",
        ),
        target_entry_count(
            "zero_invalid_proof_acceptance",
            "invalid_accepted",
            0.0,
            invalid_accepted as f64,
            "5 forged/mismatched/refused/missing evidence cases through proof_answer::check_answer",
        ),
    ];

    let all_targets_met = targets
        .iter()
        .all(|target| target.get("met").and_then(Json::as_bool).unwrap_or(false));

    Ok(jobj([
        ("schema", jstr(BENCHMARK_SCHEMA)),
        ("operation", jstr("benchmark")),
        ("task", jstr("benchmark")),
        ("ok", jbool(true)),
        ("all_targets_met", jbool(all_targets_met)),
        (
            "environment",
            jobj([
                (
                    "profile_label",
                    jstr("debug/test build with CARGO_PROFILE_*_DEBUG=0 settings requested by the task; wall-clock timings are host-dependent observations"),
                ),
                ("os", jstr(std::env::consts::OS)),
                ("arch", jstr(std::env::consts::ARCH)),
                ("network_used", jbool(false)),
                ("python_invoked", jbool(false)),
                (
                    "timing_note",
                    jstr("measured with std::time::Instant; values are diagnostic observations, not formal performance guarantees"),
                ),
            ]),
        ),
        ("targets", jarr(targets)),
        (
            "measurements",
            Json::Obj(measurements),
        ),
        (
            "limitations",
            jarr([
                jstr("Latency measurements are single-run host observations and may vary between runs and profiles."),
                jstr("Token counts are deterministic ceil(utf8_bytes/4) estimates, not model tokenizer counts."),
                jstr("Simple exact arithmetic verification measures native Term::eval; it is not a certificate-backed proof claim."),
                jstr("Benchmark does not modify existing tekmerion/tekmerion_api command tables or snapshots."),
            ]),
        ),
    ]))
}
