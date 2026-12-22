//! Native port of `tests/test_sealed_spend_gate.py` (7 tests).
//!
//! Exercises the native `sealed_spend_gate` plan-only evaluator and the
//! `sealed_spend` reserve3 spend transition (with its explicit test-only gate
//! seam). The jail fixture is an executable shell script in a temporary
//! repository; no Python runtime is invoked.

use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::sealed_spend::{self, SpendError};
use tekmerion::tools::sealed_spend_gate as gate;

use crate::support::*;

struct FakeRepo {
    root: PathBuf,
    emitter: PathBuf,
    emitter_x86: PathBuf,
    jail: PathBuf,
    frozen: PathBuf,
    object: PathBuf,
    query: PathBuf,
}

impl FakeRepo {
    fn new(root: &Path) -> FakeRepo {
        fs::create_dir_all(root.join("target/release")).unwrap();
        fs::create_dir_all(root.join("tools")).unwrap();
        fs::create_dir_all(root.join("research/sealed")).unwrap();
        let emitter = root.join("target/release/emit");
        fs::write(&emitter, b"fake-frozen-emit").unwrap();
        let emitter_x86 = root.join("target/release/emit_x86");
        fs::write(&emitter_x86, b"fake-frozen-emit-x86").unwrap();
        let jail = root.join("tools/sealed_jail.sh");
        write_executable(&jail, "#!/bin/sh\nexit 2\n");
        let frozen = root.join("research/sealed/frozen.json");
        let doc = format!(
            "{{\n  \"engine_binaries\": [\n    {{\"name\": \"emit\", \"path\": \"target/release/emit\", \"sha256\": \"{}\"}},\n    {{\"name\": \"emit_x86\", \"path\": \"target/release/emit_x86\", \"sha256\": \"{}\"}}\n  ]\n}}\n",
            sha256_file(&emitter),
            sha256_file(&emitter_x86)
        );
        fs::write(&frozen, doc).unwrap();
        let object = root.join("obj.o");
        fs::write(&object, b"public-object").unwrap();
        let query = root.join("query.txt");
        fs::write(&query, b"public query\n").unwrap();
        FakeRepo {
            root: root.to_path_buf(),
            emitter,
            emitter_x86,
            jail,
            frozen,
            object,
            query,
        }
    }

    fn target(&self, task: &str, arch: &str, op: &str) -> PValue {
        PValue::obj(vec![
            ("task", PValue::str(task)),
            ("arch", PValue::str(arch)),
            ("op", PValue::str(op)),
            (
                "object",
                PValue::str(self.object.to_string_lossy().into_owned()),
            ),
            (
                "query",
                PValue::str(self.query.to_string_lossy().into_owned()),
            ),
        ])
    }

    fn write_jail(&self, script: &str) {
        write_executable(&self.jail, script);
    }

    fn set_script_with_stdout(&self, stdout: &str) {
        self.set_script(stdout, "", 0, "");
    }

    fn set_script(&self, stdout: &str, pre: &str, rc: i32, stderr: &str) {
        let mut script = String::from("#!/bin/sh\n");
        script.push_str(pre);
        script.push_str("printf '%s' ");
        script.push_str(&shell_quote(stdout));
        script.push_str("\n");
        script.push_str("printf '%s' ");
        script.push_str(&shell_quote(stderr));
        script.push_str(" >&2\n");
        script.push_str(&format!("exit {rc}\n"));
        self.write_jail(&script);
    }
}

fn plan_stdout(arch: &str, task: &str, op: &str, route: &str) -> String {
    format!(
        "ROUTE_SELECTION basis=conclusion class={route}\n\
ROUTE_REASON reason={route} limbs=6 last=1\n\
PLAN_ONLY arch={arch} task={task} op={op} out=unwritten\n"
    )
}

fn evaluate(repo: &FakeRepo, task: &str, arch: &str, op: &str) -> PValue {
    gate::evaluate_plan_only_target(
        &repo.target(task, arch, op),
        &repo.root,
        Some(&repo.frozen),
        None,
        None,
        120,
    )
}

