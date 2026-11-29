//! `holtrace_import` — convert a HOLTrace `.50` recording into Tekmerion's
//! `HLRAW1` raw stream.
//!
//! **Not on the native verdict path.**
//!
//! The point of this tool is methodological: HOLTrace records exactly HOL
//! Light's ten primitive inference rules plus axiom, constant-definition and
//! type-definition nodes — the same rule set `src/tools/proof_object.rs`
//! already replays. Converting a `.50` trace to `HLRAW1` therefore lets the two
//! checkers be compared on *identical* evidence instead of on two different
//! derivations of the same theorem.
//!
//! Subcommands:
//!
//! * `scan <trace.50>` — parse the trace and print one JSON line (counts, named
//!   theorems, per-tag inference histogram, estimated raw size).
//! * `convert <trace.50> --theorem NAME --raw OUT [--json J]` — write an
//!   `HLRAW1` stream whose root node is `NAME`, laid out exactly as
//!   `.bench/hol-light-objects/fusion.ml` writes it: one record per inference
//!   line in file order, ids from 0, and a footer with root id, statement,
//!   hypotheses, inference totals and the axiom registry.
//!
//! The conversion is self-checking: a wrong rule order, substitution direction
//! or payload type either makes the native checker refuse a node or makes the
//! replayed root statement differ from the recorded one.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write as IoWrite};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Raw parent marker used by `fusion.ml` (`-1` written as a 32-bit pattern).
const ABSENT: u32 = u32::MAX;

// ---------------------------------------------------------------------------
// The base-32 relative integer encoding (`doc/format.md`, "Integers")
// ---------------------------------------------------------------------------

/// Decode one integer argument at `*pos`, relative to the counter `id`.
///
/// This is a faithful port of `subid_core` in the vendor's
/// `holtrace-verify.c`: `!`…`)` mean `id-1`…`id-10`; other arguments are
/// uppercase base-32 (`0`-`9` then `A`-`V` for 10..31), optionally prefixed with
/// `-` to mean `id - value`; a single space may follow an encoded argument.
fn decode_num(s: &[u8], pos: &mut usize, id: i64) -> Result<i64, String> {
    let start = *pos;
    if *pos >= s.len() {
        return Err("missing numeric argument".into());
    }
    let offset = match s[*pos] {
        b'!' => 1,
        b'@' => 2,
        b'#' => 3,
        b'$' => 4,
        b'%' => 5,
        b'^' => 6,
        b'&' => 7,
        b'*' => 8,
        b'(' => 9,
        b')' => 10,
        _ => 0,
    };
    if offset != 0 {
        *pos += 1;
        return Ok(id - offset);
    }
    let mut negate = false;
    if s[*pos] == b'-' {
        *pos += 1;
        negate = true;
    }
    let mut result: i64 = 0;
    while *pos < s.len() {
        let c = s[*pos];
        let digit = if c.is_ascii_digit() {
            (c - b'0') as i64
        } else if (b'A'..=b'V').contains(&c) {
            (c - b'7') as i64
        } else {
            break;
        };
        result = result * 32 + digit;
        if result > (1i64 << 58) {
            return Err("numeric argument too large".into());
        }
        *pos += 1;
    }
    if *pos < s.len() && s[*pos] == b' ' {
        *pos += 1;
    }
    if *pos == start {
        return Err("non-numeric argument where numeric is expected".into());
    }
    Ok(if negate { id - result } else { result })
}

/// A cursor over one line's arguments.
struct Args<'a> {
    s: &'a [u8],
    pos: usize,
}

impl<'a> Args<'a> {
    fn new(s: &'a [u8]) -> Self {
        Args { s, pos: 0 }
    }

    fn num(&mut self, id: i64) -> Result<i64, String> {
        decode_num(self.s, &mut self.pos, id)
    }

    /// A reference into a table of `count` entries (type/term/theorem ids).
    fn index(&mut self, count: usize, what: &str) -> Result<u32, String> {
        let v = self.num(count as i64)?;
        if v < 0 || v as usize >= count {
            return Err(format!(
                "{what} reference {v} out of range (counter {count})"
            ));
        }
        Ok(v as u32)
    }

