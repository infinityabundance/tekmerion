//! Native port of `tools/test_variant_target_manifest.py` (24 tests).
//!
//! Exercises the native `variant_target_manifest` module directly against the
//! committed bound manifests, synthetic bounded fixtures and fallback inputs.
//! No Python runtime is invoked.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::variant_target_manifest as vtm;

use crate::support::*;

const CONCL: &str = "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd";
const OTHER_CONCL: &str = "cececececececececececececececececececececececececececececececece";
const OTHER_OBJECT: &str = "efefefefefefefefefefefefefefefefefefefefefefefefefefefefefefefef";
const THEOREM: &str = "BIGNUM_MADD_CORRECT";

type VariantMap = BTreeMap<(String, i64), PValue>;

fn load_committed(name: &str) -> PValue {
    let cfg = vtm::config(name).unwrap_or_else(|| panic!("unknown config {name}"));
    parse_pv_file(&repo_root().join(cfg.out))
}

fn load_source_maps(name: &str) -> (VariantMap, VariantMap) {
    let cfg = vtm::config(name).unwrap_or_else(|| panic!("unknown config {name}"));
    let source = parse_pv_file(&repo_root().join(cfg.source_manifest));
    let authority = parse_pv_file(&repo_root().join(cfg.authority_manifest));
    (
        vtm::variant_map(&source).expect("source variant map"),
        vtm::variant_map(&authority).expect("authority variant map"),
    )
}

fn flip_digest(digest: &str) -> String {
    let replacement = if digest.starts_with('0') { '1' } else { '0' };
    let mut out = String::with_capacity(digest.len());
    out.push(replacement);
    out.push_str(&digest[1..]);
    out
}

fn write_verdict_full(
    path: &Path,
    object_sha: &str,
    conclusion: &str,
    theorem: &str,
    status: &str,
    hyp: i64,
    frees: i64,
    mask: &str,
) {
    fs::write(
        path,
        format!(
            "transcript noise\n===VERDICT=== status={status} theorem={theorem} conclusion_sha256={conclusion} hyp={hyp} frees={frees} axiom_mask={mask} object_sha256={object_sha}\n"
        ),
    )
    .unwrap();
}

fn write_verdict(path: &Path, object_sha: &str, conclusion: &str) {
    write_verdict_full(
        path, object_sha, conclusion, THEOREM, "checked", 0, 0, "1,2,3",
    );
}

fn make_synthetic(root: &Path, checked: bool) -> PValue {
    let object_bytes = b"synthetic variant object\n";
    let query_bytes = b"synthetic variant query statement\n";
    fs::write(root.join("variant.o"), object_bytes).unwrap();
    fs::write(root.join("variant.query"), query_bytes).unwrap();
    let object_sha = vtm::sha256_bytes(object_bytes);
    let query_sha = vtm::sha256_bytes(query_bytes);
    let mut record = PValue::obj(vec![
        ("id", PValue::str("xcii533:register_permutation:000")),
        ("experiment", PValue::str("XCII.533")),
        ("operator", PValue::str("register_permutation")),
        ("index", PValue::int(0)),
        ("theorem", PValue::str(THEOREM)),
        ("object_path", PValue::str("variant.o")),
        ("object_sha256", PValue::str(object_sha.clone())),
        ("object_origin", PValue::str("bytes")),
        ("statement_path", PValue::str("variant.query")),
        ("statement_sha256", PValue::str(query_sha.clone())),
        ("statement_origin", PValue::str("bytes")),
        ("query_path", PValue::str("variant.query")),
        ("query_sha256", PValue::str(query_sha)),
        ("query_origin", PValue::str("bytes")),
        ("kernel_status", PValue::str("checked")),
        ("conclusion_sha256", PValue::str(CONCL)),
        ("conclusion_source", PValue::str("verdict-transcript")),
        ("verdict_path", PValue::str("verdict.transcript")),
        ("verdict_sha256", PValue::Null),
        ("verdict_object_sha256", PValue::str(object_sha.clone())),
        ("source_conclusion_superseded", PValue::Bool(false)),
    ]);
    if checked {
        let verdict_path = root.join("verdict.transcript");
        write_verdict(&verdict_path, &object_sha, CONCL);
        record.set(
            "verdict_sha256",
            PValue::str(vtm::sha256_file(&verdict_path).unwrap()),
        );
    } else {
        record.set("kernel_status", PValue::str("not-checked"));
        record.set("conclusion_sha256", PValue::Null);
        record.set("conclusion_source", PValue::Null);
        record.set("verdict_path", PValue::Null);
        record.set("verdict_sha256", PValue::Null);
        record.set("verdict_object_sha256", PValue::Null);
    }
    record
}

