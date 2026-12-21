//! Native ports of the XCII.710 tools (T11.131.7h):
//! * `research/experiments/xcii710/gen_event_trace.py`
//! * `research/experiments/xcii710/upstream_baseline.py`
//!
//! Both are deterministic and read only public/development inputs. No Python
//! runtime is used.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::experiment_identity::repo_root;
use crate::tools::measurement_regex::{Regex, RegexOptions};
use crate::tools::measurement_util::py_float_repr;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

fn get_str<'a>(value: &'a J, key: &str) -> Option<&'a str> {
    value.get(key).and_then(J::as_str)
}

fn get_i64(value: &J, key: &str) -> Option<i64> {
    value.get(key).and_then(J::as_i64)
}

fn int_value(value: &J, key: &str) -> Result<i64, String> {
    match value.get(key) {
        Some(J::Int(v)) => Ok(*v),
        Some(J::UInt(v)) => i64::try_from(*v).map_err(|_| format!("{key} out of range")),
        Some(J::BigInt(text)) => text
            .parse::<i64>()
            .map_err(|_| format!("{key} out of range")),
        Some(J::Str(text)) => text
            .trim()
            .parse::<i64>()
            .map_err(|_| format!("invalid literal for int() with base 10: '{text}'")),
        Some(J::Float(v)) if v.fract() == 0.0 => Ok(*v as i64),
        _ => Err(format!("missing integer field {key}")),
    }
}

fn string_value(value: &J, key: &str) -> Result<String, String> {
    match value.get(key) {
        Some(J::Str(text)) => Ok(text.clone()),
        Some(other) => Ok(other.py_str()),
        None => Err(format!("missing field {key}")),
    }
}

// ---------------------------------------------------------------------------
// gen_event_trace.py
// ---------------------------------------------------------------------------