fn seen_logging_pre() -> &'static str {
    "printf '%s\\n' \"$0\" \"$@\" > \"$PWD/seen.txt\"\n\
printf '%s' \"${TEKMERION_JAIL_SEALED_MANIFEST-}|${TEKMERION_JAIL_FREEZE_ATTESTATION-}\" > \"$PWD/seen_env.txt\"\n"
}

const TOMONT_TASK: &str = "arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT";
const CMUL_TASK: &str = "x86.bignum_cmul_devfam.BIGNUM_CMUL_DEVFAM_CORRECT";

fn copy_committed(root: &Path, rel: &str) {
    let source = repo_root().join(rel);
    let dest = root.join(rel);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::copy(&source, &dest)
        .unwrap_or_else(|e| panic!("copy {} -> {}: {e}", source.display(), dest.display()));
}

#[test]
fn plan_only_success_uses_frozen_jail_and_writes_no_answer() {
    let tmp = TempDir::new("spg-plan-ok");
    let repo = FakeRepo::new(tmp.path());
    let stdout = plan_stdout("arm", TOMONT_TASK, "tomont", "forward-mont");
    let mut pre = String::from(seen_logging_pre());
    pre.push_str("if [ -e \"$6\" ]; then exit 9; fi\n");
    repo.set_script(&stdout, &pre, 0, "");

    let result = evaluate(&repo, TOMONT_TASK, "arm", "tomont");
    assert!(pv_bool(&result, &["ok"]), "{result:?}");
    assert_eq!(pv_str(&result, &["expected_route"]), "forward-mont");
    assert_eq!(pv_str(&result, &["observed_route"]), "forward-mont");
    assert_eq!(
        pv_arr(&result, &["routes"])
            .iter()
            .map(|v| v.as_str().unwrap_or(""))
            .collect::<Vec<_>>(),
        vec!["forward-mont"]
    );
    assert!(!pv_bool(&result, &["answer_written"]));
    assert_eq!(pv_arr(&result, &["workdir_entries"]).len(), 0);

    let command = pv_arr(&result, &["command"]);
    assert_eq!(
        command[0].as_str(),
        Some(repo.jail.to_string_lossy().as_ref())
    );
    assert_eq!(command[1].as_str(), Some("--plan-only"));
    assert_eq!(command[2].as_str(), Some(TOMONT_TASK));

    let seen = fs::read_to_string(repo.root.join("seen.txt")).unwrap();
    let seen_lines: Vec<&str> = seen.lines().collect();
    assert_eq!(seen_lines[0], repo.jail.to_string_lossy());
    assert_eq!(seen_lines[1], "--plan-only");
    assert_eq!(seen_lines[2], TOMONT_TASK);
    assert_eq!(
        fs::read_to_string(repo.root.join("seen_env.txt")).unwrap(),
        "|"
    );
}

#[test]
fn cmul_expects_const_mul_mod_and_wrong_route_refuses() {
    let tmp = TempDir::new("spg-cmul");
    let repo = FakeRepo::new(tmp.path());

    repo.set_script_with_stdout(&plan_stdout("x86", CMUL_TASK, "cmul", "const-mul-mod"));
    let good = evaluate(&repo, CMUL_TASK, "x86", "cmul");
    assert!(pv_bool(&good, &["ok"]), "{good:?}");
    assert_eq!(pv_str(&good, &["expected_route"]), "const-mul-mod");
    assert_eq!(pv_str(&good, &["observed_route"]), "const-mul-mod");

    repo.set_script_with_stdout(&plan_stdout("x86", CMUL_TASK, "cmul", "forward-mont"));
    let wrong = evaluate(&repo, CMUL_TASK, "x86", "cmul");
    assert!(!pv_bool(&wrong, &["ok"]));
    assert!(
        pv_str(&wrong, &["reason"]).contains("route-mismatch"),
        "{wrong:?}"
    );

    repo.set_script_with_stdout(&plan_stdout("arm", TOMONT_TASK, "tomont", "const-mul-mod"));
    let wrong_tomont = evaluate(&repo, TOMONT_TASK, "arm", "tomont");
    assert!(!pv_bool(&wrong_tomont, &["ok"]));
    assert!(
        pv_str(&wrong_tomont, &["reason"]).contains("route-mismatch"),
        "{wrong_tomont:?}"
    );
}

