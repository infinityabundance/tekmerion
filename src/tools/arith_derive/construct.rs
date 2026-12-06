//! Typed theorem constructors with named, admissible rules (T11.40.6.1).
//!
//! A constructor is not a licence to write a relation down: it names the
//! theorem-construction rule that admits the object, and [`Constructor::admissible`]
//! checks the rule's side condition.  There are exactly four:
//!
//! * [`Constructor::WeightedSum`] -- the positional sum `Σ_{j<bound} B^j · body`;
//! * [`Constructor::DomainPartition`] -- the split of that sum at an index;
//! * [`Constructor::FrozenValue`] -- a value held fixed across a region that the
//!   write set does not touch; it must name a provenance for that region, so a
//!   free symbol cannot stand in for meaning;
//! * [`Constructor::TransitionPotential`] -- a step replayed as an exact
//!   coefficient-weighted sum of a generator relation.
//!
//! The domain-partition discovery in [`discover_domain_partition`] builds its
//! conclusion with the recorded rule and hands the preservation side condition
//! back to the caller as a typed [`PreservationObligation`] -- it is discharged
//! elsewhere, never assumed true here (T11.40.6.2).

use super::expr::{BasePoly, LinearEquation, Quantity};
use super::partition::MemoryPartition;
use super::remainder::{render_relation, Derivation};

/// A typed theorem constructor.
///
/// Each variant records the inputs the rule consumes and exposes the rule it
/// instantiates.  [`Constructor::admissible`] enforces the side condition; a
/// constructor that is not admissible must not be used to introduce a fact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Constructor {
    /// The weighted positional sum `Σ_{j<bound} B^j · body`.
    WeightedSum {
        /// The relation whose every term is weighted by `B^bound`.
        relation: LinearEquation,
        /// The symbolic bound of the sum (`P`).
        bound: String,
        /// The symbolic exponent of the positional weight (`i`).
        weight: String,
    },
    /// The split of a positional sum at the deleted index.
    DomainPartition {
        /// The partition being applied.
        partition: MemoryPartition,
    },
    /// A value frozen across a region the write set does not touch.
    FrozenValue {
        /// The value held fixed.
        value: Quantity,
        /// The region (or decoded boundary) the value is frozen from.
        frozen_from: String,
        /// Evidence that the frozen region is genuinely unwritten.  Without it
        /// the freeze has no meaning and is refused.
        provenance: Option<String>,
    },
    /// A transition potential replayed as an exact linear combination.
    TransitionPotential {
        /// The generator relation (the per-pass transition).
        generator: LinearEquation,
        /// The claimed potential step.
        step: LinearEquation,
        /// One coefficient per generator term; the replay multiplies the `i`-th
        /// generator term by `coefficients[i]` and sums.
        coefficients: Vec<BasePoly>,
    },
}

impl Constructor {
    /// The admissible theorem-construction rule this constructor names.
    pub fn rule(&self) -> &'static str {
        match self {
            Constructor::WeightedSum { .. } => {
                "unfold WeightedPartialSum and weight each term by B^bound"
            }
            Constructor::DomainPartition { .. } => {
                "unfold WeightedPartialSum and split the sum at the deleted index"
            }
            Constructor::FrozenValue { .. } => {
                "freeze a value over a region named by its provenance"
            }
            Constructor::TransitionPotential { .. } => {
                "replay the potential step as a coefficient-weighted sum of the generator"
            }
        }
    }

    /// Check the side condition of the rule this constructor names.
    pub fn admissible(&self) -> Result<(), String> {
        match self {
            Constructor::WeightedSum {
                relation,
                bound,
                weight,
            } => {
                if bound.trim().is_empty() {
                    return Err("a weighted sum must name its bound".to_string());
                }
                if weight.trim().is_empty() {
                    return Err("a weighted sum must name its positional weight".to_string());
                }
                if relation.is_zero() {
                    return Err("a weighted sum with no terms is empty".to_string());
                }
                Ok(())
            }
            Constructor::DomainPartition { partition } => {
                if partition.bound().trim().is_empty() {
                    return Err("a domain partition must name the bound it splits".to_string());
                }
                Ok(())
            }
            Constructor::FrozenValue {
                value,
                frozen_from,
                provenance,
            } => {
                if value.render().trim().is_empty() {
                    return Err("a frozen value must name the value it freezes".to_string());
                }
                if frozen_from.trim().is_empty() {
                    return Err("a frozen value must name the region it is frozen from".to_string());
                }
                match provenance {
                    Some(provenance) if !provenance.trim().is_empty() => Ok(()),
                    _ => Err(format!(
                        "the value `{}` is frozen from `{}` without a provenance: \
                         an unwritten region must justify the freeze",
                        value.render(),
                        frozen_from
                    )),
                }
            }
            Constructor::TransitionPotential { .. } => self.check_step(),
        }
    }

    /// Replay a [`Constructor::TransitionPotential`]'s exact combination.
    ///
    /// The generator's `i`-th term is multiplied by `coefficients[i]` and the
    /// results are summed; that sum must equal `step` exactly.  A wrong step, a
    /// wrong coefficient, or a coefficient count that does not match the
    /// generator's terms is rejected.
    pub fn check_step(&self) -> Result<(), String> {
        let Constructor::TransitionPotential {
            generator,
            step,
            coefficients,
        } = self
        else {
            return Err(format!("`{}` is not a transition potential", self.rule()));
        };
        let terms = generator.terms();
        if terms.is_empty() {
            return Err("the generator has no terms to replay".to_string());
        }
        if coefficients.len() != terms.len() {
            return Err(format!(
                "the generator has {} terms but {} coefficients were supplied",
                terms.len(),
                coefficients.len()
            ));
        }
        let mut expected = LinearEquation::zero();
        for ((monomial, coefficient), multiplier) in terms.iter().zip(coefficients) {
            expected.add_monomial(monomial.clone(), coefficient.mul(multiplier));
        }
        if expected.same_as(step) {
            Ok(())
        } else {
            Err(format!(
                "the step does not replay the generator: expected {}, got {}",
                render_relation(&expected, &[]),
                render_relation(step, &[])
            ))
        }
    }
}

