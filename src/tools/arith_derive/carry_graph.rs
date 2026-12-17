//! Certified arithmetic dependency graph for independent carry chains.
//!
//! The x86 `ADCX`/`ADOX` family uses two independent carry flags (`CF` and
//! `OF`) over the same word values.  The minimal multi-flag lifter in
//! [`super::multiflag`] threads both chains but returns a flat equation list;
//! it does not record which equations belong to which carry chain, what
//! reaches a word value, or whether a chain may be combined with another.
//!
//! This module adds that dependency graph.  The graph layer is
//! architecture-neutral: [`CarryGraph`] stores typed word/product value nodes,
//! per-instruction provenance, carry-segment nodes (`CF`/`OF` for x86, the
//! carry flag `C` for AArch64) with reaching-definition versions, and maximal
//! continuous chains.  The x86 adapter builds from decoded [`Step`]s through
//! the authoritative flag model (`x86_flag_model`) and the existing
//! [`lift_flag_chains`] equations; the ARM adapter builds from the same
//! decoded [`Step`] type through the authoritative ARM semantics table
//! (`derive::default_semantics`).  There is no architecture-specific
//! certificate library: both adapters feed the same node types, certifier,
//! obligation renderer, and combiner.
//!
//! Certification is explicit.  A [`CarryChain`] starts [`ChainState::Uncertified`]
//! and becomes certified only after [`CarryGraph::certify_chain`] (or the
//! standalone [`certify_chain_segments`]) returns a [`ChainCertificate`].  The
//! certificate carries the exact per-segment relations, an exact summed
//! chain relation replayable by [`EliminationCertificate::check`], and the
//! recorded checks (widths, operand/equation validity, carry-term identity,
//! and unclobbered flag versions).  Combining two chains through
//! [`CarryGraph::combine`] refuses unless both chains are independently
//! certified, share the same width, have a shared destination dependency, and
//! have no intervening carry-flag clobber; each shared contribution is then
//! composed with the existing [`compose_flag_pair`] exact eliminator.
//!
//! Nothing here knows a routine id, modulus, register literal, or theorem.
//! Flag identity comes from the decoded model/semantics, never from a mnemonic
//! match inside this module.  The rendered obligation list is a deterministic
//! text view for proof-producing integration; no new axiom is introduced and
//! the certificate is an algebraic derivation, not a kernel proof.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::tools::derive::{self, Form, Step};
use crate::tools::proof_ir::CarryEncoding;

use super::check::{CertificateEquation, EliminationCertificate, SideCondition};
use super::eliminate::Composition;
use super::expr::{Base, BasePoly, LinearEquation, Quantity};
use super::flags::{instruction_width, x86_flag_model, FlagEffect, FlagId};
use super::lift::{Arch, CarryOrigin, CarryTerm, StepEquation};
use super::multiflag::{
    compose_flag_pair, lift_flag_chains, FlagComposeRefusal, FlagEquation, FlagRefusal,
};

/// The carry flag a chain threads.
///
/// `Cf` and `Of` are the two x86-64 carry chains used by `ADCX`/`ADOX`;
/// `C` is the AArch64 carry/borrow flag.  The enum is the graph's
/// architecture-neutral label; the adapters translate it from the decoded
/// model or semantics table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CarryFlag {
    Cf,
    Of,
    C,
}

impl CarryFlag {
    pub fn symbol(self) -> &'static str {
        match self {
            CarryFlag::Cf => "CF",
            CarryFlag::Of => "OF",
            CarryFlag::C => "C",
        }
    }

    fn from_x86(flag: FlagId) -> Option<CarryFlag> {
        match flag {
            FlagId::Cf => Some(CarryFlag::Cf),
            FlagId::Of => Some(CarryFlag::Of),
            _ => None,
        }
    }

    fn as_x86_flag(self) -> FlagId {
        match self {
            CarryFlag::Cf | CarryFlag::C => FlagId::Cf,
            CarryFlag::Of => FlagId::Of,
        }
    }
}

impl fmt::Display for CarryFlag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.symbol())
    }
}

/// The decoded architecture whose semantics produced a graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphArch {
    X86,
    Arm,
}

impl GraphArch {
    pub fn as_str(self) -> &'static str {
        match self {
            GraphArch::X86 => "x86",
            GraphArch::Arm => "arm",
        }
    }
}

/// Per-instruction flag provenance, with the reaching-definition versions the
/// adapters assigned in the same order as the lifter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionProvenance {
    pub instruction: usize,
    pub mnemonic: String,
    pub width: u32,
    pub flag_read: Option<(CarryFlag, u32)>,
    pub flag_writes: Vec<(CarryFlag, FlagEffect, u32)>,
}

/// What produces a word value node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueKind {
    Word,
    ProductLow { product: usize },
    ProductHigh { product: usize },
}

/// A symbolic word/product value node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueNode {
    pub id: usize,
    pub symbol: String,
    pub width: u32,
    /// Decoded instruction that defines the value, when the value is produced
    /// by a widened product or a lift equation result.
    pub defined_by: Option<usize>,
    pub kind: ValueKind,
    pub used_by_segments: Vec<usize>,
    pub used_by_products: Vec<usize>,
}

/// One decoded widening product node (`MULX` on x86).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductNode {
    pub id: usize,
    pub instruction: usize,
    pub mnemonic: String,
    pub width: u32,
    pub low: String,
    pub high: String,
    pub left: String,
    pub right: String,
}

/// One lifted carry-segment node: an equation that writes a carry flag (or,
/// on ARM, consumes the carry flag without writing it as a terminal segment).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarrySegment {
    pub id: usize,
    pub instruction: usize,
    pub mnemonic: String,
    pub width: u32,
    pub flag: CarryFlag,
    pub flag_in: Option<(CarryFlag, u32)>,
    pub flag_in_is_zero: bool,
    pub flag_out: Option<(CarryFlag, u32)>,
    pub result: String,
    pub left: String,
    pub right: String,
    pub equation: StepEquation,
    pub chain: Option<usize>,
}

/// A carry flag write not represented by a segment's own recurrence output:
/// a clobber that breaks chain continuity or blocks a combine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagClobber {
    pub instruction: usize,
    pub mnemonic: String,
    pub flag: CarryFlag,
    pub effect: FlagEffect,
    pub version: u32,
}

/// One checked obligation required of a chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainCheck {
    WidthMatches { width: u32 },
    OperandsValid { instruction: usize },
    CarryTermsMatch { instruction: usize },
    FlagVersionsContinuous { from: u32, to: u32 },
    CertificateReplayed,
}

impl ChainCheck {
    fn render(&self) -> String {
        match self {
            ChainCheck::WidthMatches { width } => format!("width-matches:{width}"),
            ChainCheck::OperandsValid { instruction } => {
                format!("operands-valid:instruction={instruction}")
            }
            ChainCheck::CarryTermsMatch { instruction } => {
                format!("carry-terms-match:instruction={instruction}")
            }
            ChainCheck::FlagVersionsContinuous { from, to } => {
                format!("flag-versions-continuous:{from}->{to}")
            }
            ChainCheck::CertificateReplayed => "certificate-replayed".to_string(),
        }
    }
}

/// One certified segment inside a chain certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedSegment {
    pub instruction: usize,
    pub mnemonic: String,
    pub width: u32,
    pub flag_in: Option<(CarryFlag, u32)>,
    pub flag_in_is_zero: bool,
    pub flag_out: Option<(CarryFlag, u32)>,
    pub result: String,
    pub left: String,
    pub right: String,
    pub relation: LinearEquation,
}

/// Why a chain cannot be certified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainCertifyRefusal {
    EmptyChain,
    UnknownChain {
        id: usize,
    },
    WidthMismatch {
        instruction: usize,
        expected: u32,
        found: u32,
    },
    MissingCarryOut {
        instruction: usize,
    },
    UnsupportedCarryFlag {
        instruction: usize,
        flag: FlagId,
    },
    FlagIdentityMismatch {
        instruction: usize,
        expected: CarryFlag,
        found: CarryFlag,
    },
    FlagVersionOrder {
        instruction: usize,
        flag: CarryFlag,
        in_version: u32,
        out_version: u32,
    },
    FlagClobbered {
        flag: CarryFlag,
        producer_version: u32,
        consumer_version: Option<u32>,
        producer_instruction: usize,
        consumer_instruction: usize,
    },
    InvalidShape {
        instruction: usize,
        detail: String,
    },
    CarryTermMismatch {
        instruction: usize,
        detail: String,
    },
    ValueMissing {
        instruction: usize,
        symbol: String,
    },
    CertificateReplay(String),
}

impl fmt::Display for ChainCertifyRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChainCertifyRefusal::EmptyChain => write!(f, "the chain has no segments"),
            ChainCertifyRefusal::UnknownChain { id } => write!(f, "unknown chain id {id}"),
            ChainCertifyRefusal::WidthMismatch {
                instruction,
                expected,
                found,
            } => write!(
                f,
                "instruction {instruction} is {found}-bit but the chain is {expected}-bit"
            ),
            ChainCertifyRefusal::MissingCarryOut { instruction } => {
                write!(f, "instruction {instruction} writes no carry-out flag")
            }
            ChainCertifyRefusal::UnsupportedCarryFlag { instruction, flag } => write!(
                f,
                "instruction {instruction} threads unsupported carry flag {}",
                flag.symbol()
            ),
            ChainCertifyRefusal::FlagIdentityMismatch {
                instruction,
                expected,
                found,
            } => write!(
                f,
                "instruction {instruction} writes {found} but the chain is {expected}"
            ),
            ChainCertifyRefusal::FlagVersionOrder {
                instruction,
                flag,
                in_version,
                out_version,
            } => write!(
                f,
                "instruction {instruction} reads {flag}@{in_version} but writes {flag}@{out_version}"
            ),
            ChainCertifyRefusal::FlagClobbered {
                flag,
                producer_version,
                consumer_version,
                producer_instruction,
                consumer_instruction,
            } => {
                let consumer = consumer_version
                    .map(|version| version.to_string())
                    .unwrap_or_else(|| "no carry-in".to_string());
                write!(
                    f,
                    "{flag} was clobbered between instruction {producer_instruction} \
                     (version {producer_version}) and instruction {consumer_instruction} \
                     (consumer reads {consumer})"
                )
            }
            ChainCertifyRefusal::InvalidShape {
                instruction,
                detail,
            } => write!(f, "instruction {instruction} has an invalid equation: {detail}"),
            ChainCertifyRefusal::CarryTermMismatch {
                instruction,
                detail,
            } => write!(f, "instruction {instruction} carry-term mismatch: {detail}"),
            ChainCertifyRefusal::ValueMissing {
                instruction,
                symbol,
            } => write!(
                f,
                "instruction {instruction} uses value `{symbol}` that the graph does not define"
            ),
            ChainCertifyRefusal::CertificateReplay(detail) => {
                write!(f, "the replay certificate did not check: {detail}")
            }
        }
    }
}