#[test]
fn refusal_on_nonzero_or_written_answer_or_summary_mismatch() {
    let tmp = TempDir::new("spg-refuse");
    let repo = FakeRepo::new(tmp.path());
    let stdout = plan_stdout("arm", TOMONT_TASK, "tomont", "forward-mont");

    repo.set_script(&stdout, "", 1, "refused\n");
    let nonzero = evaluate(&repo, TOMONT_TASK, "arm", "tomont");
    assert!(!pv_bool(&nonzero, &["ok"]));
    assert_eq!(pv_str(&nonzero, &["reason"]), "jail-rc=1");

    repo.set_script(&stdout, "printf 'answer\\n' > \"$6\"\n", 0, "");
    let wrote = evaluate(&repo, TOMONT_TASK, "arm", "tomont");
    assert!(!pv_bool(&wrote, &["ok"]));
    assert!(pv_bool(&wrote, &["answer_written"]));
    assert_eq!(pv_str(&wrote, &["reason"]), "plan-only-wrote-answer");

    repo.set_script_with_stdout(&format!(
        "ROUTE_SELECTION basis=conclusion class=forward-mont\nPLAN_ONLY arch=arm task={TOMONT_TASK} op=tomont out=written\n"
    ));
    let bad_summary = evaluate(&repo, TOMONT_TASK, "arm", "tomont");
    assert!(!pv_bool(&bad_summary, &["ok"]));
    assert!(
        pv_str(&bad_summary, &["reason"]).contains("plan-only-summary-mismatch"),
        "{bad_summary:?}"
    );
}

#[test]
fn unknown_op_and_frozen_emitter_mismatch_refuse_before_running() {
    let tmp = TempDir::new("spg-frozen");
    let repo = FakeRepo::new(tmp.path());
    repo.set_script(
        &plan_stdout("arm", TOMONT_TASK, "tomont", "forward-mont"),
        seen_logging_pre(),
        0,
        "",
    );

    let unknown = evaluate(
        &repo,
        "arm.bignum_unknown_devfam.UNKNOWN_DEVFAM_CORRECT",
        "arm",
        "unknown",
    );
    assert!(!pv_bool(&unknown, &["ok"]));
    assert!(
        pv_str(&unknown, &["reason"]).contains("no-preregistered-route-for-op"),
        "{unknown:?}"
    );
    assert!(!repo.root.join("seen.txt").exists(), "jail was invoked");

    fs::write(&repo.emitter, b"tampered").unwrap();
    let mismatch = evaluate(&repo, TOMONT_TASK, "arm", "tomont");
    assert!(!pv_bool(&mismatch, &["ok"]));
    assert!(
        pv_str(&mismatch, &["reason"]).contains("frozen-emitter-mismatch"),
        "{mismatch:?}"
    );
    assert!(!repo.root.join("seen.txt").exists(), "jail was invoked");
    let _ = &repo.emitter_x86;
}

