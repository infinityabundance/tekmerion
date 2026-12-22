//! Ported `tests/test_dsfb_discovery.py` (T11.131.8d).
//!
//! Compiles `tools/incremental_dsfb.rs` and `tools/native_arith_check.rs` with
//! `rustc` in a bounded temporary directory and exercises the `discover`
//! subcommand on the committed synthetic restricted-typed-semantics fixture.
//! Obstruction witnesses, semantic span certificates and the final exact
//! certificate are replayed independently with exact rational arithmetic in
//! native Rust. No HOL Light, no `.bench` proof tree, no Python runtime.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use tekmerion::tools::py_json::J;
use tekmerion::tools::sha256;

use crate::support::*;

const DIGEST_PREFIX: &str = "digest=sha256:";

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a == 0 {
        1
    } else {
        a
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rat {
    num: i128,
    den: i128,
}

impl Rat {
    fn new(num: i128, den: i128) -> Rat {
        assert!(den != 0, "zero denominator");
        let (mut num, mut den) = (num, den);
        if den < 0 {
            num = -num;
            den = -den;
        }
        let g = gcd(num, den);
        Rat {
            num: num / g,
            den: den / g,
        }
    }
    fn int(value: i128) -> Rat {
        Rat { num: value, den: 1 }
    }
    fn parse(token: &str) -> Rat {
        if let Some((num, den)) = token.split_once('/') {
            Rat::new(
                num.parse()
                    .unwrap_or_else(|_| panic!("bad rational numerator {token}")),
                den.parse()
                    .unwrap_or_else(|_| panic!("bad rational denominator {token}")),
            )
        } else {
            Rat::new(
                token
                    .parse()
                    .unwrap_or_else(|_| panic!("bad rational {token}")),
                1,
            )
        }
    }
    fn add(self, other: Rat) -> Rat {
        Rat::new(
            self.num * other.den + other.num * self.den,
            self.den * other.den,
        )
    }
    fn mul(self, other: Rat) -> Rat {
        Rat::new(self.num * other.num, self.den * other.den)
    }
    fn is_zero(self) -> bool {
        self.num == 0
    }
    fn zero() -> Rat {
        Rat { num: 0, den: 1 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Form {
    constant: Rat,
    terms: BTreeMap<String, Rat>,
}

fn parse_form_tokens(tokens: &[&str]) -> Form {
    assert!(!tokens.is_empty(), "empty form");
    let constant = Rat::parse(tokens[0]);
    let mut terms = BTreeMap::new();
    for token in &tokens[1..] {
        let (atom, rat) = token
            .split_once('=')
            .unwrap_or_else(|| panic!("bad form token {token}"));
        terms.insert(atom.to_string(), Rat::parse(rat));
    }
    Form { constant, terms }
}

fn parse_form_text(text: &str) -> Form {
    let tokens: Vec<&str> = text.split(' ').collect();
    parse_form_tokens(&tokens)
}

fn form_dot(v: &BTreeMap<String, Rat>, form: &Form) -> Rat {
    let mut total = form.constant.mul(*v.get("const").unwrap_or(&Rat::zero()));
    for (atom, coeff) in &form.terms {
        total = total.add(coeff.mul(*v.get(atom).unwrap_or(&Rat::zero())));
    }
    total
}

fn scale_form(factor: Rat, form: &Form) -> Form {
    Form {
        constant: factor.mul(form.constant),
        terms: form
            .terms
            .iter()
            .map(|(atom, coeff)| (atom.clone(), factor.mul(*coeff)))
            .collect(),
    }
}

fn add_forms(left: &Form, right: &Form) -> Form {
    let constant = left.constant.add(right.constant);
    let mut terms = left.terms.clone();
    for (atom, coeff) in &right.terms {
        let existing = *terms.get(atom).unwrap_or(&Rat::zero());
        terms.insert(atom.clone(), existing.add(*coeff));
    }
    let terms = terms
        .into_iter()
        .filter(|(_, coeff)| !coeff.is_zero())
        .collect();
    Form { constant, terms }
}

#[track_caller]
fn assert_forms_equal(left: &Form, right: &Form) {
    assert_eq!(left.constant, right.constant, "constant mismatch");
    let atoms: BTreeSet<&String> = left.terms.keys().chain(right.terms.keys()).collect();
    for atom in atoms {
        let l = *left.terms.get(atom).unwrap_or(&Rat::zero());
        let r = *right.terms.get(atom).unwrap_or(&Rat::zero());
        assert_eq!(l, r, "atom {atom}");
    }
}

fn parse_system_forms(path: &Path) -> (Form, Vec<Form>) {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let lines: Vec<&str> = text.lines().collect();
    let target_tokens: Vec<&str> = lines[3].split(' ').skip(1).collect();
    let target = parse_form_tokens(&target_tokens);
    let facts = lines[4..]
        .iter()
        .filter(|line| line.starts_with("fact="))
        .map(|line| parse_form_tokens(&line.split(' ').skip(1).collect::<Vec<_>>()))
        .collect();
    (target, facts)
}

fn parse_semantics_facts(path: &Path) -> Vec<Form> {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    text.lines()
        .filter(|line| line.starts_with("fact="))
        .map(|line| parse_form_tokens(&line.split(' ').skip(1).collect::<Vec<_>>()))
        .collect()
}

fn parse_witness(text: &str) -> BTreeMap<String, Rat> {
    let body = text
        .split_once("v = ")
        .map(|(_, rest)| rest)
        .unwrap_or_else(|| panic!("witness missing v =: {text}"))
        .split_once(" ; e^T v = ")
        .map(|(body, _)| body)
        .unwrap_or_else(|| panic!("witness missing e^T v =: {text}"));
    if body == "0" {
        return BTreeMap::new();
    }
    let mut vector = BTreeMap::new();
    for token in body.split(' ') {
        let (atom, rat) = token
            .split_once('=')
            .unwrap_or_else(|| panic!("bad witness token {token}"));
        vector.insert(atom.to_string(), Rat::parse(rat));
    }
    vector
}

struct ParsedCertificate {
    scale: Rat,
    target: Form,
    facts: Vec<Form>,
    coeffs: Vec<i128>,
    digest: String,
    payload: String,
}

fn parse_certificate(text: &str) -> ParsedCertificate {
    let lines: Vec<&str> = text.lines().collect();
    let scale = Rat::parse(
        lines[2]
            .split_once('=')
            .map(|(_, value)| value)
            .expect("scale line"),
    );
    let target = parse_form_tokens(&lines[3].split(' ').skip(1).collect::<Vec<_>>());
    let facts = lines
        .iter()
        .filter(|line| line.starts_with("fact="))
        .map(|line| parse_form_tokens(&line.split(' ').skip(1).collect::<Vec<_>>()))
        .collect();
    let coeffs = lines
        .iter()
        .filter(|line| line.starts_with("coeff="))
        .map(|line| {
            line.split_once(' ')
                .map(|(_, value)| value)
                .expect("coeff line")
                .trim()
                .parse::<i128>()
                .expect("integer coeff")
        })
        .collect();
    let digest = lines
        .last()
        .and_then(|line| line.split_once(DIGEST_PREFIX))
        .map(|(_, value)| value.to_string())
        .expect("digest line");
    let payload_start = text.rfind(DIGEST_PREFIX).expect("digest marker");
    let payload = text[..payload_start].to_string();
    ParsedCertificate {
        scale,
        target,
        facts,
        coeffs,
        digest,
        payload,
    }
}

struct Binaries {
    _tmp: TempDir,
    incremental: PathBuf,
    native: PathBuf,
}

fn binaries() -> &'static Binaries {
    static BINARIES: OnceLock<Binaries> = OnceLock::new();
    BINARIES.get_or_init(|| {
        let tmp = TempDir::new("dsfb-bin");
        let incremental = tmp.path().join("incremental_dsfb");
        let native = tmp.path().join("native_arith_check");
        compile_rust(
            &repo_root().join("tools/incremental_dsfb.rs"),
            &incremental,
            false,
        );
        compile_rust(
            &repo_root().join("tools/native_arith_check.rs"),
            &native,
            false,
        );
        Binaries {
            _tmp: tmp,
            incremental,
            native,
        }
    })
}

fn fixtures_dir() -> PathBuf {
    repo_root().join("research/fixtures/dsfb-discovery")
}

fn system_path() -> PathBuf {
    fixtures_dir().join("folded_correction.system")
}

fn semantics_path() -> PathBuf {
    fixtures_dir().join("folded_correction.semantics")
}

fn relationships_path() -> PathBuf {
    fixtures_dir().join("folded_correction.relationships")
}

struct DiscoverOptions<'a> {
    system: &'a Path,
    semantics: &'a Path,
    relationships: &'a Path,
    schedule: &'a str,
    extra: &'a [String],
}

fn run_discover(options: &DiscoverOptions<'_>) -> Run {
    let mut args: Vec<String> = vec![
        binaries().incremental.to_string_lossy().into_owned(),
        "discover".to_string(),
        options.system.to_string_lossy().into_owned(),
        "--semantics".to_string(),
        options.semantics.to_string_lossy().into_owned(),
        "--relationships".to_string(),
        options.relationships.to_string_lossy().into_owned(),
        "--schedule".to_string(),
        options.schedule.to_string(),
    ];
    args.extend(options.extra.iter().cloned());
    run_args(&args, &repo_root(), &[])
}

fn default_discover(extra: &[String]) -> Run {
    run_discover(&DiscoverOptions {
        system: &system_path(),
        semantics: &semantics_path(),
        relationships: &relationships_path(),
        schedule: "cost",
        extra,
    })
}

fn run_json(options: &DiscoverOptions<'_>) -> (Run, J) {
    let result = run_discover(options);
    assert!(
        !result.stdout.trim().is_empty(),
        "empty stdout; stderr: {}",
        result.stderr
    );
    let data = parse_j(&result.stdout);
    (result, data)
}

fn default_json(extra: &[String]) -> (Run, J) {
    run_json(&DiscoverOptions {
        system: &system_path(),
        semantics: &semantics_path(),
        relationships: &relationships_path(),
        schedule: "cost",
        extra,
    })
}

fn run_native(args: &[String]) -> Run {
    let mut full = vec![binaries().native.to_string_lossy().into_owned()];
    full.extend(args.iter().cloned());
    run_args(&full, &repo_root(), &[])
}

fn write_tmp(tmp: &Path, name: &str, text: &str) -> PathBuf {
    let path = tmp.join(name);
    fs::write(&path, text).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    path
}

fn candidate_id(value: &J) -> String {
    format!(
        "c{}",
        value
            .as_i64()
            .unwrap_or_else(|| panic!("candidate is not an integer: {value:?}"))
    )
}

#[test]
fn discovery_instance_obstruction_validation_and_native_verification() {
    let tmp = TempDir::new("dsfb-main");
    let cert_path = tmp.path().join("folded_correction.cert");
    let (result, data) = default_json(&[
        "--out".to_string(),
        cert_path.to_string_lossy().into_owned(),
        "--json".to_string(),
    ]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(j_path(&data, &["success"]).as_bool(), Some(true));
    assert_eq!(j_path(&data, &["initial_in_span"]).as_bool(), Some(false));
    assert!(matches!(j_path(&data, &["refusal"]), J::Null));
    assert_eq!(
        j_str(&data, &["semantics", "source"]),
        "synthetic-limb-fold-v1"
    );
    assert_eq!(j_i64(&data, &["semantics", "facts"]), 13);
    assert_eq!(j_i64(&data, &["semantics", "nonnegativity_witnesses"]), 2);
    assert_eq!(
        j_str_array(&data, &["accepted"]),
        vec!["c7", "c8", "c9", "c10", "c11"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
    assert!(j_arr(&data, &["removed_by_minimisation"]).is_empty());
    assert_eq!(
        j_path(&data, &["final", "target_in_span"]).as_bool(),
        Some(true)
    );
    assert_eq!(
        j_path(&data, &["final", "required_each"]).as_bool(),
        Some(true)
    );
    assert_eq!(j_arr(&data, &["final", "removal_witnesses"]).len(), 5);

    // 1. Independently verify the exact initial obstruction witness.
    let obstruction = j_path(&data, &["initial_obstruction"]);
    assert_eq!(
        j_path(obstruction, &["exact_A_v_zero_and_e_dot_v_one"]).as_bool(),
        Some(true)
    );
    let (target_form, base_forms) = parse_system_forms(&system_path());
    let witness = parse_witness(j_str(obstruction, &["witness"]));
    for fact in &base_forms {
        assert_eq!(form_dot(&witness, fact), Rat::zero(), "A v = 0 failed");
    }
    assert_eq!(
        form_dot(&witness, &target_form),
        Rat::int(1),
        "e^T v = 1 failed"
    );

    // 2. Independently verify every adopted relationship is exactly entailed.
    let semantics_facts = parse_semantics_facts(&semantics_path());
    let mut kinds: BTreeMap<String, String> = BTreeMap::new();
    for relationship in j_arr(&data, &["relationships"]) {
        kinds.insert(
            candidate_id(j_path(relationship, &["candidate"])),
            j_str(relationship, &["kind"]).to_string(),
        );
    }
    let expected_kinds: BTreeMap<String, String> = [
        ("c7", "carry_bound"),
        ("c8", "conditional_correction"),
        ("c9", "unit"),
        ("c10", "congruence"),
        ("c11", "carry_bound"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    assert_eq!(kinds, expected_kinds);
    let mut candidate_by_id: BTreeMap<String, &J> = BTreeMap::new();
    for entry in j_arr(&data, &["candidates"]) {
        candidate_by_id.insert(candidate_id(j_path(entry, &["candidate"])), entry);
    }
    for relationship in j_arr(&data, &["relationships"]) {
        let evidence = j_path(relationship, &["evidence"]);
        assert_eq!(
            j_path(evidence, &["identity_verified"]).as_bool(),
            Some(true)
        );
        assert_eq!(
            j_path(evidence, &["matrix_residual_verified"]).as_bool(),
            Some(true)
        );
        assert_eq!(j_i64(evidence, &["semantics_facts"]), 13);
        let relation_form = parse_form_text(j_str(relationship, &["relation"]));
        assert_eq!(
            j_i64(evidence, &["rank_facts"]),
            j_i64(evidence, &["rank_with_relation"])
        );
        let lhs = scale_form(Rat::parse(j_str(evidence, &["scale"])), &relation_form);
        let mut rhs = Form {
            constant: Rat::zero(),
            terms: BTreeMap::new(),
        };
        let mu = j_arr(evidence, &["mu"]);
        assert_eq!(mu.len(), semantics_facts.len());
        for (mu_token, fact) in mu.iter().zip(semantics_facts.iter()) {
            let token = mu_token.as_str().expect("mu token string");
            let mu_rat = Rat::int(
                token
                    .parse::<i128>()
                    .unwrap_or_else(|_| panic!("bad mu {token}")),
            );
            rhs = add_forms(&rhs, &scale_form(mu_rat, fact));
        }
        assert_forms_equal(&lhs, &rhs);
        assert_ne!(j_str(relationship, &["obstruction_dot"]), "0/1");
        if j_str(relationship, &["kind"]) == "carry_bound" {
            let range = j_path(relationship, &["range_witness"]);
            assert!(!matches!(range, J::Null));
            assert_eq!(j_str(range, &["lower"]), "0/1");
        } else {
            assert!(matches!(j_path(relationship, &["range_witness"]), J::Null));
        }
    }

    // 3. Relevance rejection and refusal despite nonzero relevance.
    let c0 = candidate_by_id["c0"];
    assert_eq!(j_path(c0, &["validated"]).as_bool(), Some(false));
    assert_eq!(j_str(c0, &["refusal", "kind"]), "false_under_facts");
    assert_eq!(j_str(c0, &["first_obstruction_dot"]), "1/1");
    assert_eq!(j_str(c0, &["status"]), "refused");
    for id in ["c1", "c2"] {
        let entry = candidate_by_id[id];
        assert_eq!(j_str(entry, &["status"]), "irrelevant");
        assert_eq!(j_path(entry, &["validated"]).as_bool(), Some(true));
        assert_eq!(j_str(entry, &["first_obstruction_dot"]), "0/1");
    }
    let expected_refusals = [
        ("c3", "needs_nonnegativity_witness"),
        ("c4", "nonlinear_term"),
        ("c5", "needs_quotient_witness"),
        ("c6", "uncertified_recurrence"),
        ("c12", "needs_nonnegativity_witness"),
        ("c13", "invalid_candidate"),
        ("c14", "not_entailed"),
    ];
    for (id, kind) in expected_refusals {
        let entry = candidate_by_id[id];
        assert_eq!(j_path(entry, &["validated"]).as_bool(), Some(false), "{id}");
        assert!(!matches!(j_path(entry, &["refusal"]), J::Null), "{id}");
        assert_eq!(j_str(entry, &["refusal", "kind"]), kind, "{id}");
    }
    assert_eq!(
        j_str(candidate_by_id["c12"], &["first_obstruction_dot"]),
        "1/1"
    );
    for step in j_arr(&data, &["steps"]) {
        assert!(!matches!(j_path(step, &["selected"]), J::Null));
        assert_ne!(j_str(step, &["selected_dot"]), "0/1");
        for evaluation in j_arr(step, &["evaluations"]) {
            let id = candidate_id(j_path(evaluation, &["candidate"]));
            if j_str(evaluation, &["outcome"]) == "irrelevant" {
                assert_eq!(j_str(evaluation, &["dot"]), "0/1");
            }
            if j_path(candidate_by_id[&id], &["validated"]).as_bool() == Some(false) {
                assert_eq!(j_str(evaluation, &["outcome"]), "refused");
            }
        }
    }

    // 4. Independently verify each removal witness.
    let cert_text = fs::read_to_string(&cert_path).expect("read certificate");
    let cert = parse_certificate(&cert_text);
    let digest = sha256::hex(cert.payload.as_bytes());
    assert_eq!(digest, cert.digest);
    assert_eq!(cert.digest, j_str(&data, &["certificate", "digest"]));
    let mut relationship_forms: BTreeMap<i64, Form> = BTreeMap::new();
    for relation in j_arr(&data, &["relationships"]) {
        let candidate = j_path(relation, &["candidate"])
            .as_i64()
            .expect("candidate index");
        relationship_forms.insert(candidate, parse_form_text(j_str(relation, &["relation"])));
    }
    for item in j_arr(&data, &["final", "removal_witnesses"]) {
        let candidate_str = j_str(item, &["candidate"]);
        let candidate_index: i64 = candidate_str
            .strip_prefix('c')
            .and_then(|rest| rest.parse().ok())
            .expect("candidate cN");
        let removal_witness = parse_witness(j_str(item, &["witness"]));
        assert_eq!(form_dot(&removal_witness, &target_form), Rat::int(1));
        let relation = j_arr(&data, &["relationships"])
            .iter()
            .find(|relation| j_path(relation, &["candidate"]).as_i64() == Some(candidate_index))
            .expect("relationship for removal witness");
        let removed_form = parse_form_text(j_str(relation, &["relation"]));
        for fact in &cert.facts {
            if *fact == removed_form {
                continue;
            }
            assert_eq!(form_dot(&removal_witness, fact), Rat::zero());
        }
    }

    // 5. Independently verify the final scaled identity and replay it natively.
    let mut lhs = scale_form(cert.scale, &cert.target);
    let mut rhs = Form {
        constant: Rat::zero(),
        terms: BTreeMap::new(),
    };
    assert_eq!(cert.coeffs.len(), cert.facts.len());
    for (mu_int, fact) in cert.coeffs.iter().zip(cert.facts.iter()) {
        rhs = add_forms(&rhs, &scale_form(Rat::int(*mu_int), fact));
    }
    assert_forms_equal(&lhs, &rhs);
    lhs = Form {
        constant: Rat::zero(),
        terms: BTreeMap::new(),
    };
    let _ = lhs;
    assert_eq!(
        j_path(&data, &["certificate", "verified"]).as_bool(),
        Some(true)
    );
    assert_eq!(j_i64(&data, &["certificate", "nonzero_coeffs"]), 5);
    assert_eq!(j_i64(&data, &["certificate", "fact_count"]), 7);
    let native = run_native(&[
        "verify".to_string(),
        cert_path.to_string_lossy().into_owned(),
    ]);
    assert_eq!(native.code, 0, "{}", native.stderr);
    assert!(native.stdout.contains("VERIFIED"), "{}", native.stdout);
    assert!(
        native.stdout.contains(&format!("digest={}", cert.digest)),
        "{}",
        native.stdout
    );

    // Tampered certificate with a re-sealed digest is refused natively.
    let tampered_payload = cert.payload.replacen("coeff=f2 1\n", "coeff=f2 2\n", 1);
    assert_ne!(tampered_payload, cert.payload);
    let tampered_digest = sha256::hex(tampered_payload.as_bytes());
    let tampered_path = write_tmp(
        tmp.path(),
        "tampered.cert",
        &format!("{tampered_payload}{DIGEST_PREFIX}{tampered_digest}\n"),
    );
    let tampered = run_native(&[
        "verify".to_string(),
        tampered_path.to_string_lossy().into_owned(),
    ]);
    assert_ne!(tampered.code, 0);
    assert!(tampered.stderr.contains("REFUSED"), "{}", tampered.stderr);
}

#[test]
fn discovery_output_and_certificate_are_deterministic() {
    let tmp = TempDir::new("dsfb-det");
    let first_cert = tmp.path().join("first.cert");
    let second_cert = tmp.path().join("second.cert");
    let first = default_discover(&[
        "--out".to_string(),
        first_cert.to_string_lossy().into_owned(),
        "--json".to_string(),
    ]);
    let second = default_discover(&[
        "--out".to_string(),
        second_cert.to_string_lossy().into_owned(),
        "--json".to_string(),
    ]);
    assert_eq!(first.code, 0, "{}", first.stderr);
    assert_eq!(second.code, 0, "{}", second.stderr);
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(
        fs::read(&first_cert).unwrap(),
        fs::read(&second_cert).unwrap()
    );
    for schedule in ["input", "cost", "effect", "ratio"] {
        let extra = vec!["--json".to_string()];
        let (result, data) = run_json(&DiscoverOptions {
            system: &system_path(),
            semantics: &semantics_path(),
            relationships: &relationships_path(),
            schedule,
            extra: &extra,
        });
        assert_eq!(result.code, 0, "{schedule}: {}", result.stderr);
        assert_eq!(
            j_path(&data, &["success"]).as_bool(),
            Some(true),
            "{schedule}"
        );
        assert_eq!(
            j_str_array(&data, &["accepted"]),
            vec!["c7", "c8", "c9", "c10", "c11"]
                .into_iter()
                .map(str::to_string)
                .collect::<Vec<_>>(),
            "{schedule}"
        );
        assert_eq!(
            j_path(&data, &["final", "required_each"]).as_bool(),
            Some(true),
            "{schedule}"
        );
    }
}

#[test]
fn unsound_candidate_with_nonzero_relevance_is_refused_and_obstructed() {
    let tmp = TempDir::new("dsfb-unsound");
    let relationships = write_tmp(
        tmp.path(),
        "unsound_only.relationships",
        "tekmerion-dsfb-relationships/v1\n\
claim=obstruction-directed-relationship-candidates\n\
count=2\n\
relationship=c0 cost=1 source=synthetic-limb-fold-v1 kind=unit atom=c\n\
relationship=c1 cost=1 source=synthetic-limb-fold-v1 kind=unit atom=ghost\n",
    );
    let cert_path = tmp.path().join("no_cert.cert");
    let extra = vec![
        "--out".to_string(),
        cert_path.to_string_lossy().into_owned(),
        "--json".to_string(),
    ];
    let (result, data) = run_json(&DiscoverOptions {
        system: &system_path(),
        semantics: &semantics_path(),
        relationships: &relationships,
        schedule: "cost",
        extra: &extra,
    });
    assert_eq!(result.code, 1, "{}", result.stderr);
    assert_eq!(j_path(&data, &["success"]).as_bool(), Some(false));
    assert_eq!(j_path(&data, &["initial_in_span"]).as_bool(), Some(false));
    assert!(matches!(j_path(&data, &["certificate"]), J::Null));
    assert!(!cert_path.exists());
    assert_eq!(j_str(&data, &["refusal", "kind"]), "obstructed");
    assert!(j_str(&data, &["refusal", "message"]).contains("v ="));
    assert!(j_arr(&data, &["accepted"]).is_empty());
    let mut candidates: BTreeMap<String, &J> = BTreeMap::new();
    for entry in j_arr(&data, &["candidates"]) {
        candidates.insert(candidate_id(j_path(entry, &["candidate"])), entry);
    }
    assert_eq!(
        j_str(candidates["c0"], &["refusal", "kind"]),
        "false_under_facts"
    );
    assert_eq!(j_str(candidates["c0"], &["first_obstruction_dot"]), "1/1");
    assert_eq!(j_str(candidates["c1"], &["status"]), "irrelevant");
    assert_eq!(j_str(candidates["c1"], &["first_obstruction_dot"]), "0/1");
    let steps = j_arr(&data, &["steps"]);
    let last_step = steps.last().expect("at least one step");
    assert!(matches!(j_path(last_step, &["selected"]), J::Null));
    let mut outcomes: BTreeMap<i64, (String, String)> = BTreeMap::new();
    for evaluation in j_arr(last_step, &["evaluations"]) {
        outcomes.insert(
            j_path(evaluation, &["candidate"])
                .as_i64()
                .expect("candidate index"),
            (
                j_str(evaluation, &["outcome"]).to_string(),
                j_str(evaluation, &["dot"]).to_string(),
            ),
        );
    }
    assert_eq!(
        outcomes.get(&0),
        Some(&("refused".to_string(), "1/1".to_string()))
    );
    assert_eq!(
        outcomes.get(&1),
        Some(&("irrelevant".to_string(), "0/1".to_string()))
    );
}

#[test]
fn adversarial_malformed_inputs_are_refused() {
    let tmp = TempDir::new("dsfb-bad");
    let good_semantics = fs::read_to_string(semantics_path()).unwrap();
    let good_relationships = fs::read_to_string(relationships_path()).unwrap();
    let good_system = fs::read_to_string(system_path()).unwrap();

    let replace = |text: &str, old: &str, new: &str| -> String {
        assert!(text.contains(old), "source text missing {old:?}");
        text.replacen(old, new, 1)
    };
    let mut bad_semantics: Vec<(&str, String)> = Vec::new();
    bad_semantics.push(("crlf", good_semantics.replace('\n', "\r\n")));
    bad_semantics.push((
        "missing_newline",
        good_semantics.trim_end_matches('\n').to_string(),
    ));
    bad_semantics.push((
        "bad_header",
        replace(
            &good_semantics,
            "tekmerion-dsfb-semantics/v1",
            "tekmerion-dsfb-semantics/v2",
        ),
    ));
    bad_semantics.push((
        "bad_claim",
        replace(
            &good_semantics,
            "claim=declared-machine-semantics",
            "claim=other",
        ),
    ));
    bad_semantics.push((
        "bad_source",
        replace(
            &good_semantics,
            "source=synthetic-limb-fold-v1",
            "source=bad source",
        ),
    ));
    bad_semantics.push((
        "fact_count_mismatch",
        replace(&good_semantics, "facts=13", "facts=14"),
    ));
    bad_semantics.push((
        "nonneg_count_mismatch",
        replace(&good_semantics, "nonneg=2", "nonneg=1"),
    ));
    bad_semantics.push((
        "bad_fact_id",
        replace(&good_semantics, "fact=s0", "fact=s1"),
    ));
    bad_semantics.push((
        "unsorted_atoms",
        replace(
            &good_semantics,
            "fact=s0 -7/1 c=1/1 x_c=1/1",
            "fact=s0 -7/1 x_c=1/1 c=1/1",
        ),
    ));
    bad_semantics.push((
        "noncanonical_rat",
        replace(&good_semantics, "lower=0/1", "lower=0/2"),
    ));
    bad_semantics.push((
        "negative_zero",
        replace(&good_semantics, "0/1 d=1/1", "-0/1 d=1/1"),
    ));
    bad_semantics.push((
        "duplicate_nonneg",
        replace(
            &good_semantics,
            "nonneg=n1 atom=qr lower=0/1 source=quotient_range",
            "nonneg=n1 atom=cr lower=1/1 source=quotient_range",
        ),
    ));
    bad_semantics.push((
        "bad_nonneg_id",
        replace(&good_semantics, "nonneg=n1", "nonneg=n2"),
    ));
    bad_semantics.push((
        "tab_whitespace",
        replace(&good_semantics, "nonneg=n0 atom=cr", "nonneg=n0\tatom=cr"),
    ));
    bad_semantics.push((
        "inconsistent_facts",
        "tekmerion-dsfb-semantics/v1\n\
claim=declared-machine-semantics\n\
source=inconsistent\n\
facts=2\n\
fact=s0 -1/1 x=1/1\n\
fact=s1 0/1 x=1/1\n\
nonneg=0\n"
            .to_string(),
    ));
    let mut bad_relationships: Vec<(&str, String)> = Vec::new();
    bad_relationships.push(("crlf", good_relationships.replace('\n', "\r\n")));
    bad_relationships.push((
        "missing_newline",
        good_relationships.trim_end_matches('\n').to_string(),
    ));
    bad_relationships.push((
        "bad_header",
        replace(
            &good_relationships,
            "tekmerion-dsfb-relationships/v1",
            "tekmerion-dsfb-relationships/v2",
        ),
    ));
    bad_relationships.push((
        "bad_claim",
        replace(
            &good_relationships,
            "claim=obstruction-directed-relationship-candidates",
            "claim=other",
        ),
    ));
    bad_relationships.push((
        "count_mismatch",
        replace(&good_relationships, "count=15", "count=14"),
    ));
    bad_relationships.push((
        "bad_id",
        replace(&good_relationships, "relationship=c0", "relationship=c1"),
    ));
    bad_relationships.push((
        "zero_cost",
        replace(&good_relationships, "c0 cost=1", "c0 cost=0"),
    ));
    bad_relationships.push((
        "leading_zero_cost",
        replace(&good_relationships, "c0 cost=1", "c0 cost=01"),
    ));
    bad_relationships.push((
        "missing_field",
        replace(&good_relationships, "kind=unit atom=c", "kind=unit"),
    ));
    bad_relationships.push((
        "trailing_field",
        replace(
            &good_relationships,
            "kind=unit atom=c",
            "kind=unit atom=c extra=1",
        ),
    ));
    bad_relationships.push((
        "unknown_kind",
        replace(
            &good_relationships,
            "kind=unit atom=c",
            "kind=mystery atom=c",
        ),
    ));
    bad_relationships.push((
        "bad_atom",
        replace(
            &good_relationships,
            "kind=unit atom=c",
            "kind=unit atom=1bad",
        ),
    ));
    bad_relationships.push((
        "bad_rational",
        replace(&good_relationships, "modulus=11/1", "modulus=11/0"),
    ));
    bad_relationships.push((
        "noncanonical_rational",
        replace(&good_relationships, "modulus=11/1", "modulus=22/2"),
    ));
    bad_relationships.push((
        "duplicate_space",
        replace(&good_relationships, "cost=1 source", "cost=1  source"),
    ));

    let good_semantics_path = write_tmp(tmp.path(), "good.semantics", &good_semantics);
    let good_relationships_path = write_tmp(tmp.path(), "good.relationships", &good_relationships);
    let good_system_path = write_tmp(tmp.path(), "good.system", &good_system);

    for (name, text) in &bad_semantics {
        let path = write_tmp(tmp.path(), &format!("bad_{name}.semantics"), text);
        let result = run_discover(&DiscoverOptions {
            system: &good_system_path,
            semantics: &path,
            relationships: &good_relationships_path,
            schedule: "cost",
            extra: &["--json".to_string()],
        });
        assert_ne!(result.code, 0, "{name}");
        assert!(
            result.stderr.contains("REFUSED"),
            "{name}: {}",
            result.stderr
        );
    }
    for (name, text) in &bad_relationships {
        let path = write_tmp(tmp.path(), &format!("bad_{name}.relationships"), text);
        let result = run_discover(&DiscoverOptions {
            system: &good_system_path,
            semantics: &good_semantics_path,
            relationships: &path,
            schedule: "cost",
            extra: &["--json".to_string()],
        });
        assert_ne!(result.code, 0, "{name}");
        assert!(
            result.stderr.contains("REFUSED"),
            "{name}: {}",
            result.stderr
        );
    }
    let missing_file = run_discover(&DiscoverOptions {
        system: &tmp.path().join("missing.system"),
        semantics: &semantics_path(),
        relationships: &relationships_path(),
        schedule: "cost",
        extra: &["--json".to_string()],
    });
    assert_ne!(missing_file.code, 0);
    assert!(
        missing_file.stderr.contains("REFUSED"),
        "{}",
        missing_file.stderr
    );

    let missing_semantics = run_args(
        &[
            binaries().incremental.to_string_lossy().into_owned(),
            "discover".to_string(),
            system_path().to_string_lossy().into_owned(),
            "--relationships".to_string(),
            relationships_path().to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_ne!(missing_semantics.code, 0);
    assert!(
        missing_semantics.stderr.contains("REFUSED"),
        "{}",
        missing_semantics.stderr
    );

    let unknown_schedule = run_discover(&DiscoverOptions {
        system: &system_path(),
        semantics: &semantics_path(),
        relationships: &relationships_path(),
        schedule: "nope",
        extra: &["--json".to_string()],
    });
    assert_ne!(unknown_schedule.code, 0);
    assert!(
        unknown_schedule.stderr.contains("REFUSED"),
        "{}",
        unknown_schedule.stderr
    );

    let budget = default_json(&[
        "--max-steps".to_string(),
        "1".to_string(),
        "--json".to_string(),
    ]);
    assert_eq!(budget.0.code, 1, "{}", budget.0.stderr);
    assert_eq!(j_path(&budget.1, &["success"]).as_bool(), Some(false));
    assert_eq!(j_str(&budget.1, &["refusal", "kind"]), "exhausted");
    assert!(matches!(j_path(&budget.1, &["certificate"]), J::Null));
}
