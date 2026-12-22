//! Ported `tests/test_product_lattice.py` (T11.131.8f).
//!
//! Exercises the native `product_lattice` / `product_lattice_fixtures` binaries
//! and library over committed fixtures and bounded temporary copies. No Python
//! runtime, no network, no kernel run.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use tekmerion::tools::product_lattice as pl;

use crate::support::*;

const RESULTS_REL: &str = "research/receipts/xcii742-product-lattice-results.json";
const FIXTURE_ROOT: &str = "research/dev-corpus/product-lattice";

fn report() -> tekmerion::tools::py_json::J {
    parse_j_file(&repo_root().join(RESULTS_REL))
}

fn fixture_rec<'a>(
    report: &'a tekmerion::tools::py_json::J,
    path: &str,
) -> &'a tekmerion::tools::py_json::J {
    report
        .get("fixtures")
        .and_then(|v| v.as_arr())
        .expect("fixtures array")
        .iter()
        .find(|rec| rec.get_str("path") == Some(path))
        .unwrap_or_else(|| panic!("missing fixture record {path}"))
}

fn j_str_list(value: &tekmerion::tools::py_json::J, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(|v| v.as_arr())
        .map(|items| {
            items
                .iter()
                .map(|item| match item {
                    tekmerion::tools::py_json::J::Str(s) => s.clone(),
                    _ => String::new(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn j_path<'a>(value: &'a tekmerion::tools::py_json::J, path: &[&str]) -> &'a tekmerion::tools::py_json::J {
    let mut cur = value;
    for key in path {
        cur = cur
            .get(key)
            .unwrap_or_else(|| panic!("missing path {}", path.join(".")));
    }
    cur
}

fn j_int(value: &tekmerion::tools::py_json::J, path: &[&str]) -> i64 {
    j_path(value, path).as_i64().expect("integer")
}

fn j_bool(value: &tekmerion::tools::py_json::J, path: &[&str]) -> bool {
    j_path(value, path).as_bool().expect("bool")
}

fn j_text(value: &tekmerion::tools::py_json::J, path: &[&str]) -> String {
    j_path(value, path).as_str().unwrap_or("").to_string()
}

fn j_obj_strings_to_i64(
    value: &tekmerion::tools::py_json::J,
    path: &[&str],
) -> BTreeMap<String, i64> {
    j_path(value, path)
        .as_obj()
        .expect("object")
        .iter()
        .map(|(k, v)| (k.clone(), v.as_i64().expect("integer")))
        .collect()
}

#[test]
fn fixture_generator_committed_bytes() {
    let run = run_bin_strings(
        "product_lattice_fixtures",
        &["--check"],
        &repo_root(),
        &[],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    assert!(run.stdout.contains("product_lattice_fixtures: OK"), "{}", run.stdout);
}

#[test]
fn report_check_passes_and_summary_counts() {
    let run = run_bin_strings("product_lattice", &["--check"], &repo_root(), &[]);
    assert_eq!(run.code, 0, "{}", run.combined());
    assert!(run.stdout.contains("product_lattice: OK"), "{}", run.stdout);
    let doc = report();
    assert_eq!(j_int(&doc, &["summary", "fixtures_total"]), 30);
    assert_eq!(j_int(&doc, &["summary", "recognized"]), 16);
    assert_eq!(j_int(&doc, &["summary", "refused"]), 14);
    assert_eq!(
        j_obj_strings_to_i64(&doc, &["summary", "schedules"]),
        BTreeMap::from([
            ("comba".to_string(), 2),
            ("independent_carry".to_string(), 1),
            ("interleaved".to_string(), 1),
            ("schoolbook".to_string(), 12),
        ])
    );
    assert_eq!(
        j_obj_strings_to_i64(&doc, &["summary", "architectures"]),
        BTreeMap::from([("arm64".to_string(), 15), ("x86_64".to_string(), 1)])
    );
    assert_eq!(
        j_obj_strings_to_i64(&doc, &["summary", "lattice_kinds"]),
        BTreeMap::from([("rectangular".to_string(), 14), ("square".to_string(), 2)])
    );
}

#[test]
fn positive_fixtures_schedules_and_equivalence() {
    let doc = report();
    let expected: [(&str, &str, &str, &[i64]); 7] = [
        (
            "research/dev-corpus/product-lattice/schoolbook_arm_n3.S",
            "schoolbook",
            "rectangular",
            &[3, 3],
        ),
        (
            "research/dev-corpus/product-lattice/schoolbook_arm_n3_altreg.S",
            "schoolbook",
            "rectangular",
            &[3, 3],
        ),
        (
            "research/dev-corpus/product-lattice/schoolbook_arm_n4.S",
            "schoolbook",
            "rectangular",
            &[4, 4],
        ),
        (
            "research/dev-corpus/product-lattice/comba_arm_n3.S",
            "comba",
            "rectangular",
            &[3, 3],
        ),
        (
            "research/dev-corpus/product-lattice/independent_carry_arm_n3.S",
            "independent_carry",
            "rectangular",
            &[3, 3],
        ),
        (
            "research/dev-corpus/product-lattice/interleaved_arm_n3.S",
            "interleaved",
            "rectangular",
            &[3, 3],
        ),
        (
            "research/dev-corpus/product-lattice/schoolbook_x86_n3.S",
            "schoolbook",
            "rectangular",
            &[3, 3],
        ),
    ];
    for (path, sched, kind, sizes) in expected {
        let rec = fixture_rec(&doc, path);
        assert_eq!(j_text(rec, &["status"]), "recognized", "{path}");
        assert_eq!(j_text(rec, &["schedule", "class"]), sched, "{path}");
        assert_eq!(j_text(rec, &["lattice", "kind"]), kind, "{path}");
        let got_sizes: Vec<i64> = j_path(rec, &["lattice", "sizes"])
            .as_arr()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        assert_eq!(got_sizes, sizes, "{path}");
        let n = sizes[0] * sizes[1];
        assert_eq!(j_int(rec, &["lattice", "term_count"]), n, "{path}");
        assert_eq!(j_int(rec, &["lattice", "weighted_term_count"]), n, "{path}");
        assert_eq!(j_int(rec, &["equivalence", "exact_numeric", "vectors"]), 16, "{path}");
        assert_eq!(j_int(rec, &["equivalence", "exact_numeric", "passed"]), 16, "{path}");
        assert_eq!(j_int(rec, &["equivalence", "exact_numeric", "failed"]), 0, "{path}");
        assert!(
            j_bool(rec, &["equivalence", "structural", "positions_consistent"]),
            "{path}"
        );
        assert!(j_bool(rec, &["equivalence", "structural", "output_checked"]), "{path}");
    }
}

#[test]
fn schedule_and_register_allocation_signature_equality() {
    let doc = report();
    let groups = doc
        .get("equivalent_groups")
        .and_then(|v| v.as_arr())
        .expect("equivalent_groups");
    let group = groups
        .iter()
        .find(|g| {
            j_str_list(g, "fixtures")
                .iter()
                .any(|f| f == "research/dev-corpus/product-lattice/schoolbook_arm_n3.S")
        })
        .expect("group containing schoolbook_arm_n3.S");
    let fixtures = j_str_list(group, "fixtures");
    let expected: BTreeSet<String> = [
        "research/dev-corpus/product-lattice/schoolbook_arm_n3.S",
        "research/dev-corpus/product-lattice/schoolbook_arm_n3_altreg.S",
        "research/dev-corpus/product-lattice/comba_arm_n3.S",
        "research/dev-corpus/product-lattice/independent_carry_arm_n3.S",
        "research/dev-corpus/product-lattice/interleaved_arm_n3.S",
        "research/dev-corpus/product-lattice/schoolbook_x86_n3.S",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(fixtures.iter().cloned().collect::<BTreeSet<_>>(), expected);
    let sig = j_text(group, &["signature_sha256"]);
    for path in fixtures {
        let rec = fixture_rec(&doc, &path);
        assert_eq!(
            j_text(rec, &["structure_signature", "sha256"]),
            sig,
            "{path}"
        );
    }
}

#[test]
fn mont_fixtures_embedded_product_lattice() {
    let doc = report();
    let madd = fixture_rec(&doc, "research/dev-corpus/mont/bignum_madd_dev_n4.S");
    assert_eq!(j_text(madd, &["status"]), "recognized");
    assert_eq!(j_text(madd, &["schedule", "class"]), "schoolbook");
    assert_eq!(j_text(madd, &["lattice", "kind"]), "rectangular");
    let sizes: Vec<i64> = j_path(madd, &["lattice", "sizes"])
        .as_arr()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    assert_eq!(sizes, vec![4, 4]);
    assert_eq!(j_int(madd, &["lattice", "term_count"]), 16);
    let addends = j_path(madd, &["lattice", "addends"]).as_arr().unwrap();
    assert_eq!(addends.len(), 1);
    assert_eq!(j_int(&addends[0], &["limbs"]), 4);
    let indices: Vec<i64> = j_path(&addends[0], &["indices"])
        .as_arr()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    assert_eq!(indices, vec![0, 1, 2, 3]);
    assert!(j_bool(madd, &["equivalence", "structural", "output_checked"]));
    assert_eq!(j_int(madd, &["equivalence", "exact_numeric", "passed"]), 16);

    for n in 4..10i64 {
        let path = format!("research/dev-corpus/mont/bignum_montmul_dev_n{n}.S");
        let rec = fixture_rec(&doc, &path);
        assert_eq!(j_text(rec, &["status"]), "recognized", "{path}");
        assert_eq!(j_text(rec, &["schedule", "class"]), "schoolbook", "{path}");
        assert_eq!(j_text(rec, &["lattice", "kind"]), "rectangular", "{path}");
        let sizes: Vec<i64> = j_path(rec, &["lattice", "sizes"])
            .as_arr()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        assert_eq!(sizes, vec![n, n], "{path}");
        assert_eq!(j_int(rec, &["lattice", "term_count"]), n * n, "{path}");
        assert_eq!(j_int(rec, &["lattice", "product_event_count"]), n * n, "{path}");
        assert!(j_path(rec, &["lattice", "addends"]).as_arr().unwrap().is_empty(), "{path}");
        assert!(
            !j_bool(rec, &["equivalence", "structural", "output_checked"]),
            "{path}"
        );
        assert_eq!(j_int(rec, &["equivalence", "exact_numeric", "passed"]), 16, "{path}");
    }
    let n4 = fixture_rec(&doc, "research/dev-corpus/mont/bignum_montmul_dev_n4.S");
    let school4 = fixture_rec(&doc, "research/dev-corpus/product-lattice/schoolbook_arm_n4.S");
    assert_eq!(
        j_text(n4, &["structure_signature", "sha256"]),
        j_text(school4, &["structure_signature", "sha256"])
    );
    assert_ne!(
        j_text(n4, &["structure_signature", "sha256"]),
        j_text(madd, &["structure_signature", "sha256"])
    );
}

#[test]
fn square_diagonal_and_doubled_cross_representation() {
    let doc = report();
    let upper = fixture_rec(&doc, "research/dev-corpus/product-lattice/square_arm_n3.S");
    let ordered = fixture_rec(&doc, "research/dev-corpus/product-lattice/square_ordered_arm_n3.S");
    for (rec, source) in [
        (upper, "single_product_doubled"),
        (ordered, "two_ordered_products"),
    ] {
        assert_eq!(j_text(rec, &["status"]), "recognized");
        assert_eq!(j_text(rec, &["lattice", "kind"]), "square");
        let sizes: Vec<i64> = j_path(rec, &["lattice", "sizes"])
            .as_arr()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        assert_eq!(sizes, vec![3]);
        assert_eq!(j_int(rec, &["lattice", "term_count"]), 6);
        assert_eq!(j_int(rec, &["lattice", "weighted_term_count"]), 9);
        let rep = j_path(rec, &["lattice", "square_representation"]);
        assert_eq!(j_text(rep, &["cross_source"]), source);
        let diag_factors: Vec<Vec<i64>> = j_path(rep, &["diagonal_terms"])
            .as_arr()
            .unwrap()
            .iter()
            .map(|t| {
                j_path(t, &["factors"])
                    .as_arr()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_i64().unwrap())
                    .collect()
            })
            .collect();
        assert_eq!(diag_factors, vec![vec![0, 0], vec![1, 1], vec![2, 2]]);
        let cross_factors: Vec<Vec<i64>> = j_path(rep, &["doubled_cross_terms"])
            .as_arr()
            .unwrap()
            .iter()
            .map(|t| {
                j_path(t, &["factors"])
                    .as_arr()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_i64().unwrap())
                    .collect()
            })
            .collect();
        assert_eq!(cross_factors, vec![vec![0, 1], vec![0, 2], vec![1, 2]]);
        assert!(j_path(rep, &["diagonal_terms"])
            .as_arr()
            .unwrap()
            .iter()
            .all(|t| j_int(t, &["weight"]) == 1));
        assert!(j_path(rep, &["doubled_cross_terms"])
            .as_arr()
            .unwrap()
            .iter()
            .all(|t| j_int(t, &["weight"]) == 2));
        assert_eq!(j_int(rec, &["equivalence", "exact_numeric", "passed"]), 16);
    }
    assert_eq!(
        j_text(upper, &["structure_signature", "sha256"]),
        j_text(ordered, &["structure_signature", "sha256"])
    );
}

#[test]
fn negative_and_adversarial_refusals() {
    let doc = report();
    let expected = [
        ("malformed_missing_operand.S", "MalformedInstruction"),
        ("unsupported_mnemonic.S", "UnsupportedMnemonic"),
        ("unaligned_load.S", "UnalignedLimbAccess"),
        ("no_lattice_product.S", "NoLatticeProduct"),
        ("incomplete_missing_term.S", "IncompleteLattice"),
        ("duplicate_term.S", "DuplicateTerm"),
        ("missing_high_half.S", "PartialProductWord"),
        ("diagonal_only.S", "IncompleteLattice"),
        ("mixed_families.S", "MixedFamilies"),
        ("noncontiguous_family.S", "NonContiguousFamilyIndices"),
        ("square_missing_double.S", "NumericEquivalenceFailed"),
        ("square_missing_cross.S", "IncompleteLattice"),
        ("adversarial_comment.S", "IncompleteLattice"),
        ("position_conflict.S", "PositionConflict"),
    ];
    for (name, code) in expected {
        let path = format!("research/dev-corpus/product-lattice/negative/{name}");
        let rec = fixture_rec(&doc, &path);
        assert_eq!(j_text(rec, &["status"]), "refused", "{path}");
        assert_eq!(j_text(rec, &["refusal", "code"]), code, "{path}");
    }
}

#[test]
fn refusal_summary_counts() {
    let doc = report();
    assert_eq!(
        j_obj_strings_to_i64(&doc, &["summary", "refusal_codes"]),
        BTreeMap::from([
            ("DuplicateTerm".to_string(), 1),
            ("IncompleteLattice".to_string(), 4),
            ("MalformedInstruction".to_string(), 1),
            ("MixedFamilies".to_string(), 1),
            ("NoLatticeProduct".to_string(), 1),
            ("NonContiguousFamilyIndices".to_string(), 1),
            ("NumericEquivalenceFailed".to_string(), 1),
            ("PartialProductWord".to_string(), 1),
            ("PositionConflict".to_string(), 1),
            ("UnalignedLimbAccess".to_string(), 1),
            ("UnsupportedMnemonic".to_string(), 1),
        ])
    );
}

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn collect_regs(text: &str) -> BTreeSet<String> {
    let bytes: Vec<char> = text.chars().collect();
    let mut out = BTreeSet::new();
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        if bytes[i] == 'x' && bytes[i + 1].is_ascii_digit() {
            let prev_ok = i == 0 || !is_word_char(bytes[i - 1]);
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            let next_ok = j >= bytes.len() || !is_word_char(bytes[j]);
            if prev_ok && next_ok {
                out.insert(bytes[i..j].iter().collect());
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn rename_regs(text: &str, mapping: &BTreeMap<String, String>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == 'x' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit() {
            let prev_ok = i == 0 || !is_word_char(chars[i - 1]);
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            let next_ok = j >= chars.len() || !is_word_char(chars[j]);
            if prev_ok && next_ok {
                let token: String = chars[i..j].iter().collect();
                out.push_str(mapping.get(&token).map(String::as_str).unwrap_or(&token));
                i = j;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[test]
fn register_rename_and_comment_strip_invariance() {
    let path = repo_root().join(FIXTURE_ROOT).join("schoolbook_arm_n3_altreg.S");
    let text = fs::read_to_string(&path).unwrap();
    let regs: Vec<String> = collect_regs(&text).into_iter().collect();
    let mut mapping = BTreeMap::new();
    for (i, reg) in regs.iter().enumerate() {
        mapping.insert(reg.clone(), regs[(i + 5) % regs.len()].clone());
    }
    let renamed = rename_regs(&text, &mapping);
    let stripped: String = renamed
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let before = pl::recognize_program(
        &pl::decode_text(&text, "orig").unwrap_or_else(|e| panic!("decode orig: {}", e.as_json().py_repr())),
    );
    let after = pl::recognize_program(
        &pl::decode_text(&stripped, "renamed")
            .unwrap_or_else(|e| panic!("decode renamed: {}", e.as_json().py_repr())),
    );
    assert_eq!(before.get_str("status"), Some("recognized"));
    assert_eq!(after.get_str("status"), Some("recognized"));
    assert_eq!(
        j_text(&before, &["structure_signature", "sha256"]),
        j_text(&after, &["structure_signature", "sha256"])
    );
    assert_eq!(
        j_text(&after, &["schedule", "class"]),
        j_text(&before, &["schedule", "class"])
    );
    let sizes_before = j_path(&before, &["lattice", "sizes"]).py_repr();
    let sizes_after = j_path(&after, &["lattice", "sizes"]).py_repr();
    assert_eq!(sizes_before, sizes_after);
}

fn function_slice<'a>(source: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
    let start = source
        .find(start_marker)
        .unwrap_or_else(|| panic!("missing {start_marker}"));
    let rest = &source[start..];
    let end = rest
        .find(end_marker)
        .unwrap_or_else(|| panic!("missing end marker {end_marker} in {start_marker}"));
    &rest[..end]
}

#[test]
fn no_register_or_task_specific_branch_in_recognizer() {
    let source = fs::read_to_string(repo_root().join("src/tools/product_lattice.rs")).unwrap();
    let slices = [
        function_slice(&source, "fn attach_product", "fn add_or_sub"),
        function_slice(&source, "fn add_or_sub", "fn run_op"),
        function_slice(&source, "fn schedule_features", "fn canonical_signature"),
        function_slice(&source, "fn canonical_signature", "fn recognize_program("),
        function_slice(&source, "fn recognize_program(", "fn recognize_program_inner"),
    ];
    let joined = slices.join("\n");
    let lowered = joined.to_lowercase();
    // Scan for a register token such as x0, x12 (word-boundary equivalent).
    let chars: Vec<char> = lowered.chars().collect();
    let mut has_reg = false;
    let mut i = 0usize;
    while i + 1 < chars.len() {
        if chars[i] == 'x' && chars[i + 1].is_ascii_digit() {
            let prev_ok = i == 0 || !is_word_char(chars[i - 1]);
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            let next_ok = j >= chars.len() || !is_word_char(chars[j]);
            if prev_ok && next_ok {
                has_reg = true;
                break;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    assert!(!has_reg, "recognizer embeds an xN register name");
    for forbidden in [
        "rax",
        "rdi",
        "schoolbook_arm",
        "bignum_madd",
        "bignum_montmul",
        "t11.116",
        "xcii742",
    ] {
        let mut found_word = false;
        for (idx, _) in lowered.match_indices(forbidden) {
            let before_ok = idx == 0
                || !is_word_char(lowered[..idx].chars().last().unwrap_or(' '));
            let after_idx = idx + forbidden.len();
            let after_ok = after_idx >= lowered.len()
                || !is_word_char(lowered[after_idx..].chars().next().unwrap_or(' '));
            if before_ok && after_ok {
                found_word = true;
                break;
            }
        }
        assert!(!found_word, "recognizer embeds forbidden token {forbidden}");
    }
}

#[test]
fn karatsuba_certification_and_refusals() {
    let doc = report();
    let k = doc.get("karatsuba").expect("karatsuba");
    assert_eq!(j_text(k, &["status"]), "certified");
    let cases = j_path(k, &["cases"]).as_arr().unwrap();
    assert_eq!(cases.len(), 5);
    for case in cases {
        assert!(j_bool(case, &["certified"]));
        assert_eq!(j_int(case, &["passed"]), j_int(case, &["vectors"]));
        assert_eq!(j_int(case, &["failed"]), 0);
        let identities = j_path(case, &["identities"]).as_obj().unwrap();
        let keys: BTreeSet<&str> = identities.iter().map(|(key, _)| key.as_str()).collect();
        assert!(keys.contains("decomposition"));
        assert!(keys.contains("recomposition"));
    }
    let refusals = j_path(k, &["refusals"]).as_arr().unwrap();
    assert_eq!(refusals.len(), 5);
    assert!(refusals
        .iter()
        .all(|r| j_text(r, &["status"]) == "refused"));
    let codes: Vec<String> = refusals
        .iter()
        .map(|r| j_text(r, &["refusal", "code"]))
        .collect();
    assert_eq!(
        codes,
        vec![
            "InvalidWidth",
            "InvalidWidth",
            "InvalidLimbCount",
            "InvalidSplit",
            "InvalidSplit",
        ]
    );
    let cert = pl::certify_karatsuba(64, 5, 2, 8, 0x742).expect("fresh karatsuba cert");
    assert_eq!(cert.get_bool("certified"), Some(true));
    assert_eq!(cert.get("passed").and_then(|v| v.as_i64()), Some(8));
}

#[test]
fn forbidden_human_proof_inputs_fail_closed() {
    for bad in [
        "/tmp/nonexistent/.bench/ml_files/foo.txt",
        "/tmp/nonexistent/.bench/toplevel-thms/x.ml",
        "/tmp/nonexistent/.bench/s2n-bignum/arm/proofs/top.ml",
        "/tmp/nonexistent/some_proof.ml",
    ] {
        let rec = pl::recognize_file(Path::new(bad));
        assert_eq!(rec.get_str("status"), Some("refused"), "{bad}");
        assert_eq!(
            j_text(&rec, &["refusal", "code"]),
            "ForbiddenInputPath",
            "{bad}"
        );
        assert!(rec.get("sha256").map(|v| v.is_null()).unwrap_or(false), "{bad}");
    }
}

#[test]
fn report_rebuild_is_byte_identical() {
    let tmp = TempDir::new("pl-rebuild");
    let root = tmp.path();
    for rel in [
        "research/dev-corpus/product-lattice",
        "research/dev-corpus/mont",
    ] {
        let src = repo_root().join(rel);
        let dst = root.join(rel);
        copy_dir(&src, &dst);
    }
    let run = run_bin_strings(
        "product_lattice",
        &[
            "--root",
            root.to_str().unwrap(),
            "--write-results",
            "out.json",
        ],
        root,
        &[],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    let out = root.join("out.json");
    let committed = fs::read(repo_root().join(RESULTS_REL)).unwrap();
    assert_eq!(fs::read(&out).unwrap(), committed);
}
