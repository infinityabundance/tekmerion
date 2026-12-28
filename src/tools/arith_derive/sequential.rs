//! General sequential-phase assembly (T11.77.22).
//!
//! A decoded routine can contain two or more *disjoint* loops, one after the
//! other.  `analyze_loop` reports them in `plan.phases` with `nested=[]`, because
//! they are not an outer/inner pair.  The nested-loop answer path has no shape
//! for that, so this module supplies the missing general mechanism:
//!
//! * **Ordering.** The phases are ordered by the decoded control flow.  Phase
//!   `a` runs before phase `b` exactly when `b`'s head block is reachable from
//!   `a`'s latch block along non-back edges of the decoded CFG (the fall-through
//!   path out of `a`).  The order is a function of the branch structure only —
//!   never of the phase index, a register list, a task id or a routine name.  If
//!   no such order exists the assembler refuses by name.
//! * **Handoff interface.** Adjacent phases must agree on the quantities that
//!   cross the boundary: every value the later phase reads at entry (`r11@0`),
//!   the carry it consumes (`c0`) and every stored limb it read-modify-writes
//!   must be produced by the earlier phase.  The interface is checked for
//!   arity, width and quantity identity; an unconstrained carry is a refusal,
//!   not a free variable.
//!
//! The assembly is a typed record of the ordering, the per-phase per-iteration
//! relations and the checked bindings.  It is *not* a kernel proof: the emitter
//! reports it as the post-composition residual (each recurrence still has to be
//! summed over its own decoded bound and instantiated against the statement).

use std::collections::BTreeSet;

use crate::tools::cfg::{self, EdgeKind};
use crate::tools::derive::{self, Step};

use super::eliminate::{
    compose_body, parse_x86_lea_full, parse_x86_memory_full, BodyComposition, CompositionRefusal,
};
use super::expr::{Base, LIMB_BITS};
use super::lift::{base_register, lift_body_events, Arch, BodyLift, LiftRefusal};

/// One decoded loop presented to the sequential assembler.  `index` is the
/// caller's identity for the phase; the assembler never orders by it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequentialPhase {
    /// Caller identity (reported back in the assembly; never used for ordering).
    pub index: usize,
    /// Decoded step range: loop head (inclusive) and back-edge (exclusive).
    pub head_step: usize,
    pub tail_step: usize,
    pub test_step: usize,
    pub counter: String,
}

/// A decoded stored-limb location `base + index*stride`, structural (no SSA
/// version), so a read and a write to the same location compare equal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StoredLocation {
    pub base: String,
    pub index: String,
    pub stride: usize,
}

impl StoredLocation {
    /// The address in the typed notation the stored-limb channel uses.
    pub fn render(&self) -> String {
        format!("mem[{} + {}*{}]", self.base, self.index, self.stride)
    }

    /// The width of one access in bits.
    pub fn width_bits(&self) -> u32 {
        (self.stride * 8) as u32
    }
}

/// One value the later phase reads at its entry, with the SSA symbol it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryValue {
    /// The SSA symbol the later phase reads (e.g. `r11@0`).
    pub name: String,
    /// The architectural register (`r11`).
    pub register: String,
}

/// The quantities a phase exports at its boundary (its terminal state).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseBoundary {
    /// The architectural registers the phase writes.
    pub registers: Vec<String>,
    /// The last carry label the phase produces, when it threads a carry.
    pub carry: Option<String>,
    /// The stored-limb locations the phase touches.
    pub stored: Vec<StoredLocation>,
    /// The limb width the phase's recurrence is stated in.
    pub width_bits: u32,
}

/// The quantities a phase reads at its entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseEntry {
    pub values: Vec<EntryValue>,
    pub carry: Option<String>,
    pub stored: Vec<StoredLocation>,
    pub width_bits: u32,
}

