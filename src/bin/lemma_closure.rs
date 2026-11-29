//! XLI.0.3: the transitive dependency ledger for a bridge tactic.
//!
//! usage: lemma_closure [<bridge.ml> [<entry> ...]]
//!
//! The tool parses the **top-level** `let` bindings of `tools/bridge.ml`, builds
//! a name-reference graph between them, and reports the closure reachable from
//! the named entry points. Every reachable binding whose body calls `prove` is a
//! lemma; the tool then separates the lemmas whose construction cost has been
//! measured from those whose cost has not.
//!
//! # What this is, and what it is not
//!
//! It is **static name reachability over top-level bindings**. It is not a
//! semantic dependency graph: a reference built dynamically (a string, a
//! higher-order table, an identifier reached through a record) is invisible, and
//! a name that happens to appear in a comment counts. For that reason:
//!
//! * a lemma it reports as **unmeasured** is definitely unmeasured;
//! * a lemma it fails to reach is not thereby proved unused.
//!
//! This is the honest direction of error for a cost ledger: it can only make the
//! closure look smaller, never charge a cost twice.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::process::ExitCode;

/// The construction costs that have actually been measured (`xli-provenance.md`).
const MEASURED: &[(&str, u64)] = &[
    ("SUB_FLAG_ARITH", 5_432),
    ("SUB_CHAIN_FLAG", 253),
    ("BIGNUM_BOUND", 80),
    ("FLAG_LE", 1_930),
];

struct Binding {
    name: String,
    body: String,
    proves: bool,
}

fn identifier(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '\''
}

fn binding_name(line: &str) -> Option<&str> {
    let rest = if let Some(rest) = line.strip_prefix("let rec ") {
        rest
    } else if let Some(rest) = line.strip_prefix("let ") {
        rest
    } else if let Some(rest) = line.strip_prefix("and ") {
        rest
    } else {
        return None;
    };
    let end = rest
        .char_indices()
        .find(|(_, ch)| !identifier(*ch))
        .map(|(index, _)| index)
        .unwrap_or(rest.len());
    if end == 0 {
        None
    } else {
        Some(&rest[..end])
    }
}

fn contains_prove_application(body: &str) -> bool {
    let bytes = body.as_bytes();
    let mut start = 0usize;
    while let Some(offset) = body[start..].find("prove") {
        let at = start + offset;
        let before_ok = at == 0 || !identifier(body[..at].chars().next_back().unwrap_or(' '));
        let after_at = at + "prove".len();
        let after_ok =
            after_at >= body.len() || !identifier(body[after_at..].chars().next().unwrap_or(' '));
        if before_ok && after_ok {
            let rest = &body[after_at..];
            if rest.trim_start().starts_with('(') {
                return true;
            }
        }
        start = at + 1;
        if start >= bytes.len() {
            break;
        }
    }
    false
}

fn parse(text: &str) -> Vec<Binding> {
    let mut bindings: Vec<Binding> = Vec::new();
    let mut current: Option<(String, String)> = None;

    let flush = |current: &mut Option<(String, String)>, out: &mut Vec<Binding>| {
        if let Some((name, body)) = current.take() {
            let proves = contains_prove_application(&body);
            out.push(Binding { name, body, proves });
        }
    };

    for line in text.lines() {
        let starts_binding =
            line.starts_with("let ") || line.starts_with("and ") || line.starts_with(";;");
        if starts_binding {
            flush(&mut current, &mut bindings);
            if line.starts_with(";;") {
                continue;
            }
            if let Some(name) = binding_name(line) {
                // The binding's own line is part of its body: `let X = prove` puts
                // the application on the same line as the name.
                current = Some((name.to_string(), format!("{line}\n")));
                continue;
            }
        }
        if let Some((_, body)) = current.as_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    flush(&mut current, &mut bindings);
    bindings
}

fn mentions(body: &str, name: &str) -> bool {
    let bytes = body.as_bytes();
    let needle = name.as_bytes();
    if needle.is_empty() || bytes.len() < needle.len() {
        return false;
    }
    let mut start = 0usize;
    while let Some(offset) = body[start..].find(name) {
        let at = start + offset;
        let before_ok = at == 0 || !identifier(body[..at].chars().next_back().unwrap_or(' '));
        let after = at + needle.len();
        let after_ok =
            after >= body.len() || !identifier(body[after..].chars().next().unwrap_or(' '));
        if before_ok && after_ok {
            return true;
        }
        start = at + 1;
        if start >= bytes.len() {
            break;
        }
    }
    false
}

fn closure(bindings: &[Binding], entries: &[String]) -> BTreeSet<String> {
    let index: BTreeMap<&str, &Binding> = bindings
        .iter()
        .map(|binding| (binding.name.as_str(), binding))
        .collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for entry in entries {
        if index.contains_key(entry.as_str()) {
            queue.push_back(entry.clone());
        }
    }
    while let Some(name) = queue.pop_front() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(binding) = index.get(name.as_str()) else {
            continue;
        };
        for candidate in bindings {
            if !seen.contains(&candidate.name)
                && candidate.name != binding.name
                && mentions(&binding.body, &candidate.name)
            {
                queue.push_back(candidate.name.clone());
            }
        }
    }
    seen
}