    /// The remaining bytes of the line, which are a text argument.
    fn text(&self) -> &'a [u8] {
        &self.s[self.pos..]
    }

    fn at_end(&self) -> bool {
        self.pos >= self.s.len()
    }

    fn eol(&self) -> Result<(), String> {
        if self.pos != self.s.len() {
            Err(format!("extra arguments at byte {}", self.pos))
        } else {
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// Types, terms, rules
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Ty {
    Var(String),
    App(String, Vec<u32>),
}

#[derive(Clone, Debug)]
enum Tm {
    Var(String, u32),
    Const(String, u32),
    Comb(u32, u32),
    Abs(u32, u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Rule {
    Refl,
    Trans,
    MkComb,
    Abs,
    Beta,
    Assume,
    EqMp,
    DeductAntisym,
    InstType,
    Inst,
    Axiom,
    Definition,
    TypeDefAbs,
    TypeDefRep,
}

impl Rule {
    /// The `Rule` discriminant the native checker reads (`Rule::from_u8`).
    fn code(self) -> u8 {
        match self {
            Rule::Refl => 0,
            Rule::Trans => 1,
            Rule::MkComb => 2,
            Rule::Abs => 3,
            Rule::Beta => 4,
            Rule::Assume => 5,
            Rule::EqMp => 6,
            Rule::DeductAntisym => 7,
            Rule::InstType => 8,
            Rule::Inst => 9,
            Rule::Axiom => 10,
            Rule::Definition => 11,
            Rule::TypeDefAbs => 12,
            Rule::TypeDefRep => 13,
        }
    }
}

/// The `.50` tag this rule is reached from.
fn rule_tag(r: Rule) -> u8 {
    match r {
        Rule::Refl => b'R',
        Rule::Trans => b'V',
        Rule::MkComb => b'E',
        Rule::Abs => b'F',
        Rule::Beta => b'B',
        Rule::Assume => b'U',
        Rule::EqMp => b'P',
        Rule::DeductAntisym => b'Z',
        Rule::InstType => b'T',
        Rule::Inst => b'S',
        Rule::Axiom => b'X',
        Rule::Definition => b'C',
        Rule::TypeDefAbs => b'A',
        Rule::TypeDefRep => b'D',
    }
}

/// One emitted node, kept as metadata for reachability and statistics.
struct NodeMeta {
    _rule: Rule,
    p0: u32,
    p1: u32,
    _plen: u32,
}

struct Typedef {
    /// The theorem proving the existence witness `P x`; both halves of the
    /// extension hang off it (`fusion.ml`: `ensure_node asl c i`).
    witness: u32,
    tyname: String,
    absname: String,
    repname: String,
}

// ---------------------------------------------------------------------------
// Raw-stream encoding (`fusion.ml`: `put_u8`, `put_u32`, `put_str`, `put_type`,
// `put_term`, `po_emit`)
// ---------------------------------------------------------------------------

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_be_bytes());
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    put_u32(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

/// Encode a type.  Iterative so a deeply nested type cannot overflow the stack.
fn encode_type(types: &[Ty], id: u32, out: &mut Vec<u8>) {
    enum Job {
        Ty(u32),
    }
    let mut stack = vec![Job::Ty(id)];
    while let Some(Job::Ty(t)) = stack.pop() {
        match &types[t as usize] {
            Ty::Var(n) => {
                out.push(0);
                put_str(out, n);
            }
            Ty::App(n, args) => {
                out.push(1);
                put_str(out, n);
                put_u32(out, args.len() as u32);
                for a in args.iter().rev() {
                    stack.push(Job::Ty(*a));
                }
            }
        }
    }
}

/// Encode a term (and the types it carries).  Iterative for the same reason.
fn encode_term(types: &[Ty], terms: &[Tm], id: u32, out: &mut Vec<u8>) {
    enum Job {
        Tm(u32),
        Ty(u32),
    }
    let mut stack = vec![Job::Tm(id)];
    while let Some(job) = stack.pop() {
        match job {
            Job::Ty(t) => encode_type(types, t, out),
            Job::Tm(t) => match &terms[t as usize] {
                Tm::Var(n, ty) => {
                    out.push(0);
                    put_str(out, n);
                    stack.push(Job::Ty(*ty));
                }
                Tm::Const(n, ty) => {
                    out.push(1);
                    put_str(out, n);
                    stack.push(Job::Ty(*ty));
                }
                Tm::Comb(f, x) => {
                    out.push(2);
                    stack.push(Job::Tm(*x));
                    stack.push(Job::Tm(*f));
                }
                Tm::Abs(v, b) => {
                    out.push(3);
                    stack.push(Job::Tm(*b));
                    stack.push(Job::Tm(*v));
                }
            },
        }
    }
}

/// FNV-1a over a string, formatted like `fusion.ml`'s `digest_of_string`.
fn fnv1a32(s: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(16_777_619);
    }
    format!("{h:08x}")
}

// ---------------------------------------------------------------------------
// The parser / converter
// ---------------------------------------------------------------------------

struct Builder {
    types: Vec<Ty>,
    type_size: Vec<u64>,
    terms: Vec<Tm>,
    term_size: Vec<u64>,
    /// `thm_node[t]` is the node bound by the last inference before theorem `t`.
    thm_node: Vec<u32>,
    thm_concl: Vec<u32>,
    thm_hyp_start: Vec<u32>,
    hyps: Vec<u32>,
    typedefs: Vec<Typedef>,
    nodes: Vec<NodeMeta>,
    names: Vec<(u32, String)>,
    hist: BTreeMap<u8, u64>,
    /// Term ids of the `X` nodes, in file order.
    axiom_terms: Vec<u32>,
    payload_bytes: u64,
    max_payload: u64,
    inf_total: u64,
    last_inf: Option<u32>,
    /// `None` for `scan`; the sink for `convert`.
    out: Option<BufWriter<File>>,
    /// Reused payload buffer for node records.
    payload: Vec<u8>,
}

fn io_err(e: std::io::Error) -> String {
    e.to_string()
}

impl Builder {
    fn new(out: Option<File>) -> Self {
        Builder {
            types: Vec::new(),
            type_size: Vec::new(),
            terms: Vec::new(),
            term_size: Vec::new(),
            thm_node: Vec::new(),
            thm_concl: Vec::new(),
            thm_hyp_start: Vec::new(),
            hyps: Vec::new(),
            typedefs: Vec::new(),
            nodes: Vec::new(),
            names: Vec::new(),
            hist: BTreeMap::new(),
            axiom_terms: Vec::new(),
            payload_bytes: 0,
            max_payload: 0,
            inf_total: 0,
            last_inf: None,
            out: out.map(|f| BufWriter::with_capacity(1 << 20, f)),
            payload: Vec::new(),
        }
    }

    fn add_type(&mut self, ty: Ty) -> u32 {
        let size = match &ty {
            Ty::Var(n) => 1 + 4 + n.len() as u64,
            Ty::App(n, args) => {
                1 + 4
                    + n.len() as u64
                    + 4
                    + args
                        .iter()
                        .map(|a| self.type_size[*a as usize])
                        .sum::<u64>()
            }
        };
        let id = self.types.len() as u32;
        self.types.push(ty);
        self.type_size.push(size);
        id
    }

    fn add_term(&mut self, tm: Tm) -> u32 {
        let size = match &tm {
            Tm::Var(n, ty) | Tm::Const(n, ty) => {
                1 + 4 + n.len() as u64 + self.type_size[*ty as usize]
            }
            Tm::Comb(f, x) => 1 + self.term_size[*f as usize] + self.term_size[*x as usize],
            Tm::Abs(v, b) => 1 + self.term_size[*v as usize] + self.term_size[*b as usize],
        };
        let id = self.terms.len() as u32;
        self.terms.push(tm);
        self.term_size.push(size);
        id
    }

    fn term_len(&self, t: u32) -> u32 {
        self.term_size[t as usize] as u32
    }

    fn thm_node_of(&self, th: u32) -> u32 {
        self.thm_node[th as usize]
    }

    /// Open a node record (header first, payload streamed by the caller).
    fn open_node(&mut self, rule: Rule, p0: u32, p1: u32, plen: u32) -> Result<u32, String> {
        let id = self.nodes.len() as u32;
        self.nodes.push(NodeMeta {
            _rule: rule,
            p0,
            p1,
            _plen: plen,
        });
        self.payload_bytes += plen as u64;
        self.max_payload = self.max_payload.max(plen as u64);
        *self.hist.entry(rule_tag(rule)).or_insert(0) += 1;
        self.inf_total += 1;
        self.last_inf = Some(id);
        if let Some(w) = self.out.as_mut() {
            let mut head = [0u8; 18];
            head[0] = 1;
            head[1..5].copy_from_slice(&(13u32 + plen).to_be_bytes());
            head[5] = rule.code();
            head[6..10].copy_from_slice(&p0.to_be_bytes());
            head[10..14].copy_from_slice(&p1.to_be_bytes());
            head[14..18].copy_from_slice(&plen.to_be_bytes());
            w.write_all(&head).map_err(io_err)?;
        }
        Ok(id)
    }

    /// Finish a node whose payload was built in `self.payload`.
    fn write_payload(&mut self) -> Result<(), String> {
        if let Some(w) = self.out.as_mut() {
            w.write_all(&self.payload).map_err(io_err)?;
        }
        self.payload.clear();
        Ok(())
    }

    fn parse_line(&mut self, line: &[u8]) -> Result<(), String> {
        if line.is_empty() {
            return Err("blank line".into());
        }
        let tag = line[0];
        let mut a = Args::new(&line[1..]);
        match tag {
            b'a' => {
                if a.at_end() {
                    return Err("type variable with empty name".into());
                }
                let name = String::from_utf8_lossy(a.text()).into_owned();
                self.add_type(Ty::Var(name));
            }
            b'b' => {
                let arity = a.num(-1)?;
                if arity < 0 {
                    return Err("negative type arity".into());
                }
                let ntypes = self.types.len();
                let mut args = Vec::with_capacity(arity as usize);
                for _ in 0..arity {
                    args.push(a.index(ntypes, "type")?);
                }
                if a.at_end() {
                    return Err("type constructor with empty name".into());
                }
                let name = String::from_utf8_lossy(a.text()).into_owned();
                self.add_type(Ty::App(name, args));
            }
            b'c' => {
                let ntypes = self.types.len();
                let ty = a.index(ntypes, "type")?;
                if a.at_end() {
                    return Err("constant with empty name".into());
                }
                let name = String::from_utf8_lossy(a.text()).into_owned();
                self.add_term(Tm::Const(name, ty));
            }
            b'd' => {
                let ntypes = self.types.len();
                let ty = a.index(ntypes, "type")?;
                if a.at_end() {
                    return Err("variable with empty name".into());
                }
                let name = String::from_utf8_lossy(a.text()).into_owned();
                self.add_term(Tm::Var(name, ty));
            }
            b'e' => {
                let ntypes = self.types.len();
                let nterms = self.terms.len();
                let _ty = a.index(ntypes, "type")?;
                let f = a.index(nterms, "term")?;
                let x = a.index(nterms, "term")?;
                a.eol()?;
                self.add_term(Tm::Comb(f, x));
            }
            b'f' => {
                let ntypes = self.types.len();
                let nterms = self.terms.len();
                let _ty = a.index(ntypes, "type")?;
                let v = a.index(nterms, "term")?;
                let b = a.index(nterms, "term")?;
                a.eol()?;
                self.add_term(Tm::Abs(v, b));
            }
            b't' => {
                let nterms = self.terms.len();
                let mut args = Vec::new();
                while !a.at_end() {
                    args.push(a.index(nterms, "term")?);
                }
                let concl = args.pop().ok_or("theorem with no conclusion")?;
                let node = self.last_inf.ok_or("theorem without preceding inference")?;
                self.thm_node.push(node);
                self.thm_concl.push(concl);
                self.thm_hyp_start.push(self.hyps.len() as u32);
                self.hyps.extend_from_slice(&args);
            }
            b'R' | b'B' | b'U' | b'X' => {
                let nterms = self.terms.len();
                let t = a.index(nterms, "term")?;
                a.eol()?;
                let rule = match tag {
                    b'R' => Rule::Refl,
                    b'B' => Rule::Beta,
                    b'U' => Rule::Assume,
                    _ => Rule::Axiom,
                };
                let plen = self.term_len(t);
                self.open_node(rule, ABSENT, ABSENT, plen)?;
                if rule == Rule::Axiom {
                    self.axiom_terms.push(t);
                }
                encode_term(&self.types, &self.terms, t, &mut self.payload);
                self.write_payload()?;
            }
            b'C' => {
                let nterms = self.terms.len();
                let t = a.index(nterms, "term")?;
                if a.at_end() {
                    return Err("definition with empty name".into());
                }
                // `finalize` and the checker both require `Var(n,ty) = r`, and
                // the trace's trailing text is that variable's name.
                let name = String::from_utf8_lossy(a.text()).into_owned();
                match &self.terms[t as usize] {
                    Tm::Comb(eq, _) => match &self.terms[*eq as usize] {
                        Tm::Comb(e, lhs) => {
                            match &self.terms[*e as usize] {
                                Tm::Const(n, _) if n == "=" => {}
                                _ => return Err("definition left side is not an equation".into()),
                            }
                            match &self.terms[*lhs as usize] {
                                Tm::Var(vn, _) if vn == &name => {}
                                Tm::Var(vn, _) => {
                                    return Err(format!(
                                        "definition name {name} disagrees with variable {vn}"
                                    ))
                                }
                                _ => return Err("definition left side is not a variable".into()),
                            }
                        }
                        _ => return Err("definition is not an equation".into()),
                    },
                    _ => return Err("definition is not an equation".into()),
                }
                let plen = self.term_len(t);
                self.open_node(Rule::Definition, ABSENT, ABSENT, plen)?;
                encode_term(&self.types, &self.terms, t, &mut self.payload);
                self.write_payload()?;
            }
            b'F' => {
                let nterms = self.terms.len();
                let nthms = self.thm_node.len();
                let v = a.index(nterms, "term")?;
                let th = a.index(nthms, "theorem")?;
                a.eol()?;
                let p0 = self.thm_node_of(th);
                let plen = self.term_len(v);
                self.open_node(Rule::Abs, p0, ABSENT, plen)?;
                encode_term(&self.types, &self.terms, v, &mut self.payload);
                self.write_payload()?;
            }
            b'E' | b'P' | b'V' | b'Z' => {
                let nthms = self.thm_node.len();
                let th = a.index(nthms, "theorem")?;
                let th2 = a.index(nthms, "theorem")?;
                a.eol()?;
                let (p0, p1) = (self.thm_node_of(th), self.thm_node_of(th2));
                let rule = match tag {
                    b'E' => Rule::MkComb,
                    b'P' => Rule::EqMp,
                    b'V' => Rule::Trans,
                    _ => Rule::DeductAntisym,
                };
                self.open_node(rule, p0, p1, 0)?;
            }
            b'S' => {
                let nterms = self.terms.len();
                let nthms = self.thm_node.len();
                let th = a.index(nthms, "theorem")?;
                // Pairs are `old new` in the trace but `new old` on the wire:
                // HOL Light's `INST` substitution list is `(t,v)`.  The vendor's
                // reader keeps the first binding of each variable; so do we.
                let mut pairs: Vec<(u32, u32)> = Vec::new();
                while !a.at_end() {
                    let from = a.index(nterms, "term")?;
                    if a.at_end() {
                        return Err("INST: odd number of term arguments".into());
                    }
                    let to = a.index(nterms, "term")?;
                    if pairs.iter().any(|(_, f)| *f == from) {
                        continue;
                    }
                    pairs.push((to, from));
                }
                let plen: u32 = 4 + pairs
                    .iter()
                    .map(|(t, f)| self.term_len(*t) + self.term_len(*f))
                    .sum::<u32>();
                let p0 = self.thm_node_of(th);
                self.open_node(Rule::Inst, p0, ABSENT, plen)?;
                put_u32(&mut self.payload, pairs.len() as u32);
                for (t, f) in &pairs {
                    encode_term(&self.types, &self.terms, *t, &mut self.payload);
                    encode_term(&self.types, &self.terms, *f, &mut self.payload);
                }
                self.write_payload()?;
            }
            b'T' => {
                let ntypes = self.types.len();
                let nthms = self.thm_node.len();
                let th = a.index(nthms, "theorem")?;
                let mut pairs: Vec<(u32, u32)> = Vec::new();
                while !a.at_end() {
                    let from = a.index(ntypes, "type")?;
                    if a.at_end() {
                        return Err("INST_TYPE: odd number of type arguments".into());
                    }
                    let to = a.index(ntypes, "type")?;
                    if pairs.iter().any(|(_, f)| *f == from) {
                        continue;
                    }
                    pairs.push((to, from));
                }
                let plen: u32 = 4 + pairs
                    .iter()
                    .map(|(t, f)| {
                        self.type_size[*t as usize] as u32 + self.type_size[*f as usize] as u32
                    })
                    .sum::<u32>();
                let p0 = self.thm_node_of(th);
                self.open_node(Rule::InstType, p0, ABSENT, plen)?;
                put_u32(&mut self.payload, pairs.len() as u32);
                for (t, f) in &pairs {
                    encode_type(&self.types, *t, &mut self.payload);
                    encode_type(&self.types, *f, &mut self.payload);
                }
                self.write_payload()?;
            }
            b'A' => {
                let ntypes = self.types.len();
                let nterms = self.terms.len();
                let nthms = self.thm_node.len();
                let _reptype = a.index(ntypes, "type")?;
                let _repprop = a.index(nterms, "term")?;
                let th = a.index(nthms, "theorem")?;
                let text = String::from_utf8_lossy(a.text()).into_owned();
                let parts: Vec<&str> = text.split(']').collect();
                if parts.len() < 5 || !parts[0].is_empty() || !parts[parts.len() - 1].is_empty() {
                    return Err(format!("TYPE_DEFINITION: misformatted arguments {text}"));
                }
                let tyname = parts[1].to_string();
                let absname = parts[2].to_string();
                let repname = parts[3].to_string();
                let p0 = self.thm_node_of(th);
                let plen = 1
                    + 4
                    + tyname.len() as u32
                    + 4
                    + absname.len() as u32
                    + 4
                    + repname.len() as u32;
                self.typedefs.push(Typedef {
                    witness: th,
                    tyname: tyname.clone(),
                    absname: absname.clone(),
                    repname: repname.clone(),
                });
                self.open_node(Rule::TypeDefAbs, p0, ABSENT, plen)?;
                self.payload.push(0);
                put_str(&mut self.payload, &tyname);
                put_str(&mut self.payload, &absname);
                put_str(&mut self.payload, &repname);
                self.write_payload()?;
            }
            b'D' => {
                let ntypes = self.typedefs.len();
                let td = a.index(ntypes, "typedef")?;
                a.eol()?;
                let (witness, tyname, absname, repname) = {
                    let t = &self.typedefs[td as usize];
                    (
                        t.witness,
                        t.tyname.clone(),
                        t.absname.clone(),
                        t.repname.clone(),
                    )
                };
                let p0 = self.thm_node_of(witness);
                let plen = 1
                    + 4
                    + tyname.len() as u32
                    + 4
                    + absname.len() as u32
                    + 4
                    + repname.len() as u32;
                self.open_node(Rule::TypeDefRep, p0, ABSENT, plen)?;
                self.payload.push(1);
                put_str(&mut self.payload, &tyname);
                put_str(&mut self.payload, &absname);
                put_str(&mut self.payload, &repname);
                self.write_payload()?;
            }
            b'/' => {
                let nthms = self.thm_node.len();
                let th = a.index(nthms, "theorem")?;
                if a.at_end() {
                    return Err("theorem name is empty".into());
                }
                let name = String::from_utf8_lossy(a.text()).into_owned();
                self.names.push((th, name));
            }
            b',' | b';' => {
                // ProofTrace bookkeeping: no effect on the derivation stream.
            }
            other => return Err(format!("unrecognized tag {}", other as char)),
        }
        Ok(())
    }

    fn thm_hyp_range(&self, th: usize) -> (usize, usize) {
        let start = self.thm_hyp_start[th] as usize;
        let end = if th + 1 < self.thm_hyp_start.len() {
            self.thm_hyp_start[th + 1] as usize
        } else {
            self.hyps.len()
        };
        (start, end)
    }

    fn reachable_from(&self, root: u32) -> Result<Vec<bool>, String> {
        let n = self.nodes.len();
        if root as usize >= n {
            return Err(format!("root node {root} out of range"));
        }
        let mut reach = vec![false; n];
        reach[root as usize] = true;
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let m = &self.nodes[id as usize];
            for p in [m.p0, m.p1] {
                if p == ABSENT {
                    continue;
                }
                if p as usize >= n || p >= id {
                    return Err(format!("node {id} names parent {p} (not earlier)"));
                }
                if !reach[p as usize] {
                    reach[p as usize] = true;
                    stack.push(p);
                }
            }
        }
        Ok(reach)
    }

    /// `fusion.ml`'s `canonical_term_string`, used only for the axiom table.
    fn canon_term(&self, id: u32, out: &mut String) {
        fn ty_str(types: &[Ty], id: u32, out: &mut String) {
            match &types[id as usize] {
                Ty::Var(v) => {
                    out.push('\'');
                    out.push_str(v);
                }
                Ty::App(f, args) if args.is_empty() => out.push_str(f),
                Ty::App(f, args) => {
                    out.push('(');
                    out.push_str(f);
                    for a in args {
                        out.push(' ');
                        ty_str(types, *a, out);
                    }
                    out.push(')');
                }
            }
        }
        fn term_str(types: &[Ty], terms: &[Tm], id: u32, out: &mut String) {
            match &terms[id as usize] {
                Tm::Var(s, ty) | Tm::Const(s, ty) => {
                    out.push_str(s);
                    out.push(':');
                    ty_str(types, *ty, out);
                }
                Tm::Comb(f, x) => {
                    out.push('(');
                    term_str(types, terms, *f, out);
                    out.push(' ');
                    term_str(types, terms, *x, out);
                    out.push(')');
                }
                Tm::Abs(v, b) => match &terms[*v as usize] {
                    Tm::Var(s, ty) => {
                        out.push_str("(\\");
                        out.push_str(s);
                        out.push(':');
                        ty_str(types, *ty, out);
                        out.push_str(". ");
                        term_str(types, terms, *b, out);
                        out.push(')');
                    }
                    _ => {
                        out.push_str("(\\_.");
                        term_str(types, terms, *b, out);
                        out.push(')');
                    }
                },
            }
        }
        term_str(&self.types, &self.terms, id, out);
    }
}

// ---------------------------------------------------------------------------
// JSON helpers
// ---------------------------------------------------------------------------

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn json_array(items: &[String]) -> String {
    let mut s = String::from("[");
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push('"');
        s.push_str(&json_str(it));
        s.push('"');
    }
    s.push(']');
    s
}

fn hist_json(hist: &BTreeMap<u8, u64>) -> String {
    let mut s = String::from("{");
    for (i, (tag, n)) in hist.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push('"');
        s.push(*tag as char);
        s.push_str(&format!("\":{n}"));
    }
    s.push('}');
    s
}

