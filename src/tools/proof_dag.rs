//! Content-addressed proof-DAG export for the recording kernel (XCII.29).
//!
//! **Not on the native verdict path.**
//!
//! The recording kernel (`.bench/hol-light-objects`) appends one raw node per
//! primitive inference to the stream described in its `fusion.ml`: a rule tag,
//! up to two parent node ids, and a structurally encoded payload holding the
//! rule's inputs.  [`crate::tools::proof_object`] validates and replays that
//! stream; this module *content-addresses* it.
//!
//! # Node identity
//!
//! For node `n` with rule `r`, payload `p` and parent identities `q0`, `q1`:
//!
//! ```text
//! local(n)  = SHA-256("HLNODE1\n" || r || canonical(p))
//! id(n)     = SHA-256("HLDAGN1\n" || local(n) || parent(q0) || parent(q1))
//! ```
//!
//! `parent(q)` is `0x00` when the parent slot is absent and `0x01 || tag(q)`
//! otherwise, where `tag(q)` is the first [`TAG_LEN`] bytes of `id(q)`.
//!
//! The identity therefore covers the rule, the canonical *parameters*, and the
//! *entire derivation* of each parent.  Because each HOL Light primitive rule
//! is a deterministic function of its parameters and its parents' sequents, an
//! identity determines the node's sequent: adding the sequent to the hash
//! would not change the equivalence classes.  Two nodes share an identity iff
//! they are the same step applied to the same (alpha-equivalent) parameters on
//! the same derivations.  That is the property Instrument 2 measures.
//!
//! # Canonicalisation
//!
//! * Bound term variables become de Bruijn indices, exactly as in
//!   `proof_object::canon_term` (the scheme is reused).
//! * The binder of `ABS` is canonicalised to its *type* only; the name of a
//!   bound variable is not observable.
//! * Type variables are renamed to their first-occurrence index within each
//!   payload, so alpha-equivalent type schemes share an identity.  This is the
//!   one extension over `proof_object::canon_term`, which keeps type-variable
//!   names.
//! * `IMPORT` leaves (theorems created before `proof_record_begin`) are
//!   identified by their canonical sequent with the hypotheses sorted, so a
//!   leaf's identity is its statement, not its position.
//! * Free term-variable names are handled by [`CanonMode`].  `Kept` keeps them
//!   (conservative, the CLI default).  `FreeRenamed` renames them to their
//!   first-occurrence index within each payload; that is a consistent
//!   alpha-renaming and is the mode the XCII.29 measurement uses, because two
//!   runs of the same tactic can otherwise differ only by HOL's freshening
//!   counter.  Both are documented as a canonicalisation choice, not a theorem.
//!
//! The kernel does not attach theorem names to `thm` values, so a leaf cannot
//! be identified by *name plus* statement, only by statement.  This is
//! recorded in the receipt as a limit of the instrument.
//!
//! # Determinism
//!
//! The scan is a single forward pass and emits nodes in stream order.  The
//! `dag_digest` is SHA-256 over the sequence of full node identities in id
//! order; identical streams give identical digests.  Set indices are written
//! sorted with multiplicities.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

/// Bytes of a node identity used as a parent reference and as the set element.
pub const TAG_LEN: usize = 12;

/// Truncated content identity of one DAG node.
pub type Tag = [u8; TAG_LEN];

const RAW_MAGIC: &[u8] = b"HLRAW1\n";
const INDEX_MAGIC: &[u8] = b"HLPDG1\n";
const RECORD_LEN: usize = TAG_LEN + 8;

/// How free term-variable names are treated in the canonical payload.
///
/// `Kept` is the conservative default: a free variable's name is part of the
/// statement.  `FreeRenamed` renames free variables to their first-occurrence
/// index within each payload, which is a valid alpha-renaming and makes two
/// proofs that differ only in freshening counters compare equal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CanonMode {
    Kept,
    FreeRenamed,
}

impl CanonMode {
    pub fn name(self) -> &'static str {
        match self {
            CanonMode::Kept => "names-kept",
            CanonMode::FreeRenamed => "free-renamed",
        }
    }
}

/// Result of content-addressing one raw stream.
#[derive(Clone, Debug)]
pub struct HashedDag {
    /// Total nodes recorded (internal + import leaves).
    pub nodes: u64,
    /// Nodes that are primitive inferences or definitional extensions.
    pub internal_total: u64,
    /// `IMPORT` leaf nodes.
    pub import_total: u64,
    /// Distinct internal identities.
    pub internal_distinct: u64,
    /// Distinct import identities.
    pub import_distinct: u64,
    /// SHA-256 over the node identities in id order.
    pub dag_digest: [u8; 32],
    /// Root node id declared by the final record, if one was present.
    pub root: Option<u32>,
    /// Internal identities with multiplicity, sorted.
    pub internal: Vec<(Tag, u64)>,
    /// Import identities with multiplicity, sorted.
    pub imports: Vec<(Tag, u64)>,
}

impl HashedDag {
    pub fn digest_hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for b in self.dag_digest {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }
}

/// Statistics of a set intersection between two sides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SetStats {
    pub a_total: u64,
    pub a_distinct: u64,
    pub b_total: u64,
    pub b_distinct: u64,
    /// Identities present on both sides.
    pub set_intersection: u64,
    /// Sum over identities of `min(count_a, count_b)`.
    pub multiset_intersection: u64,
}

