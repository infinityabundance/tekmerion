//! Canonical relational form, deterministic fingerprint and emit pre-flight
//! (T11.113.5).
//!
//! The relational IR ([`super::relational_ir`]) and the certified state-
//! transition calculus ([`super::state_transition`]) each give a typed
//! semantic view of decoded steps.  This module combines them into a single
//! canonical form and deterministic fingerprint:
//!
//! * [`CanonicalRelationSet`] canonicalises a set of typed relations by
//!   validating each relation, sorting by its stable render and removing
//!   duplicates.  `validate_canonical_relations` is the strict check for an
//!   already-canonical input; a non-canonical order, a duplicate or an invalid
//!   relation is refused with a typed [`CanonicalRefusal`].
//! * [`CanonicalTransitionForm`] normalises a decoded step slice through
//!   [`super::schedule::normalise_schedule`] (when the steps commute) and
//!   composes it through [`super::state_transition::compose_transitions`].
//!   Two equivalent register/schedule normalisations (independent steps in a
//!   different order, or width-alias register spellings) share the same
//!   canonical render and fingerprint where the step semantics is valid.
//! * [`emit_preflight`] builds the combined canonical emission form for a
//!   decoded slice and, when a caller-supplied expected fingerprint is given,
//!   refuses a mismatch instead of emitting.  It is a pure validation API: it
//!   never modifies an emitted answer and is not yet wired into a production
//!   route (see `research/receipts/xcii713-carry-bound-canonical-relational.md`
//!   for the exact named blocker).
//!
//! Nothing here knows a routine name, task id, modulus or register literal as
//! a key.  Unsupported, ambiguous, control-flow or nonlinear steps fail closed
//! with the underlying typed refusals.

use std::fmt;

use crate::tools::derive::{Form, Step};
use crate::tools::sha256;

use super::expr::{LinearEquation, Quantity, LIMB_BITS};
use super::lift::StepEquation;
use super::relational_ir::{CarryRecurrence, CarryRoles, RelationalIrError, RelationalRelation};
use super::schedule::{normalise_schedule, validate_reordering, ScheduleValidationError};
use super::state_transition::{compose_transitions, TransitionCertificate, TransitionRefusal};

/// Why a canonical relational form or pre-flight was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanonicalRefusal {
    /// A relation is invalid under the relational-IR validator.
    Relations(RelationalIrError),
    /// A relation set must carry at least one relation.
    EmptyRelations,
    /// The supplied relation list is not in canonical sorted, duplicate-free
    /// order.
    NotCanonicalRelations {
        /// Stable diagnostic detail.
        detail: String,
    },
    /// The schedule normaliser refused the decoded slice.
    Schedule {
        /// Stable diagnostic detail.
        detail: String,
    },
    /// A proposed reordering violated a schedule dependency obligation.
    Reordering(ScheduleValidationError),
    /// The certified state-transition calculus refused the decoded slice.
    Transition(TransitionRefusal),
    /// A step equation could not be represented as the requested canonical
    /// relation (for example a step with no carry output cannot be a carry
    /// recurrence).
    UnsupportedStepEquation {
        /// Stable diagnostic detail.
        detail: String,
    },
    /// A caller-supplied expected transition fingerprint did not match the
    /// canonical form recomputed from the decoded steps.
    MismatchedTransition {
        /// Expected fingerprint.
        expected: String,
        /// Recomputed fingerprint.
        found: String,
    },
    /// A caller-supplied expected emission fingerprint did not match the
    /// canonical combined form.
    MismatchedEmission {
        /// Expected fingerprint.
        expected: String,
        /// Recomputed fingerprint.
        found: String,
    },
}

impl fmt::Display for CanonicalRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CanonicalRefusal::Relations(error) => {
                write!(f, "relational IR refused the relation: {error}")
            }
            CanonicalRefusal::EmptyRelations => {
                write!(
                    f,
                    "a canonical relation set must contain at least one relation"
                )
            }
            CanonicalRefusal::NotCanonicalRelations { detail } => {
                write!(f, "relation set is not canonical: {detail}")
            }
            CanonicalRefusal::Schedule { detail } => {
                write!(f, "schedule normalisation refused the slice: {detail}")
            }
            CanonicalRefusal::Reordering(error) => {
                write!(f, "proposed reordering refused: {error}")
            }
            CanonicalRefusal::Transition(refusal) => {
                write!(f, "state-transition calculus refused the slice: {refusal}")
            }
            CanonicalRefusal::UnsupportedStepEquation { detail } => {
                write!(f, "step equation cannot be canonicalised: {detail}")
            }
            CanonicalRefusal::MismatchedTransition { expected, found } => write!(
                f,
                "canonical transition fingerprint mismatch: expected {expected}, found {found}"
            ),
            CanonicalRefusal::MismatchedEmission { expected, found } => write!(
                f,
                "canonical emission fingerprint mismatch: expected {expected}, found {found}"
            ),
        }
    }
}

impl std::error::Error for CanonicalRefusal {}

