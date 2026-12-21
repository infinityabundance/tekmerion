//! Python `difflib.SequenceMatcher` / `difflib.unified_diff` compatible
//! line diff used by the XCII.655/664/666/669/672 variant generators
//! (T11.131.7g). **Not on the verdict path.**

use std::collections::BTreeMap;

struct Matcher<'a> {
    a: &'a [&'a str],
    b: &'a [&'a str],
    b2j: BTreeMap<String, Vec<usize>>,
    bjunk: Vec<bool>,
}

fn find_longest_match(
    m: &Matcher<'_>,
    alo: usize,
    ahi: usize,
    blo: usize,
    bhi: usize,
) -> (usize, usize, usize) {
    let mut besti = alo;
    let mut bestj = blo;
    let mut bestsize = 0usize;
    let mut j2len: BTreeMap<usize, usize> = BTreeMap::new();
    for i in alo..ahi {
        let mut newj2len: BTreeMap<usize, usize> = BTreeMap::new();
        if let Some(indices) = m.b2j.get(m.a[i]) {
            for &j in indices {
                if j < blo {
                    continue;
                }
                if j >= bhi {
                    break;
                }
                if m.bjunk.get(j).copied().unwrap_or(false) {
                    continue;
                }
                let previous = if j > 0 {
                    j2len.get(&(j - 1)).copied().unwrap_or(0)
                } else {
                    0
                };
                let k = previous + 1;
                newj2len.insert(j, k);
                if k > bestsize {
                    besti = i + 1 - k;
                    bestj = j + 1 - k;
                    bestsize = k;
                }
            }
        }
        j2len = newj2len;
    }
    while besti > alo && bestj > blo && m.a[besti - 1] == m.b[bestj - 1] {
        besti -= 1;
        bestj -= 1;
        bestsize += 1;
    }
    while besti + bestsize < ahi
        && bestj + bestsize < bhi
        && m.a[besti + bestsize] == m.b[bestj + bestsize]
    {
        bestsize += 1;
    }
    (besti, bestj, bestsize)
}

fn matching_blocks(a: &[&str], b: &[&str]) -> Vec<(usize, usize, usize)> {
    let la = a.len();
    let lb = b.len();
    if la == 0 || lb == 0 {
        return vec![(0, 0, 0)];
    }
    let mut b2j: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, item) in b.iter().enumerate() {
        b2j.entry((*item).to_string()).or_default().push(i);
    }
    // Python SequenceMatcher(autojunk=True): lines are never "junk" in the
    // bjunk sense, but popular elements are removed from b2j when len(b)>=200.
    if lb >= 200 {
        let ntest = lb / 100 + 1;
        let popular: Vec<String> = b2j
            .iter()
            .filter(|(_, indices)| indices.len() > ntest)
            .map(|(key, _)| key.clone())
            .collect();
        for key in popular {
            b2j.remove(&key);
        }
    }
    let m = Matcher {
        a,
        b,
        b2j,
        bjunk: Vec::new(),
    };
    let mut blocks: Vec<(usize, usize, usize)> = Vec::new();
    let mut queue: Vec<(usize, usize, usize, usize)> = vec![(0, la, 0, lb)];
    while let Some((alo, ahi, blo, bhi)) = queue.pop() {
        let (i, j, k) = find_longest_match(&m, alo, ahi, blo, bhi);
        if k > 0 {
            blocks.push((i, j, k));
            if alo < i && blo < j {
                queue.push((alo, i, blo, j));
            }
            if i + k < ahi && j + k < bhi {
                queue.push((i + k, ahi, j + k, bhi));
            }
        }
    }
    blocks.sort();
    let mut non_adjacent: Vec<(usize, usize, usize)> = Vec::new();
    let mut i1 = 0usize;
    let mut j1 = 0usize;
    let mut k1 = 0usize;
    for (i2, j2, k2) in blocks {
        if i1 + k1 == i2 && j1 + k1 == j2 {
            k1 += k2;
        } else {
            if k1 > 0 {
                non_adjacent.push((i1, j1, k1));
            }
            i1 = i2;
            j1 = j2;
            k1 = k2;
        }
    }
    if k1 > 0 {
        non_adjacent.push((i1, j1, k1));
    }
    non_adjacent.push((la, lb, 0));
    non_adjacent
}

#[derive(Clone, Debug)]
struct OpCode {
    tag: &'static str,
    i1: usize,
    i2: usize,
    j1: usize,
    j2: usize,
}

