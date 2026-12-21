//! Ported `test_bridge_cache_retention` (T11.131.8b).
//!
//! Structural checks over `tools/bridge.ml`, `tools/bridge_fwd_mont.ml` and
//! the committed cache-retention selftest assets. Fast, offline, no kernel and
//! no Python.

use std::fs;

use crate::support::*;

fn phrase_after<'a>(text: &'a str, marker: &str) -> &'a str {
    let start = text
        .find(marker)
        .unwrap_or_else(|| panic!("missing marker {marker:?}"));
    let rel = text[start..]
        .find(";;")
        .unwrap_or_else(|| panic!("no ;; after {marker:?}"));
    &text[start..start + rel + 2]
}

fn bridge_src() -> String {
    fs::read_to_string(repo_root().join("tools/bridge.ml")).unwrap()
}

fn fwd_src() -> String {
    fs::read_to_string(repo_root().join("tools/bridge_fwd_mont.ml")).unwrap()
}

#[test]
fn test_bridge_cache_limit_is_positive_and_bounded() {
    let src = bridge_src();
    let marker = "let bridge_cache_limit = ";
    let start = src
        .find(marker)
        .expect("bridge_cache_limit declaration missing");
    let rest = &src[start + marker.len()..];
    let end = rest.find(";;").expect("bridge_cache_limit ;; missing");
    let digits = &rest[..end];
    assert!(
        !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()),
        "bridge_cache_limit value is not an integer: {digits:?}"
    );
    let limit: i64 = digits.parse().unwrap();
    assert!(limit >= 1, "bridge_cache_limit must be positive: {limit}");
    assert!(limit <= 1024, "bridge_cache_limit must be bounded: {limit}");
    assert!(src.contains("let bridge_cache_bounded_cons entry entries ="));
    let helper = phrase_after(&src, "let bridge_cache_bounded_cons entry entries =");
    assert!(helper.contains("bridge_cache_limit - 1"));
    assert!(helper.contains("entry :: keep"));
}

#[test]
fn test_all_three_caches_are_cleared_by_hook() {
    let src = bridge_src();
    let marker = "let bridge_clear_attempt_caches () =\n";
    let start = src
        .find(marker)
        .expect("bridge_clear_attempt_caches declaration missing");
    let rest = &src[start + marker.len()..];
    let end = rest
        .find(";;")
        .expect("bridge_clear_attempt_caches ;; missing");
    let body = &rest[..end];
    for ref_name in [
        "bridge_aggregate_cache",
        "bridge_aggregate_context",
        "bridge_cert_carrier_cache",
    ] {
        assert!(
            body.contains(&format!("{ref_name} := []")),
            "{ref_name} is not cleared by the hook"
        );
    }
}

#[test]
fn test_both_growing_caches_use_bounded_insertion() {
    let src = bridge_src();
    assert_eq!(src.matches("bridge_cache_bounded_cons (key,th)").count(), 1);
    assert_eq!(
        src.matches("bridge_cache_bounded_cons (c0, v, (ke, tform, hL, hid))")
            .count(),
        1
    );
    assert!(!src.contains("bridge_aggregate_cache :=\n                       (key,th) ::"));
    assert!(!src
        .contains("bridge_cert_carrier_cache :=\n               (c0, v, (ke, tform, hL, hid)) ::"));
}

#[test]
fn test_aggregate_context_is_consumed_and_cleared_once_read() {
    let src = bridge_src();
    let start = src
        .find("let bridge_aggregates eqs =")
        .expect("bridge_aggregates missing");
    let end = src
        .find("let bridge_int_eq_has_carry th =")
        .expect("bridge_int_eq_has_carry missing");
    let body = &src[start..end];
    let read = body
        .find("let context = !bridge_aggregate_context in")
        .expect("aggregate context read missing");
    let clear = body
        .find("bridge_aggregate_context := [];")
        .expect("aggregate context clear missing");
    let early = body
        .find("if n < 2 then begin")
        .expect("early exit missing");
    assert!(read < clear, "context must be read before clearing");
    assert!(clear < early, "context must be cleared before early exit");
    assert_eq!(body.matches("!bridge_aggregate_context").count(), 1);
    assert_eq!(
        src.matches(
            "bridge_aggregate_context := List.concat (List.map (fun (_,th) -> concl th :: hyp th) asl);"
        )
        .count(),
        2
    );
}

