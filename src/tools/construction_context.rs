//! Shared typed construction context (T11.118.16).
//!
//! This module is the single construction-side state owned by the production
//! Rust construction path.  It replaces the ad-hoc state that previously lived
//! inside individual standalone tools.  A [`ConstructionContext`] owns:
//!
//! * [`CanonicalSemantics`] — the canonical semantics record for the
//!   construction (knowledge mode plus content-addressed canonical entries);
//! * [`ExactWorkspace`] — the exact-value workspace (integer, rational and
//!   canonical exact-text entries) shared by exact arithmetic consumers;
//! * [`DependencyGraph`] — an acyclic, content-addressed dependency graph over
//!   the construction's semantics, recognitions, solver results and outputs;
//! * [`ResidualState`] — typed residual obligations (open, discharged or
//!   residual) with deterministic read-out;
//! * [`PermittedCacheCapabilities`] — the typed, fail-closed set of cache
//!   capabilities a context permits.  Consumers must obtain a
//!   [`CapabilityGrant`] through [`ConstructionContext::require_capability`]
//!   before accessing a cache; a missing capability is a typed
//!   [`ContextRefusal::CapabilityNotPermitted`], never a silent success.
//!
//! The module is deliberately self-contained (standard library only) so that
//! both crate consumers (`crate::tools::*`) and the standalone Rust tools under
//! `tools/` can include the same file via `#[path]` and therefore share one
//! definition of the context and its fingerprints.  No target, modulus, atom
//! name or routine name is special-cased anywhere here.
//!
//! # Trust boundary
//!
//! The context is bookkeeping for the construction path.  It mints no kernel
//! verdict and proves no obligation; it records what was constructed and which
//! capabilities were used so refusals and measurements are typed and
//! reproducible.  A `Discharged` residual entry means a consumer reported it
//! discharged through the typed API, not that a kernel accepted it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Schema token for the canonical context serialisation.
pub const SCHEMA: &str = "tekmerion.construction-context/v1";

// ---------------------------------------------------------------------------
// Self-contained SHA-256 (shared by crate and standalone tools)
// ---------------------------------------------------------------------------

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Lowercase hex SHA-256 of `bytes`.  Self-contained so the context has the
/// same fingerprint in the crate and in the standalone `tools/` binaries.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded = bytes.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for word in h {
        for byte in word.to_be_bytes() {
            out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
            out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
        }
    }
    out
}

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// ---------------------------------------------------------------------------
// Knowledge mode
// ---------------------------------------------------------------------------

/// Knowledge tier carried by a construction context.  The tier only labels the
/// context; policy enforcement remains with the canonicalisation fence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KnowledgeMode {
    Development,
    Production,
    Sealed,
}

impl KnowledgeMode {
    pub const ALL: &'static [KnowledgeMode] = &[
        KnowledgeMode::Development,
        KnowledgeMode::Production,
        KnowledgeMode::Sealed,
    ];

    pub fn token(self) -> &'static str {
        match self {
            KnowledgeMode::Development => "development",
            KnowledgeMode::Production => "production",
            KnowledgeMode::Sealed => "sealed",
        }
    }

    pub fn parse(token: &str) -> Option<KnowledgeMode> {
        match token {
            "development" => Some(KnowledgeMode::Development),
            "production" => Some(KnowledgeMode::Production),
            "sealed" => Some(KnowledgeMode::Sealed),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Capabilities
// ---------------------------------------------------------------------------

/// Typed cache capability names.  A context permits only the capabilities it
/// was constructed with; access is fail-closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CacheCapability {
    ProductLatticeRecognition,
    AdaptiveExactSolve,
    IncrementalDsfb,
    CanonicalSemantics,
    SnapshotStore,
    LemmaCache,
    InstructionSimulation,
}

impl CacheCapability {
    pub const ALL: &'static [CacheCapability] = &[
        CacheCapability::ProductLatticeRecognition,
        CacheCapability::AdaptiveExactSolve,
        CacheCapability::IncrementalDsfb,
        CacheCapability::CanonicalSemantics,
        CacheCapability::SnapshotStore,
        CacheCapability::LemmaCache,
        CacheCapability::InstructionSimulation,
    ];

    pub fn token(self) -> &'static str {
        match self {
            CacheCapability::ProductLatticeRecognition => "product-lattice-recognition",
            CacheCapability::AdaptiveExactSolve => "adaptive-exact-solve",
            CacheCapability::IncrementalDsfb => "incremental-dsfb",
            CacheCapability::CanonicalSemantics => "canonical-semantics",
            CacheCapability::SnapshotStore => "snapshot-store",
            CacheCapability::LemmaCache => "lemma-cache",
            CacheCapability::InstructionSimulation => "instruction-simulation",
        }
    }

    pub fn parse(token: &str) -> Option<CacheCapability> {
        CacheCapability::ALL
            .iter()
            .copied()
            .find(|cap| cap.token() == token)
    }
}