impl SetStats {
    pub fn union_distinct(&self) -> u64 {
        self.a_distinct + self.b_distinct - self.set_intersection
    }
    /// `|A ∩ B| / |A|` over distinct identities.
    pub fn overlap(&self) -> f64 {
        ratio(self.set_intersection, self.a_distinct)
    }
    /// `|A ∩ B| / |B|` over distinct identities.
    pub fn overlap_reverse(&self) -> f64 {
        ratio(self.set_intersection, self.b_distinct)
    }
    /// `|A ∩ B| / |A ∪ B|` over distinct identities.
    pub fn jaccard(&self) -> f64 {
        ratio(self.set_intersection, self.union_distinct())
    }
    /// `Σ min(a_n, b_n) / Σ a_n` over multiplicities.
    pub fn multiset_overlap(&self) -> f64 {
        ratio(self.multiset_intersection, self.a_total)
    }
    /// `Σ min(a_n, b_n) / Σ b_n` over multiplicities.
    pub fn multiset_overlap_reverse(&self) -> f64 {
        ratio(self.multiset_intersection, self.b_total)
    }
}

fn ratio(num: u64, den: u64) -> f64 {
    if den == 0 {
        0.0
    } else {
        num as f64 / den as f64
    }
}

// ---------------------------------------------------------------------------
// Content-addressing a raw stream
// ---------------------------------------------------------------------------

/// Content-address a raw stream from any reader with the default
/// (free-variable names kept) canonicalisation.
pub fn hash_raw<R: Read>(r: R) -> Result<HashedDag, String> {
    hash_raw_mode(r, CanonMode::Kept, false).map(|(d, _)| d)
}

/// Content-address a raw stream with an explicit canonicalisation mode.  When
/// `keep_sequence` is set, the returned vector holds the node identities in id
/// order; otherwise it is empty.
pub fn hash_raw_mode<R: Read>(
    mut r: R,
    mode: CanonMode,
    keep_sequence: bool,
) -> Result<(HashedDag, Vec<Tag>), String> {
    let mut magic = [0u8; RAW_MAGIC.len()];
    r.read_exact(&mut magic).map_err(|_| "raw stream: truncated magic".to_string())?;
    if magic != *RAW_MAGIC {
        return Err("raw stream: bad magic".to_string());
    }

    let mut tags = TagStore::new();
    let mut leaf = Bits::new();
    let mut dag = Sha256::new();
    let mut internal_total = 0u64;
    let mut import_total = 0u64;

    let mut header = [0u8; 5];
    let mut body: Vec<u8> = Vec::new();
    let root = loop {
        r.read_exact(&mut header)
            .map_err(|_| "raw stream: truncated before footer".to_string())?;
        let record_tag = header[0];
        let len = u32::from_be_bytes([header[1], header[2], header[3], header[4]]) as usize;
        body.clear();
        body.resize(len, 0);
        r.read_exact(&mut body)
            .map_err(|_| "raw stream: truncated record body".to_string())?;

        match record_tag {
            1 => {
                if len < 13 {
                    return Err("raw stream: node record shorter than its fields".to_string());
                }
                let rule = body[0];
                let p0 = u32::from_be_bytes([body[1], body[2], body[3], body[4]]);
                let p1 = u32::from_be_bytes([body[5], body[6], body[7], body[8]]);
                let plen =
                    u32::from_be_bytes([body[9], body[10], body[11], body[12]]) as usize;
                if 13 + plen != len {
                    return Err("raw stream: node payload length disagrees".to_string());
                }
                let payload = &body[13..];
                let id = tags.len() as u32;
                let local = local_hash(rule, payload, mode)?;
                let q0 = parent(&tags, p0, id)?;
                let q1 = parent(&tags, p1, id)?;
                let full = global_hash(&local, q0, q1);
                dag.update(full);
                let mut t = [0u8; TAG_LEN];
                t.copy_from_slice(&full[..TAG_LEN]);
                tags.push(t);
                leaf.push(rule == 14);
                if rule == 14 {
                    import_total += 1;
                } else {
                    internal_total += 1;
                }
            }
            2 => {
                let mut c = Cur::new(&body);
                let _name = c.str()?;
                break c.u32()?;
            }
            t => return Err(format!("raw stream: unknown record tag {t}")),
        }
    };

    // The kernel is still recording when the footer is written (the trailing
    // `_SUBROUTINE_CORRECT` block runs after the measured theorem).  Drain the
    // rest so the writer never sees SIGPIPE; the recorded DAG is complete.
    let _ = std::io::copy(&mut r, &mut std::io::sink());

    let mut internal: Vec<Tag> = Vec::with_capacity(internal_total as usize);
    let mut imports: Vec<Tag> = Vec::with_capacity(import_total as usize);
    let mut sequence: Vec<Tag> = if keep_sequence {
        Vec::with_capacity((internal_total + import_total) as usize)
    } else {
        Vec::new()
    };
    let mut i = 0usize;
    for chunk in tags.chunks() {
        for &t in chunk {
            if keep_sequence {
                sequence.push(t);
            }
            if leaf.get(i) {
                imports.push(t);
            } else {
                internal.push(t);
            }
            i += 1;
        }
    }
    drop(tags);
    let internal = sort_and_count(internal);
    let imports = sort_and_count(imports);
    let internal_distinct = internal.len() as u64;
    let import_distinct = imports.len() as u64;
    let nodes = internal_total + import_total;

    Ok((
        HashedDag {
            nodes,
            internal_total,
            import_total,
            internal_distinct,
            import_distinct,
            dag_digest: dag.finalize().into(),
            root: Some(root),
            internal,
            imports,
        },
        sequence,
    ))
}

/// Per-rule counts and payload bytes in a raw stream.
pub struct RawStats {
    pub per_rule: Vec<(u8, u64, u64)>,
    pub unique_bytes: u64,
    pub unique_payloads: u64,
}