/// The typed certificate that a chain has been checked.  Its fields are
/// private: the only constructors are [`CarryGraph::certify_chain`] and
/// [`certify_chain_segments`], both of which run every check before minting it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainCertificate {
    flag: CarryFlag,
    width: u32,
    segments: Vec<CertifiedSegment>,
    composed: LinearEquation,
    composed_order: Vec<Quantity>,
    ledger: EliminationCertificate,
    checks: Vec<ChainCheck>,
}

impl ChainCertificate {
    pub fn flag(&self) -> CarryFlag {
        self.flag
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn segments(&self) -> &[CertifiedSegment] {
        &self.segments
    }

    pub fn composed_relation(&self) -> &LinearEquation {
        &self.composed
    }

    pub fn certificate(&self) -> &EliminationCertificate {
        &self.ledger
    }

    pub fn checks(&self) -> &[ChainCheck] {
        &self.checks
    }

    /// The exact composed relation of the chain, rendered deterministically.
    pub fn render_composed(&self) -> String {
        self.composed
            .render_with(Base::Symbol, &self.composed_order)
    }

    /// Deterministic textual obligation record for this certificate.
    pub fn render_obligations(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "chain-certificate flag={} width={} segments={}\n",
            self.flag,
            self.width,
            self.segments.len()
        ));
        for segment in &self.segments {
            let relation = render_relation(&segment.relation);
            out.push_str(&format!(
                "segment instruction={} mnemonic={} width={} flag_in={} flag_out={} result={} left={} right={} relation={}\n",
                segment.instruction,
                segment.mnemonic,
                segment.width,
                render_flag_version(segment.flag_in),
                render_flag_version(segment.flag_out),
                segment.result,
                segment.left,
                segment.right,
                relation
            ));
        }
        out.push_str(&format!("composed={}\n", self.render_composed()));
        for check in &self.checks {
            out.push_str(&format!("check {}\n", check.render()));
        }
        out
    }
}

/// Explicit certification state of one chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainState {
    Uncertified,
    Certified(Box<ChainCertificate>),
}

/// A maximal continuous run of carry segments for one flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarryChain {
    pub id: usize,
    pub flag: CarryFlag,
    pub width: u32,
    pub segments: Vec<usize>,
    pub state: ChainState,
}

impl CarryChain {
    pub fn is_certified(&self) -> bool {
        matches!(self.state, ChainState::Certified(_))
    }

    pub fn certificate(&self) -> Option<&ChainCertificate> {
        match &self.state {
            ChainState::Certified(certificate) => Some(certificate.as_ref()),
            ChainState::Uncertified => None,
        }
    }
}

/// Status of one proof-producing obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObligationStatus {
    Pending,
    Satisfied,
    Refused(String),
}

impl ObligationStatus {
    fn render(&self) -> String {
        match self {
            ObligationStatus::Pending => "pending".to_string(),
            ObligationStatus::Satisfied => "satisfied".to_string(),
            ObligationStatus::Refused(reason) => format!("refused({reason})"),
        }
    }
}

/// What one chain obligation requires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainObligationKind {
    WidthConsistent {
        width: u32,
    },
    SegmentEquation {
        instruction: usize,
    },
    FlagLink {
        producer_instruction: usize,
        consumer_instruction: usize,
        flag: CarryFlag,
        producer_version: u32,
        consumer_version: Option<u32>,
    },
    ChainCertificate,
}

impl ChainObligationKind {
    fn render(&self) -> String {
        match self {
            ChainObligationKind::WidthConsistent { width } => format!("width-consistent:{width}"),
            ChainObligationKind::SegmentEquation { instruction } => {
                format!("segment-equation:instruction={instruction}")
            }
            ChainObligationKind::FlagLink {
                producer_instruction,
                consumer_instruction,
                flag,
                producer_version,
                consumer_version,
            } => {
                let consumer = consumer_version
                    .map(|version| version.to_string())
                    .unwrap_or_else(|| "-".to_string());
                format!(
                    "flag-link:{flag}@{producer_version}->{consumer} \
                     instructions={producer_instruction}->{consumer_instruction}"
                )
            }
            ChainObligationKind::ChainCertificate => "chain-certificate".to_string(),
        }
    }
}

/// One deterministic chain obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainObligation {
    pub chain: usize,
    pub flag: CarryFlag,
    pub width: u32,
    pub kind: ChainObligationKind,
    pub status: ObligationStatus,
}

/// Why a graph could not be built from decoded steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CarryGraphRefusal {
    Lift(FlagRefusal),
    UnsupportedInstruction {
        instruction: usize,
        mnemonic: String,
    },
    UnsupportedShape {
        instruction: usize,
    },
    UnsupportedCarryFlag {
        instruction: usize,
        flag: FlagId,
    },
    MissingCarryOut {
        instruction: usize,
    },
    ProvenanceModel {
        instruction: usize,
        mnemonic: String,
    },
    ProvenanceMismatch {
        instruction: usize,
        detail: String,
    },
}

impl fmt::Display for CarryGraphRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CarryGraphRefusal::Lift(reason) => {
                write!(f, "the flag lift refused the body: {reason}")
            }
            CarryGraphRefusal::UnsupportedInstruction {
                instruction,
                mnemonic,
            } => write!(f, "unsupported instruction `{mnemonic}` at {instruction}"),
            CarryGraphRefusal::UnsupportedShape { instruction } => {
                write!(f, "unsupported operand shape at instruction {instruction}")
            }
            CarryGraphRefusal::UnsupportedCarryFlag { instruction, flag } => write!(
                f,
                "instruction {instruction} threads unsupported carry flag {}",
                flag.symbol()
            ),
            CarryGraphRefusal::MissingCarryOut { instruction } => {
                write!(f, "instruction {instruction} has no carry-out")
            }
            CarryGraphRefusal::ProvenanceModel {
                instruction,
                mnemonic,
            } => write!(
                f,
                "no flag model for `{mnemonic}` at instruction {instruction}"
            ),
            CarryGraphRefusal::ProvenanceMismatch {
                instruction,
                detail,
            } => write!(
                f,
                "flag provenance at instruction {instruction} disagrees with the lift: {detail}"
            ),
        }
    }
}

/// Why combining two chains is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CombineRefusal {
    UnknownChain {
        id: usize,
    },
    SameChain {
        id: usize,
    },
    SameFlag {
        flag: CarryFlag,
    },
    WrongFlag {
        expected: CarryFlag,
        found: CarryFlag,
        chain: usize,
    },
    UncertifiedChain {
        chain: usize,
        flag: CarryFlag,
    },
    WidthMismatch {
        first: u32,
        second: u32,
    },
    InterveningClobber {
        instruction: usize,
        flag: CarryFlag,
        effect: FlagEffect,
        version: u32,
        producer_instruction: usize,
        consumer_instruction: usize,
    },
    DestinationNotShared {
        first_result: String,
        second_left: String,
    },
    ReusedDestination {
        register: String,
        first_result: String,
        second_left: String,
    },
    Composition {
        producer_chain: usize,
        producer_segment: usize,
        consumer_chain: usize,
        consumer_segment: usize,
        reason: FlagComposeRefusal,
    },
}

impl fmt::Display for CombineRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CombineRefusal::UnknownChain { id } => write!(f, "unknown chain id {id}"),
            CombineRefusal::SameChain { id } => write!(f, "chain {id} cannot combine with itself"),
            CombineRefusal::SameFlag { flag } => {
                write!(f, "two chains for the same flag {flag} cannot be combined")
            }
            CombineRefusal::WrongFlag {
                expected,
                found,
                chain,
            } => write!(
                f,
                "chain {chain} has flag {found} but {expected} was required"
            ),
            CombineRefusal::UncertifiedChain { chain, flag } => {
                write!(f, "chain {chain} ({flag}) is not certified")
            }
            CombineRefusal::WidthMismatch { first, second } => {
                write!(f, "chain widths differ: {first}-bit vs {second}-bit")
            }
            CombineRefusal::InterveningClobber {
                instruction,
                flag,
                effect,
                version,
                producer_instruction,
                consumer_instruction,
            } => write!(
                f,
                "instruction {instruction} writes {flag}@{version} ({effect:?}) between \
                 producer {producer_instruction} and consumer {consumer_instruction}"
            ),
            CombineRefusal::DestinationNotShared {
                first_result,
                second_left,
            } => write!(
                f,
                "the chains share no destination: producer result {first_result} \
                 is not the consumer left operand {second_left}"
            ),
            CombineRefusal::ReusedDestination {
                register,
                first_result,
                second_left,
            } => write!(
                f,
                "the destination `{register}` was reused: producer result {first_result} \
                 does not reach consumer left operand {second_left}"
            ),
            CombineRefusal::Composition {
                producer_chain,
                producer_segment,
                consumer_chain,
                consumer_segment,
                reason,
            } => write!(
                f,
                "composing chain {producer_chain} segment {producer_segment} with \
                 chain {consumer_chain} segment {consumer_segment} failed: {reason}"
            ),
        }
    }
}

/// Why a graph combine obligation holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CombineObligationKind {
    BothChainsCertified,
    WidthAgreement,
    NoInterveningClobber,
    SharedDestination,
    ExactComposition,
}

/// One deterministic combine obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombineObligation {
    pub kind: CombineObligationKind,
    pub satisfied: bool,
    pub detail: String,
}

/// One certified cross-chain shared-destination composition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombinedLink {
    pub producer_chain: usize,
    pub consumer_chain: usize,
    pub producer_segment: usize,
    pub consumer_segment: usize,
    pub producer_instruction: usize,
    pub consumer_instruction: usize,
    pub shared_value: String,
    pub composition: Composition,
}

/// The deterministic result of combining two certified chains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombinedContribution {
    pub first_chain: usize,
    pub second_chain: usize,
    pub first_flag: CarryFlag,
    pub second_flag: CarryFlag,
    pub width: u32,
    pub links: Vec<CombinedLink>,
    pub obligations: Vec<CombineObligation>,
}

impl CombinedContribution {
    /// Deterministic textual obligation list with the exact composed relation
    /// for each shared-destination link.
    pub fn render_obligations(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "combined chains={},{} flags={},{} width={} links={}\n",
            self.first_chain,
            self.second_chain,
            self.first_flag,
            self.second_flag,
            self.width,
            self.links.len()
        ));
        for obligation in &self.obligations {
            out.push_str(&format!(
                "combine-obligation kind={:?} satisfied={} detail={}\n",
                obligation.kind, obligation.satisfied, obligation.detail
            ));
        }
        for link in &self.links {
            out.push_str(&format!(
                "link producer_chain={} producer_segment={} consumer_chain={} \
                 consumer_segment={} instructions={}->{} shared={} relation={}\n",
                link.producer_chain,
                link.producer_segment,
                link.consumer_chain,
                link.consumer_segment,
                link.producer_instruction,
                link.consumer_instruction,
                link.shared_value,
                link.composition.render_with(Base::Symbol)
            ));
        }
        out
    }
}

