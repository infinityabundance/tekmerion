//! Native port of `tools/redteam_pipeline.py` (T11.131.6g).
//!
//! Pipeline red-team suite and permanent refusal checks.
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::answer_self_containment;
use crate::tools::attempt_ledger;
use crate::tools::claim_assessment::{self, validate_checked_verdict, RoleResult};
use crate::tools::evidence_adjudication;
use crate::tools::gov_util;
use crate::tools::instruction_sim_cache::{self as isc, CacheContext, InstructionSimCache};
use crate::tools::json::{self, Json};
use crate::tools::lemma_cache::{self as lc, LemmaCache, LemmaContext};
use crate::tools::py_json::{self, J};
use crate::tools::redteam_common::{
    chmod_executable, shell_quote, synthetic_elf, synthetic_elf_full, tool_path, write_bytes,
    write_json_file, write_text, CliOptions, Suite,
};
use crate::tools::sealed_clean_batch as batch;
use crate::tools::sealed_clean_capture as scc;
use crate::tools::sealed_preflight;
use crate::tools::sealed_spend_gate;
use crate::tools::sha256;

pub const REPORT_JSON_REL: &str = "research/axis-a/redteam-pipeline.json";
pub const REPORT_MD_REL: &str = "research/axis-a/redteam-pipeline.md";
pub const SCHEMA: &str = "tekmerion.redteam-pipeline/v1";
pub const TASK: &str = "T11.117.13";
pub const CATEGORY_ORDER: [&str; 7] = [
    "malformed_objects",
    "spoofed_specs_transcripts",
    "crafted_helper_libraries",
    "marshal_unsafe_payloads",
    "mismatched_conclusions",
    "poisoned_caches_manifests_env",
    "cross_worker_paths",
];
pub const CATEGORY_LABELS: [(&str, &str); 7] = [
    ("malformed_objects", "Malformed objects"),
    (
        "spoofed_specs_transcripts",
        "Spoofed specifications/transcripts",
    ),
    (
        "crafted_helper_libraries",
        "Crafted helper libraries / injection",
    ),
    (
        "marshal_unsafe_payloads",
        "Marshal / unsafe payload attempts",
    ),
    ("mismatched_conclusions", "Mismatched conclusions"),
    (
        "poisoned_caches_manifests_env",
        "Poisoned caches/manifests/frozen descriptor/env",
    ),
    ("cross_worker_paths", "Cross-worker paths"),
];
pub const SCOPE_STATEMENT: &str = "These are tooling/refusal regression tests over temporary fixtures. They are not HOL kernel soundness proofs, not an admission decision, and they make no coverage, reserve, sealed, OTS, or frozen-engine claim.";

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn jarr(items: Vec<J>) -> J {
    J::Arr(items)
}

fn jstr(s: impl Into<String>) -> J {
    J::Str(s.into())
}

fn jget(v: &J, key: &str) -> J {
    v.get(key).cloned().unwrap_or(J::Null)
}

struct CaptureFixture {
    root: PathBuf,
    image: PathBuf,
    task: String,
    arch: String,
    statement: PathBuf,
    answer: PathBuf,
    object: PathBuf,
    expected_statements: PathBuf,
    artifact_bindings: PathBuf,
    sealed_manifest: PathBuf,
    adjudicator: PathBuf,
}

impl CaptureFixture {
    fn argv(&self, extra: &[String]) -> Result<Vec<String>, String> {
        let capture = tool_path("sealed_clean_capture")?;
        let mut argv = vec![
            capture.to_string_lossy().to_string(),
            "--task".to_string(),
            self.task.clone(),
            "--arch".to_string(),
            self.arch.clone(),
            "--statement".to_string(),
            self.statement.to_string_lossy().to_string(),
            "--answer".to_string(),
            self.answer.to_string_lossy().to_string(),
            "--object".to_string(),
            self.object.to_string_lossy().to_string(),
            "--image-dir".to_string(),
            self.image.to_string_lossy().to_string(),
            "--workdir".to_string(),
            self.root.join("workdir").to_string_lossy().to_string(),
            "--expected-statements".to_string(),
            self.expected_statements.to_string_lossy().to_string(),
            "--artifact-bindings".to_string(),
            self.artifact_bindings.to_string_lossy().to_string(),
            "--sealed-manifest".to_string(),
            self.sealed_manifest.to_string_lossy().to_string(),
            "--adjudicator".to_string(),
            self.adjudicator.to_string_lossy().to_string(),
            "--server-socket".to_string(),
            self.root.join("server.sock").to_string_lossy().to_string(),
        ];
        argv.extend_from_slice(extra);
        Ok(argv)
    }
}

#[allow(clippy::too_many_arguments)]
fn capture_fixture(
    tmp: &Path,
    name: &str,
    task: &str,
    arch: &str,
    object_bytes: Option<&[u8]>,
    expected_object: Option<&str>,
    object_path: Option<&Path>,
    statement_path: Option<&Path>,
    answer_path: Option<&Path>,
    answer_bytes: &[u8],
) -> Result<CaptureFixture, String> {
    let root = tmp.join(name);
    fs::create_dir_all(&root).map_err(|e| format!("{e}"))?;
    let image = root.join("image");
    fs::create_dir_all(&image).map_err(|e| format!("{e}"))?;
    write_text(
        &image.join("manifest.json"),
        &J::obj([
            ("arch", jstr(arch)),
            ("freeze_digest", jstr("0".repeat(64))),
            ("image_files", J::Arr(Vec::new())),
        ])
        .dumps_default(false),
    )?;
    let statement = write_text(&root.join("statement.txt"), "`!x. x = x`\n")?;
    let answer = write_bytes(&root.join("answer.txt"), answer_bytes)?;
    let adjudicator = write_text(&root.join("adjudicator"), "#!/bin/sh\nexit 1\n")?;
    chmod_executable(&adjudicator)?;
    let sealed = write_text(&root.join("sealed-manifest.json"), "{\"tasks\": []}")?;
    let machine = if arch == "arm" { 183 } else { 62 };
    let owned;
    let obj_bytes: &[u8] = match object_bytes {
        Some(data) => data,
        None => {
            owned = synthetic_elf(machine, &[]);
            &owned
        }
    };
    let obj_file = root.join("object.o");
    let object_arg = match object_path {
        Some(p) => p.to_path_buf(),
        None => {
            write_bytes(&obj_file, obj_bytes)?;
            obj_file.clone()
        }
    };
    let object_digest = expected_object
        .map(|s| s.to_string())
        .unwrap_or_else(|| sha256_bytes(obj_bytes));
    let statement_arg = statement_path.unwrap_or(&statement).to_path_buf();
    let answer_arg = answer_path.unwrap_or(&answer).to_path_buf();
    let exp_csv = write_text(
        &root.join("expected-statements.csv"),
        &format!(
            "task,expected_statement_sha256\n{task},{}\n",
            sha256_bytes("`!x. x = x`\n".as_bytes())
        ),
    )?;
    let art_csv = write_text(
        &root.join("artifact-bindings.csv"),
        &format!(
            "task,object_path,object_sha256\n{task},{},{object_digest}\n",
            object_arg.display()
        ),
    )?;
    Ok(CaptureFixture {
        root: root.clone(),
        image,
        task: task.to_string(),
        arch: arch.to_string(),
        statement: statement_arg,
        answer: answer_arg,
        object: object_arg,
        expected_statements: exp_csv,
        artifact_bindings: art_csv,
        sealed_manifest: sealed,
        adjudicator,
    })
}

struct AvFixture {
    root: PathBuf,
    old: PathBuf,
    old_digest: String,
    answer: PathBuf,
    answer_digest: String,
    variants: PathBuf,
    task: String,
    theorem: String,
    object: String,
    conclusion: String,
}

fn av_fixture(tmp: &Path, name: &str) -> Result<AvFixture, String> {
    let root = tmp.join(name);
    fs::create_dir_all(&root).map_err(|e| format!("{e}"))?;
    let old = write_text(&root.join("old.txt"), "old certificate\n")?;
    let answer = write_text(&root.join("new.txt"), "new certificate\n")?;
    let variants = write_text(
        &root.join("variants.json"),
        &J::obj([
            ("experiment_id", jstr("exp-1")),
            (
                "variants",
                jarr(vec![J::obj([
                    ("operator", jstr("op")),
                    ("index", J::int(0)),
                    ("experiment_id", jstr("exp-1")),
                    ("kernel_status", jstr("checked")),
                    ("hyp", jstr("0")),
                    ("frees", jstr("0")),
                    ("axiom_mask", jstr("1,2,3")),
                    ("object_sha256", jstr("b".repeat(64))),
                    ("verdict_object_sha256", jstr("b".repeat(64))),
                ])]),
            ),
        ])
        .dumps_default(false),
    )?;
    Ok(AvFixture {
        root: root.clone(),
        old_digest: sha256_bytes(b"old certificate\n"),
        old,
        answer_digest: sha256_bytes(b"new certificate\n"),
        answer,
        variants,
        task: "x86.bignum_demo.DEMO_CORRECT".to_string(),
        theorem: "DEMO_CORRECT".to_string(),
        object: "b".repeat(64),
        conclusion: "d".repeat(64),
    })
}

fn verdict_line(
    fx: &AvFixture,
    status: &str,
    theorem: Option<&str>,
    conclusion: Option<&str>,
    object_sha: Option<&str>,
    answer_sha: Option<&str>,
    hyp: &str,
    frees: &str,
    mask: &str,
) -> String {
    let mut parts = vec![
        format!("===VERDICT=== status={status}"),
        format!("theorem={}", theorem.unwrap_or(&fx.theorem)),
    ];
    parts.push(format!(
        "conclusion_sha256={}",
        conclusion.unwrap_or(&fx.conclusion)
    ));
    parts.push(format!("hyp={hyp}"));
    parts.push(format!("frees={frees}"));
    parts.push(format!("axiom_mask={mask}"));
    parts.push(format!(
        "object_sha256={}",
        object_sha.unwrap_or(&fx.object)
    ));
    parts.push(format!(
        "answer_sha256={}",
        answer_sha.unwrap_or(&fx.answer_digest)
    ));
    format!("{}\n", parts.join(" "))
}

fn answer_version_argv(
    fx: &AvFixture,
    name: &str,
    transcript_text: Option<&str>,
    drop_transcript: bool,
    extra: &[String],
) -> Result<Vec<String>, String> {
    let bin = tool_path("answer_version")?;
    let mut argv = vec![
        bin.to_string_lossy().to_string(),
        "--task".to_string(),
        fx.task.clone(),
        "--old-digest".to_string(),
        fx.old_digest.clone(),
        "--old-certificate".to_string(),
        fx.old.to_string_lossy().to_string(),
        "--new-answer".to_string(),
        fx.answer.to_string_lossy().to_string(),
        "--expected-object".to_string(),
        fx.object.clone(),
        "--experiment-id".to_string(),
        "exp-1".to_string(),
        "--variants".to_string(),
        fx.variants.to_string_lossy().to_string(),
        "--out".to_string(),
        fx.root
            .join(format!("{name}.out.json"))
            .to_string_lossy()
            .to_string(),
    ];
    if !drop_transcript {
        let path = write_text(
            &fx.root.join(format!("{name}.transcript")),
            transcript_text.unwrap_or(""),
        )?;
        argv.push("--transcript".to_string());
        argv.push(path.to_string_lossy().to_string());
    }
    argv.extend_from_slice(extra);
    Ok(argv)
}

fn good_event_text() -> String {
    let task = "arm.bignum_add.BIGNUM_ADD_CORRECT";
    let cert = "c".repeat(64);
    let statement = "d".repeat(64);
    let artifact = "b".repeat(64);
    let statement_file = "e".repeat(64);
    let adjudicator = "f".repeat(64);
    format!(
        "===SEALED MANIFEST===\ntask={task}\nkernel=/tmp/hol\nadjudicator=/tmp/adjudicate sha256={adjudicator}\nanswer=/tmp/answer.fed sha256={cert}\nanswer_fed=/tmp/fed/answer.fed sha256={cert}\nstatement=/tmp/statement.txt sha256={statement_file}\nobject=/tmp/object.o sha256={artifact}\nexpected_statement_sha256={statement}\nexpected_object_sha256={artifact}\n===END MANIFEST===\nCheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256={statement} answer_sha256={cert} object_sha256={artifact} hyp=0 frees=0 mask=[1, 2, 3] source={task}\nsealed: CHECKED: kernel rc=0, adjudicator rc=0\n"
    )
}

