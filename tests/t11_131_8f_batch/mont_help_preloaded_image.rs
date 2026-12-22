//! Native port of `tests/test_mont_help_preloaded_image.py` (11 tests).
//! Uses the native generator binary, native guard binary, and the native-backed
//! sealed capture plan; no Python runtime is invoked.

use std::fs;
use std::path::{Path, PathBuf};

use crate::support::*;

const MARKER_TOKEN: &str = "TEKMERION_PRELOADED_IMAGE_MARKER_V1";

fn mont() -> PathBuf {
    repo_root().join("research/dev-corpus/mont")
}
fn build_script() -> PathBuf {
    mont().join("build_mont_help_image.sh")
}
fn check_replay() -> PathBuf {
    mont().join("check_mont_help_image_replay.sh")
}
fn image_path() -> PathBuf {
    mont().join("mont_help.image")
}
fn semantics_path() -> PathBuf {
    mont().join("mont_help_image.semantics.txt")
}
fn digest_path() -> PathBuf {
    mont().join("mont_help_image.digest")
}
fn dev_manifest() -> PathBuf {
    mont().join("sealed-manifest.json")
}
fn sources() -> Vec<PathBuf> {
    vec![
        repo_root().join("research/dev-corpus/shared/mont_telescopes.ml"),
        mont().join("mont_help_extra.ml"),
        mont().join("mont_help_widths.ml"),
    ]
}

fn parse_digests(path: &Path) -> Vec<(String, String)> {
    let text = fs::read_to_string(path).unwrap();
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=') {
            out.push((key.to_string(), value.to_string()));
        }
    }
    out
}

fn digest_value(path: &Path, key: &str) -> String {
    parse_digests(path)
        .into_iter()
        .find(|(k, _)| k == key)
        .unwrap_or_else(|| panic!("missing digest key {key}"))
        .1
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'
}

