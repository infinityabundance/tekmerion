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

use super::eliminate::OuterIndexRelation;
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
    /// The typed stride lemma the non-overlap certificate rests on, present only
    /// when the certificate was derived from a decoded store address
    /// ([`discover_domain_partition_from_decoded`]).  It is `None` for a
    /// discovery driven by a caller-supplied certificate, because that path
    /// carries no decoded byte stride.
    pub stride_lemma: Option<StrideLemmaObligation>,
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
        stride_lemma: None,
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

/// A decoded store address `base + stride_bytes * index` that writes the
/// destination array.
///
/// `base` is the destination array base register, `index` the register the
/// store indexes by, and `stride_bytes` the byte scaling applied to that index
/// (8 for a 64-bit limb).  It is the address side of the non-overlap argument:
/// the *index relationship* is [`OuterIndexRelation`], and the two are checked
/// against one another in [`derive_non_overlap`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreAddress {
    /// The destination array base register (e.g. `x1`).
    pub base: String,
    /// The register the store indexes by (e.g. `x9`).
    pub index: String,
    /// The byte stride applied to the index (8 for a 64-bit limb).
    pub stride_bytes: usize,
}

/// Why a non-overlap certificate could not be derived from the decoded store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NonOverlapRefusal {
    /// The store is not indexed by the induction counter.  `dest_index` is the
    /// index the store actually uses (or the decoded destination index when the
    /// two disagree); `counter` is the outer induction counter.
    IndexIsNotTheCounter {
        /// The index the store actually uses.
        dest_index: String,
        /// The outer induction counter it should have equalled.
        counter: String,
    },
    /// The store's stride is zero, so distinct indices share a byte address.
    ZeroStride,
    /// The store's base is opaque: it is not the decoded destination base.
    OpaqueAddress(String),
}

impl NonOverlapRefusal {
    /// A human-readable reason, used as the [`Derivation::Unsupported`] payload.
    pub fn reason(&self) -> String {
        match self {
            NonOverlapRefusal::IndexIsNotTheCounter {
                dest_index,
                counter,
            } => format!(
                "the store index `{dest_index}` is not the induction counter `{counter}`: \
                 the write is not pinned to one counter value"
            ),
            NonOverlapRefusal::ZeroStride => {
                "the store stride is zero: distinct indices share the byte address 0".to_string()
            }
            NonOverlapRefusal::OpaqueAddress(base) => {
                format!("the store base `{base}` is opaque: it is not the decoded destination base")
            }
        }
    }
}

/// The typed stride-lemma obligation `stride*j != stride*written` for `j !=
/// written` below the bound.
///
/// This is the fact that makes the store's byte address injective in the limb
/// index: with `stride > 0`, `stride*j = stride*written` only when `j =
/// written`.  It is recorded as an obligation for the caller to discharge (over
/// the integers it is multiplication by a positive constant), never assumed true
/// by the derivation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrideLemmaObligation {
    /// The byte stride (`8` for a 64-bit limb).
    pub stride_bytes: usize,
    /// The written index `k`.
    pub written: String,
    /// The extent of the array (`bound`).
    pub bound: String,
}

impl StrideLemmaObligation {
    /// The typed statement: every other in-range limb index has a different
    /// byte address.
    pub fn statement(&self) -> String {
        format!(
            "forall j. j < {bound} ==> j <> {written} ==> \
             {stride}*j <> {stride}*{written}",
            bound = self.bound,
            written = self.written,
            stride = self.stride_bytes,
        )
    }
}

/// A non-overlap certificate derived from decoded semantics, together with the
/// stride lemma it rests on.
///
/// [`NonOverlapCertificate`] keeps its original three fields (a caller-supplied
/// certificate has no decoded stride), so the derivation returns the certificate
/// and its typed stride obligation as a pair instead of silently dropping the
/// lemma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonOverlapDerivation {
    /// The certificate the partition discovery consumes.
    pub certificate: NonOverlapCertificate,
    /// The typed stride lemma the certificate rests on, to be discharged by the
    /// caller.
    pub stride_lemma: StrideLemmaObligation,
}

