//! Native Rust port of `dev/dsfb_discovery/demo.py` (T11.131.7e).

use crate::tools::dev_dsfb_discovery_discovery as dsfb;
use dsfb::{Coverage, Failure, Rule};

fn pct(coverage: &Coverage) -> String {
    format!(
        "{}/{} ({:.1}%)",
        coverage.covered,
        coverage.failures,
        coverage.ratio() * 100.0
    )
}

fn indices(indices: &[i64]) -> String {
    if indices.is_empty() {
        "-".to_string()
    } else {
        indices
            .iter()
            .map(|index| format!("{index:03}"))
            .collect::<Vec<_>>()
            .join(",")
    }
}

fn rules_map() -> std::collections::BTreeMap<String, Rule> {
    dsfb::rule_library()
        .into_iter()
        .map(|rule| (rule.name.clone(), rule))
        .collect()
}

fn run_inner() -> Result<i32, String> {
    let repo_root = dsfb::default_repo_root_pub();
    let trace = dsfb::discover(&repo_root).map_err(|error| error.0)?;
    let rules = rules_map();
    println!("DSFB discovery prototype (T11.89.20) - DEVELOPMENT ONLY");
    println!("Specification-level replay over a known variant population.");
    println!(
        "Mechanisms were implemented by guided engineering; no proof/kernel verdict is claimed."
    );
    println!();
    println!("== 1. Failure store: R0-R4 classification (10 events) ==");
    for failure in &trace.store_failures {
        println!(
            "  {} {:<14} {:<20} {}",
            failure.r_level,
            failure.level_name(),
            failure.key,
            failure.reason
        );
    }
    let counts = trace
        .level_counts
        .iter()
        .map(|(level, count)| format!("{level}={count}"))
        .collect::<Vec<_>>()
        .join(" ");
    println!("  counts: {counts}");
    println!();
    println!("== 2. Recorded failure: lea / two-operand (R2) ==");
    let recorded = &trace.recorded_failure;
    println!("  source:   {}", recorded.source);
    println!(
        "  variant:  substitution index {:03} ({})",
        recorded.index.unwrap_or(0),
        recorded.split
    );
    println!("  R0 obligation      : the substituted address must reconstruct the lea pointer");
    println!("  R1 structural      : (not the residual; the loop pair resolves)");
    println!("  R2 derivation      : <- recorded residual");
    println!("                       {}", recorded.detail);
    println!("  R3 representation  : (not reached at this stage)");
    println!("  R4 capability      : (not reached at this stage)");
    println!("  higher-order residual:");
    println!("    {}", trace.higher_order_residual);
    println!();
    println!("== 3. Candidate reusable mechanism and certification obligation ==");
    for (position, name) in trace.selection.selected.iter().enumerate() {
        let rule = rules
            .get(name)
            .ok_or_else(|| format!("missing rule {name}"))?;
        let certificate = trace
            .certificates
            .get(position)
            .ok_or_else(|| format!("missing certificate {position}"))?;
        let role = if trace.selection.addressing.contains(name) {
            "addressing rule"
        } else {
            "prerequisite"
        };
        println!("  {role}: {} ({})", rule.name, rule.r_level);
        println!("    predicate: {}", rule.predicate_doc);
        for obligation in &rule.obligations {
            println!("    obligation: {obligation}");
        }
        println!(
            "    certificate: {} ({}): {}",
            certificate.id, certificate.kind, certificate.statement
        );
        for evidence in &rule.evidence {
            println!("    evidence receipt (existence-checked, not read): {evidence}");
        }
    }
    println!();
    println!("== 4. Split (substitution variants) ==");
    let split_counts: std::collections::BTreeMap<String, i64> =
        trace.split_counts.iter().cloned().collect();
    println!("  even index -> development; odd index -> held out");
    println!(
        "  development variants: {}; held-out variants: {}",
        split_counts["development_variants"], split_counts["heldout_variants"]
    );
    println!(
        "  development failures (lea-substituted): {}",
        split_counts["development_failures"]
    );
    println!("  held-out failures: {}", split_counts["heldout_failures"]);
    println!(
        "  xor-only non-failures: {}",
        split_counts["xor_only_non_failures"]
    );
    println!();
    println!("== 5. Development coverage (selector input) ==");
    println!("  covered {}", pct(&trace.development));
    println!("  indices: {}", indices(&trace.development.covered_indices));
    println!();
    println!("== 6. Held-out coverage (evaluated after selection) ==");
    println!("  covered {}", pct(&trace.heldout));
    println!("  indices: {}", indices(&trace.heldout.covered_indices));
    println!();
    println!("== 7. Negative control: uncertified rule ==");
    let (control_name, control_reason) = &trace.uncertified_control;
    println!("  REFUSED {control_name}: {control_reason}");
    println!(
        "  selected? {}",
        if trace.selection.selected.contains(control_name) {
            "yes"
        } else {
            "no"
        }
    );
    println!();
    println!("== 8. Leakage control ==");
    println!("  {}", trace.leakage_control);
    println!("  a held-out outcome is not an input to select_rules; mutating it cannot");
    println!("  change the selected set (also covered by test_heldout_isolation)");
    println!();
    println!("== 9. Boundary ==");
    println!("  - specification-level discovery/transfer demo over a known variant population");
    println!(
        "  - mechanisms were implemented by guided engineering (XCII.482/483/489/490/491/492/495)"
    );
    println!("  - coverage is unchanged; no kernel verdict is claimed");
    println!("  - deterministic trace id: {}", trace.trace_id);
    println!();

    let require = |condition: bool, message: &str| -> Result<(), String> {
        if condition {
            Ok(())
        } else {
            Err(message.to_string())
        }
    };
    require(!trace.selection.selected.is_empty(), "no rule was selected")?;
    require(
        trace
            .selection
            .addressing
            .iter()
            .any(|name| name == "two_operand_address_build"),
        "the two-operand address build was not selected as an addressing rule",
    )?;
    require(
        !trace.selection.selected.contains(control_name),
        "an uncertified rule was selected",
    )?;
    require(
        trace.selection.refused_names().contains(control_name),
        "the uncertified control was not refused",
    )?;
    require(trace.development.failures > 0, "no development failures")?;
    require(
        trace.development.covered == trace.development.failures,
        "development not fully covered",
    )?;
    require(trace.heldout.failures > 0, "no held-out failures")?;
    require(
        trace.heldout.covered == trace.heldout.failures,
        "held-out not fully covered",
    )?;
    for name in &trace.selection.selected {
        let rule = rules
            .get(name)
            .ok_or_else(|| format!("missing rule {name}"))?;
        dsfb::validate_certificate(&rule.certificate, &repo_root).map_err(|e| e.0)?;
    }
    require(
        trace.leakage_control.contains("non-development failure"),
        "the leakage control did not fire",
    )?;
    let second = dsfb::discover(&repo_root).map_err(|e| e.0)?;
    require(
        second.trace_id == trace.trace_id,
        "the trace is not deterministic",
    )?;
    require(
        second.selection.selected == trace.selection.selected,
        "selection is not deterministic",
    )?;
    println!("ALL INVARIANTS HELD");
    Ok(0)
}

pub fn run() -> i32 {
    match run_inner() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("INVARIANT VIOLATION: {message}");
            1
        }
    }
}
