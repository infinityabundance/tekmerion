//! Bounded parity and refusal tests for the T11.131.4 Rust ports:
//! evidence_store, mathematical_transaction and failed_construction_benchmark.
//!
//! Fixtures under `tests/fixtures/t11_131_4/` were recorded from the Python
//! prototypes; these tests invoke only native Rust code/binaries and run
//! without a Python runtime.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::evidence_store;
use tekmerion::tools::failed_construction_benchmark as fcb;
use tekmerion::tools::mathematical_transaction as mt;
use tekmerion::tools::measurement_util::{read_json_str_py, PValue};
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);
impl TempDir {
    fn new(prefix: &str) -> TempDir {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("t11-131-4-{prefix}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        TempDir(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_4")
}

fn text(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn run_bin(bin: &str, args: &[String], cwd: &Path) -> Output {
    Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap_or_else(|e| panic!("run {bin}: {e}"))
}

fn stdout_str(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}
fn stderr_str(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn noise(n: usize, seed: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0u64;
    while out.len() < n {
        let digest = sha256::hex(format!("{seed}:{i}").as_bytes());
        out.extend_from_slice(digest.as_bytes());
        i += 1;
    }
    out.truncate(n);
    out
}

fn strip_transaction_dynamic(value: &PValue) -> PValue {
    match value {
        PValue::Obj(members) => PValue::Obj(
            members
                .iter()
                .filter(|(k, _)| {
                    !matches!(
                        k.as_str(),
                        "elapsed_s"
                            | "live_mem_available_bytes"
                            | "live_cap_4g_legacy"
                            | "live_cap_4g_reserve"
                            | "gc_was_enabled"
                    )
                })
                .map(|(k, v)| (k.clone(), strip_transaction_dynamic(v)))
                .collect(),
        ),
        PValue::Arr(items) => PValue::Arr(items.iter().map(strip_transaction_dynamic).collect()),
        other => other.clone(),
    }
}

// ---------------------------------------------------------------------------
// Evidence store
// ---------------------------------------------------------------------------

fn es_fixture(rel: &str) -> String {
    format!("tests/fixtures/t11_131_4/evidence_store/{rel}")
}

#[test]
fn evidence_store_python_fixture_verify_stats_lookup_analyze_parity() {
    let root = repo_root();
    let store = es_fixture("python_store");
    let out = run_bin(
        env!("CARGO_BIN_EXE_evidence_store"),
        &["verify".into(), store.clone()],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    assert_eq!(
        stdout_str(&out),
        text(&fixtures().join("evidence_store/expected_verify.txt"))
    );

    let out = run_bin(
        env!("CARGO_BIN_EXE_evidence_store"),
        &["stats".into(), store.clone()],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    assert_eq!(
        stdout_str(&out),
        text(&fixtures().join("evidence_store/expected_stats.json"))
    );

    let out = run_bin(
        env!("CARGO_BIN_EXE_evidence_store"),
        &[
            "lookup".into(),
            store.clone(),
            "--ref".into(),
            "receipt:test".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    assert_eq!(
        stdout_str(&out),
        text(&fixtures().join("evidence_store/expected_lookup_ref.json"))
    );

    let out = run_bin(
        env!("CARGO_BIN_EXE_evidence_store"),
        &["analyze".into(), es_fixture("input/text.json")],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    assert_eq!(
        stdout_str(&out),
        text(&fixtures().join("evidence_store/expected_analyze_text.json"))
    );

    let out = run_bin(
        env!("CARGO_BIN_EXE_evidence_store"),
        &["stream-summary".into(), es_fixture("input/trace.jsonl")],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    assert_eq!(
        stdout_str(&out),
        text(&fixtures().join("evidence_store/expected_analyze_jsonl.json"))
    );
}

#[test]
fn evidence_store_pack_manifest_byte_parity_and_roundtrip() {
    let root = repo_root();
    let tmp = TempDir::new("es-pack");
    let store = tmp.path().join("store");
    let inputs = [
        es_fixture("input/small.txt"),
        es_fixture("input/multi.bin"),
        es_fixture("input/text.json"),
        es_fixture("input/empty.bin"),
    ];
    let mut args: Vec<String> = vec!["pack".into(), store.to_string_lossy().into_owned()];
    args.extend(inputs.iter().cloned());
    args.extend(
        [
            "--workload",
            "unit",
            "--kind",
            "fixture",
            "--ref",
            "receipt:test",
            "--chunk-min",
            "512",
            "--chunk-avg-bits",
            "9",
            "--chunk-max",
            "2048",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    let out = run_bin(env!("CARGO_BIN_EXE_evidence_store"), &args, &root);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    let manifest = fs::read(store.join("manifest.json")).unwrap();
    let expected = fs::read(fixtures().join("evidence_store/python_store/manifest.json")).unwrap();
    assert_eq!(
        manifest, expected,
        "manifest bytes must match Python fixture"
    );
    let manifest_hash = sha256::hex(&manifest);

    // Idempotent re-pack keeps manifest bytes/hash.
    let mut repack: Vec<String> = vec![
        "pack".into(),
        store.to_string_lossy().into_owned(),
        es_fixture("input/small.txt"),
    ];
    repack.extend(
        [
            "--workload",
            "unit",
            "--kind",
            "fixture",
            "--ref",
            "receipt:test",
            "--chunk-min",
            "512",
            "--chunk-avg-bits",
            "9",
            "--chunk-max",
            "2048",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    let out = run_bin(env!("CARGO_BIN_EXE_evidence_store"), &repack, &root);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    assert!(stdout_str(&out).contains("present"));
    assert_eq!(
        sha256::hex(&fs::read(store.join("manifest.json")).unwrap()),
        manifest_hash
    );

    // Restore every entry byte-for-byte.
    let parsed = read_json_str_py(&String::from_utf8(manifest).unwrap()).unwrap();
    for entry in parsed.get("entries").unwrap().as_arr().unwrap() {
        let id = entry.get_str("id").unwrap();
        let out_path = tmp.path().join(format!(
            "restored-{}",
            Path::new(id).file_name().unwrap().to_string_lossy()
        ));
        let out = run_bin(
            env!("CARGO_BIN_EXE_evidence_store"),
            &[
                "get".into(),
                store.to_string_lossy().into_owned(),
                "--id".into(),
                id.to_string(),
                "--out".into(),
                out_path.to_string_lossy().into_owned(),
            ],
            &root,
        );
        assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
        let original = fs::read(root.join(id)).unwrap();
        assert_eq!(fs::read(&out_path).unwrap(), original, "restore {id}");
    }
    let out = run_bin(
        env!("CARGO_BIN_EXE_evidence_store"),
        &["verify".into(), store.to_string_lossy().into_owned()],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
}

#[test]
fn evidence_store_dedup_and_stats() {
    let root = repo_root();
    let tmp = TempDir::new("es-dedup");
    let store = tmp.path().join("store");
    let mut data = Vec::new();
    for i in 0..600 {
        data.extend_from_slice(format!("record {i:06} payload text payload text\n").as_bytes());
    }
    let a = tmp.path().join("a.bin");
    let b = tmp.path().join("b.bin");
    fs::write(&a, &data).unwrap();
    fs::write(&b, &data).unwrap();
    let bin = env!("CARGO_BIN_EXE_evidence_store");
    for (path, refs) in [(&a, vec!["r1"]), (&b, vec!["r1", "r2"])] {
        let mut args: Vec<String> = vec![
            "pack".into(),
            store.to_string_lossy().into_owned(),
            path.to_string_lossy().into_owned(),
            "--workload".into(),
            "w".into(),
            "--kind".into(),
            "k".into(),
            "--chunk-min".into(),
            "512".into(),
            "--chunk-avg-bits".into(),
            "9".into(),
            "--chunk-max".into(),
            "2048".into(),
        ];
        for r in refs {
            args.push("--ref".into());
            args.push(r.into());
        }
        let out = run_bin(bin, &args, &root);
        assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    }
    let out = run_bin(
        bin,
        &["stats".into(), store.to_string_lossy().into_owned()],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    let stats = read_json_str_py(&stdout_str(&out)).unwrap();
    assert_eq!(stats.get_i64("input_bytes"), Some((2 * data.len()) as i64));
    assert_eq!(
        stats.get_i64("unique_raw_chunk_bytes"),
        Some(data.len() as i64)
    );
    assert_eq!(
        stats.get_i64("dedup_saved_raw_bytes"),
        Some(data.len() as i64)
    );
    assert!(stats.get_i64("shared_chunks").unwrap() > 0);
    assert!(stats.get_i64("stored_object_bytes").unwrap() < data.len() as i64);
    assert_eq!(stats.get_bool("within_commit_limit"), Some(true));
    let out = run_bin(
        bin,
        &["verify".into(), store.to_string_lossy().into_owned()],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
}

#[test]
fn evidence_store_codec_stores_are_lossless() {
    let root = repo_root();
    let expected = fs::read(fixtures().join("evidence_store/input/codec.txt")).unwrap();
    for codec in ["none", "xz", "gzip", "zstd"] {
        let store = es_fixture(&format!("codec_stores/{codec}"));
        let out = run_bin(
            env!("CARGO_BIN_EXE_evidence_store"),
            &["verify".into(), store.clone()],
            &root,
        );
        assert_eq!(
            out.status.code(),
            Some(0),
            "verify {codec}: {} {}",
            stdout_str(&out),
            stderr_str(&out)
        );
        let tmp = TempDir::new("codec");
        let out_path = tmp.path().join("restored.txt");
        let out = run_bin(
            env!("CARGO_BIN_EXE_evidence_store"),
            &[
                "get".into(),
                store,
                "--path".into(),
                es_fixture("input/codec.txt"),
                "--out".into(),
                out_path.to_string_lossy().into_owned(),
            ],
            &root,
        );
        assert_eq!(
            out.status.code(),
            Some(0),
            "get {codec}: {}",
            stderr_str(&out)
        );
        assert_eq!(fs::read(&out_path).unwrap(), expected, "roundtrip {codec}");
    }
    // Newly packed stores with each codec round-trip through the native tool.
    for codec in ["none", "xz", "gzip", "zstd"] {
        let tmp = TempDir::new("codec-new");
        let store = tmp.path().join("store");
        let src = fixtures().join("evidence_store/input/codec.txt");
        let out = run_bin(
            env!("CARGO_BIN_EXE_evidence_store"),
            &[
                "pack".into(),
                store.to_string_lossy().into_owned(),
                src.to_string_lossy().into_owned(),
                "--codec".into(),
                codec.into(),
            ],
            &root,
        );
        assert_eq!(
            out.status.code(),
            Some(0),
            "pack {codec}: {}",
            stderr_str(&out)
        );
        let out_path = tmp.path().join("out.txt");
        let out = run_bin(
            env!("CARGO_BIN_EXE_evidence_store"),
            &[
                "get".into(),
                store.to_string_lossy().into_owned(),
                "--path".into(),
                src.to_string_lossy().into_owned(),
                "--out".into(),
                out_path.to_string_lossy().into_owned(),
            ],
            &root,
        );
        assert_eq!(
            out.status.code(),
            Some(0),
            "get {codec}: {}",
            stderr_str(&out)
        );
        assert_eq!(fs::read(&out_path).unwrap(), fs::read(&src).unwrap());
    }
}

#[test]
fn evidence_store_refusals_and_corruption() {
    let root = repo_root();
    let tmp = TempDir::new("es-refuse");
    let bin = env!("CARGO_BIN_EXE_evidence_store");
    let store = tmp.path().join("store");
    let store_s = store.to_string_lossy().into_owned();

    // Forbidden read paths.
    for rel in [
        ".bench/ml_files/x.bin",
        ".bench/s2n-bignum/job/proofs/p.bin",
        ".bench/toplevel-thms/x.ml",
        "research/axis-a/proof-consultations.jsonl",
    ] {
        let p = tmp.path().join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, b"x").unwrap();
        let out = run_bin(
            bin,
            &[
                "pack".into(),
                store_s.clone(),
                p.to_string_lossy().into_owned(),
            ],
            &root,
        );
        assert_eq!(out.status.code(), Some(2), "{rel}");
        assert!(
            stderr_str(&out).contains("forbidden-path"),
            "{rel}: {}",
            stderr_str(&out)
        );
        assert!(!store.join("manifest.json").exists());
    }

    // Symlink refusal.
    let real = tmp.path().join("real.txt");
    fs::write(&real, b"hello").unwrap();
    let link = tmp.path().join("link.txt");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let out = run_bin(
        bin,
        &[
            "pack".into(),
            store_s.clone(),
            link.to_string_lossy().into_owned(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr_str(&out).contains("symlink-refused"));

    // Oversized input.
    let big = tmp.path().join("big.bin");
    fs::write(&big, noise(2000, "big")).unwrap();
    let out = run_bin(
        bin,
        &[
            "pack".into(),
            store_s.clone(),
            big.to_string_lossy().into_owned(),
            "--max-input-bytes".into(),
            "100".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr_str(&out).contains("oversized-input"));

    // Object too large with rollback (no files left).
    let out = run_bin(
        bin,
        &[
            "pack".into(),
            store_s.clone(),
            big.to_string_lossy().into_owned(),
            "--chunk-min".into(),
            "128".into(),
            "--chunk-avg-bits".into(),
            "7".into(),
            "--chunk-max".into(),
            "512".into(),
            "--max-store-file-bytes".into(),
            "64".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr_str(&out).contains("object-too-large"));
    assert!(!store.join("manifest.json").exists());
    if store.exists() {
        let mut stack = vec![store.clone()];
        while let Some(dir) = stack.pop() {
            for e in fs::read_dir(&dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    panic!("leftover file {}", p.display());
                }
            }
        }
    }

    // Manifest too large with rollback.
    let text_file = tmp.path().join("text.txt");
    fs::write(&text_file, vec![b'a'; 1000]).unwrap();
    let out = run_bin(
        bin,
        &[
            "pack".into(),
            store_s.clone(),
            text_file.to_string_lossy().into_owned(),
            "--max-store-file-bytes".into(),
            "300".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr_str(&out).contains("manifest-too-large"));
    assert!(!store.join("manifest.json").exists());

    // Valid pack, then overwrite/oversized restore and protected write refusal.
    let out = run_bin(
        bin,
        &[
            "pack".into(),
            store_s.clone(),
            text_file.to_string_lossy().into_owned(),
            "--chunk-min".into(),
            "256".into(),
            "--chunk-avg-bits".into(),
            "8".into(),
            "--chunk-max".into(),
            "1024".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    let out_file = tmp.path().join("out.bin");
    fs::write(&out_file, b"keep me").unwrap();
    let id = text_file.to_string_lossy().into_owned();
    let out = run_bin(
        bin,
        &[
            "get".into(),
            store_s.clone(),
            "--id".into(),
            id.clone(),
            "--out".into(),
            out_file.to_string_lossy().into_owned(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr_str(&out).contains("output-exists"));
    assert_eq!(fs::read(&out_file).unwrap(), b"keep me");
    let out = run_bin(
        bin,
        &[
            "get".into(),
            store_s.clone(),
            "--id".into(),
            id.clone(),
            "--out".into(),
            out_file.to_string_lossy().into_owned(),
            "--force".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    assert_eq!(fs::read(&out_file).unwrap(), vec![b'a'; 1000]);
    let out = run_bin(
        bin,
        &[
            "get".into(),
            store_s.clone(),
            "--id".into(),
            id.clone(),
            "--out".into(),
            tmp.path()
                .join("too_big.bin")
                .to_string_lossy()
                .into_owned(),
            "--max-output-bytes".into(),
            "100".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr_str(&out).contains("oversized-output"));
    assert!(!tmp.path().join("too_big.bin").exists());
    let out = run_bin(
        bin,
        &[
            "get".into(),
            store_s.clone(),
            "--id".into(),
            id.clone(),
            "--out".into(),
            tmp.path()
                .join("allowed.bin")
                .to_string_lossy()
                .into_owned(),
            "--max-output-bytes".into(),
            "100".into(),
            "--allow-large-output".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    assert_eq!(
        fs::read(tmp.path().join("allowed.bin")).unwrap(),
        vec![b'a'; 1000]
    );

    // Protected write target while pack reads are allowed for temp research/axis-a? Forbidden read wins.
    // Use a normal input and protected output path under temp research/axis-a.
    let normal = tmp.path().join("normal.bin");
    fs::write(&normal, noise(1000, "p")).unwrap();
    let store2 = tmp.path().join("store2");
    let out = run_bin(
        bin,
        &[
            "pack".into(),
            store2.to_string_lossy().into_owned(),
            normal.to_string_lossy().into_owned(),
            "--chunk-min".into(),
            "256".into(),
            "--chunk-avg-bits".into(),
            "8".into(),
            "--chunk-max".into(),
            "1024".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    let target = tmp.path().join("research/axis-a/out.bin");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    let out = run_bin(
        bin,
        &[
            "get".into(),
            store2.to_string_lossy().into_owned(),
            "--id".into(),
            normal.to_string_lossy().into_owned(),
            "--out".into(),
            target.to_string_lossy().into_owned(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr_str(&out).contains("protected-path"));
    assert!(!target.exists());

    // Corruption, missing object, manifest tamper.
    let manifest = read_json_str_py(&text(&store.join("manifest.json"))).unwrap();
    let entry = &manifest.get("entries").unwrap().as_arr().unwrap()[0];
    let chunk = entry.get("chunks").unwrap().as_arr().unwrap()[0]
        .as_str()
        .unwrap()
        .to_string();
    let codec = manifest.get("settings").unwrap().get_str("codec").unwrap();
    let obj = store
        .join("objects/sha256")
        .join(&chunk[..2])
        .join(format!("{chunk}.{codec}"));
    let saved = fs::read(&obj).unwrap();
    let mut blob = saved.clone();
    let mid = blob.len() / 2;
    blob[mid] ^= 0x55;
    fs::write(&obj, &blob).unwrap();
    let out = run_bin(bin, &["verify".into(), store_s.clone()], &root);
    assert_eq!(out.status.code(), Some(1));
    let corrupt_out = tmp.path().join("corrupt_out.bin");
    let out = run_bin(
        bin,
        &[
            "get".into(),
            store_s.clone(),
            "--id".into(),
            id.clone(),
            "--out".into(),
            corrupt_out.to_string_lossy().into_owned(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr_str(&out).contains("object-corrupt"));
    assert!(!corrupt_out.exists());
    // truncated object
    fs::write(&obj, b"").unwrap();
    let out = run_bin(bin, &["verify".into(), store_s.clone()], &root);
    assert_eq!(out.status.code(), Some(1));
    // missing object + stats refusal
    fs::remove_file(&obj).unwrap();
    let out = run_bin(bin, &["stats".into(), store_s.clone()], &root);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr_str(&out).contains("missing-object"));
    let out = run_bin(bin, &["verify".into(), store_s.clone()], &root);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stdout_str(&out).contains("missing-object") || stderr_str(&out).contains("missing-object")
    );
    // restore object, then tamper manifest sha
    fs::write(&obj, &saved).unwrap();
    let mut tampered = manifest.clone();
    if let Some(PValue::Arr(entries)) = tampered.get_mut("entries") {
        if let Some(first) = entries.first_mut() {
            first.set("sha256", PValue::Str("0".repeat(64)));
        }
    }
    fs::write(
        store.join("manifest.json"),
        tampered.dumps_canonical(false) + "\n",
    )
    .unwrap();
    let out = run_bin(bin, &["verify".into(), store_s.clone()], &root);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr_str(&out).contains("bad-manifest"));
}

#[test]
fn evidence_store_index_lookup_stale_and_streaming_refusals() {
    let root = repo_root();
    let tmp = TempDir::new("es-index");
    let bin = env!("CARGO_BIN_EXE_evidence_store");
    let store = tmp.path().join("store");
    let store_s = store.to_string_lossy().into_owned();
    let a = tmp.path().join("a.bin");
    let b = tmp.path().join("b.bin");
    fs::write(&a, noise(5000, "lookup")).unwrap();
    fs::write(&b, noise(6000, "lookup2")).unwrap();
    for (path, refs) in [
        (&a, vec!["receipt:alpha", "receipt:beta"]),
        (&b, vec!["receipt:alpha"]),
    ] {
        let mut args: Vec<String> = vec![
            "pack".into(),
            store_s.clone(),
            path.to_string_lossy().into_owned(),
            "--workload".into(),
            "tomont".into(),
            "--kind".into(),
            "dev".into(),
            "--chunk-min".into(),
            "512".into(),
            "--chunk-avg-bits".into(),
            "9".into(),
            "--chunk-max".into(),
            "2048".into(),
        ];
        for r in refs {
            args.push("--ref".into());
            args.push(r.into());
        }
        let out = run_bin(bin, &args, &root);
        assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    }
    let out = run_bin(bin, &["index".into(), store_s.clone()], &root);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    let manifest = read_json_str_py(&text(&store.join("manifest.json"))).unwrap();
    let entries = manifest.get("entries").unwrap().as_arr().unwrap();
    let ea = entries
        .iter()
        .find(|e| e.get_str("id").unwrap().ends_with("a.bin"))
        .unwrap();
    let ea_id = ea.get_str("id").unwrap().to_string();
    let ea_sha = ea.get_str("sha256").unwrap().to_string();
    let chunk_digest = ea.get("chunks").unwrap().as_arr().unwrap()[0]
        .as_str()
        .unwrap()
        .to_string();
    type LookupCase = (Vec<String>, fn(&PValue) -> usize);
    let cases: Vec<LookupCase> = vec![
        (vec!["--id".into(), ea_id.clone()], |v| {
            v.get("results").unwrap().as_arr().unwrap().len()
        }),
        (vec!["--sha256".into(), ea_sha.clone()], |v| {
            v.get("results").unwrap().as_arr().unwrap().len()
        }),
        (
            vec!["--path".into(), a.to_string_lossy().into_owned()],
            |v| v.get("results").unwrap().as_arr().unwrap().len(),
        ),
        (vec!["--workload".into(), "tomont".into()], |v| {
            v.get("results").unwrap().as_arr().unwrap().len()
        }),
        (vec!["--ref".into(), "receipt:beta".into()], |v| {
            v.get("results").unwrap().as_arr().unwrap().len()
        }),
        (vec!["--chunk-digest".into(), chunk_digest.clone()], |v| {
            v.get("results").unwrap().as_arr().unwrap().len()
        }),
        (vec!["--digest".into(), chunk_digest.clone()], |v| {
            v.get("results").unwrap().as_arr().unwrap().len()
        }),
    ];
    for (extra, count) in cases {
        let mut args: Vec<String> = vec!["lookup".into(), store_s.clone()];
        args.extend(extra.clone());
        let out = run_bin(bin, &args, &root);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{extra:?}: {}",
            stderr_str(&out)
        );
        let parsed = read_json_str_py(&stdout_str(&out)).unwrap();
        let n = count(&parsed);
        if extra[0] == "--workload" {
            assert_eq!(n, 2);
        } else {
            assert_eq!(n, 1);
        }
        if extra[0] == "--chunk-digest" {
            assert_eq!(
                parsed.get("results").unwrap().as_arr().unwrap()[0].get_str("matched_chunk_digest"),
                Some(chunk_digest.as_str())
            );
        }
    }
    let out = run_bin(
        bin,
        &[
            "lookup".into(),
            store_s.clone(),
            "--id".into(),
            "missing".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(1));
    // Stale index after packing another entry.
    let c = tmp.path().join("c.bin");
    fs::write(&c, noise(1000, "lookup3")).unwrap();
    let out = run_bin(
        bin,
        &[
            "pack".into(),
            store_s.clone(),
            c.to_string_lossy().into_owned(),
            "--chunk-min".into(),
            "512".into(),
            "--chunk-avg-bits".into(),
            "9".into(),
            "--chunk-max".into(),
            "2048".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    let out = run_bin(
        bin,
        &[
            "lookup".into(),
            store_s.clone(),
            "--id".into(),
            ea_id.clone(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr_str(&out).contains("stale-index"));
    let out = run_bin(bin, &["index".into(), store_s.clone()], &root);
    assert_eq!(out.status.code(), Some(0));
    let out = run_bin(
        bin,
        &[
            "lookup".into(),
            store_s.clone(),
            "--workload".into(),
            "tomont".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(0));
    let parsed = read_json_str_py(&stdout_str(&out)).unwrap();
    assert_eq!(parsed.get("results").unwrap().as_arr().unwrap().len(), 2);

    // Streaming refusals / aliases.
    let p = tmp.path().join("data.json");
    fs::write(&p, b"{\"a\": [1, 2, 3]}").unwrap();
    let out = run_bin(
        bin,
        &[
            "analyze".into(),
            p.to_string_lossy().into_owned(),
            "--max-input-bytes".into(),
            "3".into(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr_str(&out).contains("oversized-input"));
    let out = run_bin(
        bin,
        &["stream-summary".into(), p.to_string_lossy().into_owned()],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    let parsed = read_json_str_py(&stdout_str(&out)).unwrap();
    assert_eq!(
        parsed
            .get("array_stats")
            .unwrap()
            .get("a")
            .unwrap()
            .get_i64("total_elements"),
        Some(3)
    );
    let bad = tmp.path().join("bad.json");
    fs::write(&bad, b"{\"a\":}").unwrap();
    let out = run_bin(
        bin,
        &["analyze".into(), bad.to_string_lossy().into_owned()],
        &root,
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr_str(&out).contains("json-stream-error"));

    // Corrupt object makes analyze from store refuse.
    let obj = store
        .join("objects/sha256")
        .join(&chunk_digest[..2])
        .join(format!("{chunk_digest}.zstd"));
    let mut blob = fs::read(&obj).unwrap();
    blob[0] ^= 0xff;
    fs::write(&obj, blob).unwrap();
    let out = run_bin(
        bin,
        &[
            "analyze".into(),
            "--store".into(),
            store_s.clone(),
            "--id".into(),
            ea_id,
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr_str(&out).contains("object-corrupt")
            || stderr_str(&out).contains("integrity-failure")
    );
}

// ---------------------------------------------------------------------------
// Mathematical transaction
// ---------------------------------------------------------------------------

#[test]
fn transaction_cli_ingest_and_benchmark_parity() {
    let root = repo_root();
    let tmp = TempDir::new("tx-cli");
    let ingest_out = tmp.path().join("ingest.json");
    let out = run_bin(
        env!("CARGO_BIN_EXE_mathematical_transaction"),
        &[
            "ingest-benchmark".into(),
            "--report".into(),
            "research/receipts/t11_126_6-measurements/failed_construction_benchmark.json".into(),
            "--out".into(),
            ingest_out.to_string_lossy().into_owned(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    assert_eq!(
        fs::read(&ingest_out).unwrap(),
        fs::read(fixtures().join("transaction/ingest_expected.json")).unwrap()
    );
    assert_eq!(
        stdout_str(&out),
        text(&fixtures().join("transaction/ingest_stdout.txt"))
    );

    let bench_out = tmp.path().join("bench.json");
    let out = run_bin(
        env!("CARGO_BIN_EXE_mathematical_transaction"),
        &[
            "bench".into(),
            "--n-list".into(),
            "1,10,50".into(),
            "--spec-depth".into(),
            "4".into(),
            "--commit-n".into(),
            "5".into(),
            "--restore-iterations".into(),
            "5".into(),
            "--ledger-records".into(),
            "8".into(),
            "--out".into(),
            bench_out.to_string_lossy().into_owned(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_str(&out));
    let actual = strip_transaction_dynamic(&read_json_str_py(&text(&bench_out)).unwrap());
    let expected = strip_transaction_dynamic(
        &read_json_str_py(&text(
            &fixtures().join("transaction/bench_small_expected.json"),
        ))
        .unwrap(),
    );
    assert_eq!(actual, expected, "benchmark non-dynamic parity");
    let actual_stdout = stdout_str(&out);
    let expected_stdout = text(&fixtures().join("transaction/bench_small_stdout.txt"));
    let actual_lines: Vec<&str> = actual_stdout.lines().collect();
    let expected_lines: Vec<&str> = expected_stdout.lines().collect();
    assert_eq!(actual_lines.len(), expected_lines.len());
    for (i, (a, e)) in actual_lines.iter().zip(expected_lines.iter()).enumerate() {
        if a.starts_with("admission:") {
            assert!(a.starts_with("admission: refusals=1 peak=800000/1000000 live_legacy="));
        } else {
            assert_eq!(a, e, "stdout line {i}");
        }
    }
}

#[test]
fn transaction_interner_dag_and_failure_isolation() {
    let mut interner = mt::WeakInterner::new();
    let (leaf, created) = interner.intern("leaf", "x", &[]).unwrap();
    assert!(created);
    let (unary_a, created_a) = interner.intern("unary", "u", &[leaf.clone()]).unwrap();
    let (unary_b, created_b) = interner.intern("unary", "u", &[leaf.clone()]).unwrap();
    assert!(created_a);
    assert!(!created_b);
    assert!(Rc::ptr_eq(&unary_a, &unary_b));
    assert_eq!(interner.hits, 1);
    assert_eq!(interner.total_created, 2);
    assert!(Rc::ptr_eq(&unary_a.children[0], &leaf));
    assert_eq!(interner.live_count(), 2);
    drop(unary_a);
    drop(unary_b);
    assert_eq!(interner.live_count(), 1);
    drop(leaf);
    assert_eq!(interner.live_count(), 0);

    let engine = mt::TransactionEngine::default_engine("test-kernel").unwrap();
    let mut base_tx = engine.begin(None, 0).unwrap();
    let base = base_tx.node("base", "root", &[]).unwrap();
    base_tx.write("base", base.clone()).unwrap();
    let witness = mt::VerificationWitness::new(
        "test-check",
        &mt::sha256_text(&format!("proof:{}", base.id)),
        "test-kernel",
    )
    .unwrap();
    let w = witness.clone();
    base_tx
        .commit_verified("base", move |_| mt::VerifierOutcome::Witness(w.clone()))
        .unwrap();
    base_tx.finish().unwrap();
    let baseline_live = engine.interner_live_count();
    let baseline_digest = engine.committed_digest();

    let mut tx = engine.begin(None, 0).unwrap();
    let mut chain = tx.node("attempt", "leaf", &[base.clone()]).unwrap();
    for i in 0..5 {
        chain = tx
            .node("unary", &format!("u{i}"), &[chain.clone()])
            .unwrap();
    }
    tx.write("attempt", chain.clone()).unwrap();
    assert!(tx.get("attempt").unwrap().is_some());
    let residual = PValue::Str("uniform-residual".into());
    let record = tx
        .rollback(
            "FWD_CERT_NOMATCH",
            "failed attempt",
            Some(&residual),
            None,
            None,
        )
        .unwrap();
    drop(chain);
    assert_eq!(record.verify(), (true, "ok"));
    assert_eq!(record.statistics.get("discarded_nodes"), Some(&6));
    assert!(*record.statistics.get("discarded_bytes").unwrap() > 0);
    assert_eq!(engine.committed_digest(), baseline_digest);
    assert_eq!(engine.interner_live_count(), baseline_live);
    assert_eq!(tx.state, "rolled_back");
    assert!(tx.scope.closed);
    assert_eq!(tx.scope.held_count(), 0);
    assert!(tx.read("base").is_err());
    assert!(tx.rollback_basic("AGAIN").is_err());
    assert_eq!(engine.obstructions_len(), 1);
    assert_eq!(engine.scheduler_used(), 0);
}

#[test]
fn transaction_snapshot_isolation_restore_and_tamper() {
    let engine = mt::TransactionEngine::default_engine("test-kernel").unwrap();
    let mut base_tx = engine.begin(None, 0).unwrap();
    let mut node = base_tx.node("leaf", "base", &[]).unwrap();
    for i in 0..8 {
        node = base_tx
            .node("unary", &format!("b{i}"), &[node.clone()])
            .unwrap();
    }
    base_tx.write("base", node.clone()).unwrap();
    let witness = mt::VerificationWitness::new(
        "test-check",
        &mt::sha256_text(&format!("proof:{}", node.id)),
        "test-kernel",
    )
    .unwrap();
    let w = witness.clone();
    base_tx
        .commit_verified("base", move |_| mt::VerifierOutcome::Witness(w.clone()))
        .unwrap();
    base_tx.finish().unwrap();
    let snap0 = engine.snapshot();
    let root0 = snap0.reachable();

    let mut tx1 = engine.begin(None, 0).unwrap();
    let mut tx2 = engine.begin(None, 0).unwrap();
    tx1.write_expr("a", "expr", "tx1", &[node.clone()]).unwrap();
    tx2.write_expr("b", "expr", "tx2", &[node.clone()]).unwrap();
    assert!(tx1.get("a").unwrap().is_some());
    assert!(tx1.get("b").unwrap().is_none());
    assert!(tx2.get("b").unwrap().is_some());
    assert!(tx2.get("a").unwrap().is_none());
    let snap1 = tx1.snapshot().unwrap();
    let snap1_nodes = snap1.reachable();
    assert!(root0.keys().all(|k| snap1_nodes.contains_key(k)));
    assert_eq!(snap1_nodes.len(), root0.len() + 1);
    tx1.rollback_basic("ISOLATED_FAILURE").unwrap();
    assert_eq!(snap1.reachable().len(), root0.len() + 1);
    assert!(tx2.get("b").unwrap().is_some());
    assert!(Rc::ptr_eq(&tx2.get("base").unwrap().unwrap(), &node));
    assert_eq!(engine.committed_digest(), snap0.digest);
    tx2.rollback_basic("ISOLATED_FAILURE").unwrap();

    let mut tx3 = engine.begin(None, 0).unwrap();
    let extra = tx3
        .write_expr("extra", "expr", "extra", &[node.clone()])
        .unwrap();
    let witness = mt::VerificationWitness::new(
        "test-check",
        &mt::sha256_text(&format!("proof:{}", extra.id)),
        "test-kernel",
    )
    .unwrap();
    let w = witness.clone();
    tx3.commit_verified("extra", move |_| mt::VerifierOutcome::Witness(w.clone()))
        .unwrap();
    tx3.finish().unwrap();
    assert_ne!(engine.committed_digest(), snap0.digest);
    let restored = engine.restore(&snap0).unwrap();
    assert_eq!(restored.digest, snap0.digest);
    assert_eq!(engine.committed_digest(), snap0.digest);
    assert_eq!(engine.restore_count(), 1);
    assert!(engine.committed_generation() > snap0.generation);
    let mut tampered = engine.snapshot();
    tampered.digest = "0".repeat(64);
    let err = engine.restore(&tampered).unwrap_err();
    assert_eq!(err.kind, mt::TxErrorKind::RestoreRefused);
    let wrong_fp = mt::StateSnapshot::new(snap0.root.clone(), "other-kernel", 0, "wrong");
    let err = engine.restore(&wrong_fp).unwrap_err();
    assert_eq!(err.kind, mt::TxErrorKind::RestoreRefused);
}

#[test]
fn transaction_obstruction_bounds_ledger_and_cache() {
    let engine = mt::TransactionEngine::default_engine("test-kernel").unwrap();
    let mut tx = engine.begin(None, 0).unwrap();
    let huge = "x".repeat(200_000);
    let huge_val = PValue::Str(huge.clone());
    let mut extra = BTreeMap::new();
    extra.insert("probe_nodes".to_string(), 123456789);
    extra.insert("probe_bytes".to_string(), 987654321);
    let record = tx
        .rollback(
            &format!("FWD_{}", "C".repeat(500)),
            &huge,
            Some(&huge_val),
            None,
            Some(&extra),
        )
        .unwrap();
    assert!(record.byte_size <= mt::MAX_OBSTRUCTION_BYTES);
    assert!(record.text.len() <= mt::MAX_OBSTRUCTION_BYTES);
    assert_eq!(record.verify(), (true, "ok"));
    assert_eq!(record.body.get_bool("may_exclude"), Some(false));
    assert_eq!(
        record.body.get_str("authority"),
        Some("empirical_strategy_failure")
    );
    assert_eq!(
        record.body.get_str("exclusion_authority"),
        Some("scheduling_weight_only")
    );
    assert_eq!(record.body.get_bool("logical_invalidity"), Some(false));
    assert_eq!(record.body.get_str("kind"), Some("mathematical_residual"));
    assert_eq!(
        record.body.get_str("epistemic_category"),
        Some("typed-residual")
    );
    assert!(!record.text.contains(&huge));

    let mut ledger = mt::ObstructionLedger::new(8).unwrap();
    let mut records = Vec::new();
    for index in 0..100 {
        let mut t = engine.begin(None, 0).unwrap();
        let residual = PValue::Str(format!("r-{index}"));
        records.push(
            t.rollback("UNIQUE_OBSTRUCTION", "", Some(&residual), None, None)
                .unwrap(),
        );
    }
    for rec in &records {
        ledger.add(rec.clone());
    }
    assert!(ledger.len() <= 8);
    assert!(ledger.bytes <= 8 * mt::MAX_OBSTRUCTION_BYTES);
    assert_eq!(ledger.evicted, 92);
    let mut dedup = mt::ObstructionLedger::new(8).unwrap();
    for _ in 0..50 {
        dedup.add(records[0].clone());
    }
    assert_eq!(dedup.len(), 1);
    assert_eq!(dedup.bytes, records[0].byte_size);
    assert_eq!(dedup.occurrences(&records[0].obstruction_id), 50);
    assert_eq!(dedup.total_added, 50);

    let mut t = engine.begin(None, 0).unwrap();
    let mut bad_stats = BTreeMap::new();
    bad_stats.insert("bad-key".to_string(), 1);
    let err = t.rollback_backend_test("X", Some(&bad_stats)).unwrap_err();
    assert_eq!(err.kind, mt::TxErrorKind::Invariant);
    let mut many = BTreeMap::new();
    for i in 0..(mt::MAX_OBSTRUCTION_STATS + 1) {
        many.insert(format!("k{i}"), i as i64);
    }
    let err = t.rollback_backend_test("X", Some(&many)).unwrap_err();
    assert_eq!(err.kind, mt::TxErrorKind::ObstructionBound);
    t.rollback_basic("X").unwrap();

    // Bounded cache and weak interning under repeated failed attempts.
    let engine = mt::TransactionEngine::default_engine("test-kernel").unwrap();
    let mut cache = mt::BoundedCache::new(16, 4096).unwrap();
    for attempt in 0..300 {
        let mut tx = engine.begin(None, 0).unwrap();
        let node = tx.node("attempt", &format!("a{attempt}"), &[]).unwrap();
        assert!(cache
            .put(
                &format!("k{attempt}"),
                mt::CacheValue::Node(node.clone()),
                None
            )
            .unwrap());
        tx.write("attempt", node.clone()).unwrap();
        tx.rollback_basic("FAILED_ATTEMPT").unwrap();
        drop(node);
        drop(tx);
    }
    assert!(cache.len() <= 16);
    assert!(cache.bytes() <= 4096);
    assert!(cache.evictions > 0);
    assert!(engine.interner_live_count() <= 16);
    assert!(!cache
        .put("oversize", mt::CacheValue::Dummy, Some(8192))
        .unwrap());
    assert_eq!(cache.too_large, 1);
    cache.clear();
    assert_eq!(engine.interner_live_count(), 0);
    assert_eq!(engine.obstructions_len(), 1);
    assert_eq!(engine.obstruction_total_added(), 300);
}

trait RollbackBackendTest {
    fn rollback_backend_test(
        &mut self,
        class: &str,
        extra: Option<&BTreeMap<String, i64>>,
    ) -> Result<mt::ObstructionRecord, mt::TxError>;
}
impl RollbackBackendTest for mt::Transaction {
    fn rollback_backend_test(
        &mut self,
        class: &str,
        extra: Option<&BTreeMap<String, i64>>,
    ) -> Result<mt::ObstructionRecord, mt::TxError> {
        self.rollback(class, "", None, None, extra)
    }
}

#[test]
fn transaction_admission_host_policy_and_verified_commit() {
    let mut scheduler = mt::ResourceScheduler::new(1000).unwrap();
    assert_eq!(scheduler.reserve("a", 600).unwrap(), 600);
    let err = scheduler.reserve("b", 500).unwrap_err();
    assert_eq!(err.kind, mt::TxErrorKind::AdmissionRefused);
    assert_eq!(scheduler.refusals, 1);
    assert_eq!(scheduler.release("a").unwrap(), 600);
    assert_eq!(scheduler.used_bytes, 0);
    assert!(matches!(
        scheduler.release("missing").unwrap_err().kind,
        mt::TxErrorKind::Invariant
    ));
    assert!(scheduler.reserve("x", -1).is_err());
    assert_eq!(
        scheduler.reserve("x", 1001).unwrap_err().kind,
        mt::TxErrorKind::AdmissionRefused
    );
    assert!(mt::ResourceScheduler::new(0).is_err());

    let engine =
        mt::TransactionEngine::new_full("test-kernel", 1024, 128, 1 << 20, Some(1000)).unwrap();
    let mut tx1 = engine.begin(None, 600).unwrap();
    assert_eq!(engine.scheduler_used(), 600);
    let admission_err = match engine.begin(None, 500) {
        Ok(_) => panic!("expected admission refusal"),
        Err(e) => e,
    };
    assert_eq!(admission_err.kind, mt::TxErrorKind::AdmissionRefused);
    assert_eq!(engine.scheduler_refusals(), 1);
    assert_eq!(engine.active_count(), 1);
    tx1.rollback_basic("BUDGET_TEST").unwrap();
    assert_eq!(engine.scheduler_used(), 0);
    let mut tx2 = engine.begin(None, 900).unwrap();
    assert_eq!(engine.scheduler_peak(), 900);
    tx2.finish().unwrap();

    let cap = 4i64 << 30;
    let allow =
        mt::HostMemoryGate::evaluate(cap, Some(3 * cap), "legacy_3x", mt::DEFAULT_RESERVE_BYTES)
            .unwrap();
    let refuse = mt::HostMemoryGate::evaluate(
        cap,
        Some(3 * cap - 1),
        "legacy_3x",
        mt::DEFAULT_RESERVE_BYTES,
    )
    .unwrap();
    assert_eq!(allow.get_str("verdict"), Some("allow"));
    assert_eq!(refuse.get_str("verdict"), Some("refuse"));
    let reserve_allow = mt::HostMemoryGate::evaluate(
        cap,
        Some(cap + mt::DEFAULT_RESERVE_BYTES),
        "reserve",
        mt::DEFAULT_RESERVE_BYTES,
    )
    .unwrap();
    let reserve_refuse = mt::HostMemoryGate::evaluate(
        cap,
        Some(cap + mt::DEFAULT_RESERVE_BYTES - 1),
        "reserve",
        mt::DEFAULT_RESERVE_BYTES,
    )
    .unwrap();
    assert_eq!(reserve_allow.get_str("verdict"), Some("allow"));
    assert_eq!(reserve_refuse.get_str("verdict"), Some("refuse"));
    assert_eq!(
        mt::HostMemoryGate::evaluate(cap, None, "legacy_3x", mt::DEFAULT_RESERVE_BYTES)
            .unwrap()
            .get_str("verdict"),
        Some("refuse")
    );
    assert!(
        mt::HostMemoryGate::evaluate(cap, Some(3 * cap), "unknown", mt::DEFAULT_RESERVE_BYTES)
            .is_err()
    );
    assert!(mt::HostMemoryGate::require(
        cap,
        Some(3 * cap - 1),
        "legacy_3x",
        mt::DEFAULT_RESERVE_BYTES
    )
    .is_err());
    let live = mt::HostMemoryGate::available_bytes(Path::new("/proc/meminfo"));
    assert!(live.unwrap_or(0) > 0);

    // Verified commit acceptance/rejection and nested refusal.
    let engine = mt::TransactionEngine::default_engine("test-kernel").unwrap();
    let mut tx = engine.begin(None, 0).unwrap();
    let node = tx.node("result", "theorem", &[]).unwrap();
    tx.write("result", node.clone()).unwrap();
    let initial_digest = engine.committed_digest();
    let bad_fp = mt::VerificationWitness::new("checker", &"a".repeat(64), "other-kernel").unwrap();
    let verifiers: Vec<Box<dyn Fn(&Rc<mt::MathNode>) -> mt::VerifierOutcome>> = vec![
        Box::new(|_| mt::VerifierOutcome::Reject("missing-verification-witness".into())),
        Box::new(|_| mt::VerifierOutcome::Exception {
            kind: "RuntimeError",
            message: "checker failed".into(),
        }),
        Box::new(
            |_| match mt::VerificationWitness::new("checker", "not-hex", "test-kernel") {
                Ok(w) => mt::VerifierOutcome::Witness(w),
                Err(e) => mt::VerifierOutcome::Exception {
                    kind: "TransactionInvariantError",
                    message: e.message,
                },
            },
        ),
        Box::new(move |_| mt::VerifierOutcome::Witness(bad_fp.clone())),
    ];
    for verifier in verifiers {
        let err = tx.commit_verified("result", verifier).unwrap_err();
        assert_eq!(err.kind, mt::TxErrorKind::CommitRejected);
    }
    assert_eq!(engine.committed_digest(), initial_digest);
    assert_eq!(engine.commits_len(), 0);
    assert!(tx.get("result").unwrap().is_some());
    let witness = mt::VerificationWitness::new(
        "test-kernel-check",
        &mt::sha256_text(&format!("proof:{}", node.id)),
        "test-kernel",
    )
    .unwrap();
    let w = witness.clone();
    let record = tx
        .commit_verified("result", move |_| mt::VerifierOutcome::Witness(w.clone()))
        .unwrap();
    assert_eq!(record.name, "result");
    assert_eq!(record.node_id, node.id);
    assert_eq!(record.parent_committed_digest, initial_digest);
    assert_eq!(record.committed_digest, engine.committed_digest());
    assert!(engine.committed_reachable().contains_key(&node.id));
    let obstruction = tx.rollback_basic("POST_COMMIT_ROLLBACK").unwrap();
    assert_eq!(obstruction.verify(), (true, "ok"));
    assert_eq!(engine.committed_digest(), record.committed_digest);
    let root = engine.committed_root().unwrap();
    let stored = mt::pmap_get(&Some(root), "result").unwrap();
    assert!(Rc::ptr_eq(&stored, &node));

    let mut parent = engine.begin(None, 0).unwrap();
    let mut child = engine.begin(Some(&parent), 0).unwrap();
    child.write_expr("nested", "x", "nested", &[]).unwrap();
    let witness =
        mt::VerificationWitness::new("test-kernel-check", &"b".repeat(64), "test-kernel").unwrap();
    let w = witness.clone();
    let err = child
        .commit_verified("nested", move |_| mt::VerifierOutcome::Witness(w.clone()))
        .unwrap_err();
    assert_eq!(err.kind, mt::TxErrorKind::Invariant);
    child.finish().unwrap();
    parent.rollback_basic("PARENT_ROLLBACK").unwrap();
}

#[test]
fn transaction_benchmark_invariants() {
    let result = mt::run_benchmark(&[1, 10, 50], 4, 5, 5, 8).unwrap();
    assert_eq!(result.get_str("schema"), Some(mt::SCHEMA_BENCH));
    let fr = result.get("failure_rollback").unwrap();
    let cases = fr.get("cases").unwrap().as_arr().unwrap();
    assert_eq!(cases.len(), 3);
    for row in cases {
        assert_eq!(row.get_i64("live_node_delta"), Some(0));
        assert_eq!(row.get_i64("live_byte_delta"), Some(0));
        assert!(row.get_i64("max_obstruction_bytes").unwrap() <= mt::MAX_OBSTRUCTION_BYTES as i64);
        assert!(row.get_i64("discarded_nodes_total").unwrap() > 0);
    }
    assert_eq!(fr.get_f64("live_byte_slope"), Some(0.0));
    assert_eq!(fr.get_f64("live_node_slope"), Some(0.0));
    let obs = fr.get("uniform_obstruction").unwrap();
    assert_eq!(obs.get_i64("ledger_records"), Some(1));
    assert_eq!(obs.get_i64("occurrences"), Some(61));
    assert!(obs.get_i64("ledger_bytes").unwrap() <= mt::MAX_OBSTRUCTION_BYTES as i64);
    let rej = result.get("commit_rejection").unwrap();
    assert_eq!(rej.get_i64("rejected_attempts"), Some(5));
    assert_eq!(rej.get_bool("committed_unchanged"), Some(true));
    let iso = result.get("snapshot_isolation").unwrap();
    assert_eq!(iso.get_bool("tx1_sees_tx2"), Some(false));
    assert_eq!(iso.get_bool("tx2_sees_tx1"), Some(false));
    assert_eq!(iso.get_bool("committed_digest_unchanged"), Some(true));
    assert_eq!(iso.get_bool("tx2_isolation_after_tx1_rollback"), Some(true));
    let restore = result.get("restore").unwrap();
    assert_eq!(restore.get_bool("snapshot_restore_verified"), Some(true));
    assert_eq!(restore.get_i64("final_delta_nodes"), Some(0));
    assert_eq!(restore.get_i64("max_abs_delta_nodes"), Some(0));
    let cache = result.get("cache_and_weak_interning").unwrap();
    assert!(cache.get_i64("cache_entries").unwrap() <= cache.get_i64("cache_max_entries").unwrap());
    assert!(cache.get_i64("cache_bytes").unwrap() <= cache.get_i64("cache_max_bytes").unwrap());
    assert_eq!(cache.get_i64("interner_live_after_cache_clear"), Some(0));
    assert_eq!(cache.get_bool("too_large_refused"), Some(true));
    let admission = result.get("admission").unwrap();
    assert_eq!(admission.get_i64("scheduler_refusals"), Some(1));
    assert!(
        admission.get_i64("peak_reserved_bytes").unwrap()
            <= admission.get_i64("budget_bytes").unwrap()
    );
    assert_eq!(admission.get_str("synthetic_legacy_refuse"), Some("refuse"));
    assert_eq!(
        admission.get_str("synthetic_reserve_refuse"),
        Some("refuse")
    );
    assert_eq!(
        admission.get_str("unknown_available_refuse"),
        Some("refuse")
    );
    let gc = result.get("gc").unwrap();
    assert_eq!(gc.get_bool("disabled_during_measurement"), Some(true));
    assert_eq!(gc.get_i64("forced_gc_calls"), Some(0));
    let summary = mt::summarize_benchmark(&result);
    assert!(summary.contains("failure rollback:"));
    assert!(summary.contains("gc: disabled_during_measurement=True"));
}

// ---------------------------------------------------------------------------
// Failed-construction benchmark
// ---------------------------------------------------------------------------

#[test]
fn failed_construction_parse_only_cli_parity_and_exit_codes() {
    let root = repo_root();
    let tmp = TempDir::new("fcb");
    for stem in ["synth", "bad"] {
        let out_json = tmp.path().join(format!("{stem}.json"));
        let log_rel = format!("tests/fixtures/t11_131_4/benchmark/{stem}.log");
        let out = run_bin(
            env!("CARGO_BIN_EXE_failed_construction_benchmark"),
            &[
                "--parse-only".into(),
                log_rel,
                "--out".into(),
                out_json.to_string_lossy().into_owned(),
            ],
            &root,
        );
        let expected_rc: i32 = text(&fixtures().join(format!("benchmark/expected_{stem}.rc")))
            .trim()
            .parse()
            .unwrap();
        assert_eq!(out.status.code(), Some(expected_rc), "{stem}");
        assert_eq!(
            fs::read(&out_json).unwrap(),
            fs::read(fixtures().join(format!("benchmark/expected_{stem}.json"))).unwrap(),
            "json parity {stem}"
        );
        assert_eq!(
            stdout_str(&out),
            text(&fixtures().join(format!("benchmark/expected_{stem}.stdout"))),
            "stdout parity {stem}"
        );
    }
    // --no-gate forces exit 0 for a failing gate while preserving output.
    let out_json = tmp.path().join("bad_nogate.json");
    let out = run_bin(
        env!("CARGO_BIN_EXE_failed_construction_benchmark"),
        &[
            "--parse-only".into(),
            "tests/fixtures/t11_131_4/benchmark/bad.log".into(),
            "--no-gate".into(),
            "--out".into(),
            out_json.to_string_lossy().into_owned(),
        ],
        &root,
    );
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn failed_construction_parser_gate_mutations_and_script_hash() {
    let log = text(&fixtures().join("benchmark/synth.log"));
    // A clean fixture passes.
    let report = fcb::analyze_log(&fcb::parse_log_text(&log));
    assert_eq!(report.get("gate").unwrap().get_bool("passed"), Some(true));
    assert_eq!(
        report
            .get("scaling")
            .unwrap()
            .get("abandoned_vs_legitimate")
            .unwrap()
            .as_arr()
            .unwrap()[0]
            .get_i64("retained_thms"),
        Some(50)
    );
    // Wrong prefix, long message, fingerprint change and unverified success fail the gate.
    for (needle, repl) in [
        ("fail_prefix=FWD_CERT_NOMATCH", "fail_prefix=NOFAIL"),
        ("fail_msg_len=77", "fail_msg_len=2000"),
        ("kernel_fp_unchanged=1", "kernel_fp_unchanged=0"),
        ("success_checked=1", "success_checked=0"),
    ] {
        let mutated = log.replace(needle, repl);
        let r = fcb::analyze_log(&fcb::parse_log_text(&mutated));
        assert_eq!(
            r.get("gate").unwrap().get_bool("passed"),
            Some(false),
            "{needle}"
        );
    }
    let guard = log.replace(
        "fail_prefix=FWD_CERT_NOMATCH",
        "fail_prefix=FWD_ARITH_GUARD",
    );
    let r = fcb::analyze_log(&fcb::parse_log_text(&guard));
    let failures = r
        .get("gate")
        .unwrap()
        .get("failures")
        .unwrap()
        .as_arr()
        .unwrap();
    assert!(failures
        .iter()
        .any(|f| f.as_str().unwrap_or("").contains("FWD_CERT_NOMATCH")));

    // Regression and named block contracts.
    let reg = fcb::linear_regression(&[0.0, 1.0, 2.0], &[1.0, 3.0, 5.0]).unwrap();
    assert_eq!(reg.get_f64("slope"), Some(2.0));
    assert_eq!(reg.get_f64("intercept"), Some(1.0));
    assert_eq!(reg.get_f64("r2"), Some(1.0));
    assert!(fcb::extract_named_block("(* BEGIN X *)a(* END Y *)", "X").is_err());
    assert!(
        fcb::extract_named_block("(* BEGIN X *)(* END X *)(* BEGIN X *)(* END X *)", "X").is_err()
    );

    // Script assembly is byte-identical to the recorded Python hash.
    let script = fcb::build_script(&[1, 10], &[10], true, 2, 1, 1, 1, true, 9, 9, 1).unwrap();
    let expected_hash = text(&fixtures().join("benchmark/expected_script_sha256.txt"));
    assert_eq!(
        sha256::hex(script.as_bytes()),
        expected_hash.trim(),
        "script assembly parity"
    );
    for token in [
        "#load \"unix.cma\";;",
        "module Tek_mem_probe = struct",
        "open Hol_lib",
        "let fcb_n_list = [1; 10];;",
        "let fcb_mixed_n_list = [10];;",
        "let fcb_restore_iterations = 2;;",
        "fwd_prove_imps",
        "fwd_reclaim_after_failure",
        "fcb_restore_snapshot",
        "FCB_STEP",
        "FCB_DONE",
        "stage_terms",
    ] {
        assert!(script.contains(token), "missing token {token}");
    }
}

#[test]
fn evidence_store_streaming_parser_bounded_units() {
    // Direct module test hooks ensure chunk-boundary invariance without Python.
    let data = br#"{"rows":[{"a":1,"b":0.5,"flag":true,"none":null,"s":"v"},{"a":2,"b":1.5}],"empty":[],"obj":{}}"#;
    let tmp = TempDir::new("stream");
    let path = tmp.path().join("doc.json");
    fs::write(&path, data).unwrap();
    let summary = evidence_store::analyze_source(
        Some(path.to_string_lossy().as_ref()),
        None,
        None,
        "auto",
        1 << 20,
        4096,
    )
    .unwrap();
    assert_eq!(summary.get("counts").unwrap().get_i64("objects"), Some(4));
    assert_eq!(summary.get("counts").unwrap().get_i64("arrays"), Some(2));
    assert_eq!(summary.get("counts").unwrap().get_i64("numbers"), Some(4));
    assert_eq!(
        summary
            .get("numeric_fields")
            .unwrap()
            .get("rows[].a")
            .unwrap()
            .get_i64("count"),
        Some(2)
    );
    // Empty/incomplete JSON and bad JSONL refuse explicitly.
    let bad = tmp.path().join("bad.json");
    fs::write(&bad, b"{\"a\":}").unwrap();
    let err = evidence_store::analyze_source(
        Some(bad.to_string_lossy().as_ref()),
        None,
        None,
        "json",
        1 << 20,
        4096,
    )
    .unwrap_err();
    assert_eq!(err.code, "json-stream-error");
    let badjsonl = tmp.path().join("bad.jsonl");
    fs::write(&badjsonl, b"not json\n").unwrap();
    let err = evidence_store::analyze_source(
        Some(badjsonl.to_string_lossy().as_ref()),
        None,
        None,
        "jsonl",
        1 << 20,
        4096,
    )
    .unwrap_err();
    assert_eq!(err.code, "json-stream-error");
    let _ = read_json_str_py;
}