impl fmt::Display for CacheCapability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.token())
    }
}

/// The set of cache capabilities a context permits.  Empty by default: a new
/// permission list grants nothing until a capability is explicitly allowed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PermittedCacheCapabilities {
    allowed: BTreeSet<CacheCapability>,
}

impl PermittedCacheCapabilities {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn all() -> Self {
        PermittedCacheCapabilities {
            allowed: CacheCapability::ALL.iter().copied().collect(),
        }
    }

    pub fn from_capabilities(capabilities: &[CacheCapability]) -> Self {
        PermittedCacheCapabilities {
            allowed: capabilities.iter().copied().collect(),
        }
    }

    pub fn permit(&mut self, capability: CacheCapability) {
        self.allowed.insert(capability);
    }

    pub fn revoke(&mut self, capability: CacheCapability) {
        self.allowed.remove(&capability);
    }

    pub fn allows(&self, capability: CacheCapability) -> bool {
        self.allowed.contains(&capability)
    }

    pub fn tokens(&self) -> Vec<&'static str> {
        self.allowed
            .iter()
            .map(|capability| capability.token())
            .collect()
    }

    pub fn len(&self) -> usize {
        self.allowed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.allowed.is_empty()
    }
}

/// A typed permission token issued by [`ConstructionContext::require_capability`].
/// Its field is private, so a consumer cannot forge a grant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityGrant {
    capability: CacheCapability,
    consumer: String,
}

impl CapabilityGrant {
    pub fn capability(&self) -> CacheCapability {
        self.capability
    }

    pub fn consumer(&self) -> &str {
        &self.consumer
    }
}

// ---------------------------------------------------------------------------
// Refusals
// ---------------------------------------------------------------------------

/// Typed construction-context refusal.  Every variant carries a stable code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextRefusal {
    CapabilityNotPermitted {
        capability: CacheCapability,
        consumer: String,
    },
    EmptyKey {
        field: &'static str,
    },
    SemanticConflict {
        key: String,
        existing: String,
        requested: String,
    },
    WorkspaceConflict {
        key: String,
        existing: String,
        requested: String,
    },
    WorkspaceMissing {
        key: String,
    },
    WorkspaceTypeMismatch {
        key: String,
        expected: &'static str,
    },
    DuplicateNodeConflict {
        id: String,
    },
    MissingDependency {
        node: String,
        dependency: String,
    },
    DuplicateResidual {
        key: String,
    },
    MissingResidual {
        key: String,
    },
    ResidualStateConflict {
        key: String,
        current: &'static str,
    },
}

impl ContextRefusal {
    /// Stable refusal identifier.
    pub fn code(&self) -> &'static str {
        match self {
            ContextRefusal::CapabilityNotPermitted { .. } => "ConstructionCapabilityRefused",
            ContextRefusal::EmptyKey { .. } => "ConstructionContextEmptyKey",
            ContextRefusal::SemanticConflict { .. } => "ConstructionSemanticConflict",
            ContextRefusal::WorkspaceConflict { .. } => "ConstructionWorkspaceConflict",
            ContextRefusal::WorkspaceMissing { .. } => "ConstructionWorkspaceMissing",
            ContextRefusal::WorkspaceTypeMismatch { .. } => "ConstructionWorkspaceTypeMismatch",
            ContextRefusal::DuplicateNodeConflict { .. } => "ConstructionDependencyConflict",
            ContextRefusal::MissingDependency { .. } => "ConstructionMissingDependency",
            ContextRefusal::DuplicateResidual { .. } => "ConstructionDuplicateResidual",
            ContextRefusal::MissingResidual { .. } => "ConstructionMissingResidual",
            ContextRefusal::ResidualStateConflict { .. } => "ConstructionResidualStateConflict",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            ContextRefusal::CapabilityNotPermitted {
                capability,
                consumer,
            } => format!(
                "cache capability `{}` is not permitted for consumer `{consumer}`",
                capability.token()
            ),
            ContextRefusal::EmptyKey { field } => format!("{field} must be non-empty"),
            ContextRefusal::SemanticConflict {
                key,
                existing,
                requested,
            } => format!(
                "canonical semantics key `{key}` conflicts: existing={existing:?} requested={requested:?}"
            ),
            ContextRefusal::WorkspaceConflict {
                key,
                existing,
                requested,
            } => format!(
                "exact workspace key `{key}` conflicts: existing={existing} requested={requested}"
            ),
            ContextRefusal::WorkspaceMissing { key } => {
                format!("exact workspace key `{key}` is absent")
            }
            ContextRefusal::WorkspaceTypeMismatch { key, expected } => {
                format!("exact workspace key `{key}` is not {expected}")
            }
            ContextRefusal::DuplicateNodeConflict { id } => {
                format!("dependency node `{id}` was re-registered with different content")
            }
            ContextRefusal::MissingDependency { node, dependency } => {
                format!("dependency node `{node}` depends on missing node `{dependency}`")
            }
            ContextRefusal::DuplicateResidual { key } => {
                format!("residual key `{key}` is already registered")
            }
            ContextRefusal::MissingResidual { key } => {
                format!("residual key `{key}` is not registered")
            }
            ContextRefusal::ResidualStateConflict { key, current } => {
                format!("residual `{key}` cannot transition from `{current}`")
            }
        }
    }
}