pub fn render_ml(instance: &J, repo_root_path: &Path) -> Result<String, String> {
    let component = string_value(instance, "component")?;
    let upper = component.to_uppercase();
    let mc = format!("{component}_mc");
    let exec_name = format!("{upper}_EXEC");
    let object_rel = string_value(instance, "object")?;
    let object_path = repo_root_path
        .join(&object_rel)
        .to_string_lossy()
        .replace('\\', "/");
    let post_offset = string_value(instance, "post_offset")?;
    let input_limbs = int_value(instance, "input_limbs")?;
    let output_limbs = int_value(instance, "output_limbs")?;
    let read_bytes = int_value(instance, "read_bytes")?;
    let write_bytes = int_value(instance, "write_bytes")?;
    let regs = string_value(instance, "maychange_regs")?;
    let public_args = string_value(instance, "public_args")?;
    let fe_type = string_value(instance, "fe_type")?;
    let nonoverlap: Vec<String> = match instance.get("nonoverlap") {
        Some(J::Arr(items)) => items
            .iter()
            .map(|item| match item {
                J::Str(text) => Ok(text.clone()),
                other => Ok(other.py_str()),
            })
            .collect::<Result<Vec<_>, String>>()?,
        _ => return Err("missing list field nonoverlap".to_string()),
    };
    let safety_name = match instance.get("safety_name") {
        Some(J::Str(text)) => text.clone(),
        _ => "full_spec".to_string(),
    };
    let two_run_name = string_value(instance, "two_run_name")?;
    let safety_prefix = string_value(instance, "safety_print_prefix")?;
    let ok_line = string_value(instance, "ok_line")?;
    let shared_antecedent = nonoverlap.join("\n        /\\ ");
    let memory_decl = format!("bytes(z,8 * {output_limbs})");

    let pre_run = |run: &str, secret: &str| -> String {
        format!(
            r#"aligned_bytes_loaded {run} (word pc) {mc} /\
     read PC {run} = word pc /\
     C_ARGUMENTS [{public_args}] {run} /\
     bignum_from_memory (x,{input_limbs}) {run} = {secret} /\
     read events {run} = e"#
        )
    };
    let post_run = |run: &str| -> String {
        format!(
            r#"eventually arm
             (\s. (read PC s = word (pc + {post_offset}) /\
                   ?e2. read events s = APPEND e2 e /\
                        e2 = fe pc z x /\
                        memaccess_inbounds e2 [(x,{read_bytes})] [(z,{write_bytes})]) /\
                  (MAYCHANGE [{regs}] ,,
                   MAYCHANGE [memory :> {memory_decl}] ,,
                   MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events]) {run} s) {run}"#
        )
    };
    let final_run = |run: &str| -> String {
        format!(
            r#"(read PC {run} = word (pc + {post_offset}) /\
              ?e2. read events {run} = APPEND e2 e /\
                   e2 = fe pc z x /\
                   memaccess_inbounds e2 [(x,{read_bytes})] [(z,{write_bytes})])"#
        )
    };
    let inst1 = "[`e:(uarch_event)list`; `pc:num`; `z:int64`; `x:int64`; `a1:num`]";
    let inst2 = "[`e:(uarch_event)list`; `pc:num`; `z:int64`; `x:int64`; `a2:num`]";

    let mut lines: Vec<String> = Vec::new();
    lines.push(
        "(* Generated by research/experiments/xcii710/gen_event_trace.py; do not edit by hand. *)"
            .to_string(),
    );
    lines.push("open Hol_lib;;".to_string());
    lines.push("open Hol_loader;;".to_string());
    lines.push("open X25_prelude_arm;;".to_string());
    lines.push("open X25_defs;;".to_string());
    lines.push(String::new());
    lines.push(format!("let {mc} ="));
    lines.push(format!("  define_from_elf \"{mc}\""));
    lines.push(format!("    \"{object_path}\";;"));
    lines.push(format!("let {exec_name} = ARM_MK_EXEC_RULE {mc};;"));
    lines.push(String::new());
    lines.push(format!("let {safety_name} = prove"));
    lines.push(" (`?f_events. !e pc (z:int64) (x:int64) (a:num).".to_string());
    lines.push(format!("      {shared_antecedent}"));
    lines.push("      ==> ensures arm".to_string());
    lines.push(format!(
        "            (\\s. aligned_bytes_loaded s (word pc) {mc} /\\"
    ));
    lines.push("                 read PC s = word pc /\\".to_string());
    lines.push(format!(
        "                 C_ARGUMENTS [{public_args}] s /\\"
    ));
    lines.push(format!(
        "                 bignum_from_memory (x,{input_limbs}) s = a /\\"
    ));
    lines.push("                 read events s = e)".to_string());
    lines.push(format!(
        "            (\\s. read PC s = word (pc + {post_offset}) /\\"
    ));
    lines.push("                 ?e2. read events s = APPEND e2 e /\\".to_string());
    lines.push("                      e2 = f_events pc z x /\\".to_string());
    lines.push(format!(
        "                      memaccess_inbounds e2 [(x,{read_bytes})] [(z,{write_bytes})])"
    ));
    lines.push(format!("            (MAYCHANGE [{regs}] ,,"));
    lines.push(format!(
        "             MAYCHANGE [memory :> {memory_decl}] ,,"
    ));
    lines.push("             MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`,".to_string());
    lines.push(format!("  PROVE_SAFETY_SPEC_TAC {exec_name});;"));
    lines.push(String::new());
    lines.push(format!(
        "Printf.printf \"{safety_prefix} hyps=%d stamp=[%s]\\n%!\""
    ));
    lines.push(format!("  (List.length (hyp {safety_name}))"));
    lines.push(format!(
        "  (String.concat \"; \" (List.map string_of_int (stamp_of {safety_name})));;"
    ));
    lines.push(String::new());
    lines.push(
        "(* Generic two-run event-trace derivation from an ensures safety theorem. *)".to_string(),
    );
    lines.push("let prove_run (th:thm) (s:term) (inst:term list) : tactic =".to_string());
    lines.push("  fun (asl,g) ->".to_string());
    lines.push("    let step_th = SPECL inst th in".to_string());
    lines.push("    let ante = fst (dest_imp (concl step_th)) in".to_string());
    lines.push("    let ante_th = end_itlist CONJ".to_string());
    lines.push("      (List.map (fun part ->".to_string());
    lines.push("        tryfind (fun entry ->".to_string());
    lines.push("          let (_,h) = entry in".to_string());
    lines.push(
        "          if aconv (concl h) part then h else failwith \"safety antecedent part\") asl)"
            .to_string(),
    );
    lines.push("        (conjuncts ante)) in".to_string());
    lines.push("    let ev = REWRITE_RULE[ensures] (MATCH_MP step_th ante_th) in".to_string());
    lines.push("    let ev1 = SPEC s ev in".to_string());
    lines.push("    let pre_tm = fst (dest_imp (concl ev1)) in".to_string());
    lines.push("    let pre_th = end_itlist CONJ".to_string());
    lines.push("      (List.map (fun part ->".to_string());
    lines.push("        tryfind (fun entry ->".to_string());
    lines.push("          let (_,h) = entry in".to_string());
    lines.push(
        "          if aconv (concl h) part then h else failwith \"run precondition part\") asl)"
            .to_string(),
    );
    lines.push("        (conjuncts pre_tm)) in".to_string());
    lines.push(
        "    let ev_th = CONV_RULE (DEPTH_CONV BETA_CONV) (MATCH_MP ev1 pre_th) in".to_string(),
    );
    lines.push("    MATCH_ACCEPT_TAC ev_th (asl,g);;".to_string());
    lines.push(String::new());
    lines.push(format!("let {two_run_name} = prove"));
    lines.push(" (`!e pc (z:int64) (x:int64) a1 a2 (s1:armstate) (s2:armstate).".to_string());
    lines.push(format!("     {shared_antecedent} /\\"));
    lines.push(format!("     {} /\\", pre_run("s1", "a1")));
    lines.push(format!("     {}", pre_run("s2", "a2")));
    lines.push(format!("     ==> ?fe:{fe_type}."));
    lines.push(format!(
        "           {} /\\",
        post_run("s1").replace('\n', "\n           ")
    ));
    lines.push(format!(
        "           {} /\\",
        post_run("s2").replace('\n', "\n           ")
    ));
    lines.push("           !s1' s2'.".to_string());
    lines.push(format!(
        "             {} /\\",
        final_run("s1'").replace('\n', "\n             ")
    ));
    lines.push(format!(
        "             {}",
        final_run("s2'").replace('\n', "\n             ")
    ));
    lines.push("             ==> read events s1' = read events s2' /\\".to_string());
    lines.push("                 read PC s1' = read PC s2'`,".to_string());
    lines.push("  REPEAT GEN_TAC THEN STRIP_TAC THEN".to_string());
    lines.push(format!("  MP_TAC {safety_name} THEN"));
    lines.push(format!("  DISCH_THEN(X_CHOOSE_THEN `fe:{fe_type}`"));
    lines.push("              (LABEL_TAC \"FE\")) THEN".to_string());
    lines.push(format!("  EXISTS_TAC `fe:{fe_type}` THEN"));
    lines.push("  CONJ_TAC THENL [".to_string());
    lines.push(format!(
        "    USE_THEN \"FE\" (fun th -> prove_run th `s1:armstate` {inst1});"
    ));
    lines.push("    CONJ_TAC THENL [".to_string());
    lines.push(format!(
        "      USE_THEN \"FE\" (fun th -> prove_run th `s2:armstate` {inst2});"
    ));
    lines.push("      REPEAT STRIP_TAC THEN ASM_REWRITE_TAC[]".to_string());
    lines.push("    ]".to_string());
    lines.push("  ]);;".to_string());
    lines.push(String::new());
    lines.push(format!(
        "Printf.printf \"{two_run_name} hyps=%d stamp=[%s]\\n%!\""
    ));
    lines.push(format!("  (List.length (hyp {two_run_name}))"));
    lines.push(format!(
        "  (String.concat \"; \" (List.map string_of_int (stamp_of {two_run_name})));;"
    ));
    lines.push("check_axioms ();;".to_string());
    lines.push(format!("Printf.printf \"{ok_line}\\n%!\";;"));
    lines.push(String::new());
    Ok(lines.join("\n"))
}