/// The typed preservation obligation `forall j < bound, j != written`.
///
/// This is a statement the caller must discharge; the discovery never treats it
/// as a boolean.  `pre_state`/`post_state` name the two states the obligation
/// bridges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreservationObligation {
    /// The array whose elements are preserved.
    pub array: String,
    /// The extent of the array (`bound`).
    pub bound: String,
    /// The only index the transition writes.
    pub written: String,
    /// The state before the transition.
    pub pre_state: String,
    /// The state after the transition.
    pub post_state: String,
}

impl PreservationObligation {
    /// The typed statement, as text: every index below the bound other than the
    /// written one is unchanged.
    pub fn statement(&self) -> String {
        format!(
            "forall j. j < {bound} ==> j <> {written} ==> \
             {array}[j]@{post} = {array}[j]@{pre}",
            bound = self.bound,
            written = self.written,
            array = self.array,
            pre = self.pre_state,
            post = self.post_state,
        )
    }
}

/// Evidence that the transition's write set touches only `written`.
///
/// `distinct` lists indices proven different from `written`; admissibility
/// rejects a certificate that lists the written index as distinct from itself,
/// or that names a different bound than the partition it is applied to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonOverlapCertificate {
    /// The index the transition writes.
    pub written: String,
    /// The extent of the array.
    pub bound: String,
    /// Indices `j` with `j != written`.
    pub distinct: Vec<String>,
}

impl NonOverlapCertificate {
    fn validate(&self, written: &str, partition: &MemoryPartition) -> Result<(), String> {
        if self.written != written {
            return Err(format!(
                "the certificate names `{}` but the partition is written at `{}`",
                self.written, written
            ));
        }
        if self.bound != partition.bound() {
            return Err(format!(
                "the certificate's bound `{}` is not the partition bound `{}`",
                self.bound,
                partition.bound()
            ));
        }
        if self.distinct.iter().any(|index| index == &self.written) {
            return Err(format!(
                "the certificate lists the written index `{}` among the distinct indices",
                self.written
            ));
        }
        Ok(())
    }
}

/// The result of discovering a domain partition and its preservation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainPartitionDiscovery {
    /// The positional partition that was split.
    pub partition: MemoryPartition,
    /// The typed preservation obligation the caller must discharge.
    pub preservation: PreservationObligation,
    /// `Z' - Z - W·z'_k + W·z_k = 0`, present only when the non-overlap
    /// certificate is valid.  It is `None` for an unsupported discovery: the
    /// conclusion is not claimed without the side condition.
    pub conclusion: Option<LinearEquation>,
    /// How the discovery was obtained.
    pub construction: Derivation,
}

/// Discover the whole-array difference from a memory partition and a
/// non-overlap certificate.
///
/// With a valid certificate the conclusion
/// `whole(true) - whole(false) - term(true) + term(false) = 0` is produced and
/// `construction = Discovered`.  Without one the discovery is
/// `Unsupported(reason)` and [`DomainPartitionDiscovery::conclusion`] is `None`:
/// the complement cannot be held fixed across the write, so the conclusion is
/// not produced.
pub fn discover_domain_partition(
    partition: MemoryPartition,
    written: &str,
    non_overlap: Option<&NonOverlapCertificate>,
) -> DomainPartitionDiscovery {
    let preservation = PreservationObligation {
        array: partition.array().to_string(),
        bound: partition.bound().to_string(),
        written: written.to_string(),
        pre_state: "pre".to_string(),
        post_state: "post".to_string(),
    };

    let (conclusion, construction) = match non_overlap {
        Some(certificate) => match certificate.validate(written, &partition) {
            Ok(()) => (
                Some(whole_array_difference(&partition)),
                Derivation::Discovered,
            ),
            Err(reason) => (None, Derivation::Unsupported(reason)),
        },
        None => (
            None,
            Derivation::Unsupported(format!(
                "no NonOverlapCertificate: the write set is not known to be `{written}`, \
                 so the complement cannot be held fixed across the store"
            )),
        ),
    };

    DomainPartitionDiscovery {
        partition,
        preservation,
        conclusion,
        construction,
    }
}

/// `Z' - Z - W·z'_k + W·z_k = 0`, the difference of the two whole-array sums.
fn whole_array_difference(partition: &MemoryPartition) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    relation.add_term(partition.whole(true), BasePoly::constant(1));
    relation.add_term(partition.whole(false), BasePoly::constant(-1));
    relation.add_term(partition.term(true), BasePoly::constant(-1));
    relation.add_term(partition.term(false), BasePoly::constant(1));
    relation
}