fn opcodes(a: &[&str], b: &[&str]) -> Vec<OpCode> {
    let blocks = matching_blocks(a, b);
    let mut answer = Vec::new();
    let mut i = 0usize;
    let mut j = 0usize;
    for (ai, bj, size) in blocks {
        let tag = if i < ai && j < bj {
            Some("replace")
        } else if i < ai {
            Some("delete")
        } else if j < bj {
            Some("insert")
        } else {
            None
        };
        if let Some(tag) = tag {
            answer.push(OpCode {
                tag,
                i1: i,
                i2: ai,
                j1: j,
                j2: bj,
            });
        }
        i = ai + size;
        j = bj + size;
        if size > 0 {
            answer.push(OpCode {
                tag: "equal",
                i1: ai,
                i2: i,
                j1: bj,
                j2: j,
            });
        }
    }
    answer
}

fn grouped_opcodes(a: &[&str], b: &[&str], n: usize) -> Vec<Vec<OpCode>> {
    let mut codes = opcodes(a, b);
    if codes.is_empty() {
        codes.push(OpCode {
            tag: "equal",
            i1: 0,
            i2: 1,
            j1: 0,
            j2: 1,
        });
    }
    if codes[0].tag == "equal" {
        let c = &mut codes[0];
        c.i1 = c.i1.max(c.i2.saturating_sub(n));
        c.j1 = c.j1.max(c.j2.saturating_sub(n));
    }
    if let Some(c) = codes.last_mut() {
        if c.tag == "equal" {
            c.i2 = c.i2.min(c.i1 + n);
            c.j2 = c.j2.min(c.j1 + n);
        }
    }
    let nn = n + n;
    let mut groups = Vec::new();
    let mut group: Vec<OpCode> = Vec::new();
    for mut c in codes {
        if c.tag == "equal" && c.i2 - c.i1 > nn {
            let start_i2 = c.i2;
            let start_j2 = c.j2;
            let orig_i1 = c.i1;
            let orig_j1 = c.j1;
            c.i2 = c.i2.min(orig_i1 + n);
            c.j2 = c.j2.min(orig_j1 + n);
            group.push(c);
            groups.push(std::mem::take(&mut group));
            let trailing = OpCode {
                tag: "equal",
                i1: orig_i1.max(start_i2.saturating_sub(n)),
                i2: start_i2,
                j1: orig_j1.max(start_j2.saturating_sub(n)),
                j2: start_j2,
            };
            group.push(trailing);
            continue;
        }
        group.push(c);
    }
    if !group.is_empty() && !(group.len() == 1 && group[0].tag == "equal") {
        groups.push(group);
    }
    groups
}

fn format_range_unified(start: usize, stop: usize) -> String {
    let mut beginning = start + 1;
    let length = stop.saturating_sub(start);
    if length == 0 {
        beginning = beginning.saturating_sub(1);
    }
    if length == 1 {
        beginning.to_string()
    } else {
        format!("{beginning},{length}")
    }
}

/// `"".join(difflib.unified_diff(a.splitlines(keepends=True),
/// b.splitlines(keepends=True), fromfile=..., tofile=...))`.
pub fn unified_diff(old: &str, new: &str, fromfile: &str, tofile: &str) -> String {
    let old_lines = crate::tools::gov_util::splitlines_keepends_py(old);
    let new_lines = crate::tools::gov_util::splitlines_keepends_py(new);
    let groups = grouped_opcodes(&old_lines, &new_lines, 3);
    let mut out = String::new();
    let mut started = false;
    for group in groups {
        let first = &group[0];
        let last = &group[group.len() - 1];
        if !started {
            started = true;
            out.push_str(&format!("--- {fromfile}\n"));
            out.push_str(&format!("+++ {tofile}\n"));
        }
        out.push_str(&format!(
            "@@ -{} +{} @@\n",
            format_range_unified(first.i1, last.i2),
            format_range_unified(first.j1, last.j2)
        ));
        for c in &group {
            match c.tag {
                "equal" => {
                    for line in &old_lines[c.i1..c.i2] {
                        out.push(' ');
                        out.push_str(line);
                    }
                }
                "replace" => {
                    for line in &old_lines[c.i1..c.i2] {
                        out.push('-');
                        out.push_str(line);
                    }
                    for line in &new_lines[c.j1..c.j2] {
                        out.push('+');
                        out.push_str(line);
                    }
                }
                "delete" => {
                    for line in &old_lines[c.i1..c.i2] {
                        out.push('-');
                        out.push_str(line);
                    }
                }
                "insert" => {
                    for line in &new_lines[c.j1..c.j2] {
                        out.push('+');
                        out.push_str(line);
                    }
                }
                _ => {}
            }
        }
    }
    out
}