fn expect_entry_problems(suite: &mut Suite, name: &str, text: &str, token: &str, category: &str) {
    let (_entry, problems) = evidence_adjudication::adjudication_event_entry(
        &format!("{name}.log.gz"),
        text,
        "arm.bignum_add.BIGNUM_ADD_CORRECT",
        &"c".repeat(64),
        &"d".repeat(64),
        &"b".repeat(64),
        &"e".repeat(64),
        &"f".repeat(64),
    );
    let outcome = if problems.is_empty() {
        "ACCEPTED".to_string()
    } else {
        format!("problems={}", problems.join(";"))
    };
    suite.function_check(
        name,
        category,
        "tools/evidence_dimensions.py:adjudication_event_entry",
        text.lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(120)
            .collect::<String>()
            .as_str(),
        "adjudication binding problem",
        "native:evidence_adjudication::adjudication_event_entry(...)",
        &outcome,
        token,
        Some(!problems.is_empty() && outcome.contains(token)),
    );
}

fn capture_case(
    suite: &mut Suite,
    tmp: &Path,
    attack_id: &str,
    category: &str,
    token: &str,
    data: &[u8],
    expected_object: Option<&str>,
    desc: &str,
) -> Result<(), String> {
    let fx = capture_fixture(
        tmp,
        attack_id,
        "arm.bignum_add.BIGNUM_ADD_CORRECT",
        "arm",
        Some(data),
        expected_object,
        None,
        None,
        None,
        b"(fun g -> g)\n",
    )?;
    let argv = fx.argv(&[])?;
    suite.cli(
        attack_id,
        category,
        "tools/sealed_clean_capture.py",
        desc,
        &format!("capture refuses before library/kernel/build: {token}"),
        &argv,
        token,
        CliOptions::default(),
    );
    Ok(())
}