/// The kind of quantity crossing a phase boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingKind {
    /// A register-carried accumulator word.
    Accumulator,
    /// The carry flag.
    Carry,
    /// A stored limb read-modify-written across the handoff.
    StoredLimb,
}

impl BindingKind {
    pub fn token(self) -> &'static str {
        match self {
            BindingKind::Accumulator => "accumulator",
            BindingKind::Carry => "carry",
            BindingKind::StoredLimb => "stored-limb",
        }
    }
}

/// One checked binding from an earlier phase's terminal quantity to a later
/// phase's entry quantity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceBinding {
    pub kind: BindingKind,
    /// The producing quantity in the earlier phase (`r11`, a carry label, an
    /// address).
    pub producer: String,
    /// The consuming quantity in the later phase (`r11@0`, `c0`, an address).
    pub consumer: String,
    pub width_bits: u32,
}

/// The checked handoff between two adjacent phases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequentialHandoff {
    /// Caller identities of the phases (`SequentialPhase::index`).
    pub from: usize,
    pub to: usize,
    pub bindings: Vec<InterfaceBinding>,
}

/// One phase's per-iteration composed relation, for reporting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposedPhase {
    pub index: usize,
    pub counter: String,
    pub relation: String,
}

/// A completely assembled sequence of disjoint phases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequentialAssembly {
    /// Caller identities of the phases, in decoded execution order.
    pub order: Vec<usize>,
    pub handoffs: Vec<SequentialHandoff>,
    pub phases: Vec<ComposedPhase>,
}