/// The typed dependency graph.
#[derive(Debug, Clone)]
pub struct CarryGraph {
    arch: GraphArch,
    instructions: Vec<InstructionProvenance>,
    values: Vec<ValueNode>,
    value_index: BTreeMap<String, usize>,
    products: Vec<ProductNode>,
    segments: Vec<CarrySegment>,
    chains: Vec<CarryChain>,
    clobbers: Vec<FlagClobber>,
}

struct RawSegment {
    instruction: usize,
    mnemonic: String,
    width: u32,
    flag_in: Option<(CarryFlag, u32)>,
    flag_in_is_zero: bool,
    flag_out: Option<(CarryFlag, u32)>,
    result: String,
    left: String,
    right: String,
    equation: StepEquation,
}

struct RawProduct {
    instruction: usize,
    mnemonic: String,
    width: u32,
    low: String,
    high: String,
    left: String,
    right: String,
}

impl CarryGraph {
    /// Build the graph from decoded x86-64 steps using the authoritative x86
    /// flag model and the existing multi-flag lift.
    pub fn from_x86_steps(body: &[Step]) -> Result<CarryGraph, CarryGraphRefusal> {
        let lift = lift_flag_chains(body).map_err(CarryGraphRefusal::Lift)?;
        let instructions = build_x86_provenance(body)?;
        let mut segments = Vec::new();
        for equation in &lift.equations {
            let (out_flag_id, out_version) =
                equation
                    .flag_out
                    .ok_or(CarryGraphRefusal::MissingCarryOut {
                        instruction: equation.instruction,
                    })?;
            let flag = CarryFlag::from_x86(out_flag_id).ok_or(
                CarryGraphRefusal::UnsupportedCarryFlag {
                    instruction: equation.instruction,
                    flag: out_flag_id,
                },
            )?;
            let flag_in = match equation.flag_in {
                Some((flag_id, version)) => Some((
                    CarryFlag::from_x86(flag_id).ok_or(
                        CarryGraphRefusal::UnsupportedCarryFlag {
                            instruction: equation.instruction,
                            flag: flag_id,
                        },
                    )?,
                    version,
                )),
                None => None,
            };
            cross_check_equation_provenance(equation, flag, out_version, &instructions)?;
            segments.push(RawSegment {
                instruction: equation.instruction,
                mnemonic: equation.mnemonic.clone(),
                width: equation.width,
                flag_in,
                flag_in_is_zero: equation.flag_in_is_zero,
                flag_out: Some((flag, out_version)),
                result: equation.equation.result.clone(),
                left: equation.equation.left.clone(),
                right: equation.equation.right.clone(),
                equation: equation.equation.clone(),
            });
        }
        let products = lift
            .products
            .iter()
            .map(|product| {
                let width = body
                    .get(product.instruction)
                    .map(|step| instruction_width(&step.operands))
                    .unwrap_or(64);
                RawProduct {
                    instruction: product.instruction,
                    mnemonic: body
                        .get(product.instruction)
                        .map(|step| step.mnemonic.to_ascii_lowercase())
                        .unwrap_or_else(|| "mulx".to_string()),
                    width,
                    low: product.low.clone(),
                    high: product.high.clone(),
                    left: product.left.clone(),
                    right: product.right.clone(),
                }
            })
            .collect();
        let _ = &lift; // stores/zeros remain in the multi-flag lift; the graph records equations and products.
        Ok(assemble(GraphArch::X86, instructions, products, segments))
    }

    /// Build the graph from decoded AArch64 steps using the authoritative ARM
    /// semantics table.  This is the shared architecture-neutral adapter: it
    /// feeds the same node/certificate/obligation layer as the x86 adapter.
    pub fn from_arm_steps(body: &[Step]) -> Result<CarryGraph, CarryGraphRefusal> {
        let semantics = derive::default_semantics();
        let mut instructions = Vec::with_capacity(body.len());
        let mut segments = Vec::new();
        let mut register_versions: BTreeMap<String, u32> = BTreeMap::new();
        let mut carry_version: u32 = 0;

        for (instruction, step) in body.iter().enumerate() {
            let mnemonic = step.mnemonic.trim().to_ascii_lowercase();
            let width = arm_instruction_width(&step.operands);
            let sem = semantics
                .get(mnemonic.as_str())
                .copied()
                .unwrap_or(derive::NO_SEMANTICS);
            let effects = derive::instruction_effects(step, "arm").map_err(|_| {
                CarryGraphRefusal::UnsupportedInstruction {
                    instruction,
                    mnemonic: mnemonic.clone(),
                }
            })?;
            let reads_carry = sem.reads_carry;
            let writes_carry = sem.writes_carry || (effects.writes_flags && !sem.form.is_some());
            let flag_read = if reads_carry {
                Some((CarryFlag::C, carry_version))
            } else {
                None
            };
            let mut flag_writes = Vec::new();
            let write_version = if writes_carry {
                carry_version += 1;
                flag_writes.push((CarryFlag::C, FlagEffect::Written, carry_version));
                Some(carry_version)
            } else {
                None
            };

            if let Some(form) = sem.form {
                if let Some(dest_index) = sem.dest {
                    let destination = step
                        .operands
                        .get(dest_index)
                        .ok_or(CarryGraphRefusal::UnsupportedShape { instruction })?;
                    if !derive::is_general_register(destination) {
                        return Err(CarryGraphRefusal::UnsupportedShape { instruction });
                    }
                    let (left, right) = match sem.sources {
                        [left_index, right_index] => {
                            let left_operand = step
                                .operands
                                .get(*left_index)
                                .ok_or(CarryGraphRefusal::UnsupportedShape { instruction })?;
                            let right_operand = step
                                .operands
                                .get(*right_index)
                                .ok_or(CarryGraphRefusal::UnsupportedShape { instruction })?;
                            (
                                arm_symbol(&register_versions, left_operand),
                                arm_symbol(&register_versions, right_operand),
                            )
                        }
                        [operand_index] => {
                            let operand = step
                                .operands
                                .get(*operand_index)
                                .ok_or(CarryGraphRefusal::UnsupportedShape { instruction })?;
                            ("0".to_string(), arm_symbol(&register_versions, operand))
                        }
                        _ => return Err(CarryGraphRefusal::UnsupportedShape { instruction }),
                    };
                    let dest_base = arm_register_key(destination)
                        .ok_or(CarryGraphRefusal::UnsupportedShape { instruction })?;
                    let result = arm_write_symbol(&mut register_versions, &dest_base);
                    // Any other architectural destination reported by the
                    // semantics (writeback base, etc.) also advances its SSA
                    // version so later reads cannot alias an older value.
                    for written in &effects.registers {
                        if written != &dest_base {
                            arm_write_symbol(&mut register_versions, written);
                        }
                    }
                    let carry_in = if reads_carry {
                        Some(CarryTerm {
                            register: format!("C@{}", flag_read.map(|(_, v)| v).unwrap_or(0)),
                            encoding: CarryEncoding::BooleanFlag,
                            origin: CarryOrigin::MachineFlag {
                                flag: "C".to_string(),
                            },
                        })
                    } else {
                        None
                    };
                    let carry_out = write_version.map(|version| CarryTerm {
                        register: format!("C@{version}"),
                        encoding: CarryEncoding::BooleanFlag,
                        origin: CarryOrigin::MachineFlag {
                            flag: "C".to_string(),
                        },
                    });
                    segments.push(RawSegment {
                        instruction,
                        mnemonic: mnemonic.clone(),
                        width,
                        flag_in: flag_read,
                        flag_in_is_zero: false,
                        flag_out: write_version.map(|version| (CarryFlag::C, version)),
                        result: result.clone(),
                        left: left.clone(),
                        right: right.clone(),
                        equation: StepEquation {
                            arch: Arch::Arm,
                            form,
                            result,
                            left,
                            right,
                            carry_in,
                            carry_out,
                            word: None,
                        },
                    });
                } else {
                    for written in &effects.registers {
                        arm_write_symbol(&mut register_versions, written);
                    }
                }
            } else {
                for written in &effects.registers {
                    arm_write_symbol(&mut register_versions, written);
                }
            }

            instructions.push(InstructionProvenance {
                instruction,
                mnemonic,
                width,
                flag_read,
                flag_writes,
            });
        }

        Ok(assemble(GraphArch::Arm, instructions, Vec::new(), segments))
    }

    pub fn arch(&self) -> GraphArch {
        self.arch
    }

    pub fn instructions(&self) -> &[InstructionProvenance] {
        &self.instructions
    }

    pub fn values(&self) -> &[ValueNode] {
        &self.values
    }

    pub fn products(&self) -> &[ProductNode] {
        &self.products
    }

    pub fn segments(&self) -> &[CarrySegment] {
        &self.segments
    }

    pub fn chains(&self) -> &[CarryChain] {
        &self.chains
    }

    pub fn chain(&self, id: usize) -> Option<&CarryChain> {
        self.chains.get(id)
    }

    pub fn clobbers(&self) -> &[FlagClobber] {
        &self.clobbers
    }

    /// Chain ids for one flag, in deterministic program order.
    pub fn chain_ids_for_flag(&self, flag: CarryFlag) -> Vec<usize> {
        self.chains
            .iter()
            .filter(|chain| chain.flag == flag)
            .map(|chain| chain.id)
            .collect()
    }

    /// Certify one chain and store the typed certificate in its state.
    pub fn certify_chain(
        &mut self,
        chain_id: usize,
    ) -> Result<ChainCertificate, ChainCertifyRefusal> {
        let chain = self
            .chains
            .get(chain_id)
            .ok_or(ChainCertifyRefusal::UnknownChain { id: chain_id })?;
        let flag = chain.flag;
        let width = chain.width;
        let segment_ids = chain.segments.clone();
        let mut inputs = Vec::with_capacity(segment_ids.len());
        for id in segment_ids {
            let segment = self
                .segments
                .get(id)
                .ok_or(ChainCertifyRefusal::UnknownChain { id })?;
            self.check_graph_values(segment)?;
            inputs.push(CertifiedInput {
                instruction: segment.instruction,
                mnemonic: segment.mnemonic.clone(),
                width: segment.width,
                flag_in: segment.flag_in,
                flag_in_is_zero: segment.flag_in_is_zero,
                flag_out: segment.flag_out,
                result: segment.result.clone(),
                left: segment.left.clone(),
                right: segment.right.clone(),
                equation: segment.equation.clone(),
            });
        }
        let certificate = certify_core(flag, width, &inputs)?;
        if let Some(chain) = self.chains.get_mut(chain_id) {
            chain.state = ChainState::Certified(Box::new(certificate.clone()));
        }
        Ok(certificate)
    }