fn peak_rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(0)
}

/// Split into lines (without the terminating LF).
fn split_lines(data: &[u8]) -> Result<Vec<&[u8]>, String> {
    if data.last() != Some(&b'\n') {
        return Err("subsequent partial final line".into());
    }
    let mut lines = Vec::new();
    let mut start = 0;
    for (i, &b) in data.iter().enumerate() {
        if b == b'\n' {
            lines.push(&data[start..i]);
            start = i + 1;
        } else if !(32..=126).contains(&b) {
            return Err(format!("byte {b} at {i} is not printable ASCII"));
        }
    }
    Ok(lines)
}

fn parse_trace(path: &Path, out: Option<File>) -> Result<(Builder, u64, u64), String> {
    let data = std::fs::read(path).map_err(io_err)?;
    let lines = split_lines(&data)?;
    if lines.first().copied() != Some(&b"HOLTrace 1"[..]) {
        return Err("input does not start with HOLTrace 1".into());
    }
    let mut b = Builder::new(out);
    for (i, line) in lines.iter().enumerate().skip(1) {
        b.parse_line(line)
            .map_err(|e| format!("line {}: {e}", i + 1))?;
    }
    Ok((b, data.len() as u64, lines.len() as u64))
}

// ---------------------------------------------------------------------------
// Subcommands
// ---------------------------------------------------------------------------