/// Derive the non-overlap certificate from the decoded index relationship and
/// the decoded store address (T11.40.6.2).
///
/// The store is `base + stride_bytes * index`, and it is a write of the
/// destination at one limb.  The certificate is warranted only when
///
/// * the destination index is the outer induction counter
///   (`index.dest_index == index.outer_counter`), so the write is pinned to one
///   counter value;
/// * the decoded store indexes by that same register
///   (`address.index == index.dest_index`);
/// * the store base is the decoded destination base
///   (`address.base == index.store_base`), not an opaque alias;
/// * the byte stride is positive (`stride_bytes != 0`), so distinct limb indices
///   cannot collide at the same byte address.
///
/// On success it returns the certificate (`written = dest_index`, the given
/// `bound`, and the complement `{j | j < bound, j != written}`) plus the typed
/// stride-lemma obligation `stride*j != stride*written` for `j != written`.  An
/// opacity, a zero stride, or an index that is not the counter is refused with
/// the exact mismatch recorded.
///
/// `bound` is passed in because [`NonOverlapCertificate`] must name the same
/// extent as the [`MemoryPartition`] it will be validated against; the decoded
/// index relation does not itself carry the array length.
pub fn derive_non_overlap(
    index: &OuterIndexRelation,
    address: &StoreAddress,
    bound: &str,
) -> Result<NonOverlapDerivation, NonOverlapRefusal> {
    // The destination must be indexed by the outer induction counter: the write
    // is then pinned to the counter's current value.
    if index.dest_index != index.outer_counter {
        return Err(NonOverlapRefusal::IndexIsNotTheCounter {
            dest_index: index.dest_index.clone(),
            counter: index.outer_counter.clone(),
        });
    }
    // The decoded store must use that same index.
    if address.index != index.dest_index {
        return Err(NonOverlapRefusal::IndexIsNotTheCounter {
            dest_index: address.index.clone(),
            counter: index.outer_counter.clone(),
        });
    }
    // The store base must be the decoded destination base, not an opaque alias.
    if address.base != index.store_base {
        return Err(NonOverlapRefusal::OpaqueAddress(address.base.clone()));
    }
    // A zero stride maps every index to the same byte address.
    if address.stride_bytes == 0 {
        return Err(NonOverlapRefusal::ZeroStride);
    }

    let written = index.dest_index.clone();
    let certificate = NonOverlapCertificate {
        written: written.clone(),
        bound: bound.to_string(),
        // The complement `D \ {k}` as a symbolic descriptor: `bound` is a
        // symbolic extent, so the other limb indices are named by the set, never
        // enumerated.  The descriptor is not the written index, so the
        // certificate's admissibility check passes.
        distinct: vec![format!("{{ j | j < {bound} and j != {written} }}")],
    };
    let stride_lemma = StrideLemmaObligation {
        stride_bytes: address.stride_bytes,
        written,
        bound: bound.to_string(),
    };
    Ok(NonOverlapDerivation {
        certificate,
        stride_lemma,
    })
}

/// Discover the domain partition from the decoded index relationship and store
/// address (closes the T11.40.6.2 limit).
///
/// This builds [`MemoryPartition::new`]`(index.store_base, bound,
/// index.dest_index)`, derives the non-overlap certificate with
/// [`derive_non_overlap`], and hands it to [`discover_domain_partition`].  On
/// refusal the result is [`Derivation::Unsupported`] with the refusal reason and
/// [`DomainPartitionDiscovery::conclusion`] is `None`: no conclusion is
/// fabricated without the side condition.
///
pub fn discover_domain_partition_from_decoded(
    index: &OuterIndexRelation,
    address: &StoreAddress,
    bound: &str,
) -> DomainPartitionDiscovery {
    let partition = MemoryPartition::new(
        index.store_base.clone(),
        bound.to_string(),
        index.dest_index.clone(),
    );
    match derive_non_overlap(index, address, bound) {
        Ok(derivation) => {
            let mut discovery = discover_domain_partition(
                partition,
                &index.dest_index,
                Some(&derivation.certificate),
            );
            discovery.stride_lemma = Some(derivation.stride_lemma);
            discovery
        }
        Err(refusal) => {
            let mut discovery = discover_domain_partition(partition, &index.dest_index, None);
            discovery.construction =
                Derivation::Unsupported(format!("non-overlap refused: {}", refusal.reason()));
            discovery
        }
    }
}