impl fmt::Display for ContextRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.detail())
    }
}

impl std::error::Error for ContextRefusal {}

// ---------------------------------------------------------------------------
// Canonical semantics
// ---------------------------------------------------------------------------

/// Canonical semantics owned by the context: the mode plus canonical,
/// content-addressed entries.  Re-registering the same key with the same value
/// is idempotent; a conflicting value is a typed refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalSemantics {
    mode: KnowledgeMode,
    entries: BTreeMap<String, String>,
}

impl CanonicalSemantics {
    pub fn new(mode: KnowledgeMode) -> Self {
        CanonicalSemantics {
            mode,
            entries: BTreeMap::new(),
        }
    }

    pub fn mode(&self) -> KnowledgeMode {
        self.mode
    }

    pub fn register(&mut self, key: &str, canonical_value: &str) -> Result<(), ContextRefusal> {
        if key.is_empty() {
            return Err(ContextRefusal::EmptyKey {
                field: "semantics key",
            });
        }
        if let Some(existing) = self.entries.get(key) {
            if existing != canonical_value {
                return Err(ContextRefusal::SemanticConflict {
                    key: key.to_string(),
                    existing: existing.clone(),
                    requested: canonical_value.to_string(),
                });
            }
            return Ok(());
        }
        self.entries
            .insert(key.to_string(), canonical_value.to_string());
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Canonical rendering of the semantics record.
    pub fn canonical_string(&self) -> String {
        let mut out = String::new();
        out.push_str("mode=");
        out.push_str(self.mode.token());
        for (key, value) in &self.entries {
            out.push('\n');
            out.push_str(key);
            out.push('=');
            out.push_str(value);
        }
        out
    }

    /// Content fingerprint of the canonical semantics record.
    pub fn fingerprint(&self) -> String {
        sha256_hex(self.canonical_string().as_bytes())
    }
}

// ---------------------------------------------------------------------------
// Exact workspace
// ---------------------------------------------------------------------------

/// A typed exact value stored in the workspace.  `Rational` is always stored
/// normalised with `denominator > 0`.  `Text` carries a canonical exact token
/// (for example a large decimal integer) produced by an exact-arithmetic
/// consumer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExactValue {
    Int(i128),
    Rational { numerator: i128, denominator: i128 },
    Text(String),
}

impl ExactValue {
    pub fn render(&self) -> String {
        match self {
            ExactValue::Int(value) => format!("int:{value}"),
            ExactValue::Rational {
                numerator,
                denominator,
            } => format!("rational:{numerator}/{denominator}"),
            ExactValue::Text(text) => format!("text:{text}"),
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            ExactValue::Int(_) => "an integer",
            ExactValue::Rational { .. } => "a rational",
            ExactValue::Text(_) => "a text value",
        }
    }
}

/// The exact workspace: typed exact values keyed by canonical names.  The
/// workspace never stores an inexact or unnormalised value and refuses a
/// conflicting re-insertion.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExactWorkspace {
    entries: BTreeMap<String, ExactValue>,
    operations: u64,
}

impl ExactWorkspace {
    pub fn new() -> Self {
        Self::default()
    }