fn parse_event_trace_args(argv: &[String]) -> Result<(PathBuf, PathBuf, bool), i32> {
    let mut instance: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut check = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg, None),
        };
        let mut take = |i: &mut usize| -> Result<String, i32> {
            if let Some(v) = inline.clone() {
                return Ok(v);
            }
            *i += 1;
            argv.get(*i).cloned().ok_or_else(|| {
                eprintln!("gen_event_trace.py: error: argument {flag}: expected one argument");
                2
            })
        };
        match flag {
            "-h" | "--help" => {
                println!("usage: gen_event_trace.py [-h] --instance INSTANCE --out OUT [--check]");
                return Err(0);
            }
            "--instance" => {
                let value = take(&mut i)?;
                instance = Some(PathBuf::from(value));
            }
            "--out" => {
                let value = take(&mut i)?;
                out = Some(PathBuf::from(value));
            }
            "--check" => check = true,
            other => {
                eprintln!("gen_event_trace.py: error: unrecognized arguments: {other}");
                return Err(2);
            }
        }
        i += 1;
    }
    let Some(instance) = instance else {
        eprintln!("gen_event_trace.py: error: the following arguments are required: --instance");
        return Err(2);
    };
    let Some(out) = out else {
        eprintln!("gen_event_trace.py: error: the following arguments are required: --out");
        return Err(2);
    };
    Ok((instance, out, check))
}