#[test]
fn refusal_aborts_spend_and_leaves_target_in_active_reserve() {
    let tmp = TempDir::new("spg-spend");
    let root = tmp.path();
    fs::create_dir_all(root.join("research/axis-a")).unwrap();
    fs::create_dir_all(root.join("research/sealed/reserve3")).unwrap();
    for name in [
        "sealed-reserve-v1.json",
        "sealed-reserve-v1.json.ots",
        "sealed-reserve-v2.json",
        "sealed-reserve-v2.json.ots",
        "sealed-reserve-v3.json",
        "sealed-reserve-v3.json.ots",
    ] {
        copy_committed(root, &format!("research/axis-a/{name}"));
    }
    copy_committed(root, "research/axis-a/sealed-reserve-v3.json");
    fs::copy(
        root.join("research/axis-a/sealed-reserve-v3.json"),
        root.join("research/axis-a/sealed-reserve.json"),
    )
    .unwrap();
    copy_file(
        &repo_root().join("research/axis-a/sealed-reserve-spent-pre-reserve3.json"),
        &root.join("research/axis-a/sealed-reserve-spent.json"),
    );
    copy_committed(root, "research/sealed/reserve3/preregistration.json");

    let active_path = root.join("research/axis-a/sealed-reserve.json");
    let spent_path = root.join("research/axis-a/sealed-reserve-spent.json");
    let snapshot_path = root.join("research/axis-a/sealed-reserve-spent-pre-reserve3.json");
    let active_before = fs::read(&active_path).unwrap();
    let spent_before = fs::read(&spent_path).unwrap();

    let refused = sealed_spend::reserve3_apply_spend_with_gate(root, false, |_, _| {
        Err("route-mismatch: injected test refusal".to_string())
    });
    match refused {
        Err(SpendError::PlanGate(reason)) => assert!(
            reason.contains("route-mismatch: injected test refusal"),
            "{reason}"
        ),
        Err(other) => panic!("expected PlanGate refusal, got {other:?}"),
        Ok(_) => panic!("expected PlanGate refusal, got success"),
    }
    assert_eq!(fs::read(&active_path).unwrap(), active_before);
    assert_eq!(fs::read(&spent_path).unwrap(), spent_before);
    assert!(!snapshot_path.exists());
    let active_doc = parse_pv_file(&active_path);
    let spent_doc = parse_pv_file(&spent_path);
    let target = sealed_spend::RESERVE3_TARGET;
    assert!(pv_arr(&active_doc, &["tasks"])
        .iter()
        .any(|v| v.as_str() == Some(target)));
    assert_eq!(pv_i64(&active_doc, &["size"]), 33);
    assert!(spent_doc.get("spent").and_then(|v| v.get(target)).is_none());

    let summary = sealed_spend::reserve3_apply_spend_with_gate(root, true, |_, _| Ok(()))
        .expect("check-only approving gate");
    assert!(summary.plan_gate_ok);
    assert!(!summary.wrote);
    assert_eq!(fs::read(&active_path).unwrap(), active_before);
    assert_eq!(fs::read(&spent_path).unwrap(), spent_before);
    assert!(!snapshot_path.exists());

    let written = sealed_spend::reserve3_apply_spend_with_gate(root, false, |_, _| Ok(()))
        .expect("approving gate");
    assert!(written.wrote);
    assert_eq!(written.active_size, 32);
    let active_after = parse_pv_file(&active_path);
    let spent_after = parse_pv_file(&spent_path);
    assert_eq!(pv_i64(&active_after, &["size"]), 32);
    assert!(!pv_arr(&active_after, &["tasks"])
        .iter()
        .any(|v| v.as_str() == Some(target)));
    assert!(spent_after
        .get("spent")
        .and_then(|v| v.get(target))
        .is_some());
    assert!(snapshot_path.is_file());
}

#[test]
fn jail_script_exposes_plan_only_and_route_support_sources() {
    let text = fs::read_to_string(repo_root().join("tools/sealed_jail.sh")).unwrap();
    assert!(text.contains("--plan-only"));
    assert!(text.contains("tools/bridge_fwd_mont.ml"));
    assert!(text.contains("tools/bridge_cmul.ml"));
}

#[test]
fn real_public_tomont_plan_only_gate_if_release_emitter_present() {
    let emitter = repo_root().join("target/release/emit");
    if !emitter.is_file() || which("bwrap").is_none() {
        eprintln!(
            "SKIP real public tomont plan-only gate: release emitter or bubblewrap unavailable"
        );
        return;
    }
    let report = gate::evaluate_preregistration_gate(
        &repo_root().join("research/sealed/reserve3/preregistration.json"),
        &repo_root(),
        Some(&repo_root().join("research/sealed/frozen.json")),
        None,
        None,
        120,
        false,
    );
    assert!(pv_bool(&report, &["ok"]), "{report:?}");
    let results = pv_arr(&report, &["results"]);
    assert_eq!(results.len(), 1);
    let result = &results[0];
    assert_eq!(pv_str(result, &["expected_route"]), "forward-mont");
    assert_eq!(pv_str(result, &["observed_route"]), "forward-mont");
    assert!(!pv_bool(result, &["answer_written"]));
    assert_eq!(pv_arr(result, &["workdir_entries"]).len(), 0);
}