    fn insert_value(&mut self, key: &str, value: ExactValue) -> Result<(), ContextRefusal> {
        if key.is_empty() {
            return Err(ContextRefusal::EmptyKey {
                field: "workspace key",
            });
        }
        if let Some(existing) = self.entries.get(key) {
            if existing != &value {
                return Err(ContextRefusal::WorkspaceConflict {
                    key: key.to_string(),
                    existing: existing.render(),
                    requested: value.render(),
                });
            }
            return Ok(());
        }
        self.entries.insert(key.to_string(), value);
        self.operations = self.operations.saturating_add(1);
        Ok(())
    }

    pub fn insert_int(&mut self, key: &str, value: i128) -> Result<(), ContextRefusal> {
        self.insert_value(key, ExactValue::Int(value))
    }

    pub fn insert_rational(
        &mut self,
        key: &str,
        numerator: i128,
        denominator: i128,
    ) -> Result<(), ContextRefusal> {
        if denominator == 0 {
            return Err(ContextRefusal::WorkspaceTypeMismatch {
                key: key.to_string(),
                expected: "a rational with nonzero denominator",
            });
        }
        let (mut num, mut den) = if denominator < 0 {
            (-numerator, -denominator)
        } else {
            (numerator, denominator)
        };
        if num == 0 {
            den = 1;
        } else {
            let mut a = num.unsigned_abs() as u128;
            let mut b = den.unsigned_abs() as u128;
            while b != 0 {
                let r = a % b;
                a = b;
                b = r;
            }
            let gcd = a.max(1);
            if gcd > 1 {
                num /= gcd as i128;
                den /= gcd as i128;
            }
        }
        self.insert_value(
            key,
            ExactValue::Rational {
                numerator: num,
                denominator: den,
            },
        )
    }

    pub fn insert_text(&mut self, key: &str, value: &str) -> Result<(), ContextRefusal> {
        self.insert_value(key, ExactValue::Text(value.to_string()))
    }

    pub fn get(&self, key: &str) -> Option<&ExactValue> {
        self.entries.get(key)
    }

    pub fn get_int(&self, key: &str) -> Result<i128, ContextRefusal> {
        match self.entries.get(key) {
            Some(ExactValue::Int(value)) => Ok(*value),
            Some(other) => Err(ContextRefusal::WorkspaceTypeMismatch {
                key: key.to_string(),
                expected: other.kind(),
            }),
            None => Err(ContextRefusal::WorkspaceMissing {
                key: key.to_string(),
            }),
        }
    }

    pub fn entries(&self) -> &BTreeMap<String, ExactValue> {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn operations(&self) -> u64 {
        self.operations
    }

    pub fn canonical_string(&self) -> String {
        let mut out = String::new();
        for (key, value) in &self.entries {
            out.push_str(key);
            out.push('=');
            out.push_str(&value.render());
            out.push('\n');
        }
        out
    }

    pub fn fingerprint(&self) -> String {
        sha256_hex(self.canonical_string().as_bytes())
    }
}

// ---------------------------------------------------------------------------
// Dependency graph
// ---------------------------------------------------------------------------

/// One content-addressed node of the construction dependency graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyNode {
    pub id: String,
    pub kind: String,
    pub digest: String,
    pub dependencies: Vec<String>,
}

/// Monotone, acyclic dependency graph.  Nodes may only depend on nodes already
/// registered, so a cycle is impossible by construction; a duplicate
/// re-registration with different content is a typed conflict.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DependencyGraph {
    nodes: BTreeMap<String, DependencyNode>,
    edges: usize,
}