pub fn run_gen_event_trace(argv: &[String]) -> i32 {
    let (instance_path, out_path, check) = match parse_event_trace_args(argv) {
        Ok(value) => value,
        Err(code) => return code,
    };
    let root = repo_root();
    let instance = match read_json(&instance_path) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let text = match render_ml(&instance, &root) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    if check {
        let matches = fs::read_to_string(&out_path)
            .map(|existing| existing == text)
            .unwrap_or(false);
        if !matches {
            eprintln!("gen_event_trace: {} is stale", out_path.display());
            return 1;
        }
        println!(
            "gen_event_trace: OK {} sha256={}",
            out_path.display(),
            sha256::hex(text.as_bytes())
        );
        return 0;
    }
    if let Some(parent) = out_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(error) = fs::write(&out_path, text.as_bytes()) {
        eprintln!("{error}");
        return 1;
    }
    println!(
        "gen_event_trace: wrote {} sha256={}",
        out_path.display(),
        sha256::hex(text.as_bytes())
    );
    0
}

// ---------------------------------------------------------------------------
// upstream_baseline.py
// ---------------------------------------------------------------------------

struct Patterns {
    ensures: Regex,
    events: Regex,
    read_events: Regex,
    s1: Regex,
    s2: Regex,
    both_s1_s2: Regex,
    ensures2: Regex,
    state_pair: Regex,
}

impl Patterns {
    fn new() -> Result<Self, String> {
        Ok(Patterns {
            ensures: Regex::new(r"\bensures\b")?,
            events: Regex::new(r"\bevents\b")?,
            read_events: Regex::new(r"\bread\s+events\b")?,
            s1: Regex::new(r"\bs1\b")?,
            s2: Regex::new(r"\bs2\b")?,
            both_s1_s2: Regex::new_with(
                r"(?=.*\bs1\b)(?=.*\bs2\b)",
                RegexOptions {
                    ignore_case: false,
                    multiline: false,
                    dotall: true,
                },
            )?,
            ensures2: Regex::new(r"\bensures2\b")?,
            state_pair: Regex::new(r"\(\s*s1\s*:\s*\w*state\s*\)")?,
        })
    }
}

fn stats_for(entries: &[(String, String)], patterns: &Patterns) -> J {
    let mut ensures_word = 0i64;
    let mut events_word = 0i64;
    let mut ensures_and_events = 0i64;
    let mut maychange_events = 0i64;
    let mut read_events = 0i64;
    let mut s1_or_s2_token = 0i64;
    let mut both_s1_and_s2_token = 0i64;
    let mut ensures2_word = 0i64;
    let mut state_pair_s1_annotation = 0i64;
    for (_, query) in entries {
        let has_ensures = patterns.ensures.is_match(query);
        let has_events = patterns.events.is_match(query);
        if has_ensures {
            ensures_word += 1;
        }
        if has_events {
            events_word += 1;
        }
        if has_ensures && has_events {
            ensures_and_events += 1;
        }
        if query.contains("MAYCHANGE [events]") {
            maychange_events += 1;
        }
        if patterns.read_events.is_match(query) {
            read_events += 1;
        }
        let has_s1 = patterns.s1.is_match(query);
        let has_s2 = patterns.s2.is_match(query);
        if has_s1 || has_s2 {
            s1_or_s2_token += 1;
        }
        if patterns.both_s1_s2.is_match(query) {
            both_s1_and_s2_token += 1;
        }
        if patterns.ensures2.is_match(query) {
            ensures2_word += 1;
        }
        if patterns.state_pair.is_match(query) {
            state_pair_s1_annotation += 1;
        }
    }
    J::obj(vec![
        ("problems", J::int(entries.len() as i64)),
        ("ensures_word", J::int(ensures_word)),
        ("events_word", J::int(events_word)),
        ("ensures_and_events", J::int(ensures_and_events)),
        ("maychange_events", J::int(maychange_events)),
        ("read_events", J::int(read_events)),
        ("s1_or_s2_token", J::int(s1_or_s2_token)),
        ("both_s1_and_s2_token", J::int(both_s1_and_s2_token)),
        ("ensures2_word", J::int(ensures2_word)),
        ("state_pair_s1_annotation", J::int(state_pair_s1_annotation)),
    ])
}

