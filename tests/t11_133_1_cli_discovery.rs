//! T11.133.1–.2 acceptance tests: frontier self-discovery, schema
//! introspection, deterministic search, machine-readable help, contextual
//! completion, unified command surface (check/completions/status/inspect/diff)
//! and fail-closed target resolution. Native Rust only; no Python invoked.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::cli_discovery::{resolve_unique_target, ResolutionError, ResolvedTarget};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_tekmerion")
}

fn temp_dir(label: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-133-{label}-{}-{}-{}",
        std::process::id(),
        tekmerion::tools::proc::now_unix_ms(),
        serial
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(args);
    for (key, value) in env {
        command.env(key, value);
    }
    let output = command.output().expect("run tekmerion");
    Output {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes()).unwrap_or_else(|error| {
        panic!("expected JSON: {error}\n{text}");
    })
}

fn validate_schema(relative: &str, value: &Json) {
    let path = repo_root().join(relative);
    schema_validate::validate_file(&path, value)
        .unwrap_or_else(|errors| panic!("{relative} validation failed: {errors:?}"));
}

fn string_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

#[test]
fn t11_133_1_capabilities_manifest_is_complete_versioned_and_schema_valid() {
    let capabilities = run(&["capabilities", "--format", "json"], &[]);
    assert_eq!(capabilities.code, 0, "stderr: {}", capabilities.stderr);
    let doc = parse_json(&capabilities.stdout);
    validate_schema("schemas/tekmerion.capabilities-result.v1.json", &doc);
    validate_schema("schemas/tekmerion.capabilities-cli.v1.json", &doc);

    // Existing T11.130 keys remain stable.
    for key in [
        "api_version",
        "operations",
        "error_codes",
        "exit_codes",
        "authority",
        "schemas",
        "trust_boundary",
    ] {
        assert!(doc.get(key).is_some(), "missing stable key {key}");
    }
    // Additive integration-manifest sections.
    for key in [
        "interface",
        "domains",
        "architectures",
        "construction_methods",
        "verification_methods",
        "resource_limits",
        "guarantees",
        "limitations",
        "recovery",
        "next_actions",
        "resolution_policy",
        "internal_commands",
    ] {
        assert!(doc.get(key).is_some(), "missing manifest section {key}");
    }
    assert_eq!(string_field(&doc, "api_version"), Some("1.3.0+rust-cli"));
    assert_eq!(
        doc.get("interface")
            .and_then(|i| i.get("manifest_version"))
            .and_then(Json::as_str),
        Some("tekmerion.capabilities-cli/1")
    );
    assert_eq!(
        doc.get("interface")
            .and_then(|i| i.get("compatibility"))
            .and_then(|c| c.get("breaking_changes"))
            .and_then(Json::as_bool),
        Some(false)
    );

    // Authority keys stay truthful.
    let authority = doc.get("authority").expect("authority");
    assert_eq!(
        string_field(authority, "implementation"),
        Some("native-rust")
    );
    assert_eq!(bool_field(authority, "python_invoked"), Some(false));
    assert_eq!(bool_field(authority, "network"), Some(false));
    assert_eq!(
        bool_field(authority, "presentation_cannot_change_verdict"),
        None
    );
    assert_eq!(
        doc.get("trust_boundary")
            .and_then(|t| t.get("presentation_cannot_change_verdict"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        string_field(authority, "capabilities_schema"),
        Some("tekmerion.capabilities-cli/1")
    );
    assert_eq!(
        string_field(authority, "capabilities_schema_path"),
        Some("schemas/tekmerion.capabilities-cli.v1.json")
    );
    assert_eq!(
        authority
            .get("porting_blockers")
            .and_then(Json::as_array)
            .map(|items| items.len()),
        Some(0)
    );

    // Schema inventory has paths, presence and canonical status.
    let schemas = doc
        .get("schemas")
        .and_then(Json::as_array)
        .expect("schemas array");
    assert!(schemas
        .iter()
        .any(|item| string_field(item, "id") == Some("tekmerion.capabilities-cli/1")));
    for item in schemas {
        assert_eq!(bool_field(item, "present"), Some(true), "{item:?}");
        assert_eq!(
            bool_field(item, "matches_canonical"),
            Some(true),
            "{item:?}"
        );
        let path = string_field(item, "path").expect("schema path");
        assert!(repo_root().join(path).is_file(), "missing schema {path}");
        assert!(string_field(item, "role").is_some());
    }

    // Real committed mathematical data (coverage 898/279/619, families 47, ops 89).
    let domains = doc.get("domains").expect("domains");
    assert_eq!(
        domains
            .get("coverage_ledger")
            .and_then(|c| c.get("total"))
            .and_then(Json::as_u64),
        Some(898)
    );
    assert_eq!(
        domains
            .get("coverage_ledger")
            .and_then(|c| c.get("official_accepted"))
            .and_then(Json::as_u64),
        Some(279)
    );
    assert_eq!(
        domains
            .get("mathematical_domains")
            .and_then(|m| m.get("families_count"))
            .and_then(Json::as_u64),
        Some(47)
    );
    assert_eq!(
        domains
            .get("operations")
            .and_then(|o| o.get("count"))
            .and_then(Json::as_u64),
        Some(89)
    );
    let architectures = doc.get("architectures").expect("architectures");
    let arch_items = architectures
        .get("items")
        .and_then(Json::as_array)
        .expect("architecture items");
    let arm = arch_items
        .iter()
        .find(|item| string_field(item, "arch") == Some("arm"))
        .expect("arm");
    let x86 = arch_items
        .iter()
        .find(|item| string_field(item, "arch") == Some("x86"))
        .expect("x86");
    assert_eq!(u64_field(arm, "tasks"), Some(463));
    assert_eq!(u64_field(x86, "tasks"), Some(435));
    assert_eq!(
        string_field(arm, "instruction_semantics_availability"),
        Some("unknown-in-cli")
    );
    assert_eq!(
        architectures
            .get("instruction_semantics")
            .and_then(|s| s.get("bundled_in_cli"))
            .and_then(Json::as_bool),
        Some(false)
    );
    assert_eq!(
        architectures
            .get("instruction_semantics")
            .and_then(|s| s.get("present_by_arch"))
            .and_then(|p| p.get("arm"))
            .map(Json::is_null),
        Some(true)
    );

    // Verification methods / limits / recovery / next actions / helpers are real.
    let claims = doc
        .get("verification_methods")
        .and_then(|v| v.get("claim"))
        .expect("claim verification method");
    assert_eq!(
        claims
            .get("kinds_full")
            .and_then(Json::as_array)
            .map(|items| items.len()),
        Some(7)
    );
    assert_eq!(
        claims
            .get("kinds_porting_blocked")
            .and_then(Json::as_array)
            .map(|items| items.len()),
        Some(0)
    );
    assert_eq!(
        doc.get("resolution_policy")
            .and_then(|p| p.get("ambiguous_behaviour"))
            .and_then(Json::as_str),
        Some("fail-closed")
    );
    assert!(doc
        .get("internal_commands")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|item| string_field(item, "name") == Some("__complete")));
    let error_classes = doc
        .get("recovery")
        .and_then(|r| r.get("error_classes"))
        .expect("recovery error classes");
    assert_eq!(
        error_classes
            .get("not-found")
            .and_then(|e| e.get("exit_code"))
            .and_then(Json::as_u64),
        Some(3)
    );
    assert!(!doc
        .get("next_actions")
        .and_then(Json::as_array)
        .unwrap()
        .is_empty());
    assert!(!doc
        .get("limitations")
        .and_then(Json::as_array)
        .unwrap()
        .is_empty());
    assert!(!doc
        .get("guarantees")
        .and_then(Json::as_array)
        .unwrap()
        .is_empty());

    // `--json` alias and deterministic output.
    let alias = run(&["capabilities", "--json"], &[]);
    assert_eq!(alias.code, 0);
    assert_eq!(alias.stdout, capabilities.stdout);
    let second = run(&["capabilities", "--format", "json"], &[]);
    assert_eq!(second.stdout, capabilities.stdout);
}

#[test]
fn t11_133_1_schema_command_lists_shows_and_refuses_unknown() {
    let list = run(&["schema", "--format", "json"], &[]);
    assert_eq!(list.code, 0, "stderr: {}", list.stderr);
    let doc = parse_json(&list.stdout);
    assert_eq!(
        string_field(&doc, "schema"),
        Some("tekmerion.schema-list/1")
    );
    let items = doc
        .get("schemas")
        .and_then(Json::as_array)
        .expect("schemas");
    assert!(
        items.len() >= 22,
        "expected committed schemas, got {}",
        items.len()
    );
    let mut filenames: Vec<&str> = items
        .iter()
        .filter_map(|item| string_field(item, "filename"))
        .collect();
    let sorted = {
        let mut copy = filenames.clone();
        copy.sort();
        copy
    };
    assert_eq!(filenames, sorted, "schema list must be sorted");
    filenames.dedup();
    for item in items {
        let valid = bool_field(item, "valid_json").expect("valid_json field");
        if !valid {
            assert!(
                string_field(item, "parse_error").is_some_and(|e| !e.is_empty()),
                "invalid schema entry must report parse_error: {item:?}"
            );
        }
    }
    let capabilities_entry = items
        .iter()
        .find(|item| string_field(item, "filename") == Some("tekmerion.capabilities-cli.v1.json"))
        .expect("capabilities-cli schema listed");
    assert_eq!(
        string_field(capabilities_entry, "id"),
        Some("tekmerion.capabilities-cli/1")
    );
    assert_eq!(bool_field(capabilities_entry, "valid_json"), Some(true));

    let json_alias = run(&["schema", "--json"], &[]);
    assert_eq!(json_alias.code, 0);
    assert_eq!(parse_json(&json_alias.stdout), doc);

    let human = run(&["schema"], &[]);
    assert_eq!(human.code, 0);
    assert!(human.stdout.contains("tekmerion.capabilities-cli.v1.json"));

    // Show by filename, by $id and via --schema.
    let by_filename = run(&["schema", "tekmerion.capabilities-cli.v1.json"], &[]);
    assert_eq!(by_filename.code, 0, "stderr: {}", by_filename.stderr);
    let schema_doc = parse_json(&by_filename.stdout);
    assert_eq!(
        string_field(&schema_doc, "$id"),
        Some("tekmerion.capabilities-cli/1")
    );
    let by_id = run(&["schema", "tekmerion.capabilities-cli/1"], &[]);
    assert_eq!(by_id.code, 0);
    assert_eq!(parse_json(&by_id.stdout), schema_doc);
    let via_flag = run(
        &[
            "schema",
            "--schema",
            "tekmerion.capabilities-cli/1",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(via_flag.code, 0);
    assert_eq!(parse_json(&via_flag.stdout), schema_doc);
    let doctor = run(&["schema", "tekmerion.doctor/1"], &[]);
    assert_eq!(doctor.code, 0);
    assert_eq!(
        string_field(&parse_json(&doctor.stdout), "$id"),
        Some("tekmerion.doctor/1")
    );

    // Unknown schema fails closed with stable not-found (exit 3).
    let unknown = run(
        &["schema", "definitely.not.a/schema", "--format", "json"],
        &[],
    );
    assert_eq!(unknown.code, 3);
    let err = parse_json(&unknown.stdout);
    assert_eq!(string_field(&err, "code"), Some("not-found"));
    assert_eq!(u64_field(&err, "exit_code"), Some(3));
    let traversal = run(&["schema", "../Cargo.toml", "--format", "json"], &[]);
    assert_eq!(traversal.code, 3);
    assert_eq!(
        string_field(&parse_json(&traversal.stdout), "code"),
        Some("not-found")
    );
}

#[test]
fn t11_133_1_help_json_is_machine_readable_for_commands_and_aliases() {
    let verify = run(&["help", "verify", "--json"], &[]);
    assert_eq!(verify.code, 0, "stderr: {}", verify.stderr);
    let doc = parse_json(&verify.stdout);
    assert_eq!(string_field(&doc, "schema"), Some("tekmerion.help/1"));
    assert_eq!(string_field(&doc, "command"), Some("verify"));
    assert!(string_field(&doc, "summary").is_some_and(|s| !s.is_empty()));
    assert!(string_field(&doc, "usage").is_some_and(|u| u.starts_with("tekmerion verify")));
    assert!(!doc
        .get("arguments")
        .and_then(Json::as_array)
        .unwrap()
        .is_empty());
    assert!(!doc
        .get("options")
        .and_then(Json::as_array)
        .unwrap()
        .is_empty());
    let exit_codes = doc.get("exit_codes").expect("exit codes");
    assert_eq!(u64_field(exit_codes, "verified"), Some(0));
    assert_eq!(u64_field(exit_codes, "invalid-input"), Some(2));
    assert_eq!(u64_field(exit_codes, "not-found"), Some(3));
    assert_eq!(u64_field(exit_codes, "unsupported"), Some(5));
    assert_eq!(u64_field(exit_codes, "internal-error"), Some(70));
    assert!(!doc
        .get("related_commands")
        .and_then(Json::as_array)
        .unwrap()
        .is_empty());
    assert_eq!(
        doc.get("aliases").and_then(Json::as_array).unwrap().len(),
        1
    );
    assert_eq!(
        doc.get("aliases")
            .and_then(Json::as_array)
            .unwrap()
            .first()
            .and_then(Json::as_str),
        Some("check")
    );

    let check = run(&["help", "check", "--format", "json"], &[]);
    assert_eq!(check.code, 0);
    let doc = parse_json(&check.stdout);
    assert_eq!(string_field(&doc, "command"), Some("check"));
    assert_eq!(string_field(&doc, "alias_of"), Some("verify"));
    assert!(string_field(&doc, "usage").is_some_and(|u| u.starts_with("tekmerion check")));

    let status = run(&["help", "status", "--json"], &[]);
    assert_eq!(status.code, 0);
    let doc = parse_json(&status.stdout);
    assert_eq!(string_field(&doc, "command"), Some("status"));
    assert!(doc
        .get("related_commands")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|item| item.as_str() == Some("doctor")));

    let inspect = run(&["help", "inspect", "--json"], &[]);
    assert_eq!(inspect.code, 0);
    let doc = parse_json(&inspect.stdout);
    assert_eq!(string_field(&doc, "command"), Some("inspect"));
    assert!(doc
        .get("notes")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|note| note
            .as_str()
            .is_some_and(|text| text.contains("unsupported"))));

    let general = run(&["help", "--json"], &[]);
    assert_eq!(general.code, 0);
    let general_doc = parse_json(&general.stdout);
    let commands = general_doc
        .get("commands")
        .and_then(Json::as_array)
        .expect("command list");
    for name in [
        "verify",
        "check",
        "explain",
        "inspect",
        "status",
        "coverage",
        "runs",
        "diff",
        "doctor",
        "completion",
        "completions",
        "capabilities",
        "search",
        "schema",
        "help",
    ] {
        assert!(
            commands
                .iter()
                .any(|item| string_field(item, "name") == Some(name)),
            "general help json missing {name}"
        );
    }

    // Unknown topic fails closed in JSON mode.
    let unknown = run(&["help", "nope", "--json"], &[]);
    assert_eq!(unknown.code, 3);
    assert_eq!(
        string_field(&parse_json(&unknown.stdout), "code"),
        Some("not-found")
    );

    // Human help remains present/compatible.
    let human = run(&["help", "verify"], &[]);
    assert_eq!(human.code, 0);
    assert!(human
        .stdout
        .contains("usage: tekmerion verify <target> [options]"));
    let human_all = run(&["help"], &[]);
    assert_eq!(human_all.code, 0);
    for name in [
        "check",
        "inspect",
        "status",
        "search",
        "schema",
        "diff",
        "completions",
    ] {
        assert!(human_all.stdout.contains(name), "help missing {name}");
    }
}

#[test]
fn t11_133_1_search_is_deterministic_classified_and_bounded() {
    // Exact task id.
    let task = run(
        &[
            "search",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(task.code, 0, "stderr: {}", task.stderr);
    let doc = parse_json(&task.stdout);
    assert_eq!(string_field(&doc, "schema"), Some("tekmerion.search/1"));
    let counts = doc.get("counts").expect("counts");
    assert_eq!(u64_field(counts, "exact"), Some(1));
    assert_eq!(u64_field(counts, "total"), Some(1));
    let first = doc
        .get("matches")
        .and_then(Json::as_array)
        .unwrap()
        .first()
        .unwrap();
    assert_eq!(string_field(first, "kind"), Some("task"));
    assert_eq!(
        string_field(first, "id"),
        Some("arm.bignum_add.BIGNUM_ADD_CORRECT")
    );
    assert_eq!(string_field(first, "classification"), Some("exact"));

    // Capability name and alias normalization.
    let cap = run(&["search", "semantic_decoding", "--format", "json"], &[]);
    assert_eq!(cap.code, 0);
    let doc = parse_json(&cap.stdout);
    let matches = doc.get("matches").and_then(Json::as_array).unwrap();
    assert_eq!(string_field(&matches[0], "kind"), Some("capability"));
    assert_eq!(string_field(&matches[0], "id"), Some("semantic_decoding"));
    assert_eq!(string_field(&matches[0], "classification"), Some("exact"));
    let alias = run(&["search", "semantic-decoding", "--format", "json"], &[]);
    assert_eq!(alias.code, 0);
    let alias_doc = parse_json(&alias.stdout);
    let alias_matches = alias_doc.get("matches").and_then(Json::as_array).unwrap();
    assert_eq!(
        string_field(&alias_matches[0], "id"),
        Some("semantic_decoding")
    );
    assert_eq!(
        string_field(&alias_matches[0], "classification"),
        Some("exact")
    );

    // Committed mathematical family (including tolerant CSV parsing).
    let family = run(&["search", "bignum/mod", "--format", "json"], &[]);
    assert_eq!(family.code, 0);
    let doc = parse_json(&family.stdout);
    let matches = doc.get("matches").and_then(Json::as_array).unwrap();
    assert!(matches.iter().any(|item| {
        string_field(item, "kind") == Some("family")
            && string_field(item, "id") == Some("bignum/mod")
            && string_field(item, "classification") == Some("exact")
    }));

    // Architecture with code-defined aliases and related tasks.
    let arch = run(&["search", "arm", "--limit", "3", "--format", "json"], &[]);
    assert_eq!(arch.code, 0);
    let doc = parse_json(&arch.stdout);
    let counts = doc.get("counts").expect("counts");
    assert_eq!(u64_field(counts, "exact"), Some(1));
    assert!(u64_field(counts, "related").unwrap() > 0);
    assert_eq!(u64_field(counts, "returned"), Some(3));
    let matches = doc.get("matches").and_then(Json::as_array).unwrap();
    assert_eq!(matches.len(), 3);
    assert_eq!(string_field(&matches[0], "kind"), Some("architecture"));
    assert_eq!(string_field(&matches[0], "id"), Some("arm"));
    assert_eq!(string_field(&matches[0], "classification"), Some("exact"));
    assert_eq!(string_field(&matches[1], "classification"), Some("related"));
    let alias = run(&["search", "aarch64", "--format", "json"], &[]);
    assert_eq!(alias.code, 0);
    let alias_doc = parse_json(&alias.stdout);
    assert!(alias_doc
        .get("matches")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|item| {
            string_field(item, "kind") == Some("architecture")
                && string_field(item, "classification") == Some("exact")
        }));

    // Semantic classification.
    let classification = run(&["search", "official_accepted", "--format", "json"], &[]);
    assert_eq!(classification.code, 0);
    let doc = parse_json(&classification.stdout);
    let matches = doc.get("matches").and_then(Json::as_array).unwrap();
    assert!(matches.iter().any(|item| {
        string_field(item, "kind") == Some("classification")
            && string_field(item, "id") == Some("status:official_accepted")
            && string_field(item, "classification") == Some("exact")
    }));
    assert!(u64_field(doc.get("counts").unwrap(), "related").unwrap() > 0);

    // Empty result is a successful empty search (not fabricated, not an error).
    let empty = run(
        &["search", "zzzz-no-such-target-xyz", "--format", "json"],
        &[],
    );
    assert_eq!(empty.code, 0);
    let doc = parse_json(&empty.stdout);
    assert_eq!(u64_field(doc.get("counts").unwrap(), "total"), Some(0));
    assert!(doc
        .get("matches")
        .and_then(Json::as_array)
        .unwrap()
        .is_empty());

    // Empty query and invalid limit fail closed as invalid-input.
    let empty_query = run(&["search", "", "--format", "json"], &[]);
    assert_eq!(empty_query.code, 2);
    assert_eq!(
        string_field(&parse_json(&empty_query.stdout), "code"),
        Some("invalid-input")
    );
    let zero_limit = run(&["search", "arm", "--limit", "0", "--format", "json"], &[]);
    assert_eq!(zero_limit.code, 2);
    assert_eq!(
        string_field(&parse_json(&zero_limit.stdout), "code"),
        Some("invalid-input")
    );

    // Deterministic ordering and byte-identical repeat.
    let again = run(
        &[
            "search",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(again.stdout, task.stdout);
    let limited_a = run(
        &["search", "bignum", "--limit", "5", "--format", "json"],
        &[],
    );
    let limited_b = run(
        &["search", "bignum", "--limit", "5", "--format", "json"],
        &[],
    );
    assert_eq!(limited_a.stdout, limited_b.stdout);
    let limited = parse_json(&limited_a.stdout);
    let counts = limited.get("counts").unwrap();
    assert_eq!(u64_field(counts, "returned"), Some(5));
    assert_eq!(
        limited
            .get("matches")
            .and_then(Json::as_array)
            .unwrap()
            .len(),
        5
    );
    assert_eq!(
        u64_field(counts, "total"),
        Some(u64_field(counts, "exact").unwrap() + u64_field(counts, "related").unwrap())
    );

    // Human rendering is stable and names the query/counts.
    let human = run(&["search", "semantic_decoding", "--format", "human"], &[]);
    assert_eq!(human.code, 0);
    assert!(human.stdout.contains("search \"semantic_decoding\""));
    assert!(human.stdout.contains("exact="));

    // Natural multi-token query: punctuation-normalized identity plus the
    // documented arithmetic synonym map (P-384 + Montgomery + multiplication).
    let natural = run(
        &[
            "search",
            "P-384 Montgomery multiplication",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(natural.code, 0, "stderr: {}", natural.stderr);
    let doc = parse_json(&natural.stdout);
    let matches = doc.get("matches").and_then(Json::as_array).unwrap();
    assert!(
        matches.iter().any(|item| {
            string_field(item, "kind") == Some("task")
                && string_field(item, "id")
                    .unwrap_or("")
                    .contains("montmul_p384")
        }),
        "expected a P-384 Montgomery multiplication task match"
    );
    let repeat = run(
        &[
            "search",
            "P-384 Montgomery multiplication",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(natural.stdout, repeat.stdout);
    let hyphen_identity = run(&["search", "P-384", "--format", "json"], &[]);
    assert_eq!(hyphen_identity.code, 0);
    let doc = parse_json(&hyphen_identity.stdout);
    assert!(u64_field(doc.get("counts").unwrap(), "exact").unwrap() >= 1);
}

#[test]
fn t11_133_1_resolution_helper_fails_closed_on_ambiguity() {
    let duplicates = [("task", "arm.x.Y"), ("task", "arm.x.Y")];
    assert_eq!(
        resolve_unique_target(&duplicates, "arm.x.Y"),
        Ok(ResolvedTarget {
            kind: "task".to_string(),
            id: "arm.x.Y".to_string()
        })
    );
    assert_eq!(
        resolve_unique_target(&duplicates, "ARM.X.Y"),
        Ok(ResolvedTarget {
            kind: "task".to_string(),
            id: "arm.x.Y".to_string()
        })
    );

    let ambiguous = [("task", "shared.id"), ("family", "shared.id")];
    let error = resolve_unique_target(&ambiguous, "shared.id").unwrap_err();
    match &error {
        ResolutionError::Ambiguous { candidates, .. } => {
            assert_eq!(
                candidates,
                &vec!["family:shared.id".to_string(), "task:shared.id".to_string()]
            );
        }
        other => panic!("expected ambiguous, got {other:?}"),
    }
    let structured = error.to_structured_error();
    assert_eq!(structured.class.code(), "invalid-input");
    assert_eq!(structured.class.exit_code(), 2);

    let missing = resolve_unique_target(&ambiguous, "no.such.id").unwrap_err();
    assert_eq!(
        missing,
        ResolutionError::NotFound {
            query: "no.such.id".to_string()
        }
    );
    assert_eq!(missing.to_structured_error().class.exit_code(), 3);

    let prefix = resolve_unique_target(&ambiguous, "shared");
    assert_eq!(
        prefix,
        Err(ResolutionError::NotFound {
            query: "shared".to_string()
        })
    );
}

#[test]
fn t11_133_1_completion_scripts_contextual_and_syntactically_valid() {
    for shell in ["bash", "zsh", "fish"] {
        let completion = run(&["completion", shell], &[]);
        assert_eq!(completion.code, 0, "stderr: {}", completion.stderr);
        let completions = run(&["completions", shell], &[]);
        assert_eq!(completions.code, 0, "stderr: {}", completions.stderr);
        assert_eq!(
            completion.stdout, completions.stdout,
            "alias differs for {shell}"
        );

        let script = &completion.stdout;
        for needle in [
            "tekmerion",
            "__complete",
            "verify",
            "check",
            "completions",
            "inspect",
            "status",
            "search",
            "schema",
            "target",
            "arch",
            "family",
            "run",
        ] {
            assert!(
                script.contains(needle),
                "{shell} completion missing {needle}"
            );
        }
        let contextual = if shell == "fish" {
            vec!["-l arch", "-l family", "-l format", "-l kind"]
        } else {
            vec!["--arch", "--family", "--format", "--kind"]
        };
        for marker in contextual {
            assert!(
                script.contains(marker),
                "{shell} completion missing {marker}"
            );
        }

        let dir = temp_dir("shell");
        let path = dir.join(format!("completion.{shell}"));
        fs::write(&path, script).expect("write completion script");
        match Command::new(shell).arg("-n").arg(&path).status() {
            Ok(status) => assert!(status.success(), "{shell} -n rejected the script"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // Shell not installed on this host; structural checks above ran.
            }
            Err(error) => panic!("failed to invoke {shell}: {error}"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    // Hidden helper: architectures, families, operations, schemas and targets.
    let arch = run(&["__complete", "arch", ""], &[]);
    assert_eq!(arch.code, 0);
    assert_eq!(arch.stdout.lines().collect::<Vec<_>>(), vec!["arm", "x86"]);
    let family = run(&["__complete", "family", "p2"], &[]);
    assert_eq!(family.code, 0);
    let families: Vec<&str> = family.stdout.lines().collect();
    assert!(families.contains(&"p256"));
    assert!(families.contains(&"p25519"));
    assert!(families.iter().all(|name| name.starts_with("p2")));
    let ops = run(&["__complete", "op", "add"], &[]);
    assert_eq!(ops.code, 0);
    assert!(ops.stdout.lines().any(|op| op == "add"));
    let schema = run(&["__complete", "schema", "tekmerion.cap"], &[]);
    assert_eq!(schema.code, 0);
    assert!(schema
        .stdout
        .lines()
        .any(|item| item == "tekmerion.capabilities-cli.v1.json"));
    assert!(schema
        .stdout
        .lines()
        .any(|item| item == "tekmerion.capabilities-cli/1"));
    let cert = run(
        &["__complete", "certificate", "tests/fixtures/native/"],
        &[],
    );
    assert_eq!(cert.code, 0);
    assert!(cert
        .stdout
        .lines()
        .any(|item| item == "tests/fixtures/native/add_comm_8.cert"));
    let target = run(&["__complete", "target", ""], &[]);
    assert_eq!(target.code, 0);
    let target_lines: Vec<&str> = target.stdout.lines().collect();
    assert!(
        target_lines.len() <= 200,
        "completion output must be capped"
    );
    let mut sorted = target_lines.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(
        target_lines, sorted,
        "completion candidates must be sorted/deduped"
    );

    // Run ids come from the state dir if present, deterministically.
    let state = temp_dir("completion-state");
    let no_runs = run(
        &[
            "__complete",
            "run",
            "",
            "--state-dir",
            state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(no_runs.code, 0);
    assert!(no_runs.stdout.trim().is_empty());
    let verify = run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(verify.code, 0, "stderr: {}", verify.stderr);
    let runs = run(
        &[
            "runs",
            "list",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(runs.code, 0);
    let run_doc = parse_json(&runs.stdout);
    let run_id = run_doc
        .get("runs")
        .and_then(Json::as_array)
        .and_then(|items| items.first())
        .and_then(|item| string_field(item, "run_id"))
        .expect("run id")
        .to_string();
    let run_complete_a = run(
        &[
            "__complete",
            "run",
            "",
            "--state-dir",
            state.to_str().unwrap(),
        ],
        &[],
    );
    let run_complete_b = run(
        &[
            "__complete",
            "run",
            "",
            "--state-dir",
            state.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(run_complete_a.code, 0);
    assert_eq!(run_complete_a.stdout, run_complete_b.stdout);
    assert_eq!(
        run_complete_a.stdout.lines().collect::<Vec<_>>(),
        vec![run_id.as_str()]
    );

    let unknown = run(&["__complete", "nope", ""], &[]);
    assert_eq!(unknown.code, 2);
    assert!(!unknown.stderr.trim().is_empty());
    let _ = fs::remove_dir_all(&state);
}

fn semantic_projection(doc: &Json) -> String {
    let mut map = std::collections::BTreeMap::new();
    for key in [
        "verdict",
        "exit_code",
        "target",
        "target_kind",
        "mathematical_disproof",
        "verdict_reason",
    ] {
        if let Some(value) = doc.get(key) {
            map.insert(key.to_string(), value.clone());
        }
    }
    if let Some(obligations) = doc.get("obligations") {
        for key in ["required", "discharged", "unresolved", "unit"] {
            if let Some(value) = obligations.get(key) {
                map.insert(format!("obligations.{key}"), value.clone());
            }
        }
    }
    if let Some(checker) = doc.get("independent_checker") {
        for key in ["name", "verdict", "authority"] {
            if let Some(value) = checker.get(key) {
                map.insert(format!("checker.{key}"), value.clone());
            }
        }
    }
    if let Some(integrity) = doc.get("certificate_integrity") {
        for key in ["file_sha256", "intact"] {
            if let Some(value) = integrity.get(key) {
                map.insert(format!("integrity.{key}"), value.clone());
            }
        }
    }
    map.insert(
        "report_schema".to_string(),
        doc.get("schema").cloned().unwrap_or(Json::Null),
    );
    json::encode(&Json::Obj(map))
}

#[test]
fn t11_133_2_command_surface_check_status_inspect_and_diff_are_real() {
    let state = temp_dir("surface");
    let verify = run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(verify.code, 0, "stderr: {}", verify.stderr);
    let verify_doc = parse_json(&verify.stdout);

    // `check` is an exact alias of `verify`: same report/verdict semantics.
    let state_check = temp_dir("surface-check");
    let check = run(
        &[
            "check",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            state_check.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(check.code, 0, "stderr: {}", check.stderr);
    let check_doc = parse_json(&check.stdout);
    assert_eq!(
        semantic_projection(&verify_doc),
        semantic_projection(&check_doc)
    );
    assert_eq!(string_field(&check_doc, "verdict"), Some("verified"));
    assert_eq!(u64_field(&check_doc, "exit_code"), Some(0));
    assert_eq!(bool_field(&check_doc, "mathematical_disproof"), Some(false));
    // Error parity on unknown target.
    let verify_missing = run(
        &[
            "verify",
            "not.a.real.TASK",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    let check_missing = run(
        &[
            "check",
            "not.a.real.TASK",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(verify_missing.code, check_missing.code);
    assert_eq!(verify_missing.code, 3);

    // `status`: real environment + state + verification + coverage summary.
    let status = run(
        &[
            "status",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(status.code, 0, "stderr: {}", status.stderr);
    let status_doc = parse_json(&status.stdout);
    assert_eq!(
        string_field(&status_doc, "schema"),
        Some("tekmerion.status/1")
    );
    let environment = status_doc.get("environment").expect("environment");
    assert_eq!(bool_field(environment, "python_invoked"), Some(false));
    assert_eq!(bool_field(environment, "network"), Some(false));
    let doctor = environment.get("doctor").expect("doctor section");
    assert_eq!(
        doctor
            .get("summary")
            .and_then(|s| s.get("fail"))
            .and_then(Json::as_u64),
        Some(0)
    );
    assert!(!doctor
        .get("checks")
        .and_then(Json::as_array)
        .unwrap()
        .is_empty());
    assert_eq!(
        status_doc
            .get("state")
            .and_then(|s| s.get("runs_total"))
            .and_then(Json::as_u64),
        Some(1)
    );
    assert_eq!(
        status_doc
            .get("verification")
            .and_then(|v| v.get("verified"))
            .and_then(Json::as_u64),
        Some(1)
    );
    let coverage = status_doc.get("coverage").expect("coverage");
    assert_eq!(bool_field(coverage, "available"), Some(true));
    assert_eq!(u64_field(coverage, "total"), Some(898));
    assert_eq!(u64_field(coverage, "official_accepted"), Some(279));
    assert_eq!(u64_field(coverage, "unsupported"), Some(619));
    assert_eq!(bool_field(coverage, "baseline_matches_current"), Some(true));
    let status_human = run(&["status", "--state-dir", state.to_str().unwrap()], &[]);
    assert_eq!(status_human.code, 0);
    assert!(status_human.stdout.contains("tekmerion status"));
    assert!(status_human.stdout.contains("coverage: 279/898"));

    // `inspect`: run id reuses runs inspect.
    let runs = run(
        &[
            "runs",
            "list",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(runs.code, 0);
    let run_id = parse_json(&runs.stdout)
        .get("runs")
        .and_then(Json::as_array)
        .and_then(|items| items.first())
        .and_then(|item| string_field(item, "run_id"))
        .expect("run id")
        .to_string();
    let inspect_run = run(
        &[
            "inspect",
            &run_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(inspect_run.code, 0, "stderr: {}", inspect_run.stderr);
    let inspect_run_doc = parse_json(&inspect_run.stdout);
    assert_eq!(
        string_field(&inspect_run_doc, "schema"),
        Some("tekmerion.run-inspect/1")
    );
    assert_eq!(
        inspect_run_doc
            .get("meta")
            .and_then(|m| m.get("run_id"))
            .and_then(Json::as_str),
        Some(run_id.as_str())
    );
    assert_eq!(
        inspect_run_doc
            .get("result")
            .and_then(|r| r.get("verdict"))
            .and_then(Json::as_str),
        Some("verified")
    );
    let explicit_run = run(
        &[
            "inspect",
            "--kind",
            "run",
            &run_id,
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(explicit_run.code, 0);
    assert_eq!(
        string_field(&parse_json(&explicit_run.stdout), "schema"),
        Some("tekmerion.run-inspect/1")
    );

    // `inspect`: certificate uses the real native diagnostic stages.
    let cert = run(
        &[
            "inspect",
            "tests/fixtures/native/add_comm_8.cert",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(cert.code, 0, "stderr: {}", cert.stderr);
    let cert_doc = parse_json(&cert.stdout);
    assert_eq!(
        string_field(&cert_doc, "schema"),
        Some("tekmerion.inspect/1")
    );
    assert_eq!(string_field(&cert_doc, "kind"), Some("certificate"));
    let certificate = cert_doc.get("certificate").expect("certificate");
    assert_eq!(bool_field(certificate, "accepted"), Some(true));
    assert_eq!(
        certificate
            .get("counts")
            .and_then(|c| c.get("stages"))
            .and_then(Json::as_u64),
        Some(9)
    );
    assert!(certificate
        .get("proposition")
        .and_then(Json::as_str)
        .is_some_and(|p| p.contains("eq bv8")));

    // `inspect`: claim parsed by the native claim loader (metadata only).
    let claim = run(
        &[
            "inspect",
            "research/assessments/claims/variant-a-generalises.claim.json",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(claim.code, 0, "stderr: {}", claim.stderr);
    let claim_doc = parse_json(&claim.stdout);
    assert_eq!(string_field(&claim_doc, "kind"), Some("claim"));
    assert_eq!(
        claim_doc
            .get("claim")
            .and_then(|c| c.get("id"))
            .and_then(Json::as_str),
        Some("variant-a-generalises")
    );
    assert_eq!(
        claim_doc
            .get("claim")
            .and_then(|c| c.get("required"))
            .and_then(Json::as_array)
            .map(|items| items.len()),
        Some(2)
    );
    assert_eq!(
        claim_doc
            .get("authority")
            .and_then(|a| a.get("verdict_issued"))
            .and_then(Json::as_bool),
        Some(false)
    );

    // `inspect`: evidence-bundle manifest metadata/member checks.
    let bundle = run(
        &[
            "inspect",
            "research/evidence/x86.bignum_madd/MANIFEST.json",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(bundle.code, 0, "stderr: {}", bundle.stderr);
    let bundle_doc = parse_json(&bundle.stdout);
    assert_eq!(string_field(&bundle_doc, "kind"), Some("evidence-bundle"));
    let files = bundle_doc
        .get("evidence_bundle")
        .and_then(|b| b.get("files"))
        .and_then(Json::as_array)
        .expect("bundle files");
    assert!(files.len() >= 5, "expected committed bundle members");
    assert!(files
        .iter()
        .all(|file| string_field(file, "name").is_some() && file.get("exists").is_some()));

    // `inspect`: unsupported and missing targets fail closed.
    let not_artifact_dir = temp_dir("unsupported-artifact");
    let unsupported_file = not_artifact_dir.join("notes.txt");
    fs::write(&unsupported_file, b"not a certificate").unwrap();
    let unsupported = run(
        &[
            "inspect",
            unsupported_file.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(unsupported.code, 5);
    let err = parse_json(&unsupported.stdout);
    assert_eq!(string_field(&err, "code"), Some("unsupported"));
    assert_eq!(u64_field(&err, "exit_code"), Some(5));
    let _ = fs::remove_dir_all(&not_artifact_dir);
    let directory = run(&["inspect", "research", "--format", "json"], &[]);
    assert_eq!(directory.code, 5);
    assert_eq!(
        string_field(&parse_json(&directory.stdout), "code"),
        Some("unsupported")
    );
    let missing_run = run(
        &[
            "inspect",
            "run-does-not-exist-xyz",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(missing_run.code, 3);
    let missing_arg = run(&["inspect", "--format", "json"], &[]);
    assert_eq!(missing_arg.code, 2);

    // `diff`: minimal real run-to-run compare, identical to `runs compare`.
    let second = run(
        &[
            "verify",
            "tests/fixtures/native/sub_add_64.cert",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    let runs = run(
        &[
            "runs",
            "list",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(runs.code, 0);
    let run_ids: Vec<String> = parse_json(&runs.stdout)
        .get("runs")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|item| string_field(item, "run_id").map(str::to_string))
        .collect();
    assert_eq!(run_ids.len(), 2);
    // Ambiguous run-id prefix fails closed for inspect (no first-match pick).
    let ambiguous = run(
        &[
            "inspect",
            "run-",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(ambiguous.code, 2);
    let err = parse_json(&ambiguous.stdout);
    assert_eq!(string_field(&err, "code"), Some("invalid-input"));
    let diff = run(
        &[
            "diff",
            &run_ids[0],
            &run_ids[1],
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(diff.code, 0, "stderr: {}", diff.stderr);
    let diff_doc = parse_json(&diff.stdout);
    assert_eq!(
        string_field(&diff_doc, "schema"),
        Some("tekmerion.run-compare/1")
    );
    assert!(diff_doc.get("differences").is_some());
    assert!(diff_doc.get("same_verdict").is_some());
    let compare = run(
        &[
            "runs",
            "compare",
            &run_ids[0],
            &run_ids[1],
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(compare.code, 0);
    assert_eq!(parse_json(&compare.stdout), diff_doc);
    let diff_bad = run(
        &[
            "diff",
            &run_ids[0],
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(diff_bad.code, 2);
    let diff_missing = run(
        &[
            "diff",
            "no-such-run-a",
            "no-such-run-b",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(diff_missing.code, 3);

    // Deferred `impact` is not fabricated: it is an unknown command (exit 4).
    let impact = run(
        &[
            "impact",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(impact.code, 4);
    assert_eq!(
        string_field(&parse_json(&impact.stdout), "code"),
        Some("unknown-operation")
    );

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&state_check);
}

#[test]
fn t11_133_1_existing_verify_verdict_path_unchanged() {
    // Regression guard: verify on the committed accepted fixture still exits 0
    // with the canonical report, and a rejected certificate still exits 6.
    let state = temp_dir("regression");
    let ok = run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(ok.code, 0, "stderr: {}", ok.stderr);
    let doc = parse_json(&ok.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &doc);
    assert_eq!(
        string_field(&doc, "schema"),
        Some("tekmerion.completion-report/1")
    );
    assert_eq!(string_field(&doc, "verdict"), Some("verified"));
    assert_eq!(string_field(&doc, "operation"), Some("verify"));

    let bad_path = state.join("truncated.cert");
    fs::write(&bad_path, b"tekmerion-native-cert v1\ntheorem 0\n").unwrap();
    let bad = run(
        &[
            "verify",
            bad_path.to_str().unwrap(),
            "--state-dir",
            state.to_str().unwrap(),
            "--format",
            "json",
            "--quiet",
        ],
        &[],
    );
    assert_eq!(bad.code, 6);
    let doc = parse_json(&bad.stdout);
    assert_eq!(string_field(&doc, "verdict"), Some("inconclusive"));
    assert_eq!(bool_field(&doc, "mathematical_disproof"), Some(false));
    let _ = fs::remove_dir_all(&state);
}

#[allow(dead_code)]
fn _path_type_check(_: &Path) {}
