//! Trust cut-set analyser for the declared verification model (XI.F.3).
//!
//! The analyser reads a failure-propagation graph and computes **all
//! inclusion-minimal vertex cut sets** that disconnect every declared source
//! from the declared sink. The graph is a model, not a measurement of
//! independence; the node and edge meanings are declared in the JSON.
//!
//! The search is a deliberate brute force over subsets of the graph's declared
//! `candidates` list. The graph is small and the cap is checked before the
//! search starts: a graph with more candidates than [`MAX_CANDIDATES`] is a
//! refusal, never a truncated search. Output is deterministic: cut members and
//! the cut list are sorted.
//!
//! Exit status: 0 if at least one cut set is found, 1 if none is found, 2 for a
//! malformed graph, an unreadable file, or a graph above the cap. **Not on the
//! verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;

use crate::tools::json::{self, Json};

/// Hard cap on the size of the declared candidate list.
///
/// The search is `2^candidates` cut tests. Above this cap the analyser fails
/// closed rather than running an unbounded subset sweep.
pub const MAX_CANDIDATES: usize = 20;

const USAGE: &str = "\
usage: trust_cutset <trust-graph.json>

  Reads a declared failure-propagation model and prints every inclusion-minimal
  vertex cut set that disconnects the declared sources from the declared sink.
  The search is a brute force over subsets of the graph's `candidates` list and
  is refused above the candidate cap.

  Exit status: 0 cut set found, 1 no cut set, 2 malformed graph or refusal.
";

/// One modelled component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: String,
    pub what: String,
    pub evidence: Vec<String>,
}

/// A directed failure-propagation edge: a defect in `from` can cause a wrong
/// result in `to`.
pub type Edge = (String, String);

/// A parsed and structurally validated trust graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graph {
    pub id: String,
    pub version: String,
    pub what: String,
    pub rule: String,
    pub nodes: BTreeMap<String, Node>,
    pub edges: BTreeSet<Edge>,
    pub sources: BTreeSet<String>,
    pub sink: String,
    pub candidates: Vec<String>,
}

/// Why a graph or a search was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The JSON or the graph structure is not the declared shape.
    Malformed(String),
    /// The candidate list is larger than [`MAX_CANDIDATES`]; nothing was searched.
    TooManyCandidates { found: usize, cap: usize },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Malformed(detail) => write!(f, "malformed trust graph: {detail}"),
            Refusal::TooManyCandidates { found, cap } => write!(
                f,
                "candidate list has {found} entries, above the search cap of {cap}; refusing to search"
            ),
        }
    }
}

impl std::error::Error for Refusal {}

/// The result of a completed search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    /// Every inclusion-minimal cut set, sorted lexicographically. Each cut is
    /// sorted by node id.
    pub cuts: Vec<Vec<String>>,
    /// Smallest cut cardinality, or `None` when no cut was found.
    pub minimum_cardinality: Option<usize>,
    /// How many minimal cuts have `minimum_cardinality`.
    pub minimum_count: usize,
}

fn object<'a>(value: &'a Json, context: &str) -> Result<&'a BTreeMap<String, Json>, Refusal> {
    value
        .as_obj()
        .ok_or_else(|| Refusal::Malformed(format!("{context} is not an object")))
}

fn array<'a>(value: &'a Json, context: &str) -> Result<&'a [Json], Refusal> {
    value
        .as_array()
        .ok_or_else(|| Refusal::Malformed(format!("{context} is not an array")))
}

fn required<'a>(
    source: &'a BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<&'a Json, Refusal> {
    source
        .get(key)
        .ok_or_else(|| Refusal::Malformed(format!("{context} has no {key:?}")))
}

fn text(value: &Json, context: &str) -> Result<String, Refusal> {
    value
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| Refusal::Malformed(format!("{context} is not a string")))
}

fn non_empty_text(value: &Json, context: &str) -> Result<String, Refusal> {
    let s = text(value, context)?;
    if s.trim().is_empty() {
        return Err(Refusal::Malformed(format!("{context} is empty")));
    }
    Ok(s)
}

fn version_text(value: &Json) -> Result<String, Refusal> {
    match value {
        Json::Str(s) if !s.trim().is_empty() => Ok(s.clone()),
        Json::Num(n) if n.is_finite() => Ok(n.to_string()),
        _ => Err(Refusal::Malformed(
            "version is not a non-empty string or finite number".to_string(),
        )),
    }
}

