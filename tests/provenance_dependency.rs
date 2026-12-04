//! Structural provenance independence of the construction path (TODO T10.7.3).
//!
//! [`tests/provenance_independence.rs`] is a *lexical* guard: it strips comments
//! from a fixed list of files and fails if executable text spells a provenance
//! metric. That is defence in depth, not an information-flow guarantee — a
//! construction module could reach provenance through any module it imports
//! without ever spelling the metric itself.
//!
//! This test enforces the separation *structurally*. It parses the crate's
//! module graph from `src/lib.rs`, `src/tools/mod.rs`, the `mod`/`#[path]`
//! declarations throughout `src/`, and **every** `crate::…` / `tekmerion::…`
//! path (in `use` statements *and* inline qualified expressions). It then walks
//! the **transitive** closure from the
//! modules that build proofs and fails if it reaches a module that exposes
//! provenance measurement:
//!
//! * `tools::provenance` (the explicit forbidden module — this subsumes the
//!   lexical guard's `provenance::` needle; `episteme::provenance` is an
//!   unrelated module and is not what this rule is about), and
//! * any module whose **public** items mention `provenance_tokens`,
//!   `token_run`, `token_coverage` or `lcs_coverage` (the metric identifiers —
//!   the lexical guard's fifth needle `provenance::` is represented by the
//!   explicit forbidden module above).
//!
//! Two controls keep the check honest:
//!
//! * a **negative control** builds a synthetic graph `emit -> helper ->
//!   provenance` and proves the checker reports it *and* that a one-hop check
//!   would miss it (so the closure is not one hop deep);
//! * a **positive control** asserts the real graph passes today.
//!
//! The parser is deliberately small and dependency-free. It follows only
//! file-backed `mod name;` declarations (inline `mod tests { … }` blocks are
//! not separate files and are skipped) and resolves `#[path = "…"]` relative to
//! the declaring file, which is how `tools::shape`, `tools::mod_loop_templates`
//! and `tools::disasm::engine` are attached to their parents.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Identifiers that exist only to measure provenance. A module whose *public*
/// surface mentions one of these exposes the measurement.
const METRIC_SYMBOLS: &[&str] = &[
    "provenance_tokens",
    "token_run",
    "token_coverage",
    "lcs_coverage",
];

/// The module that owns provenance measurement. The lexical guard's
/// `provenance::` needle is structural here: reaching this module is the
/// violation. (`episteme::provenance` is a different module with different
/// contents and is intentionally *not* listed.)
const FORBIDDEN_MODULES: &[&str] = &["tools::provenance"];

/// Modules that build proofs. If any of these can transitively reach provenance
/// measurement, the separation is not structural.
const CONSTRUCTION_ROOTS: &[&str] = &[
    "tools::emit",
    "tools::proof_ir",
    "tools::shift_ir",
    "tools::lowering",
    // `shape` and `mod_loop_templates` are files attached to `tools::emit` via
    // `#[path]`, so their resolved module paths are `tools::emit::shape` and
    // `tools::emit::mod_loop_templates`. `resolve_roots` maps the short names.
    "tools::mod_loop_templates",
    "tools::closed_loop",
    "tools::residual",
    "tools::derive",
    "tools::shape",
    "bin::residual_loop",
];

// ---------------------------------------------------------------------------
// Graph
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Graph {
    /// node -> outgoing module dependencies
    deps: BTreeMap<String, BTreeSet<String>>,
    /// nodes whose public surface exposes provenance measurement
    exposing: BTreeSet<String>,
}

impl Graph {
    fn edge(&mut self, from: &str, to: &str) {
        self.deps
            .entry(from.to_string())
            .or_default()
            .insert(to.to_string());
        self.deps.entry(to.to_string()).or_default();
    }

    fn expose(&mut self, node: &str) {
        self.exposing.insert(node.to_string());
    }

    fn is_forbidden(&self, node: &str) -> bool {
        self.exposing.contains(node) || FORBIDDEN_MODULES.contains(&node)
    }