fn committed_checked_record(name: &str) -> PValue {
    let data = load_committed(name);
    let repo = repo_root();
    for record in pv_arr(&data, &["targets"]) {
        if record.get_str("kernel_status") == Some("checked") {
            if let Some(verdict_path) = record.get_str("verdict_path") {
                if !verdict_path.is_empty() && repo.join(verdict_path).is_file() {
                    return record.clone();
                }
            }
        }
    }
    panic!("{name}: no checked record with a present verdict transcript");
}

fn record_key(record: &PValue) -> (String, i64) {
    (
        record.get_str("operator").unwrap().to_string(),
        record.get_i64("index").unwrap(),
    )
}

fn validate_shape(
    record: &PValue,
    root: &Path,
    experiment: &str,
    theorem: &str,
) -> Result<PValue, vtm::Refusal> {
    vtm::validate_record(
        record,
        root,
        None,
        None,
        Some(experiment),
        Some(theorem),
        true,
    )
}

#[test]
fn committed_manifests_validate_against_bytes_and_verdicts() {
    let repo = repo_root();
    for name in ["xcii464", "xcii533"] {
        let data = load_committed(name);
        let report = vtm::validate_manifest(&data, &repo, Some(name), true)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let total = pv_arr(&data, &["targets"]).len() as i64;
        assert_eq!(pv_i64(&report, &["records"]), total, "{name}");
        assert_eq!(pv_i64(&report, &["accepted"]), total, "{name}");
        assert_eq!(
            pv_i64(&report, &["object_recomputed_from_bytes"]),
            total,
            "{name}"
        );
        assert_eq!(
            pv_i64(&report, &["statement_recomputed_from_bytes"]),
            total,
            "{name}"
        );
        assert_eq!(
            pv_i64(&report, &["query_recomputed_from_bytes"]),
            total,
            "{name}"
        );
        assert_eq!(
            pv_i64(&report, &["verdict_recomputed_from_bytes"]),
            pv_i64(&report, &["checked"]),
            "{name}"
        );
        assert_eq!(
            pv_i64(&report, &["checked"]) + pv_i64(&report, &["not_checked"]),
            pv_i64(&report, &["records"]),
            "{name}"
        );
        assert!(
            pv_arr(&report, &["fallbacks"]).is_empty(),
            "{name}: fallbacks"
        );
        for record in pv_arr(&data, &["targets"]) {
            if record.get_str("kernel_status") == Some("not-checked") {
                assert!(
                    record.get("conclusion_sha256").map(PValue::is_null) == Some(true),
                    "{name}: not-checked conclusion_sha256"
                );
                assert!(
                    record.get("conclusion_source").map(PValue::is_null) == Some(true),
                    "{name}: not-checked conclusion_source"
                );
            } else {
                assert!(
                    vtm::is_hex64(record.get("conclusion_sha256")),
                    "{name}: checked conclusion_sha256"
                );
            }
        }
    }
}

#[test]
fn generator_reproduces_committed_manifest() {
    let repo = repo_root();
    for name in ["xcii464", "xcii533"] {
        let built =
            vtm::build_target_manifest(name, &repo).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(built, load_committed(name), "{name}");
    }
}

#[test]
fn committed_conclusion_bound_matches_source_authority() {
    for name in ["xcii464", "xcii533"] {
        let data = load_committed(name);
        let (_source, authority) = load_source_maps(name);
        for record in pv_arr(&data, &["targets"]) {
            let key = record_key(record);
            let auth = authority
                .get(&key)
                .unwrap_or_else(|| panic!("{name}: missing authority {key:?}"));
            let record_concl = record.get("conclusion_sha256").unwrap_or(&PValue::Null);
            let auth_concl = auth.get("conclusion_sha256").unwrap_or(&PValue::Null);
            assert_eq!(record_concl, auth_concl, "{name}: {key:?}");
        }
    }
}