/// Parse and structurally validate a trust graph.
///
/// Structural validation is strict: node ids are unique, every edge endpoint is
/// a declared node, self-edges and duplicate edges are refused, sources are
/// known and distinct from the sink, and every candidate is a known node.
pub fn parse_graph(bytes: &[u8]) -> Result<Graph, Refusal> {
    let root = json::parse(bytes).map_err(Refusal::Malformed)?;
    let root = object(&root, "graph")?;

    let id = non_empty_text(required(root, "id", "graph")?, "graph.id")?;
    let version = version_text(required(root, "version", "graph")?)?;
    let what = non_empty_text(required(root, "what", "graph")?, "graph.what")?;
    let rule = non_empty_text(required(root, "rule", "graph")?, "graph.rule")?;

    let node_values = array(required(root, "nodes", "graph")?, "graph.nodes")?;
    if node_values.is_empty() {
        return Err(Refusal::Malformed("graph.nodes is empty".to_string()));
    }
    let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
    for (i, value) in node_values.iter().enumerate() {
        let context = format!("nodes[{i}]");
        let node = object(value, &context)?;
        let node_id = non_empty_text(required(node, "id", &context)?, &format!("{context}.id"))?;
        if nodes.contains_key(&node_id) {
            return Err(Refusal::Malformed(format!("duplicate node id {node_id:?}")));
        }
        let node_what = non_empty_text(
            required(node, "what", &context)?,
            &format!("{context}.what"),
        )?;
        let evidence_values = array(
            required(node, "evidence", &context)?,
            &format!("{context}.evidence"),
        )?;
        if evidence_values.is_empty() {
            return Err(Refusal::Malformed(format!(
                "node {node_id:?} has no evidence"
            )));
        }
        let mut evidence = Vec::with_capacity(evidence_values.len());
        for (j, item) in evidence_values.iter().enumerate() {
            evidence.push(non_empty_text(item, &format!("{context}.evidence[{j}]"))?);
        }
        nodes.insert(
            node_id.clone(),
            Node {
                id: node_id,
                what: node_what,
                evidence,
            },
        );
    }

    let edge_values = array(required(root, "edges", "graph")?, "graph.edges")?;
    let mut edges: BTreeSet<Edge> = BTreeSet::new();
    for (i, value) in edge_values.iter().enumerate() {
        let context = format!("edges[{i}]");
        let edge = object(value, &context)?;
        let from = non_empty_text(
            required(edge, "from", &context)?,
            &format!("{context}.from"),
        )?;
        let to = non_empty_text(required(edge, "to", &context)?, &format!("{context}.to"))?;
        if !nodes.contains_key(&from) {
            return Err(Refusal::Malformed(format!(
                "{context} starts at unknown node {from:?}"
            )));
        }
        if !nodes.contains_key(&to) {
            return Err(Refusal::Malformed(format!(
                "{context} ends at unknown node {to:?}"
            )));
        }
        if from == to {
            return Err(Refusal::Malformed(format!(
                "{context} is a self-edge at {from:?}"
            )));
        }
        if !edges.insert((from.clone(), to.clone())) {
            return Err(Refusal::Malformed(format!(
                "duplicate edge {from:?} -> {to:?}"
            )));
        }
    }

    let source_values = array(required(root, "sources", "graph")?, "graph.sources")?;
    if source_values.is_empty() {
        return Err(Refusal::Malformed("graph.sources is empty".to_string()));
    }
    let mut sources = BTreeSet::new();
    for (i, value) in source_values.iter().enumerate() {
        let context = format!("sources[{i}]");
        let source = non_empty_text(value, &context)?;
        if !nodes.contains_key(&source) {
            return Err(Refusal::Malformed(format!(
                "{context} is unknown node {source:?}"
            )));
        }
        if !sources.insert(source.clone()) {
            return Err(Refusal::Malformed(format!("duplicate source {source:?}")));
        }
    }

    let sink = non_empty_text(required(root, "sink", "graph")?, "graph.sink")?;
    if !nodes.contains_key(&sink) {
        return Err(Refusal::Malformed(format!(
            "graph.sink is unknown node {sink:?}"
        )));
    }
    if sources.contains(&sink) {
        return Err(Refusal::Malformed(format!(
            "the sink {sink:?} is also declared as a source"
        )));
    }

    let candidate_values = array(required(root, "candidates", "graph")?, "graph.candidates")?;
    if candidate_values.is_empty() {
        return Err(Refusal::Malformed("graph.candidates is empty".to_string()));
    }
    let mut candidates = Vec::with_capacity(candidate_values.len());
    let mut seen = BTreeSet::new();
    for (i, value) in candidate_values.iter().enumerate() {
        let context = format!("candidates[{i}]");
        let candidate = non_empty_text(value, &context)?;
        if !nodes.contains_key(&candidate) {
            return Err(Refusal::Malformed(format!(
                "{context} is unknown node {candidate:?}"
            )));
        }
        if !seen.insert(candidate.clone()) {
            return Err(Refusal::Malformed(format!(
                "duplicate candidate {candidate:?}"
            )));
        }
        candidates.push(candidate);
    }

    Ok(Graph {
        id,
        version,
        what,
        rule,
        nodes,
        edges,
        sources,
        sink,
        candidates,
    })
}