pub fn measure_upstream(problems_path: &Path) -> Result<J, String> {
    let data = read_json(problems_path)?;
    let members = data
        .as_obj()
        .ok_or_else(|| "problems.json is not an object".to_string())?;
    let mut keys: Vec<String> = members.iter().map(|(k, _)| k.clone()).collect();
    keys.sort();
    let get = |key: &str| -> Option<&J> { data.get(key) };

    let mut categories: BTreeMap<String, i64> = BTreeMap::new();
    let mut queries: Vec<(String, String)> = Vec::new();
    for key in &keys {
        let entry = get(key).cloned().unwrap_or(J::Null);
        let category = get_str(&entry, "category").unwrap_or("").to_string();
        *categories.entry(category).or_insert(0) += 1;
        let query = get_str(&entry, "query").unwrap_or("").to_string();
        queries.push((key.clone(), query));
    }
    let patterns = Patterns::new()?;
    let all = stats_for(&queries, &patterns);
    let subset = |prefix: &str| -> Vec<(String, String)> {
        queries
            .iter()
            .filter(|(key, _)| key.starts_with(prefix))
            .cloned()
            .collect()
    };
    let arm = subset("arm.");
    let x86 = subset("x86.");
    let common = subset("common.");
    let fc_categories = ["functional_correctness_arm", "functional_correctness_x86"];
    let mut fc_queries: Vec<(String, String)> = Vec::new();
    let mut fc_names: Vec<String> = Vec::new();
    let mut fc_files: Vec<String> = Vec::new();
    for key in &keys {
        let entry = get(key).cloned().unwrap_or(J::Null);
        let category = get_str(&entry, "category").unwrap_or("");
        if fc_categories.contains(&category) {
            let query = get_str(&entry, "query").unwrap_or("").to_string();
            fc_queries.push((key.clone(), query));
            let json = entry.get("json").cloned().unwrap_or(J::Null);
            fc_names.push(get_str(&json, "theorem_name").unwrap_or("").to_string());
            fc_files.push(get_str(&json, "filename").unwrap_or("").to_string());
        }
    }
    fc_names.sort();
    fc_names.dedup();
    fc_files.sort();
    fc_files.dedup();
    let fc_stats = stats_for(&fc_queries, &patterns);
    let fc_obj = match fc_stats {
        J::Obj(mut members) => {
            members.push((
                "unique_theorem_names".to_string(),
                J::int(fc_names.len() as i64),
            ));
            members.push((
                "unique_filenames".to_string(),
                J::int(fc_files.len() as i64),
            ));
            members.push((
                "with_maychange_events_fraction_note".to_string(),
                J::str("event-trace-bearing safety-spec queries, not separate two-run CT theorems"),
            ));
            J::Obj(members)
        }
        other => other,
    };
    let categories_obj = J::obj(
        categories
            .iter()
            .map(|(k, v)| (k.clone(), J::int(*v)))
            .collect::<Vec<_>>(),
    );
    let notes = vec![
        J::str("ensures_word over arm.*+x86.* = 1095 matches the review's provisional count."),
        J::str("functional_correctness categories contain 898 problem queries (463 arm + 435 x86); 830 expose MAYCHANGE [events]."),
        J::str("The review's provisional 11 s1/s2 two-state count matches common.* queries containing token s1 or s2 (11); it is not a count of functional routines with two-run event-trace theorems, which is 0 in this public query metadata."),
        J::str("SOUNDNESS.md A3 states formal constant-time proofs exist for all functions currently used by AWS-LC; that prose is not a count and those separate proofs are not exposed as problems.json queries."),
    ];
    let dataset_sha = fs::read(problems_path)
        .map(|bytes| sha256::hex(&bytes))
        .map_err(|error| format!("cannot read {}: {error}", problems_path.display()))?;
    Ok(J::obj(vec![
        (
            "source",
            J::str("public problems.json metadata only (query/category/json fields); no proof file read"),
        ),
        ("dataset_sha256", J::str(dataset_sha)),
        ("total_problems", J::int(keys.len() as i64)),
        ("categories", categories_obj),
        ("all", all),
        ("arm_prefix", stats_for(&arm, &patterns)),
        ("x86_prefix", stats_for(&x86, &patterns)),
        ("common_prefix", stats_for(&common, &patterns)),
        ("functional_correctness", fc_obj),
        ("notes", J::arr(notes)),
    ]))
}