impl DependencyGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        id: &str,
        kind: &str,
        digest: &str,
        dependencies: &[&str],
    ) -> Result<(), ContextRefusal> {
        if id.is_empty() {
            return Err(ContextRefusal::EmptyKey { field: "node id" });
        }
        if kind.is_empty() {
            return Err(ContextRefusal::EmptyKey { field: "node kind" });
        }
        if digest.is_empty() {
            return Err(ContextRefusal::EmptyKey {
                field: "node digest",
            });
        }
        let mut deps: Vec<String> = dependencies.iter().map(|dep| dep.to_string()).collect();
        for dep in &deps {
            if dep == id {
                return Err(ContextRefusal::MissingDependency {
                    node: id.to_string(),
                    dependency: dep.clone(),
                });
            }
            if !self.nodes.contains_key(dep) {
                return Err(ContextRefusal::MissingDependency {
                    node: id.to_string(),
                    dependency: dep.clone(),
                });
            }
        }
        deps.sort();
        deps.dedup();
        let candidate = DependencyNode {
            id: id.to_string(),
            kind: kind.to_string(),
            digest: digest.to_string(),
            dependencies: deps,
        };
        if let Some(existing) = self.nodes.get(id) {
            if existing != &candidate {
                return Err(ContextRefusal::DuplicateNodeConflict { id: id.to_string() });
            }
            return Ok(());
        }
        self.edges = self.edges.saturating_add(candidate.dependencies.len());
        self.nodes.insert(id.to_string(), candidate);
        Ok(())
    }

    pub fn node(&self, id: &str) -> Option<&DependencyNode> {
        self.nodes.get(id)
    }

    pub fn nodes(&self) -> &BTreeMap<String, DependencyNode> {
        &self.nodes
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges
    }

    /// Deterministic topological order (dependencies before dependents).  The
    /// graph is acyclic by construction; ties break by node id.
    pub fn topological_order(&self) -> Vec<String> {
        let mut remaining: BTreeMap<&str, usize> = self
            .nodes
            .iter()
            .map(|(id, node)| (id.as_str(), node.dependencies.len()))
            .collect();
        let mut ready: BTreeSet<&str> = remaining
            .iter()
            .filter(|(_, count)| **count == 0)
            .map(|(id, _)| *id)
            .collect();
        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(next) = ready.iter().next().copied() {
            ready.remove(next);
            remaining.remove(next);
            order.push(next.to_string());
            for (id, node) in &self.nodes {
                if remaining.contains_key(id.as_str())
                    && node.dependencies.iter().any(|dep| dep == next)
                {
                    if let Some(count) = remaining.get_mut(id.as_str()) {
                        *count -= 1;
                        if *count == 0 {
                            ready.insert(id.as_str());
                        }
                    }
                }
            }
        }
        order
    }

    pub fn canonical_string(&self) -> String {
        let mut out = String::new();
        for id in self.topological_order() {
            if let Some(node) = self.nodes.get(&id) {
                out.push_str(&node.id);
                out.push('|');
                out.push_str(&node.kind);
                out.push('|');
                out.push_str(&node.digest);
                out.push('|');
                out.push_str(&node.dependencies.join(","));
                out.push('\n');
            }
        }
        out
    }

    pub fn fingerprint(&self) -> String {
        sha256_hex(self.canonical_string().as_bytes())
    }
}

// ---------------------------------------------------------------------------
// Residual state
// ---------------------------------------------------------------------------

/// Status of a typed residual obligation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResidualStatus {
    Open,
    Discharged,
    Residual,
}

impl ResidualStatus {
    pub fn token(self) -> &'static str {
        match self {
            ResidualStatus::Open => "open",
            ResidualStatus::Discharged => "discharged",
            ResidualStatus::Residual => "residual",
        }
    }
}

/// One registered residual obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidualEntry {
    pub key: String,
    pub obligation: String,
    pub status: ResidualStatus,
    pub detail: String,
}

/// Typed residual state owned by the construction context.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResidualState {
    entries: BTreeMap<String, ResidualEntry>,
}

impl ResidualState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_open(
        &mut self,
        key: &str,
        obligation: &str,
        detail: &str,
    ) -> Result<(), ContextRefusal> {
        if key.is_empty() {
            return Err(ContextRefusal::EmptyKey {
                field: "residual key",
            });
        }
        if obligation.is_empty() {
            return Err(ContextRefusal::EmptyKey {
                field: "residual obligation",
            });
        }
        if self.entries.contains_key(key) {
            return Err(ContextRefusal::DuplicateResidual {
                key: key.to_string(),
            });
        }
        self.entries.insert(
            key.to_string(),
            ResidualEntry {
                key: key.to_string(),
                obligation: obligation.to_string(),
                status: ResidualStatus::Open,
                detail: detail.to_string(),
            },
        );
        Ok(())
    }

    pub fn discharge(&mut self, key: &str, detail: &str) -> Result<(), ContextRefusal> {
        self.transition(key, ResidualStatus::Discharged, detail)
    }

    pub fn mark_residual(&mut self, key: &str, detail: &str) -> Result<(), ContextRefusal> {
        self.transition(key, ResidualStatus::Residual, detail)
    }

    fn transition(
        &mut self,
        key: &str,
        status: ResidualStatus,
        detail: &str,
    ) -> Result<(), ContextRefusal> {
        let Some(entry) = self.entries.get_mut(key) else {
            return Err(ContextRefusal::MissingResidual {
                key: key.to_string(),
            });
        };
        if entry.status == ResidualStatus::Discharged {
            return Err(ContextRefusal::ResidualStateConflict {
                key: key.to_string(),
                current: entry.status.token(),
            });
        }
        entry.status = status;
        entry.detail = detail.to_string();
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<&ResidualEntry> {
        self.entries.get(key)
    }

    pub fn entries(&self) -> &BTreeMap<String, ResidualEntry> {
        &self.entries
    }

    pub fn count(&self, status: ResidualStatus) -> usize {
        self.entries
            .values()
            .filter(|entry| entry.status == status)
            .count()
    }

    pub fn open_count(&self) -> usize {
        self.count(ResidualStatus::Open)
    }

    pub fn discharged_count(&self) -> usize {
        self.count(ResidualStatus::Discharged)
    }

    pub fn residual_count(&self) -> usize {
        self.count(ResidualStatus::Residual)
    }

    pub fn is_clean(&self) -> bool {
        self.open_count() == 0 && self.residual_count() == 0
    }

    pub fn canonical_string(&self) -> String {
        let mut out = String::new();
        for (key, entry) in &self.entries {
            out.push_str(key);
            out.push('|');
            out.push_str(&entry.obligation);
            out.push('|');
            out.push_str(entry.status.token());
            out.push('|');
            out.push_str(&entry.detail);
            out.push('\n');
        }
        out
    }

    pub fn fingerprint(&self) -> String {
        sha256_hex(self.canonical_string().as_bytes())
    }
}