impl SequentialAssembly {
    /// Client-facing route lines (one per phase, one per handoff, one summary).
    /// They are emitted verbatim and contain no routine name or proof text.
    pub fn route_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for phase in &self.phases {
            lines.push(format!(
                "reason=sequential-phase index={} counter={} relation={}",
                phase.index, phase.counter, phase.relation
            ));
        }
        for handoff in &self.handoffs {
            let bindings: Vec<String> = handoff
                .bindings
                .iter()
                .map(|binding| {
                    format!(
                        "{}:{}->{} ({} bits)",
                        binding.kind.token(),
                        binding.producer,
                        binding.consumer,
                        binding.width_bits
                    )
                })
                .collect();
            lines.push(format!(
                "reason=sequential-handoff from={} to={} bindings=[{}]",
                handoff.from,
                handoff.to,
                bindings.join("; ")
            ));
        }
        lines.push(format!(
            "reason=sequential-assembly order=[{}] handoffs={}",
            self.order
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(","),
            self.handoffs.len()
        ));
        lines
    }

    /// The decoded order as `a -> b -> ...`.
    pub fn render_order(&self) -> String {
        self.order
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(" -> ")
    }

    /// A compact description of the checked interface bindings.
    pub fn render_handoffs(&self) -> String {
        self.handoffs
            .iter()
            .map(|handoff| {
                let bindings: Vec<String> = handoff
                    .bindings
                    .iter()
                    .map(|binding| {
                        format!(
                            "{} {} -> {}",
                            binding.kind.token(),
                            binding.producer,
                            binding.consumer
                        )
                    })
                    .collect();
                format!(
                    "{} -> {}: {}",
                    handoff.from,
                    handoff.to,
                    bindings.join(", ")
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// Why a sequence of disjoint phases cannot be assembled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SequentialRefusal {
    /// Fewer than two phases: there is nothing to order or link.
    TooFewPhases { phases: usize },
    /// Two decoded phases share instructions, so one cannot strictly follow
    /// the other.
    OverlappingPhases { first: usize, second: usize },
    /// The decoded control flow does not order the two phases.
    OrderingNotEstablished { first: usize, second: usize },
    /// A phase body does not lift.
    PhaseLift { phase: usize, reason: LiftRefusal },
    /// A phase body lifts but does not compose.
    PhaseComposition {
        phase: usize,
        reason: CompositionRefusal,
    },
    /// The later phase reads no quantity at its entry, so there is nothing to
    /// bind (a phase with no interface is not a handoff).
    EmptyInterface { phase: usize },
    /// The later phase needs more independent entry quantities than the earlier
    /// phase exports.
    ArityMismatch {
        phase: usize,
        expected: usize,
        found: usize,
    },
    /// A bound quantity is not one 64-bit limb.
    WidthMismatch {
        phase: usize,
        quantity: String,
        width_bits: u32,
    },
    /// A value the later phase reads at entry is not written by the earlier
    /// phase (quantity identity fails).
    MissingAccumulatorHandoff { phase: usize, consumer: String },
    /// The later phase consumes a carry but the earlier phase produces none:
    /// the carry would be unconstrained.
    UnconstrainedCarry { phase: usize, consumer: String },
    /// A stored limb read-modify-written by the later phase is not touched by
    /// the earlier phase, so the handoff cannot be linked.
    StoredLimbHandoff { phase: usize, address: String },
}

impl std::fmt::Display for SequentialRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SequentialRefusal::TooFewPhases { phases } => write!(
                f,
                "only {phases} decoded phase(s); a sequential assembly needs at least two"
            ),
            SequentialRefusal::OverlappingPhases { first, second } => write!(
                f,
                "phases {first} and {second} share decoded instructions, so they are not sequentially ordered"
            ),
            SequentialRefusal::OrderingNotEstablished { first, second } => write!(
                f,
                "the decoded control flow does not order phases {first} and {second} (the head of neither is reachable from the other's exit)"
            ),
            SequentialRefusal::PhaseLift { phase, reason } => {
                write!(f, "phase {phase} does not lift: {reason}")
            }
            SequentialRefusal::PhaseComposition { phase, reason } => {
                write!(f, "phase {phase} does not compose: {reason}")
            }
            SequentialRefusal::EmptyInterface { phase } => write!(
                f,
                "phase {phase} reads no value, carry or stored limb at its entry, so the preceding phase has no interface to bind"
            ),
            SequentialRefusal::ArityMismatch {
                phase,
                expected,
                found,
            } => write!(
                f,
                "phase {phase} reads {found} independent entry values but the preceding phase exports only {expected} register(s)"
            ),
            SequentialRefusal::WidthMismatch {
                phase,
                quantity,
                width_bits,
            } => write!(
                f,
                "phase {phase} binds `{quantity}` at {width_bits} bits, not the {LIMB_BITS}-bit limb width"
            ),
            SequentialRefusal::MissingAccumulatorHandoff { phase, consumer } => write!(
                f,
                "phase {phase} reads `{consumer}` at entry but the preceding phase never writes that register"
            ),
            SequentialRefusal::UnconstrainedCarry { phase, consumer } => write!(
                f,
                "phase {phase} consumes carry `{consumer}` but the preceding phase produces no carry; the carry would be unconstrained"
            ),
            SequentialRefusal::StoredLimbHandoff { phase, address } => write!(
                f,
                "phase {phase} reads-modify-writes `{address}` at entry but the preceding phase does not touch that location"
            ),
        }
    }
}