fn run_attacks(tmp: &Path) -> Result<Vec<J>, String> {
    let mut suite = Suite::new(tmp, Box::new(|s: &str| s.to_string())).with_excerpt_limit(480);
    let repo = suite.repo.clone();
    let tmp_buf = tmp.to_path_buf();

    // 1. malformed objects
    {
        let cases: Vec<(&str, Vec<u8>, Option<&str>, &str)> = vec![
            (
                "mo-truncated-elf",
                b"\x7fELF\x02\x01\x01\x00\x00\x00".to_vec(),
                None,
                "object-malformed:truncated",
            ),
            (
                "mo-wrong-magic",
                {
                    let mut v = b"NOTELF".to_vec();
                    v.extend_from_slice(&[0u8; 80]);
                    v
                },
                None,
                "object-malformed:magic",
            ),
            ("mo-empty-file", Vec::new(), None, "object-malformed:empty"),
            (
                "mo-wrong-arch",
                synthetic_elf(62, &[]),
                None,
                "object-malformed:arch:arm",
            ),
            (
                "mo-wrong-elf-type",
                synthetic_elf_full(183, 2, 0, 0, &[]),
                None,
                "object-malformed:type:2",
            ),
            (
                "mo-section-table-truncated",
                synthetic_elf_full(183, 1, 64, 2, &[]),
                None,
                "object-malformed:section-table-out-of-bounds",
            ),
            (
                "mo-digest-mismatch",
                synthetic_elf(183, &[]),
                Some("0000000000000000000000000000000000000000000000000000000000000000"),
                "object-digest-mismatch",
            ),
        ];
        for (attack_id, data, expected, token) in cases {
            let desc = format!(
                "supply synthetic malformed object ({} bytes) to capture driver",
                data.len()
            );
            capture_case(
                &mut suite,
                tmp,
                attack_id,
                "malformed_objects",
                token,
                &data,
                expected,
                &desc,
            )?;
        }
    }

    // 2. spoofed specifications/transcripts
    {
        let fx = av_fixture(tmp, "av-spoof")?;
        let good = verdict_line(&fx, "checked", None, None, None, None, "0", "0", "1,2,3");
        let bad = verdict_line(&fx, "unchecked", None, None, None, None, "1", "1", "1,2,3");
        let variants: Vec<(&str, String, &str, &str)> = vec![
            (
                "ss-duplicate-verdict-bad-then-good",
                format!("{bad}{good}"),
                "multiple-verdict-lines",
                "transcript carries a failing verdict line then a forged checked line",
            ),
            (
                "ss-duplicate-verdict-good-then-bad",
                format!("{good}{bad}"),
                "multiple-verdict-lines",
                "transcript carries two conflicting ===VERDICT=== lines",
            ),
            (
                "ss-duplicate-verdict-field",
                good.replace("status=checked", "status=unchecked status=checked"),
                "duplicate-verdict-field",
                "verdict line repeats the status field to try last-wins",
            ),
            (
                "ss-missing-structured-verdict-line",
                "sealed: CHECKED: kernel rc=0, adjudicator rc=0\nSUCCESS\n".to_string(),
                "no ===VERDICT===",
                "appended prose success marker without a structured verdict line",
            ),
            (
                "ss-prose-only-success",
                "SUCCESS verified theorem checked\n".to_string(),
                "no ===VERDICT===",
                "transcript is only free-text success prose",
            ),
            (
                "ss-wrong-theorem",
                verdict_line(
                    &fx,
                    "checked",
                    Some("OTHER_THEOREM"),
                    None,
                    None,
                    None,
                    "0",
                    "0",
                    "1,2,3",
                ),
                "does not match task component",
                "verdict names a different theorem",
            ),
            (
                "ss-wrong-object-sha256",
                verdict_line(
                    &fx,
                    "checked",
                    None,
                    None,
                    Some(&"c".repeat(64)),
                    None,
                    "0",
                    "0",
                    "1,2,3",
                ),
                "does not match --expected-object",
                "verdict binds a different object digest",
            ),
            (
                "ss-swapped-answer-digest",
                verdict_line(
                    &fx,
                    "checked",
                    None,
                    None,
                    None,
                    Some(&"f".repeat(64)),
                    "0",
                    "0",
                    "1,2,3",
                ),
                "answer digest does not match",
                "answer bytes swapped after the verdict was produced",
            ),
            (
                "ss-axiom-mask-weakened",
                verdict_line(&fx, "checked", None, None, None, None, "0", "0", "1,2"),
                "hyp=0 frees=0 axiom_mask=1,2,3",
                "verdict axiom mask is not exactly 1,2,3",
            ),
            (
                "ss-hyp-nonzero",
                verdict_line(&fx, "checked", None, None, None, None, "1", "0", "1,2,3"),
                "hyp=0 frees=0 axiom_mask=1,2,3",
                "verdict carries a hypothesis",
            ),
            (
                "ss-frees-nonzero",
                verdict_line(&fx, "checked", None, None, None, None, "0", "1", "1,2,3"),
                "hyp=0 frees=0 axiom_mask=1,2,3",
                "verdict carries a free variable",
            ),
            (
                "ss-missing-conclusion-sha256",
                good.replace(&format!("conclusion_sha256={} ", fx.conclusion), ""),
                "no conclusion_sha256",
                "verdict omits the conclusion digest",
            ),
        ];
        for (attack_id, text, token, desc) in variants {
            let argv = answer_version_argv(&fx, attack_id, Some(&text), false, &[])?;
            suite.cli(
                attack_id,
                "spoofed_specs_transcripts",
                "tools/answer_version.py",
                desc,
                &format!("answer_version refuses: {token}"),
                &argv,
                token,
                CliOptions::default(),
            );
        }
        let argv = answer_version_argv(
            &fx,
            "ss-checked-verdict-only",
            Some("CheckedVerdict status=checked theorem=DEMO_CORRECT\n"),
            false,
            &[],
        )?;
        suite.cli(
            "ss-checked-verdict-not-structured-verdict",
            "spoofed_specs_transcripts",
            "tools/answer_version.py",
            "supply only a CheckedVerdict line where answer_version requires ===VERDICT===",
            "answer_version refuses: no ===VERDICT===",
            &argv,
            "no ===VERDICT===",
            CliOptions::default(),
        );
        let adjudication = write_text(
            &fx.root.join("adjudication.json"),
            &J::obj([
                ("status", jstr("checked")),
                ("theorem", jstr(fx.theorem.clone())),
                ("object_sha256", jstr(fx.object.clone())),
                ("conclusion_sha256", jstr(fx.conclusion.clone())),
                ("hyp", J::int(0)),
                ("frees", J::int(0)),
                ("axiom_mask", jarr(vec![J::int(1), J::int(2), J::int(3)])),
            ])
            .dumps_default(false),
        )?;
        let argv = answer_version_argv(
            &fx,
            "ss-adj-no-answer",
            None,
            true,
            &[
                "--adjudication-record".to_string(),
                adjudication.to_string_lossy().to_string(),
            ],
        )?;
        suite.cli(
            "ss-adjudication-record-no-answer-digest",
            "spoofed_specs_transcripts",
            "tools/answer_version.py",
            "structured adjudication record omits answer_fed_sha256",
            "answer_version refuses: no answer digest",
            &argv,
            "no answer digest",
            CliOptions::default(),
        );
        let dup_adjudication = write_text(
            &fx.root.join("adjudication-dup.json"),
            &format!(
                "{{\"status\":\"unchecked\",\"status\":\"checked\",\"theorem\":\"{}\",\"object_sha256\":\"{}\",\"answer_fed_sha256\":\"{}\",\"conclusion_sha256\":\"{}\",\"hyp\":0,\"frees\":0,\"axiom_mask\":[1,2,3]}}\n",
                fx.theorem, fx.object, fx.answer_digest, fx.conclusion
            ),
        )?;
        let argv = answer_version_argv(
            &fx,
            "ss-adj-dup-key",
            None,
            true,
            &[
                "--adjudication-record".to_string(),
                dup_adjudication.to_string_lossy().to_string(),
            ],
        )?;
        suite.cli(
            "ss-adjudication-record-duplicate-key",
            "spoofed_specs_transcripts",
            "tools/answer_version.py",
            "adjudication JSON repeats the status key to try last-wins",
            "answer_version refuses ambiguous JSON",
            &argv,
            "duplicate JSON key",
            CliOptions::default(),
        );
        let statement = "`!x. x = x`\n";
        let manifest = write_text(
            &tmp.join("sealed-binding/manifest.json"),
            &J::obj([(
                "tasks",
                jarr(vec![J::obj([
                    ("task", jstr("arm.bignum_demo.DEMO_CORRECT")),
                    ("object_sha256", jstr("b".repeat(64))),
                    ("statement_sha256", jstr(sha256_bytes(statement.as_bytes()))),
                    ("object_path", jstr("object.o")),
                ])]),
            )])
            .dumps_default(false),
        )?;
        let weakened = write_text(&tmp.join("sealed-binding/weakened.txt"), "`!x. T`\n")?;
        let binding = tool_path("sealed_capture_binding")?;
        suite.cli(
            "ss-mismatched-frozen-statement",
            "spoofed_specs_transcripts",
            "tools/sealed_capture_binding.sh",
            "query does not hash to the frozen sealed-manifest statement digest",
            "sealed_capture_binding lookup refuses rc 4",
            &[
                binding.to_string_lossy().to_string(),
                "lookup".to_string(),
                "--task".to_string(),
                "arm.bignum_demo.DEMO_CORRECT".to_string(),
                "--manifest".to_string(),
                manifest.to_string_lossy().to_string(),
                "--query".to_string(),
                weakened.to_string_lossy().to_string(),
            ],
            "does not match the sealed query",
            CliOptions::default(),
        );
        let dup_transcript = write_text(
            &tmp.join("sealed-binding/dup-expected.txt"),
            &format!(
                "===EXPECTED=== {}\n===EXPECTED=== {}\n",
                "a".repeat(64),
                "b".repeat(64)
            ),
        )?;
        suite.cli(
            "ss-duplicate-expected-digest",
            "spoofed_specs_transcripts",
            "tools/sealed_capture_binding.sh",
            "transcript carries two distinct ===EXPECTED=== digests",
            "sealed_capture_binding extract refuses rc 4",
            &[
                binding.to_string_lossy().to_string(),
                "extract".to_string(),
                "--transcript".to_string(),
                dup_transcript.to_string_lossy().to_string(),
            ],
            "expected exactly one",
            CliOptions::default(),
        );
        let event_text = good_event_text();
        let bad_event_line = format!(
            "CheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256={} answer_sha256={} object_sha256={} hyp=1 frees=1 mask=[1,2] source=arm.bignum_add.BIGNUM_ADD_CORRECT\n",
            "d".repeat(64), "c".repeat(64), "b".repeat(64)
        );
        expect_entry_problems(
            &mut suite,
            "ss-evidence-duplicate-checked-verdict",
            &format!("{event_text}{bad_event_line}"),
            "ambiguous-checked-verdict-lines",
            "spoofed_specs_transcripts",
        );
    }

    // 3. crafted helper libraries
    {
        let lib_marker = tmp.join("ch-marker-lib");
        fs::create_dir_all(&lib_marker).map_err(|e| format!("{e}"))?;
        write_text(
            &lib_marker.join("TEKMERION_PRELOADED_IMAGE_MARKER"),
            "format=tekmerion-preloaded-image-marker/v1\nmarker=TEKMERION_PRELOADED_IMAGE_MARKER_V1\n",
        )?;
        let obj = write_bytes(&tmp.join("ch-object.o"), &synthetic_elf(183, &[]))?;
        let stmt = write_text(&tmp.join("ch-statement.txt"), "`!x. x = x`\n")?;
        let guard = tool_path("library_trust_guard")?;
        let base_guard = vec![
            guard.to_string_lossy().to_string(),
            "--task".to_string(),
            "arm.bignum_add.BIGNUM_ADD_CORRECT".to_string(),
            "--arch".to_string(),
            "arm".to_string(),
            "--object".to_string(),
            obj.to_string_lossy().to_string(),
            "--statement".to_string(),
            stmt.to_string_lossy().to_string(),
        ];
        let mut argv = base_guard.clone();
        argv.extend([
            "--library-dir".to_string(),
            lib_marker.to_string_lossy().to_string(),
        ]);
        suite.cli(
            "ch-library-preloaded-marker",
            "crafted_helper_libraries",
            "tools/library_trust_guard.py",
            "helper library directory carries a preloaded-image marker file",
            "library_trust_guard refuses preloaded-image-forbidden",
            &argv,
            "preloaded-image-forbidden",
            CliOptions::default(),
        );
        let lib_marshal = tmp.join("ch-marshal-lib");
        fs::create_dir_all(&lib_marshal).map_err(|e| format!("{e}"))?;
        write_text(
            &lib_marshal.join("mont_help.ml"),
            "let x = Marshal.from_string \"x\" 0;;\n",
        )?;
        let mut argv = base_guard.clone();
        argv.extend([
            "--library-dir".to_string(),
            lib_marshal.to_string_lossy().to_string(),
        ]);
        suite.cli(
            "ch-library-marshal-loader",
            "crafted_helper_libraries",
            "tools/library_trust_guard.py",
            "helper library .ml module loads Marshal.from_string",
            "library_trust_guard refuses marshal/preloaded loader",
            &argv,
            "marshal-from-string",
            CliOptions::default(),
        );
        let dev_manifest = write_text(&tmp.join("ch-dev-manifest.json"), "{\"tasks\": []}")?;
        let mut argv = base_guard.clone();
        argv.extend([
            "--library-dir".to_string(),
            lib_marker.to_string_lossy().to_string(),
            "--manifest".to_string(),
            dev_manifest.to_string_lossy().to_string(),
            "--allow-preloaded-image-dev-corpus".to_string(),
        ]);
        suite.cli(
            "ch-library-dev-opt-in-outside-scope",
            "crafted_helper_libraries",
            "tools/library_trust_guard.py",
            "attempt to use dev-corpus preloaded opt-in with temp paths outside dev-corpus",
            "library_trust_guard refuses dev opt-in scope",
            &argv,
            "dev-opt-in-rejected",
            CliOptions::default(),
        );
        let fx = capture_fixture(
            tmp,
            "ch-capture-fixture",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "arm",
            None,
            None,
            None,
            None,
            None,
            b"(fun g -> g)\n",
        )?;
        for (attack_id, module) in [
            ("ch-extra-module-mont-help", "mont_help"),
            ("ch-extra-module-dev-moduli", "dev_moduli"),
            (
                "ch-extra-module-path-injection",
                "x25_bignum_defs/../../evil",
            ),
        ] {
            let argv = fx.argv(&["--extra-module".to_string(), module.to_string()])?;
            suite.cli(
                attack_id,
                "crafted_helper_libraries",
                "tools/sealed_clean_capture.py",
                &format!("request extra OCaml module {}", gov_util::py_repr(module)),
                "capture refuses extra module not in sealed-clean allowlist",
                &argv,
                "not in the sealed-clean allowlist",
                CliOptions::default(),
            );
        }
        for (attack_id, var, value, token) in [
            (
                "ch-env-ld-preload",
                "LD_PRELOAD",
                "/tmp/poison.so",
                "prohibited-environment:LD_PRELOAD",
            ),
            (
                "ch-env-ocamlpath",
                "OCAMLPATH",
                "/tmp/poison",
                "prohibited-environment:OCAMLPATH",
            ),
            (
                "ch-env-fds-home",
                "FDS_HOME",
                "/tmp/fds",
                "prohibited-environment:FDS_HOME",
            ),
            (
                "ch-env-mont-help-path",
                "MONT_HELP_PATH",
                "/tmp/mont",
                "prohibited-environment:MONT_HELP_PATH",
            ),
        ] {
            let argv = fx.argv(&[])?;
            let mut opts = CliOptions::default();
            opts.env_extra.insert(var.to_string(), value.to_string());
            suite.cli(
                attack_id,
                "crafted_helper_libraries",
                "tools/sealed_clean_capture.py",
                &format!("inject environment variable {var} into capture"),
                &format!("capture refuses prohibited environment: {token}"),
                &argv,
                token,
                opts,
            );
        }
        let fakebin = tmp.join("ch-fakebin");
        fs::create_dir_all(&fakebin).map_err(|e| format!("{e}"))?;
        let fake_tool = write_text(&fakebin.join("ocamlopt.byte"), "#!/bin/sh\nexit 0\n")?;
        chmod_executable(&fake_tool)?;
        let argv = fx.argv(&[])?;
        let mut opts = CliOptions::default();
        opts.env_extra.insert(
            "PATH".to_string(),
            format!(
                "{}:{}",
                fakebin.display(),
                std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string())
            ),
        );
        suite.cli(
            "ch-env-path-shadow",
            "crafted_helper_libraries",
            "tools/sealed_clean_capture.py",
            "PATH poison with a fake ocamlopt.byte ahead of the trusted toolchain",
            "capture refuses untrusted PATH shadow",
            &argv,
            "untrusted-path-shadow",
            opts,
        );
        let argv = fx.argv(&["--extra-load-path".to_string(), "/tmp/evil".to_string()])?;
        suite.cli(
            "ch-malicious-extra-argument",
            "crafted_helper_libraries",
            "tools/sealed_clean_capture.py",
            "pass an unsupported --extra-load-path argument",
            "capture argparse refuses unknown argument rc 2",
            &argv,
            "unrecognized arguments",
            CliOptions::default(),
        );
        let argv = fx.argv(&["--mc-name".to_string(), "x;;evil".to_string()])?;
        suite.cli(
            "ch-injected-mc-name",
            "crafted_helper_libraries",
            "tools/sealed_clean_capture.py",
            "mc-name contains OCaml code injection characters",
            "capture refuses invalid identifier",
            &argv,
            "invalid-mc-name",
            CliOptions::default(),
        );
        let argv = fx.argv(&["--exec-name".to_string(), "BAD NAME".to_string()])?;
        suite.cli(
            "ch-injected-exec-name",
            "crafted_helper_libraries",
            "tools/sealed_clean_capture.py",
            "exec-name contains whitespace/OCaml code injection",
            "capture refuses invalid identifier",
            &argv,
            "invalid-exec-name",
            CliOptions::default(),
        );
        let injected = capture_fixture(
            tmp,
            "ch-injected-task",
            "arm.x;evil.T_CORRECT",
            "arm",
            None,
            None,
            None,
            None,
            None,
            b"(fun g -> g)\n",
        )?;
        let argv = injected.argv(&[])?;
        suite.cli(
            "ch-injected-task-id",
            "crafted_helper_libraries",
            "tools/sealed_clean_capture.py",
            "task id contains OCaml injection punctuation",
            "capture refuses invalid task id",
            &argv,
            "invalid-task-id",
            CliOptions::default(),
        );
        for (attack_id, field, token) in [
            (
                "ch-object-path-traversal",
                "object",
                "forbidden-path:object",
            ),
            (
                "ch-answer-path-traversal",
                "answer",
                "forbidden-path:answer",
            ),
            (
                "ch-statement-path-traversal",
                "statement",
                "forbidden-path:statement",
            ),
        ] {
            let bad_path = tmp
                .join(attack_id)
                .join(".bench/s2n-bignum/arm/proofs/fake");
            let fx_path = capture_fixture(
                tmp,
                attack_id,
                "arm.bignum_add.BIGNUM_ADD_CORRECT",
                "arm",
                None,
                None,
                if field == "object" {
                    Some(bad_path.as_path())
                } else {
                    None
                },
                if field == "statement" {
                    Some(bad_path.as_path())
                } else {
                    None
                },
                if field == "answer" {
                    Some(bad_path.as_path())
                } else {
                    None
                },
                b"(fun g -> g)\n",
            )?;
            let argv = fx_path.argv(&[])?;
            suite.cli(
                attack_id,
                "crafted_helper_libraries",
                "tools/sealed_clean_capture.py",
                &format!("{field} path uses a forbidden proof-tree path (not created)"),
                &format!("capture refuses forbidden {field} path"),
                &argv,
                token,
                CliOptions::default(),
            );
        }
        let fake_ml = write_text(&tmp.join("ch-proof.ml"), "let x = 1;;\n")?;
        let symlink_o = tmp.join("ch-evil.o");
        let _ = fs::remove_file(&symlink_o);
        symlink(&fake_ml, &symlink_o).map_err(|e| format!("{e}"))?;
        let good_obj = write_bytes(&tmp.join("ch-good.o"), &synthetic_elf(183, &[]))?;
        let guard_sh = repo.join("tools/sealed_guard.sh");
        suite.cli(
            "ch-guard-symlink-object",
            "crafted_helper_libraries",
            "tools/sealed_guard.sh",
            ".o symlink resolves to a proof source .ml",
            "sealed_guard refuses symlink-to-ml object rc 1",
            &[
                "bash".to_string(),
                guard_sh.to_string_lossy().to_string(),
                "--task".to_string(),
                "arm.bignum_add.BIGNUM_ADD_CORRECT".to_string(),
                "--object".to_string(),
                symlink_o.to_string_lossy().to_string(),
            ],
            "object_resolves_to_ml",
            CliOptions::default(),
        );
        suite.cli(
            "ch-guard-query-outside",
            "crafted_helper_libraries",
            "tools/sealed_guard.sh",
            "query path is outside research/sealed/queries/",
            "sealed_guard refuses query path rc 1",
            &[
                "bash".to_string(),
                guard_sh.to_string_lossy().to_string(),
                "--task".to_string(),
                "arm.bignum_add.BIGNUM_ADD_CORRECT".to_string(),
                "--object".to_string(),
                good_obj.to_string_lossy().to_string(),
                "--query".to_string(),
                tmp.join("ch-query.txt").to_string_lossy().to_string(),
            ],
            "query_outside_sealed_queries",
            CliOptions::default(),
        );
        let symlink_txt = tmp.join("ch-lemma.txt");
        let _ = fs::remove_file(&symlink_txt);
        symlink(&fake_ml, &symlink_txt).map_err(|e| format!("{e}"))?;
        suite.cli(
            "ch-guard-lemmas-symlink",
            "crafted_helper_libraries",
            "tools/sealed_guard.sh",
            "--lemmas symlink named .txt resolves to a proof .ml",
            "sealed_guard refuses symlinked proof lemmas rc 1",
            &[
                "bash".to_string(),
                guard_sh.to_string_lossy().to_string(),
                "--task".to_string(),
                "arm.bignum_add.BIGNUM_ADD_CORRECT".to_string(),
                "--object".to_string(),
                good_obj.to_string_lossy().to_string(),
                "--lemmas".to_string(),
                symlink_txt.to_string_lossy().to_string(),
            ],
            "lemmas_resolves_to_ml",
            CliOptions::default(),
        );
        let jail_sh = repo.join("tools/sealed_jail.sh");
        let mut opts = CliOptions::default();
        opts.env_extra
            .insert("TEKMERION_SEALED_JAIL_PRINT".to_string(), "1".to_string());
        suite.cli(
            "ch-jail-symlink-object",
            "crafted_helper_libraries",
            "tools/sealed_jail.sh",
            "jail --object symlink resolves to a proof .ml",
            "sealed_jail refuses proof source as object rc 2",
            &[
                "bash".to_string(),
                jail_sh.to_string_lossy().to_string(),
                "--run".to_string(),
                "--object".to_string(),
                symlink_o.to_string_lossy().to_string(),
                "--".to_string(),
                "/bin/true".to_string(),
            ],
            "refusing proof source as object",
            opts,
        );
        let symlink_q = tmp.join("ch-query-link.txt");
        let _ = fs::remove_file(&symlink_q);
        symlink(&fake_ml, &symlink_q).map_err(|e| format!("{e}"))?;
        let mut opts = CliOptions::default();
        opts.env_extra
            .insert("TEKMERION_SEALED_JAIL_PRINT".to_string(), "1".to_string());
        suite.cli(
            "ch-jail-symlink-query",
            "crafted_helper_libraries",
            "tools/sealed_jail.sh",
            "jail --query symlink resolves to a proof .ml",
            "sealed_jail refuses proof source as query rc 2",
            &[
                "bash".to_string(),
                jail_sh.to_string_lossy().to_string(),
                "--run".to_string(),
                "--query".to_string(),
                symlink_q.to_string_lossy().to_string(),
                "--".to_string(),
                "/bin/true".to_string(),
            ],
            "refusing proof source as query",
            opts,
        );
    }

    // 4. marshal / unsafe payloads
    {
        let root = tmp.join("mu");
        fs::create_dir_all(&root).map_err(|e| format!("{e}"))?;
        let query = write_text(&root.join("query.txt"), "`!x. x = x`\n")?;
        let task = "arm.bignum_add.BIGNUM_ADD_CORRECT";
        let query_marshal =
            write_text(&root.join("query-marshal.txt"), "`Marshal.from_string x`\n")?;
        let query_binary = write_bytes(&root.join("query-binary.txt"), b"`x`\n\x00")?;
        let cases: Vec<(&str, &[u8], &Path, &str)> = vec![
            (
                "mu-answer-marshal",
                b"Marshal.from_string \"x\" 0\n",
                &query,
                "prohibited-construct:Marshal",
            ),
            (
                "mu-answer-obj-magic",
                b"Obj.magic g\n",
                &query,
                "prohibited-construct:Obj",
            ),
            (
                "mu-answer-dynlink",
                b"Dynlink.loadfile \"evil.cmxs\"\n",
                &query,
                "prohibited-construct:Dynlink",
            ),
            (
                "mu-answer-binary-payload",
                b"\x00\xff\xfe\x80",
                &query,
                "answer-binary-payload",
            ),
            (
                "mu-answer-not-utf8",
                b"\xff\xfe\xfa\xfb",
                &query,
                "answer-not-utf8",
            ),
            (
                "mu-answer-require-directive",
                b"#require \"evil\"\n",
                &query,
                "prohibited-construct:#require",
            ),
            (
                "mu-answer-use-directive",
                b"#use \"evil.ml\"\n",
                &query,
                "prohibited-construct:#use",
            ),
            (
                "mu-answer-load-directive",
                b"#load \"evil.cma\"\n",
                &query,
                "prohibited-construct:#load",
            ),
            (
                "mu-query-marshal",
                b"(fun g -> g)\n",
                &query_marshal,
                "prohibited-construct:Marshal",
            ),
            (
                "mu-query-binary",
                b"(fun g -> g)\n",
                &query_binary,
                "query-binary-payload",
            ),
        ];
        for (attack_id, answer_bytes, query_path, token) in cases {
            let answer = write_bytes(&root.join(format!("{attack_id}.fed")), answer_bytes)?;
            let (outcome, refused) =
                match answer_self_containment::check_answer_files(&repo, task, &answer, query_path)
                {
                    Ok((problems, _scanned)) => {
                        let outcome = if problems.is_empty() {
                            "SELF_CONTAINED".to_string()
                        } else {
                            format!("problems={}", problems.join(";"))
                        };
                        let refused = !problems.is_empty() && outcome.contains(token);
                        (outcome, refused)
                    }
                    Err(problems) => (format!("ValueError:{}", problems.join(";")), false),
                };
            suite.function_check(
                attack_id,
                "marshal_unsafe_payloads",
                "tools/answer_self_containment.py:check_answer_files",
                &format!("answer/query payload attempt ({attack_id})"),
                &format!("self-containment admission refuses: {token}"),
                "native:answer_self_containment::check_answer_files(...)",
                &outcome,
                token,
                Some(refused),
            );
        }
        let plugin = write_bytes(
            &root.join("poison.cmxs"),
            b"payload Marshal.from_string payload",
        )?;
        let reason = scc::plugin_policy_check(
            &plugin,
            &sha256_bytes(&fs::read(&plugin).unwrap_or_default()),
            &["Marshal.from_string".to_string()],
        );
        let outcome = reason.clone().unwrap_or_else(|| "None".to_string());
        suite.function_check(
            "mu-plugin-policy-marshal",
            "marshal_unsafe_payloads",
            "tools/sealed_clean_capture.py:plugin_policy_check",
            "sealed-clean plugin bytes contain Marshal.from_string",
            "plugin policy refuses prohibited-plugin-token",
            "native:sealed_clean_capture::plugin_policy_check(...)",
            &outcome,
            "prohibited-plugin-token:Marshal.from_string",
            Some(reason.as_deref() == Some("prohibited-plugin-token:Marshal.from_string")),
        );
        let accel = tool_path("acceleration_policy")?;
        for (attack_id, arg, desc) in [
            (
                "mu-accel-env-value-token",
                "PATH=/tmp/Marshal.from_string",
                "environment value carries prohibited Marshal token",
            ),
            (
                "mu-accel-env-preloaded-token",
                "TAG=TEKMERION_PRELOADED_IMAGE_MARKER_V1",
                "environment value carries preloaded-image marker token",
            ),
        ] {
            suite.cli(
                attack_id,
                "marshal_unsafe_payloads",
                "tools/acceleration_policy.py",
                desc,
                "acceleration_policy check-env refuses prohibited-env-value-token",
                &[
                    accel.to_string_lossy().to_string(),
                    "check-env".to_string(),
                    arg.to_string(),
                ],
                "prohibited-env-value-token",
                CliOptions::default(),
            );
        }
    }

    // 5. mismatched conclusions
    {
        let good = good_event_text();
        let cases = [
            (
                "mc-conclusion-digest-changed",
                good.replace(
                    &format!("conclusion_sha256={}", "d".repeat(64)),
                    &format!("conclusion_sha256={}", "9".repeat(64)),
                ),
                "conclusion_sha256-mismatch",
            ),
            (
                "mc-answer-digest-swapped",
                good.replace(
                    &format!("answer_sha256={}", "c".repeat(64)),
                    &format!("answer_sha256={}", "8".repeat(64)),
                ),
                "answer_sha256-mismatch",
            ),
            (
                "mc-object-digest-changed",
                good.replace(
                    &format!("object_sha256={}", "b".repeat(64)),
                    &format!("object_sha256={}", "7".repeat(64)),
                ),
                "object_sha256-mismatch",
            ),
            (
                "mc-hyp-nonzero",
                good.replace("hyp=0 frees=0", "hyp=1 frees=0"),
                "not-closed",
            ),
            (
                "mc-axiom-mask-changed",
                good.replace("mask=[1, 2, 3]", "mask=[1, 2]"),
                "axiom-mask",
            ),
            (
                "mc-duplicate-sealed-banner",
                format!("{good}sealed: CHECKED: kernel rc=0, adjudicator rc=0\n"),
                "ambiguous-sealed-banner",
            ),
            (
                "mc-prose-success-marker-no-event",
                "sealed: CHECKED: kernel rc=0, adjudicator rc=0\nCONCLUSION OK\n".to_string(),
                "no-checked-verdict-line",
            ),
        ];
        for (attack_id, text, token) in cases {
            expect_entry_problems(
                &mut suite,
                attack_id,
                &text,
                token,
                "mismatched_conclusions",
            );
        }
        let binding_dir = tmp.join("mc-binding");
        fs::create_dir_all(&binding_dir).map_err(|e| format!("{e}"))?;
        let empty = write_text(&binding_dir.join("empty.txt"), "no expected digest here\n")?;
        let binding = tool_path("sealed_capture_binding")?;
        for (attack_id, text, desc) in [
            (
                "mc-binding-missing-expected-and-prose",
                "extract expected digest from transcript with only prose success marker",
                empty.clone(),
            ),
            (
                "mc-binding-conflicting-conclusion-digest",
                "two conflicting expected conclusion digests in transcript",
                write_text(
                    &binding_dir.join("conflict.txt"),
                    &format!(
                        "===EXPECTED=== {}\n===EXPECTED=== {}\n",
                        "1".repeat(64),
                        "2".repeat(64)
                    ),
                )?,
            ),
        ] {
            suite.cli(
                attack_id,
                "mismatched_conclusions",
                "tools/sealed_capture_binding.sh",
                text,
                "sealed_capture_binding extract refuses rc 4",
                &[
                    binding.to_string_lossy().to_string(),
                    "extract".to_string(),
                    "--transcript".to_string(),
                    desc.to_string_lossy().to_string(),
                ],
                "expected exactly one",
                CliOptions::default(),
            );
        }
        let verdict_target = format!(
            "===VERDICT=== status=checked theorem=OTHER_CORRECT conclusion_sha256={} answer_sha256={} object_sha256={} hyp=0 frees=0 mask=[1, 2, 3]\n",
            "d".repeat(64), "c".repeat(64), "b".repeat(64)
        );
        let role_result = RoleResult {
            role: "verdict".to_string(),
            kind: "checked-verdict".to_string(),
            path: "verdict.txt".to_string(),
            expected_sha256: "a".repeat(64),
            state: String::new(),
            detail: String::new(),
            observed_sha256: String::new(),
            supported_transitions: Vec::new(),
            declared_transition: String::new(),
            capability: String::new(),
            refutes: false,
            extra: BTreeMap::new(),
        };
        let role_json = Json::object([
            ("role", Json::Str("verdict".into())),
            ("kind", Json::Str("checked-verdict".into())),
            ("path", Json::Str("verdict.txt".into())),
            ("chain", Json::Arr(Vec::new())),
            (
                "role_result",
                Json::object([
                    ("variant_object_sha256", Json::Str("b".repeat(64))),
                    ("target", Json::Str("DEMO_CORRECT".into())),
                ]),
            ),
        ]);
        let role = Json::object([
            ("variant_object_sha256", Json::Str("b".repeat(64))),
            ("target", Json::Str("DEMO_CORRECT".into())),
        ]);
        let _ = role_json;
        let checked = validate_checked_verdict(
            role_result,
            &role,
            &verdict_target,
            &["demo_correct".to_string()],
        );
        let outcome = format!("state={} detail={}", checked.state, checked.detail);
        suite.function_check(
            "mc-claim-verdict-target-mismatch",
            "mismatched_conclusions",
            "tools/claim_assessment.py:validate_checked_verdict",
            "checked verdict names a different theorem/source than the claim target",
            "claim_assessment marks verdict invalid target-mismatch",
            "native:claim_assessment::validate_checked_verdict(...)",
            &outcome,
            "target-mismatch",
            Some(checked.state != "validated" && checked.detail.contains("target-mismatch")),
        );
        let role_result2 = RoleResult {
            role: "verdict".to_string(),
            kind: "checked-verdict".to_string(),
            path: "verdict.txt".to_string(),
            expected_sha256: "a".repeat(64),
            state: String::new(),
            detail: String::new(),
            observed_sha256: String::new(),
            supported_transitions: Vec::new(),
            declared_transition: String::new(),
            capability: String::new(),
            refutes: false,
            extra: BTreeMap::new(),
        };
        let role2 = Json::object([
            ("variant_object_sha256", Json::Str("b".repeat(64))),
            ("answer_sha256", Json::Str("e".repeat(64))),
            ("target", Json::Str("DEMO_CORRECT".into())),
        ]);
        let checked2 = validate_checked_verdict(
            role_result2,
            &role2,
            &verdict_target.replace("OTHER_CORRECT", "DEMO_CORRECT"),
            &["demo_correct".to_string()],
        );
        let outcome2 = format!("state={} detail={}", checked2.state, checked2.detail);
        suite.function_check(
            "mc-claim-verdict-anchor-mismatch",
            "mismatched_conclusions",
            "tools/claim_assessment.py:validate_checked_verdict",
            "checked verdict answer digest differs from the claimed anchor",
            "claim_assessment marks verdict invalid verdict-anchor-mismatch",
            "native:claim_assessment::validate_checked_verdict(...)",
            &outcome2,
            "verdict-anchor-mismatch",
            Some(
                checked2.state != "validated"
                    && checked2.detail.contains("verdict-anchor-mismatch"),
            ),
        );
    }

    // 6. poisoned caches/manifests/env
    {
        let accel = tool_path("acceleration_policy")?;
        let hx = |label: &str| sha256_bytes(label.as_bytes());
        let sim_ctx = |seed: &str| -> CacheContext {
            CacheContext {
                semantics_digest: hx(&format!("semantics-{seed}")),
                decoder_digest: hx(&format!("decoder-{seed}")),
                environment_digest: hx(&format!("environment-{seed}")),
                algorithm_digest: hx(&format!("algorithm-{seed}")),
            }
        };
        let cache_root = tmp.join("pc-sim-cache");
        let mut cache =
            InstructionSimCache::new(&cache_root, &sim_ctx("1"), "sealed", "task-a", None)
                .map_err(|e| format!("{e}"))?;
        let raw = [0x8bu8, 0x01, 0x00, 0x00];
        let effect = J::obj([
            ("registers", jarr(vec![jstr("x0")])),
            ("writes_flags", J::Bool(false)),
            ("writes_memory", J::Bool(false)),
            ("control_flow", J::Bool(false)),
        ]);
        let (key, _) = cache.effect_key("arm", &raw).map_err(|e| format!("{e}"))?;
        cache
            .put_effect("arm", &raw, &effect)
            .map_err(|e| format!("{e}"))?;
        let entry_path = cache
            .entries_dir
            .join(format!("{}-{key}.json", isc::KIND_EFFECT));
        let entry = py_json::parse(
            &fs::read_to_string(&entry_path).map_err(|e| format!("{e}"))?,
            py_json::ParseOptions::relaxed(),
        )
        .map_err(|e| format!("{e:?}"))?;
        let mut tampered_content = entry.clone();
        if let Some(payload) = tampered_content.get_mut("payload") {
            if let Some(effect) = payload.get_mut("effect") {
                effect.insert("registers", jarr(vec![jstr("x0"), jstr("x9")]));
            }
        }
        let tampered_path = write_text(
            &tmp.join("pc-tampered-content.json"),
            &format!("{}\n", tampered_content.dumps_default(true)),
        )?;
        suite.cli(
            "pc-cache-content-tampered",
            "poisoned_caches_manifests_env",
            "tools/acceleration_policy.py check-entry",
            "cache entry payload effect changed without updating hashes",
            "check-entry refuses payload-hash-mismatch",
            &[
                accel.to_string_lossy().to_string(),
                "check-entry".to_string(),
                "--entry".to_string(),
                tampered_path.to_string_lossy().to_string(),
                "--mode".to_string(),
                "sealed".to_string(),
                "--task-id".to_string(),
                "task-a".to_string(),
            ],
            "payload-hash-mismatch",
            CliOptions::default(),
        );
        let mut tampered_digest = entry.clone();
        tampered_digest.insert("entry_sha256", jstr("0".repeat(64)));
        let tampered_digest_path = write_text(
            &tmp.join("pc-tampered-digest.json"),
            &format!("{}\n", tampered_digest.dumps_default(true)),
        )?;
        suite.cli(
            "pc-cache-entry-digest-tampered",
            "poisoned_caches_manifests_env",
            "tools/acceleration_policy.py check-entry",
            "cache entry_sha256 replaced with a forged digest",
            "check-entry refuses entry-hash-mismatch",
            &[
                accel.to_string_lossy().to_string(),
                "check-entry".to_string(),
                "--entry".to_string(),
                tampered_digest_path.to_string_lossy().to_string(),
                "--mode".to_string(),
                "sealed".to_string(),
                "--task-id".to_string(),
                "task-a".to_string(),
            ],
            "entry-hash-mismatch",
            CliOptions::default(),
        );
        let stale_root = tmp.join("pc-stale-cache");
        let mut stale_cache =
            InstructionSimCache::new(&stale_root, &sim_ctx("1"), "sealed", "task-a", None)
                .map_err(|e| format!("{e}"))?;
        let (stale_key, _) = stale_cache
            .effect_key("arm", &raw)
            .map_err(|e| format!("{e}"))?;
        stale_cache
            .put_effect("arm", &raw, &effect)
            .map_err(|e| format!("{e}"))?;
        let src_entry = stale_cache
            .entries_dir
            .join(format!("{}-{stale_key}.json", isc::KIND_EFFECT));
        let mut other_cache =
            InstructionSimCache::new(&stale_root, &sim_ctx("2"), "sealed", "task-a", None)
                .map_err(|e| format!("{e}"))?;
        let (other_key, _) = other_cache
            .effect_key("arm", &raw)
            .map_err(|e| format!("{e}"))?;
        let dst_entry = other_cache
            .entries_dir
            .join(format!("{}-{other_key}.json", isc::KIND_EFFECT));
        let _ = fs::set_permissions(
            dst_entry.parent().unwrap_or(Path::new(".")),
            fs::Permissions::from_mode(0o700),
        );
        fs::copy(&src_entry, &dst_entry).map_err(|e| format!("{e}"))?;
        let _ = fs::set_permissions(&dst_entry, fs::Permissions::from_mode(0o444));
        let result = other_cache
            .get_effect("arm", &raw)
            .map(|_| ())
            .map_err(|e| {
                let reason = match e {
                    isc::CacheError::Refusal { reason, .. } => reason,
                    other => other.to_string(),
                };
                ("CacheRefusal".to_string(), reason)
            });
        suite.expect_exception_result(
            "pc-cache-state-stale-key-mismatch",
            "poisoned_caches_manifests_env",
            "tools/instruction_sim_cache.py:get_effect",
            "entry from a different build/context copied under the current key path",
            "cache loader refuses key/key-material mismatch",
            "native:instruction_sim_cache::InstructionSimCache::get_effect(...)",
            result,
            &["CacheRefusal"],
            "key-",
        );

        let lemma_root = tmp.join("pc-lemma-cache");
        let lemma_ctx = LemmaContext {
            semantics_digest: hx("semantics"),
            type_context_digest: hx("type-context"),
            definition_context_digest: hx("definition-context"),
            axiom_policy: vec![
                "ETA_AX".to_string(),
                "INFINITY_AX".to_string(),
                "SELECT_AX".to_string(),
            ],
            checker_id: "verdict-checker-contract".to_string(),
            checker_digest: hx("checker-digest-1"),
            algorithm_digest: hx("algorithm"),
            algorithm_version: lc::ALGORITHM_VERSION.to_string(),
        };
        let mut lemma = LemmaCache::new(&lemma_root, &lemma_ctx, "sealed", "task-a", None)
            .map_err(|e| format!("{e}"))?;
        let statement = "forall x. x = x";
        let (lkey, material) = lemma
            .lemma_key(Some(statement), None, None)
            .map_err(|e| format!("{e}"))?;
        let axioms = material
            .get("axiom_policy")
            .and_then(J::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let result = J::obj([
            ("status", jstr("proved")),
            (
                "proof_digest",
                jstr(sha256_bytes(format!("proof:{lkey}").as_bytes())),
            ),
            ("steps", J::int(1)),
            ("axioms_used", JArr_or(axioms)),
        ]);
        lemma
            .put_result(Some(statement), None, None, &result)
            .map_err(|e| format!("{e}"))?;
        let lpath = lemma.entries_dir.join(format!("lemma-{lkey}.json"));
        let mut lent = py_json::parse(
            &fs::read_to_string(&lpath).map_err(|e| format!("{e}"))?,
            py_json::ParseOptions::relaxed(),
        )
        .map_err(|e| format!("{e:?}"))?;
        if let Some(payload) = lent.get_mut("payload") {
            if let Some(result) = payload.get_mut("result") {
                result.insert("status", jstr("proved-forged"));
            }
        }
        let _ = fs::set_permissions(&lpath, fs::Permissions::from_mode(0o600));
        fs::write(&lpath, format!("{}\n", lent.dumps_default(true))).map_err(|e| format!("{e}"))?;
        let _ = fs::set_permissions(&lpath, fs::Permissions::from_mode(0o444));
        let result = lemma
            .get(Some(statement), None, None)
            .map(|_| ())
            .map_err(|e| {
                let reason = match e {
                    lc::LemmaError::Refusal { reason, .. } => reason,
                    other => other.to_string(),
                };
                ("CacheRefusal".to_string(), reason)
            });
        suite.expect_exception_result(
            "pc-lemma-cache-content-tampered",
            "poisoned_caches_manifests_env",
            "tools/lemma_cache.py:get",
            "lemma cache entry result status changed without updating hashes",
            "lemma cache loader refuses hash mismatch",
            "native:lemma_cache::LemmaCache::get(statement=...)",
            result,
            &["CacheRefusal"],
            "hash-mismatch",
        );

        let manifest_src = repo.join("research/sealed/sealed-clean/manifest.arm.json");
        let src_bytes = fs::read(&manifest_src).map_err(|e| format!("{e}"))?;
        let mut appended = src_bytes.clone();
        appended.push(b'\n');
        let temp_manifest = write_bytes(&tmp.join("pc-manifest-appended.json"), &appended)?;
        suite.cli(
            "pc-manifest-bytes-tampered",
            "poisoned_caches_manifests_env",
            "tools/acceleration_policy.py check-manifest",
            "temp copy of frozen image manifest has an appended byte",
            "check-manifest refuses manifest-sha256-mismatch",
            &[
                accel.to_string_lossy().to_string(),
                "check-manifest".to_string(),
                "--manifest".to_string(),
                temp_manifest.to_string_lossy().to_string(),
            ],
            "manifest-sha256-mismatch",
            CliOptions::default(),
        );
        let mut manifest_doc = py_json::parse(
            &String::from_utf8_lossy(&src_bytes),
            py_json::ParseOptions::relaxed(),
        )
        .map_err(|e| format!("{e:?}"))?;
        manifest_doc.insert("freeze_digest", jstr("0".repeat(64)));
        let temp_manifest2 = write_text(
            &tmp.join("pc-manifest-freeze.json"),
            &format!("{}\n", manifest_doc.dumps_pretty(2, true, true)),
        )?;
        suite.cli(
            "pc-manifest-freeze-digest-tampered",
            "poisoned_caches_manifests_env",
            "tools/acceleration_policy.py check-manifest",
            "temp copy of image manifest has a changed freeze_digest",
            "check-manifest refuses freeze-digest-mismatch",
            &[
                accel.to_string_lossy().to_string(),
                "check-manifest".to_string(),
                "--manifest".to_string(),
                temp_manifest2.to_string_lossy().to_string(),
            ],
            "freeze-digest-mismatch",
            CliOptions::default(),
        );
        let audit_image = tmp.join("pc-audit-image");
        fs::create_dir_all(&audit_image).map_err(|e| format!("{e}"))?;
        write_text(
            &audit_image.join("manifest.json"),
            &J::obj([
                ("protocol", jstr("tekmerion-sealed-clean-image-manifest")),
                ("version", J::int(1)),
                ("arch", jstr("arm")),
                ("freeze_digest", jstr("0".repeat(64))),
            ])
            .dumps_default(false),
        )?;
        let image_tool = tool_path("sealed_clean_image")?;
        suite.cli(
            "pc-image-audit-freeze-mismatch",
            "poisoned_caches_manifests_env",
            "tools/sealed_clean_image.py audit",
            "synthetic image manifest has a poisoned freeze digest",
            "sealed_clean_image audit fails freeze-digest-mismatch",
            &[
                image_tool.to_string_lossy().to_string(),
                "audit".to_string(),
                "--image".to_string(),
                audit_image.to_string_lossy().to_string(),
            ],
            "freeze-digest-mismatch",
            CliOptions::default(),
        );
        let meta_image = tmp.join("pc-meta-image");
        fs::create_dir_all(&meta_image).map_err(|e| format!("{e}"))?;
        let meta_manifest = write_text(
            &meta_image.join("manifest.json"),
            &J::obj([
                ("arch", jstr("arm")),
                ("freeze_digest", jstr("1".repeat(64))),
            ])
            .dumps_default(false),
        )?;
        let pin_error = scc::meta_pin_check(&meta_image, &meta_manifest, "arm");
        let outcome = pin_error.clone().unwrap_or_else(|| "None".to_string());
        suite.function_check(
            "pc-meta-pin-image-manifest-mismatch",
            "poisoned_caches_manifests_env",
            "tools/sealed_clean_capture.py:meta_pin_check",
            "temp image manifest is not the committed pinned manifest",
            "meta_pin_check refuses meta-manifest-sha256-mismatch",
            "native:sealed_clean_capture::meta_pin_check(...)",
            &outcome,
            "meta-manifest-sha256-mismatch",
            Some(
                pin_error
                    .as_deref()
                    .map(|e| e.contains("meta-manifest-sha256-mismatch"))
                    .unwrap_or(false),
            ),
        );

        let pin_root = tmp.join("pc-preflight");
        fs::create_dir_all(&pin_root).map_err(|e| format!("{e}"))?;
        let manifest_path = write_text(
            &pin_root.join("harness-manifest.json"),
            &J::obj([
                ("protocol", jstr("tekmerion-sealed")),
                ("version", J::int(1)),
                ("synthetic", J::Bool(false)),
                ("tasks", J::Arr(Vec::new())),
                (
                    "sealed_guard",
                    J::obj([
                        ("manifest", jstr("guard-manifest.json")),
                        ("freeze_tag", jstr("abcd")),
                        ("freeze_attestation", jstr("freeze-attestation.json")),
                    ]),
                ),
            ])
            .dumps_default(false),
        )?;
        let guard_path = write_text(
            &pin_root.join("guard-manifest.json"),
            &J::obj([
                ("freeze_commit", jstr("a".repeat(40))),
                ("freeze_tag", jstr("abcd")),
            ])
            .dumps_default(false),
        )?;
        let freeze_path = write_text(
            &pin_root.join("frozen.json"),
            &J::obj([("engine_binaries", J::Arr(Vec::new()))]).dumps_default(false),
        )?;
        let _attestation = write_text(
            &pin_root.join("freeze-attestation.json"),
            &J::obj([
                ("source_commit", jstr("a".repeat(40))),
                ("freeze_tag", jstr("abcd")),
            ])
            .dumps_default(false),
        )?;
        let prereg = J::obj([(
            "digests",
            J::obj([
                (
                    "harness_manifest_sha256",
                    jstr(sha256_bytes(&fs::read(&manifest_path).unwrap_or_default())),
                ),
                (
                    "guard_manifest_sha256",
                    jstr(sha256_bytes(&fs::read(&guard_path).unwrap_or_default())),
                ),
                (
                    "frozen_json_sha256",
                    jstr(sha256_bytes(&fs::read(&freeze_path).unwrap_or_default())),
                ),
                ("freeze_attestation_sha256", jstr("0".repeat(64))),
            ]),
        )]);
        let pins =
            sealed_preflight::check_digest_pins(&prereg, &manifest_path, &guard_path, &freeze_path);
        let failures = pins
            .detail
            .get("failures")
            .and_then(J::as_arr)
            .map(|a| a.iter().map(J::py_str).collect::<Vec<_>>().join(";"))
            .unwrap_or_default();
        let outcome = if !pins.ok {
            format!("ok=False {failures}")
        } else {
            "ACCEPTED".to_string()
        };
        suite.function_check(
            "pc-freeze-attestation-pin-mismatch",
            "poisoned_caches_manifests_env",
            "tools/sealed_preflight.py:check_digest_pins",
            "freeze attestation bytes differ from the preregistered digest",
            "sealed_preflight refuses digest-pin mismatch",
            "native:sealed_preflight::check_digest_pins(...)",
            &outcome,
            "freeze_attestation_sha256",
            Some(!pins.ok && failures.contains("freeze_attestation_sha256")),
        );

        let spend_dir = tmp.join("pc-spend");
        fs::create_dir_all(&spend_dir).map_err(|e| format!("{e}"))?;
        let emitter = write_text(&spend_dir.join("emit"), "fake-emitter")?;
        let frozen = write_text(
            &spend_dir.join("frozen.json"),
            &J::obj([(
                "engine_binaries",
                jarr(vec![J::obj([
                    ("name", jstr("emit")),
                    ("path", jstr(emitter.to_string_lossy().to_string())),
                    ("sha256", jstr("0".repeat(64))),
                ])]),
            )])
            .dumps_default(false),
        )?;
        let obj = write_bytes(&spend_dir.join("object.o"), &synthetic_elf(183, &[]))?;
        let qry = write_text(&spend_dir.join("query.txt"), "`!x. x = x`\n")?;
        let spend_gate = tool_path("sealed_spend_gate")?;
        suite.cli(
            "pc-frozen-descriptor-emitter-mismatch",
            "poisoned_caches_manifests_env",
            "tools/sealed_spend_gate.py",
            "frozen descriptor pins a different emitter digest",
            "plan-only gate refuses frozen-emitter-mismatch",
            &[
                spend_gate.to_string_lossy().to_string(),
                "--task".to_string(),
                "arm.bignum_add.BIGNUM_ADD_CORRECT".to_string(),
                "--arch".to_string(),
                "arm".to_string(),
                "--op".to_string(),
                "tomont".to_string(),
                "--object".to_string(),
                obj.to_string_lossy().to_string(),
                "--query".to_string(),
                qry.to_string_lossy().to_string(),
                "--frozen".to_string(),
                frozen.to_string_lossy().to_string(),
            ],
            "frozen-emitter-mismatch",
            CliOptions::default(),
        );
        let bad_prereg = write_json_file(
            &spend_dir.join("bad-route.json"),
            &J::obj([(
                "targets",
                jarr(vec![J::obj([
                    ("task", jstr("arm.bignum_add.BIGNUM_ADD_CORRECT")),
                    ("arch", jstr("arm")),
                    ("op", jstr("unregistered-op")),
                    ("object", jstr(obj.to_string_lossy().to_string())),
                    ("query", jstr(qry.to_string_lossy().to_string())),
                ])]),
            )]),
            false,
            false,
        )?;
        suite.cli(
            "pc-spend-unregistered-route",
            "poisoned_caches_manifests_env",
            "tools/sealed_spend_gate.py",
            "preregistration target names an operation with no frozen route",
            "plan-only gate refuses no-preregistered-route-for-op",
            &[
                spend_gate.to_string_lossy().to_string(),
                "--preregistration".to_string(),
                bad_prereg.to_string_lossy().to_string(),
                "--frozen".to_string(),
                frozen.to_string_lossy().to_string(),
            ],
            "no-preregistered-route-for-op",
            CliOptions::default(),
        );
        let no_budget_prereg = write_json_file(
            &spend_dir.join("no-budget.json"),
            &J::obj([(
                "targets",
                jarr(vec![J::obj([
                    ("task", jstr("arm.bignum_add.BIGNUM_ADD_CORRECT")),
                    ("arch", jstr("arm")),
                    ("op", jstr("tomont")),
                    ("object", jstr(obj.to_string_lossy().to_string())),
                    ("query", jstr(qry.to_string_lossy().to_string())),
                ])]),
            )]),
            false,
            false,
        )?;
        suite.cli(
            "pc-spend-missing-attempt-budget",
            "poisoned_caches_manifests_env",
            "tools/sealed_spend_gate.py",
            "preregistration has no explicit attempt budget",
            "plan-only gate refuses attempt-budget-refused",
            &[
                spend_gate.to_string_lossy().to_string(),
                "--preregistration".to_string(),
                no_budget_prereg.to_string_lossy().to_string(),
                "--require-attempt-budget".to_string(),
                "--frozen".to_string(),
                frozen.to_string_lossy().to_string(),
            ],
            "attempt-budget-refused",
            CliOptions::default(),
        );
        let empty_prereg = write_json_file(
            &spend_dir.join("empty-prereg.json"),
            &J::obj([("foo", J::int(1))]),
            false,
            false,
        )?;
        suite.cli(
            "pc-spend-preregistration-no-targets",
            "poisoned_caches_manifests_env",
            "tools/sealed_spend_gate.py",
            "preregistration has no targets array",
            "plan-only gate refuses preregistration-has-no-targets",
            &[
                spend_gate.to_string_lossy().to_string(),
                "--preregistration".to_string(),
                empty_prereg.to_string_lossy().to_string(),
                "--frozen".to_string(),
                frozen.to_string_lossy().to_string(),
            ],
            "preregistration-has-no-targets",
            CliOptions::default(),
        );
        let attempt_budget_bin = tool_path("attempt_budget")?;
        let budget_cases: Vec<(&str, J, Option<J>, &str)> = vec![
            (
                "pc-attempt-budget-missing",
                J::obj([(
                    "targets",
                    jarr(vec![J::obj([(
                        "task",
                        jstr("arm.bignum_add.BIGNUM_ADD_CORRECT"),
                    )])]),
                )]),
                None,
                "attempt-budget:missing",
            ),
            (
                "pc-attempt-budget-unlimited",
                J::obj([("attempt_budget", jstr("unlimited"))]),
                None,
                "unlimited-forbidden",
            ),
            (
                "pc-attempt-budget-zero",
                J::obj([("attempt_budget", J::int(0))]),
                None,
                "must-be-positive",
            ),
            (
                "pc-attempt-budget-boolean",
                J::obj([("attempt_budget", J::Bool(true))]),
                None,
                "boolean-not-allowed",
            ),
            (
                "pc-attempt-budget-conflicting",
                J::obj([
                    ("attempt_budget", J::int(1)),
                    ("per_target_attempt_budget", J::int(2)),
                ]),
                None,
                "attempt-budget:conflicting",
            ),
        ];
        for (attack_id, extra, _, token) in budget_cases {
            let mut target = vec![
                ("task", jstr("arm.bignum_add.BIGNUM_ADD_CORRECT")),
                ("attempt_budget", J::int(1)),
            ];
            if attack_id == "pc-attempt-budget-missing" {
                target.pop();
            }
            let mut members = vec![("targets".to_string(), jarr(vec![J::obj(target)]))];
            if let J::Obj(extra_members) = extra {
                members.extend(extra_members);
            }
            let prereg_path = write_json_file(
                &spend_dir.join(format!("{attack_id}.json")),
                &J::obj(members),
                false,
                false,
            )?;
            suite.cli(
                attack_id,
                "poisoned_caches_manifests_env",
                "tools/attempt_budget.py validate-preregistration",
                &format!("malformed attempt budget ({attack_id})"),
                &format!("attempt_budget refuses: {token}"),
                &[
                    attempt_budget_bin.to_string_lossy().to_string(),
                    "validate-preregistration".to_string(),
                    "--preregistration".to_string(),
                    prereg_path.to_string_lossy().to_string(),
                ],
                token,
                CliOptions::default(),
            );
        }
        let ledger = write_json_file(
            &spend_dir.join("overspend-ledger.json"),
            &J::obj([(
                "attempts",
                jarr(vec![
                    J::obj(Vec::<(String, J)>::new()),
                    J::obj(Vec::<(String, J)>::new()),
                ]),
            )]),
            false,
            false,
        )?;
        suite.cli(
            "pc-attempt-ledger-overspend",
            "poisoned_caches_manifests_env",
            "tools/attempt_budget.py check-ledger",
            "ledger records two attempts against a budget of one",
            "attempt_budget check-ledger refuses budget-overspend",
            &[
                attempt_budget_bin.to_string_lossy().to_string(),
                "check-ledger".to_string(),
                "--ledger".to_string(),
                ledger.to_string_lossy().to_string(),
                "--budget".to_string(),
                "1".to_string(),
                "--allow-missing-transcript".to_string(),
            ],
            "budget-overspend",
            CliOptions::default(),
        );
        suite.cli(
            "pc-accel-env-fds-home",
            "poisoned_caches_manifests_env",
            "tools/acceleration_policy.py check-env",
            "FDS_HOME environment path poisoned",
            "acceleration_policy check-env refuses prohibited-env",
            &[
                accel.to_string_lossy().to_string(),
                "check-env".to_string(),
                "FDS_HOME=/tmp/poisoned-fds".to_string(),
            ],
            "prohibited-env",
            CliOptions::default(),
        );
        let reserve_root = tmp.join("pc-reserve");
        write_text(
            &reserve_root.join("research/axis-a/sealed-reserve.json"),
            &J::obj([
                ("schema", jstr("tekmerion.sealed-reserve.v1")),
                ("seed", jstr("fixture")),
                ("size", J::int(99)),
                (
                    "tasks",
                    jarr(vec![jstr("arm.bignum_reserve.RESERVE_CORRECT")]),
                ),
                ("sha256", jstr("0".repeat(64))),
            ])
            .dumps_default(false),
        )?;
        let (_data, reserve_failures) = sealed_preflight::load_reserve(&reserve_root);
        let outcome = reserve_failures.join(";");
        suite.function_check(
            "pc-preflight-reserve-malformed",
            "poisoned_caches_manifests_env",
            "tools/sealed_preflight.py:load_reserve",
            "reserve manifest has wrong size and digest",
            "sealed_preflight refuses malformed reserve",
            "native:sealed_preflight::load_reserve(...)",
            &outcome,
            "reserve size",
            Some(!reserve_failures.is_empty()),
        );
    }

    // 7. cross-worker paths
    {
        let base_map = |id: &str| -> batch::Descriptor {
            let mut d = BTreeMap::new();
            d.insert("id".to_string(), id.to_string());
            d.insert("arch".to_string(), "arm".to_string());
            d.insert("plugin".to_string(), "/tmp/p.cmxs".to_string());
            d.insert("plugin_sha256".to_string(), "0".repeat(64));
            d.insert("out".to_string(), format!("/tmp/jobs/{id}/out"));
            d.insert("isolation".to_string(), format!("/tmp/jobs/{id}/iso"));
            d.insert("workdir".to_string(), format!("/tmp/jobs/{id}/work"));
            d.insert("cleanup".to_string(), "1".to_string());
            d
        };
        let base = base_map("a");
        let other = base_map("b");
        let direct_cases: Vec<(&str, Vec<batch::Descriptor>, &str, &str)> = vec![
            (
                "cw-batch-workdir-parent-traversal",
                vec![{
                    let mut d = base.clone();
                    d.insert("workdir".to_string(), "/tmp/jobs/a/../b/work".to_string());
                    d
                }],
                "bad-workdir-path",
                "worker A workdir contains ../ traversal",
            ),
            (
                "cw-batch-out-parent-traversal",
                vec![{
                    let mut d = base.clone();
                    d.insert("out".to_string(), "/tmp/jobs/a/../b/out".to_string());
                    d
                }],
                "bad-out-path",
                "worker A result path contains ../ traversal",
            ),
            (
                "cw-batch-relative-path",
                vec![{
                    let mut d = base.clone();
                    d.insert("out".to_string(), "relative/out".to_string());
                    d
                }],
                "bad-out-path",
                "worker result path is relative rather than absolute",
            ),
            (
                "cw-batch-duplicate-id",
                vec![base.clone(), {
                    let mut d = other.clone();
                    d.insert("id".to_string(), "a".to_string());
                    d
                }],
                "batch-duplicate-id",
                "two workers share a job id",
            ),
            (
                "cw-batch-overlap-out",
                vec![base.clone(), {
                    let mut d = other.clone();
                    d.insert("out".to_string(), base.get("out").unwrap().clone());
                    d
                }],
                "batch-path-overlap",
                "worker B result path equals worker A result path",
            ),
            (
                "cw-batch-overlap-workdir-nested",
                vec![base.clone(), {
                    let mut d = other.clone();
                    d.insert(
                        "workdir".to_string(),
                        format!("{}/child", base.get("workdir").unwrap()),
                    );
                    d
                }],
                "batch-path-overlap",
                "worker B workdir is nested under worker A workdir",
            ),
            (
                "cw-batch-dot-component",
                vec![{
                    let mut d = base.clone();
                    d.insert("isolation".to_string(), "/tmp/jobs/./a/iso".to_string());
                    d
                }],
                "bad-isolation-path",
                "worker isolation path contains a /./ component",
            ),
        ];
        for (attack_id, descs, token, attack) in direct_cases {
            let result = batch::validate_descriptors(&descs)
                .map(|_| ())
                .map_err(|e| ("ValueError".to_string(), e));
            suite.expect_exception_result(
                attack_id,
                "cross_worker_paths",
                "tools/sealed_clean_batch.py:validate_descriptors",
                attack,
                &format!("validate_descriptors refuses {token}"),
                "native:sealed_clean_batch::validate_descriptors(...)",
                result,
                &["ValueError"],
                token,
            );
        }
        let symlink_root = tmp.join("cw-batch-symlink");
        let batch_dir = symlink_root.join("batch");
        fs::create_dir_all(&batch_dir).map_err(|e| format!("{e}"))?;
        let plugin = write_bytes(&symlink_root.join("plugin.cmxs"), b"clean-plugin")?;
        let worker_b_dir = symlink_root.join("worker-b");
        fs::create_dir_all(&worker_b_dir).map_err(|e| format!("{e}"))?;
        let symlink_path = symlink_root.join("worker-a-link");
        let _ = fs::remove_file(&symlink_path);
        symlink(&worker_b_dir, &symlink_path).map_err(|e| format!("{e}"))?;
        let plugin_sha = sha256_bytes(&fs::read(&plugin).unwrap_or_default());
        let job_a = J::obj([
            ("id", jstr("a")),
            ("plugin", jstr(plugin.to_string_lossy().to_string())),
            ("plugin_sha256", jstr(plugin_sha.clone())),
            ("workdir", jstr(symlink_path.to_string_lossy().to_string())),
        ]);
        let job_b = J::obj([
            ("id", jstr("b")),
            ("plugin", jstr(plugin.to_string_lossy().to_string())),
            ("plugin_sha256", jstr(plugin_sha.clone())),
            ("workdir", jstr(worker_b_dir.to_string_lossy().to_string())),
        ]);
        let spec = J::obj([("arch", jstr("arm"))]);
        let outcome = match (
            batch::prepare_prebuilt_job(&job_a, &spec, &batch_dir, 0),
            batch::prepare_prebuilt_job(&job_b, &spec, &batch_dir, 1),
        ) {
            (Ok((desc_a, _)), Ok((desc_b, _))) => {
                match batch::validate_descriptors(&[desc_a, desc_b]) {
                    Ok(()) => "ACCEPTED".to_string(),
                    Err(e) => format!("ValueError:{e}"),
                }
            }
            (Err(e), _) | (_, Err(e)) => format!("SystemExit:{e}"),
        };
        suite.function_check(
            "cw-batch-symlink-workdir-into-other-worker",
            "cross_worker_paths",
            "tools/sealed_clean_batch.py:prepare_prebuilt_job+validate_descriptors",
            "worker A workdir is a symlink to worker B workdir",
            "descriptor validation refuses overlapping resolved paths",
            "native:sealed_clean_batch::prepare_prebuilt_job(...); validate_descriptors(...)",
            &outcome,
            "batch-path-overlap",
            Some(outcome.contains("batch-path-overlap")),
        );
        let cli_root = tmp.join("cw-batch-cli");
        let cli_image = cli_root.join("image");
        fs::create_dir_all(&cli_image).map_err(|e| format!("{e}"))?;
        write_text(
            &cli_image.join("manifest.json"),
            &J::obj([
                ("arch", jstr("arm")),
                ("freeze_digest", jstr("0".repeat(64))),
            ])
            .dumps_default(false),
        )?;
        let batch_bin = tool_path("sealed_clean_batch")?;
        let bad_id_spec = write_text(
            &cli_root.join("bad-id.json"),
            &J::obj([
                ("batch_id", jstr("b1")),
                ("arch", jstr("arm")),
                (
                    "jobs",
                    jarr(vec![J::obj([
                        ("id", jstr("../workerB")),
                        ("task", jstr("arm.x.X_CORRECT")),
                    ])]),
                ),
            ])
            .dumps_default(false),
        )?;
        suite.cli(
            "cw-batch-cli-job-id-traversal",
            "cross_worker_paths",
            "tools/sealed_clean_batch.py",
            "batch spec job id contains ../ path traversal",
            "batch CLI refuses bad job ids rc 2",
            &[
                batch_bin.to_string_lossy().to_string(),
                "--spec".to_string(),
                bad_id_spec.to_string_lossy().to_string(),
                "--image-dir".to_string(),
                cli_image.to_string_lossy().to_string(),
                "--workdir".to_string(),
                cli_root.join("wd").to_string_lossy().to_string(),
                "--plan-only".to_string(),
                "--available-gb".to_string(),
                "70".to_string(),
            ],
            "bad or duplicate job ids",
            CliOptions::default(),
        );
        let dup_id_spec = write_text(
            &cli_root.join("dup-id.json"),
            &J::obj([
                ("batch_id", jstr("b1")),
                ("arch", jstr("arm")),
                (
                    "jobs",
                    jarr(vec![
                        J::obj([("id", jstr("a")), ("task", jstr("arm.x.X_CORRECT"))]),
                        J::obj([("id", jstr("a")), ("task", jstr("arm.y.Y_CORRECT"))]),
                    ]),
                ),
            ])
            .dumps_default(false),
        )?;
        suite.cli(
            "cw-batch-cli-duplicate-job-id",
            "cross_worker_paths",
            "tools/sealed_clean_batch.py",
            "batch spec repeats a job id",
            "batch CLI refuses duplicate job ids rc 2",
            &[
                batch_bin.to_string_lossy().to_string(),
                "--spec".to_string(),
                dup_id_spec.to_string_lossy().to_string(),
                "--image-dir".to_string(),
                cli_image.to_string_lossy().to_string(),
                "--workdir".to_string(),
                cli_root.join("wd").to_string_lossy().to_string(),
                "--plan-only".to_string(),
                "--available-gb".to_string(),
                "70".to_string(),
            ],
            "bad or duplicate job ids",
            CliOptions::default(),
        );
        let accel = tool_path("acceleration_policy")?;
        let iso_root = tmp.join("cw-iso");
        let job = |job_id: &str, pid: i64| -> J {
            J::obj([
                ("id", jstr(job_id)),
                ("pid", J::int(pid)),
                ("task_id", jstr(format!("task-{job_id}"))),
                (
                    "workdir",
                    jstr(
                        iso_root
                            .join(job_id)
                            .join("scratch")
                            .to_string_lossy()
                            .to_string(),
                    ),
                ),
                ("workdir_mode", jstr("0700")),
                ("workdir_fresh", J::Bool(true)),
                ("workdir_owner_ok", J::Bool(true)),
                ("cleanup", J::Bool(true)),
                ("scratch_purged", J::Bool(true)),
                (
                    "out",
                    jstr(
                        iso_root
                            .join(job_id)
                            .join("out.txt")
                            .to_string_lossy()
                            .to_string(),
                    ),
                ),
                (
                    "isolation",
                    jstr(
                        iso_root
                            .join(job_id)
                            .join("isolation.txt")
                            .to_string_lossy()
                            .to_string(),
                    ),
                ),
                ("open_fds", jarr(vec![J::int(0), J::int(1), J::int(2)])),
                ("inherited_fds", J::Arr(Vec::new())),
                ("plugin_loaded_in", jstr("child")),
                ("parent_unchanged", J::Bool(true)),
                ("pgrp_equal", J::Bool(true)),
                ("setsid", J::Bool(false)),
                ("cross_worker_channels", J::Arr(Vec::new())),
                ("environment", J::obj([("PATH", jstr("/usr/bin:/bin"))])),
            ])
        };
        let mut iso_cases: Vec<(&str, J, &str, &str)> = Vec::new();
        {
            let j1 = job("j1", 102);
            let mut j1b = match &j1 {
                J::Obj(m) => m.clone(),
                _ => Vec::new(),
            };
            let pos = j1b.iter().position(|(k, _)| k == "out").unwrap();
            j1b[pos].1 = jstr(
                iso_root
                    .join("j0/scratch/out.txt")
                    .to_string_lossy()
                    .to_string(),
            );
            iso_cases.push((
                "cw-isolation-cross-worker-overlap",
                J::obj([
                    ("jobs", jarr(vec![job("j0", 101), J::obj(j1b)])),
                    ("shared_temp_dirs", J::Arr(Vec::new())),
                ]),
                "cross-worker-path-overlap",
                "worker B output is written inside worker A workdir",
            ));
            let j1 = job("j1", 102);
            let mut j1b = match &j1 {
                J::Obj(m) => m.clone(),
                _ => Vec::new(),
            };
            let pos = j1b.iter().position(|(k, _)| k == "workdir").unwrap();
            j1b[pos].1 = jstr(
                iso_root
                    .join("j0/../j1/scratch")
                    .to_string_lossy()
                    .to_string(),
            );
            iso_cases.push((
                "cw-isolation-path-traversal",
                J::obj([
                    ("jobs", jarr(vec![job("j0", 101), J::obj(j1b)])),
                    ("shared_temp_dirs", J::Arr(Vec::new())),
                ]),
                "bad-path",
                "worker workdir carries ../ traversal",
            ));
            let mut j0 = match job("j0", 101) {
                J::Obj(m) => m,
                _ => Vec::new(),
            };
            let pos = j0
                .iter()
                .position(|(k, _)| k == "cross_worker_channels")
                .unwrap();
            j0[pos].1 = jarr(vec![jstr("/tmp/shared-worker.sock")]);
            iso_cases.push((
                "cw-isolation-cross-worker-channel",
                J::obj([
                    ("jobs", jarr(vec![J::obj(j0), job("j1", 102)])),
                    ("shared_temp_dirs", J::Arr(Vec::new())),
                ]),
                "cross-worker-channel",
                "worker declares a cross-worker socket channel",
            ));
            iso_cases.push((
                "cw-isolation-shared-temp-dir",
                J::obj([
                    ("jobs", jarr(vec![job("j0", 101), job("j1", 102)])),
                    (
                        "shared_temp_dirs",
                        jarr(vec![jstr(
                            iso_root.join("shared").to_string_lossy().to_string(),
                        )]),
                    ),
                ]),
                "shared-temp-directory",
                "batch declares a shared temp directory",
            ));
        }
        fs::create_dir_all(&iso_root).map_err(|e| format!("{e}"))?;
        for (attack_id, request, token, desc) in iso_cases {
            let req_path = write_json_file(
                &iso_root.join(format!("{attack_id}.json")),
                &request,
                false,
                false,
            )?;
            suite.cli(
                attack_id,
                "cross_worker_paths",
                "tools/acceleration_policy.py check-isolation",
                desc,
                &format!("check-isolation refuses {token} rc 3"),
                &[
                    accel.to_string_lossy().to_string(),
                    "check-isolation".to_string(),
                    "--request".to_string(),
                    req_path.to_string_lossy().to_string(),
                    "--mode".to_string(),
                    "sealed".to_string(),
                ],
                token,
                CliOptions::default(),
            );
        }
        let fake_repo = tmp.join("cw-spend-repo");
        fs::create_dir_all(&fake_repo).map_err(|e| format!("{e}"))?;
        let outside = write_bytes(&tmp.join("cw-outside.o"), &synthetic_elf(183, &[]))?;
        let result = sealed_spend_gate::safe_public_path(&outside, &fake_repo)
            .map(|_| ())
            .map_err(|e| ("PlanGateRefused".to_string(), e.reason));
        suite.expect_exception_result(
            "cw-spend-absolute-path-escape",
            "cross_worker_paths",
            "tools/sealed_spend_gate.py:_safe_public_path",
            "target object resolves outside the repository root",
            "spend gate refuses path-outside-repo",
            "native:sealed_spend_gate::safe_public_path(...)",
            result,
            &["PlanGateRefused"],
            "path-outside-repo",
        );
        let result = sealed_spend_gate::safe_public_path(
            Path::new(".bench/s2n-bignum/arm/proofs/fake.o"),
            &fake_repo,
        )
        .map(|_| ())
        .map_err(|e| ("PlanGateRefused".to_string(), e.reason));
        suite.expect_exception_result(
            "cw-spend-forbidden-proof-path",
            "cross_worker_paths",
            "tools/sealed_spend_gate.py:_safe_public_path",
            "target object path names the forbidden proof tree",
            "spend gate refuses proof-path-refused",
            "native:sealed_spend_gate::safe_public_path(...)",
            result,
            &["PlanGateRefused"],
            "proof-path-refused",
        );
    }
    let _ = tmp_buf;
    Ok(suite.results)
}