/// A canonical, duplicate-free relation set with deterministic render and
/// SHA-256 fingerprint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalRelationSet {
    /// Relations in strictly increasing [`RelationalRelation::render`] order.
    pub relations: Vec<RelationalRelation>,
}

impl CanonicalRelationSet {
    /// Validate and canonicalise a set of relations: every relation must pass
    /// `validate`; the list is sorted by stable render and duplicate renders
    /// are removed.
    pub fn canonical(relations: Vec<RelationalRelation>) -> Result<Self, CanonicalRefusal> {
        if relations.is_empty() {
            return Err(CanonicalRefusal::EmptyRelations);
        }
        for relation in &relations {
            relation.validate().map_err(CanonicalRefusal::Relations)?;
        }
        let mut relations = relations;
        relations.sort_by_key(RelationalRelation::render);
        relations.dedup_by(|left, right| left.render() == right.render());
        Ok(CanonicalRelationSet { relations })
    }

    /// Strictly validate an already-canonical relation list.  A non-canonical
    /// order, a duplicate render or an invalid relation is refused.
    pub fn validate_canonical(relations: &[RelationalRelation]) -> Result<Self, CanonicalRefusal> {
        if relations.is_empty() {
            return Err(CanonicalRefusal::EmptyRelations);
        }
        for relation in relations {
            relation.validate().map_err(CanonicalRefusal::Relations)?;
        }
        for (position, pair) in relations.windows(2).enumerate() {
            let left = pair[0].render();
            let right = pair[1].render();
            if left == right {
                return Err(CanonicalRefusal::NotCanonicalRelations {
                    detail: format!("duplicate relation at index {}: `{left}`", position + 1),
                });
            }
            if left > right {
                return Err(CanonicalRefusal::NotCanonicalRelations {
                    detail: format!(
                        "relations at indices {} and {} are out of canonical order (`{left}` > `{right}`)",
                        position,
                        position + 1
                    ),
                });
            }
        }
        Ok(CanonicalRelationSet {
            relations: relations.to_vec(),
        })
    }

    /// Lower every relation to its exact `LinearEquation`, in canonical order.
    /// Non-algebraic relations (memory frame, loop invariant) are refused with
    /// the relational-IR typed error.
    pub fn lowered_equations(&self) -> Result<Vec<LinearEquation>, CanonicalRefusal> {
        self.relations
            .iter()
            .map(|relation| {
                relation
                    .to_linear_equation()
                    .map_err(CanonicalRefusal::Relations)
            })
            .collect()
    }

    /// Deterministic canonical text.
    pub fn render(&self) -> String {
        let mut out = format!("relations={}\n", self.relations.len());
        for relation in &self.relations {
            out.push_str(&format!("{}: {}\n", relation.kind(), relation.render()));
        }
        out
    }

    /// SHA-256 of [`Self::render`], in lower-case hexadecimal.
    pub fn fingerprint(&self) -> String {
        sha256::hex(self.render().as_bytes())
    }
}

/// Canonical form of a decoded step slice's certified transitions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalTransitionForm {
    /// Normalised architecture token (`x86` is the only supported one for the
    /// transition certificate).
    pub arch: String,
    /// The canonical step sequence (after schedule normalisation, or the
    /// original order when a dependency obligation blocked reordering).
    pub canonical_steps: Vec<Step>,
    /// The certified state-transition certificate.
    pub certificate: TransitionCertificate,
    /// Sorted, deduplicated schedule obligations that blocked reordering.
    pub schedule_obligations: Vec<String>,
}

impl CanonicalTransitionForm {
    /// Normalise the decoded schedule and compose the certified state
    /// transitions.  Unsupported, nonlinear, control-flow or ambiguous steps
    /// fail closed with a typed refusal.
    pub fn from_steps(arch: &str, steps: &[Step]) -> Result<Self, CanonicalRefusal> {
        let normalised =
            normalise_schedule(arch, steps).map_err(|refusal| CanonicalRefusal::Schedule {
                detail: refusal.to_string(),
            })?;
        let mut schedule_obligations: Vec<String> = normalised
            .obligations
            .iter()
            .map(ToString::to_string)
            .collect();
        schedule_obligations.sort();
        schedule_obligations.dedup();
        let certificate =
            compose_transitions(arch, &normalised.steps).map_err(CanonicalRefusal::Transition)?;
        Ok(CanonicalTransitionForm {
            arch: normalise_arch(arch),
            canonical_steps: normalised.steps,
            certificate,
            schedule_obligations,
        })
    }

    /// Deterministic canonical text.  It renders the arch, the sorted schedule
    /// obligations and the certified transition certificate; input-only
    /// spellings such as register width aliases do not appear, so equivalent
    /// register/schedule normalisations share one form.
    pub fn render(&self) -> String {
        let obligations = if self.schedule_obligations.is_empty() {
            "none".to_string()
        } else {
            self.schedule_obligations.join(" | ")
        };
        format!(
            "arch={} transitions={} obligations={}\n{}\n",
            self.arch,
            self.certificate.transitions.len(),
            obligations,
            self.certificate.render()
        )
    }