#[test]
fn checked_record_is_accepted() {
    let tmp = TempDir::new("vtm-checked");
    let root = tmp.path();
    let record = make_synthetic(root, true);
    let report = validate_shape(&record, root, "XCII.533", THEOREM).unwrap();
    assert!(pv_bool(&report, &["checked"]));
    assert!(pv_bool(&report, &["object_recomputed"]));
    assert!(pv_bool(&report, &["statement_recomputed"]));
    assert!(pv_bool(&report, &["query_recomputed"]));
    assert!(pv_bool(&report, &["verdict_recomputed"]));
    assert!(pv_arr(&report, &["fallbacks"]).is_empty());
}

#[test]
fn not_checked_record_with_null_conclusion_is_accepted() {
    let tmp = TempDir::new("vtm-notchecked");
    let root = tmp.path();
    let record = make_synthetic(root, false);
    let report = validate_shape(&record, root, "XCII.533", THEOREM).unwrap();
    assert!(!pv_bool(&report, &["checked"]));
    assert!(pv_bool(&report, &["object_recomputed"]));
    assert!(record.get("conclusion_sha256").map(PValue::is_null) == Some(true));
    assert!(pv_arr(&report, &["fallbacks"]).is_empty());
}

fn assert_flip_refused(field: &str, expected_kind: &str) {
    let name = "xcii533";
    let data = load_committed(name);
    let (source_map, authority_map) = load_source_maps(name);
    let mut record = committed_checked_record(name);
    let key = record_key(&record);
    let original = record
        .get_str(field)
        .unwrap_or_else(|| panic!("record field {field} is not a string"))
        .to_string();
    record.set(field, PValue::str(flip_digest(&original)));
    let source_record = source_map
        .get(&key)
        .unwrap_or_else(|| panic!("missing source {key:?}"));
    let authority_record = authority_map
        .get(&key)
        .unwrap_or_else(|| panic!("missing authority {key:?}"));
    let result = vtm::validate_record(
        &record,
        &repo_root(),
        Some(source_record),
        Some(authority_record),
        data.get_str("experiment"),
        data.get_str("theorem"),
        true,
    );
    let refusal = result.expect_err("expected digest flip refusal");
    assert_eq!(refusal.kind, expected_kind);
    let record_id = record.get_str("id").unwrap();
    assert_eq!(refusal.record_id.as_deref(), Some(record_id));
    assert!(refusal.message.contains(record_id), "{}", refusal.message);
    assert_eq!(refusal.field.as_deref(), Some(field));
}

#[test]
fn flipped_object_digest_is_refused() {
    assert_flip_refused("object_sha256", "ObjectDigestMismatch");
}

#[test]
fn flipped_statement_digest_is_refused() {
    assert_flip_refused("statement_sha256", "StatementDigestMismatch");
}

#[test]
fn flipped_query_digest_is_refused() {
    assert_flip_refused("query_sha256", "QueryDigestMismatch");
}

#[test]
fn flipped_conclusion_digest_is_refused() {
    assert_flip_refused("conclusion_sha256", "ConclusionMismatch");
}

#[test]
fn flipped_verdict_sha_is_refused() {
    assert_flip_refused("verdict_sha256", "VerdictDigestMismatch");
}

#[test]
fn missing_bound_identity_is_refused() {
    let fields = [
        "id",
        "experiment",
        "operator",
        "index",
        "theorem",
        "object_path",
        "object_sha256",
        "statement_path",
        "statement_sha256",
        "query_path",
        "query_sha256",
        "kernel_status",
        "conclusion_sha256",
    ];
    let base = committed_checked_record("xcii533");
    for field in fields {
        let mut record = base.clone();
        pv_remove_key(&mut record, field);
        let refusal = validate_shape(&record, &repo_root(), "XCII.533", THEOREM)
            .expect_err(&format!("missing {field} should be refused"));
        assert_eq!(refusal.kind, "MissingIdentity", "{field}");
        assert_eq!(refusal.field.as_deref(), Some(field), "{field}");
    }
}