// ---------------------------------------------------------------------------
// Context
// ---------------------------------------------------------------------------

/// Summary of a construction context, deterministic for identical contexts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextSummary {
    pub mode: KnowledgeMode,
    pub capabilities: Vec<&'static str>,
    pub grants: usize,
    pub semantics_entries: usize,
    pub workspace_entries: usize,
    pub workspace_operations: u64,
    pub dependency_nodes: usize,
    pub dependency_edges: usize,
    pub residual_open: usize,
    pub residual_discharged: usize,
    pub residual_residual: usize,
    pub digest: String,
}

impl ContextSummary {
    pub fn render(&self) -> String {
        format!(
            "mode={} digest={} capabilities={} grants={} semantics={} workspace={} workspace_ops={} nodes={} edges={} residual_open={} residual_discharged={} residual_residual={}",
            self.mode.token(),
            self.digest,
            if self.capabilities.is_empty() {
                "-".to_string()
            } else {
                self.capabilities.join(",")
            },
            self.grants,
            self.semantics_entries,
            self.workspace_entries,
            self.workspace_operations,
            self.dependency_nodes,
            self.dependency_edges,
            self.residual_open,
            self.residual_discharged,
            self.residual_residual,
        )
    }
}

/// The shared typed construction context.
///
/// Owns the canonical semantics, exact workspace, dependency graph, residual
/// state and permitted cache capabilities.  Consumers must acquire a
/// capability grant before using a cache; the context records every grant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructionContext {
    semantics: CanonicalSemantics,
    workspace: ExactWorkspace,
    dependency_graph: DependencyGraph,
    residual_state: ResidualState,
    capabilities: PermittedCacheCapabilities,
    grants: Vec<CapabilityGrant>,
}

impl ConstructionContext {
    pub fn new(mode: KnowledgeMode, capabilities: PermittedCacheCapabilities) -> Self {
        ConstructionContext {
            semantics: CanonicalSemantics::new(mode),
            workspace: ExactWorkspace::new(),
            dependency_graph: DependencyGraph::new(),
            residual_state: ResidualState::new(),
            capabilities,
            grants: Vec::new(),
        }
    }

    /// A development context permitting every cache capability.  Convenience
    /// for existing callers that previously ran a standalone tool directly.
    pub fn development_all() -> Self {
        Self::new(
            KnowledgeMode::Development,
            PermittedCacheCapabilities::all(),
        )
    }

    /// A development context with an explicit selected capability set.
    pub fn development_with(capabilities: &[CacheCapability]) -> Self {
        Self::new(
            KnowledgeMode::Development,
            PermittedCacheCapabilities::from_capabilities(capabilities),
        )
    }

    /// A sealed context with an explicit capability set.  It grants nothing
    /// unless the caller lists the capabilities explicitly.
    pub fn sealed_with(capabilities: &[CacheCapability]) -> Self {
        Self::new(
            KnowledgeMode::Sealed,
            PermittedCacheCapabilities::from_capabilities(capabilities),
        )
    }

    pub fn mode(&self) -> KnowledgeMode {
        self.semantics.mode()
    }

