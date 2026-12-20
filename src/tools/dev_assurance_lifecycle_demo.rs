//! Native Rust port of `dev/assurance_lifecycle/demo.py` (T11.131.7e).

use crate::tools::dev_assurance_lifecycle_lifecycle as lc;
use lc::Lifecycle;

fn t(second: i64) -> String {
    format!("2026-12-11T00:00:{second:02}Z")
}

fn dg(text: &str) -> String {
    lc::digest_text(text)
}

#[allow(clippy::too_many_arguments)]
fn record(
    statement: &str,
    obj: &str,
    cert: &str,
    semantics: &str,
    checker: &str,
    assumptions: Vec<&str>,
    dependencies: Vec<String>,
    created_at: &str,
) -> Result<lc::J, lc::LifecycleError> {
    lc::make_record(lc::RecordInput {
        statement_digest: dg(statement),
        object_digest: dg(obj),
        certificate_digest: dg(cert),
        semantics: semantics.to_string(),
        checker: checker.to_string(),
        assumptions: assumptions.into_iter().map(str::to_string).collect(),
        defeaters: Vec::new(),
        dependencies,
        declared_status: lc::STATE_CONSTRUCTED.to_string(),
        supersedes: None,
        artifact: None,
        created_at: created_at.to_string(),
        note: String::new(),
    })
}

fn short(record_id: Option<&str>) -> String {
    match record_id {
        None => "-".into(),
        Some(value) => value.chars().take(12).collect(),
    }
}

fn require(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.to_string())
    }
}