/// Check the handoff between one producing phase boundary and the next phase's
/// entry.  Every entry quantity must be produced; an unconstrained carry or a
/// missing value is a named refusal.
pub fn check_interface(
    from: usize,
    to: usize,
    producer: &PhaseBoundary,
    entry: &PhaseEntry,
) -> Result<SequentialHandoff, SequentialRefusal> {
    if producer.width_bits != LIMB_BITS {
        return Err(SequentialRefusal::WidthMismatch {
            phase: to,
            quantity: format!("phase {from} boundary"),
            width_bits: producer.width_bits,
        });
    }
    if entry.width_bits != LIMB_BITS {
        return Err(SequentialRefusal::WidthMismatch {
            phase: to,
            quantity: format!("phase {to} entry"),
            width_bits: entry.width_bits,
        });
    }
    // Arity: a phase cannot consume more independent entry registers than the
    // producer exports.
    if entry.values.len() > producer.registers.len() {
        return Err(SequentialRefusal::ArityMismatch {
            phase: to,
            expected: producer.registers.len(),
            found: entry.values.len(),
        });
    }
    let mut bindings: Vec<InterfaceBinding> = Vec::new();
    let mut bound_registers: BTreeSet<String> = BTreeSet::new();
    for value in &entry.values {
        if !producer
            .registers
            .iter()
            .any(|register| register == &value.register)
        {
            return Err(SequentialRefusal::MissingAccumulatorHandoff {
                phase: to,
                consumer: value.name.clone(),
            });
        }
        // Two distinct entry values may name the same architectural register
        // (the same quantity read twice); bind it once.
        if bound_registers.insert(value.register.clone()) {
            bindings.push(InterfaceBinding {
                kind: BindingKind::Accumulator,
                producer: value.register.clone(),
                consumer: value.name.clone(),
                width_bits: LIMB_BITS,
            });
        }
    }
    if let Some(consumer) = &entry.carry {
        match &producer.carry {
            Some(producer_carry) => bindings.push(InterfaceBinding {
                kind: BindingKind::Carry,
                producer: producer_carry.clone(),
                consumer: consumer.clone(),
                width_bits: LIMB_BITS,
            }),
            None => {
                return Err(SequentialRefusal::UnconstrainedCarry {
                    phase: to,
                    consumer: consumer.clone(),
                });
            }
        }
    }
    for location in &entry.stored {
        if location.width_bits() != LIMB_BITS {
            return Err(SequentialRefusal::WidthMismatch {
                phase: to,
                quantity: location.render(),
                width_bits: location.width_bits(),
            });
        }
        match producer
            .stored
            .iter()
            .find(|candidate| candidate == &location)
        {
            Some(matched) => bindings.push(InterfaceBinding {
                kind: BindingKind::StoredLimb,
                producer: matched.render(),
                consumer: location.render(),
                width_bits: LIMB_BITS,
            }),
            None => {
                return Err(SequentialRefusal::StoredLimbHandoff {
                    phase: to,
                    address: location.render(),
                });
            }
        }
    }
    if bindings.is_empty() {
        return Err(SequentialRefusal::EmptyInterface { phase: to });
    }
    Ok(SequentialHandoff { from, to, bindings })
}