    fn check_graph_values(&self, segment: &CarrySegment) -> Result<(), ChainCertifyRefusal> {
        for symbol in [&segment.result, &segment.left, &segment.right] {
            if super::lift::is_zero_operand(symbol) {
                continue;
            }
            if !self.value_index.contains_key(symbol) {
                return Err(ChainCertifyRefusal::ValueMissing {
                    instruction: segment.instruction,
                    symbol: symbol.clone(),
                });
            }
        }
        Ok(())
    }

    /// Deterministic obligation list for one chain.
    pub fn chain_obligations(&self, chain_id: usize) -> Vec<ChainObligation> {
        let Some(chain) = self.chains.get(chain_id) else {
            return Vec::new();
        };
        let mut obligations = Vec::new();
        let width_ok = chain.segments.iter().all(|&id| {
            self.segments
                .get(id)
                .map(|segment| segment.width == chain.width)
                .unwrap_or(false)
        });
        obligations.push(ChainObligation {
            chain: chain.id,
            flag: chain.flag,
            width: chain.width,
            kind: ChainObligationKind::WidthConsistent { width: chain.width },
            status: if width_ok {
                ObligationStatus::Satisfied
            } else {
                ObligationStatus::Refused("a segment width differs".to_string())
            },
        });
        for &id in &chain.segments {
            let Some(segment) = self.segments.get(id) else {
                continue;
            };
            let relation = segment.equation.linear_over_labels();
            let shape_ok = !relation.is_zero()
                && !segment.result.is_empty()
                && !segment.left.is_empty()
                && !segment.right.is_empty();
            obligations.push(ChainObligation {
                chain: chain.id,
                flag: chain.flag,
                width: chain.width,
                kind: ChainObligationKind::SegmentEquation {
                    instruction: segment.instruction,
                },
                status: if shape_ok {
                    ObligationStatus::Satisfied
                } else {
                    ObligationStatus::Refused("invalid equation shape".to_string())
                },
            });
        }
        for pair in chain.segments.windows(2) {
            let (Some(producer), Some(consumer)) =
                (self.segments.get(pair[0]), self.segments.get(pair[1]))
            else {
                continue;
            };
            let producer_out = producer.flag_out;
            let consumer_in = consumer.flag_in;
            let satisfied = matches!(
                (producer_out, consumer_in),
                (Some((pf, pv)), Some((cf, cv))) if pf == cf && pv == cv
            );
            obligations.push(ChainObligation {
                chain: chain.id,
                flag: chain.flag,
                width: chain.width,
                kind: ChainObligationKind::FlagLink {
                    producer_instruction: producer.instruction,
                    consumer_instruction: consumer.instruction,
                    flag: chain.flag,
                    producer_version: producer_out.map(|(_, v)| v).unwrap_or(0),
                    consumer_version: consumer_in.map(|(_, v)| v),
                },
                status: if satisfied {
                    ObligationStatus::Satisfied
                } else {
                    ObligationStatus::Refused("flag versions do not link".to_string())
                },
            });
        }
        obligations.push(ChainObligation {
            chain: chain.id,
            flag: chain.flag,
            width: chain.width,
            kind: ChainObligationKind::ChainCertificate,
            status: match &chain.state {
                ChainState::Certified(_) => ObligationStatus::Satisfied,
                ChainState::Uncertified => ObligationStatus::Pending,
            },
        });
        obligations
    }

    /// Deterministic textual rendering of the graph and every chain obligation.
    pub fn render_obligations(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "carry-graph arch={} instructions={} values={} products={} segments={} chains={} clobbers={}\n",
            self.arch.as_str(),
            self.instructions.len(),
            self.values.len(),
            self.products.len(),
            self.segments.len(),
            self.chains.len(),
            self.clobbers.len()
        ));
        for chain in &self.chains {
            let state = if chain.is_certified() {
                "certified"
            } else {
                "uncertified"
            };
            let instruction_list: Vec<String> = chain
                .segments
                .iter()
                .filter_map(|&id| self.segments.get(id))
                .map(|segment| segment.instruction.to_string())
                .collect();
            out.push_str(&format!(
                "chain id={} flag={} width={} state={} segments={} instructions={}\n",
                chain.id,
                chain.flag,
                chain.width,
                state,
                chain.segments.len(),
                instruction_list.join(",")
            ));
            for obligation in self.chain_obligations(chain.id) {
                out.push_str(&format!(
                    "obligation chain={} flag={} width={} kind={} status={}\n",
                    obligation.chain,
                    obligation.flag,
                    obligation.width,
                    obligation.kind.render(),
                    obligation.status.render()
                ));
            }
            if let Some(certificate) = chain.certificate() {
                for line in certificate.render_obligations().lines() {
                    out.push_str("  ");
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }
        for clobber in &self.clobbers {
            out.push_str(&format!(
                "clobber instruction={} mnemonic={} flag={} effect={:?} version={}\n",
                clobber.instruction,
                clobber.mnemonic,
                clobber.flag,
                clobber.effect,
                clobber.version
            ));
        }
        out
    }

    /// Combine two independently certified chains.  All checks run before a
    /// result is returned; every share-destination contribution is composed
    /// through [`compose_flag_pair`].
    pub fn combine(
        &self,
        first_chain: usize,
        second_chain: usize,
    ) -> Result<CombinedContribution, CombineRefusal> {
        let first = self
            .chains
            .get(first_chain)
            .ok_or(CombineRefusal::UnknownChain { id: first_chain })?;
        let second = self
            .chains
            .get(second_chain)
            .ok_or(CombineRefusal::UnknownChain { id: second_chain })?;
        if first_chain == second_chain {
            return Err(CombineRefusal::SameChain { id: first_chain });
        }
        if first.flag == second.flag {
            return Err(CombineRefusal::SameFlag { flag: first.flag });
        }
        let first_cert = first
            .certificate()
            .ok_or(CombineRefusal::UncertifiedChain {
                chain: first.id,
                flag: first.flag,
            })?;
        let second_cert = second
            .certificate()
            .ok_or(CombineRefusal::UncertifiedChain {
                chain: second.id,
                flag: second.flag,
            })?;
        if first_cert.width() != second_cert.width() {
            return Err(CombineRefusal::WidthMismatch {
                first: first_cert.width(),
                second: second_cert.width(),
            });
        }
        let width = first_cert.width();

        let mut pairs: Vec<(usize, usize, usize, usize)> = Vec::new();
        for &sid_first in &first.segments {
            for &sid_second in &second.segments {
                let (Some(s1), Some(s2)) =
                    (self.segments.get(sid_first), self.segments.get(sid_second))
                else {
                    continue;
                };
                if s1.result == s2.left && s1.instruction < s2.instruction {
                    pairs.push((sid_first, sid_second, first_chain, second_chain));
                }
                if s2.result == s1.left && s2.instruction < s1.instruction {
                    pairs.push((sid_second, sid_first, second_chain, first_chain));
                }
            }
        }
        pairs.sort_by_key(|&(producer, consumer, producer_chain, consumer_chain)| {
            let pi = self
                .segments
                .get(producer)
                .map(|s| s.instruction)
                .unwrap_or(usize::MAX);
            let ci = self
                .segments
                .get(consumer)
                .map(|s| s.instruction)
                .unwrap_or(usize::MAX);
            (pi, ci, producer_chain, consumer_chain, producer, consumer)
        });

        if pairs.is_empty() {
            if let Some(refusal) = self.destination_refusal(first, second) {
                return Err(refusal);
            }
            let first_result = first
                .segments
                .last()
                .and_then(|&id| self.segments.get(id))
                .map(|s| s.result.clone())
                .unwrap_or_default();
            let second_left = second
                .segments
                .first()
                .and_then(|&id| self.segments.get(id))
                .map(|s| s.left.clone())
                .unwrap_or_default();
            return Err(CombineRefusal::DestinationNotShared {
                first_result,
                second_left,
            });
        }

        let mut links = Vec::with_capacity(pairs.len());
        let mut interval_details = Vec::new();
        for &(producer, consumer, producer_chain, consumer_chain) in &pairs {
            let producer_segment = self
                .segments
                .get(producer)
                .ok_or(CombineRefusal::UnknownChain { id: producer_chain })?;
            let consumer_segment = self
                .segments
                .get(consumer)
                .ok_or(CombineRefusal::UnknownChain { id: consumer_chain })?;
            self.check_intervening_clobbers(producer_segment, consumer_segment, first, second)?;
            interval_details.push(format!(
                "{}->{}",
                producer_segment.instruction, consumer_segment.instruction
            ));
            let producer_equation = segment_flag_equation(producer_segment);
            let consumer_equation = segment_flag_equation(consumer_segment);
            let composition =
                compose_flag_pair(&producer_equation, &consumer_equation).map_err(|reason| {
                    CombineRefusal::Composition {
                        producer_chain,
                        producer_segment: producer,
                        consumer_chain,
                        consumer_segment: consumer,
                        reason,
                    }
                })?;
            links.push(CombinedLink {
                producer_chain,
                consumer_chain,
                producer_segment: producer,
                consumer_segment: consumer,
                producer_instruction: producer_segment.instruction,
                consumer_instruction: consumer_segment.instruction,
                shared_value: producer_segment.result.clone(),
                composition,
            });
        }

        let obligations = vec![
            CombineObligation {
                kind: CombineObligationKind::BothChainsCertified,
                satisfied: true,
                detail: format!(
                    "chain {} ({}) and chain {} ({}) are certified",
                    first.id, first.flag, second.id, second.flag
                ),
            },
            CombineObligation {
                kind: CombineObligationKind::WidthAgreement,
                satisfied: true,
                detail: format!("both chains are {width}-bit"),
            },
            CombineObligation {
                kind: CombineObligationKind::NoInterveningClobber,
                satisfied: true,
                detail: format!(
                    "no unaccounted carry-flag write in {}",
                    interval_details.join(",")
                ),
            },
            CombineObligation {
                kind: CombineObligationKind::SharedDestination,
                satisfied: true,
                detail: format!("{} shared destination link(s)", links.len()),
            },
            CombineObligation {
                kind: CombineObligationKind::ExactComposition,
                satisfied: true,
                detail: format!(
                    "{} exact elimination(s) replayed via compose_flag_pair",
                    links.len()
                ),
            },
        ];
        Ok(CombinedContribution {
            first_chain,
            second_chain,
            first_flag: first.flag,
            second_flag: second.flag,
            width,
            links,
            obligations,
        })
    }

    /// Combine a CF chain with an OF chain, checking the flag roles by name of
    /// the typed flag (not by mnemonic).
    pub fn combine_cf_of(
        &self,
        cf_chain: usize,
        of_chain: usize,
    ) -> Result<CombinedContribution, CombineRefusal> {
        if let Some(chain) = self.chains.get(cf_chain) {
            if chain.flag != CarryFlag::Cf {
                return Err(CombineRefusal::WrongFlag {
                    expected: CarryFlag::Cf,
                    found: chain.flag,
                    chain: cf_chain,
                });
            }
        }
        if let Some(chain) = self.chains.get(of_chain) {
            if chain.flag != CarryFlag::Of {
                return Err(CombineRefusal::WrongFlag {
                    expected: CarryFlag::Of,
                    found: chain.flag,
                    chain: of_chain,
                });
            }
        }
        self.combine(cf_chain, of_chain)
    }

    fn destination_refusal(
        &self,
        first: &CarryChain,
        second: &CarryChain,
    ) -> Option<CombineRefusal> {
        for &sid_first in &first.segments {
            for &sid_second in &second.segments {
                let (Some(s1), Some(s2)) =
                    (self.segments.get(sid_first), self.segments.get(sid_second))
                else {
                    continue;
                };
                if symbol_base(&s1.result) == symbol_base(&s2.left) && s1.result != s2.left {
                    return Some(CombineRefusal::ReusedDestination {
                        register: symbol_base(&s1.result).to_string(),
                        first_result: s1.result.clone(),
                        second_left: s2.left.clone(),
                    });
                }
                if symbol_base(&s2.result) == symbol_base(&s1.left) && s2.result != s1.left {
                    return Some(CombineRefusal::ReusedDestination {
                        register: symbol_base(&s2.result).to_string(),
                        first_result: s2.result.clone(),
                        second_left: s1.left.clone(),
                    });
                }
            }
        }
        None
    }

    fn check_intervening_clobbers(
        &self,
        producer: &CarrySegment,
        consumer: &CarrySegment,
        first: &CarryChain,
        second: &CarryChain,
    ) -> Result<(), CombineRefusal> {
        let start = producer.instruction.min(consumer.instruction);
        let end = producer.instruction.max(consumer.instruction);
        for instruction in start..=end {
            let Some(provenance) = self.instructions.get(instruction) else {
                continue;
            };
            for &(flag, effect, version) in &provenance.flag_writes {
                if flag != first.flag && flag != second.flag {
                    continue;
                }
                let legitimate = [first, second].iter().any(|chain| {
                    chain.flag == flag
                        && chain.segments.iter().any(|&sid| {
                            self.segments.get(sid).is_some_and(|segment| {
                                segment.instruction == instruction
                                    && segment.flag_out == Some((flag, version))
                            })
                        })
                });
                if !legitimate {
                    return Err(CombineRefusal::InterveningClobber {
                        instruction,
                        flag,
                        effect,
                        version,
                        producer_instruction: producer.instruction,
                        consumer_instruction: consumer.instruction,
                    });
                }
            }
        }
        Ok(())
    }
}