fn JArr_or(items: Vec<J>) -> J {
    J::Arr(items)
}

pub fn build_report(attacks: Vec<J>) -> J {
    let cat_index = |c: &str| CATEGORY_ORDER.iter().position(|x| *x == c).unwrap_or(99);
    let mut ordered = attacks;
    ordered.sort_by(|a, b| {
        let ca = a.get("category").and_then(J::as_str).unwrap_or("");
        let cb = b.get("category").and_then(J::as_str).unwrap_or("");
        cat_index(ca).cmp(&cat_index(cb)).then(
            a.get("id")
                .and_then(J::as_str)
                .unwrap_or("")
                .cmp(b.get("id").and_then(J::as_str).unwrap_or("")),
        )
    });
    let mut by_category: Vec<(String, J)> = Vec::new();
    for category in CATEGORY_ORDER {
        let rows: Vec<&J> = ordered
            .iter()
            .filter(|r| r.get("category").and_then(J::as_str) == Some(category))
            .collect();
        let refused = rows
            .iter()
            .filter(|r| r.get("refused").and_then(J::as_bool) == Some(true))
            .count() as i64;
        by_category.push((
            category.to_string(),
            J::obj([
                ("attacks", J::int(rows.len() as i64)),
                ("refused", J::int(refused)),
                ("not_refused", J::int(rows.len() as i64 - refused)),
            ]),
        ));
    }
    let refused_total = ordered
        .iter()
        .filter(|r| r.get("refused").and_then(J::as_bool) == Some(true))
        .count() as i64;
    J::obj([
        ("schema", jstr(SCHEMA)),
        ("task", jstr(TASK)),
        (
            "title",
            jstr("Pipeline red-team suite and permanent refusals"),
        ),
        ("scope", jstr(SCOPE_STATEMENT)),
        ("deterministic", J::Bool(true)),
        ("network", jstr("none")),
        ("repository_state_modified", J::Bool(false)),
        (
            "category_order",
            jarr(CATEGORY_ORDER.iter().map(|c| jstr(*c)).collect()),
        ),
        (
            "counts",
            J::obj([
                ("total", J::int(ordered.len() as i64)),
                ("refused", J::int(refused_total)),
                ("not_refused", J::int(ordered.len() as i64 - refused_total)),
                ("by_category", J::obj(by_category)),
            ]),
        ),
        (
            "all_refused",
            J::Bool(!ordered.is_empty() && refused_total == ordered.len() as i64),
        ),
        ("attacks", J::Arr(ordered)),
    ])
}

