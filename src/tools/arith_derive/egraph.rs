//! A small exact e-graph: equivalence classes over arithmetic expressions
//! (XCII.196).
//!
//! The coarse-signature bank ([`super::signature`]) keyed fingerprints on a
//! structural *shape string*: two residuals that share a degree/coefficient
//! multiset retrieve the same entry, but nothing records that a coarse atom and
//! the fine form it unfolds to denote the same object.  This module supplies the
//! missing identity: a union-find over interned [`ExprKey`]s, so `C` and
//! `X6 + B*X7` can be made to live in one [`EClassId`] and
//! [`ClassBank`] can key fingerprints on that class instead of on a string.
//!
//! # Only definitional unions
//!
//! This is deliberately **not** a general congruence-closure e-graph.  The only
//! unions performed are the ones a [`CoarseDefinition`] asserts: `define` puts
//! the atom and the exact relation equal to its expansion in one class.  No
//! rule is derived from the arguments of a term, no subterm is compared, and no
//! rewrite is applied.  A union therefore means exactly "these two denotations
//! are equal by definition", never "these expressions are congruent because
//! their children are".  That restriction is what keeps the structure exact: a
//! class id stands for a *definitional* identity, not a closure over arbitrary
//! algebraic facts.
//!
//! # Determinism
//!
//! Interning keeps first-insertion order in a `Vec`, unions always pick the
//! smaller class id as the new root, and [`ClassBank::retrieve`] sorts and
//! deduplicates.  No output depends on a hash map's iteration order, so the same
//! sequence of calls always yields the same ids and the same vectors.

use std::cell::Cell;
use std::collections::BTreeMap;

use super::coarsen::CoarseDefinition;
use super::expr::{LinearEquation, Quantity};
use super::signature::FingerprintClass;

/// A handle to one equivalence class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EClassId(pub u32);

/// An interned expression key.
///
/// An [`ExprKey::Atom`] is a single quantity; an [`ExprKey::Relation`] is a
/// linear form `Σ coefficient*monomial = 0`.  Two relation keys are equal
/// exactly when their canonical coefficient maps agree ([`LinearEquation::same_as`]),
/// so a key built in a different term order still finds the same class.
#[derive(Debug, Clone)]
pub enum ExprKey {
    /// A single quantity atom (a coarse symbol or a fine word).
    Atom(Quantity),
    /// A linear relation `Σ coefficient*monomial = 0`.
    Relation(LinearEquation),
}

impl PartialEq for ExprKey {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (ExprKey::Atom(left), ExprKey::Atom(right)) => left == right,
            (ExprKey::Relation(left), ExprKey::Relation(right)) => left.same_as(right),
            _ => false,
        }
    }
}

impl Eq for ExprKey {}

/// A union-find over interned expression keys, with definitions as unions.
///
/// The structure is deterministic: ids are assigned in interning order, and a
/// union always makes the smaller id the root.
#[derive(Debug, Clone, Default)]
pub struct EGraph {
    /// Union-find parent pointers.  A `Cell` lets [`EGraph::find`] compress
    /// paths through a shared reference.
    parents: Vec<Cell<EClassId>>,
    /// Interning table: `(key, class)` in first-insertion order.
    keys: Vec<(ExprKey, EClassId)>,
}

impl EGraph {
    /// An empty e-graph.
    pub fn new() -> EGraph {
        EGraph::default()
    }

    /// Intern `key`, returning the canonical class that contains it.
    ///
    /// An existing key (an atom equal by value, or a relation equal by
    /// [`LinearEquation::same_as`]) returns its current root; a new key gets a
    /// fresh class.  Interning does not itself union anything.
    pub fn key(&mut self, key: ExprKey) -> EClassId {
        if let Some((_, id)) = self.keys.iter().find(|(existing, _)| *existing == key) {
            return self.find(*id);
        }
        let id = EClassId(self.parents.len() as u32);
        self.parents.push(Cell::new(id));
        self.keys.push((key, id));
        id
    }

    /// The canonical representative of `id`, with path compression.
    pub fn find(&self, id: EClassId) -> EClassId {
        let mut root = id;
        while self.parents[root.0 as usize].get() != root {
            root = self.parents[root.0 as usize].get();
        }
        // Second pass: point every traversed node straight at the root.
        let mut current = id;
        while self.parents[current.0 as usize].get() != root {
            let next = self.parents[current.0 as usize].get();
            self.parents[current.0 as usize].set(root);
            current = next;
        }
        root
    }

    /// Union the classes of `a` and `b`, returning the merged root.
    ///
    /// The union is exact and idempotent: unioning a class with itself, or
    /// unioning an already-merged pair, returns the same root.  The smaller id
    /// becomes the root so the result is deterministic.
    pub fn union(&mut self, a: EClassId, b: EClassId) -> EClassId {
        let root_a = self.find(a);
        let root_b = self.find(b);
        if root_a == root_b {
            return root_a;
        }
        let (root, child) = if root_a.0 <= root_b.0 {
            (root_a, root_b)
        } else {
            (root_b, root_a)
        };
        self.parents[child.0 as usize].set(root);
        root
    }

    /// The canonical class of `key`, interning it if necessary.
    pub fn class_of(&mut self, key: &ExprKey) -> EClassId {
        self.key(key.clone())
    }

    /// Assert `atom = expansion` (a definition) and return the class containing
    /// both.
    ///
    /// This is the e-graph form of `C ≡ X6 + B*X7`: the atom `C` and the
    /// relation `X6 + B*X7 = 0` are interned and unioned.  Only the definition
    /// contributes the union; no congruence over the terms is derived.
    pub fn define(&mut self, definition: &CoarseDefinition) -> EClassId {
        let atom = self.key(ExprKey::Atom(definition.atom.clone()));
        let relation = self.key(ExprKey::Relation(definition.expansion.clone()));
        self.union(atom, relation)
    }
}

/// A class-keyed fingerprint index.
///
/// This is the class-keyed companion to [`super::signature::SignatureBank`]; it
/// does not change that bank's API.  A fingerprint stored against a class id is
/// retrieved by any query that resolves to the same class.
#[derive(Debug, Clone, Default)]
pub struct ClassBank {
    /// `class -> fingerprints`, in insertion order.
    entries: BTreeMap<EClassId, Vec<FingerprintClass>>,
}

impl ClassBank {
    /// An empty bank.
    pub fn new() -> ClassBank {
        ClassBank::default()
    }

    /// Insert `fingerprint` against `class`.
    pub fn insert(&mut self, class: EClassId, fingerprint: FingerprintClass) {
        self.entries.entry(class).or_default().push(fingerprint);
    }

    /// Retrieve the fingerprints for `class`, sorted and deduplicated.
    ///
    /// The result is deterministic: it does not depend on insertion order, and a
    /// duplicate insertion appears once.
    pub fn retrieve(&self, class: EClassId) -> Vec<FingerprintClass> {
        let mut fingerprints = self.entries.get(&class).cloned().unwrap_or_default();
        fingerprints.sort();
        fingerprints.dedup();
        fingerprints
    }
}
