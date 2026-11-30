//! XI.F.3: the published trust graph is well formed and the analyser finds the
//! expected minimal cut sets.
//!
//! The graph is a model, not a measurement of independence. The tests check the
//! structural facts the model promises, the decisive cuts, determinism of both
//! the library and the CLI, and the fail-closed candidate cap.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tekmerion::tools::trust_cutset::{
    analyse, is_cut, parse_graph, render, Graph, Node, Refusal, MAX_CANDIDATES,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn published() -> Graph {
    let path = root().join("research/trust-graph.json");
    let bytes = fs::read(&path).expect("read research/trust-graph.json");
    parse_graph(&bytes).expect("published trust graph is valid")
}

fn checker_nodes(graph: &Graph) -> BTreeSet<String> {
    graph
        .nodes
        .keys()
        .filter(|id| {
            (id.starts_with("native.") && id.as_str() != graph.sink.as_str())
                || id.starts_with("proof-object.")
                || id.starts_with("oracle.")
        })
        .cloned()
        .collect()
}

fn run_binary(path: &Path) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_trust_cutset"))
        .arg(path)
        .output()
        .expect("run trust_cutset binary");
    (
        output.status.code().expect("binary exit status"),
        String::from_utf8(output.stdout).expect("binary stdout is UTF-8"),
    )
}

#[test]
fn published_graph_is_well_formed_and_cites_existing_evidence() {
    let graph = published();

    for required in [
        "native.term-parser",
        "native.certificate-parser",
        "native.dimacs-parser",
        "native.bitblaster",
        "native.lrat-checker",
        "native.rule-engine",
        "native.issuance",
        "oracle.reference",
        "proof-object.reader",
        "proof-object.replayer",
        "proof-object.imports",
        "substrate.rust",
        "substrate.sha2",
        "substrate.machine",
        "policy.issuance",
    ] {
        assert!(
            graph.nodes.contains_key(required),
            "published graph is missing node {required}"
        );
    }

    assert!(!graph.candidates.is_empty());
    assert!(
        graph.candidates.contains(&graph.sink),
        "the sink must be a declared candidate"
    );

    for node in graph.nodes.values() {
        assert!(!node.what.trim().is_empty(), "node {} has no what", node.id);
        assert!(
            !node.evidence.is_empty(),
            "node {} has no evidence",
            node.id
        );
        for evidence in &node.evidence {
            assert!(
                !evidence.trim().is_empty(),
                "node {} has empty evidence",
                node.id
            );
            if evidence.starts_with("src/")
                || evidence.starts_with("research/")
                || evidence.starts_with("tests/")
                || evidence == "Cargo.toml"
            {
                assert!(
                    root().join(evidence).exists(),
                    "node {} cites missing path {evidence}",
                    node.id
                );
            }
        }
    }
}

#[test]
fn published_graph_says_it_is_a_model() {
    let graph = published();
    let text = format!("{} {}", graph.what, graph.rule).to_lowercase();
    assert!(
        text.contains("model"),
        "the graph must describe itself as a model"
    );
    assert!(
        text.contains("not a measured") || text.contains("not measured"),
        "the graph must not claim measured independence"
    );
}

#[test]
fn oracle_has_no_shared_edge_with_signed_checker_internals() {
    let graph = published();
    assert!(graph.sources.contains("oracle.reference"));

    for (from, to) in &graph.edges {
        assert!(
            from.as_str() != "oracle.reference",
            "the test oracle has an outgoing edge to {to}"
        );
        if to.as_str() == "oracle.reference" {
            assert!(
                !(from.starts_with("native.") || from.starts_with("proof-object.")),
                "the test oracle has an incoming edge from signed checker internal {from}"
            );
        }
    }
}