fn cmd_scan(path: &Path) -> Result<String, String> {
    let (b, bytes, lines) = parse_trace(path, None)?;
    let named: Vec<String> = b.names.iter().map(|(_, n)| n.clone()).collect();
    let raw_bytes = 8 + 17 * b.nodes.len() as u64 + b.payload_bytes;
    Ok(format!(
        "{{\"bytes\":{},\"lines\":{},\"types\":{},\"terms\":{},\"infs\":{},\"thms\":{},\"typedefs\":{},\"named\":{},\"named_theorems\":{},\"rule_histogram\":{},\"raw_nodes\":{},\"raw_payload_bytes\":{},\"raw_bytes_estimate\":{},\"max_payload\":{}}}",
        bytes,
        lines,
        b.types.len(),
        b.terms.len(),
        b.inf_total,
        b.thm_node.len(),
        b.typedefs.len(),
        b.names.len(),
        json_array(&named),
        hist_json(&b.hist),
        b.nodes.len(),
        b.payload_bytes,
        raw_bytes,
        b.max_payload,
    ))
}

fn cmd_convert(path: &Path, theorem: &str, raw_path: &Path) -> Result<String, String> {
    let t0 = std::time::Instant::now();
    let mut file = File::create(raw_path).map_err(io_err)?;
    file.write_all(b"HLRAW1\n").map_err(io_err)?;
    let (mut b, _bytes, _lines) = parse_trace(path, Some(file))?;

    // Resolve the named theorem.  Names are unique by format rule; a duplicate
    // naming two different theorems is an error rather than a silent choice.
    let mut root_thm: Option<u32> = None;
    for (th, name) in &b.names {
        if name == theorem {
            match root_thm {
                None => root_thm = Some(*th),
                Some(prev) if prev == *th => {}
                Some(_) => return Err(format!("theorem name {theorem} is ambiguous")),
            }
        }
    }
    let root_thm = root_thm.ok_or_else(|| format!("no theorem named {theorem} in the trace"))?;
    let root_node = b.thm_node[root_thm as usize];
    let (hstart, hend) = b.thm_hyp_range(root_thm as usize);
    let hyps: Vec<u32> = b.hyps[hstart..hend].to_vec();
    let concl = b.thm_concl[root_thm as usize];
    let reach = b.reachable_from(root_node)?;
    let reachable = reach.iter().filter(|r| **r).count();

    // Axiom registry, in `fusion.ml`'s `(id, digest, text)` layout.
    let mut table: Vec<(u32, String, String)> = Vec::new();
    for (i, t) in b.axiom_terms.iter().enumerate() {
        let mut text = String::new();
        b.canon_term(*t, &mut text);
        let dg = fnv1a32(&text);
        table.push((i as u32 + 1, dg, text));
    }

    // Footer, in `proof_export`'s layout.
    let mut foot: Vec<u8> = Vec::new();
    put_str(&mut foot, theorem);
    put_u32(&mut foot, root_node);
    put_u32(&mut foot, hyps.len() as u32);
    for h in &hyps {
        encode_term(&b.types, &b.terms, *h, &mut foot);
    }
    encode_term(&b.types, &b.terms, concl, &mut foot);
    put_u32(&mut foot, b.inf_total as u32);
    put_u32(&mut foot, 0);
    put_u32(&mut foot, b.nodes.len() as u32);
    put_u32(&mut foot, table.len() as u32);
    for (id, dg, txt) in &table {
        put_u32(&mut foot, *id);
        put_str(&mut foot, dg);
        put_str(&mut foot, txt);
    }

    if let Some(w) = b.out.as_mut() {
        w.write_all(&[2]).map_err(io_err)?;
        w.write_all(&(foot.len() as u32).to_be_bytes())
            .map_err(io_err)?;
        w.write_all(&foot).map_err(io_err)?;
        w.flush().map_err(io_err)?;
    }
    let nodes = b.nodes.len();
    let infs = b.inf_total;
    let (ntypes, nterms, nthms, ntypedefs) = (
        b.types.len(),
        b.terms.len(),
        b.thm_node.len(),
        b.typedefs.len(),
    );
    let payload_bytes = b.payload_bytes;
    let max_payload = b.max_payload;
    let naxioms = table.len();
    drop(b);

    let raw_bytes = std::fs::metadata(raw_path).map_err(io_err)?.len();
    let wall_ms = t0.elapsed().as_millis();
    Ok(format!(
        "{{\"theorem\":\"{}\",\"raw\":\"{}\",\"raw_bytes\":{},\"nodes\":{},\"reachable_nodes\":{},\"root_node\":{},\"root_hyps\":{},\"types\":{},\"terms\":{},\"thms\":{},\"typedefs\":{},\"infs\":{},\"axioms\":{},\"payload_bytes\":{},\"max_payload\":{},\"wall_ms\":{},\"peak_rss_kb\":{}}}",
        json_str(theorem),
        json_str(&raw_path.display().to_string()),
        raw_bytes,
        nodes,
        reachable,
        root_node,
        hyps.len(),
        ntypes,
        nterms,
        nthms,
        ntypedefs,
        infs,
        naxioms,
        payload_bytes,
        max_payload,
        wall_ms,
        peak_rss_kb(),
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "usage:\n  holtrace_import scan <trace.50>\n  holtrace_import convert <trace.50> --theorem NAME --raw OUT [--json J]"
        );
        return ExitCode::from(2);
    }
    match args[1].as_str() {
        "scan" => {
            if args.len() != 3 {
                eprintln!("usage: holtrace_import scan <trace.50>");
                return ExitCode::from(2);
            }
            match cmd_scan(Path::new(&args[2])) {
                Ok(s) => {
                    println!("SCANNED {s}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("scan: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "convert" => {
            let trace = PathBuf::from(&args[2]);
            let mut theorem = None;
            let mut raw = None;
            let mut json = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--theorem" => {
                        i += 1;
                        theorem = args.get(i).cloned();
                    }
                    "--raw" => {
                        i += 1;
                        raw = args.get(i).map(PathBuf::from);
                    }
                    "--json" => {
                        i += 1;
                        json = args.get(i).map(PathBuf::from);
                    }
                    other => {
                        eprintln!("unknown argument {other}");
                        return ExitCode::from(2);
                    }
                }
                i += 1;
            }
            let (Some(theorem), Some(raw)) = (theorem, raw) else {
                eprintln!("convert needs --theorem NAME and --raw OUT");
                return ExitCode::from(2);
            };
            match cmd_convert(&trace, &theorem, &raw) {
                Ok(s) => {
                    if let Some(p) = json {
                        if let Err(e) = std::fs::write(&p, format!("{s}\n")) {
                            eprintln!("convert: cannot write {}: {e}", p.display());
                            return ExitCode::FAILURE;
                        }
                    }
                    println!("CONVERTED {s}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("convert: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        other => {
            eprintln!("unknown subcommand {other}");
            ExitCode::from(2)
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static CTR: AtomicUsize = AtomicUsize::new(0);

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "holtrace-import-{}-{}-{}",
            std::process::id(),
            CTR.fetch_add(1, Ordering::SeqCst),
            tag
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The documented examples from `doc/format.md`, all relative to n = 10000.
    #[test]
    fn decodes_documented_examples() {
        let n = 10_000i64;
        let cases: &[(&str, i64)] = &[
            ("0", 0),
            ("9", 9),
            ("A", 10),
            ("V", 31),
            ("10", 32),
            ("VV", 1023),
            ("100", 1024),
            ("8OG", 8976),
            ("-VV", 8977),
            ("-10", 9968),
            ("-V", 9969),
            ("-B", 9989),
            (")", 9990),
            ("!", 9999),
            ("9OG", 10000),
            ("9OH", 10001),
        ];
        for (text, want) in cases {
            let mut pos = 0;
            let got =
                decode_num(text.as_bytes(), &mut pos, n).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert_eq!(got, *want, "{text}");
            assert_eq!(pos, text.len(), "{text}: all bytes consumed");
        }
    }

    /// Relative boundary cases and the argument separator.
    #[test]
    fn decodes_relative_boundaries() {
        let mut pos = 0;
        assert_eq!(decode_num(b"!", &mut pos, 5).unwrap(), 4);
        assert_eq!(pos, 1);

        // A space after an encoded argument is consumed, as in the C reader.
        let mut pos = 0;
        assert_eq!(decode_num(b"10 4", &mut pos, 100).unwrap(), 32);
        assert_eq!(pos, 3);
        assert_eq!(decode_num(b"10 4", &mut pos, 100).unwrap(), 4);
        assert_eq!(pos, 4);

        // `id - 10` is negative for a counter below 10: the table check in
        // `Args::index` is what refuses it, exactly as `subid` does.
        let mut a = Args::new(b")");
        assert!(a.index(5, "type").is_err());
        // A reference is in range only while it is below the counter.
        let mut a = Args::new(b"4");
        assert_eq!(a.index(5, "type").unwrap(), 4);
        let mut a = Args::new(b"5");
        assert!(a.index(5, "type").is_err());
        // A bare `-` decodes as the counter itself, which is out of range.
        let mut a = Args::new(b"-");
        assert!(a.index(7, "term").is_err());
        // A missing argument is an error, not 0.
        let mut a = Args::new(b"");
        assert!(a.num(-1).is_err());
    }

    const MINI: &str = "HOLTrace 1
b0bool
b2!!fun
b2@!fun
c!=
d#x
e@@!
e#!@
e@$!
e#!@
R#
t!
/!X_EQ_X
";

    /// Type/term construction on a hand-written trace, including the exact
    /// wire encoding of the operands.
    #[test]
    fn mini_trace_tables_and_encoding() {
        let data = MINI.as_bytes();
        let lines = split_lines(data).unwrap();
        let mut b = Builder::new(None);
        for (i, line) in lines.iter().enumerate().skip(1) {
            b.parse_line(line)
                .unwrap_or_else(|e| panic!("line {}: {e}", i + 1));
        }

        assert_eq!(b.types.len(), 3);
        assert_eq!(b.terms.len(), 6);
        assert_eq!(b.thm_node.len(), 1);
        assert_eq!(b.inf_total, 1);
        assert_eq!(b.names, vec![(0u32, "X_EQ_X".to_string())]);

        match &b.types[0] {
            Ty::App(n, args) => {
                assert_eq!(n, "bool");
                assert!(args.is_empty());
            }
            _ => panic!("type 0 is not bool"),
        }
        match &b.types[2] {
            Ty::App(n, args) => {
                assert_eq!(n, "fun");
                assert_eq!(args.len(), 2);
                assert_eq!(args[0], 0);
                match &b.types[args[1] as usize] {
                    Ty::App(n2, a2) => {
                        assert_eq!(n2, "fun");
                        assert_eq!(a2, &vec![0, 0]);
                    }
                    _ => panic!("type 2 argument is not a function type"),
                }
            }
            _ => panic!("type 2 is not fun"),
        }

        // term 0 is `= : bool->bool->bool`
        match &b.terms[0] {
            Tm::Const(n, ty) => {
                assert_eq!(n, "=");
                assert_eq!(*ty, 2);
            }
            _ => panic!("term 0 is not `=`"),
        }
        // term 1 is `x : bool`
        match &b.terms[1] {
            Tm::Var(n, ty) => {
                assert_eq!(n, "x");
                assert_eq!(*ty, 0);
            }
            _ => panic!("term 1 is not x"),
        }
        assert!(matches!(&b.terms[2], Tm::Comb(0, 1)));
        assert!(matches!(&b.terms[3], Tm::Comb(2, 1)));
        // term 4 = Comb(term0, term3) is `=(x=x)` : bool->bool; term 5 =
        // Comb(term4, term3) is `(x=x) = (x=x)`, the REFL result and the
        // recorded theorem statement.
        assert!(matches!(&b.terms[4], Tm::Comb(0, 3)));
        assert!(matches!(&b.terms[5], Tm::Comb(4, 3)));
        // The REFL is on term 3 (`x=x`); its conclusion is term 5
        // (`(x=x) = (x=x)`), which is the recorded theorem statement.
        assert_eq!(b.thm_concl[0], 5);

        // `bool` is a type constructor application (`b` line): tag 1, name,
        // arity 0.  (`a` lines, tag 0, are the type *variables*.)
        fn wstr(v: &mut Vec<u8>, s: &str) {
            v.extend_from_slice(&(s.len() as u32).to_be_bytes());
            v.extend_from_slice(s.as_bytes());
        }
        fn w32(v: &mut Vec<u8>, n: u32) {
            v.extend_from_slice(&n.to_be_bytes());
        }
        fn bool_t(v: &mut Vec<u8>) {
            v.push(1);
            wstr(v, "bool");
            w32(v, 0);
        }
        fn ty1(v: &mut Vec<u8>) {
            v.push(1);
            wstr(v, "fun");
            w32(v, 2);
            bool_t(v);
            bool_t(v);
        }
        fn ty2(v: &mut Vec<u8>) {
            v.push(1);
            wstr(v, "fun");
            w32(v, 2);
            bool_t(v);
            ty1(v);
        }

        let mut out = Vec::new();
        encode_type(&b.types, 0, &mut out);
        let mut want = Vec::new();
        bool_t(&mut want);
        assert_eq!(out, want);

        let mut out = Vec::new();
        encode_type(&b.types, 1, &mut out);
        let mut want = Vec::new();
        ty1(&mut want);
        assert_eq!(out, want);

        // term 5 = Comb(term4, term3), built bottom-up with literal bytes.
        let mut t0 = Vec::new();
        t0.push(1);
        wstr(&mut t0, "=");
        ty2(&mut t0);
        let mut t1 = Vec::new();
        t1.push(0);
        wstr(&mut t1, "x");
        bool_t(&mut t1);
        let mut t2 = Vec::new();
        t2.push(2);
        t2.extend_from_slice(&t0);
        t2.extend_from_slice(&t1);
        let mut t3 = Vec::new();
        t3.push(2);
        t3.extend_from_slice(&t2);
        t3.extend_from_slice(&t1);
        let mut t4 = Vec::new();
        t4.push(2);
        t4.extend_from_slice(&t0);
        t4.extend_from_slice(&t3);
        let mut t5 = Vec::new();
        t5.push(2);
        t5.extend_from_slice(&t4);
        t5.extend_from_slice(&t3);

        let mut out = Vec::new();
        encode_term(&b.types, &b.terms, 5, &mut out);
        assert_eq!(out, t5);

        // The cached sizes must agree with the encoder byte for byte.
        for t in 0..b.terms.len() as u32 {
            let mut bytes = Vec::new();
            encode_term(&b.types, &b.terms, t, &mut bytes);
            assert_eq!(bytes.len() as u64, b.term_size[t as usize], "term {t}");
        }
        for t in 0..b.types.len() as u32 {
            let mut bytes = Vec::new();
            encode_type(&b.types, t, &mut bytes);
            assert_eq!(bytes.len() as u64, b.type_size[t as usize], "type {t}");
        }
    }

    /// End to end: convert the mini trace, then let the real checker finalise
    /// and replay it.  This exercises the node layout and the footer.
    #[test]
    fn mini_trace_converts_and_replays() {
        let dir = tmpdir("mini");
        let trace = dir.join("mini.50");
        std::fs::write(&trace, MINI).unwrap();
        let raw = dir.join("mini.raw");
        let out = cmd_convert(&trace, "X_EQ_X", &raw).unwrap();
        assert!(out.contains("\"reachable_nodes\":1"), "{out}");
        assert!(out.contains("\"root_hyps\":0"), "{out}");

        // The crate's public stream scanner must accept the record structure.
        let stats = tekmerion::tools::proof_object::scan_stream(&raw).unwrap();
        assert_eq!(stats.nodes, 1);
        assert!(stats.finished);

        let obj = dir.join("mini.hlpo");
        let store = dir.join("mini.hlst");
        let theory = dir.join("mini.theory");
        let expected = dir.join("mini.expected");
        let summary = tekmerion::tools::proof_object::finalize(
            &raw,
            &obj,
            Some(store.as_path()),
            None,
            Some(expected.as_path()),
            Some(theory.as_path()),
        )
        .unwrap();
        assert_eq!(summary.node_count, 1);
        assert_eq!(summary.raw_nodes, 1);
        assert_eq!(summary.inference_total, 1);
        assert_eq!(summary.inference_delta(), 1);

        let theory = tekmerion::tools::proof_object::ValidatedTheory::parse(
            &std::fs::read(&theory).unwrap(),
        )
        .unwrap();
        let store = tekmerion::tools::proof_object::CheckedTheoremStore::load(&store).unwrap();
        let expected = tekmerion::tools::proof_object::Expected::load(&expected).unwrap();
        let validation =
            tekmerion::tools::proof_object::validate(&obj, &expected, &theory, &store, 1_000_000)
                .unwrap();
        assert_eq!(validation.statement_digest, summary.statement_digest);
        assert_eq!(validation.node_count, 1);
        std::fs::remove_dir_all(&dir).ok();
    }
}