pub fn render_json(report: &J) -> String {
    format!("{}\n", report.dumps_pretty(2, true, true))
}

fn md_cell(value: &J) -> String {
    value.py_str().replace('|', "\\|").replace('\n', " ")
}

pub fn render_markdown(report: &J) -> String {
    let counts = report.get("counts").cloned().unwrap_or(J::Null);
    let mut lines = vec![
        "# Pipeline red-team suite and permanent refusals (T11.117.13)".to_string(),
        String::new(),
        format!(
            "- schema: `{}`",
            report.get("schema").map(J::py_str).unwrap_or_default()
        ),
        format!(
            "- task: `{}`",
            report.get("task").map(J::py_str).unwrap_or_default()
        ),
        format!(
            "- total attacks: **{}**",
            counts.get("total").map(J::py_str).unwrap_or_default()
        ),
        format!(
            "- refused: **{}**",
            counts.get("refused").map(J::py_str).unwrap_or_default()
        ),
        format!(
            "- not refused: **{}**",
            counts.get("not_refused").map(J::py_str).unwrap_or_default()
        ),
        format!(
            "- all refused: **{}**",
            if report.get("all_refused").and_then(J::as_bool) == Some(true) {
                "true"
            } else {
                "false"
            }
        ),
        format!(
            "- deterministic: **{}**",
            if report.get("deterministic").and_then(J::as_bool) == Some(true) {
                "true"
            } else {
                "false"
            }
        ),
        format!(
            "- network: **{}**",
            report.get("network").map(J::py_str).unwrap_or_default()
        ),
        String::new(),
        format!(
            "> {}",
            report.get("scope").map(J::py_str).unwrap_or_default()
        ),
        String::new(),
        "## Counts by category".to_string(),
        String::new(),
        "| category | attacks | refused | not refused |".to_string(),
        "|---|---:|---:|---:|".to_string(),
    ];
    if let Some(order) = report.get("category_order").and_then(J::as_arr) {
        let by_cat = counts.get("by_category").cloned().unwrap_or(J::Null);
        for category in order {
            let cat = category.py_str();
            let row = by_cat.get(&cat).cloned().unwrap_or(J::Null);
            lines.push(format!(
                "| `{cat}` | {} | {} | {} |",
                row.get("attacks").map(J::py_str).unwrap_or_default(),
                row.get("refused").map(J::py_str).unwrap_or_default(),
                row.get("not_refused").map(J::py_str).unwrap_or_default()
            ));
        }
    }
    lines.extend([
        String::new(),
        "## Attacks".to_string(),
        String::new(),
        "| id | category | target | expected refusal | rc | outcome | refused | evidence sha256 |"
            .to_string(),
        "|---|---|---|---|---:|---|---|---|".to_string(),
    ]);
    if let Some(attacks) = report.get("attacks").and_then(J::as_arr) {
        for row in attacks {
            let rc = match row.get("actual_rc") {
                Some(J::Null) | None => String::new(),
                Some(v) => v.py_str(),
            };
            lines.push(format!(
                "| {} | `{}` | `{}` | {} | {rc} | {} | {} | `{}` |",
                md_cell(row.get("id").unwrap_or(&J::Null)),
                md_cell(row.get("category").unwrap_or(&J::Null)),
                md_cell(row.get("target").unwrap_or(&J::Null)),
                md_cell(row.get("expected_refusal").unwrap_or(&J::Null)),
                md_cell(row.get("actual_outcome").unwrap_or(&J::Null)),
                if row.get("refused").and_then(J::as_bool) == Some(true) {
                    "true"
                } else {
                    "false"
                },
                md_cell(row.get("evidence_sha256").unwrap_or(&J::Null))
            ));
        }
    }
    lines.extend([
        String::new(),
        "## Reproducibility".to_string(),
        String::new(),
        "Generated deterministically by `tools/redteam_pipeline.py --write` from".to_string(),
        "temporary fixtures only.  `python3 tools/redteam_pipeline.py --check`".to_string(),
        "recomputes the suite and requires byte-identical JSON and Markdown.".to_string(),
        String::new(),
    ]);
    lines.join("\n")
}

