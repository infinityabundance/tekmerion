//! Proof records: the adapter from a proof's declared dependencies to a
//! [`Kind::Theorem`] node.
//!
//! The revocation engine in the crate root is generic over units and digests.
//! This module fixes the *proof* convention so that a proof record cannot be
//! built with the wrong edge kinds:
//!
//! * the **specification** is used semantically;
//! * the **ISA model** is used semantically;
//! * the **artefact's exact bytes** are the subject of the theorem;
//! * the **kernel** merely attested the proof — a kernel change makes the record
//!   stale, not false.
//!
//! Wiring this convention is what lets `Store::status` answer "does this theorem
//! still cover the shipped bytes, and is it still accepted by the recorded
//! kernel?" for a proof, not just for an abstract node.

use crate::{Digest, EdgeKind, Error, Kind, Node, Pin, Store, UnitId};

/// One dependency, named by unit and digest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dep {
    pub unit: UnitId,
    pub digest: Digest,
}

impl Dep {
    pub fn new(unit: UnitId, digest: Digest) -> Self {
        Dep { unit, digest }
    }
}

/// The dependencies every proof record names, plus any extra bound
/// dependencies (foundational theory, imported-theorem closure, axiom policy,
/// certificate format, checking configuration) with their own edge kinds.
///
/// Omission is the failure mode the crate documentation warns about: a
/// dependency left out of the record cannot revoke the proof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofDeps {
    pub spec: Dep,
    pub isa: Dep,
    pub artefact: Dep,
    pub kernel: Dep,
    pub extra: Vec<(EdgeKind, Dep)>,
}

/// The theorem node for a proof, with the convention's edge kinds.
pub fn theorem_node(semantic: Digest, bytes: Digest, deps: &ProofDeps) -> Node {
    let mut pins = vec![
        Pin::new(deps.spec.unit.clone(), deps.spec.digest, EdgeKind::Semantic),
        Pin::new(deps.isa.unit.clone(), deps.isa.digest, EdgeKind::Semantic),
        Pin::new(
            deps.artefact.unit.clone(),
            deps.artefact.digest,
            EdgeKind::Subject,
        ),
        Pin::new(
            deps.kernel.unit.clone(),
            deps.kernel.digest,
            EdgeKind::Attestation,
        ),
    ];
    for (kind, dep) in &deps.extra {
        pins.push(Pin::new(dep.unit.clone(), dep.digest, *kind));
    }
    Node::new(Kind::Theorem, Some(semantic), Some(bytes), pins)
}

