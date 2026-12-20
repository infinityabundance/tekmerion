//! Native Rust port of `dev/agent_workflow_demo.py` (T11.131.7e).
//!
//! The Python prototype is a client of the reference API: it imports no
//! internal module and runs the API as a subprocess. This port preserves that
//! client boundary and runs the native `tekmerion_api` Rust binary instead of
//! the Python API; no Python runtime is involved.

use crate::tools::dev_native_child::{repo_root, run_native_bin};
use crate::tools::py_json::{self, J};

const VARIANT_CLAIM: &str = "research/assessments/claims/variant-a-generalises.claim.json";
const X86_TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";

fn must(condition: bool, message: impl Into<String>) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn field<'a>(value: &'a J, key: &str) -> &'a J {
    value.get(key).unwrap_or(&J::Null)
}

fn bool_text(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn lower_bool(value: Option<bool>) -> &'static str {
    bool_text(value == Some(true))
}

fn string_list(value: &J) -> Option<Vec<String>> {
    let items = value.as_arr()?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(item.as_str()?.to_string());
    }
    Some(out)
}

fn call(repo: &std::path::Path, arguments: &[&str]) -> Result<(i32, J), String> {
    let args: Vec<String> = arguments.iter().map(|arg| (*arg).to_string()).collect();
    let (code, output) = run_native_bin("tekmerion_api", &args, Some(repo))?;
    let body = match py_json::parse(&output, py_json::ParseOptions::relaxed()) {
        Ok(body) => body,
        Err(error) => {
            return Err(format!(
                "the API did not return one JSON document for {:?}: {:?}",
                arguments, error
            ))
        }
    };
    if !matches!(body, J::Obj(_)) || body.get("schema").is_none() {
        return Err(format!(
            "the API response is not an envelope for {:?}",
            arguments
        ));
    }
    if output.contains("Traceback") {
        return Err(format!("the API leaked a traceback for {:?}", arguments));
    }
    Ok((code, body))
}

fn heading(step: &str, title: &str) {
    println!("\n[{step}] {title}");
}