/// Certify a chain directly from lifted flag equations.  This is the standalone
/// entry point used for clobber/width/identity refusal tests and by callers
/// that already hold a [`FlagEquation`] sequence.
pub fn certify_chain_segments(
    flag: CarryFlag,
    width: u32,
    segments: &[FlagEquation],
) -> Result<ChainCertificate, ChainCertifyRefusal> {
    let mut inputs = Vec::with_capacity(segments.len());
    for segment in segments {
        let flag_out = match segment.flag_out {
            Some((flag_id, version)) => Some((
                CarryFlag::from_x86(flag_id).ok_or(ChainCertifyRefusal::UnsupportedCarryFlag {
                    instruction: segment.instruction,
                    flag: flag_id,
                })?,
                version,
            )),
            None => None,
        };
        let flag_in = match segment.flag_in {
            Some((flag_id, version)) => Some((
                CarryFlag::from_x86(flag_id).ok_or(ChainCertifyRefusal::UnsupportedCarryFlag {
                    instruction: segment.instruction,
                    flag: flag_id,
                })?,
                version,
            )),
            None => None,
        };
        inputs.push(CertifiedInput {
            instruction: segment.instruction,
            mnemonic: segment.mnemonic.clone(),
            width: segment.width,
            flag_in,
            flag_in_is_zero: segment.flag_in_is_zero,
            flag_out,
            result: segment.equation.result.clone(),
            left: segment.equation.left.clone(),
            right: segment.equation.right.clone(),
            equation: segment.equation.clone(),
        });
    }
    certify_core(flag, width, &inputs)
}

struct CertifiedInput {
    instruction: usize,
    mnemonic: String,
    width: u32,
    flag_in: Option<(CarryFlag, u32)>,
    flag_in_is_zero: bool,
    flag_out: Option<(CarryFlag, u32)>,
    result: String,
    left: String,
    right: String,
    equation: StepEquation,
}

fn certify_core(
    flag: CarryFlag,
    width: u32,
    inputs: &[CertifiedInput],
) -> Result<ChainCertificate, ChainCertifyRefusal> {
    if inputs.is_empty() {
        return Err(ChainCertifyRefusal::EmptyChain);
    }
    if width == 0 {
        return Err(ChainCertifyRefusal::InvalidShape {
            instruction: inputs[0].instruction,
            detail: "the chain width is zero".to_string(),
        });
    }
    let mut checks = vec![ChainCheck::WidthMatches { width }];
    let mut certified_segments = Vec::with_capacity(inputs.len());
    let mut relations = Vec::with_capacity(inputs.len());
    let mut equations = Vec::with_capacity(inputs.len());
    let mut multipliers = Vec::with_capacity(inputs.len());
    let mut side_conditions = vec![SideCondition::LimbBase { base_bits: width }];
    let mut seen_operands = BTreeSet::new();

    for (index, input) in inputs.iter().enumerate() {
        if input.width != width {
            return Err(ChainCertifyRefusal::WidthMismatch {
                instruction: input.instruction,
                expected: width,
                found: input.width,
            });
        }
        if let Some((out_flag, out_version)) = input.flag_out {
            if out_flag != flag {
                return Err(ChainCertifyRefusal::FlagIdentityMismatch {
                    instruction: input.instruction,
                    expected: flag,
                    found: out_flag,
                });
            }
            if let Some((_, in_version)) = input.flag_in {
                if in_version > out_version {
                    return Err(ChainCertifyRefusal::FlagVersionOrder {
                        instruction: input.instruction,
                        flag,
                        in_version,
                        out_version,
                    });
                }
            }
        } else if index + 1 < inputs.len() {
            return Err(ChainCertifyRefusal::MissingCarryOut {
                instruction: input.instruction,
            });
        }
        if let Some((in_flag, _)) = input.flag_in {
            if in_flag != flag {
                return Err(ChainCertifyRefusal::FlagIdentityMismatch {
                    instruction: input.instruction,
                    expected: flag,
                    found: in_flag,
                });
            }
        }
        if input.result.is_empty() || input.left.is_empty() || input.right.is_empty() {
            return Err(ChainCertifyRefusal::InvalidShape {
                instruction: input.instruction,
                detail: "an equation operand is empty".to_string(),
            });
        }
        let relation = input.equation.linear_over_labels();
        if relation.is_zero() {
            return Err(ChainCertifyRefusal::InvalidShape {
                instruction: input.instruction,
                detail: "the equation linearizes to zero".to_string(),
            });
        }
        let result_quantity = Quantity::value(&input.result);
        let expected_sign = match input.equation.form {
            Form::Add => 1,
            Form::Sub => -1,
        };
        match relation
            .coefficient(&result_quantity)
            .map(|coefficient| coefficient.leading_sign())
        {
            Some(sign) if sign == expected_sign => {}
            _ => {
                return Err(ChainCertifyRefusal::InvalidShape {
                    instruction: input.instruction,
                    detail: format!(
                        "result {} does not have the expected coefficient sign {expected_sign}",
                        input.result
                    ),
                })
            }
        }
        match input.flag_out {
            Some((out_flag, out_version)) => {
                let expected_label = format!("{}@{out_version}", out_flag.symbol());
                match &input.equation.carry_out {
                    Some(term) if term.register == expected_label => {}
                    _ => {
                        return Err(ChainCertifyRefusal::CarryTermMismatch {
                            instruction: input.instruction,
                            detail: format!("carry-out term does not name {expected_label}"),
                        })
                    }
                }
                if relation.coefficient(&Quantity::carry_label(&expected_label))
                    != Some(&BasePoly::base_pow(1))
                {
                    return Err(ChainCertifyRefusal::CarryTermMismatch {
                        instruction: input.instruction,
                        detail: format!("the linear relation does not contain B*{expected_label}"),
                    });
                }
            }
            None => {
                if input.equation.carry_out.is_some() {
                    return Err(ChainCertifyRefusal::CarryTermMismatch {
                        instruction: input.instruction,
                        detail: "the equation carries out a flag the segment does not write"
                            .to_string(),
                    });
                }
            }
        }
        match input.flag_in {
            Some((in_flag, in_version)) if !input.flag_in_is_zero => {
                let expected_label = format!("{}@{in_version}", in_flag.symbol());
                match &input.equation.carry_in {
                    Some(term) if term.register == expected_label => {}
                    _ => {
                        return Err(ChainCertifyRefusal::CarryTermMismatch {
                            instruction: input.instruction,
                            detail: format!("carry-in term does not name {expected_label}"),
                        })
                    }
                }
                if relation.coefficient(&Quantity::carry_label(&expected_label))
                    != Some(&BasePoly::constant(-1))
                {
                    return Err(ChainCertifyRefusal::CarryTermMismatch {
                        instruction: input.instruction,
                        detail: format!("the linear relation does not contain -{expected_label}"),
                    });
                }
            }
            Some(_) => {
                if input.equation.carry_in.is_some() {
                    return Err(ChainCertifyRefusal::CarryTermMismatch {
                        instruction: input.instruction,
                        detail: "a zeroed carry-in must not carry a term".to_string(),
                    });
                }
            }
            None => {
                if input.equation.carry_in.is_some() {
                    return Err(ChainCertifyRefusal::CarryTermMismatch {
                        instruction: input.instruction,
                        detail: "the equation reads a carry the segment does not consume"
                            .to_string(),
                    });
                }
            }
        }
        checks.push(ChainCheck::OperandsValid {
            instruction: input.instruction,
        });
        checks.push(ChainCheck::CarryTermsMatch {
            instruction: input.instruction,
        });

        if index > 0 {
            let previous = &inputs[index - 1];
            match (previous.flag_out, input.flag_in) {
                (
                    Some((producer_flag, producer_version)),
                    Some((consumer_flag, consumer_version)),
                ) if producer_flag == flag
                    && consumer_flag == flag
                    && producer_version == consumer_version =>
                {
                    checks.push(ChainCheck::FlagVersionsContinuous {
                        from: producer_version,
                        to: consumer_version,
                    });
                }
                (Some((producer_flag, producer_version)), consumer) => {
                    return Err(ChainCertifyRefusal::FlagClobbered {
                        flag: producer_flag,
                        producer_version,
                        consumer_version: consumer.map(|(_, version)| version),
                        producer_instruction: previous.instruction,
                        consumer_instruction: input.instruction,
                    });
                }
                (None, _) => {
                    return Err(ChainCertifyRefusal::FlagClobbered {
                        flag,
                        producer_version: 0,
                        consumer_version: input.flag_in.map(|(_, version)| version),
                        producer_instruction: previous.instruction,
                        consumer_instruction: input.instruction,
                    });
                }
            }
        }

        for symbol in [&input.result, &input.left, &input.right] {
            if super::lift::is_zero_operand(symbol) {
                continue;
            }
            if seen_operands.insert(symbol.clone()) {
                side_conditions.push(SideCondition::OperandWidth {
                    quantity: Quantity::value(symbol),
                    width,
                });
            }
        }
        let label = format!("segment-{index}@instruction-{}", input.instruction);
        equations.push(CertificateEquation::from_relation(label, &relation));
        multipliers.push(BasePoly::constant(1));
        relations.push(relation);
        certified_segments.push(CertifiedSegment {
            instruction: input.instruction,
            mnemonic: input.mnemonic.clone(),
            width: input.width,
            flag_in: input.flag_in,
            flag_in_is_zero: input.flag_in_is_zero,
            flag_out: input.flag_out,
            result: input.result.clone(),
            left: input.left.clone(),
            right: input.right.clone(),
            relation: relations.last().expect("relation pushed").clone(),
        });
    }

    let mut composed = LinearEquation::zero();
    for relation in &relations {
        composed = composed.add(relation);
    }
    let ledger = EliminationCertificate {
        base_bits: width,
        equations,
        multipliers,
        eliminated: Vec::new(),
        result: CertificateEquation::from_relation("chain-result", &composed),
        side_conditions,
    };
    ledger
        .check()
        .map_err(|error| ChainCertifyRefusal::CertificateReplay(error.to_string()))?;
    checks.push(ChainCheck::CertificateReplayed);
    let mut composed_order: Vec<Quantity> = composed
        .quantity_terms()
        .map(|(quantity, _)| quantity.clone())
        .collect();
    composed_order.sort();
    Ok(ChainCertificate {
        flag,
        width,
        segments: certified_segments,
        composed,
        composed_order,
        ledger,
        checks,
    })
}

