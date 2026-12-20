//! T11.131.6a port of `research/dev-corpus/mont/test_constructor.py` and
//! parity coverage for `research/dev-corpus/mont/gen_layout.py`.
//!
//! These tests invoke only native Rust code/binaries; no Python runtime is
//! required. Expected digests are the kernel-checked answers recorded in
//! receipts XCII.637/XCII.638; layout fixtures were recorded from the Python
//! prototype while it still existed.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::dev_corpus_generators::layout;
use tekmerion::tools::dev_corpus_tactics::{generate_tactic, generate_tactic_with_template};
use tekmerion::tools::json;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_6a")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-mont-constructor-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

const EXPECTED: [(usize, &str, usize); 6] = [
    (
        4,
        "47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef",
        54416,
    ),
    (
        5,
        "29f9cefe0ef3f7494a3b62765334c8e6eeeaa2250eb3b4af81cbcabdd2704211",
        56618,
    ),
    (
        6,
        "a3952b4b15f83e20dd285a156b984e62a452cb5da48c0c215f7f30f249bac9d4",
        58749,
    ),
    (
        7,
        "82e00d007e6472ba0daf106ff83573e041cd59f7e7917a28a177a36d0739cb09",
        61130,
    ),
    (
        8,
        "4fb57ed21f673312517a5cdb4d332baa50202e7d2e6d412bd8152a3000e79517",
        63761,
    ),
    (
        9,
        "801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200",
        66809,
    ),
];

#[test]
fn base_template_is_exact_committed_n4_answer() {
    let expected_sha = EXPECTED[0].1;
    let expected_bytes = EXPECTED[0].2;
    let base = repo_root().join("research/dev-corpus/mont/montmul_n4_base.tactic");
    let data = fs::read(&base).unwrap();
    assert_eq!(data.len(), expected_bytes);
    assert_eq!(sha256::hex(&data), expected_sha);
    assert_eq!(
        generate_tactic(4, "base").unwrap(),
        String::from_utf8(data).unwrap()
    );
}

#[test]
fn widths_4_to_9_match_kernel_checked_sha256s() {
    for (n, expected_sha, expected_bytes) in EXPECTED {
        let text = generate_tactic(n, "base").unwrap();
        let data = text.as_bytes();
        assert_eq!(data.len(), expected_bytes, "width {n}");
        assert_eq!(sha256::hex(data), expected_sha, "width {n}");
        let fixture = fixtures().join(format!("dev_corpus/tactics/montmul_n{n}.tactic"));
        if fixture.is_file() {
            assert_eq!(
                text,
                fs::read_to_string(&fixture).unwrap(),
                "fixture width {n}"
            );
        }
    }
}

#[test]
fn generation_is_deterministic_across_runs() {
    for (n, _, _) in EXPECTED {
        let first = generate_tactic(n, "base").unwrap();
        let second = generate_tactic(n, "base").unwrap();
        assert_eq!(first, second, "width {n}");
    }
}

#[test]
fn cli_writes_identical_bytes() {
    let tmp = temp_dir("cli");
    let out = tmp.join("answers");
    let output = Command::new(env!("CARGO_BIN_EXE_dev_corpus_mont_gen_tactics"))
        .args(["--out-dir", out.to_str().unwrap()])
        .current_dir(repo_root())
        .output()
        .expect("run gen_tactics");
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    for (n, expected_sha, expected_bytes) in EXPECTED {
        let path = out.join(format!("montmul_n{n}.tactic"));
        let data = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(data.len(), expected_bytes, "width {n}");
        assert_eq!(sha256::hex(&data), expected_sha, "width {n}");
    }

    // Widths outside the constructed range are rejected by the CLI.
    for bad in ["3", "10"] {
        let output = Command::new(env!("CARGO_BIN_EXE_dev_corpus_mont_gen_tactics"))
            .args(["--width", bad])
            .current_dir(repo_root())
            .output()
            .expect("run gen_tactics");
        assert_eq!(output.status.code(), Some(2), "width {bad}");
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!combined.is_empty(), "width {bad} should report an error");
    }
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn opt_and_profile_variants_are_deterministic_and_match_fixtures() {
    let template =
        fs::read_to_string(repo_root().join("research/dev-corpus/mont/montmul_n4_base.tactic"))
            .unwrap();
    for (n, _, _) in EXPECTED {
        for variant in ["base", "profile", "opt", "opt_profile"] {
            let first = generate_tactic_with_template(&template, n, variant).unwrap();
            let second = generate_tactic_with_template(&template, n, variant).unwrap();
            assert_eq!(first, second, "width {n} variant {variant}");
        }
    }
    let opt5 = generate_tactic_with_template(&template, 5, "opt").unwrap();
    assert!(opt5.contains("POP_ASSUM_LIST derive_tac"));
    assert!(opt5.contains("Gc.full_major"));
    assert!(opt5.contains("cell_derived_count"));
    assert_ne!(
        opt5,
        generate_tactic_with_template(&template, 5, "base").unwrap()
    );

    let tactics = fixtures().join("dev_corpus/tactics");
    // Variants fixture naming: v_* are width 5, v9_* are width 9.
    for (file, n, variant) in [
        ("v_profile", 5, "profile"),
        ("v_opt", 5, "opt"),
        ("v_opt_profile", 5, "opt_profile"),
        ("v9_profile", 9, "profile"),
        ("v9_opt", 9, "opt"),
        ("v9_opt_profile", 9, "opt_profile"),
    ] {
        let fixture = tactics.join(file);
        if fixture.is_file() {
            let got = generate_tactic_with_template(&template, n, variant).unwrap();
            assert_eq!(got, fs::read_to_string(&fixture).unwrap(), "{file}");
        }
    }
}