    /// SHA-256 of [`Self::render`], in lower-case hexadecimal.
    pub fn fingerprint(&self) -> String {
        sha256::hex(self.render().as_bytes())
    }

    /// Recompute the canonical form from `steps` and refuse if it does not
    /// match this form's fingerprint.
    pub fn validate_against(&self, arch: &str, steps: &[Step]) -> Result<(), CanonicalRefusal> {
        let found = CanonicalTransitionForm::from_steps(arch, steps)?;
        let found_fingerprint = found.fingerprint();
        let expected = self.fingerprint();
        if found_fingerprint != expected {
            return Err(CanonicalRefusal::MismatchedTransition {
                expected,
                found: found_fingerprint,
            });
        }
        Ok(())
    }

    /// Validate a proposed reordering of `original` into `proposed` against the
    /// shared schedule dependency obligations.
    pub fn validate_reordering(
        arch: &str,
        original: &[Step],
        proposed: &[Step],
    ) -> Result<(), CanonicalRefusal> {
        validate_reordering(arch, original, proposed).map_err(CanonicalRefusal::Reordering)
    }
}

/// Combined canonical relational emission form: canonical transitions plus a
/// canonical relation set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalEmissionForm {
    /// Canonical transitions of the decoded slice.
    pub transition: CanonicalTransitionForm,
    /// Canonical relation set attached to the slice.
    pub relations: CanonicalRelationSet,
}

impl CanonicalEmissionForm {
    /// Build a combined form from decoded steps and typed relations.
    pub fn new(
        arch: &str,
        steps: &[Step],
        relations: Vec<RelationalRelation>,
    ) -> Result<Self, CanonicalRefusal> {
        let transition = CanonicalTransitionForm::from_steps(arch, steps)?;
        let relations = CanonicalRelationSet::canonical(relations)?;
        Ok(CanonicalEmissionForm {
            transition,
            relations,
        })
    }

    /// Deterministic combined render.
    pub fn render(&self) -> String {
        format!(
            "transition:\n{}relations:\n{}",
            self.transition.render(),
            self.relations.render()
        )
    }

    /// SHA-256 of [`Self::render`], in lower-case hexadecimal.
    pub fn fingerprint(&self) -> String {
        sha256::hex(self.render().as_bytes())
    }
}

/// Typed emit pre-flight.  Builds the canonical relation/transition form for
/// the decoded slice and, if `expected_fingerprint` is supplied, refuses a
/// mismatch with [`CanonicalRefusal::MismatchedEmission`].  This is a pure
/// validation step and does not modify any emitted answer bytes.
pub fn emit_preflight(
    arch: &str,
    steps: &[Step],
    relations: Vec<RelationalRelation>,
    expected_fingerprint: Option<&str>,
) -> Result<CanonicalEmissionForm, CanonicalRefusal> {
    let form = CanonicalEmissionForm::new(arch, steps, relations)?;
    if let Some(expected) = expected_fingerprint {
        let found = form.fingerprint();
        if !expected.eq_ignore_ascii_case(&found) {
            return Err(CanonicalRefusal::MismatchedEmission {
                expected: expected.to_string(),
                found,
            });
        }
    }
    Ok(form)
}

/// Lower one lifted [`StepEquation`] to the canonical carry-recurrence
/// relational-IR relation.
///
/// Only equations with a carry output are representable as a carry recurrence;
/// an equation without a carry output (for example a consuming `sbc` with no
/// flag write) is refused with `UnsupportedStepEquation` rather than
/// approximated.  The lowering uses the equation's own typed roles, never a
/// routine or register literal.
pub fn carry_relation_from_step_equation(
    equation: &StepEquation,
) -> Result<RelationalRelation, CanonicalRefusal> {
    let Some(carry_out) = &equation.carry_out else {
        return Err(CanonicalRefusal::UnsupportedStepEquation {
            detail: "the step equation has no carry output; it is not a carry recurrence"
                .to_string(),
        });
    };
    let linear = equation.linear_over_labels();
    let next_carry = Quantity::carry_label(&carry_out.register);
    let previous_carry = equation
        .carry_in
        .as_ref()
        .map(|carry| Quantity::carry_label(&carry.register));
    let result_quantity = match equation.form {
        Form::Add => Quantity::value(&equation.result),
        Form::Sub => Quantity::value(&equation.left),
    };
    let roles = CarryRoles {
        result: Some(&result_quantity),
        next_carry: &next_carry,
        previous_carry: previous_carry.as_ref(),
        base_bits: LIMB_BITS,
    };
    let recurrence = CarryRecurrence::from_linear_equation(&linear, &roles)
        .map_err(CanonicalRefusal::Relations)?;
    Ok(RelationalRelation::Carry(recurrence))
}

fn normalise_arch(arch: &str) -> String {
    if matches!(arch, "x86" | "x86_64" | "x86-64") {
        "x86".to_string()
    } else {
        arch.trim().to_ascii_lowercase()
    }
}