/// Order disjoint phases by the decoded control flow.
///
/// Phase `a` precedes phase `b` when `b`'s head block is reachable from `a`'s
/// latch block along non-back-edge successors (the loop's exit path).  The
/// result is a list of positions into `phases`; it is derived from the branch
/// structure alone.
pub fn order_phases(
    steps: &[Step],
    arch: &str,
    phases: &[SequentialPhase],
) -> Result<Vec<usize>, SequentialRefusal> {
    if phases.len() < 2 {
        return Err(SequentialRefusal::TooFewPhases {
            phases: phases.len(),
        });
    }
    for (i, first) in phases.iter().enumerate() {
        for second in &phases[i + 1..] {
            let overlap =
                first.head_step <= second.tail_step && second.head_step <= first.tail_step;
            if overlap {
                return Err(SequentialRefusal::OverlappingPhases {
                    first: first.index,
                    second: second.index,
                });
            }
        }
    }
    let graph = cfg::build(steps, arch);
    let reachable = |from_step: usize, to_step: usize| -> bool {
        let from = graph.block_of_step(from_step);
        let to = graph.block_of_step(to_step);
        let mut seen = BTreeSet::new();
        let mut stack = vec![from];
        while let Some(block) = stack.pop() {
            if !seen.insert(block) {
                continue;
            }
            if block == to {
                return true;
            }
            for edge in graph.edges.iter().filter(|edge| edge.from == block) {
                // The back edge re-enters the same loop; it is not the path by
                // which a later, disjoint phase is reached.
                if edge.kind != EdgeKind::BackEdge {
                    stack.push(edge.to);
                }
            }
        }
        false
    };
    let n = phases.len();
    let mut precedes = vec![vec![false; n]; n];
    for i in 0..n {
        for j in 0..n {
            if i == j {
                continue;
            }
            // The latch step of `i` is the last step of its loop; the exit is
            // its non-back-edge successor.
            precedes[i][j] = reachable(phases[i].tail_step, phases[j].head_step);
        }
    }
    for i in 0..n {
        for j in (i + 1)..n {
            match (precedes[i][j], precedes[j][i]) {
                (true, false) | (false, true) => {}
                _ => {
                    return Err(SequentialRefusal::OrderingNotEstablished {
                        first: phases[i].index,
                        second: phases[j].index,
                    });
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    // The phase that precedes the most others comes first.
    order.sort_by_key(|&i| std::cmp::Reverse(precedes[i].iter().filter(|&&p| p).count()));
    for a in 0..n {
        for b in (a + 1)..n {
            if !precedes[order[a]][order[b]] {
                return Err(SequentialRefusal::OrderingNotEstablished {
                    first: phases[order[a]].index,
                    second: phases[order[b]].index,
                });
            }
        }
    }
    Ok(order)
}

/// Parse a stored-limb location from either typed notation:
/// `mem[base@v+index@v*stride]@phase` or an x86 operand
/// `qword ptr [base+index*stride]` (the size prefix is optional).
fn parse_location(name: &str) -> Option<StoredLocation> {
    let text = name.trim().to_ascii_lowercase();
    if let Some(rest) = text.strip_prefix("mem[") {
        let inner = rest.split(']').next()?;
        let (base, rest) = inner.split_once('+')?;
        let (index, stride) = rest.split_once('*')?;
        let stride: usize = stride.parse().ok()?;
        let base = base.split('@').next()?.to_string();
        let index = index.split('@').next()?.to_string();
        if !derive::is_general_register(&base)
            || !derive::is_general_register(&index)
            || base == index
        {
            return None;
        }
        return Some(StoredLocation {
            base,
            index,
            stride,
        });
    }
    let parsed = if text.starts_with("qword ptr") {
        parse_x86_memory_full(&text)
    } else if text.contains('[') {
        parse_x86_lea_full(&text)
    } else {
        None
    }?;
    let (base, index, displacement) = parsed;
    let (index, stride) = index?;
    if displacement != 0 {
        return None;
    }
    Some(StoredLocation {
        base: base.split('@').next()?.to_string(),
        index: index.split('@').next()?.to_string(),
        stride,
    })
}

/// The registers, terminal carry and stored locations a lifted body exports.
fn boundary_of(lift: &BodyLift) -> PhaseBoundary {
    let mut registers: BTreeSet<String> = BTreeSet::new();
    for effect in &lift.effects {
        match &effect.kind {
            super::lift::StateEffectKind::Arithmetic {
                equation: Some(index),
            } => {
                if let Some(equation) = lift.equations.get(*index) {
                    registers.insert(base_register(&equation.result).to_string());
                }
            }
            super::lift::StateEffectKind::Widening { writes } => {
                for write in writes {
                    if let Some(widening) = lift.widening.get(*write) {
                        registers.insert(base_register(&widening.destination).to_string());
                    }
                }
            }
            super::lift::StateEffectKind::Load { destinations } => {
                for destination in destinations {
                    registers.insert(base_register(destination).to_string());
                }
            }
            super::lift::StateEffectKind::Move { destination, .. } => {
                registers.insert(base_register(destination).to_string());
            }
            super::lift::StateEffectKind::AddressAdd(add) => {
                registers.insert(base_register(&add.destination).to_string());
            }
            super::lift::StateEffectKind::DoubleShift { destination, .. } => {
                registers.insert(base_register(destination).to_string());
            }
            _ => {}
        }
    }
    let carry = lift
        .equations
        .iter()
        .filter_map(|equation| equation.carry_out.as_ref())
        .next_back()
        .map(|carry| carry.register.clone());
    let mut stored: BTreeSet<StoredLocation> = BTreeSet::new();
    for equation in &lift.equations {
        for name in [&equation.result, &equation.left, &equation.right] {
            if let Some(location) = parse_location(name) {
                stored.insert(location);
            }
        }
    }
    PhaseBoundary {
        registers: registers.into_iter().collect(),
        carry,
        stored: stored.into_iter().collect(),
        width_bits: LIMB_BITS,
    }
}

/// The value, carry and stored-limb quantities a lifted body reads at entry.
fn entry_of(lift: &BodyLift) -> PhaseEntry {
    let mut values: Vec<EntryValue> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for equation in &lift.equations {
        for name in [&equation.result, &equation.left, &equation.right] {
            if let Some(quantity) = split_entry_symbol(name) {
                let register = base_register(&quantity).to_string();
                if derive::is_general_register(&register) && seen.insert(register.clone()) {
                    values.push(EntryValue {
                        name: quantity,
                        register,
                    });
                }
            }
        }
    }
    let carry = lift
        .equations
        .first()
        .and_then(|equation| equation.carry_in.as_ref())
        .map(|carry| carry.register.clone());
    let mut stored: BTreeSet<StoredLocation> = BTreeSet::new();
    for equation in &lift.equations {
        for name in [&equation.result, &equation.left] {
            if let Some(location) = parse_location(name) {
                stored.insert(location);
            }
        }
    }
    PhaseEntry {
        values,
        carry,
        stored: stored.into_iter().collect(),
        width_bits: LIMB_BITS,
    }
}

/// The entry SSA symbol (`name@0`) when `name` is a versioned value read at the
/// first version.
fn split_entry_symbol(name: &str) -> Option<String> {
    if !name.ends_with("@0") {
        return None;
    }
    if name.starts_with("mem[") {
        return None;
    }
    Some(name.to_string())
}

/// Assemble two or more disjoint decoded phases into an ordered sequence with a
/// checked interface.  This is the general sequential counterpart of the
/// nested-loop composition; it consults no routine name, task id or phase index.
pub fn assemble_sequential(
    arch: Arch,
    steps: &[Step],
    phases: &[SequentialPhase],
) -> Result<SequentialAssembly, SequentialRefusal> {
    let order = order_phases(steps, arch.as_str(), phases)?;
    let mut lifts: Vec<BodyLift> = Vec::with_capacity(phases.len());
    let mut composed: Vec<ComposedPhase> = Vec::with_capacity(phases.len());
    for phase in phases {
        let slice = &steps[phase.head_step..phase.tail_step];
        let lifted =
            lift_body_events(arch, slice).map_err(|reason| SequentialRefusal::PhaseLift {
                phase: phase.index,
                reason,
            })?;
        let relation = match compose_body(arch, slice) {
            BodyComposition::Composed(composition) => composition.render_with(Base::Exp64),
            BodyComposition::Missing(reason) => {
                return Err(SequentialRefusal::PhaseComposition {
                    phase: phase.index,
                    reason,
                });
            }
        };
        composed.push(ComposedPhase {
            index: phase.index,
            counter: phase.counter.clone(),
            relation,
        });
        lifts.push(lifted);
    }
    let mut handoffs = Vec::new();
    for window in order.windows(2) {
        let producer = boundary_of(&lifts[window[0]]);
        let entry = entry_of(&lifts[window[1]]);
        handoffs.push(check_interface(
            phases[window[0]].index,
            phases[window[1]].index,
            &producer,
            &entry,
        )?);
    }
    Ok(SequentialAssembly {
        order: order
            .iter()
            .map(|&position| phases[position].index)
            .collect(),
        handoffs,
        phases: composed,
    })
}