fn committed_theorem_names() -> Vec<String> {
    // Mirrors Python `re.compile(r"(?m)^let\s+([A-Z][A-Z0-9_]*)\s*=\s*(?:prove|TAUT|mont_inst_select_mod|mont_inst_correction)\b")`;
    // Python `\s` includes newlines, so `let NAME =\n  mont_inst_correction` matches.
    let mut names = Vec::new();
    for path in sources() {
        let text = fs::read_to_string(&path).unwrap();
        let chars: Vec<char> = text.chars().collect();
        let mut pos = 0usize;
        while pos < chars.len() {
            let at_line_start = pos == 0 || chars[pos - 1] == '\n';
            if at_line_start && chars[pos..].starts_with(&['l', 'e', 't']) {
                let mut p = pos + 3;
                if p < chars.len() && chars[p].is_whitespace() {
                    while p < chars.len() && chars[p].is_whitespace() {
                        p += 1;
                    }
                    if p < chars.len() && chars[p].is_ascii_uppercase() {
                        let start = p;
                        while p < chars.len() && is_name_char(chars[p]) {
                            p += 1;
                        }
                        let name: String = chars[start..p].iter().collect();
                        while p < chars.len() && chars[p].is_whitespace() {
                            p += 1;
                        }
                        if p < chars.len() && chars[p] == '=' {
                            p += 1;
                            while p < chars.len() && chars[p].is_whitespace() {
                                p += 1;
                            }
                            let rest: String = chars[p..].iter().collect();
                            for keyword in [
                                "prove",
                                "TAUT",
                                "mont_inst_select_mod",
                                "mont_inst_correction",
                            ] {
                                if let Some(after) = rest.strip_prefix(keyword) {
                                    let boundary_ok = after
                                        .chars()
                                        .next()
                                        .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
                                        .unwrap_or(true);
                                    if boundary_ok {
                                        names.push(name.clone());
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            pos += 1;
        }
    }
    names
}

#[test]
fn committed_image_and_semantics_pinned() {
    let image = image_path();
    let semantics = semantics_path();
    let digest = digest_path();
    assert!(image.is_file());
    assert!(semantics.is_file());
    assert!(digest.is_file());
    let image_size = fs::metadata(&image).unwrap().len();
    assert!(image_size < 8_388_608);
    assert_eq!(
        digest_value(&digest, "format"),
        "tekmerion-mont-help-image/v1"
    );
    assert_eq!(digest_value(&digest, "image_bytes"), image_size.to_string());
    assert_eq!(digest_value(&digest, "image_sha256"), sha256_file(&image));
    assert_eq!(
        digest_value(&digest, "semantics_sha256"),
        sha256_file(&semantics)
    );
    assert_eq!(digest_value(&digest, "theorems"), "118");
    let text = fs::read_to_string(&digest).unwrap();
    let input_lines: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("input="))
        .collect();
    assert!(input_lines.len() >= 6);
    for line in input_lines {
        let body = &line["input=".len()..];
        let (rel, sha) = body.split_once(" sha256=").expect("input line format");
        let path = repo_root().join(rel);
        assert!(path.is_file(), "{rel}");
        assert_eq!(sha, sha256_file(&path), "{rel}");
    }
}

#[test]
fn semantics_table_covers_all_bindings_and_basic_axioms_only() {
    let text = fs::read_to_string(semantics_path()).unwrap();
    assert!(text.starts_with("MONT_HELP_SEMANTICS_V1\n"));
    let lines: Vec<&str> = text.lines().collect();
    let thm_lines: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| line.starts_with("thm="))
        .collect();
    let names: Vec<String> = thm_lines
        .iter()
        .map(|line| {
            line.split_once(' ')
                .map(|(head, _)| head["thm=".len()..].to_string())
                .unwrap_or_else(|| line["thm=".len()..].to_string())
        })
        .collect();
    assert_eq!(names.len(), 118);
    let unique: std::collections::BTreeSet<&String> = names.iter().collect();
    assert_eq!(unique.len(), 118);
    assert_eq!(names, committed_theorem_names());
    for line in &thm_lines {
        let after_thm = line.strip_prefix("thm=").expect("thm prefix");
        let (name, rest) = after_thm.split_once(' ').expect("thm fields");
        assert!(
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "line {line}"
        );
        let fields: Vec<&str> = rest.split(' ').collect();
        assert_eq!(fields.len(), 4, "line {line}");
        assert!(fields[0].starts_with("mask="), "line {line}");
        let mask_text = &fields[0]["mask=".len()..];
        assert!(
            mask_text.chars().all(|c| c.is_ascii_digit() || c == ','),
            "line {line}"
        );
        for value in mask_text.split(',').filter(|x| !x.is_empty()) {
            assert!(
                matches!(value, "1" | "2" | "3"),
                "line {line} mask value {value}"
            );
        }
        assert!(fields[1].starts_with("hyps="), "line {line}");
        let hyps = &fields[1]["hyps=".len()..];
        assert!(
            !hyps.is_empty() && hyps.chars().all(|c| c.is_ascii_digit()),
            "line {line}"
        );
        assert!(fields[2].starts_with("concl_sha256="), "line {line}");
        assert!(fields[3].starts_with("hyps_sha256="), "line {line}");
        let concl = &fields[2]["concl_sha256=".len()..];
        let hyps_sha = &fields[3]["hyps_sha256=".len()..];
        for hex in [concl, hyps_sha] {
            assert_eq!(hex.len(), 64, "line {line}");
            assert!(
                hex.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
                "line {line}"
            );
        }
    }
    let axioms: Vec<&str> = {
        let mut v: Vec<&str> = lines
            .iter()
            .copied()
            .filter(|line| line.starts_with("axiom="))
            .collect();
        v.sort();
        v
    };
    let axiom_keys: Vec<&str> = axioms
        .iter()
        .map(|a| a.split_once(':').map(|(k, _)| k).unwrap_or(a))
        .collect();
    assert_eq!(axiom_keys, vec!["axiom=1", "axiom=2", "axiom=3"]);
    assert!(!text.contains("new_axiom"));
}

#[test]
fn emitter_is_deterministic_and_matches_committed_inputs() {
    let tmp = TempDir::new("mont-emitter");
    let info_sha = digest_value(&digest_path(), "image_sha256");
    let image_abs = fs::canonicalize(image_path()).unwrap();
    let image_abs = image_abs.to_string_lossy().into_owned();
    let gen_bin = "dev_corpus_mont_gen_mont_help_image";
    for mode in ["gen", "check"] {
        let a = tmp.path().join(format!("{mode}_a.ml"));
        let b = tmp.path().join(format!("{mode}_b.ml"));
        for out in [&a, &b] {
            let run = run_bin_strings(
                gen_bin,
                &[mode, "--out", out.to_str().unwrap()],
                &repo_root(),
                &[],
            );
            assert_eq!(run.code, 0, "{}", run.stderr);
        }
        assert_eq!(fs::read(&a).unwrap(), fs::read(&b).unwrap(), "{mode}");
    }
    let loader_a = tmp.path().join("loader_a.ml");
    let loader_b = tmp.path().join("loader_b.ml");
    for out in [&loader_a, &loader_b] {
        let run = run_bin_strings(
            gen_bin,
            &[
                "loader",
                "--out",
                out.to_str().unwrap(),
                "--image",
                &image_abs,
                "--sha256",
                &info_sha,
            ],
            &repo_root(),
            &[],
        );
        assert_eq!(run.code, 0, "{}", run.stderr);
    }
    assert_eq!(fs::read(&loader_a).unwrap(), fs::read(&loader_b).unwrap());
    let loader = fs::read_to_string(&loader_a).unwrap();
    let gen = fs::read_to_string(tmp.path().join("gen_a.ml")).unwrap();
    let check = fs::read_to_string(tmp.path().join("check_a.ml")).unwrap();
    let names = committed_theorem_names();
    assert_eq!(gen.matches("\n  (\"").count(), 118);
    assert_eq!(check.matches("\n  (\"").count(), 118);
    for name in &names {
        let needle = format!("(\"{name}\", {name})");
        assert!(gen.contains(&needle), "gen missing {name}");
        assert!(check.contains(&needle), "check missing {name}");
        let loader_line = format!("let {name} : thm = mont_help_assoc_internal \"{name}\";;");
        assert!(loader.contains(&loader_line), "loader missing {name}");
    }
    assert!(loader.contains(&format!("let mont_help_image_sha256 = \"{info_sha}\";;")));
    assert!(loader.contains(&format!("let mont_help_image_path = \"{image_abs}\";;")));
    assert!(loader.contains(&format!(
        "let tekmerion_preloaded_image_marker = \"{MARKER_TOKEN}\";;"
    )));
    assert!(loader.contains("Marshal.from_string"));
    assert!(!gen.contains(MARKER_TOKEN));
    assert!(!check.contains(MARKER_TOKEN));
    for text in [&gen, &check, &loader] {
        assert!(!text.contains(".bench"));
        assert!(!text.contains("proofs/"));
        assert!(!text.contains("new_axiom"));
    }
    assert!(!loader.contains("prove("));
    assert!(!loader.contains("TAUT"));
    for needle in [
        "let r_add_tm = `(+) : real -> real -> real`;;",
        "let mont_val w = mk_comb(r_of_num_tm, mk_comb(val_tm, w));;",
        "let mk_acc_lhs pos k =",
    ] {
        assert!(loader.contains(needle), "loader missing {needle}");
    }
}

#[test]
fn build_script_syntax_and_caps() {
    let build = build_script();
    let syntax = run_os(&["bash", "-n", build.to_str().unwrap()], &repo_root(), &[]);
    assert_eq!(syntax.code, 0, "{}", syntax.stderr);
    let text = fs::read_to_string(&build).unwrap();
    assert!(text.contains("tools/cap.sh"));
    assert!(text.contains("--use-image"));
    assert!(text.contains("mont_help_image.digest"));
    assert!(text.contains("TEKMERION_PRELOADED_IMAGE_MARKER"));
    assert!(text.contains(MARKER_TOKEN));
    assert!(!text.contains("new_axiom"));
    let replay_build = mont().join("build_mont_help.sh");
    assert!(replay_build.is_file());
    assert!(fs::read_to_string(&replay_build)
        .unwrap()
        .contains("TEKMERION_PRELOADED_IMAGE_MARKER"));
    let replay = check_replay();
    assert!(replay.is_file());
    let syntax = run_os(&["bash", "-n", replay.to_str().unwrap()], &repo_root(), &[]);
    assert_eq!(syntax.code, 0, "{}", syntax.stderr);
    let replay_text = fs::read_to_string(&replay).unwrap();
    assert!(replay_text.contains("tools/cap.sh"));
    assert!(replay_text.contains("MONT_HELP_REPLAY_CHECK_OK"));
    assert!(replay_text.contains("--compare-only"));
}

#[test]
fn dev_corpus_manifest_matches_committed_files() {
    let data = parse_j_file(&dev_manifest());
    assert_eq!(data.get("synthetic").and_then(|v| v.as_bool()), Some(true));
    let tasks = data.get("tasks").and_then(|v| v.as_arr()).expect("tasks");
    assert_eq!(tasks.len(), 6);
    for entry in tasks {
        let object_rel = entry.get("object_path").and_then(|v| v.as_str()).unwrap();
        let statement_rel = entry
            .get("statement_path")
            .and_then(|v| v.as_str())
            .unwrap();
        let obj = mont().join(object_rel);
        let stmt = mont().join(statement_rel);
        assert!(obj.is_file(), "{}", obj.display());
        assert!(stmt.is_file(), "{}", stmt.display());
        assert_eq!(
            entry.get("object_sha256").and_then(|v| v.as_str()),
            Some(sha256_file(&obj).as_str())
        );
        assert_eq!(
            entry.get("statement_sha256").and_then(|v| v.as_str()),
            Some(sha256_file(&stmt).as_str())
        );
        let task = entry.get("task").and_then(|v| v.as_str()).unwrap();
        assert!(task.to_lowercase().contains("_dev_"));
    }
}

#[test]
fn replay_control_compare_only_accepts_and_fails_closed() {
    let script = check_replay();
    let script_s = script.to_str().unwrap();
    let ok = run_os(
        &[
            "bash",
            script_s,
            "--compare-only",
            image_path().to_str().unwrap(),
            semantics_path().to_str().unwrap(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(ok.code, 0, "{}", ok.stderr);
    assert!(ok.stdout.contains("MONT_HELP_REPLAY_CHECK_OK"));
    let tmp = TempDir::new("mont-replay");
    let mut bad_sem_bytes = fs::read(semantics_path()).unwrap();
    bad_sem_bytes.extend_from_slice(b"# tampered\n");
    let bad_sem = tmp.path().join("semantics.txt");
    fs::write(&bad_sem, &bad_sem_bytes).unwrap();
    let res = run_os(
        &[
            "bash",
            script_s,
            "--compare-only",
            image_path().to_str().unwrap(),
            bad_sem.to_str().unwrap(),
        ],
        &repo_root(),
        &[],
    );
    assert_ne!(res.code, 0);
    assert!(res.stderr.contains("MONT_HELP_REPLAY_CHECK_FAIL"));
    assert!(res.stderr.contains("semantics-sha256-mismatch"));
    let bad_image = tmp.path().join("mont_help.image");
    let mut data = fs::read(image_path()).unwrap();
    let last = data.len() - 1;
    data[last] ^= 0x01;
    fs::write(&bad_image, &data).unwrap();
    let res = run_os(
        &[
            "bash",
            script_s,
            "--compare-only",
            bad_image.to_str().unwrap(),
            semantics_path().to_str().unwrap(),
        ],
        &repo_root(),
        &[],
    );
    assert_ne!(res.code, 0);
    assert!(res.stderr.contains("MONT_HELP_REPLAY_CHECK_FAIL"));
    assert!(res.stderr.contains("image-sha256-mismatch"));
    let res = run_os(
        &[
            "bash",
            script_s,
            "--compare-only",
            image_path().to_str().unwrap(),
            tmp.path().join("missing.txt").to_str().unwrap(),
        ],
        &repo_root(),
        &[],
    );
    assert_ne!(res.code, 0);
    assert!(res.stderr.contains("semantics-missing"));
}

struct GuardFixture {
    root: PathBuf,
    task: String,
    obj: PathBuf,
    stmt: PathBuf,
    manifest: PathBuf,
    preloaded: PathBuf,
    source_only: PathBuf,
    replay: PathBuf,
}

fn guard_fixture(tmp: &Path) -> GuardFixture {
    let root = tmp.join("repo");
    let dev = root.join("research/dev-corpus/fixture");
    fs::create_dir_all(&dev).unwrap();
    let obj = dev.join("obj.o");
    fs::write(&obj, b"fixture-object\n").unwrap();
    let stmt = dev.join("query.txt");
    fs::write(&stmt, b"fixture query\n").unwrap();
    let task = "arm.fixture_dev.FIXTURE_DEV_CORRECT";
    let manifest = dev.join("sealed-manifest.json");
    let manifest_json = format!(
        "{{\n  \"protocol\": \"tekmerion-sealed\",\n  \"version\": 1,\n  \"synthetic\": true,\n  \"tasks\": [\n    {{\n      \"arch\": \"arm\",\n      \"task\": \"{task}\",\n      \"object_path\": \"obj.o\",\n      \"object_sha256\": \"{}\",\n      \"statement_path\": \"query.txt\",\n      \"statement_sha256\": \"{}\",\n      \"status\": \"valid\"\n    }}\n  ]\n}}\n",
        sha256_file(&obj),
        sha256_file(&stmt)
    );
    fs::write(&manifest, manifest_json).unwrap();
    fs::create_dir_all(root.join("research/axis-a")).unwrap();
    fs::write(
        root.join("research/axis-a/coverage.csv"),
        b"task\narm.bignum_add.BIGNUM_ADD_CORRECT\n",
    )
    .unwrap();
    let sealed = root.join("research/sealed");
    fs::create_dir_all(&sealed).unwrap();
    fs::write(
        sealed.join("reserve-populations.json"),
        b"{\"rows\": [{\"task\": \"arm.bignum_modinv.BIGNUM_MODINV_CORRECT\"}]}\n",
    )
    .unwrap();
    let preloaded = tmp.join("preloaded_lib");
    fs::create_dir_all(&preloaded).unwrap();
    fs::write(
        preloaded.join("TEKMERION_PRELOADED_IMAGE_MARKER"),
        format!("format=tekmerion-preloaded-image-marker/v1\nmarker={MARKER_TOKEN}\n"),
    )
    .unwrap();
    fs::write(
        preloaded.join("mont_help.ml"),
        format!(
            "let tekmerion_preloaded_image_marker = \"{MARKER_TOKEN}\";;\nlet x = Marshal.from_string \"x\" 0;;\n"
        ),
    )
    .unwrap();
    fs::write(preloaded.join("mont_help.cmx"), b"").unwrap();
    fs::write(preloaded.join("mont_help.cmi"), b"").unwrap();
    let source_only = tmp.join("source_only_lib");
    fs::create_dir_all(&source_only).unwrap();
    fs::write(
        source_only.join("mont_help.ml"),
        b"let x = Marshal.from_string \"x\" 0;;\n",
    )
    .unwrap();
    let replay = tmp.join("replay_lib");
    fs::create_dir_all(&replay).unwrap();
    fs::write(replay.join("mont_help.ml"), b"let x = 1;;\n").unwrap();
    fs::write(replay.join("mont_help.cmx"), b"").unwrap();
    fs::write(replay.join("mont_help.cmi"), b"").unwrap();
    GuardFixture {
        root,
        task: task.to_string(),
        obj,
        stmt,
        manifest,
        preloaded,
        source_only,
        replay,
    }
}

fn guard_run(
    fx: &GuardFixture,
    task: &str,
    library: &Path,
    obj: &Path,
    stmt: &Path,
    manifest: Option<&Path>,
    extra: &[&str],
    allow: bool,
) -> Run {
    let mut args: Vec<String> = vec![
        "--task".into(),
        task.into(),
        "--arch".into(),
        "arm".into(),
        "--library-dir".into(),
        library.to_string_lossy().into_owned(),
        "--object".into(),
        obj.to_string_lossy().into_owned(),
        "--statement".into(),
        stmt.to_string_lossy().into_owned(),
        "--repo-root".into(),
        fx.root.to_string_lossy().into_owned(),
    ];
    if let Some(manifest) = manifest {
        args.push("--manifest".into());
        args.push(manifest.to_string_lossy().into_owned());
    }
    for module in extra {
        args.push("--extra-module".into());
        args.push((*module).into());
    }
    if allow {
        args.push("--allow-preloaded-image-dev-corpus".into());
    }
    run_bin_in("library_trust_guard", &args, &repo_root(), &[])
}

#[test]
fn guard_refuses_preloaded_library_by_default() {
    let tmp = TempDir::new("guard-default");
    let fx = guard_fixture(tmp.path());
    let res = guard_run(
        &fx,
        &fx.task,
        &fx.preloaded,
        &fx.obj,
        &fx.stmt,
        Some(&fx.manifest),
        &["mont_help"],
        false,
    );
    assert_eq!(res.code, 3, "{}{}", res.stdout, res.stderr);
    assert!(res.stderr.contains("preloaded-image-forbidden"));
    assert!(res.stderr.contains("sealed: refused: preloaded-image"));
    assert!(res.stderr.contains("marker-file:"));
    assert!(res.stderr.contains("preloaded-evidence="));
    let src = guard_run(
        &fx,
        &fx.task,
        &fx.source_only,
        &fx.obj,
        &fx.stmt,
        Some(&fx.manifest),
        &["mont_help"],
        false,
    );
    assert_eq!(src.code, 3, "{}{}", src.stdout, src.stderr);
    assert!(src.stderr.contains("marshal-from-string:"));
}

#[test]
fn guard_dev_opt_in_is_narrow_and_fails_closed() {
    let tmp = TempDir::new("guard-optin");
    let fx = guard_fixture(tmp.path());
    let ok = guard_run(
        &fx,
        &fx.task,
        &fx.preloaded,
        &fx.obj,
        &fx.stmt,
        Some(&fx.manifest),
        &["mont_help"],
        true,
    );
    assert_eq!(ok.code, 0, "{}{}", ok.stdout, ok.stderr);
    assert!(ok.stdout.contains("preloaded-image-dev-corpus-opt-in"));
    for (task, needle) in [
        (
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "task-is-benchmark-or-reserve-id",
        ),
        (
            "arm.bignum_modinv.BIGNUM_MODINV_CORRECT",
            "task-is-benchmark-or-reserve-id",
        ),
        (
            "arm.fixture_dev.NOT_IN_MANIFEST_CORRECT",
            "task-not-in-dev-corpus-manifest",
        ),
    ] {
        let res = guard_run(
            &fx,
            task,
            &fx.preloaded,
            &fx.obj,
            &fx.stmt,
            Some(&fx.manifest),
            &["mont_help"],
            true,
        );
        assert_eq!(res.code, 3, "{}{}", res.stdout, res.stderr);
        assert!(res.stderr.contains(needle), "stderr={}", res.stderr);
    }
    let outside_obj = fx.root.join("outside.o");
    fs::write(&outside_obj, b"outside\n").unwrap();
    let res = guard_run(
        &fx,
        &fx.task,
        &fx.preloaded,
        &outside_obj,
        &fx.stmt,
        Some(&fx.manifest),
        &[],
        true,
    );
    assert_eq!(res.code, 3);
    assert!(res.stderr.contains("object-outside-dev-corpus"));
    let outside_stmt = fx.root.join("outside.txt");
    fs::write(&outside_stmt, b"outside\n").unwrap();
    let res = guard_run(
        &fx,
        &fx.task,
        &fx.preloaded,
        &fx.obj,
        &outside_stmt,
        Some(&fx.manifest),
        &[],
        true,
    );
    assert_eq!(res.code, 3);
    assert!(res.stderr.contains("statement-outside-dev-corpus"));
    let outside_manifest = fx.root.join("research/sealed/dev-manifest.json");
    fs::write(&outside_manifest, fs::read(&fx.manifest).unwrap()).unwrap();
    let res = guard_run(
        &fx,
        &fx.task,
        &fx.preloaded,
        &fx.obj,
        &fx.stmt,
        Some(&outside_manifest),
        &[],
        true,
    );
    assert_eq!(res.code, 3);
    assert!(res.stderr.contains("manifest-outside-dev-corpus"));
    let res = guard_run(
        &fx,
        &fx.task,
        &fx.preloaded,
        &fx.obj,
        &fx.stmt,
        None,
        &[],
        true,
    );
    assert_eq!(res.code, 3);
    assert!(res.stderr.contains("dev-corpus-manifest-missing"));
    fs::write(
        fx.root.join("research/sealed/reserve-populations.json"),
        b"{not json\n",
    )
    .unwrap();
    let res = guard_run(
        &fx,
        &fx.task,
        &fx.preloaded,
        &fx.obj,
        &fx.stmt,
        Some(&fx.manifest),
        &[],
        true,
    );
    assert_eq!(res.code, 3);
    assert!(res.stderr.contains("benchmark-reserve-ids-unverifiable"));
}

#[test]
fn guard_accepts_kernel_replay_library() {
    let tmp = TempDir::new("guard-replay");
    let fx = guard_fixture(tmp.path());
    let res = guard_run(
        &fx,
        "arm.bignum_add.BIGNUM_ADD_CORRECT",
        &fx.replay,
        &fx.obj,
        &fx.stmt,
        Some(&fx.manifest),
        &["mont_help"],
        false,
    );
    assert_eq!(res.code, 0, "{}{}", res.stdout, res.stderr);
    assert!(res.stdout.contains("reason=no-preloaded-image-marker"));
}

fn capture_fixture_lib(path: &Path, preloaded: bool) {
    fs::create_dir_all(path).unwrap();
    for name in [
        "x25_prelude_arm.cmx",
        "x25_defs.cmx",
        "dev_moduli.cmx",
        "dev_moduli.cmi",
        "mont_help.cmx",
        "mont_help.cmi",
    ] {
        fs::write(path.join(name), b"").unwrap();
    }
    fs::write(path.join("dev_moduli.ml"), b"let x = 1;;\n").unwrap();
    if preloaded {
        fs::write(
            path.join("TEKMERION_PRELOADED_IMAGE_MARKER"),
            format!("format=tekmerion-preloaded-image-marker/v1\nmarker={MARKER_TOKEN}\n"),
        )
        .unwrap();
        fs::write(
            path.join("mont_help.ml"),
            format!(
                "let tekmerion_preloaded_image_marker = \"{MARKER_TOKEN}\";;\nlet x = Marshal.from_string \"x\" 0;;\n"
            ),
        )
        .unwrap();
    } else {
        let mut combined = String::new();
        for source in sources() {
            combined.push_str(&fs::read_to_string(&source).unwrap());
        }
        fs::write(path.join("mont_help.ml"), combined).unwrap();
    }
}

#[test]
fn sealed_capture_refuses_preloaded_image_and_honours_dev_opt_in() {
    let tmp = TempDir::new("mont-capture");
    let answer = tmp.path().join("answer.tactic");
    fs::write(&answer, b"ALL_TAC\n").unwrap();
    let preloaded = tmp.path().join("preloaded");
    capture_fixture_lib(&preloaded, true);
    let replay = tmp.path().join("replay");
    capture_fixture_lib(&replay, false);
    let capture = repo_root().join("tools/sealed_capture.sh");
    let base: Vec<String> = vec![
        "bash".into(),
        capture.to_string_lossy().into_owned(),
        "--arch".into(),
        "arm".into(),
        "--statement".into(),
        mont()
            .join("query_montmul_n4.txt")
            .to_string_lossy()
            .into_owned(),
        "--extra-module".into(),
        "dev_moduli".into(),
        "--extra-module".into(),
        "mont_help".into(),
        "--answer".into(),
        answer.to_string_lossy().into_owned(),
        "--object".into(),
        mont()
            .join("bignum_montmul_dev_n4.o")
            .to_string_lossy()
            .into_owned(),
        "--sealed-manifest".into(),
        dev_manifest().to_string_lossy().into_owned(),
        "--plan-only".into(),
    ];
    let dev_task = "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT";
    let mut args = base.clone();
    args.extend(strings(&[
        "--task",
        dev_task,
        "--library-dir",
        preloaded.to_str().unwrap(),
    ]));
    let res = run_args(&args, &repo_root(), &[]);
    assert_eq!(res.code, 3, "{}{}", res.stdout, res.stderr);
    assert!(res.stderr.contains("sealed: refused: preloaded-image"));
    assert!(!res.stdout.contains("===CAPTURE PLAN==="));
    let mut args = base.clone();
    args.extend(strings(&[
        "--task",
        dev_task,
        "--library-dir",
        preloaded.to_str().unwrap(),
        "--allow-preloaded-image-dev-corpus",
    ]));
    let res = run_args(&args, &repo_root(), &[]);
    assert_eq!(res.code, 0, "{}{}", res.stdout, res.stderr);
    assert!(res.stdout.contains("===CAPTURE PLAN==="));
    assert!(res.stdout.contains("preloaded-image-dev-corpus-opt-in"));
    assert!(res
        .stdout
        .contains("expected_statement_sha256=derive-in-capture"));
    let mut args = base.clone();
    args.extend(strings(&[
        "--task",
        dev_task,
        "--library-dir",
        replay.to_str().unwrap(),
    ]));
    let res = run_args(&args, &repo_root(), &[]);
    assert_eq!(res.code, 0, "{}{}", res.stdout, res.stderr);
    assert!(res.stdout.contains("===CAPTURE PLAN==="));
    for task in [
        "arm.bignum_add.BIGNUM_ADD_CORRECT",
        "arm.bignum_modinv.BIGNUM_MODINV_CORRECT",
    ] {
        let mut args = base.clone();
        args.extend(strings(&[
            "--task",
            task,
            "--library-dir",
            preloaded.to_str().unwrap(),
            "--allow-preloaded-image-dev-corpus",
        ]));
        let res = run_args(&args, &repo_root(), &[]);
        assert_eq!(res.code, 3, "{}{}", res.stdout, res.stderr);
        assert!(res.stderr.contains("task-is-benchmark-or-reserve-id"));
        assert!(!res.stdout.contains("===CAPTURE PLAN==="));
    }
}

#[test]
fn committed_sources_introduce_no_axioms() {
    let mut paths = sources();
    paths.push(mont().join("dev_moduli.ml"));
    for path in paths {
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("new_axiom"), "{}", path.display());
    }
}