    /// The transitive closure of `roots` (every module reachable by any path).
    fn closure(&self, roots: &[String]) -> BTreeSet<String> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut stack: Vec<String> = roots.to_vec();
        while let Some(node) = stack.pop() {
            if !seen.insert(node.clone()) {
                continue;
            }
            if let Some(deps) = self.deps.get(&node) {
                for dep in deps {
                    stack.push(dep.clone());
                }
            }
        }
        seen
    }

    /// Breadth-first reachability (ignores exposure). Used to prove the parsed
    /// graph has real multi-hop depth.
    fn reaches(&self, from: &str, to: &str) -> bool {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut stack = vec![from.to_string()];
        while let Some(node) = stack.pop() {
            if !seen.insert(node.clone()) {
                continue;
            }
            if node == to {
                return true;
            }
            if let Some(deps) = self.deps.get(&node) {
                for d in deps {
                    stack.push(d.clone());
                }
            }
        }
        false
    }

    /// Return the shortest path from any root to a forbidden module, or `None`.
    ///
    /// `max_hops = Some(n)` bounds the path length to `n` edges, so `Some(1)`
    /// is the one-hop check a weaker implementation would use.
    fn find_violation(&self, roots: &[String], max_hops: Option<usize>) -> Option<Vec<String>> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut parent: BTreeMap<String, Option<String>> = BTreeMap::new();
        let mut queue: VecDeque<(String, usize)> = VecDeque::new();
        for root in roots {
            if seen.insert(root.clone()) {
                parent.insert(root.clone(), None);
                queue.push_back((root.clone(), 0));
            }
        }
        while let Some((node, depth)) = queue.pop_front() {
            if self.is_forbidden(&node) {
                return Some(reconstruct(&parent, &node));
            }
            if let Some(hops) = max_hops {
                if depth >= hops {
                    continue;
                }
            }
            if let Some(deps) = self.deps.get(&node) {
                for dep in deps {
                    if seen.insert(dep.clone()) {
                        parent.insert(dep.clone(), Some(node.clone()));
                        queue.push_back((dep.clone(), depth + 1));
                    }
                }
            }
        }
        None
    }
}

fn reconstruct(parent: &BTreeMap<String, Option<String>>, target: &str) -> Vec<String> {
    let mut path = vec![target.to_string()];
    let mut cur = target.to_string();
    while let Some(Some(prev)) = parent.get(&cur) {
        path.push(prev.clone());
        cur = prev.clone();
    }
    path.reverse();
    path
}

// ---------------------------------------------------------------------------
// Crate parser
// ---------------------------------------------------------------------------

struct Parsed {
    graph: Graph,
    files: BTreeMap<String, PathBuf>,
    known: BTreeSet<String>,
}

/// Drop `//` line comments and `/* … */` block comments, preserving newlines.
/// Comments may discuss provenance or contain illustrative `use` lines; the
/// module graph must be read from code only.
fn strip_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    out.push(b'\n');
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Recognise a file-backed `mod name;` declaration (with optional visibility).
/// Inline `mod name { … }` blocks return `None`.
fn file_backed_mod(line: &str) -> Option<String> {
    let mut s = line.trim();
    if let Some(rest) = s.strip_prefix("pub") {
        let rest = rest.trim_start();
        s = if let Some(inner) = rest.strip_prefix('(') {
            let close = inner.find(')')?;
            inner[close + 1..].trim_start()
        } else {
            rest
        };
    }
    let rest = s.strip_prefix("mod ")?.trim_start();
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        return None;
    }
    let after = rest[name.len()..].trim_start();
    after.starts_with(';').then_some(name)
}

/// Resolve every `crate::…` / `tekmerion::…` path in `code` to the longest
/// known module prefix. Scanning every occurrence — not only `use` statements —
/// is essential: a construction module may reach another module through a
/// fully-qualified path in an expression (for example
/// `crate::tools::verdict::VERDICT_MARKER` in `residual.rs`) without ever
/// writing a `use` line.
///
/// This is deliberately conservative: a path mentioned in a string literal also
/// creates an edge, so the check may over-approximate reachability but never
/// under-approximates it.
fn scan_dependencies(code: &str, known: &BTreeSet<String>) -> BTreeSet<String> {
    let mut deps: BTreeSet<String> = BTreeSet::new();
    for line in code.lines() {
        for root in ["crate::", "tekmerion::"] {
            let mut from = 0;
            while let Some(found) = line[from..].find(root) {
                let start = from + found + root.len();
                let path: String = line[start..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == ':')
                    .collect();
                from = start + path.len();
                let path = path.trim_end_matches(':');
                let segments: Vec<&str> = path.split("::").filter(|s| !s.is_empty()).collect();
                if segments.is_empty() {
                    continue;
                }
                let mut prefix = segments.join("::");
                while !prefix.is_empty() && !known.contains(&prefix) {
                    match prefix.rfind("::") {
                        Some(i) => prefix.truncate(i),
                        None => prefix.clear(),
                    }
                }
                if !prefix.is_empty() {
                    deps.insert(prefix);
                }
            }
        }
    }
    deps
}

/// A module exposes provenance measurement if it is the forbidden module or if
/// any of its public item lines mentions a metric identifier.
fn exposes_metrics(mod_path: &str, code: &str) -> bool {
    if FORBIDDEN_MODULES.contains(&mod_path) {
        return true;
    }
    code.lines().any(|line| {
        let t = line.trim_start();
        let is_public = t.starts_with("pub ") || t.starts_with("pub(");
        is_public && METRIC_SYMBOLS.iter().any(|symbol| t.contains(symbol))
    })
}