pub fn raw_stats<R: Read>(r: R) -> Result<Vec<(u8, u64, u64)>, String> {
    Ok(raw_stats_full(r, false)?.per_rule)
}

/// Per-rule counts, payload bytes, and (when `unique`) the bytes occupied by
/// the first occurrence of each distinct `(rule, payload)` pair.
pub fn raw_stats_full<R: Read>(mut r: R, unique: bool) -> Result<RawStats, String> {
    let mut magic = [0u8; RAW_MAGIC.len()];
    r.read_exact(&mut magic).map_err(|_| "raw stream: truncated magic".to_string())?;
    if magic != *RAW_MAGIC {
        return Err("raw stream: bad magic".to_string());
    }
    let mut per = [(0u64, 0u64); 15];
    let mut seen: std::collections::HashSet<[u8; 16]> = std::collections::HashSet::new();
    let mut unique_bytes = 0u64;
    let mut unique_payloads = 0u64;
    let mut header = [0u8; 5];
    let mut body: Vec<u8> = Vec::new();
    loop {
        r.read_exact(&mut header)
            .map_err(|_| "raw stream: truncated before footer".to_string())?;
        let record_tag = header[0];
        let len = u32::from_be_bytes([header[1], header[2], header[3], header[4]]) as usize;
        if record_tag == 2 {
            break;
        }
        if record_tag != 1 {
            return Err(format!("raw stream: unknown record tag {record_tag}"));
        }
        body.clear();
        body.resize(len, 0);
        r.read_exact(&mut body)
            .map_err(|_| "raw stream: truncated record body".to_string())?;
        let rule = body[0];
        if rule as usize >= per.len() {
            return Err(format!("raw stream: unknown rule tag {rule}"));
        }
        per[rule as usize].0 += 1;
        per[rule as usize].1 += len as u64;
        if unique {
            use std::hash::Hasher as _;
            let mut h1 = std::collections::hash_map::DefaultHasher::new();
            h1.write_u8(rule);
            h1.write(&body[13..]);
            let mut h2 = std::collections::hash_map::DefaultHasher::new();
            h2.write_u8(rule);
            h2.write_u64(h1.finish());
            h2.write(&body[13..]);
            let mut key = [0u8; 16];
            key[..8].copy_from_slice(&h1.finish().to_be_bytes());
            key[8..].copy_from_slice(&h2.finish().to_be_bytes());
            if seen.insert(key) {
                unique_bytes += (len - 13) as u64;
                unique_payloads += 1;
            }
        }
    }
    Ok(RawStats {
        per_rule: per
            .iter()
            .enumerate()
            .filter(|(_, (n, _))| *n > 0)
            .map(|(r, (n, b))| (r as u8, *n, *b))
            .collect(),
        unique_bytes,
        unique_payloads,
    })
}

/// Content-address a raw stream on disk.
pub fn hash_raw_file(path: &Path) -> Result<HashedDag, String> {
    let f = std::fs::File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    hash_raw(BufReader::with_capacity(1 << 20, f))
}

/// Content-address a raw stream on disk with an explicit mode and sequence.
pub fn hash_raw_file_mode(
    path: &Path,
    mode: CanonMode,
    keep_sequence: bool,
) -> Result<(HashedDag, Vec<Tag>), String> {
    let f = std::fs::File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    hash_raw_mode(BufReader::with_capacity(1 << 20, f), mode, keep_sequence)
}

fn parent(tags: &TagStore, id: u32, current: u32) -> Result<Option<Tag>, String> {
    if id == u32::MAX {
        Ok(None)
    } else if id >= current {
        Err(format!("raw stream: node {current} names parent {id} not earlier"))
    } else {
        Ok(Some(tags.get(id as usize)))
    }
}

fn local_hash(rule: u8, payload: &[u8], mode: CanonMode) -> Result<[u8; 32], String> {
    let canon = canonical_payload(rule, payload, mode)?;
    let mut h = Sha256::new();
    h.update(b"HLNODE1\n");
    h.update([rule]);
    h.update(canon);
    Ok(h.finalize().into())
}

fn global_hash(local: &[u8; 32], p0: Option<Tag>, p1: Option<Tag>) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"HLDAGN1\n");
    h.update(local);
    for p in [p0, p1] {
        match p {
            None => h.update([0u8]),
            Some(t) => {
                h.update([1u8]);
                h.update(t);
            }
        }
    }
    h.finalize().into()
}