fn report(bindings: &[Binding], entry: &str) {
    let reachable = closure(bindings, &[entry.to_string()]);
    let lemmas: Vec<&Binding> = bindings
        .iter()
        .filter(|binding| {
            reachable.contains(&binding.name) && binding.proves && binding.name != entry
        })
        .collect();
    let measured: Vec<&str> = lemmas
        .iter()
        .map(|binding| binding.name.as_str())
        .filter(|name| MEASURED.iter().any(|(measured, _)| measured == name))
        .collect();
    let unmeasured: Vec<&str> = lemmas
        .iter()
        .map(|binding| binding.name.as_str())
        .filter(|name| !MEASURED.iter().any(|(measured, _)| measured == name))
        .collect();

    println!(
        "LEMMA_CLOSURE entry={} bindings={} reachable={} lemmas={} measured={} unmeasured={}",
        entry,
        bindings.len(),
        reachable.len(),
        lemmas.len(),
        measured.len(),
        unmeasured.len()
    );
    println!("LEMMA_CLOSURE_MEASURED {}", measured.join(","));
    for name in &unmeasured {
        println!("LEMMA_CLOSURE_UNMEASURED {name}");
    }
    for (name, cost) in MEASURED {
        println!(
            "LEMMA_CLOSURE_COST {name} cost={cost} in_closure={}",
            reachable.contains(*name)
        );
    }
}

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let path = arguments
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("tools/bridge.ml"));
    let entries: Vec<String> = arguments.collect();
    let entries = if entries.is_empty() {
        vec![
            "BRIDGE_BORROW_FLAG_TAC".to_string(),
            "BRIDGE_SUB_RESIDUE_ALG_TAC".to_string(),
        ]
    } else {
        entries
    };

    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("LEMMA_CLOSURE_FAIL cannot read {}: {error}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let bindings = parse(&text);
    if bindings.is_empty() {
        eprintln!(
            "LEMMA_CLOSURE_FAIL no top-level bindings in {}",
            path.display()
        );
        return ExitCode::FAILURE;
    }
    for entry in &entries {
        report(&bindings, entry);
    }
    println!("LEMMA_CLOSURE_OK file={}", path.display());
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::{closure, parse};

    const FIXTURE: &str = "\
let A = prove(tm, TAC);;
let B = A ;;\nlet helper x = B x ;;\nlet ENTRY = helper ;;\n";

    #[test]
    fn the_closure_follows_references() {
        let bindings = parse(FIXTURE);
        let names: Vec<&str> = bindings.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, vec!["A", "B", "helper", "ENTRY"]);
        let reachable = closure(&bindings, &["ENTRY".to_string()]);
        assert!(reachable.contains("helper"));
        assert!(reachable.contains("B"));
        assert!(reachable.contains("A"));
        assert_eq!(reachable.len(), 4);
    }

    #[test]
    fn a_binding_that_calls_prove_is_a_lemma() {
        let bindings = parse(FIXTURE);
        assert!(bindings[0].proves);
        assert!(!bindings[2].proves);
    }
}