fn j_str_list(value: Option<&lc::J>) -> Vec<String> {
    match value {
        Some(lc::J::Arr(items)) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn admit(
    life: &mut Lifecycle,
    body: &lc::J,
    at: &str,
) -> Result<String, String> {
    let record_id = life.register(body).map_err(|e| e.to_string())?;
    life.check(&record_id, &lc::verdict_for(body, "checked"), at)
        .map_err(|e| e.to_string())?;
    life.admit(&record_id, Some(&lc::admission_for(body)), at)
        .map_err(|e| e.to_string())?;
    Ok(record_id)
}

fn run_inner() -> Result<(), String> {
    let mut life = Lifecycle::new();

    let root_body = record(
        "add-correctness",
        "add-machine-code-v1",
        "add-certificate-v1",
        "isa-v1",
        "checker-1",
        vec!["isa-arm-v1"],
        Vec::new(),
        &t(1),
    )
    .map_err(|e| e.to_string())?;
    let root = admit(&mut life, &root_body, &t(2))?;

    let composed_body = record(
        "add-composition",
        "composition-v1",
        "composition-cert-v1",
        "isa-v1",
        "checker-1",
        Vec::new(),
        vec![root.clone()],
        &t(3),
    )
    .map_err(|e| e.to_string())?;
    let composed = admit(&mut life, &composed_body, &t(4))?;

    let control_body = record(
        "independent-property",
        "independent-object",
        "independent-cert",
        "isa-other",
        "checker-other",
        Vec::new(),
        Vec::new(),
        &t(5),
    )
    .map_err(|e| e.to_string())?;
    let control = admit(&mut life, &control_body, &t(6))?;

    require(life.is_valid(&root).map_err(|e| e.to_string())?, "root evidence is not admitted")?;
    require(
        life.is_valid(&composed).map_err(|e| e.to_string())?,
        "composed evidence is not admitted",
    )?;
    require(
        life.is_valid(&control).map_err(|e| e.to_string())?,
        "control evidence is not admitted",
    )?;
    let mut initial_valid = life.valid_records().map_err(|e| e.to_string())?;
    initial_valid.sort();
    let mut expected = vec![root.clone(), composed.clone(), control.clone()];
    expected.sort();
    require(initial_valid == expected, "initial valid set is wrong")?;

    println!("=== admitted evidence ===");
    for row in life.audit_rows().map_err(|e| e.to_string())? {
        let record_id = row.get("record").and_then(lc::J::as_str);
        let state = row.get("state").and_then(lc::J::as_str).unwrap_or("");
        let obligation = row.get("obligation").and_then(lc::J::as_str);
        let object = row.get("object").and_then(lc::J::as_str);
        println!(
            "  {}  state={:<12} obligation={} object={}",
            short(record_id),
            state,
            short(obligation),
            short(object)
        );
    }
    let order: Vec<String> = life
        .topological_order()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|node| !node.starts_with("assumption:"))
        .collect();
    let order_short: Vec<String> = order
        .iter()
        .map(|node| short(Some(node)))
        .collect();
    println!(
        "  topological order (records): [{}]",
        order_short
            .iter()
            .map(|s| format!("'{}'", s))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!();

    let before_seq = life
        .events()
        .last()
        .and_then(|event| event.get("seq"))
        .and_then(lc::J::as_i64)
        .unwrap_or(0);
    let result = life
        .invalidate_change(
            "artifact",
            &dg("add-machine-code-v1"),
            &t(10),
            Some("root machine-code bytes modified"),
            None,
        )
        .map_err(|e| e.to_string())?;
    println!("=== after modifying the root artefact bytes ===");
    let direct = j_str_list(result.get("direct"));
    let transitive = j_str_list(result.get("transitive"));
    let preserved = j_str_list(result.get("preserved"));
    let short_list = |items: &[String]| -> String {
        format!(
            "[{}]",
            items
                .iter()
                .map(|item| format!("'{}'", short(Some(item))))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    println!("  direct invalidation:     {}", short_list(&direct));
    println!("  transitive invalidation: {}", short_list(&transitive));
    println!("  preserved:               {}", short_list(&preserved));
    let affected = j_str_list(result.get("affected"));
    let mut affected_sorted = affected.clone();
    affected_sorted.sort();
    let mut expected_affected = vec![root.clone(), composed.clone()];
    expected_affected.sort();
    require(affected_sorted == expected_affected, "wrong invalidation cone")?;
    require(preserved.contains(&control), "control was not preserved")?;
    require(!life.is_valid(&root).map_err(|e| e.to_string())?, "root is still reported valid")?;
    require(
        !life.is_valid(&composed).map_err(|e| e.to_string())?,
        "composed evidence is still reported valid",
    )?;
    require(
        life.is_valid(&control).map_err(|e| e.to_string())?,
        "unaffected control was invalidated",
    )?;
    let valid = life.valid_records().map_err(|e| e.to_string())?;
    require(!valid.contains(&root), "stale root is in the valid set")?;
    require(!valid.contains(&composed), "stale composed is in the valid set")?;
    let dirty = life.dirty_obligations().map_err(|e| e.to_string())?;
    let mut dirty_sorted = dirty.clone();
    dirty_sorted.sort();
    let mut expected_dirty = vec![dg("add-correctness"), dg("add-composition")];
    expected_dirty.sort();
    require(dirty_sorted == expected_dirty, "wrong dirty obligation set")?;
    require(
        !dirty.contains(&dg("independent-property")),
        "unaffected obligation was dirtied",
    )?;
    let stale = life.stale_records().map_err(|e| e.to_string())?;
    let mut expected_stale = vec![root.clone(), composed.clone()];
    expected_stale.sort();
    require(stale == expected_stale, "wrong stale set")?;
    let root_why = life.why(&root).map_err(|e| e.to_string())?;
    require(
        root_why
            .first()
            .and_then(|r| r.get("cause"))
            .and_then(lc::J::as_str)
            == Some(lc::CAUSE_MODIFIED_BYTES),
        "root cause is wrong",
    )?;
    let composed_why = life.why(&composed).map_err(|e| e.to_string())?;
    require(
        composed_why
            .first()
            .and_then(|r| r.get("cause"))
            .and_then(lc::J::as_str)
            == Some(lc::CAUSE_TRANSITIVE_INVALIDATION),
        "composed cause is wrong",
    )?;

    println!("  audit reasons:");
    for record_id in [&root, &composed] {
        for reason in life.why(record_id).map_err(|e| e.to_string())? {
            let seq = reason.get("seq").and_then(lc::J::as_i64).unwrap_or(0);
            let kind = reason.get("kind").and_then(lc::J::as_str).unwrap_or("");
            let cause = reason
                .get("cause")
                .map(lc::J::py_str)
                .unwrap_or_else(|| "None".into());
            let text = reason.get("reason").and_then(lc::J::as_str).unwrap_or("");
            println!(
                "    {} seq={} kind={} cause={} reason={}",
                short(Some(record_id)),
                seq,
                kind,
                cause,
                crate::tools::gov_util::py_repr(text)
            );
        }
    }

    let mut stale_refused = false;
    match life.admit(&root, Some(&lc::admission_for(&root_body)), &t(11)) {
        Err(error) => {
            stale_refused = error.cause == lc::CAUSE_STALE_EVIDENCE;
            println!(
                "  old evidence re-admission refused: {} ({})",
                error.code, error.cause
            );
        }
        Ok(_) => {}
    }
    require(stale_refused, "old evidence was not refused as stale")?;
    require(
        !life.is_valid(&root).map_err(|e| e.to_string())?,
        "old evidence became valid after refusal",
    )?;
    println!();

    let new_root_body = record(
        "add-correctness",
        "add-machine-code-v2",
        "add-certificate-v2",
        "isa-v1",
        "checker-1",
        vec!["isa-arm-v1"],
        Vec::new(),
        &t(12),
    )
    .map_err(|e| e.to_string())?;
    let new_root = admit(&mut life, &new_root_body, &t(13))?;
    require(new_root != root, "restoration reused the old record id")?;
    require(
        life.is_valid(&new_root).map_err(|e| e.to_string())?,
        "new root evidence is not admitted",
    )?;
    require(
        !life.is_valid(&root).map_err(|e| e.to_string())?,
        "old root became valid again",
    )?;
    require(
        life.restored_obligations()
            .map_err(|e| e.to_string())?
            .contains(&dg("add-correctness")),
        "root not restored",
    )?;
    require(
        life.dirty_obligations()
            .map_err(|e| e.to_string())?
            .contains(&dg("add-composition")),
        "composed obligation was restored without new evidence",
    )?;
    require(
        !life.is_valid(&composed).map_err(|e| e.to_string())?,
        "composed evidence is valid without re-admission",
    )?;
    require(
        life.is_valid(&control).map_err(|e| e.to_string())?,
        "control was not preserved",
    )?;

    println!("=== restored the root obligation with newly admitted evidence ===");
    let root_state = life.state(&root).map_err(|e| e.to_string())?;
    println!(
        "  new root record: {}  old root: {} state={}",
        short(Some(&new_root)),
        short(Some(&root)),
        root_state
    );
    let restored: Vec<String> = life
        .restored_obligations()
        .map_err(|e| e.to_string())?
        .iter()
        .map(|o| short(Some(o)))
        .collect();
    let still_dirty: Vec<String> = life
        .dirty_obligations()
        .map_err(|e| e.to_string())?
        .iter()
        .map(|o| short(Some(o)))
        .collect();
    println!(
        "  restored obligations: [{}]",
        restored
            .iter()
            .map(|s| format!("'{}'", s))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "  still dirty:          [{}]",
        still_dirty
            .iter()
            .map(|s| format!("'{}'", s))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!();

    let new_composed_body = record(
        "add-composition",
        "composition-v2",
        "composition-cert-v2",
        "isa-v1",
        "checker-1",
        Vec::new(),
        vec![new_root.clone()],
        &t(14),
    )
    .map_err(|e| e.to_string())?;
    let new_composed = admit(&mut life, &new_composed_body, &t(15))?;
    require(
        life.is_valid(&new_composed).map_err(|e| e.to_string())?,
        "new composed evidence is not admitted",
    )?;
    require(
        !life.is_valid(&composed).map_err(|e| e.to_string())?,
        "old composed evidence became valid again",
    )?;
    require(
        life.restored_obligations()
            .map_err(|e| e.to_string())?
            .contains(&dg("add-composition")),
        "composed obligation not restored",
    )?;
    require(
        life.is_valid(&control).map_err(|e| e.to_string())?,
        "control was not preserved",
    )?;
    let valid_all: Vec<String> = life.valid_records().map_err(|e| e.to_string())?;
    for rid in [&new_root, &new_composed, &control] {
        require(valid_all.contains(rid), "restored set is incomplete")?;
    }
    for rid in [&root, &composed] {
        require(!valid_all.contains(rid), "a stale record is reported valid")?;
    }
    println!("=== restored the composed obligation with newly admitted evidence ===");
    let composed_state = life.state(&composed).map_err(|e| e.to_string())?;
    println!(
        "  new composed record: {}  old composed: {} state={}",
        short(Some(&new_composed)),
        short(Some(&composed)),
        composed_state
    );
    let valid_short: Vec<String> = life
        .valid_records()
        .map_err(|e| e.to_string())?
        .iter()
        .map(|r| short(Some(r)))
        .collect();
    let dirty_short: Vec<String> = life
        .dirty_obligations()
        .map_err(|e| e.to_string())?
        .iter()
        .map(|r| short(Some(r)))
        .collect();
    println!(
        "  valid set: [{}]",
        valid_short
            .iter()
            .map(|s| format!("'{}'", s))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "  dirty obligations: [{}]",
        dirty_short
            .iter()
            .map(|s| format!("'{}'", s))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!();

    let earlier = life.replay(Some(before_seq)).map_err(|e| e.to_string())?;
    let current = life.snapshot(None).map_err(|e| e.to_string())?;
    println!("=== audit reconstruction ===");
    println!(
        "  at seq {}: root={} composed={} control={}",
        before_seq,
        earlier.state(&root).map_err(|e| e.to_string())?,
        earlier.state(&composed).map_err(|e| e.to_string())?,
        earlier.state(&control).map_err(|e| e.to_string())?
    );
    println!(
        "  now:          root={} composed={} control={}",
        current.state(&root).map_err(|e| e.to_string())?,
        current.state(&composed).map_err(|e| e.to_string())?,
        current.state(&control).map_err(|e| e.to_string())?
    );
    require(
        earlier.state(&root).map_err(|e| e.to_string())? == lc::STATE_ADMITTED,
        "historical root state wrong",
    )?;
    require(
        current.state(&root).map_err(|e| e.to_string())? == lc::STATE_INVALIDATED,
        "current root state wrong",
    )?;
    require(
        current.state(&control).map_err(|e| e.to_string())? == lc::STATE_ADMITTED,
        "control state changed",
    )?;
    require(
        earlier.state(&composed).map_err(|e| e.to_string())? == lc::STATE_ADMITTED,
        "historical composed state wrong",
    )?;
    require(
        current.state(&composed).map_err(|e| e.to_string())? == lc::STATE_INVALIDATED,
        "current composed state wrong",
    )?;

    println!("  event trail:");
    for event in life.events() {
        let seq = event.get("seq").and_then(lc::J::as_i64).unwrap_or(0);
        let kind = event.get("kind").and_then(lc::J::as_str).unwrap_or("");
        let record = short(event.get("record").and_then(lc::J::as_str));
        let cause = match event.get("cause") {
            Some(lc::J::Null) | None => "None".to_string(),
            Some(value) => value.py_str(),
        };
        let mut reason = event
            .get("reason")
            .and_then(lc::J::as_str)
            .unwrap_or("")
            .to_string();
        if reason.chars().count() > 64 {
            reason = format!("{}...", reason.chars().take(61).collect::<String>());
        }
        println!(
            "    seq={:>2} kind={:<10} record={} cause={:<24} {}",
            seq, kind, record, cause, reason
        );
    }

    for record_id in life.stale_records().map_err(|e| e.to_string())? {
        require(
            !life
                .valid_records()
                .map_err(|e| e.to_string())?
                .contains(&record_id),
            "stale evidence is reported as currently valid",
        )?;
    }
    require(
        life.why(&root)
            .map_err(|e| e.to_string())?
            .first()
            .and_then(|r| r.get("cause"))
            .and_then(lc::J::as_str)
            == Some("modified-bytes"),
        "the audit trail lost the root's invalidation cause",
    )?;
    let rows = life.audit_rows().map_err(|e| e.to_string())?;
    for row in rows {
        let record = row.get("record").and_then(lc::J::as_str).unwrap_or("");
        let state = row.get("state").and_then(lc::J::as_str).unwrap_or("");
        if record == root || record == composed {
            require(state != lc::STATE_ADMITTED, "an old record is still admitted")?;
        }
    }
    println!();
    println!("DEMO OK");
    Ok(())
}

pub fn run() -> i32 {
    match run_inner() {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("INVARIANT VIOLATED: {message}");
            1
        }
    }
}