/// Read `file` (module `mod_path`) and recurse into its file-backed children,
/// recording each child's file and parent→child edge.
fn collect_children(file: &Path, mod_path: &str, is_crate_root: bool, out: &mut Parsed) {
    let src = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let code = strip_comments(&src);

    let parent = file.parent().expect("module file has a parent");
    let is_mod_rs = file.file_name().and_then(|s| s.to_str()) == Some("mod.rs");
    let subdir = if is_crate_root || is_mod_rs {
        parent.to_path_buf()
    } else {
        parent.join(file.file_stem().expect("module file has a stem"))
    };

    let mut pending_path: Option<String> = None;
    for raw in code.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(attr) = line.strip_prefix("#[path") {
            if let (Some(a), Some(b)) = (attr.find('"'), attr.rfind('"')) {
                if b > a {
                    pending_path = Some(attr[a + 1..b].to_string());
                }
            }
            continue;
        }
        if line.starts_with("#[") || line.starts_with("#![") {
            // Unrelated attributes: a pending `#[path]` still applies to the
            // `mod` declaration that follows.
            continue;
        }
        let Some(name) = file_backed_mod(line) else {
            pending_path = None;
            continue;
        };
        let child_path = if mod_path.is_empty() {
            name.clone()
        } else {
            format!("{mod_path}::{name}")
        };
        let child_file = match pending_path.take() {
            Some(rel) => {
                let p = parent.join(rel);
                if p.exists() {
                    Some(p)
                } else {
                    None
                }
            }
            None => {
                let as_file = subdir.join(format!("{name}.rs"));
                let as_mod = subdir.join(&name).join("mod.rs");
                if as_file.exists() {
                    Some(as_file)
                } else if as_mod.exists() {
                    Some(as_mod)
                } else {
                    None
                }
            }
        }
        .unwrap_or_else(|| {
            panic!(
                "module `{child_path}` declared in {} has no source file (subdirectory {})",
                file.display(),
                subdir.display()
            )
        });

        if !out.known.insert(child_path.clone()) {
            continue;
        }
        out.files.insert(child_path.clone(), child_file.clone());
        out.graph.deps.entry(child_path.clone()).or_default();
        if !mod_path.is_empty() {
            out.graph.edge(mod_path, &child_path);
        }
        collect_children(&child_file, &child_path, false, out);
    }
}