    pub fn capabilities(&self) -> &PermittedCacheCapabilities {
        &self.capabilities
    }

    pub fn grants(&self) -> &[CapabilityGrant] {
        &self.grants
    }

    /// Typed, fail-closed capability acquisition.  A refused capability is not
    /// recorded as a grant and never reaches a cache.
    pub fn require_capability(
        &mut self,
        capability: CacheCapability,
        consumer: &str,
    ) -> Result<CapabilityGrant, ContextRefusal> {
        if !self.capabilities.allows(capability) {
            return Err(ContextRefusal::CapabilityNotPermitted {
                capability,
                consumer: consumer.to_string(),
            });
        }
        let grant = CapabilityGrant {
            capability,
            consumer: consumer.to_string(),
        };
        self.grants.push(grant.clone());
        Ok(grant)
    }

    pub fn canonical_semantics(&self) -> &CanonicalSemantics {
        &self.semantics
    }

    pub fn canonical_semantics_mut(&mut self) -> &mut CanonicalSemantics {
        &mut self.semantics
    }

    pub fn exact_workspace(&self) -> &ExactWorkspace {
        &self.workspace
    }

    pub fn exact_workspace_mut(&mut self) -> &mut ExactWorkspace {
        &mut self.workspace
    }

    pub fn dependency_graph(&self) -> &DependencyGraph {
        &self.dependency_graph
    }

    pub fn dependency_graph_mut(&mut self) -> &mut DependencyGraph {
        &mut self.dependency_graph
    }

    pub fn residual_state(&self) -> &ResidualState {
        &self.residual_state
    }

    pub fn residual_state_mut(&mut self) -> &mut ResidualState {
        &mut self.residual_state
    }

    // Convenience recorders over the owned parts.

    pub fn record_semantics(&mut self, key: &str, value: &str) -> Result<(), ContextRefusal> {
        self.semantics.register(key, value)
    }

    pub fn record_exact_int(&mut self, key: &str, value: i128) -> Result<(), ContextRefusal> {
        self.workspace.insert_int(key, value)
    }

    pub fn record_exact_text(&mut self, key: &str, value: &str) -> Result<(), ContextRefusal> {
        self.workspace.insert_text(key, value)
    }

    pub fn record_dependency(
        &mut self,
        id: &str,
        kind: &str,
        digest: &str,
        dependencies: &[&str],
    ) -> Result<(), ContextRefusal> {
        self.dependency_graph
            .register(id, kind, digest, dependencies)
    }

    pub fn open_residual(
        &mut self,
        key: &str,
        obligation: &str,
        detail: &str,
    ) -> Result<(), ContextRefusal> {
        self.residual_state.register_open(key, obligation, detail)
    }

    pub fn discharge_residual(&mut self, key: &str, detail: &str) -> Result<(), ContextRefusal> {
        self.residual_state.discharge(key, detail)
    }

    pub fn mark_residual(&mut self, key: &str, detail: &str) -> Result<(), ContextRefusal> {
        self.residual_state.mark_residual(key, detail)
    }

    pub fn digest(&self) -> String {
        let mut material = String::new();
        material.push_str(SCHEMA);
        material.push('\n');
        material.push_str(&self.semantics.canonical_string());
        material.push_str("\n--workspace--\n");
        material.push_str(&self.workspace.canonical_string());
        material.push_str("--deps--\n");
        material.push_str(&self.dependency_graph.canonical_string());
        material.push_str("--residual--\n");
        material.push_str(&self.residual_state.canonical_string());
        material.push_str("--capabilities--\n");
        material.push_str(&self.capabilities.tokens().join(","));
        material.push_str("\n--grants--\n");
        for grant in &self.grants {
            material.push_str(grant.capability().token());
            material.push('@');
            material.push_str(grant.consumer());
            material.push('\n');
        }
        sha256_hex(material.as_bytes())
    }

    pub fn summary(&self) -> ContextSummary {
        ContextSummary {
            mode: self.mode(),
            capabilities: self.capabilities.tokens(),
            grants: self.grants.len(),
            semantics_entries: self.semantics.len(),
            workspace_entries: self.workspace.len(),
            workspace_operations: self.workspace.operations(),
            dependency_nodes: self.dependency_graph.node_count(),
            dependency_edges: self.dependency_graph.edge_count(),
            residual_open: self.residual_state.open_count(),
            residual_discharged: self.residual_state.discharged_count(),
            residual_residual: self.residual_state.residual_count(),
            digest: self.digest(),
        }
    }

