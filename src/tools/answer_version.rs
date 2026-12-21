//! Native port of `tools/answer_version.py` (T11.131.6).
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::measurement_util::PValue;
use crate::tools::sha256;

pub const ACCEPTED_MASK: &str = "1,2,3";
pub const VERDICT_MARK: &str = "===VERDICT===";

fn refusal(message: &str) -> i32 {
    eprintln!("answer_version: REFUSED: {message}");
    2
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn py_str(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => "None".to_string(),
        Some(Json::Str(text)) => text.clone(),
        Some(Json::Bool(true)) => "True".to_string(),
        Some(Json::Bool(false)) => "False".to_string(),
        Some(Json::Int(n)) => n.to_string(),
        Some(Json::UInt(n)) => n.to_string(),
        Some(Json::Num(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(Json::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|item| py_repr_json(item))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(Json::Obj(map)) => format!(
            "{{{}}}",
            map.iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), py_repr_json(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn py_repr_json(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(true) => "True".to_string(),
        Json::Bool(false) => "False".to_string(),
        Json::Str(text) => gov_util::py_repr(text),
        _ => py_str(Some(value)),
    }
}

fn text_opt(value: Option<&Json>) -> Option<String> {
    value.map(|v| py_str(Some(v)))
}

fn mask_opt(value: Option<&Json>) -> Option<String> {
    match value {
        None | Some(Json::Null) => None,
        Some(Json::Arr(items)) => Some(
            items
                .iter()
                .map(|item| py_str(Some(item)))
                .collect::<Vec<_>>()
                .join(","),
        ),
        Some(other) => Some(py_str(Some(other))),
    }
}

pub fn parse_verdict(text: &str) -> Option<Json> {
    let lines: Vec<String> = text
        .lines()
        .map(|ln| ln.trim().to_string())
        .filter(|ln| ln.contains(VERDICT_MARK))
        .collect();
    if lines.is_empty() {
        return None;
    }
    if lines.len() != 1 {
        return Some(Json::object([
            ("_error", Json::Str("multiple-verdict-lines".to_string())),
            ("_count", Json::Int(lines.len() as i64)),
        ]));
    }
    let raw = &lines[0];
    let body = raw.split_once(VERDICT_MARK).map(|(_, b)| b).unwrap_or("");
    let mut pairs: BTreeMap<String, String> = BTreeMap::new();
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_ascii_alphanumeric() || chars[i] == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            if i < chars.len() && chars[i] == '=' {
                let key: String = chars[start..i].iter().collect();
                i += 1;
                let value_start = i;
                while i < chars.len() && !chars[i].is_whitespace() {
                    i += 1;
                }
                let value: String = chars[value_start..i].iter().collect();
                if pairs.contains_key(&key) {
                    return Some(Json::object([
                        ("_error", Json::Str("duplicate-verdict-field".to_string())),
                        ("_field", Json::Str(key)),
                    ]));
                }
                pairs.insert(key, value);
            }
        } else {
            i += 1;
        }
    }
    let answer = pairs
        .get("answer_sha256")
        .filter(|v| !v.is_empty())
        .or_else(|| pairs.get("answer_fed_sha256"));
    let conclusion = pairs
        .get("conclusion_sha256")
        .filter(|v| !v.is_empty())
        .or_else(|| pairs.get("conclusion"));
    let opt = |value: Option<&String>| value.map(|v| Json::Str(v.clone())).unwrap_or(Json::Null);
    Some(Json::object([
        ("status", opt(pairs.get("status"))),
        ("theorem", opt(pairs.get("theorem"))),
        ("object_sha256", opt(pairs.get("object_sha256"))),
        ("answer_sha256", opt(answer)),
        ("conclusion_sha256", opt(conclusion)),
        ("hyp", opt(pairs.get("hyp"))),
        ("frees", opt(pairs.get("frees"))),
        ("axiom_mask", opt(pairs.get("axiom_mask"))),
        ("raw", Json::Str(raw.clone())),
    ]))
}

fn first_field(node: &Json, doc: &Json, names: &[&str]) -> Option<Json> {
    for name in names {
        if let Some(value) = node.get(name) {
            if !value.is_null() {
                return Some(value.clone());
            }
        }
        if !std::ptr::eq(node, doc) {
            if let Some(value) = doc.get(name) {
                if !value.is_null() {
                    return Some(value.clone());
                }
            }
        }
    }
    None
}

pub fn parse_adjudication_record(path: &Path) -> Result<Json, String> {
    let bytes = fs::read(path).map_err(|error| format!("{error}"))?;
    let text = String::from_utf8(bytes).map_err(|error| format!("{error}"))?;
    let doc = match json::parse_exact(text.as_bytes()) {
        Ok(doc) => doc,
        Err(error) => {
            if let Some(rest) = error.strip_prefix("duplicate object key ") {
                let key = rest.trim_matches('"');
                return Err(format!("duplicate JSON key '{key}'"));
            }
            return Err(error);
        }
    };
    let mut node = &doc;
    for key in ["adjudication", "verdict", "record"] {
        if let Some(inner) = doc.get(key) {
            if matches!(inner, Json::Obj(_)) {
                node = inner;
                break;
            }
        }
    }
    let raw = PValue::from_json(&doc).dumps_pretty(1, true, true);
    let text_or_null = |names: &[&str]| match first_field(node, &doc, names) {
        Some(value) => Json::Str(py_str(Some(&value))),
        None => Json::Null,
    };
    let mask_or_null = match first_field(node, &doc, &["axiom_mask"]) {
        Some(value) => match mask_opt(Some(&value)) {
            Some(text) => Json::Str(text),
            None => Json::Null,
        },
        None => Json::Null,
    };
    Ok(Json::object([
        (
            "status",
            text_or_null(&["status", "kernel_status", "conclusion_status"]),
        ),
        ("theorem", text_or_null(&["theorem", "theorem_name"])),
        (
            "object_sha256",
            text_or_null(&["object_sha256", "verdict_object_sha256"]),
        ),
        (
            "answer_sha256",
            text_or_null(&["answer_sha256", "answer_fed_sha256", "new_answer_sha256"]),
        ),
        (
            "conclusion_sha256",
            text_or_null(&["conclusion_sha256", "conclusion"]),
        ),
        ("hyp", text_or_null(&["hyp"])),
        ("frees", text_or_null(&["frees"])),
        ("axiom_mask", mask_or_null),
        ("raw", Json::Str(raw)),
    ]))
}

fn manifest_experiment_id(doc: &Json) -> Option<String> {
    match doc.get("experiment_id") {
        Some(Json::Str(text)) if !text.is_empty() => Some(text.clone()),
        _ => None,
    }
}

pub fn variants_checked(doc: &Json, expected: &str) -> (usize, usize, Vec<String>) {
    let rows_value = doc
        .get("variants")
        .filter(|v| match v {
            Json::Arr(items) => !items.is_empty(),
            Json::Bool(b) => *b,
            Json::Str(s) => !s.is_empty(),
            _ => true,
        })
        .or_else(|| doc.get("entries"));
    let rows: Vec<&Json> = match rows_value {
        Some(Json::Arr(items)) => items.iter().collect(),
        _ => Vec::new(),
    };
    let mut problems = Vec::new();
    let mut checked = 0usize;
    for row in &rows {
        let operator = py_str(row.get("operator"));
        let index = py_str(row.get("index"));
        let label = format!("{operator}/{index}");
        if row.get_str("experiment_id") != Some(expected) {
            problems.push(format!("{label}: population identity mismatch"));
            continue;
        }
        if row.get_str("kernel_status") != Some("checked") {
            problems.push(format!("{label}: {}", py_str(row.get("kernel_status"))));
            continue;
        }
        let eq_key = |value: Option<&Json>| -> Option<String> {
            match value {
                None | Some(Json::Null) => None,
                Some(other) => Some(json::encode(other)),
            }
        };
        let ok = text_opt(row.get("hyp")).as_deref() == Some("0")
            && text_opt(row.get("frees")).as_deref() == Some("0")
            && mask_opt(row.get("axiom_mask")).as_deref() == Some(ACCEPTED_MASK)
            && eq_key(row.get("verdict_object_sha256")) == eq_key(row.get("object_sha256"));
        if !ok {
            problems.push(format!("{label}: verdict not bound to object"));
            continue;
        }
        checked += 1;
    }
    (checked, rows.len(), problems)
}

struct Args {
    task: String,
    old_digest: String,
    old_certificate: PathBuf,
    new_answer: PathBuf,
    expected_object: String,
    experiment_id: String,
    transcript: Option<PathBuf>,
    adjudication_record: Option<PathBuf>,
    variants: PathBuf,
    out: PathBuf,
    dry_run: bool,
}

fn parse_args(argv: &[String]) -> Result<Args, i32> {
    let mut task = None;
    let mut old_digest = None;
    let mut old_certificate = None;
    let mut new_answer = None;
    let mut expected_object = None;
    let mut experiment_id = None;
    let mut transcript = None;
    let mut adjudication_record = None;
    let mut variants = None;
    let mut out = PathBuf::from("research/axis-a/answer-versions.json");
    let mut dry_run = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        let needs_value = matches!(
            arg,
            "--task"
                | "--old-digest"
                | "--old-certificate"
                | "--new-answer"
                | "--expected-object"
                | "--experiment-id"
                | "--transcript"
                | "--adjudication-record"
                | "--variants"
                | "--out"
        );
        if needs_value {
            if i + 1 >= argv.len() {
                eprintln!("answer_version: error: argument {arg}: expected one argument");
                return Err(2);
            }
            let value = argv[i + 1].clone();
            i += 2;
            match arg {
                "--task" => task = Some(value),
                "--old-digest" => old_digest = Some(value),
                "--old-certificate" => old_certificate = Some(PathBuf::from(value)),
                "--new-answer" => new_answer = Some(PathBuf::from(value)),
                "--expected-object" => expected_object = Some(value),
                "--experiment-id" => experiment_id = Some(value),
                "--transcript" => transcript = Some(PathBuf::from(value)),
                "--adjudication-record" => adjudication_record = Some(PathBuf::from(value)),
                "--variants" => variants = Some(PathBuf::from(value)),
                "--out" => out = PathBuf::from(value),
                _ => unreachable!(),
            }
            continue;
        }
        if let Some(value) = arg.strip_prefix("--task=") {
            task = Some(value.to_string());
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--old-digest=") {
            old_digest = Some(value.to_string());
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--old-certificate=") {
            old_certificate = Some(PathBuf::from(value));
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--new-answer=") {
            new_answer = Some(PathBuf::from(value));
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--expected-object=") {
            expected_object = Some(value.to_string());
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--experiment-id=") {
            experiment_id = Some(value.to_string());
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--transcript=") {
            transcript = Some(PathBuf::from(value));
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--adjudication-record=") {
            adjudication_record = Some(PathBuf::from(value));
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--variants=") {
            variants = Some(PathBuf::from(value));
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--out=") {
            out = PathBuf::from(value);
            i += 1;
        } else if arg == "--dry-run" {
            dry_run = true;
            i += 1;
        } else {
            eprintln!("answer_version: error: unrecognized arguments: {arg}");
            return Err(2);
        }
    }
    let required = [
        ("--task", task.is_some()),
        ("--old-digest", old_digest.is_some()),
        ("--old-certificate", old_certificate.is_some()),
        ("--new-answer", new_answer.is_some()),
        ("--expected-object", expected_object.is_some()),
        ("--experiment-id", experiment_id.is_some()),
        ("--variants", variants.is_some()),
    ];
    let missing: Vec<&str> = required
        .iter()
        .filter(|(_, present)| !present)
        .map(|(name, _)| *name)
        .collect();
    if !missing.is_empty() {
        eprintln!(
            "answer_version: error: the following arguments are required: {}",
            missing.join(", ")
        );
        return Err(2);
    }
    Ok(Args {
        task: task.unwrap(),
        old_digest: old_digest.unwrap(),
        old_certificate: old_certificate.unwrap(),
        new_answer: new_answer.unwrap(),
        expected_object: expected_object.unwrap(),
        experiment_id: experiment_id.unwrap(),
        transcript,
        adjudication_record,
        variants: variants.unwrap(),
        out,
        dry_run,
    })
}

fn field_text(value: &Json, key: &str) -> Option<String> {
    value.get(key).and_then(|v| {
        if v.is_null() {
            None
        } else {
            Some(py_str(Some(v)))
        }
    })
}

fn field_repr(value: &Json, key: &str) -> String {
    match value.get(key) {
        None | Some(Json::Null) => "None".to_string(),
        Some(Json::Str(text)) => gov_util::py_repr(text),
        Some(other) => py_repr_json(other),
    }
}

fn evidence_pvalue(evidence: &Json) -> PValue {
    let mut members = Vec::new();
    for key in [
        "status",
        "theorem",
        "object_sha256",
        "answer_sha256",
        "conclusion_sha256",
        "hyp",
        "frees",
        "axiom_mask",
        "raw",
        "_error",
        "_count",
        "_field",
    ] {
        if let Some(value) = evidence.get(key) {
            members.push((key.to_string(), PValue::from_json(value)));
        }
    }
    PValue::Obj(members)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let args = match parse_args(argv) {
        Ok(args) => args,
        Err(code) => return code,
    };
    if !is_hex64(&args.old_digest) {
        return refusal("--old-digest is not a 64-character lowercase hex digest");
    }
    if !is_hex64(&args.expected_object) {
        return refusal("--expected-object is not a 64-character lowercase hex digest");
    }
    if !args.old_certificate.is_file() {
        return refusal(&format!(
            "old certificate is missing: {}",
            args.old_certificate.display()
        ));
    }
    let old_cert_digest = match sha256_file(&args.old_certificate) {
        Ok(digest) => digest,
        Err(error) => return refusal(&error),
    };
    if old_cert_digest != args.old_digest {
        return refusal(&format!(
            "old certificate digest {old_cert_digest} does not match --old-digest"
        ));
    }
    if !args.new_answer.is_file() {
        return refusal(&format!(
            "new answer is missing: {}",
            args.new_answer.display()
        ));
    }
    if !args.variants.is_file() {
        return refusal(&format!(
            "variants manifest is missing: {}",
            args.variants.display()
        ));
    }
    if args.adjudication_record.is_none() && args.transcript.is_none() {
        return refusal("no adjudication evidence: supply --adjudication-record or --transcript");
    }
    if let Some(path) = &args.adjudication_record {
        if !path.is_file() {
            return refusal(&format!(
                "adjudication record is missing: {}",
                path.display()
            ));
        }
    }
    if let Some(path) = &args.transcript {
        if !path.is_file() {
            return refusal(&format!("transcript is missing: {}", path.display()));
        }
    }
    let new_digest = match sha256_file(&args.new_answer) {
        Ok(digest) => digest,
        Err(error) => return refusal(&error),
    };
    if new_digest == args.old_digest {
        return refusal("the new answer is byte-identical to the old one; nothing to version");
    }
    let manifest = match fs::read(&args.variants)
        .map_err(|error| error.to_string())
        .and_then(|bytes| {
            String::from_utf8(bytes)
                .map_err(|error| error.to_string())
                .and_then(|text| json::parse_exact(text.as_bytes()))
        }) {
        Ok(doc) => doc,
        Err(error) => {
            return refusal(&format!(
                "variants manifest is unreadable or ambiguous: {error}"
            ))
        }
    };
    if !matches!(manifest, Json::Obj(_)) {
        return refusal("the variants manifest is not a JSON object");
    }
    let manifest_id = match manifest_experiment_id(&manifest) {
        Some(id) => id,
        None => {
            return refusal(
                "the variants manifest has no experiment_id (population identity missing)",
            )
        }
    };
    if args.experiment_id != manifest_id {
        return refusal(&format!(
            "--experiment-id {} does not match manifest experiment_id {}",
            args.experiment_id, manifest_id
        ));
    }
    let (evidence, source) = if let Some(path) = &args.adjudication_record {
        match parse_adjudication_record(path) {
            Ok(value) => (value, "adjudication-record"),
            Err(error) => {
                return refusal(&format!(
                    "adjudication record is unreadable or ambiguous: {error}"
                ))
            }
        }
    } else {
        let path = args.transcript.as_ref().unwrap();
        let text = match fs::read(path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(error) => {
                return refusal(&format!("transcript is unreadable: {error}"));
            }
        };
        let evidence = match parse_verdict(&text) {
            Some(value) => value,
            None => return refusal("the transcript carries no ===VERDICT=== line"),
        };
        if evidence.get_str("_error") == Some("multiple-verdict-lines") {
            return refusal(&format!(
                "the transcript carries {} ===VERDICT=== lines (multiple-verdict-lines); a single unambiguous verdict is required",
                evidence.get_i64("_count").unwrap_or(0)
            ));
        }
        if evidence.get_str("_error") == Some("duplicate-verdict-field") {
            return refusal(&format!(
                "the verdict line repeats field {} (duplicate-verdict-field)",
                gov_util::py_repr(evidence.get_str("_field").unwrap_or(""))
            ));
        }
        (evidence, "transcript")
    };
    if field_text(&evidence, "answer_sha256").is_none() {
        if source == "transcript" {
            return refusal(
                "the transcript has no answer digest; supply --adjudication-record produced by the adjudicator",
            );
        }
        return refusal("the adjudication record has no answer digest");
    }
    let expected_theorem = args.task.rsplit('.').next().unwrap_or("");
    if field_text(&evidence, "theorem").as_deref() != Some(expected_theorem) {
        return refusal(&format!(
            "theorem {} does not match task component {}",
            field_repr(&evidence, "theorem"),
            gov_util::py_repr(expected_theorem)
        ));
    }
    if field_text(&evidence, "object_sha256").as_deref() != Some(args.expected_object.as_str()) {
        return refusal(&format!(
            "object {} does not match --expected-object {}",
            field_repr(&evidence, "object_sha256"),
            gov_util::py_repr(&args.expected_object)
        ));
    }
    if field_text(&evidence, "answer_sha256").as_deref() != Some(new_digest.as_str()) {
        return refusal("answer digest does not match sha256(--new-answer)");
    }
    if field_text(&evidence, "conclusion_sha256").is_none() {
        return refusal("adjudication evidence has no conclusion_sha256");
    }
    if field_text(&evidence, "status").as_deref() != Some("checked") {
        return refusal(&format!(
            "kernel status is {}, not 'checked'",
            field_repr(&evidence, "status")
        ));
    }
    let got_tuple = (
        field_text(&evidence, "hyp"),
        field_text(&evidence, "frees"),
        field_text(&evidence, "axiom_mask"),
    );
    if got_tuple
        != (
            Some("0".into()),
            Some("0".into()),
            Some(ACCEPTED_MASK.into()),
        )
    {
        return refusal(&format!(
            "verdict is not hyp=0 frees=0 axiom_mask=1,2,3 (got hyp={} frees={} mask={})",
            field_text(&evidence, "hyp").unwrap_or_else(|| "None".into()),
            field_text(&evidence, "frees").unwrap_or_else(|| "None".into()),
            field_text(&evidence, "axiom_mask").unwrap_or_else(|| "None".into())
        ));
    }
    let (checked, total, problems) = variants_checked(&manifest, &manifest_id);
    if !problems.is_empty() {
        let shown = problems
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join("; ");
        return refusal(&format!(
            "{} development variants are not individually checked: {shown}",
            problems.len()
        ));
    }
    if total == 0 {
        return refusal("the variant manifest has no rows");
    }
    let mut registry = if args.out.exists() {
        match fs::read(&args.out)
            .map_err(|error| error.to_string())
            .and_then(|bytes| json::parse_exact(&bytes))
        {
            Ok(doc) => doc,
            Err(error) => {
                eprintln!("answer_version: {error}");
                return 1;
            }
        }
    } else {
        Json::object([
            (
                "schema",
                Json::Str("tekmerion.answer-versions/1".to_string()),
            ),
            ("versions", Json::Arr(Vec::new())),
        ])
    };
    if !matches!(registry, Json::Obj(_)) {
        eprintln!("answer_version: registry is not a JSON object");
        return 1;
    }
    if registry.get("versions").is_none() {
        if let Json::Obj(map) = &mut registry {
            map.insert("versions".to_string(), Json::Arr(Vec::new()));
        }
    }
    let versions: Vec<Json> = registry
        .get("versions")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    for row in &versions {
        let same = field_text(row, "task").as_deref() == Some(args.task.as_str())
            && field_text(row, "supersedes").as_deref() == Some(args.old_digest.as_str())
            && field_text(row, "certificate").as_deref() == Some(new_digest.as_str());
        if same {
            return refusal("this exact version is already recorded");
        }
    }
    let max_version: i64 = versions
        .iter()
        .filter(|row| field_text(row, "task").as_deref() == Some(args.task.as_str()))
        .map(|row| row.get_i64("version").unwrap_or(0))
        .max()
        .unwrap_or(0);
    let number = 1 + max_version;
    let transcript_sha = match &args.transcript {
        Some(path) => Some(sha256_file(path).unwrap_or_default()),
        None => None,
    };
    let adjudication_sha = match &args.adjudication_record {
        Some(path) => Some(sha256_file(path).unwrap_or_default()),
        None => None,
    };
    let record_pv = PValue::Obj(vec![
        ("task".into(), PValue::str(args.task.clone())),
        ("version".into(), PValue::int(number)),
        ("supersedes".into(), PValue::str(args.old_digest.clone())),
        ("certificate".into(), PValue::str(new_digest.clone())),
        (
            "bytes".into(),
            PValue::int(fs::metadata(&args.new_answer).map(|m| m.len() as i64).unwrap_or(0)),
        ),
        (
            "expected_object_sha256".into(),
            PValue::str(args.expected_object.clone()),
        ),
        ("experiment_id".into(), PValue::str(manifest_id.clone())),
        (
            "old_certificate_sha256".into(),
            PValue::str(old_cert_digest.clone()),
        ),
        ("evidence_source".into(), PValue::str(source)),
        ("verdict".into(), evidence_pvalue(&evidence)),
        ("variants_checked".into(), PValue::int(checked as i64)),
        ("variants_total".into(), PValue::int(total as i64)),
        (
            "transcript_sha256".into(),
            transcript_sha
                .as_ref()
                .map(|s| PValue::str(s.clone()))
                .unwrap_or(PValue::Null),
        ),
        (
            "adjudication_record_sha256".into(),
            adjudication_sha
                .as_ref()
                .map(|s| PValue::str(s.clone()))
                .unwrap_or(PValue::Null),
        ),
        (
            "claim".into(),
            PValue::str(format!("{}:certificate-v{number}", args.task)),
        ),
        (
            "admission".into(),
            PValue::str(
                "recorded evidence only; this record does not confer admission and must still pass the observation/adjudication path",
            ),
        ),
    ]);
    println!("{}", record_pv.dumps_pretty(1, false, true));
    if args.dry_run {
        println!("answer_version: DRY RUN — nothing written");
        return 0;
    }
    if let Json::Obj(map) = &mut registry {
        if let Some(Json::Arr(items)) = map.get_mut("versions") {
            items.push(record_pv.to_json());
        }
    }
    if let Some(parent) = args.out.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(error) = fs::create_dir_all(parent) {
                eprintln!("answer_version: {error}");
                return 1;
            }
        }
    }
    let text = format!(
        "{}\n",
        PValue::from_json(&registry).dumps_pretty(2, true, true)
    );
    if let Err(error) = fs::write(&args.out, text) {
        eprintln!("answer_version: {error}");
        return 1;
    }
    println!("answer_version: wrote {}", args.out.display());
    0
}