fn build_x86_provenance(body: &[Step]) -> Result<Vec<InstructionProvenance>, CarryGraphRefusal> {
    let mut versions: BTreeMap<FlagId, u32> = BTreeMap::new();
    let mut provenance = Vec::with_capacity(body.len());
    for (instruction, step) in body.iter().enumerate() {
        let mnemonic = step.mnemonic.trim().to_ascii_lowercase();
        let model = x86_flag_model(&mnemonic, &step.operands).map_err(|_| {
            CarryGraphRefusal::ProvenanceModel {
                instruction,
                mnemonic: mnemonic.clone(),
            }
        })?;
        let flag_read = model.carry_in().and_then(|flag| {
            CarryFlag::from_x86(flag)
                .map(|carry| (carry, versions.get(&flag).copied().unwrap_or(0)))
        });
        let mut flag_writes = Vec::new();
        for (flag, effect) in model.writes() {
            let version = versions.entry(flag).or_insert(0);
            *version += 1;
            if let Some(carry) = CarryFlag::from_x86(flag) {
                flag_writes.push((carry, effect, *version));
            }
        }
        provenance.push(InstructionProvenance {
            instruction,
            mnemonic,
            width: instruction_width(&step.operands),
            flag_read,
            flag_writes,
        });
    }
    Ok(provenance)
}

fn cross_check_equation_provenance(
    equation: &FlagEquation,
    flag: CarryFlag,
    out_version: u32,
    provenance: &[InstructionProvenance],
) -> Result<(), CarryGraphRefusal> {
    let Some(record) = provenance.get(equation.instruction) else {
        return Err(CarryGraphRefusal::ProvenanceMismatch {
            instruction: equation.instruction,
            detail: "instruction is outside the decoded body".to_string(),
        });
    };
    if equation.flag_out != Some((flag.as_x86_flag(), out_version)) {
        return Err(CarryGraphRefusal::ProvenanceMismatch {
            instruction: equation.instruction,
            detail: "carry-out flag does not map onto the graph flag".to_string(),
        });
    }
    if let Some((flag_id, version)) = equation.flag_in {
        let expected =
            CarryFlag::from_x86(flag_id).ok_or(CarryGraphRefusal::UnsupportedCarryFlag {
                instruction: equation.instruction,
                flag: flag_id,
            })?;
        match record.flag_read {
            Some((record_flag, record_version))
                if record_flag == expected && record_version == version =>
            {
                Ok(())
            }
            other => Err(CarryGraphRefusal::ProvenanceMismatch {
                instruction: equation.instruction,
                detail: format!(
                    "flag read mismatch: equation {expected}@{version}, provenance {other:?}"
                ),
            }),
        }?;
    }
    let matched = record
        .flag_writes
        .iter()
        .any(|(record_flag, _, version)| *record_flag == flag && *version == out_version);
    if !matched {
        return Err(CarryGraphRefusal::ProvenanceMismatch {
            instruction: equation.instruction,
            detail: format!(
                "no provenance write of {flag}@{out_version} at instruction {}",
                equation.instruction
            ),
        });
    }
    Ok(())
}

fn assemble(
    arch: GraphArch,
    instructions: Vec<InstructionProvenance>,
    products_raw: Vec<RawProduct>,
    segments_raw: Vec<RawSegment>,
) -> CarryGraph {
    let mut product_nodes = Vec::with_capacity(products_raw.len());
    for (id, product) in products_raw.into_iter().enumerate() {
        product_nodes.push(ProductNode {
            id,
            instruction: product.instruction,
            mnemonic: product.mnemonic,
            width: product.width,
            low: product.low,
            high: product.high,
            left: product.left,
            right: product.right,
        });
    }

    let mut segment_nodes = Vec::with_capacity(segments_raw.len());
    for (id, segment) in segments_raw.into_iter().enumerate() {
        let flag = segment
            .flag_out
            .map(|(f, _)| f)
            .unwrap_or_else(|| segment.flag_in.map(|(f, _)| f).unwrap_or(CarryFlag::Cf));
        segment_nodes.push(CarrySegment {
            id,
            instruction: segment.instruction,
            mnemonic: segment.mnemonic,
            width: segment.width,
            flag,
            flag_in: segment.flag_in,
            flag_in_is_zero: segment.flag_in_is_zero,
            flag_out: segment.flag_out,
            result: segment.result,
            left: segment.left,
            right: segment.right,
            equation: segment.equation,
            chain: None,
        });
    }

    #[derive(Default)]
    struct ValueAccum {
        width: u32,
        defined_by: Option<usize>,
        kind: Option<ValueKind>,
        used_by_segments: BTreeSet<usize>,
        used_by_products: BTreeSet<usize>,
    }
    let mut accum: BTreeMap<String, ValueAccum> = BTreeMap::new();
    let mut ensure = |symbol: &str,
                      width: u32,
                      defined_by: Option<usize>,
                      kind: ValueKind,
                      segment: Option<usize>,
                      product: Option<usize>| {
        if super::lift::is_zero_operand(symbol) {
            return;
        }
        let entry = accum.entry(symbol.to_string()).or_default();
        if entry.width == 0 {
            entry.width = width;
        }
        if defined_by.is_some() {
            entry.defined_by = defined_by;
            entry.kind = Some(kind);
        } else if entry.kind.is_none() {
            entry.kind = Some(kind);
        }
        if let Some(segment_id) = segment {
            entry.used_by_segments.insert(segment_id);
        }
        if let Some(product_id) = product {
            entry.used_by_products.insert(product_id);
        }
    };
    for product in &product_nodes {
        ensure(
            &product.low,
            product.width,
            Some(product.instruction),
            ValueKind::ProductLow {
                product: product.id,
            },
            None,
            Some(product.id),
        );
        ensure(
            &product.high,
            product.width,
            Some(product.instruction),
            ValueKind::ProductHigh {
                product: product.id,
            },
            None,
            Some(product.id),
        );
        ensure(
            &product.left,
            product.width,
            None,
            ValueKind::Word,
            None,
            Some(product.id),
        );
        ensure(
            &product.right,
            product.width,
            None,
            ValueKind::Word,
            None,
            Some(product.id),
        );
    }
    for segment in &segment_nodes {
        ensure(
            &segment.result,
            segment.width,
            Some(segment.instruction),
            ValueKind::Word,
            Some(segment.id),
            None,
        );
        ensure(
            &segment.left,
            segment.width,
            None,
            ValueKind::Word,
            Some(segment.id),
            None,
        );
        ensure(
            &segment.right,
            segment.width,
            None,
            ValueKind::Word,
            Some(segment.id),
            None,
        );
    }
    let mut values = Vec::with_capacity(accum.len());
    let mut value_index = BTreeMap::new();
    for (id, (symbol, entry)) in accum.into_iter().enumerate() {
        value_index.insert(symbol.clone(), id);
        values.push(ValueNode {
            id,
            symbol,
            width: entry.width,
            defined_by: entry.defined_by,
            kind: entry.kind.unwrap_or(ValueKind::Word),
            used_by_segments: entry.used_by_segments.into_iter().collect(),
            used_by_products: entry.used_by_products.into_iter().collect(),
        });
    }

    let mut chains: Vec<CarryChain> = Vec::new();
    let mut open: BTreeMap<CarryFlag, usize> = BTreeMap::new();
    let mut assignment = Vec::with_capacity(segment_nodes.len());
    for segment in &segment_nodes {
        let flag = segment.flag;
        let can_append = if segment.flag_in.is_some() {
            open.get(&flag).is_some_and(|&chain_id| {
                chains[chain_id]
                    .segments
                    .last()
                    .and_then(|&last_id| segment_nodes.get(last_id))
                    .is_some_and(|previous| previous.flag_out == segment.flag_in)
            })
        } else {
            false
        };
        if can_append {
            let chain_id = open[&flag];
            chains[chain_id].segments.push(segment.id);
            assignment.push(chain_id);
            if segment.flag_out.is_none() {
                open.remove(&flag);
            }
        } else {
            let chain_id = chains.len();
            chains.push(CarryChain {
                id: chain_id,
                flag,
                width: segment.width,
                segments: vec![segment.id],
                state: ChainState::Uncertified,
            });
            assignment.push(chain_id);
            if segment.flag_out.is_some() {
                open.insert(flag, chain_id);
            }
        }
    }
    for (segment, chain_id) in segment_nodes.iter_mut().zip(assignment) {
        segment.chain = Some(chain_id);
    }

    let legitimate: BTreeSet<(usize, CarryFlag, u32)> = segment_nodes
        .iter()
        .filter_map(|segment| {
            segment
                .flag_out
                .map(|(flag, version)| (segment.instruction, flag, version))
        })
        .collect();
    let mut clobbers = Vec::new();
    for record in &instructions {
        for &(flag, effect, version) in &record.flag_writes {
            if !legitimate.contains(&(record.instruction, flag, version)) {
                clobbers.push(FlagClobber {
                    instruction: record.instruction,
                    mnemonic: record.mnemonic.clone(),
                    flag,
                    effect,
                    version,
                });
            }
        }
    }

    CarryGraph {
        arch,
        instructions,
        values,
        value_index,
        products: product_nodes,
        segments: segment_nodes,
        chains,
        clobbers,
    }
}