fn sort_and_count(mut v: Vec<Tag>) -> Vec<(Tag, u64)> {
    v.sort_unstable();
    let mut out: Vec<(Tag, u64)> = Vec::new();
    for t in v {
        match out.last_mut() {
            Some((last, n)) if *last == t => *n += 1,
            _ => out.push((t, 1)),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Canonical payload encoding
// ---------------------------------------------------------------------------

/// Rename type variables to their first-occurrence index in this payload, and
/// track bound term variables for de Bruijn encoding.
struct Canon {
    tyvars: Vec<String>,
    binders: Vec<(String, Vec<u8>)>,
    free: Vec<String>,
    mode: CanonMode,
}

impl Canon {
    fn new(mode: CanonMode) -> Self {
        Canon {
            tyvars: Vec::new(),
            binders: Vec::new(),
            free: Vec::new(),
            mode,
        }
    }
    fn tyvar(&mut self, name: &str) -> u32 {
        if let Some(i) = self.tyvars.iter().position(|n| n == name) {
            return i as u32;
        }
        self.tyvars.push(name.to_string());
        (self.tyvars.len() - 1) as u32
    }
    fn free_var(&mut self, name: &str) -> u32 {
        if let Some(i) = self.free.iter().position(|n| n == name) {
            return i as u32;
        }
        self.free.push(name.to_string());
        (self.free.len() - 1) as u32
    }
}

/// Canonical bytes of one node's rule parameters.
///
/// The encoding of each rule is the raw one with names canonicalised; the rule
/// tag is not repeated here because [`local_hash`] includes it.
fn canonical_payload(rule: u8, payload: &[u8], mode: CanonMode) -> Result<Vec<u8>, String> {
    let mut c = Cur::new(payload);
    let mut st = Canon::new(mode);
    let mut out = Vec::with_capacity(payload.len().max(8));
    match rule {
        // one term parameter
        0 | 4 | 5 | 10 | 11 => canon_term(&mut c, &mut out, &mut st)?,
        // recursion over the binder's type only; the name is not observable
        3 => {
            let tag = c.u8()?;
            if tag == 0 {
                let _name = c.str()?;
                out.push(5);
                canon_type(&mut c, &mut out, &mut st)?;
            } else {
                out.push(5);
                canon_term_tag(tag, &mut c, &mut out, &mut st)?;
            }
        }
        // binary/derived rules carry no parameters
        1 | 2 | 6 | 7 => {}
        8 => {
            let n = c.u32()?;
            put_u32(&mut out, n);
            for _ in 0..n {
                canon_type(&mut c, &mut out, &mut st)?;
                canon_type(&mut c, &mut out, &mut st)?;
            }
        }
        9 => {
            let n = c.u32()?;
            put_u32(&mut out, n);
            for _ in 0..n {
                canon_term(&mut c, &mut out, &mut st)?;
                canon_term(&mut c, &mut out, &mut st)?;
            }
        }
        12 | 13 => {
            let which = c.u8()?;
            let tyname = c.str()?;
            let abs = c.str()?;
            let rep = c.str()?;
            out.push(which);
            put_str(&mut out, &tyname);
            put_str(&mut out, &abs);
            put_str(&mut out, &rep);
        }
        14 => {
            let n = c.u32()?;
            let mut hyps: Vec<Vec<u8>> = Vec::with_capacity(n as usize);
            for _ in 0..n {
                let mut hb = Vec::new();
                canon_term(&mut c, &mut hb, &mut st)?;
                hyps.push(hb);
            }
            let mut concl = Vec::new();
            canon_term(&mut c, &mut concl, &mut st)?;
            // Hypotheses are a logical set; their order is not observable.
            hyps.sort_unstable();
            put_u32(&mut out, n);
            for h in &hyps {
                out.extend_from_slice(h);
            }
            out.extend_from_slice(&concl);
        }
        r => return Err(format!("raw stream: unknown rule tag {r}")),
    }
    if c.remaining() != 0 {
        return Err(format!(
            "raw stream: rule {rule} payload has {} trailing bytes",
            c.remaining()
        ));
    }
    Ok(out)
}

fn canon_type(c: &mut Cur<'_>, out: &mut Vec<u8>, st: &mut Canon) -> Result<(), String> {
    match c.u8()? {
        0 => {
            let name = c.str()?;
            out.push(0);
            put_u32(out, st.tyvar(&name));
        }
        1 => {
            let f = c.str()?;
            let n = c.u32()?;
            out.push(1);
            put_str(out, &f);
            put_u32(out, n);
            for _ in 0..n {
                canon_type(c, out, st)?;
            }
        }
        t => return Err(format!("raw stream: bad type tag {t}")),
    }
    Ok(())
}

fn canon_term(c: &mut Cur<'_>, out: &mut Vec<u8>, st: &mut Canon) -> Result<(), String> {
    let tag = c.u8()?;
    canon_term_tag(tag, c, out, st)
}

fn canon_term_tag(
    tag: u8,
    c: &mut Cur<'_>,
    out: &mut Vec<u8>,
    st: &mut Canon,
) -> Result<(), String> {
    match tag {
        0 => {
            let name = c.str()?;
            let mut ty = Vec::new();
            canon_type(c, &mut ty, st)?;
            let bound = st
                .binders
                .iter()
                .rev()
                .position(|(bn, bt)| *bn == name && *bt == ty);
            match bound {
                Some(idx) => {
                    out.push(4);
                    put_u32(out, idx as u32);
                }
                None => match st.mode {
                    CanonMode::Kept => {
                        out.push(0);
                        put_str(out, &name);
                        out.extend_from_slice(&ty);
                    }
                    CanonMode::FreeRenamed => {
                        out.push(7);
                        put_u32(out, st.free_var(&name));
                        out.extend_from_slice(&ty);
                    }
                },
            }
        }
        1 => {
            let name = c.str()?;
            out.push(1);
            put_str(out, &name);
            canon_type(c, out, st)?;
        }
        2 => {
            out.push(2);
            canon_term(c, out, st)?;
            canon_term(c, out, st)?;
        }
        3 => {
            // A binder that is not a variable cannot occur in the kernel, but
            // encode it rather than refuse the stream.
            let vt = c.u8()?;
            if vt == 0 {
                let name = c.str()?;
                let mut ty = Vec::new();
                canon_type(c, &mut ty, st)?;
                out.push(5);
                out.extend_from_slice(&ty);
                st.binders.push((name, ty));
                canon_term(c, out, st)?;
                st.binders.pop();
            } else {
                out.push(6);
                canon_term_tag(vt, c, out, st)?;
                canon_term(c, out, st)?;
            }
        }
        t => return Err(format!("raw stream: bad term tag {t}")),
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Index files: sorted (identity, multiplicity) records
// ---------------------------------------------------------------------------

/// Write sorted distinct identities with multiplicities.
pub fn write_index(path: &Path, rows: &[(Tag, u64)]) -> Result<(), String> {
    use std::io::Write;
    let f = std::fs::File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut w = std::io::BufWriter::with_capacity(1 << 20, f);
    w.write_all(INDEX_MAGIC).map_err(io_err)?;
    w.write_all(&(rows.len() as u64).to_be_bytes()).map_err(io_err)?;
    let mut buf = Vec::with_capacity(RECORD_LEN * 1024);
    for (tag, count) in rows {
        buf.extend_from_slice(tag);
        buf.extend_from_slice(&count.to_be_bytes());
        if buf.len() >= RECORD_LEN * 1024 {
            w.write_all(&buf).map_err(io_err)?;
            buf.clear();
        }
    }
    w.write_all(&buf).map_err(io_err)?;
    w.flush().map_err(io_err)
}

fn io_err(e: std::io::Error) -> String {
    format!("io: {e}")
}

/// Read an index into memory (tests and small tasks).
pub fn read_index(path: &Path) -> Result<Vec<(Tag, u64)>, String> {
    let mut rows = Vec::new();
    let mut r = IndexReader::open(path)?;
    while let Some(rec) = r.next_record()? {
        rows.push(rec);
    }
    Ok(rows)
}

struct IndexReader<R: BufRead> {
    r: R,
    declared: u64,
    read: u64,
}

impl IndexReader<BufReader<std::fs::File>> {
    fn open(path: &Path) -> Result<Self, String> {
        let f = std::fs::File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
        Self::new(BufReader::with_capacity(1 << 20, f))
    }
}

impl<R: BufRead> IndexReader<R> {
    fn new(mut r: R) -> Result<Self, String> {
        let mut magic = [0u8; INDEX_MAGIC.len()];
        r.read_exact(&mut magic).map_err(io_err)?;
        if magic != *INDEX_MAGIC {
            return Err("index: bad magic".to_string());
        }
        let mut b = [0u8; 8];
        r.read_exact(&mut b).map_err(io_err)?;
        Ok(IndexReader {
            r,
            declared: u64::from_be_bytes(b),
            read: 0,
        })
    }

    fn next_record(&mut self) -> Result<Option<(Tag, u64)>, String> {
        if self.read == self.declared {
            return Ok(None);
        }
        let mut b = [0u8; RECORD_LEN];
        self.r.read_exact(&mut b).map_err(io_err)?;
        let mut tag = [0u8; TAG_LEN];
        tag.copy_from_slice(&b[..TAG_LEN]);
        let count = u64::from_be_bytes([
            b[TAG_LEN],
            b[TAG_LEN + 1],
            b[TAG_LEN + 2],
            b[TAG_LEN + 3],
            b[TAG_LEN + 4],
            b[TAG_LEN + 5],
            b[TAG_LEN + 6],
            b[TAG_LEN + 7],
        ]);
        self.read += 1;
        Ok(Some((tag, count)))
    }
}

/// Merge two sorted index files and compute set and multiset overlap.
///
/// `a` is the generated side and `b` the human side, matching the direction of
/// [`SetStats::overlap`].
pub fn merge_files(a: &Path, b: &Path) -> Result<SetStats, String> {
    merge_readers(IndexReader::open(a)?, IndexReader::open(b)?)
}

fn merge_readers<A: BufRead, B: BufRead>(
    mut a: IndexReader<A>,
    mut b: IndexReader<B>,
) -> Result<SetStats, String> {
    let mut stats = SetStats::default();
    let mut x = a.next_record()?;
    let mut y = b.next_record()?;
    loop {
        match (x, y) {
            (None, None) => break,
            (Some((ta, ca)), None) => {
                stats.a_distinct += 1;
                stats.a_total += ca;
                x = a.next_record()?;
                let _ = ta;
            }
            (None, Some((tb, cb))) => {
                stats.b_distinct += 1;
                stats.b_total += cb;
                y = b.next_record()?;
                let _ = tb;
            }
            (Some((ta, ca)), Some((tb, cb))) => match ta.cmp(&tb) {
                std::cmp::Ordering::Less => {
                    stats.a_distinct += 1;
                    stats.a_total += ca;
                    x = a.next_record()?;
                }
                std::cmp::Ordering::Greater => {
                    stats.b_distinct += 1;
                    stats.b_total += cb;
                    y = b.next_record()?;
                }
                std::cmp::Ordering::Equal => {
                    stats.a_distinct += 1;
                    stats.b_distinct += 1;
                    stats.a_total += ca;
                    stats.b_total += cb;
                    stats.set_intersection += 1;
                    stats.multiset_intersection += ca.min(cb);
                    x = a.next_record()?;
                    y = b.next_record()?;
                }
            },
        }
    }
    Ok(stats)
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

struct Bits {
    bytes: Vec<u8>,
    len: usize,
}

/// Chunked append-only store of node tags.  Avoids the `Vec` doubling peak on
/// a 285-million-node stream while keeping O(1) parent lookup.
const TAG_CHUNK: usize = 1 << 20;

struct TagStore {
    chunks: Vec<Vec<Tag>>,
    len: usize,
}

impl TagStore {
    fn new() -> Self {
        TagStore {
            chunks: Vec::new(),
            len: 0,
        }
    }
    fn len(&self) -> usize {
        self.len
    }
    fn push(&mut self, t: Tag) {
        if self.len % TAG_CHUNK == 0 {
            self.chunks.push(Vec::with_capacity(TAG_CHUNK));
        }
        self.chunks.last_mut().expect("chunk").push(t);
        self.len += 1;
    }
    fn get(&self, i: usize) -> Tag {
        self.chunks[i / TAG_CHUNK][i % TAG_CHUNK]
    }
    fn chunks(&self) -> impl Iterator<Item = &[Tag]> {
        self.chunks.iter().map(|c| c.as_slice())
    }
}

impl Bits {
    fn new() -> Self {
        Bits {
            bytes: Vec::new(),
            len: 0,
        }
    }
    fn push(&mut self, bit: bool) {
        if self.len % 8 == 0 {
            self.bytes.push(0);
        }
        if bit {
            self.bytes[self.len / 8] |= 1 << (self.len % 8);
        }
        self.len += 1;
    }
    fn get(&self, i: usize) -> bool {
        self.bytes[i / 8] & (1 << (i % 8)) != 0
    }
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_be_bytes());
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    put_u32(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

struct Cur<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Cur<'a> {
    fn new(b: &'a [u8]) -> Self {
        Cur { b, p: 0 }
    }
    fn remaining(&self) -> usize {
        self.b.len() - self.p
    }
    fn u8(&mut self) -> Result<u8, String> {
        if self.p >= self.b.len() {
            return Err("raw stream: payload truncated (u8)".to_string());
        }
        let v = self.b[self.p];
        self.p += 1;
        Ok(v)
    }
    fn u32(&mut self) -> Result<u32, String> {
        if self.p + 4 > self.b.len() {
            return Err("raw stream: payload truncated (u32)".to_string());
        }
        let v = u32::from_be_bytes([
            self.b[self.p],
            self.b[self.p + 1],
            self.b[self.p + 2],
            self.b[self.p + 3],
        ]);
        self.p += 4;
        Ok(v)
    }
    fn str(&mut self) -> Result<String, String> {
        let n = self.u32()? as usize;
        if self.p + n > self.b.len() {
            return Err("raw stream: payload truncated (string)".to_string());
        }
        let s = std::str::from_utf8(&self.b[self.p..self.p + n])
            .map_err(|_| "raw stream: non-UTF-8 name".to_string())?
            .to_string();
        self.p += n;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // -- synthetic raw streams -------------------------------------------

    fn enc_type_var(name: &str) -> Vec<u8> {
        let mut v = Vec::new();
        v.push(0);
        put_str(&mut v, name);
        v
    }
    fn enc_type_app(f: &str, args: &[Vec<u8>]) -> Vec<u8> {
        let mut v = Vec::new();
        v.push(1);
        put_str(&mut v, f);
        put_u32(&mut v, args.len() as u32);
        for a in args {
            v.extend_from_slice(a);
        }
        v
    }
    fn ty_bool() -> Vec<u8> {
        enc_type_app("bool", &[])
    }
    fn ty_fun(a: Vec<u8>, b: Vec<u8>) -> Vec<u8> {
        enc_type_app("fun", &[a, b])
    }
    fn tm_var(name: &str, ty: Vec<u8>) -> Vec<u8> {
        let mut v = vec![0];
        put_str(&mut v, name);
        v.extend_from_slice(&ty);
        v
    }
    fn tm_const(name: &str, ty: Vec<u8>) -> Vec<u8> {
        let mut v = vec![1];
        put_str(&mut v, name);
        v.extend_from_slice(&ty);
        v
    }
    fn tm_comb(f: Vec<u8>, x: Vec<u8>) -> Vec<u8> {
        let mut v = vec![2];
        v.extend_from_slice(&f);
        v.extend_from_slice(&x);
        v
    }
    fn tm_abs(v: Vec<u8>, body: Vec<u8>) -> Vec<u8> {
        let mut out = vec![3];
        out.extend_from_slice(&v);
        out.extend_from_slice(&body);
        out
    }
    fn tm_abs_named(name: &str, ty: Vec<u8>, body: Vec<u8>) -> Vec<u8> {
        tm_abs(tm_var(name, ty), body)
    }

    fn node(rule: u8, p0: u32, p1: u32, payload: &[u8]) -> Vec<u8> {
        let mut rec = vec![1u8];
        let len = 13 + payload.len();
        rec.extend_from_slice(&(len as u32).to_be_bytes());
        rec.push(rule);
        rec.extend_from_slice(&p0.to_be_bytes());
        rec.extend_from_slice(&p1.to_be_bytes());
        rec.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        rec.extend_from_slice(payload);
        rec
    }

    fn footer(root: u32, nodes: u32) -> Vec<u8> {
        let mut body = Vec::new();
        put_str(&mut body, "TEST");
        put_u32(&mut body, root);
        put_u32(&mut body, 0); // hyps
        body.extend_from_slice(&tm_const("T", ty_bool()));
        put_u32(&mut body, nodes);
        put_u32(&mut body, 0);
        put_u32(&mut body, nodes);
        put_u32(&mut body, 0);
        let mut rec = vec![2u8];
        rec.extend_from_slice(&(body.len() as u32).to_be_bytes());
        rec.extend_from_slice(&body);
        rec
    }

    fn stream(records: &[Vec<u8>], root: u32, nodes: u32) -> Vec<u8> {
        let mut out = RAW_MAGIC.to_vec();
        for r in records {
            out.extend_from_slice(r);
        }
        out.extend_from_slice(&footer(root, nodes));
        out
    }

    fn hash(records: &[Vec<u8>], root: u32, nodes: u32) -> HashedDag {
        hash_raw(stream(records, root, nodes).as_slice()).expect("valid synthetic stream")
    }

    fn tmpdir(tag: &str) -> std::path::PathBuf {
        let base = std::env::temp_dir().join(format!(
            "proof_dag_test_{}_{}_{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    // -- determinism and identity sensitivity ----------------------------

    #[test]
    fn determinism_same_stream_same_digest() {
        let a = tm_var("p", ty_bool());
        let b = tm_var("q", ty_bool());
        let records = vec![
            node(0, u32::MAX, u32::MAX, &a),
            node(0, u32::MAX, u32::MAX, &b),
            node(2, 0, 1, &[]),
        ];
        let one = hash(&records, 2, 3);
        let two = hash(&records, 2, 3);
        assert_eq!(one.dag_digest, two.dag_digest);
        assert_eq!(one.internal_total, 3);
        assert_eq!(one.internal_distinct, one.internal.len() as u64);
    }

    #[test]
    fn mutation_of_rule_changes_identity() {
        let payload = tm_var("p", ty_bool());
        // REFL and ASSUME both take one term parameter.
        let refl = hash(&[node(0, u32::MAX, u32::MAX, &payload)], 0, 1);
        let assume = hash(&[node(5, u32::MAX, u32::MAX, &payload)], 0, 1);
        assert_ne!(refl.dag_digest, assume.dag_digest);
        assert_ne!(refl.internal[0].0, assume.internal[0].0);
    }

    #[test]
    fn mutation_of_payload_changes_identity() {
        let p = hash(&[node(0, u32::MAX, u32::MAX, &tm_var("p", ty_bool()))], 0, 1);
        let q = hash(&[node(0, u32::MAX, u32::MAX, &tm_var("q", ty_bool()))], 0, 1);
        assert_ne!(p.dag_digest, q.dag_digest);
        assert_ne!(p.internal[0].0, q.internal[0].0);
    }

    #[test]
    fn mutation_of_parent_changes_identity() {
        let a = tm_var("p", ty_bool());
        let b = tm_var("q", ty_bool());
        let mk = |p1: u32| {
            vec![
                node(0, u32::MAX, u32::MAX, &a),
                node(0, u32::MAX, u32::MAX, &b),
                node(2, 0, p1, &[]),
            ]
        };
        let left = hash(&mk(0), 2, 3);
        let right = hash(&mk(1), 2, 3);
        assert_ne!(left.dag_digest, right.dag_digest);
        // The two identities differ even though the parents' *set* is the same:
        // the slot in which a parent appears is observable.
        assert_ne!(left.internal, right.internal);
    }

    #[test]
    fn binder_names_are_not_observable() {
        let ty = ty_bool();
        let body = tm_comb(tm_var("x", ty.clone()), tm_const("c", ty.clone()));
        let x = hash(
            &[node(3, u32::MAX, u32::MAX, &tm_var("x", ty.clone()))],
            0,
            1,
        );
        let y = hash(&[node(3, u32::MAX, u32::MAX, &tm_var("y", ty))], 0, 1);
        assert_eq!(x.dag_digest, y.dag_digest);
        // And the bound-variable body is de Bruijn encoded: same term with a
        // different binder name hashes the same.
        let ta = ty_fun(ty_bool(), ty_bool());
        let body_x = tm_abs_named("x", ta.clone(), tm_var("x", ta.clone()));
        let body_y = tm_abs_named("y", ta.clone(), tm_var("y", ta));
        let r1 = hash(&[node(0, u32::MAX, u32::MAX, &body_x)], 0, 1);
        let r2 = hash(&[node(0, u32::MAX, u32::MAX, &body_y)], 0, 1);
        assert_eq!(r1.dag_digest, r2.dag_digest);
        let _ = body;
    }

    #[test]
    fn type_variable_names_are_not_observable() {
        let ta = enc_type_var("A");
        let tb = enc_type_var("B");
        let x = hash(
            &[node(0, u32::MAX, u32::MAX, &tm_var("v", ta))],
            0,
            1,
        );
        let y = hash(
            &[node(0, u32::MAX, u32::MAX, &tm_var("v", tb))],
            0,
            1,
        );
        assert_eq!(x.dag_digest, y.dag_digest);
    }

    #[test]
    fn free_variable_names_are_observable() {
        let a = hash(&[node(0, u32::MAX, u32::MAX, &tm_var("x", ty_bool()))], 0, 1);
        let b = hash(&[node(0, u32::MAX, u32::MAX, &tm_var("y", ty_bool()))], 0, 1);
        assert_ne!(a.dag_digest, b.dag_digest);
    }

    #[test]
    fn free_variable_renaming_collapses_alpha_names() {
        let s1 = stream(
            &[node(0, u32::MAX, u32::MAX, &tm_var("x", ty_bool()))],
            0,
            1,
        );
        let s2 = stream(
            &[node(0, u32::MAX, u32::MAX, &tm_var("y", ty_bool()))],
            0,
            1,
        );
        let (a, _) = hash_raw_mode(s1.as_slice(), CanonMode::FreeRenamed, false).unwrap();
        let (b, _) = hash_raw_mode(s2.as_slice(), CanonMode::FreeRenamed, false).unwrap();
        assert_eq!(a.dag_digest, b.dag_digest);
    }

    #[test]
    fn sequence_is_in_id_order() {
        let p = tm_var("p", ty_bool());
        let s = stream(
            &[
                node(0, u32::MAX, u32::MAX, &p),
                node(0, u32::MAX, u32::MAX, &p),
                node(2, 0, 1, &[]),
            ],
            2,
            3,
        );
        let (d, seq) = hash_raw_mode(s.as_slice(), CanonMode::Kept, true).unwrap();
        assert_eq!(seq.len() as u64, d.nodes);
        assert_eq!(seq[0], seq[1]);
        assert_ne!(seq[2], seq[0]);
        let (d2, empty) = hash_raw_mode(s.as_slice(), CanonMode::Kept, false).unwrap();
        assert_eq!(d.dag_digest, d2.dag_digest);
        assert!(empty.is_empty());
    }

    #[test]
    fn import_leaf_hypothesis_order_is_not_observable() {
        let h1 = tm_const("A", ty_bool());
        let h2 = tm_const("B", ty_bool());
        let mk = |first: &[u8], second: &[u8]| {
            let mut p = Vec::new();
            put_u32(&mut p, 2);
            p.extend_from_slice(first);
            p.extend_from_slice(second);
            p.extend_from_slice(&tm_const("C", ty_bool()));
            p
        };
        let a = hash(&[node(14, u32::MAX, u32::MAX, &mk(&h1, &h2))], 0, 1);
        let b = hash(&[node(14, u32::MAX, u32::MAX, &mk(&h2, &h1))], 0, 1);
        assert_eq!(a.dag_digest, b.dag_digest);
        assert_eq!(a.import_total, 1);
        assert_eq!(a.internal_total, 0);
    }

    #[test]
    fn import_leaf_identity_is_its_statement() {
        let h1 = tm_const("A", ty_bool());
        let mk = |concl: &[u8]| {
            let mut p = Vec::new();
            put_u32(&mut p, 1);
            p.extend_from_slice(&h1);
            p.extend_from_slice(concl);
            p
        };
        let a = hash(&[node(14, u32::MAX, u32::MAX, &mk(&tm_const("C", ty_bool())))], 0, 1);
        let b = hash(&[node(14, u32::MAX, u32::MAX, &mk(&tm_const("D", ty_bool())))], 0, 1);
        assert_ne!(a.imports[0].0, b.imports[0].0);
    }

    #[test]
    fn trailing_payload_is_refused() {
        let mut payload = tm_var("p", ty_bool());
        payload.push(0xff);
        let rec = vec![node(0, u32::MAX, u32::MAX, &payload)];
        assert!(hash_raw(stream(&rec, 0, 1).as_slice()).is_err());
    }

    #[test]
    fn out_of_order_parent_is_refused() {
        let rec = vec![node(2, 0, u32::MAX, &[])];
        assert!(hash_raw(stream(&rec, 0, 1).as_slice()).is_err());
    }

    // -- overlap arithmetic ---------------------------------------------

    fn write_indices(tag: &str, a: &HashedDag, b: &HashedDag) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
        let d = tmpdir(tag);
        let pa = d.join("a.idx");
        let pb = d.join("b.idx");
        write_index(&pa, &a.internal).unwrap();
        write_index(&pb, &b.internal).unwrap();
        (d, pa, pb)
    }

    #[test]
    fn overlap_self_is_one() {
        let recs = vec![
            node(0, u32::MAX, u32::MAX, &tm_var("p", ty_bool())),
            node(5, u32::MAX, u32::MAX, &tm_term_eq()),
        ];
        let a = hash(&recs, 1, 2);
        let (d, pa, pb) = write_indices("self", &a, &a);
        let s = merge_files(&pa, &pb).unwrap();
        assert_eq!(s.set_intersection, a.internal_distinct);
        assert!((s.overlap() - 1.0).abs() < 1e-12);
        assert!((s.jaccard() - 1.0).abs() < 1e-12);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn overlap_disjoint_is_zero() {
        let a = hash(&[node(0, u32::MAX, u32::MAX, &tm_var("p", ty_bool()))], 0, 1);
        let b = hash(&[node(0, u32::MAX, u32::MAX, &tm_var("q", ty_bool()))], 0, 1);
        let (d, pa, pb) = write_indices("disjoint", &a, &b);
        let s = merge_files(&pa, &pb).unwrap();
        assert_eq!(s.set_intersection, 0);
        assert_eq!(s.overlap(), 0.0);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn overlap_counts_shared_and_multiplicity() {
        let p = tm_var("p", ty_bool());
        let q = tm_var("q", ty_bool());
        // Generated: p, p, q.  Human: p, r.
        let a = hash(
            &[
                node(0, u32::MAX, u32::MAX, &p),
                node(0, u32::MAX, u32::MAX, &p),
                node(0, u32::MAX, u32::MAX, &q),
            ],
            2,
            3,
        );
        let b = hash(
            &[
                node(0, u32::MAX, u32::MAX, &p),
                node(0, u32::MAX, u32::MAX, &tm_var("r", ty_bool())),
            ],
            1,
            2,
        );
        let (d, pa, pb) = write_indices("partial", &a, &b);
        let s = merge_files(&pa, &pb).unwrap();
        assert_eq!(s.a_distinct, 2);
        assert_eq!(s.b_distinct, 2);
        assert_eq!(s.set_intersection, 1);
        assert_eq!(s.multiset_intersection, 1);
        assert!((s.overlap() - 0.5).abs() < 1e-12);
        assert!((s.jaccard() - 1.0 / 3.0).abs() < 1e-12);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn index_round_trips() {
        let a = hash(&[node(0, u32::MAX, u32::MAX, &tm_var("p", ty_bool()))], 0, 1);
        let d = tmpdir("roundtrip");
        let path = d.join("i.idx");
        write_index(&path, &a.internal).unwrap();
        let back = read_index(&path).unwrap();
        assert_eq!(back, a.internal);
        std::fs::remove_dir_all(d).ok();
    }

    fn tm_term_eq() -> Vec<u8> {
        let b = ty_bool();
        tm_comb(
            tm_comb(tm_const("=", ty_fun(b.clone(), ty_fun(b.clone(), b.clone()))), tm_const("p", b.clone())),
            tm_const("p", b),
        )
    }
}