    /// Deterministic canonical JSON rendering of the context state.
    pub fn to_canonical_json(&self) -> String {
        let mut out = String::new();
        out.push('{');
        out.push_str(&format!("\"schema\":{}", json_escape(SCHEMA)));
        out.push_str(&format!(",\"mode\":{}", json_escape(self.mode().token())));
        out.push_str(",\"capabilities\":[");
        for (index, cap) in self.capabilities.tokens().iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&json_escape(cap));
        }
        out.push_str("],\"grants\":[");
        for (index, grant) in self.grants.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"capability\":{},\"consumer\":{}}}",
                json_escape(grant.capability().token()),
                json_escape(grant.consumer())
            ));
        }
        out.push_str("],\"canonical_semantics\":{");
        out.push_str(&format!(
            "\"fingerprint\":{},\"entries\":{{",
            json_escape(&self.semantics.fingerprint())
        ));
        for (index, (key, value)) in self.semantics.entries().iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&format!("{}:{}", json_escape(key), json_escape(value)));
        }
        out.push_str("}},\"exact_workspace\":{");
        out.push_str(&format!(
            "\"fingerprint\":{},\"operations\":{},\"entries\":{{",
            json_escape(&self.workspace.fingerprint()),
            self.workspace.operations()
        ));
        for (index, (key, value)) in self.workspace.entries().iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{}:{}",
                json_escape(key),
                json_escape(&value.render())
            ));
        }
        out.push_str("}},\"dependency_graph\":{");
        out.push_str(&format!(
            "\"fingerprint\":{},\"nodes\":{},",
            json_escape(&self.dependency_graph.fingerprint()),
            self.dependency_graph.node_count()
        ));
        out.push_str(&format!(
            "\"edges\":{},\"topological_order\":[",
            self.dependency_graph.edge_count()
        ));
        for (index, id) in self.dependency_graph.topological_order().iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&json_escape(id));
        }
        out.push_str("]},\"residual_state\":{");
        out.push_str(&format!(
            "\"fingerprint\":{},\"open\":{},\"discharged\":{},\"residual\":{},",
            json_escape(&self.residual_state.fingerprint()),
            self.residual_state.open_count(),
            self.residual_state.discharged_count(),
            self.residual_state.residual_count()
        ));
        out.push_str("\"entries\":[");
        for (index, entry) in self.residual_state.entries().values().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"key\":{},\"obligation\":{},\"status\":{},\"detail\":{}}}",
                json_escape(&entry.key),
                json_escape(&entry.obligation),
                json_escape(entry.status.token()),
                json_escape(&entry.detail)
            ));
        }
        out.push_str("]}");
        out.push_str(&format!(",\"digest\":{}", json_escape(&self.digest())));
        out.push('}');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn context_owns_typed_state_and_refuses_unpermitted_capabilities() {
        let mut ctx = ConstructionContext::development_with(&[CacheCapability::AdaptiveExactSolve]);
        assert!(ctx
            .require_capability(CacheCapability::AdaptiveExactSolve, "solver")
            .is_ok());
        let refusal = ctx
            .require_capability(CacheCapability::ProductLatticeRecognition, "lattice")
            .unwrap_err();
        assert_eq!(refusal.code(), "ConstructionCapabilityRefused");
        assert_eq!(ctx.grants().len(), 1);
    }

    #[test]
    fn graph_is_acyclic_and_topological_order_is_deterministic() {
        let mut ctx = ConstructionContext::development_all();
        ctx.record_dependency("a", "input", "d1", &[]).unwrap();
        ctx.record_dependency("b", "input", "d2", &[]).unwrap();
        ctx.record_dependency("c", "output", "d3", &["b", "a"])
            .unwrap();
        assert_eq!(
            ctx.dependency_graph().topological_order(),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert!(ctx
            .record_dependency("d", "output", "d4", &["missing"])
            .is_err());
        assert_eq!(ctx.dependency_graph().node_count(), 3);
        assert_eq!(ctx.dependency_graph().edge_count(), 2);
    }

    #[test]
    fn residual_state_transitions_are_typed() {
        let mut ctx = ConstructionContext::development_all();
        ctx.open_residual("r1", "obligation", "open").unwrap();
        assert!(!ctx.residual_state().is_clean());
        ctx.discharge_residual("r1", "ok").unwrap();
        assert!(ctx.residual_state().is_clean());
        assert!(ctx.discharge_residual("r1", "again").is_err());
        assert!(ctx.mark_residual("missing", "x").is_err());
    }
}