fn segment_flag_equation(segment: &CarrySegment) -> FlagEquation {
    FlagEquation {
        instruction: segment.instruction,
        mnemonic: segment.mnemonic.clone(),
        equation: segment.equation.clone(),
        flag_in: segment
            .flag_in
            .map(|(flag, version)| (flag.as_x86_flag(), version)),
        flag_in_is_zero: segment.flag_in_is_zero,
        flag_out: segment
            .flag_out
            .map(|(flag, version)| (flag.as_x86_flag(), version)),
        width: segment.width,
        flag_effects: Vec::new(),
    }
}

fn render_relation(relation: &LinearEquation) -> String {
    let mut order: Vec<Quantity> = relation
        .quantity_terms()
        .map(|(quantity, _)| quantity.clone())
        .collect();
    order.sort();
    relation.render_with(Base::Symbol, &order)
}

fn render_flag_version(value: Option<(CarryFlag, u32)>) -> String {
    match value {
        Some((flag, version)) => format!("{flag}@{version}"),
        None => "-".to_string(),
    }
}

fn symbol_base(symbol: &str) -> &str {
    symbol.split('@').next().unwrap_or(symbol)
}

fn arm_register_key(operand: &str) -> Option<String> {
    derive::canonical_register(operand).map(|(register, _)| register)
}

fn arm_symbol(versions: &BTreeMap<String, u32>, operand: &str) -> String {
    if derive::is_general_register(operand) {
        if let Some(register) = arm_register_key(operand) {
            let version = versions.get(&register).copied().unwrap_or(0);
            return format!("{register}@{version}");
        }
    }
    operand.trim().to_ascii_lowercase()
}

fn arm_write_symbol(versions: &mut BTreeMap<String, u32>, register: &str) -> String {
    let version = versions.entry(register.to_string()).or_insert(0);
    *version += 1;
    format!("{register}@{version}")
}