fn run_inner(repo: &std::path::Path) -> Result<(), String> {
    println!("Tekmerion reference API — external-agent workflow");
    println!("repository: {}", repo.display());
    println!("client: dev/agent_workflow_demo.py (API subprocess only, no imports)");

    // 1. Discover capabilities.
    heading("1/6", "capabilities");
    let (code, body) = call(repo, &["capabilities"])?;
    must(code == 0, format!("capabilities exited {code}"))?;
    must(
        body.get("ok").and_then(J::as_bool) == Some(true)
            && body.get("status").and_then(J::as_str) == Some("ok"),
        "capabilities is not ok",
    )?;
    let result = field(&body, "result");
    let operations = field(result, "operations").as_arr().unwrap_or(&[]);
    let mut operation_names: Vec<String> = Vec::new();
    for row in operations {
        if let Some(name) = field(row, "name").as_str() {
            operation_names.push(name.to_string());
        }
    }
    must(
        operation_names.iter().any(|name| name == "claim.assess"),
        "claim.assess is not advertised",
    )?;
    must(
        operation_names.iter().any(|name| name == "failure.show"),
        "failure.show is not advertised",
    )?;
    let schemas = field(result, "schemas").as_arr().unwrap_or(&[]);
    let schemas_ready = schemas
        .iter()
        .filter(|row| field(row, "matches_canonical").as_bool() == Some(true))
        .count();
    println!(
        "    exit={} ok={} status={}",
        code,
        field(&body, "ok").py_str(),
        field(&body, "status").py_str()
    );
    println!(
        "    operations={} schemas_ready={}/{}",
        operation_names.len(),
        schemas_ready,
        schemas.len()
    );
    println!(
        "    authority={}",
        field(field(result, "authority"), "claim_assessment").py_str()
    );

    // 2. Inspect the x86 checked evidence.
    heading("2/6", &format!("evidence.status --task {X86_TASK}"));
    let (code, body) = call(repo, &["evidence.status", "--task", X86_TASK])?;
    must(code == 0, format!("evidence.status exited {code}"))?;
    let evidence = field(&body, "result");
    let coverage = field(evidence, "coverage");
    must(!coverage.is_null(), "the x86 task has no coverage row")?;
    must(
        field(coverage, "status").as_str() == Some("official_accepted"),
        "the x86 coverage row is not official_accepted",
    )?;
    let evidence_bundle = field(evidence, "evidence_bundle");
    must(
        !evidence_bundle.is_null()
            && field(evidence_bundle, "verdict_status").as_str() == Some("checked"),
        "the x86 evidence bundle is not checked",
    )?;
    let claims = field(evidence, "claims").as_arr().unwrap_or(&[]);
    let find_claim = |id: &str| -> Option<&J> {
        claims
            .iter()
            .find(|row| field(row, "id").as_str() == Some(id))
    };
    must(
        find_claim("x86-bignum-madd-checked").and_then(|row| field(row, "status").as_str())
            == Some("ESTABLISHED"),
        "the x86 checked claim is not ESTABLISHED",
    )?;
    must(
        find_claim("variant-a-generalises").and_then(|row| field(row, "status").as_str())
            == Some("UNRESOLVED"),
        "the variant-A claim is not reported UNRESOLVED",
    )?;
    println!(
        "    exit={} aggregate={}",
        code,
        field(evidence, "status").py_str()
    );
    println!("    coverage.status={}", field(coverage, "status").py_str());
    println!(
        "    evidence_bundle.verdict_status={} admitted={}",
        field(evidence_bundle, "verdict_status").py_str(),
        lower_bool(field(evidence_bundle, "admitted").as_bool())
    );
    println!(
        "    claim x86-bignum-madd-checked: {}",
        find_claim("x86-bignum-madd-checked")
            .map(|row| field(row, "status").py_str())
            .unwrap_or_else(|| "None".to_string())
    );
    println!(
        "    claim variant-a-generalises: {}",
        find_claim("variant-a-generalises")
            .map(|row| field(row, "status").py_str())
            .unwrap_or_else(|| "None".to_string())
    );
    println!(
        "    matching failure events={}",
        field(evidence, "failures")
            .as_arr()
            .map(|a| a.len())
            .unwrap_or(0)
    );

    // 3. Assess the variant-A generalisation claim.
    heading("3/6", &format!("claim.assess --claim {VARIANT_CLAIM}"));
    let (code, body) = call(repo, &["claim.assess", "--claim", VARIANT_CLAIM])?;
    must(
        code == 1,
        format!("the unresolved claim should exit 1, got {code}"),
    )?;
    must(
        body.get("ok").and_then(J::as_bool) == Some(true)
            && body.get("status").and_then(J::as_str) == Some("not-established"),
        "claim envelope is wrong",
    )?;
    let assessment = field(&body, "result");
    must(
        field(assessment, "status").as_str() == Some("UNRESOLVED"),
        "the variant-A claim is not UNRESOLVED",
    )?;
    let validated_roles = string_list(field(assessment, "validated_roles"));
    must(
        validated_roles.as_deref() == Some(&["variant_a_transfer".to_string()][..]),
        "the variant-A validated roles are not exactly the transfer role",
    )?;
    must(
        validated_roles
            .as_ref()
            .map(|roles| !roles.iter().any(|role| role == "variant_a_kernel_verdict"))
            .unwrap_or(true),
        "a missing kernel role was reported as validated",
    )?;
    let residual = field(assessment, "residual").as_arr().unwrap_or(&[]);
    let missing_ok = residual.iter().any(|row| {
        field(row, "class").as_str() == Some("MissingEvidence")
            && field(row, "role").as_str() == Some("variant_a_kernel_verdict")
            && field(row, "reason").as_str() == Some("no-checked-verdict")
    });
    must(missing_ok, "the missing kernel evidence is not typed")?;
    let required = field(field(assessment, "assessment"), "required")
        .as_arr()
        .unwrap_or(&[]);
    let supporting: Vec<&J> = required
        .iter()
        .filter(|row| field(row, "role").as_str() == Some("variant_a_transfer"))
        .collect();
    must(
        !supporting.is_empty()
            && string_list(field(supporting[0], "supported_transitions")).as_deref()
                == Some(&["transferred".to_string()][..]),
        "the transfer role wrongly supports generalises",
    )?;
    let promotion = field(assessment, "promotion");
    println!(
        "    exit={} ok={} api_status={}",
        code,
        field(&body, "ok").py_str(),
        field(&body, "status").py_str()
    );
    println!(
        "    assessment.status={}",
        field(assessment, "status").py_str()
    );
    println!(
        "    validated_roles={}",
        validated_roles.as_deref().unwrap_or(&[]).join(",")
    );
    println!("    missing evidence=variant_a_kernel_verdict reason=no-checked-verdict");
    println!(
        "    suggestions={} admitted={} checked={}",
        field(promotion, "suggestions_total").py_str(),
        field(promotion, "suggestions_admitted").py_str(),
        field(promotion, "suggestions_checked").py_str()
    );

    // 4. List the matching failure event.
    heading("4/6", "failure.list");
    let (code, body) = call(repo, &["failure.list"])?;
    must(code == 0, format!("failure.list exited {code}"))?;
    let events = field(field(&body, "result"), "events")
        .as_arr()
        .unwrap_or(&[]);
    let matching: Vec<&J> = events
        .iter()
        .filter(|row| {
            field(row, "outcome_type").as_str() == Some("backend_exception")
                && field(row, "obligation")
                    .as_str()
                    .map(|text| text.to_lowercase().contains("variant"))
                    .unwrap_or(false)
        })
        .collect();
    must(
        matching.len() == 1,
        format!(
            "expected exactly one variant-A failure event, got {}",
            matching.len()
        ),
    )?;
    let event = matching[0];
    must(
        field(event, "logical_invalidity").as_bool() == Some(false),
        "the failure was wrongly labelled a refutation",
    )?;
    println!("    exit={} events={}", code, events.len());
    println!(
        "    selected {} {} {} logical_invalidity={}",
        field(event, "id").py_str(),
        field(event, "outcome_type").py_str(),
        field(event, "epistemic_category").py_str(),
        lower_bool(field(event, "logical_invalidity").as_bool())
    );

    // 5. Read the event's next actions and residual.
    let event_id = field(event, "id").as_str().unwrap_or("");
    let short_id: String = event_id.chars().take(12).collect();
    heading("5/6", &format!("failure.show --id {short_id}"));
    let (code, body) = call(repo, &["failure.show", "--id", &short_id])?;
    must(code == 0, format!("failure.show exited {code}"))?;
    let shown = field(&body, "result");
    must(
        field(shown, "id").as_str() == Some(event_id),
        "failure.show resolved the wrong event",
    )?;
    must(
        field(
            field(field(shown, "event"), "epistemic"),
            "logical_invalidity",
        )
        .as_bool()
            == Some(false),
        "the shown event is wrongly a logical refutation",
    )?;
    must(
        field(
            field(field(shown, "event"), "observation"),
            "kernel_verdict",
        )
        .as_str()
            == Some("absent"),
        "the event does not record an absent kernel verdict",
    )?;
    let next_actions = field(shown, "next_actions").as_arr().unwrap_or(&[]);
    must(!next_actions.is_empty(), "the event has no next action")?;
    for action in next_actions {
        must(
            field(action, "label").as_str() == Some("suggestion"),
            "a next action is not labelled suggestion",
        )?;
        must(
            field(action, "admitted").as_bool() == Some(false),
            "a next action is admitted",
        )?;
        must(
            field(action, "checked").as_bool() == Some(false),
            "a next action is checked",
        )?;
    }
    let counts = field(shown, "counts");
    println!(
        "    exit={} diagnoses={} links={} negative={}",
        code,
        field(counts, "diagnoses").py_str(),
        field(counts, "links").py_str(),
        field(counts, "negative_knowledge").py_str()
    );
    println!(
        "    event.observation.kernel_verdict={}",
        field(
            field(field(shown, "event"), "observation"),
            "kernel_verdict"
        )
        .py_str()
    );
    for action in next_actions {
        println!(
            "    next-action [suggestion] {}",
            field(action, "action").py_str()
        );
    }

    // 6. Confirm no promotion occurred.
    heading("6/6", "promotion check");
    must(
        field(
            field(field(shown, "event"), "epistemic"),
            "logical_invalidity",
        )
        .as_bool()
            == Some(false),
        "the resolution was promoted to a refutation",
    )?;
    let suggestions = field(assessment, "suggestions").as_arr().unwrap_or(&[]);
    let promoted = suggestions.iter().any(|item| {
        field(item, "admitted").as_bool() == Some(true)
            || field(item, "checked").as_bool() == Some(true)
            || field(item, "is_evidence").as_bool() == Some(true)
    });
    must(!promoted, "a suggestion was promoted to evidence")?;
    must(
        field(promotion, "evidence_from_suggestions").as_bool() == Some(false),
        "the API reports evidence from suggestions",
    )?;
    println!("    assessment.status=UNRESOLVED (unchanged)");
    println!("    kernel-role-validated=false");
    println!(
        "    suggestions: admitted={} checked={} evidence_from_suggestions={}",
        field(promotion, "suggestions_admitted").py_str(),
        field(promotion, "suggestions_checked").py_str(),
        lower_bool(field(promotion, "evidence_from_suggestions").as_bool())
    );
    println!("\nRESULT: refusal state correctly reported; no suggestion was promoted.");
    Ok(())
}

pub fn run() -> i32 {
    let repo = repo_root();
    match run_inner(&repo) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("\nDEMO FAIL: {message}");
            1
        }
    }
}