#[test]
fn widths_outside_range_rejected() {
    for n in [3usize, 10] {
        assert!(generate_tactic(n, "base").is_err());
    }
    let template =
        fs::read_to_string(repo_root().join("research/dev-corpus/mont/montmul_n4_base.tactic"))
            .unwrap();
    assert!(generate_tactic_with_template(&template, 5, "unknown-variant").is_err());
}

#[test]
fn generation_does_not_reference_scratch_or_proof_paths() {
    for (n, _, _) in EXPECTED {
        for variant in ["base", "profile", "opt", "opt_profile"] {
            let text = generate_tactic(n, variant).unwrap();
            assert!(!text.contains("/.bench/"), "n={n} {variant}");
            assert!(!text.contains("/proofs/"), "n={n} {variant}");
            assert!(!text.contains(".bench/ml_files"), "n={n} {variant}");
        }
    }
}

#[test]
fn layout_matches_python_recorded_fixture() {
    let raw = fs::read(fixtures().join("gen_layout/expected_layout.json")).unwrap();
    let expected = json::parse_exact(&raw).unwrap();
    for n in [4usize, 5] {
        let c = 0x1_0000_0000u64 + (2 * n as u64 + 1);
        let m = {
            // modular inverse of odd C mod 2^64 by Newton iteration
            let mut inv = 1u64;
            for _ in 0..6 {
                inv = inv.wrapping_mul(2u64.wrapping_sub(c.wrapping_mul(inv)));
            }
            inv
        };
        assert_eq!(c.wrapping_mul(m), 1);
        let got = layout(n, m, c);
        let entry = expected.get(&n.to_string()).unwrap();
        assert_eq!(entry.get_i64("C"), Some(c as i64), "n={n}");
        assert_eq!(entry.get_u64("m"), Some(m), "n={n}");
        let ins = entry.get_array("ins").unwrap();
        assert_eq!(got.ins.len(), ins.len(), "n={n} instruction count");
        for (index, (item, (mnemonic, operands, note))) in
            ins.iter().zip(got.ins.iter()).enumerate()
        {
            let row = item.as_array().unwrap();
            assert_eq!(
                row[0].as_str(),
                Some(mnemonic.as_str()),
                "n={n} ins {index}"
            );
            assert_eq!(
                row[1].as_str(),
                Some(operands.as_str()),
                "n={n} ins {index}"
            );
            assert_eq!(row[2].as_str(), Some(note.as_str()), "n={n} ins {index}");
        }
        let cells = entry.get_obj("cells").unwrap();
        assert_eq!(cells.len(), got.cells.len(), "n={n} cells");
        for (key, cell) in cells {
            let parts: Vec<usize> = key.split(',').map(|p| p.parse().unwrap()).collect();
            let got_cell = got.cells.get(&(parts[0], parts[1])).unwrap();
            assert_eq!(cell.get_i64("start"), Some(got_cell.start), "{key}");
            assert_eq!(cell.get_i64("mul"), Some(got_cell.mul), "{key}");
            assert_eq!(cell.get_i64("umulh"), Some(got_cell.umulh), "{key}");
            assert_eq!(cell.get_i64("A1"), Some(got_cell.a1), "{key}");
            assert_eq!(cell.get_i64("B1"), Some(got_cell.b1), "{key}");
            assert_eq!(cell.get_i64("A2"), Some(got_cell.a2), "{key}");
            assert_eq!(cell.get_i64("B2"), Some(got_cell.b2), "{key}");
            assert_eq!(cell.get_i64("movT"), Some(got_cell.mov_t), "{key}");
            assert_eq!(cell.get_i64("movc"), Some(got_cell.mov_c), "{key}");
        }
        let row_start = entry.get_obj("row_start").unwrap();
        for (key, value) in row_start {
            let i: usize = key.parse().unwrap();
            assert_eq!(value.as_i64(), got.row_start.get(&i).copied(), "row {i}");
        }
        assert_eq!(entry.get_i64("last_top"), Some(got.last_top), "n={n}");
        let rounds = entry.get_array("rounds").unwrap();
        assert_eq!(rounds.len(), got.rounds.len(), "n={n} rounds");
        for (index, (round, got_round)) in rounds.iter().zip(got.rounds.iter()).enumerate() {
            for (key, got_value) in [
                ("round_start", got_round.round_start),
                ("qmul", got_round.qmul),
                ("lomul", got_round.lomul),
                ("himul", got_round.himul),
                ("subs", got_round.subs),
                ("sbcshi", got_round.sbcshi),
                ("last_sbcs", got_round.last_sbcs),
                ("adc5", got_round.adc5),
                ("add0", got_round.add0),
                ("last_add", got_round.last_add),
                ("top1", got_round.top1),
                ("top2", got_round.top2),
                ("top3", got_round.top3),
            ] {
                assert_eq!(
                    round.get_i64(key),
                    Some(got_value),
                    "n={n} round {index} {key}"
                );
            }
        }
    }
}