fn parse_crate_graph() -> Parsed {
    let root = repo();
    let mut parsed = Parsed {
        graph: Graph::default(),
        files: BTreeMap::new(),
        known: BTreeSet::new(),
    };

    // Library: src/lib.rs declares the top-level modules.
    collect_children(&root.join("src/lib.rs"), "", true, &mut parsed);

    // Binaries are separate crates. Their `use tekmerion::…` statements point
    // back into the library graph; the node name is `bin::<stem>`.
    let bin_dir = root.join("src/bin");
    let mut bins: Vec<PathBuf> = fs::read_dir(&bin_dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", bin_dir.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("rs"))
        .collect();
    bins.sort();
    for path in bins {
        let stem = path
            .file_stem()
            .expect("bin file has a stem")
            .to_string_lossy()
            .into_owned();
        let mod_path = format!("bin::{stem}");
        parsed.known.insert(mod_path.clone());
        parsed.files.insert(mod_path.clone(), path.clone());
        parsed.graph.deps.entry(mod_path.clone()).or_default();
        collect_children(&path, &mod_path, true, &mut parsed);
    }

    // Second pass: attach module dependencies read from every module's source.
    let entries: Vec<(String, PathBuf)> = parsed
        .files
        .iter()
        .map(|(path, file)| (path.clone(), file.clone()))
        .collect();
    for (mod_path, file) in entries {
        let src = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let code = strip_comments(&src);
        let deps = scan_dependencies(&code, &parsed.known);
        for dep in &deps {
            parsed.graph.edge(&mod_path, dep);
        }
        if exposes_metrics(&mod_path, &code) {
            parsed.graph.expose(&mod_path);
        }
    }

    parsed
}

/// Map the short construction-root names to their resolved module paths.
/// `tools::shape` and `tools::mod_loop_templates` live under `tools::emit` via
/// `#[path]`, so the exact path is not in the graph; a unique `::name` suffix
/// resolves it, and an ambiguity is a hard error rather than a silent pass.
fn resolve_roots(known: &BTreeSet<String>) -> Vec<String> {
    let mut roots = Vec::new();
    for short in CONSTRUCTION_ROOTS {
        if known.contains(*short) {
            roots.push(short.to_string());
            continue;
        }
        let tail = short.rsplit("::").next().expect("root has a segment");
        let matches: Vec<&String> = known
            .iter()
            .filter(|path| path.as_str() == tail || path.ends_with(&format!("::{tail}")))
            .collect();
        match matches.as_slice() {
            [only] => roots.push((*only).clone()),
            _ => panic!(
                "construction root `{short}` is not an exact module and does not resolve \
                 uniquely by suffix; candidates: {matches:?}"
            ),
        }
    }
    roots
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn the_real_construction_closure_does_not_reach_provenance_measurement() {
    let parsed = parse_crate_graph();

    // Parser sanity: it must have seen the modules whose resolution is
    // non-obvious (`#[path]` attachments) and the forbidden module itself.
    for must in [
        "tools::emit",
        "tools::emit::shape",
        "tools::emit::mod_loop_templates",
        "tools::disasm",
        "tools::disasm::engine",
        "tools::provenance",
        "bin::residual_loop",
    ] {
        assert!(
            parsed.known.contains(must),
            "parser did not find module `{must}`; known modules: {:?}",
            parsed.known.iter().collect::<Vec<_>>()
        );
    }

    // The forbidden module must be recognised as exposing, or the positive
    // control below would be vacuous.
    assert!(
        parsed.graph.exposing.contains("tools::provenance"),
        "the parser failed to mark `tools::provenance` as exposing provenance measurement"
    );

    // Positive control on the parser's depth: `emit -> disasm -> engine` is two
    // hops and exercises both `use` resolution and a `#[path]` submodule.
    assert!(
        parsed.graph.reaches("tools::emit", "tools::disasm::engine"),
        "the parser failed to follow the two-hop edge emit -> disasm -> disasm::engine"
    );
    assert!(
        parsed.graph.reaches("tools::emit", "tools::json"),
        "the parser failed to follow emit -> json"
    );

    let roots = resolve_roots(&parsed.known);
    let closure = parsed.graph.closure(&roots);
    // Surfaced under `--nocapture`; the receipt quotes this exact set.
    println!(
        "construction closure ({} modules): {:?}",
        closure.len(),
        closure
    );
    let violation = parsed.graph.find_violation(&roots, None);
    println!("positive control: transitive violation = {violation:?}");
    if let Some(path) = violation {
        panic!(
            "the construction path reaches provenance measurement: {}\n\
             roots: {roots:?}\n\
             offending path ({n} hops): {path:?}",
            path.join(" -> "),
            n = path.len().saturating_sub(1),
        );
    }
}

#[test]
fn the_checker_detects_a_multi_hop_violation() {
    // Negative control: the violation is two edges from the root, so a checker
    // that inspected only direct dependencies would miss it.
    let mut graph = Graph::default();
    graph.edge("emit", "helper");
    graph.edge("helper", "provenance");
    graph.expose("provenance");

    let roots = vec!["emit".to_string()];
    let transitive = graph.find_violation(&roots, None);
    println!("negative control: transitive path = {transitive:?}");
    assert_eq!(
        transitive,
        Some(vec![
            "emit".to_string(),
            "helper".to_string(),
            "provenance".to_string(),
        ]),
        "the transitive checker must report emit -> helper -> provenance"
    );
    let one_hop = graph.find_violation(&roots, Some(1));
    println!("negative control: one-hop result = {one_hop:?}");
    assert_eq!(
        one_hop, None,
        "a one-hop checker must miss emit -> helper -> provenance; if this assertion \
         fails the control does not prove the closure is deeper than one hop"
    );

    // Sanity: a direct violation is still caught by the one-hop check.
    let mut direct = Graph::default();
    direct.edge("emit", "provenance");
    direct.expose("provenance");
    assert_eq!(
        direct.find_violation(&roots, Some(1)),
        Some(vec!["emit".to_string(), "provenance".to_string()]),
        "the one-hop check must still detect a direct dependency on provenance"
    );
}

#[test]
fn the_exposure_predicate_is_not_vacuous() {
    // A public item that names a metric exposes it.
    assert!(exposes_metrics(
        "tools::some",
        "pub fn classify(lcs_coverage: f64) -> TokenProvenance { todo!() }"
    ));
    assert!(exposes_metrics(
        "tools::some",
        "pub fn longest_common_token_run(a: &[String], b: &[String]) -> usize { 0 }"
    ));
    // The forbidden module is exposing by construction.
    assert!(exposes_metrics("tools::provenance", ""));
    // An unrelated private helper does not.
    assert!(!exposes_metrics(
        "tools::some",
        "fn helper(x: usize) -> usize { x }"
    ));
    // `episteme::provenance` is a different module and is not the target.
    assert!(!exposes_metrics(
        "episteme::provenance",
        "pub struct EvidenceStore { entries: Vec<u8> }"
    ));
}