fn arm_instruction_width(operands: &[String]) -> u32 {
    operands
        .iter()
        .find_map(|operand| derive::canonical_register(operand).map(|(_, width)| u32::from(width)))
        .unwrap_or(64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            1,
            mnemonic,
            operands.iter().map(|s| s.to_string()).collect(),
        )
    }

    fn zero_flags() -> Vec<Step> {
        vec![
            Step::new(1, "xor", vec!["r15".into(), "r15".into()]),
            Step::new(2, "mulx", vec!["rdx".into(), "rax".into(), "rcx".into()]),
        ]
    }

    fn decoded_x86_fixture(text: &str) -> Vec<Step> {
        let steps = crate::tools::disasm::parse_disassembly(text);
        crate::tools::disasm::trim_x86_prefix(steps, "xcii707-fixture")
            .expect("trimmed x86 fixture")
    }

    fn decoded_arm_fixture(text: &str) -> Vec<Step> {
        crate::tools::disasm::parse_disassembly(text)
    }

    #[test]
    fn two_independent_chains_certify_and_combine() {
        let mut body = zero_flags();
        body.push(step("adcx", &["rax", "rdx"]));
        body.push(step("adox", &["rax", "rsi"]));
        let mut graph = CarryGraph::from_x86_steps(&body).expect("graph builds");
        assert_eq!(graph.arch(), GraphArch::X86);
        assert_eq!(graph.chains().len(), 2);
        let cf = graph.chain_ids_for_flag(CarryFlag::Cf);
        let of = graph.chain_ids_for_flag(CarryFlag::Of);
        assert_eq!(cf.len(), 1);
        assert_eq!(of.len(), 1);
        assert!(!graph.chain(cf[0]).unwrap().is_certified());

        let cf_cert = graph.certify_chain(cf[0]).expect("CF chain certifies");
        let of_cert = graph.certify_chain(of[0]).expect("OF chain certifies");
        assert_eq!(cf_cert.flag(), CarryFlag::Cf);
        assert_eq!(of_cert.flag(), CarryFlag::Of);
        assert_eq!(cf_cert.width(), 64);
        assert!(cf_cert.checks().contains(&ChainCheck::CertificateReplayed));
        assert_eq!(cf_cert.segments().len(), 1);

        let combined = graph
            .combine_cf_of(cf[0], of[0])
            .expect("certified chains combine");
        assert_eq!(combined.links.len(), 1);
        let text = combined.links[0].composition.render_with(Base::Symbol);
        assert!(text.contains("B*CF@"), "CF contribution present: {text}");
        assert!(text.contains("B*OF@"), "OF contribution present: {text}");
        assert!(combined.obligations.iter().all(|o| o.satisfied));
        assert!(combined
            .render_obligations()
            .contains("combine-obligation kind=BothChainsCertified satisfied=true"));
    }

    #[test]
    fn combine_refuses_when_one_chain_is_uncertified() {
        let mut body = zero_flags();
        body.push(step("adcx", &["rax", "rdx"]));
        body.push(step("adox", &["rax", "rsi"]));
        let mut graph = CarryGraph::from_x86_steps(&body).expect("graph builds");
        let cf = graph.chain_ids_for_flag(CarryFlag::Cf)[0];
        let of = graph.chain_ids_for_flag(CarryFlag::Of)[0];
        graph.certify_chain(cf).expect("CF certifies");
        let refusal = graph
            .combine_cf_of(cf, of)
            .expect_err("uncertified OF chain is refused");
        assert!(matches!(
            refusal,
            CombineRefusal::UncertifiedChain { chain, flag: CarryFlag::Of }
                if chain == of
        ));
    }

    #[test]
    fn certifier_refuses_cf_and_of_clobbers() {
        let cf_body = vec![
            step("xor", &["r15", "r15"]),
            step("adcx", &["rax", "rbx"]),
            step("add", &["rcx", "rdx"]),
            step("adcx", &["rax", "rdi"]),
        ];
        let cf_lift = lift_flag_chains(&cf_body).expect("CF body lifts");
        let eq_first = cf_lift
            .equations
            .iter()
            .find(|equation| equation.instruction == 1)
            .expect("first ADCX");
        let eq_second = cf_lift
            .equations
            .iter()
            .find(|equation| equation.instruction == 3)
            .expect("second ADCX");
        let refusal =
            certify_chain_segments(CarryFlag::Cf, 64, &[eq_first.clone(), eq_second.clone()])
                .expect_err("CF clobber must be refused");
        assert!(matches!(
            refusal,
            ChainCertifyRefusal::FlagClobbered {
                flag: CarryFlag::Cf,
                ..
            }
        ));

        let of_body = vec![
            step("xor", &["r15", "r15"]),
            step("adox", &["rax", "rbx"]),
            step("inc", &["rcx"]),
            step("adox", &["rax", "rdx"]),
        ];
        let of_lift = lift_flag_chains(&of_body).expect("OF body lifts");
        let eq_first = of_lift
            .equations
            .iter()
            .find(|equation| equation.instruction == 1)
            .expect("first ADOX");
        let eq_second = of_lift
            .equations
            .iter()
            .find(|equation| equation.instruction == 3)
            .expect("second ADOX");
        let refusal =
            certify_chain_segments(CarryFlag::Of, 64, &[eq_first.clone(), eq_second.clone()])
                .expect_err("OF clobber must be refused");
        assert!(matches!(
            refusal,
            ChainCertifyRefusal::FlagClobbered {
                flag: CarryFlag::Of,
                ..
            }
        ));
    }

    #[test]
    fn combine_refuses_intervening_flag_clobber() {
        let body = vec![
            step("xor", &["r15", "r15"]),
            step("adcx", &["rax", "rbx"]),
            step("add", &["rcx", "rdx"]),
            step("adox", &["rax", "rsi"]),
        ];
        let mut graph = CarryGraph::from_x86_steps(&body).expect("graph builds");
        let cf = graph.chain_ids_for_flag(CarryFlag::Cf)[0];
        let of = graph.chain_ids_for_flag(CarryFlag::Of)[0];
        graph.certify_chain(cf).expect("CF chain certifies");
        graph.certify_chain(of).expect("OF chain certifies");
        let refusal = graph
            .combine_cf_of(cf, of)
            .expect_err("intervening ADD clobber must refuse combine");
        assert!(matches!(
            refusal,
            CombineRefusal::InterveningClobber { instruction: 2, .. }
        ));
    }

    #[test]
    fn width_mismatch_and_32_vs_64_are_distinguished() {
        let body = vec![
            step("xor", &["r15", "r15"]),
            step("adcx", &["eax", "ebx"]),
            step("adox", &["rax", "rsi"]),
        ];
        let mut graph = CarryGraph::from_x86_steps(&body).expect("mixed-width graph builds");
        let cf = graph.chain_ids_for_flag(CarryFlag::Cf)[0];
        let of = graph.chain_ids_for_flag(CarryFlag::Of)[0];
        let cf_cert = graph.certify_chain(cf).expect("32-bit CF chain certifies");
        let of_cert = graph.certify_chain(of).expect("64-bit OF chain certifies");
        assert_eq!(cf_cert.width(), 32);
        assert_eq!(of_cert.width(), 64);
        let refusal = graph
            .combine_cf_of(cf, of)
            .expect_err("mixed width must refuse combine");
        assert!(matches!(
            refusal,
            CombineRefusal::WidthMismatch {
                first: 32,
                second: 64
            }
        ));
        let lifted = lift_flag_chains(&body).expect("body lifts");
        let refusal = certify_chain_segments(CarryFlag::Cf, 64, &[lifted.equations[0].clone()])
            .expect_err("32-bit segment cannot certify as 64-bit");
        assert!(matches!(
            refusal,
            ChainCertifyRefusal::WidthMismatch {
                expected: 64,
                found: 32,
                ..
            }
        ));

        let body32 = vec![
            step("xor", &["r15", "r15"]),
            step("adcx", &["eax", "ebx"]),
            step("adox", &["eax", "esi"]),
        ];
        let mut graph32 = CarryGraph::from_x86_steps(&body32).expect("32-bit graph builds");
        let cf = graph32.chain_ids_for_flag(CarryFlag::Cf)[0];
        let of = graph32.chain_ids_for_flag(CarryFlag::Of)[0];
        graph32.certify_chain(cf).expect("CF certifies");
        graph32.certify_chain(of).expect("OF certifies");
        let combined32 = graph32
            .combine_cf_of(cf, of)
            .expect("32-bit chains compose");
        assert_eq!(combined32.width, 32);
        assert_eq!(combined32.links[0].composition.certificate.base_bits, 32);
    }

    #[test]
    fn combine_refuses_missing_and_reused_destination() {
        let missing_body = vec![
            step("xor", &["r15", "r15"]),
            step("adcx", &["rax", "rbx"]),
            step("adox", &["rcx", "rdx"]),
        ];
        let mut graph = CarryGraph::from_x86_steps(&missing_body).expect("graph builds");
        let cf = graph.chain_ids_for_flag(CarryFlag::Cf)[0];
        let of = graph.chain_ids_for_flag(CarryFlag::Of)[0];
        graph.certify_chain(cf).expect("CF certifies");
        graph.certify_chain(of).expect("OF certifies");
        let refusal = graph
            .combine_cf_of(cf, of)
            .expect_err("missing shared destination must refuse");
        assert!(matches!(
            refusal,
            CombineRefusal::DestinationNotShared { .. }
        ));

        let reused_body = vec![
            step("xor", &["r15", "r15"]),
            step("adcx", &["rax", "rbx"]),
            step("inc", &["rax"]),
            step("adox", &["rax", "rdx"]),
        ];
        let mut graph = CarryGraph::from_x86_steps(&reused_body).expect("graph builds");
        let cf = graph.chain_ids_for_flag(CarryFlag::Cf)[0];
        let of = graph.chain_ids_for_flag(CarryFlag::Of)[0];
        graph.certify_chain(cf).expect("CF certifies");
        graph.certify_chain(of).expect("OF certifies");
        let refusal = graph
            .combine_cf_of(cf, of)
            .expect_err("reused destination must refuse");
        assert!(matches!(
            refusal,
            CombineRefusal::ReusedDestination { register, .. } if register == "rax"
        ));
    }

    #[test]
    fn ordering_is_deterministic_and_combine_reports_obligations() {
        let mut body = zero_flags();
        body.push(step("adcx", &["rax", "rdx"]));
        body.push(step("adox", &["rax", "rsi"]));
        let mut graph_a = CarryGraph::from_x86_steps(&body).expect("graph A");
        let mut graph_b = CarryGraph::from_x86_steps(&body).expect("graph B");
        assert_eq!(
            graph_a.render_obligations(),
            graph_b.render_obligations(),
            "rendering before certification is deterministic"
        );
        let cf_a = graph_a.chain_ids_for_flag(CarryFlag::Cf)[0];
        let of_a = graph_a.chain_ids_for_flag(CarryFlag::Of)[0];
        let cf_b = graph_b.chain_ids_for_flag(CarryFlag::Cf)[0];
        let of_b = graph_b.chain_ids_for_flag(CarryFlag::Of)[0];
        graph_a.certify_chain(cf_a).unwrap();
        graph_a.certify_chain(of_a).unwrap();
        graph_b.certify_chain(of_b).unwrap();
        graph_b.certify_chain(cf_b).unwrap();
        let combined_a = graph_a.combine_cf_of(cf_a, of_a).unwrap();
        let combined_b = graph_b.combine_cf_of(cf_b, of_b).unwrap();
        assert_eq!(
            combined_a.render_obligations(),
            combined_b.render_obligations(),
            "combine output is deterministic regardless of certification order"
        );
        assert_eq!(
            graph_a.render_obligations(),
            graph_b.render_obligations(),
            "certified graph rendering is deterministic"
        );
    }

    #[test]
    fn flag_identity_comes_from_the_model_not_the_mnemonic() {
        let body = vec![
            step("xor", &["r15", "r15"]),
            step("adcx", &["rax", "rdx"]),
            step("adox", &["rax", "rsi"]),
        ];
        let lift = lift_flag_chains(&body).expect("body lifts");
        let model_adcx = x86_flag_model("adcx", &[]).expect("model");
        let model_adox = x86_flag_model("adox", &[]).expect("model");
        assert_eq!(model_adcx.carry_in(), Some(FlagId::Cf));
        assert_eq!(model_adox.carry_in(), Some(FlagId::Of));
        let graph = CarryGraph::from_x86_steps(&body).expect("graph builds");
        let cf_chain = &graph.chains()[0];
        let of_chain = &graph.chains()[1];
        assert_eq!(cf_chain.flag, CarryFlag::Cf);
        assert_eq!(of_chain.flag, CarryFlag::Of);
        assert_eq!(
            lift.equations[0].flag_out.map(|(flag, _)| flag),
            model_adcx.carry_in().or(Some(FlagId::Cf))
        );
        assert_eq!(
            lift.equations[1].flag_out.map(|(flag, _)| flag),
            model_adox.carry_in()
        );
        // The certifier does not inspect the mnemonic to decide flag identity:
        // a synthetic spelling with the same typed flag fields certifies.
        let mut equation = lift.equations[1].clone();
        equation.mnemonic = "synthetic_operation".to_string();
        let certificate = certify_chain_segments(CarryFlag::Of, 64, &[equation])
            .expect("the typed flag fields, not the mnemonic, decide identity");
        assert_eq!(certificate.flag(), CarryFlag::Of);
    }

    #[test]
    fn concrete_p256_demont_decoded_graph() {
        let fixture = include_str!("../../../tests/fixtures/xcii707/bignum_demont_p256.dis");
        let steps = decoded_x86_fixture(fixture);
        assert_eq!(steps.len(), 46, "trimmed decoded instructions");
        assert_eq!(steps.iter().filter(|s| s.mnemonic == "mulx").count(), 8);
        assert_eq!(steps.iter().filter(|s| s.mnemonic == "adcx").count(), 10);
        assert_eq!(steps.iter().filter(|s| s.mnemonic == "adox").count(), 8);
        let mut graph = CarryGraph::from_x86_steps(&steps).expect("p256 demont graph builds");
        assert_eq!(graph.products().len(), 8);
        assert_eq!(graph.segments().len(), 18);
        let cf_chains = graph.chain_ids_for_flag(CarryFlag::Cf);
        let of_chains = graph.chain_ids_for_flag(CarryFlag::Of);
        assert_eq!(cf_chains.len(), 2, "XOR splits the CF chain into two runs");
        assert_eq!(of_chains.len(), 2, "XOR splits the OF chain into two runs");
        assert_eq!(graph.clobbers().len(), 6);
        let cf_counts: Vec<usize> = cf_chains
            .iter()
            .map(|&id| graph.chain(id).unwrap().segments.len())
            .collect();
        let of_counts: Vec<usize> = of_chains
            .iter()
            .map(|&id| graph.chain(id).unwrap().segments.len())
            .collect();
        assert_eq!(cf_counts, vec![5, 5]);
        assert_eq!(of_counts, vec![4, 4]);
        for chain_id in cf_chains.iter().chain(of_chains.iter()) {
            graph
                .certify_chain(*chain_id)
                .expect("every continuous p256 chain certifies");
        }
        let combined = graph
            .combine_cf_of(cf_chains[0], of_chains[0])
            .expect("first-block CF and OF chains combine");
        assert_eq!(combined.links.len(), 4);
        assert!(combined.obligations.iter().all(|o| o.satisfied));
        let report = combined.render_obligations();
        assert!(report.contains("combined chains=0,1 flags=CF,OF width=64 links=4"));
        println!("P256_DEMONT_REPORT\n{report}");
    }

    #[test]
    fn concrete_dev_adx_and_lg_are_single_chain_or_legacy() {
        let adx_fixture =
            include_str!("../../../tests/fixtures/xcii707/bignum_demont_x86_adx_n4.dis");
        let adx_steps = decoded_x86_fixture(adx_fixture);
        assert_eq!(adx_steps.len(), 46);
        assert_eq!(adx_steps.iter().filter(|s| s.mnemonic == "adox").count(), 0);
        let adx_graph = CarryGraph::from_x86_steps(&adx_steps).expect("dev adx graph builds");
        assert_eq!(adx_graph.products().len(), 8);
        assert_eq!(adx_graph.chain_ids_for_flag(CarryFlag::Of).len(), 0);
        assert_eq!(adx_graph.chain_ids_for_flag(CarryFlag::Cf).len(), 2);
        assert_eq!(adx_graph.segments().len(), 7);
        println!("DEV_ADX_REPORT\n{}", adx_graph.render_obligations());

        let lg_fixture =
            include_str!("../../../tests/fixtures/xcii707/bignum_demont_x86_lg_n4.dis");
        let lg_steps = decoded_x86_fixture(lg_fixture);
        assert_eq!(lg_steps.len(), 44);
        assert_eq!(lg_steps.iter().filter(|s| s.mnemonic == "mulx").count(), 0);
        assert_eq!(lg_steps.iter().filter(|s| s.mnemonic == "adcx").count(), 0);
        assert_eq!(lg_steps.iter().filter(|s| s.mnemonic == "adox").count(), 0);
        let lg_graph = CarryGraph::from_x86_steps(&lg_steps).expect("dev lg graph builds");
        assert_eq!(lg_graph.products().len(), 0);
        assert!(lg_graph.chain_ids_for_flag(CarryFlag::Of).is_empty());
        println!("DEV_LG_REPORT\n{}", lg_graph.render_obligations());
    }

    #[test]
    fn arm_shared_adapter_certifies_decoded_demont_chain() {
        let fixture = include_str!("../../../tests/fixtures/xcii707/bignum_demont_dev_n4.dis");
        let steps = decoded_arm_fixture(fixture);
        assert_eq!(steps.len(), 26);
        let mut graph = CarryGraph::from_arm_steps(&steps).expect("ARM graph builds");
        assert_eq!(graph.arch(), GraphArch::Arm);
        assert_eq!(graph.segments().len(), 7);
        assert_eq!(graph.chain_ids_for_flag(CarryFlag::C).len(), 1);
        let chain_id = graph.chain_ids_for_flag(CarryFlag::C)[0];
        assert_eq!(graph.chain(chain_id).unwrap().segments.len(), 7);
        let certificate = graph
            .certify_chain(chain_id)
            .expect("ARM carry chain certifies through the shared layer");
        assert_eq!(certificate.flag(), CarryFlag::C);
        assert_eq!(certificate.width(), 64);
        assert_eq!(certificate.segments().len(), 7);
        assert!(certificate
            .checks()
            .contains(&ChainCheck::CertificateReplayed));
        assert_eq!(
            certificate.certificate().base_bits,
            64,
            "the shared elimination certificate runs at the decoded width"
        );
        assert!(certificate.render_composed().contains("C@"));
        let report = graph.render_obligations();
        assert!(report.contains("chain id=0 flag=C width=64 state=certified"));
        println!("ARM_DEMONT_REPORT\n{report}");
    }
}