#[test]
fn finds_the_expected_minimal_cuts() {
    let graph = published();
    let analysis = analyse(&graph).expect("analysis completes");

    let expected = vec![
        vec!["native.issuance".to_string()],
        vec![
            "native.rule-engine".to_string(),
            "proof-object.replayer".to_string(),
            "substrate.rust".to_string(),
        ],
    ];
    assert_eq!(analysis.cuts, expected);

    assert_eq!(
        analysis.minimum_cardinality,
        Some(1),
        "the issuance node alone is a minimum cut"
    );
    assert_eq!(
        analysis.minimum_count, 1,
        "exactly one minimum-cardinality cut"
    );
    assert!(
        analysis
            .cuts
            .iter()
            .any(|cut| cut.iter().any(|id| id == "substrate.rust")),
        "the shared compiler/runtime must appear in some cut"
    );
}

#[test]
fn two_checkers_alone_are_not_a_cut() {
    let graph = published();
    let checkers = checker_nodes(&graph);

    assert!(
        !is_cut(&graph, &checkers),
        "the two checkers alone must not disconnect every source from the sink"
    );

    let mut with_rust = checkers;
    with_rust.insert("substrate.rust".to_string());
    assert!(
        is_cut(&graph, &with_rust),
        "the checker nodes plus the shared Rust substrate must be a cut"
    );
}

#[test]
fn analysis_and_rendering_are_deterministic() {
    let graph = published();
    let first = analyse(&graph).expect("analysis completes");
    let second = analyse(&graph).expect("analysis completes");

    assert_eq!(
        render(&graph, &first),
        render(&graph, &second),
        "two analyses of the same graph must render identically"
    );
    assert!(render(&graph, &first).contains("cut 01"));
}

#[test]
fn cli_is_deterministic_and_exits_zero() {
    let path = root().join("research/trust-graph.json");
    let (first_status, first_output) = run_binary(&path);
    let (second_status, second_output) = run_binary(&path);

    assert_eq!(first_status, 0, "a cut set is found");
    assert_eq!(second_status, 0, "a cut set is found");
    assert_eq!(
        first_output, second_output,
        "two CLI runs must produce identical output"
    );
    assert!(first_output.contains("native.issuance"));
    assert!(first_output.contains("substrate.rust"));
}

#[test]
fn fails_closed_above_the_candidate_cap() {
    let mut nodes = BTreeMap::new();
    let mut candidates = Vec::new();
    for i in 0..=MAX_CANDIDATES {
        let id = format!("n{i}");
        nodes.insert(
            id.clone(),
            Node {
                id: id.clone(),
                what: "synthetic node".to_string(),
                evidence: vec!["Cargo.toml".to_string()],
            },
        );
        candidates.push(id);
    }
    let sink = format!("n{MAX_CANDIDATES}");
    let sources = candidates
        .iter()
        .filter(|id| id.as_str() != sink.as_str())
        .cloned()
        .collect();
    let graph = Graph {
        id: "test/over-cap".to_string(),
        version: "1".to_string(),
        what: "model".to_string(),
        rule: "model".to_string(),
        nodes,
        edges: BTreeSet::new(),
        sources,
        sink,
        candidates,
    };

    match analyse(&graph) {
        Err(Refusal::TooManyCandidates { found, cap }) => {
            assert_eq!(found, MAX_CANDIDATES + 1);
            assert_eq!(cap, MAX_CANDIDATES);
        }
        other => panic!("expected TooManyCandidates, got {other:?}"),
    }
}

#[test]
fn parser_refuses_an_unknown_edge_endpoint() {
    let text = r#"{
        "version": 1,
        "id": "test/unknown-endpoint",
        "what": "model",
        "rule": "model",
        "nodes": [
            {"id": "a", "what": "a", "evidence": ["Cargo.toml"]},
            {"id": "b", "what": "b", "evidence": ["Cargo.toml"]}
        ],
        "edges": [{"from": "a", "to": "missing"}],
        "sources": ["a"],
        "sink": "b",
        "candidates": ["a", "b"]
    }"#;

    assert!(matches!(
        parse_graph(text.as_bytes()),
        Err(Refusal::Malformed(_))
    ));
}