/// A graph indexed for repeated cut tests. The graph has already been
/// structurally validated by [`parse_graph`].
struct Prepared<'a> {
    node_index: BTreeMap<&'a str, usize>,
    adjacency: Vec<Vec<usize>>,
    sources: Vec<usize>,
    sink: usize,
    candidates: Vec<usize>,
}

impl<'a> Prepared<'a> {
    fn new(graph: &'a Graph) -> Prepared<'a> {
        let mut node_index: BTreeMap<&'a str, usize> = BTreeMap::new();
        for (i, id) in graph.nodes.keys().enumerate() {
            node_index.insert(id.as_str(), i);
        }

        let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); graph.nodes.len()];
        for (from, to) in &graph.edges {
            let f = *node_index
                .get(from.as_str())
                .expect("validated edge source");
            let t = *node_index
                .get(to.as_str())
                .expect("validated edge destination");
            adjacency[f].push(t);
        }

        let sources = graph
            .sources
            .iter()
            .map(|id| *node_index.get(id.as_str()).expect("validated source"))
            .collect();
        let sink = *node_index.get(graph.sink.as_str()).expect("validated sink");
        let candidates = graph
            .candidates
            .iter()
            .map(|id| *node_index.get(id.as_str()).expect("validated candidate"))
            .collect();

        Prepared {
            node_index,
            adjacency,
            sources,
            sink,
            candidates,
        }
    }

    fn reaches_sink(&self, removed: &[bool], visited: &mut [bool], stack: &mut Vec<usize>) -> bool {
        visited.fill(false);
        stack.clear();
        for &source in &self.sources {
            if removed[source] {
                continue;
            }
            if source == self.sink {
                return true;
            }
            if !visited[source] {
                visited[source] = true;
                stack.push(source);
            }
        }
        while let Some(node) = stack.pop() {
            for &next in &self.adjacency[node] {
                if removed[next] {
                    continue;
                }
                if next == self.sink {
                    return true;
                }
                if !visited[next] {
                    visited[next] = true;
                    stack.push(next);
                }
            }
        }
        false
    }

    fn is_cut(&self, removed: &[bool], visited: &mut [bool], stack: &mut Vec<usize>) -> bool {
        removed[self.sink] || !self.reaches_sink(removed, visited, stack)
    }
}

fn removed_flags(graph: &Graph, prepared: &Prepared<'_>, removed: &BTreeSet<String>) -> Vec<bool> {
    let mut flags = vec![false; graph.nodes.len()];
    for id in removed {
        if let Some(&index) = prepared.node_index.get(id.as_str()) {
            flags[index] = true;
        }
    }
    flags
}

/// Whether removing `removed` disconnects every source from the sink.
///
/// Unknown ids in `removed` are ignored. Removing the sink always disconnects
/// everything, so it is a cut by definition (and the declared graph makes it a
/// candidate).
pub fn is_cut(graph: &Graph, removed: &BTreeSet<String>) -> bool {
    let prepared = Prepared::new(graph);
    let flags = removed_flags(graph, &prepared, removed);
    let mut visited = vec![false; graph.nodes.len()];
    let mut stack = Vec::new();
    prepared.is_cut(&flags, &mut visited, &mut stack)
}