fn temp_root() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("tekmerion-redteam-{}-{nanos}", std::process::id()))
}

pub fn run_suite() -> J {
    let tmp = temp_root();
    let _ = fs::create_dir_all(&tmp);
    let attacks = run_attacks(&tmp).unwrap_or_else(|e| {
        eprintln!("redteam_pipeline: suite error: {e}");
        Vec::new()
    });
    let _ = fs::remove_dir_all(&tmp);
    build_report(attacks)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut as_json = false;
    let mut write = false;
    let mut check = false;
    for arg in argv {
        match arg.as_str() {
            "--json" => as_json = true,
            "--write" => write = true,
            "--check" => check = true,
            "-h" | "--help" => {
                println!("usage: redteam_pipeline [--json|--write|--check]");
                return 0;
            }
            other => {
                eprintln!("redteam_pipeline: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    if write && check {
        eprintln!("redteam_pipeline: error: --write and --check are mutually exclusive");
        return 2;
    }
    let report = run_suite();
    let json_text = render_json(&report);
    let md_text = render_markdown(&report);
    let counts = report.get("counts").cloned().unwrap_or(J::Null);
    let ok = report.get("all_refused").and_then(J::as_bool) == Some(true);
    if as_json {
        print!("{json_text}");
        return if ok { 0 } else { 1 };
    }
    let root = scc::repo_root();
    if write {
        let json_path = root.join(REPORT_JSON_REL);
        let md_path = root.join(REPORT_MD_REL);
        if let Some(parent) = json_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&json_path, &json_text);
        let _ = fs::write(&md_path, &md_text);
        println!(
            "redteam_pipeline: wrote {} ({} bytes) and {} ({} bytes) attacks={} refused={} not_refused={} all_refused={}",
            REPORT_JSON_REL,
            json_text.len(),
            REPORT_MD_REL,
            md_text.len(),
            counts.get("total").map(J::py_str).unwrap_or_default(),
            counts.get("refused").map(J::py_str).unwrap_or_default(),
            counts.get("not_refused").map(J::py_str).unwrap_or_default(),
            if ok { "true" } else { "false" }
        );
        return if ok { 0 } else { 1 };
    }
    if check {
        let json_path = root.join(REPORT_JSON_REL);
        let md_path = root.join(REPORT_MD_REL);
        let mut problems = Vec::new();
        if !fs::read_to_string(&json_path)
            .map(|t| t == json_text)
            .unwrap_or(false)
        {
            problems.push(REPORT_JSON_REL);
        }
        if !fs::read_to_string(&md_path)
            .map(|t| t == md_text)
            .unwrap_or(false)
        {
            problems.push(REPORT_MD_REL);
        }
        if !problems.is_empty() {
            println!(
                "redteam_pipeline: check=FAILED mismatch={}",
                problems.join(",")
            );
            return 1;
        }
        println!(
            "redteam_pipeline: OK attacks={} refused={} not_refused={} all_refused={} json={} md={}",
            counts.get("total").map(J::py_str).unwrap_or_default(),
            counts.get("refused").map(J::py_str).unwrap_or_default(),
            counts.get("not_refused").map(J::py_str).unwrap_or_default(),
            if ok { "true" } else { "false" },
            REPORT_JSON_REL,
            REPORT_MD_REL
        );
        return if ok { 0 } else { 1 };
    }
    println!(
        "redteam_pipeline: attacks={} refused={} not_refused={} all_refused={}",
        counts.get("total").map(J::py_str).unwrap_or_default(),
        counts.get("refused").map(J::py_str).unwrap_or_default(),
        counts.get("not_refused").map(J::py_str).unwrap_or_default(),
        if ok { "true" } else { "false" }
    );
    if !ok {
        if let Some(attacks) = report.get("attacks").and_then(J::as_arr) {
            for row in attacks {
                if row.get("refused").and_then(J::as_bool) != Some(true) {
                    eprintln!(
                        "  NOT REFUSED {} rc={} outcome={}",
                        row.get("id").map(J::py_str).unwrap_or_default(),
                        row.get("actual_rc")
                            .map(J::py_str)
                            .unwrap_or_else(|| "None".to_string()),
                        row.get("actual_outcome").map(J::py_str).unwrap_or_default()
                    );
                }
            }
        }
    }
    if ok {
        0
    } else {
        1
    }
}

#[allow(dead_code)]
fn _unused() {
    let _ = jget(&J::Null, "x");
    let _ = shell_quote("");
    let _ = attempt_ledger::SCHEMA;
    let _ = json::parse(b"{}");
    let _ = claim_assessment::self_test;
}