/// Declare a proof record in `store`.
///
/// This is **registration, not admission**: it records the dependency edges a
/// caller declares. It does not establish that the referenced proof was
/// accepted. Admission must come from a separate, verified response of the
/// checker; a record is evidence about dependencies, never a truth claim.
pub fn insert(
    store: &mut Store,
    unit: UnitId,
    semantic: Digest,
    bytes: Digest,
    deps: &ProofDeps,
) -> Result<Digest, Error> {
    store.insert(unit, theorem_node(semantic, bytes, deps))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Severity;

    struct World {
        store: Store,
        spec: UnitId,
        isa: UnitId,
        artefact: UnitId,
        kernel: UnitId,
        proof: Digest,
    }

    fn unit(name: &str) -> UnitId {
        UnitId::new(name).expect("valid unit")
    }

    fn digest(label: &str) -> Digest {
        Digest::of_label(label)
    }

    fn world() -> World {
        let mut store = Store::new();
        let spec = unit("spec");
        let isa = unit("isa");
        let artefact = unit("artefact");
        let kernel = unit("kernel");
        let spec_d = store
            .insert(
                spec.clone(),
                Node::new(Kind::Spec, Some(digest("spec-v1")), None, vec![]),
            )
            .unwrap();
        let isa_d = store
            .insert(
                isa.clone(),
                Node::new(Kind::IsaModel, Some(digest("isa-v1")), None, vec![]),
            )
            .unwrap();
        let artefact_d = store
            .insert(
                artefact.clone(),
                Node::new(Kind::Artefact, None, Some(digest("bytes-v1")), vec![]),
            )
            .unwrap();
        let kernel_d = store
            .insert(
                kernel.clone(),
                Node::new(
                    Kind::Kernel,
                    Some(digest("kernel-v1")),
                    Some(digest("kernel-bin-v1")),
                    vec![],
                ),
            )
            .unwrap();
        let deps = ProofDeps {
            spec: Dep::new(spec.clone(), spec_d),
            isa: Dep::new(isa.clone(), isa_d),
            artefact: Dep::new(artefact.clone(), artefact_d),
            kernel: Dep::new(kernel.clone(), kernel_d),
            extra: Vec::new(),
        };
        let proof = insert(
            &mut store,
            unit("thm"),
            digest("thm-statement"),
            digest("thm-proof"),
            &deps,
        )
        .unwrap();
        World {
            store,
            spec,
            isa,
            artefact,
            kernel,
            proof,
        }
    }

    fn update_isa(w: &mut World, label: &str) {
        w.store
            .update(
                &w.isa,
                Node::new(Kind::IsaModel, Some(digest(label)), None, vec![]),
            )
            .unwrap();
    }

    #[test]
    fn a_fresh_proof_record_is_not_revoked() {
        let w = world();
        assert_eq!(w.store.status(&w.proof), None);
    }

    #[test]
    fn changing_the_isa_model_revokes_the_proof_semantically() {
        let mut w = world();
        update_isa(&mut w, "isa-v2");
        assert_eq!(w.store.status(&w.proof), Some(Severity::SemanticsChanged));
    }

    #[test]
    fn changing_the_artefact_revokes_the_subject_only() {
        let mut w = world();
        w.store
            .update(
                &w.artefact,
                Node::new(Kind::Artefact, None, Some(digest("bytes-v2")), vec![]),
            )
            .unwrap();
        assert_eq!(w.store.status(&w.proof), Some(Severity::SubjectChanged));
    }

    #[test]
    fn changing_the_kernel_binary_only_makes_the_attestation_stale() {
        let mut w = world();
        w.store
            .update(
                &w.kernel,
                Node::new(
                    Kind::Kernel,
                    Some(digest("kernel-v1")),
                    Some(digest("kernel-bin-v2")),
                    vec![],
                ),
            )
            .unwrap();
        assert_eq!(w.store.status(&w.proof), Some(Severity::AttestationStale));
    }

    #[test]
    fn changing_the_spec_revokes_the_proof_semantically() {
        let mut w = world();
        w.store
            .update(
                &w.spec,
                Node::new(Kind::Spec, Some(digest("spec-v2")), None, vec![]),
            )
            .unwrap();
        assert_eq!(w.store.status(&w.proof), Some(Severity::SemanticsChanged));
    }

    /// Extra bound dependencies (foundational theory, axiom policy, certificate
    /// format, checking configuration) revoke with the edge kind the caller
    /// declares. Here an extra `Semantic` edge on a theory unit must revoke the
    /// theorem when that unit's meaning changes.
    #[test]
    fn an_extra_semantic_dependency_revokes() {
        let mut w = world();
        let theory = unit("theory");
        let theory_v1 = w
            .store
            .insert(
                theory.clone(),
                Node::new(Kind::Spec, Some(digest("theory-v1")), None, vec![]),
            )
            .unwrap();
        let deps = ProofDeps {
            extra: vec![(EdgeKind::Semantic, Dep::new(theory.clone(), theory_v1))],
            ..world_heads(&w)
        };
        let thm = insert(
            &mut w.store,
            unit("thm-extra"),
            digest("thm-statement"),
            digest("thm-proof"),
            &deps,
        )
        .expect("extra dependency binds");
        assert_eq!(w.store.status(&thm), None);

        w.store
            .update(
                &theory,
                Node::new(Kind::Spec, Some(digest("theory-v2")), None, vec![]),
            )
            .unwrap();
        assert_eq!(w.store.status(&thm), Some(Severity::SemanticsChanged));
    }

    /// The four base dependencies at their current heads, for a test that adds
    /// extra pins to the [`world`] store.
    fn world_heads(w: &World) -> ProofDeps {
        let d = |u: &UnitId| Dep::new(u.clone(), w.store.unit_named(u).expect("declared head"));
        ProofDeps {
            spec: d(&w.spec),
            isa: d(&w.isa),
            artefact: d(&w.artefact),
            kernel: d(&w.kernel),
            extra: Vec::new(),
        }
    }

    /// The control O13.1 names: change **one** ISA-model digest and exactly the
    /// dependent theorem revokes; a theorem on a different ISA is untouched.
    #[test]
    fn only_the_dependent_theorem_revokes() {
        let mut store = Store::new();
        let spec = unit("spec");
        let isa_a = unit("isa-a");
        let isa_b = unit("isa-b");
        let artefact = unit("artefact");
        let kernel = unit("kernel");
        let spec_d = store
            .insert(
                spec.clone(),
                Node::new(Kind::Spec, Some(digest("spec-v1")), None, vec![]),
            )
            .unwrap();
        let isa_a_d = store
            .insert(
                isa_a.clone(),
                Node::new(Kind::IsaModel, Some(digest("isa-a-v1")), None, vec![]),
            )
            .unwrap();
        let isa_b_d = store
            .insert(
                isa_b.clone(),
                Node::new(Kind::IsaModel, Some(digest("isa-b-v1")), None, vec![]),
            )
            .unwrap();
        let artefact_d = store
            .insert(
                artefact.clone(),
                Node::new(Kind::Artefact, None, Some(digest("bytes-v1")), vec![]),
            )
            .unwrap();
        let kernel_d = store
            .insert(
                kernel.clone(),
                Node::new(
                    Kind::Kernel,
                    Some(digest("kernel-v1")),
                    Some(digest("kernel-bin-v1")),
                    vec![],
                ),
            )
            .unwrap();
        let shared = |isa: &UnitId, isa_d: Digest| ProofDeps {
            spec: Dep::new(spec.clone(), spec_d),
            isa: Dep::new(isa.clone(), isa_d),
            artefact: Dep::new(artefact.clone(), artefact_d),
            kernel: Dep::new(kernel.clone(), kernel_d),
            extra: Vec::new(),
        };
        let thm_a = insert(
            &mut store,
            unit("thm-a"),
            digest("stmt-a"),
            digest("proof-a"),
            &shared(&isa_a, isa_a_d),
        )
        .unwrap();
        let thm_b = insert(
            &mut store,
            unit("thm-b"),
            digest("stmt-b"),
            digest("proof-b"),
            &shared(&isa_b, isa_b_d),
        )
        .unwrap();

        store
            .update(
                &isa_a,
                Node::new(Kind::IsaModel, Some(digest("isa-a-v2")), None, vec![]),
            )
            .unwrap();

        assert_eq!(store.status(&thm_a), Some(Severity::SemanticsChanged));
        assert_eq!(store.status(&thm_b), None);
    }
}