/// Compute every inclusion-minimal cut set.
///
/// Refuses before doing any search when the declared candidate list exceeds
/// [`MAX_CANDIDATES`].
pub fn analyse(graph: &Graph) -> Result<Analysis, Refusal> {
    let candidate_count = graph.candidates.len();
    if candidate_count > MAX_CANDIDATES {
        return Err(Refusal::TooManyCandidates {
            found: candidate_count,
            cap: MAX_CANDIDATES,
        });
    }

    let prepared = Prepared::new(graph);
    let total = 1usize << candidate_count;
    let mut cut_table = vec![false; total];
    let mut removed = vec![false; graph.nodes.len()];
    let mut visited = vec![false; graph.nodes.len()];
    let mut stack: Vec<usize> = Vec::new();

    for (mask, is_cut_here) in cut_table.iter_mut().enumerate() {
        for (i, &node) in prepared.candidates.iter().enumerate() {
            removed[node] = mask & (1usize << i) != 0;
        }
        *is_cut_here = prepared.is_cut(&removed, &mut visited, &mut stack);
    }

    // A cut is minimal iff removing any one of its members stops it being a cut.
    // The cut property is monotone (removing more vertices cannot create a path),
    // so checking immediate subsets is sufficient.
    let mut minimal: BTreeSet<Vec<String>> = BTreeSet::new();
    for (mask, &is_cut_here) in cut_table.iter().enumerate() {
        if !is_cut_here {
            continue;
        }
        let mut inclusion_minimal = true;
        for i in 0..candidate_count {
            let bit = 1usize << i;
            if mask & bit != 0 && cut_table[mask ^ bit] {
                inclusion_minimal = false;
                break;
            }
        }
        if inclusion_minimal {
            let mut cut = Vec::new();
            for (i, candidate) in graph.candidates.iter().enumerate() {
                if mask & (1usize << i) != 0 {
                    cut.push(candidate.clone());
                }
            }
            cut.sort();
            minimal.insert(cut);
        }
    }

    let minimum_cardinality = minimal.iter().map(Vec::len).min();
    let minimum_count = match minimum_cardinality {
        Some(cardinality) => minimal
            .iter()
            .filter(|cut| cut.len() == cardinality)
            .count(),
        None => 0,
    };

    Ok(Analysis {
        cuts: minimal.into_iter().collect(),
        minimum_cardinality,
        minimum_count,
    })
}

/// Render the deterministic text report.
pub fn render(graph: &Graph, analysis: &Analysis) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "trust-graph {} version {}\n",
        graph.id, graph.version
    ));
    out.push_str(&format!(
        "nodes {} edges {} sources {} candidates {} cap {}\n",
        graph.nodes.len(),
        graph.edges.len(),
        graph.sources.len(),
        graph.candidates.len(),
        MAX_CANDIDATES
    ));
    out.push_str(&format!("sink {}\n", graph.sink));
    out.push_str(&format!("minimal cut sets: {}\n", analysis.cuts.len()));
    for (i, cut) in analysis.cuts.iter().enumerate() {
        out.push_str(&format!(
            "cut {:02} card {}: {}\n",
            i + 1,
            cut.len(),
            cut.join(", ")
        ));
    }
    match analysis.minimum_cardinality {
        Some(cardinality) => out.push_str(&format!("minimum cardinality: {cardinality}\n")),
        None => out.push_str("minimum cardinality: none\n"),
    }
    out.push_str(&format!(
        "minimum-cardinality cut sets: {}\n",
        analysis.minimum_count
    ));
    out
}

/// CLI entry point. `args` excludes the program name.
pub fn run(args: &[String]) -> i32 {
    if args.len() == 1 && matches!(args[0].as_str(), "-h" | "--help") {
        print!("{USAGE}");
        return 0;
    }
    if args.len() != 1 {
        eprint!("{USAGE}");
        return 2;
    }

    let bytes = match fs::read(&args[0]) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("ERROR {}: {error}", args[0]);
            return 2;
        }
    };
    let graph = match parse_graph(&bytes) {
        Ok(graph) => graph,
        Err(refusal) => {
            eprintln!("ERROR {}: {refusal}", args[0]);
            return 2;
        }
    };
    let analysis = match analyse(&graph) {
        Ok(analysis) => analysis,
        Err(refusal) => {
            eprintln!("ERROR {}: {refusal}", args[0]);
            return 2;
        }
    };

    print!("{}", render(&graph, &analysis));
    if analysis.cuts.is_empty() {
        1
    } else {
        0
    }
}