pub fn render_upstream(report: &J) -> String {
    format!("{}\n", report.dumps_pretty(2, true, true))
}

fn parse_upstream_args(argv: &[String], root: &Path) -> Result<(PathBuf, PathBuf, bool), i32> {
    let mut problems = root.join(".bench/s2n-bignum-bench/problems.json");
    let mut out = root.join("research/experiments/xcii710/upstream-baseline.json");
    let mut check = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg, None),
        };
        let mut take = |i: &mut usize| -> Result<String, i32> {
            if let Some(v) = inline.clone() {
                return Ok(v);
            }
            *i += 1;
            argv.get(*i).cloned().ok_or_else(|| {
                eprintln!("upstream_baseline.py: error: argument {flag}: expected one argument");
                2
            })
        };
        match flag {
            "-h" | "--help" => {
                println!(
                    "usage: upstream_baseline.py [-h] [--problems PROBLEMS] [--out OUT] [--check]"
                );
                return Err(0);
            }
            "--problems" => {
                let value = take(&mut i)?;
                problems = PathBuf::from(value);
            }
            "--out" => {
                let value = take(&mut i)?;
                out = PathBuf::from(value);
            }
            "--check" => check = true,
            other => {
                eprintln!("upstream_baseline.py: error: unrecognized arguments: {other}");
                return Err(2);
            }
        }
        i += 1;
    }
    Ok((problems, out, check))
}

pub fn run_upstream_baseline(argv: &[String]) -> i32 {
    let root = repo_root();
    let (problems, out, check) = match parse_upstream_args(argv, &root) {
        Ok(value) => value,
        Err(code) => return code,
    };
    let report = match measure_upstream(&problems) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let text = render_upstream(&report);
    if check {
        let matches = fs::read_to_string(&out)
            .map(|existing| existing == text)
            .unwrap_or(false);
        if !matches {
            eprintln!("upstream_baseline: {} is stale", out.display());
            return 1;
        }
        println!("upstream_baseline: OK {}", out.display());
        return 0;
    }
    if let Err(error) = fs::write(&out, text.as_bytes()) {
        eprintln!("{error}");
        return 1;
    }
    println!("upstream_baseline: wrote {}", out.display());
    let get_i = |path: &[&str]| -> i64 {
        let mut cur = &report;
        for key in path {
            cur = match cur.get(key) {
                Some(v) => v,
                None => return 0,
            };
        }
        cur.as_i64().unwrap_or(0)
    };
    println!("total_problems {}", get_i(&["total_problems"]));
    println!(
        "arm_x86_ensures {}",
        get_i(&["arm_prefix", "ensures_word"]) + get_i(&["x86_prefix", "ensures_word"])
    );
    println!(
        "functional_correctness {}",
        get_i(&["functional_correctness", "problems"])
    );
    println!(
        "functional_correctness_maychange_events {}",
        get_i(&["functional_correctness", "maychange_events"])
    );
    println!(
        "ensures_and_events_all {}",
        get_i(&["all", "ensures_and_events"])
    );
    println!(
        "common_s1_or_s2 {}",
        get_i(&["common_prefix", "s1_or_s2_token"])
    );
    println!(
        "functional_correctness_both_s1_s2 {}",
        get_i(&["functional_correctness", "both_s1_and_s2_token"])
    );
    0
}

#[allow(dead_code)]
fn _unused_float_repr(value: f64) -> String {
    py_float_repr(value)
}