#[test]
fn malformed_bound_identity_is_refused() {
    enum Bad {
        Str(&'static str),
        Int(i64),
    }
    let cases: [(&str, Bad); 12] = [
        ("object_sha256", Bad::Str("not-a-digest")),
        ("statement_sha256", Bad::Str("xyz")),
        ("query_sha256", Bad::Str("12")),
        ("conclusion_sha256", Bad::Str("still-not-hex")),
        ("object_path", Bad::Str("")),
        ("statement_path", Bad::Str("")),
        ("query_path", Bad::Str("")),
        ("id", Bad::Str("bad-id")),
        ("experiment", Bad::Str("")),
        ("theorem", Bad::Str("")),
        ("kernel_status", Bad::Str("maybe")),
        ("index", Bad::Int(-1)),
    ];
    let base = committed_checked_record("xcii533");
    for (field, bad_value) in cases {
        let mut record = base.clone();
        let value = match bad_value {
            Bad::Str(text) => PValue::str(text),
            Bad::Int(number) => PValue::int(number),
        };
        record.set(field, value);
        let refusal = validate_shape(&record, &repo_root(), "XCII.533", THEOREM)
            .expect_err(&format!("malformed {field} should be refused"));
        assert_eq!(refusal.kind, "MalformedIdentity", "{field}");
        assert_eq!(refusal.field.as_deref(), Some(field), "{field}");
    }
}

#[test]
fn checked_record_with_null_conclusion_is_refused() {
    let mut record = committed_checked_record("xcii533");
    record.set("conclusion_sha256", PValue::Null);
    let refusal = validate_shape(&record, &repo_root(), "XCII.533", THEOREM)
        .expect_err("null conclusion should be refused");
    assert_eq!(refusal.kind, "MissingIdentity");
    assert_eq!(refusal.field.as_deref(), Some("conclusion_sha256"));
}

#[test]
fn not_checked_record_with_non_null_conclusion_is_refused() {
    let mut record = committed_checked_record("xcii533");
    record.set("kernel_status", PValue::str("not-checked"));
    record.set("conclusion_sha256", PValue::str(CONCL));
    let refusal = validate_shape(&record, &repo_root(), "XCII.533", THEOREM)
        .expect_err("not-checked conclusion should be refused");
    assert_eq!(refusal.kind, "ConclusionForUnchecked");
    assert_eq!(refusal.field.as_deref(), Some("conclusion_sha256"));
}

#[test]
fn not_checked_record_with_checked_verdict_is_refused() {
    let tmp = TempDir::new("vtm-checked-verdict");
    let root = tmp.path();
    let mut record = make_synthetic(root, true);
    record.set("kernel_status", PValue::str("not-checked"));
    record.set("conclusion_sha256", PValue::Null);
    record.set("conclusion_source", PValue::Null);
    let refusal = validate_shape(&record, root, "XCII.533", THEOREM)
        .expect_err("not-checked with checked verdict should be refused");
    assert_eq!(refusal.kind, "KernelStatusMismatch");
}

#[test]
fn verdict_bound_to_other_object_is_refused() {
    let tmp = TempDir::new("vtm-other-object");
    let root = tmp.path();
    let mut record = make_synthetic(root, true);
    let verdict = root.join("verdict.transcript");
    write_verdict(&verdict, OTHER_OBJECT, CONCL);
    record.set(
        "verdict_sha256",
        PValue::str(vtm::sha256_file(&verdict).unwrap()),
    );
    record.set("verdict_object_sha256", PValue::str(OTHER_OBJECT));
    let refusal = validate_shape(&record, root, "XCII.533", THEOREM)
        .expect_err("other object verdict should be refused");
    assert_eq!(refusal.kind, "VerdictObjectMismatch");
    assert_eq!(refusal.expected.as_deref(), record.get_str("object_sha256"));
    assert_eq!(refusal.found.as_deref(), Some(OTHER_OBJECT));
}

#[test]
fn verdict_with_different_conclusion_is_refused() {
    let tmp = TempDir::new("vtm-other-concl");
    let root = tmp.path();
    let mut record = make_synthetic(root, true);
    let object_sha = record.get_str("object_sha256").unwrap().to_string();
    let verdict = root.join("verdict.transcript");
    write_verdict(&verdict, &object_sha, OTHER_CONCL);
    record.set(
        "verdict_sha256",
        PValue::str(vtm::sha256_file(&verdict).unwrap()),
    );
    let refusal = validate_shape(&record, root, "XCII.533", THEOREM)
        .expect_err("other conclusion verdict should be refused");
    assert_eq!(refusal.kind, "ConclusionMismatch");
}

#[test]
fn verdict_with_other_theorem_or_weaker_counts_is_refused() {
    let tmp = TempDir::new("vtm-other-theorem");
    let root = tmp.path();
    let mut record = make_synthetic(root, true);
    let object_sha = record.get_str("object_sha256").unwrap().to_string();
    let verdict = root.join("verdict.transcript");
    write_verdict_full(
        &verdict,
        &object_sha,
        CONCL,
        "OTHER_THEOREM",
        "checked",
        0,
        0,
        "1,2,3",
    );
    record.set(
        "verdict_sha256",
        PValue::str(vtm::sha256_file(&verdict).unwrap()),
    );
    let refusal = validate_shape(&record, root, "XCII.533", THEOREM)
        .expect_err("other theorem verdict should be refused");
    assert_eq!(refusal.kind, "VerdictTheoremMismatch");

    write_verdict_full(
        &verdict,
        &object_sha,
        CONCL,
        THEOREM,
        "checked",
        1,
        0,
        "1,2,3",
    );
    record.set(
        "verdict_sha256",
        PValue::str(vtm::sha256_file(&verdict).unwrap()),
    );
    let refusal = validate_shape(&record, root, "XCII.533", THEOREM)
        .expect_err("hypothesis verdict should be refused");
    assert_eq!(refusal.kind, "VerdictNotChecked");
}

#[test]
fn validator_falls_back_when_variant_files_are_absent() {
    let name = "xcii533";
    let data = load_committed(name);
    let (source_map, authority_map) = load_source_maps(name);
    let record = committed_checked_record(name);
    let key = record_key(&record);
    let source_record = source_map.get(&key).unwrap();
    let authority_record = authority_map.get(&key).unwrap();
    let tmp = TempDir::new("vtm-fallback");
    let report = vtm::validate_record(
        &record,
        tmp.path(),
        Some(source_record),
        Some(authority_record),
        data.get_str("experiment"),
        data.get_str("theorem"),
        true,
    )
    .expect("fallback validation");
    assert!(!pv_bool(&report, &["object_recomputed"]));
    assert!(!pv_bool(&report, &["statement_recomputed"]));
    assert!(!pv_bool(&report, &["query_recomputed"]));
    assert!(!pv_bool(&report, &["verdict_recomputed"]));
    let fallbacks = pv_arr(&report, &["fallbacks"]);
    let fields: BTreeSet<String> = fallbacks
        .iter()
        .map(|item| pv_str(item, &["field"]).to_string())
        .collect();
    for required in [
        "object_sha256",
        "statement_sha256",
        "query_sha256",
        "verdict_path",
    ] {
        assert!(
            fields.contains(required),
            "missing fallback field {required} in {fields:?}"
        );
    }
    for item in fallbacks {
        assert_eq!(pv_str(item, &["source"]), "committed-manifest-fallback");
    }
}

#[test]
fn fallback_still_refuses_digest_disagreement() {
    let name = "xcii533";
    let data = load_committed(name);
    let (source_map, authority_map) = load_source_maps(name);
    let mut record = committed_checked_record(name);
    let key = record_key(&record);
    let original = record.get_str("object_sha256").unwrap().to_string();
    record.set("object_sha256", PValue::str(flip_digest(&original)));
    let tmp = TempDir::new("vtm-fallback-flip");
    let refusal = vtm::validate_record(
        &record,
        tmp.path(),
        source_map.get(&key),
        authority_map.get(&key),
        data.get_str("experiment"),
        data.get_str("theorem"),
        true,
    )
    .expect_err("fallback digest disagreement should be refused");
    assert_eq!(refusal.kind, "ObjectDigestMismatch");
    assert!(
        refusal.message.contains("not recomputed"),
        "{}",
        refusal.message
    );
}

#[test]
fn generator_falls_back_when_bench_is_absent() {
    let repo = repo_root();
    for name in ["xcii464", "xcii533"] {
        let cfg = vtm::config(name).unwrap();
        let tmp = TempDir::new(&format!("vtm-gen-fallback-{name}"));
        let root = tmp.path();
        let mut relpaths: BTreeSet<String> = BTreeSet::new();
        relpaths.insert(cfg.source_manifest.to_string());
        relpaths.insert(cfg.authority_manifest.to_string());
        if let Some(theorem_manifest) = cfg.theorem_manifest {
            relpaths.insert(theorem_manifest.to_string());
        }
        for relpath in relpaths {
            copy_file(&repo.join(&relpath), &root.join(&relpath));
        }
        let header =
            vtm::build_target_manifest(name, root).unwrap_or_else(|e| panic!("{name}: {e}"));
        let counts = pv_path(&header, &["counts", "all"]);
        let br = pv_path(&header, &["byte_recomputation"]);
        let targets = pv_arr(&header, &["targets"]);
        let total = pv_i64(counts, &["total"]);
        let checked = pv_i64(counts, &["checked"]);
        assert_eq!(total, targets.len() as i64, "{name}");
        assert_eq!(pv_i64(br, &["object_recomputed_from_bytes"]), 0, "{name}");
        assert_eq!(
            pv_i64(br, &["object_committed_manifest_fallback"]),
            total,
            "{name}"
        );
        assert_eq!(
            pv_i64(br, &["statement_recomputed_from_bytes"]),
            0,
            "{name}"
        );
        assert_eq!(
            pv_i64(br, &["statement_committed_manifest_fallback"]),
            total,
            "{name}"
        );
        assert_eq!(pv_i64(br, &["verdict_recomputed_from_bytes"]), 0, "{name}");
        assert_eq!(
            pv_i64(br, &["conclusion_committed_manifest_fallback"]),
            checked,
            "{name}"
        );
        for record in targets {
            assert_eq!(
                pv_str(record, &["object_origin"]),
                "committed-manifest-fallback",
                "{name}"
            );
            assert_eq!(
                pv_str(record, &["statement_origin"]),
                "committed-manifest-fallback",
                "{name}"
            );
            if record.get_str("kernel_status") == Some("not-checked") {
                assert!(record.get("conclusion_sha256").map(PValue::is_null) == Some(true));
                assert!(record.get("conclusion_source").map(PValue::is_null) == Some(true));
            } else {
                assert_eq!(
                    pv_str(record, &["conclusion_source"]),
                    "committed-manifest-fallback",
                    "{name}"
                );
                assert!(
                    vtm::is_hex64(record.get("conclusion_sha256")),
                    "{name}: conclusion_sha256"
                );
            }
        }
        let report = vtm::validate_manifest(&header, root, Some(name), true)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(pv_i64(&report, &["accepted"]), total, "{name}");
        assert_eq!(
            pv_i64(&report, &["verdict_recomputed_from_bytes"]),
            0,
            "{name}"
        );
        assert!(!pv_arr(&report, &["fallbacks"]).is_empty(), "{name}");
    }
}

#[test]
fn duplicate_record_is_refused() {
    let mut data = load_committed("xcii533");
    let mut targets = pv_arr(&data, &["targets"]).to_vec();
    let duplicate = targets[0].clone();
    targets.push(duplicate);
    data.set("targets", PValue::arr(targets));
    let refusal = vtm::validate_manifest(&data, &repo_root(), Some("xcii533"), true)
        .expect_err("duplicate record should be refused");
    assert_eq!(refusal.kind, "DuplicateRecord");
}

#[test]
fn missing_variant_is_refused() {
    let mut data = load_committed("xcii533");
    let mut targets = pv_arr(&data, &["targets"]).to_vec();
    targets.pop();
    data.set("targets", PValue::arr(targets));
    let refusal = vtm::validate_manifest(&data, &repo_root(), Some("xcii533"), true)
        .expect_err("missing variant should be refused");
    assert_eq!(refusal.kind, "MissingVariant");
}

#[test]
fn wrong_schema_is_refused() {
    let mut data = load_committed("xcii533");
    data.set("schema", PValue::str("something-else"));
    let refusal = vtm::validate_manifest(&data, &repo_root(), Some("xcii533"), true)
        .expect_err("wrong schema should be refused");
    assert_eq!(refusal.kind, "MalformedManifest");
}