#[test]
fn test_attempt_wrapper_clears_on_entry_and_both_exits() {
    let src = bridge_src();
    let body = phrase_after(&src, "let bridge_attempt_tac (t : tactic) : tactic =");
    assert!(body.contains("incr bridge_attempt_depth"));
    assert!(body.contains("if !bridge_attempt_depth = 1 then bridge_clear_attempt_caches ()"));
    assert!(body.contains("match t g with"));
    assert_eq!(body.matches("decr bridge_attempt_depth").count(), 2);
    assert_eq!(
        body.matches("if !bridge_attempt_depth = 0 then bridge_clear_attempt_caches ()")
            .count(),
        2
    );
    assert!(body.contains("| exception exn ->"));
    assert!(body.contains("raise exn"));
}

#[test]
fn test_algebraic_entry_points_are_wrapped() {
    let src = bridge_src();
    for marker in [
        "let BRIDGE_FINISH_KEEP_ALG_TAC expand : tactic =",
        "let BRIDGE_ADD_REF_ALG_TAC expand pth : tactic =",
        "let BRIDGE_ADD_RESIDUE_ALG_TAC expand pth : tactic =",
        "let BRIDGE_SUB_REF_ALG_TAC expand pth : tactic =",
        "let BRIDGE_NEG_REF_ALG_TAC expand pth : tactic =",
        "let BRIDGE_SUB_RESIDUE_ALG_TAC expand pth : tactic =",
    ] {
        let body = phrase_after(&src, marker);
        assert!(body.contains("bridge_attempt_tac"), "{marker}");
    }
}

#[test]
fn test_existing_reuse_guard_is_preserved() {
    let src = bridge_src();
    assert!(src.contains("let reusable th ="));
    assert!(src.contains("List.for_all in_context (hyp th)"));
    assert!(src.contains("List.for_all (fun (limb,_) -> List.for_all in_context (hyp limb)) limbs"));
}

#[test]
fn test_fwd_attempt_wrapper_calls_bridge_clear_on_all_paths() {
    let fwd = fwd_src();
    let start = fwd
        .find("let fwd_close_branch_tac : tactic =")
        .expect("fwd_close_branch_tac missing");
    let end = fwd
        .find("let BRIDGE_FWD_MONT_DECODED_TAC")
        .expect("BRIDGE_FWD_MONT_DECODED_TAC missing");
    let wrapper = &fwd[start..end];
    assert!(
        wrapper.matches("bridge_clear_attempt_caches ()").count() >= 3,
        "fwd attempt wrapper must clear on all paths"
    );
    assert!(wrapper.contains("fwd_clear_attempt_refs ()"));
    assert!(wrapper.contains("| exception exn ->"));
    assert!(wrapper.contains("raise exn"));
    for name in ["FWD_CERT_STANDALONE", "FWD_WORD_STANDALONE"] {
        assert_eq!(fwd.matches(&format!("(* BEGIN {name} *)")).count(), 1);
        assert_eq!(fwd.matches(&format!("(* END {name} *)")).count(), 1);
    }
}

#[test]
fn test_cache_selftest_assets_present() {
    let selftest = repo_root().join("tests/bridge_cache_retention_selftest.sh");
    let driver = repo_root().join("tests/bridge_cache_retention_selftest_driver.ml");
    assert!(selftest.is_file());
    assert!(driver.is_file());
    let script = fs::read_to_string(&selftest).unwrap();
    assert!(script.contains("let BRIDGE_ZERO_LT_TAC p : tactic ="));
    assert!(script.contains("tools/cap.sh"));
    assert!(script.contains("BRIDGE_CACHE_RETENTION_OK"));
    let driver = fs::read_to_string(&driver).unwrap();
    for token in [
        "bridge_cache_limit",
        "bridge_cache_bounded_cons",
        "bridge_clear_attempt_caches",
        "bridge_attempt_tac",
        "bridge_aggregates",
        "bridge_cert_carrier_kit",
        "BRIDGE_CACHE_RETENTION_OK",
    ] {
        assert!(driver.contains(token), "{token}");
    }
}
