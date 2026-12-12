//! The instruction-effect model shared by the structure classifier and the
//! arithmetic derivation (T11.89.16).
//!
//! Two copies of a conservative `preserves_flags` predicate lived in
//! `emit::shape` and `arith_derive::sum`.  They named the same x86-64
//! instructions that never write the condition flags.  This module is the one
//! implementation: a typed [`InstructionEffect`] for the recognised mnemonics,
//! the [`preserves_flags`] predicate built on it, and [`reaching_flag_definition`],
//! which finds the last flag definition before a conditional branch.
//!
//! The model is deliberately *conservative*.  It recognises only mnemonics that
//! never write the flags on x86-64.  An unknown mnemonic has no effect entry and
//! therefore does not preserve the flags, so a backward scan stops there and the
//! caller keeps its existing refusal.  The recognised set is fixed: `mov`,
//! `movabs`, `movzx`, `movsx`, `movsxd`, `lea`, `nop`, `endbr64`, `push`, `pop`,
//! `pushq`, `popq`, and every `cmov*`.  It is not keyed on a register, a routine
//! or a schema.
//!
//! Non-x86 instruction sets are not modelled: [`effect`] returns `None` for any
//! other `arch`, so [`preserves_flags`] is `false` there.  The ARM callers never
//! consult this predicate; they read an explicit `cbz`/`cbnz` operand instead.
//!
//! [`reaching_flag_definitions`] is the CFG-aware form of the same question:
//! it walks the decoded control-flow graph backwards from a branch and returns,
//! for each flag the branch condition reads, the instruction(s) that define it.
//! It does not assume the definition is adjacent to the branch.  The per-flag
//! write test uses the authoritative x86 flag model in
//! [`crate::tools::arith_derive`]; an instruction outside that model is a
//! possible writer of every flag, so an unknown instruction still stops the
//! scan.
//!
//! [`reaching_flag_definition_in_cfg`] reports a typed [`ReachingDefinition`]:
//! a unique definition, an explicit set of path-dependent definitions, a flag
//! with no definition, or an `Unsupported` outcome when the condition is not
//! modelled.  It has no silent straight-line fallback.  A call site that needs a
//! single definition must handle every variant; a path-dependent result is
//! refused or carried as an obligation, never resolved by the linear scan.  The
//! linear [`reaching_flag_definition`] remains only as the explicitly labelled
//! non-CFG fallback a caller may opt into from the `Unsupported` arm.
//!
//! The compared operands' values are also resolved through the graph: a join is
//! an explicit [`ValueDefinition::Merge`], a loop back-edge is
//! [`ValueDefinition::LoopCarried`], and the per-operand versions come from that
//! resolution rather than from counting earlier writes in instruction order.

use crate::tools::arith_derive::{x86_flag_model, ConditionCode, FlagId};
use crate::tools::cfg::{Cfg, EdgeKind};
use crate::tools::derive::Step;
use std::collections::BTreeSet;

/// The effect of one recognised instruction on the condition flags, memory and
/// registers.
///
/// The memory fields describe the operand form (a decoded operand that names a
/// memory reference).  `writes_register` excludes the stack-pointer side effect
/// of `push`/`pop`, which is reported as a memory write/read here.  Only
/// `writes_flags` decides [`preserves_flags`]; the other fields complete the
/// typed description of the instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct InstructionEffect {
    pub reads_flags: bool,
    pub writes_flags: bool,
    pub reads_memory: bool,
    pub writes_memory: bool,
    pub writes_register: bool,
}

impl InstructionEffect {
    /// Whether the instruction leaves the condition flags unchanged.
    pub(crate) fn preserves_flags(self) -> bool {
        !self.writes_flags
    }
}

/// The effect of `step` on x86-64, or `None` when the mnemonic is not in the
/// conservative set.  `None` means "not modelled", which the backward scan
/// treats as a possible flag writer: unknown instructions stop the scan.
pub(crate) fn effect(step: &Step, arch: &str) -> Option<InstructionEffect> {
    if arch != "x86" {
        return None;
    }
    let mnemonic = step.mnemonic.as_str();
    // x86 operands keep their brackets, so memory traffic is visible in the
    // decoded operand tokens (`qword ptr [rsi+r8*8]`).
    let dest_memory = step
        .operands
        .first()
        .map(|operand| operand.contains('['))
        .unwrap_or(false);
    let source_memory = step
        .operands
        .iter()
        .skip(1)
        .any(|operand| operand.contains('['));
    let any_memory = dest_memory || source_memory;

    if mnemonic.starts_with("cmov") {
        return Some(InstructionEffect {
            reads_flags: true,
            writes_flags: false,
            reads_memory: source_memory,
            writes_memory: false,
            writes_register: !dest_memory,
        });
    }
    match mnemonic {
        "mov" | "movabs" => Some(InstructionEffect {
            reads_flags: false,
            writes_flags: false,
            reads_memory: source_memory,
            writes_memory: dest_memory,
            writes_register: !dest_memory,
        }),
        "movzx" | "movsx" | "movsxd" => Some(InstructionEffect {
            reads_flags: false,
            writes_flags: false,
            reads_memory: source_memory,
            writes_memory: false,
            writes_register: true,
        }),
        // `lea [base + index*scale + disp]` computes an address: no memory
        // access, no flags, writes the destination register.
        "lea" => Some(InstructionEffect {
            reads_flags: false,
            writes_flags: false,
            reads_memory: false,
            writes_memory: false,
            writes_register: true,
        }),
        "nop" | "endbr64" => Some(InstructionEffect::default()),
        "push" | "pushq" => Some(InstructionEffect {
            reads_flags: false,
            writes_flags: false,
            reads_memory: any_memory,
            writes_memory: true,
            writes_register: false,
        }),
        "pop" | "popq" => Some(InstructionEffect {
            reads_flags: false,
            writes_flags: false,
            reads_memory: true,
            writes_memory: dest_memory,
            writes_register: !dest_memory,
        }),
        _ => None,
    }
}

/// Whether `step` is known **not** to write the condition flags, so a
/// conditional branch after it still tests the last flag-setting instruction.
///
/// The list is deliberately conservative: only instructions that never write
/// the flags are recognised, so an unknown mnemonic (no [`effect`] entry) stops
/// the backward scan.  A scheduler may move such an instruction between a `cmp`
/// and its branch; the branch still belongs to the `cmp`.
pub(crate) fn preserves_flags(step: &Step, arch: &str) -> bool {
    effect(step, arch)
        .map(InstructionEffect::preserves_flags)
        .unwrap_or(false)
}

/// The index of the last instruction before `tail` that may write the condition
/// flags, scanning back over [`preserves_flags`] instructions.
///
/// The scan covers `head..tail`, excluding the branch at `tail`.  Any
/// instruction not known to preserve the flags ends the scan, *including* an
/// instruction the model does not recognise: an unknown mnemonic is never
/// assumed to leave the flags intact, so the caller's conservative refusal is
/// preserved.
// Retained only for the explicitly labelled non-CFG fallback
// [`reaching_flag_definition`]; no production CFG caller uses it.
#[allow(dead_code)]
pub(crate) fn reaching_flag_writer(
    steps: &[Step],
    head: usize,
    tail: usize,
    arch: &str,
) -> Option<usize> {
    (head..tail)
        .rev()
        .find(|&index| !preserves_flags(&steps[index], arch))
}

/// Whether `mnemonic` writes no general register through its first operand
/// (a compare, test, store, branch, call or return).
fn first_operand_is_read_only(mnemonic: &str) -> bool {
    let mnemonic = mnemonic.trim().to_ascii_lowercase();
    mnemonic.starts_with("cmp")
        || mnemonic.starts_with("test")
        || matches!(
            mnemonic.as_str(),
            "cmn"
                | "tst"
                | "push"
                | "pushq"
                | "ret"
                | "retq"
                | "call"
                | "jmp"
                | "b"
                | "loop"
                | "cbz"
                | "cbnz"
                | "tbz"
                | "tbnz"
        )
        || mnemonic.starts_with("b.")
        || (mnemonic.starts_with('j') && mnemonic != "jmp")
}

/// The destination register token of `step`, if its first operand is one.
fn destination_token(step: &Step) -> Option<&str> {
    if first_operand_is_read_only(&step.mnemonic) {
        return None;
    }
    let dest = step.operands.first()?.trim();
    // A memory reference (`mov [rsi],rax`) is not a register destination.
    if dest.contains('[') {
        return None;
    }
    Some(dest.trim_start_matches('%'))
}

/// Whether `step` writes `token` as its destination register.
fn writes_token(step: &Step, token: &str) -> bool {
    destination_token(step)
        .map(|dest| dest.eq_ignore_ascii_case(token))
        .unwrap_or(false)
}

/// The straight-line value definition of `token` at `index`: the last earlier
/// instruction that writes it.  This is used only by the non-CFG fallback
/// [`reaching_flag_definition`]; the CFG-aware path uses
/// [`reaching_value_definition`].
#[allow(dead_code)]
fn linear_value_definition(steps: &[Step], index: usize, token: &str) -> ValueDefinition {
    let token = token.trim().trim_start_matches('%');
    let mut cursor = index;
    while cursor > 0 {
        cursor -= 1;
        if writes_token(&steps[cursor], token) {
            return ValueDefinition::Written { index: cursor };
        }
    }
    ValueDefinition::Entry
}

/// The version id of a single-valued definition: `0` for the entry value and
/// `index + 1` for the instruction at `index`.  A merge has no version of its
/// own; it is classified by [`operand_outcome`].
#[allow(dead_code)]
fn single_version(value: &ValueDefinition) -> Option<usize> {
    match value {
        ValueDefinition::Written { index } => Some(index + 1),
        ValueDefinition::Entry => Some(0),
        ValueDefinition::LoopCarried { definition, .. } => single_version(definition),
        ValueDefinition::Merge(_) | ValueDefinition::Unsupported => None,
    }
}

/// A CFG-resolved reaching value definition of one register/state token.
///
/// A join is an explicit [`ValueDefinition::Merge`] whose incoming edges each
/// carry their own definition; it is never collapsed into a guessed single
/// write.  A loop back-edge is kept apart in
/// [`ValueDefinition::LoopCarried`] so a loop-carried value is not mistaken for
/// a divergent acyclic path and the walk does not recurse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ValueDefinition {
    /// The instruction at `index` writes the token.
    Written { index: usize },
    /// No write on this path reaches the point: the function-entry value.
    Entry,
    /// The incoming paths join here, one definition per edge.
    Merge(Vec<GuardedValueDefinition>),
    /// A loop back-edge contribution, excluded from merge equality.
    LoopCarried {
        path: usize,
        definition: Box<ValueDefinition>,
    },
    /// The definition cannot be established (unreachable block or unresolved
    /// cycle).
    Unsupported,
}

/// One incoming edge of a [`ValueDefinition::Merge`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GuardedValueDefinition {
    /// The predecessor block whose outgoing edge brings this definition.
    pub path: usize,
    /// The predecessor block's guard branch, when it ends in one.
    pub guard: Option<String>,
    /// The reaching value definition on that edge.
    pub definition: ValueDefinition,
}

/// The flag definition a conditional branch reads.
///
/// `index` is the step that last wrote (or may have written) the flags before
/// the branch.  `operands_at_comparison` are the operand tokens as decoded on
/// that step -- the *definition* point -- and `value_definitions` /
/// `operand_versions` describe the CFG-resolved values they consumed there.
///
/// **These are not the operand tokens at the branch.**  A flag-preserving
/// instruction between the definition and the branch (for example
/// `mov r10,rbx`) can overwrite a register, so reading that register at the
/// branch would yield a different value than the one the flags were computed
/// from.  The branch predicate must use `operands_at_comparison` and
/// `operand_versions`, which are resolved at `index`, not at the branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FlagDefinition {
    /// Index in `steps` of the flag-writing (or unmodelled) instruction.
    pub index: usize,
    /// The mnemonic of that instruction.
    pub mnemonic: String,
    /// The operand tokens as decoded at the comparison, i.e. at `index`.
    pub operands_at_comparison: Vec<String>,
    /// The reaching value definition of each compared operand at `index`,
    /// resolved through the control-flow graph.  A join is an explicit
    /// [`ValueDefinition::Merge`].
    pub value_definitions: Vec<ValueDefinition>,
    /// A stable version id per operand derived from `value_definitions`: `0`
    /// for the entry value, `index + 1` for the instruction at `index`, and the
    /// shared version of a merge whose incoming definitions agree.  This is not
    /// a count of preceding writes in instruction order.
    pub operand_versions: Vec<usize>,
}

/// The outcome of asking which instruction defines the flags a branch reads.
///
/// The straight-line scan is **not** used to turn a [`PathDependent`] result
/// into a single answer.  A caller either accepts [`Unique`], refuses
/// [`PathDependent`] with the named paths, or reports [`Undefined`] /
/// [`Unsupported`].
///
/// [`PathDependent`]: ReachingDefinition::PathDependent
/// [`Unique`]: ReachingDefinition::Unique
/// [`Undefined`]: ReachingDefinition::Undefined
/// [`Unsupported`]: ReachingDefinition::Unsupported
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ReachingDefinition {
    /// One instruction defines every flag on every acyclic path, and every
    /// compared operand has a single value at that definition.
    Unique(FlagDefinition),
    /// The incoming paths disagree: either different instructions define the
    /// flag, or a compared operand is defined differently on different acyclic
    /// edges.  Each entry names one path and its definition.
    PathDependent(Vec<GuardedDefinition>),
    /// A flag the branch reads has no definition on any backward path.
    Undefined,
    /// The CFG walk cannot decide (unreachable block or unresolved cycle).
    Unsupported,
}

/// One incoming path and the flag definition reached on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GuardedDefinition {
    /// The predecessor block whose outgoing edge reaches the branch or merge.
    pub path: usize,
    /// The predecessor block's guard branch, when it ends in one.
    pub guard: Option<String>,
    /// The flag definition on that path.
    pub definition: FlagDefinition,
}

/// A human-readable residual for a [`ReachingDefinition::PathDependent`]
/// outcome: every incoming path and the definition it carries.
pub(crate) fn describe_paths(paths: &[GuardedDefinition]) -> String {
    paths
        .iter()
        .map(|path| match &path.guard {
            Some(guard) => format!(
                "block {} via `{guard}` defines `{}`@{}",
                path.path, path.definition.mnemonic, path.definition.index
            ),
            None => format!(
                "block {} defines `{}`@{}",
                path.path, path.definition.mnemonic, path.definition.index
            ),
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// The straight-line definition record for the instruction at `index`.
///
/// Used only by the non-CFG fallback [`reaching_flag_definition`].  The value
/// definitions are a reverse linear scan, so callers that have a CFG must use
/// [`reaching_definition_at`] instead.
#[allow(dead_code)]
fn definition_at(steps: &[Step], index: usize) -> FlagDefinition {
    let step = &steps[index];
    let value_definitions: Vec<ValueDefinition> = step
        .operands
        .iter()
        .map(|operand| linear_value_definition(steps, index, operand))
        .collect();
    let operand_versions = value_definitions
        .iter()
        .map(|value| single_version(value).unwrap_or(0))
        .collect();
    FlagDefinition {
        index,
        mnemonic: step.mnemonic.clone(),
        operands_at_comparison: step.operands.clone(),
        value_definitions,
        operand_versions,
    }
}

/// A descriptive flag-definition shell for a path-dependent result: the
/// instruction and its operand tokens, without claiming a value resolution.
fn flag_definition_shell(steps: &[Step], index: usize) -> FlagDefinition {
    let step = &steps[index];
    FlagDefinition {
        index,
        mnemonic: step.mnemonic.clone(),
        operands_at_comparison: step.operands.clone(),
        value_definitions: Vec::new(),
        operand_versions: Vec::new(),
    }
}

/// The straight-line flag definition before `tail`, for **non-CFG callers**.
///
/// This scan is retained only as an explicitly labelled fallback: it ignores
/// control flow, so it cannot see a divergent join.
/// [`reaching_flag_definition_in_cfg`] does not call it; a CFG caller must
/// handle the typed [`ReachingDefinition`] instead of reaching for this
/// function.
#[allow(dead_code)]
pub(crate) fn reaching_flag_definition(
    steps: &[Step],
    head: usize,
    tail: usize,
    arch: &str,
) -> Option<FlagDefinition> {
    let index = reaching_flag_writer(steps, head, tail, arch)?;
    Some(definition_at(steps, index))
}

/// Whether `step` writes `flag`, conservatively.
///
/// An instruction the conservative model already knows preserves the flags (the
/// [`effect`] set) writes nothing.  Otherwise the authoritative x86 flag model
/// decides per flag; an instruction outside that model is a possible writer of
/// every flag, which keeps the "unknown instructions stop the scan" refusal.
/// Non-x86 sets are not modelled, so every non-preserving instruction there is
/// a possible writer of every flag.
fn writes_flag(step: &Step, flag: FlagId, arch: &str) -> bool {
    if preserves_flags(step, arch) {
        return false;
    }
    if arch == "x86" {
        match x86_flag_model(&step.mnemonic, &step.operands) {
            Ok(model) => model.effect(flag).is_written(),
            Err(_) => true,
        }
    } else {
        true
    }
}

/// The step indices that define `flag` on some backward CFG path from
/// `branch`, scanning each block from its terminator to its leader and then
/// following every predecessor edge.
fn reaching_writers_for_flag(
    steps: &[Step],
    cfg: &Cfg,
    branch: usize,
    flag: FlagId,
    arch: &str,
) -> Vec<usize> {
    let mut writers: BTreeSet<usize> = BTreeSet::new();
    let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
    // Each work item is `(block, exclusive upper bound)`.  The branch's own
    // block is scanned only up to the branch; a predecessor block is scanned
    // in full, because its terminator executes before the edge is taken.
    let mut work = vec![(cfg.block_of_step(branch), branch)];
    while let Some((block_id, upper)) = work.pop() {
        if !seen.insert((block_id, upper)) {
            continue;
        }
        let block = &cfg.blocks[block_id];
        let mut found = false;
        let mut index = upper.min(block.end);
        while index > block.start {
            index -= 1;
            if writes_flag(&steps[index], flag, arch) {
                writers.insert(index);
                found = true;
                break;
            }
        }
        if found {
            continue;
        }
        for &pred in &block.preds {
            work.push((pred, cfg.blocks[pred].end));
        }
    }
    writers.into_iter().collect()
}

/// Whether `from -> to` is a loop back edge in `cfg`.
fn is_back_edge(cfg: &Cfg, from: usize, to: usize) -> bool {
    cfg.edges
        .iter()
        .any(|edge| edge.from == from && edge.to == to && edge.kind == EdgeKind::BackEdge)
}

/// The guard on a predecessor block's outgoing edge: its conditional-branch
/// terminator rendered as text, or `None` when it does not end in one.
fn block_guard(steps: &[Step], cfg: &Cfg, block: usize) -> Option<String> {
    let block = cfg.blocks.get(block)?;
    let term = steps.get(block.end.checked_sub(1)?)?;
    let conditional = (term.mnemonic.starts_with('j') && term.mnemonic != "jmp")
        || term.mnemonic.starts_with("b.")
        || matches!(
            term.mnemonic.as_str(),
            "cbz" | "cbnz" | "tbz" | "tbnz" | "loop"
        );
    conditional.then(|| {
        if term.operands.is_empty() {
            term.mnemonic.clone()
        } else {
            format!("{} {}", term.mnemonic, term.operands.join(","))
        }
    })
}

/// The last instruction in `block` that writes `token`, without following any
/// predecessor edge.  Used to describe a loop back-edge contribution.
fn local_write(steps: &[Step], cfg: &Cfg, block: usize, token: &str) -> ValueDefinition {
    let block = &cfg.blocks[block];
    let mut index = block.end;
    while index > block.start {
        index -= 1;
        if writes_token(&steps[index], token) {
            return ValueDefinition::Written { index };
        }
    }
    ValueDefinition::Entry
}

/// Resolve the reaching value definition of `token` at `upper` inside `block`,
/// walking predecessor edges.  A loop back-edge is kept as
/// [`ValueDefinition::LoopCarried`] so the walk terminates and a loop-carried
/// value is not confused with a divergent acyclic join.
fn reaching_value_definition(
    steps: &[Step],
    cfg: &Cfg,
    block: usize,
    upper: usize,
    token: &str,
    arch: &str,
    visiting: &mut BTreeSet<(usize, usize)>,
) -> ValueDefinition {
    let token = token.trim().trim_start_matches('%');
    if !visiting.insert((block, upper)) {
        return ValueDefinition::Unsupported;
    }
    let value = resolve_value_definition(steps, cfg, block, upper, token, arch, visiting);
    visiting.remove(&(block, upper));
    value
}

fn resolve_value_definition(
    steps: &[Step],
    cfg: &Cfg,
    block: usize,
    upper: usize,
    token: &str,
    arch: &str,
    visiting: &mut BTreeSet<(usize, usize)>,
) -> ValueDefinition {
    let current = &cfg.blocks[block];
    let mut index = upper.min(current.end);
    while index > current.start {
        index -= 1;
        if writes_token(&steps[index], token) {
            return ValueDefinition::Written { index };
        }
    }
    let mut incoming: Vec<GuardedValueDefinition> = Vec::new();
    if block == cfg.entry {
        incoming.push(GuardedValueDefinition {
            path: block,
            guard: Some("entry".to_string()),
            definition: ValueDefinition::Entry,
        });
    }
    for &pred in &current.preds {
        if is_back_edge(cfg, pred, block) {
            incoming.push(GuardedValueDefinition {
                path: pred,
                guard: block_guard(steps, cfg, pred),
                definition: ValueDefinition::LoopCarried {
                    path: pred,
                    definition: Box::new(local_write(steps, cfg, pred, token)),
                },
            });
        } else {
            let definition = reaching_value_definition(
                steps,
                cfg,
                pred,
                cfg.blocks[pred].end,
                token,
                arch,
                visiting,
            );
            incoming.push(GuardedValueDefinition {
                path: pred,
                guard: block_guard(steps, cfg, pred),
                definition,
            });
        }
    }
    match incoming.len() {
        0 => ValueDefinition::Unsupported,
        1 => incoming.pop().expect("one incoming edge").definition,
        _ => ValueDefinition::Merge(incoming),
    }
}

/// One acyclic definition that reaches a comparison operand.
#[derive(Debug, Clone)]
struct AcyclicLeaf {
    path: usize,
    guard: Option<String>,
    version: usize,
    value: ValueDefinition,
}

/// Collect the acyclic leaves of a value definition, ignoring loop back-edge
/// contributions.  Returns `false` for an unsupported definition.
fn collect_acyclic(
    value: &ValueDefinition,
    path: usize,
    guard: &Option<String>,
    leaves: &mut Vec<AcyclicLeaf>,
) -> bool {
    match value {
        ValueDefinition::Written { index } => {
            leaves.push(AcyclicLeaf {
                path,
                guard: guard.clone(),
                version: index + 1,
                value: value.clone(),
            });
            true
        }
        ValueDefinition::Entry => {
            leaves.push(AcyclicLeaf {
                path,
                guard: guard.clone(),
                version: 0,
                value: value.clone(),
            });
            true
        }
        ValueDefinition::LoopCarried { .. } => true,
        ValueDefinition::Merge(incoming) => incoming
            .iter()
            .all(|edge| collect_acyclic(&edge.definition, edge.path, &edge.guard, leaves)),
        ValueDefinition::Unsupported => false,
    }
}

/// How a compared operand's value resolves across the acyclic incoming paths.
enum OperandOutcome {
    /// One version reaches the comparison on every acyclic path.
    Single(usize),
    /// The acyclic paths disagree; the leaves name the definitions.
    Disagree(Vec<AcyclicLeaf>),
    /// The value cannot be resolved.
    Unsupported,
}

fn operand_outcome(value: &ValueDefinition, path: usize) -> OperandOutcome {
    let mut leaves = Vec::new();
    if !collect_acyclic(value, path, &None, &mut leaves) {
        return OperandOutcome::Unsupported;
    }
    let versions: BTreeSet<usize> = leaves.iter().map(|leaf| leaf.version).collect();
    match versions.len() {
        // Only loop-carried definitions: abstract the value at its entry.
        0 => OperandOutcome::Single(0),
        1 => OperandOutcome::Single(*versions.iter().next().expect("one version")),
        _ => OperandOutcome::Disagree(leaves),
    }
}

/// Resolve the operands of the instruction at `index` through the CFG and
/// classify the definition.  A comparison whose operand is defined differently
/// on two acyclic incoming paths is [`ReachingDefinition::PathDependent`], not a
/// guessed value.
fn reaching_definition_at(
    steps: &[Step],
    cfg: &Cfg,
    index: usize,
    arch: &str,
) -> ReachingDefinition {
    let step = &steps[index];
    let block = cfg.block_of_step(index);
    let mut value_definitions: Vec<ValueDefinition> = Vec::with_capacity(step.operands.len());
    let mut versions: Vec<usize> = Vec::with_capacity(step.operands.len());
    let mut disagreements: Vec<(usize, Vec<AcyclicLeaf>)> = Vec::new();
    for operand in &step.operands {
        let mut visiting = BTreeSet::new();
        let value =
            reaching_value_definition(steps, cfg, block, index, operand, arch, &mut visiting);
        match operand_outcome(&value, block) {
            OperandOutcome::Single(version) => {
                value_definitions.push(value);
                versions.push(version);
            }
            OperandOutcome::Unsupported => return ReachingDefinition::Unsupported,
            OperandOutcome::Disagree(leaves) => {
                value_definitions.push(value);
                versions.push(0);
                disagreements.push((value_definitions.len() - 1, leaves));
            }
        }
    }
    if disagreements.is_empty() {
        return ReachingDefinition::Unique(FlagDefinition {
            index,
            mnemonic: step.mnemonic.clone(),
            operands_at_comparison: step.operands.clone(),
            value_definitions,
            operand_versions: versions,
        });
    }
    let mut guarded = Vec::new();
    for (position, leaves) in &disagreements {
        for leaf in leaves {
            let mut path_values = value_definitions.clone();
            path_values[*position] = leaf.value.clone();
            let mut path_versions = versions.clone();
            path_versions[*position] = leaf.version;
            guarded.push(GuardedDefinition {
                path: leaf.path,
                guard: leaf.guard.clone(),
                definition: FlagDefinition {
                    index,
                    mnemonic: step.mnemonic.clone(),
                    operands_at_comparison: step.operands.clone(),
                    value_definitions: path_values,
                    operand_versions: path_versions,
                },
            });
        }
    }
    ReachingDefinition::PathDependent(guarded)
}

/// One flag read by a branch and the instruction indices that define it on the
/// backward CFG paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FlagReachingDefinition {
    /// The flag the branch condition reads.
    pub flag: FlagId,
    /// Every step index that writes `flag` on some path to the branch, sorted.
    /// More than one index means the paths disagree; the definition is not
    /// single-valued.
    pub indices: Vec<usize>,
}

/// The definitions of every flag a conditional branch reads, found by walking
/// the decoded CFG backwards.  Unlike [`reaching_flag_definition`], this does
/// not assume the definition is adjacent: it crosses block boundaries along
/// predecessor edges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReachingFlagDefinitions {
    /// One entry per flag in the branch condition's read set.
    pub flags: Vec<FlagReachingDefinition>,
}

impl ReachingFlagDefinitions {
    /// Classify the branch's flag definition: one instruction, several paths,
    /// or none.  A single flag-writing instruction is resolved with CFG-aware
    /// value definitions by [`reaching_definition_at`]; anything multi-valued is
    /// reported as [`ReachingDefinition::PathDependent`], never collapsed.
    fn outcome(&self, steps: &[Step], cfg: &Cfg, arch: &str) -> ReachingDefinition {
        if self.flags.iter().any(|flag| flag.indices.is_empty()) {
            return ReachingDefinition::Undefined;
        }
        let mut distinct: BTreeSet<usize> = BTreeSet::new();
        for flag in &self.flags {
            distinct.extend(flag.indices.iter().copied());
        }
        match distinct.len() {
            0 => ReachingDefinition::Undefined,
            1 => {
                let index = *distinct.iter().next().expect("one distinct index");
                reaching_definition_at(steps, cfg, index, arch)
            }
            _ => {
                let guarded = distinct
                    .into_iter()
                    .map(|index| {
                        let path = cfg.block_of_step(index);
                        GuardedDefinition {
                            path,
                            guard: block_guard(steps, cfg, path),
                            definition: flag_definition_shell(steps, index),
                        }
                    })
                    .collect();
                ReachingDefinition::PathDependent(guarded)
            }
        }
    }
}

/// The flag definitions a conditional branch at `branch` reads, walking the
/// decoded control-flow graph backwards through the intervening blocks.
///
/// Returns `None` when `branch` is not a conditional branch the flag model
/// recognises, or when it is out of range.
pub(crate) fn reaching_flag_definitions(
    steps: &[Step],
    cfg: &Cfg,
    branch: usize,
    arch: &str,
) -> Option<ReachingFlagDefinitions> {
    let condition = ConditionCode::from_mnemonic(&steps.get(branch)?.mnemonic)?;
    let flags = condition
        .reads()
        .iter()
        .map(|&flag| FlagReachingDefinition {
            flag,
            indices: reaching_writers_for_flag(steps, cfg, branch, flag, arch),
        })
        .collect();
    Some(ReachingFlagDefinitions { flags })
}

/// The typed flag definition a conditional branch at `branch` reads, from the
/// CFG-aware backward walk.
///
/// There is no silent straight-line fallback: a graph that does not name one
/// definition yields [`ReachingDefinition::PathDependent`] (with the paths) or
/// [`ReachingDefinition::Unsupported`].  The caller must handle each variant;
/// resolving a path-dependent result with [`reaching_flag_definition`] is
/// forbidden.
pub(crate) fn reaching_flag_definition_in_cfg(
    steps: &[Step],
    cfg: &Cfg,
    branch: usize,
    arch: &str,
) -> ReachingDefinition {
    match reaching_flag_definitions(steps, cfg, branch, arch) {
        Some(definitions) => definitions.outcome(steps, cfg, arch),
        // The condition code is not modelled by the CFG flag analysis (for
        // example an ARM `b.ne`, or an x86 `loop`).  This is the explicit
        // `Unsupported` outcome; a caller may opt into the labelled non-CFG
        // [`reaching_flag_definition`] fallback instead of guessing here.
        None => ReachingDefinition::Unsupported,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            1,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        )
    }

    #[test]
    fn the_conservative_x86_set_preserves_flags_and_unknowns_do_not() {
        for mnemonic in [
            "mov", "movabs", "movzx", "movsx", "movsxd", "lea", "nop", "endbr64", "push", "pop",
            "pushq", "popq", "cmove", "cmovne",
        ] {
            assert!(
                preserves_flags(&step(mnemonic, &[]), "x86"),
                "{mnemonic} preserves the flags"
            );
        }
        for mnemonic in ["add", "sub", "cmp", "test", "xor", "inc", "adc", "mystery"] {
            assert!(
                !preserves_flags(&step(mnemonic, &[]), "x86"),
                "{mnemonic} must not be treated as flag-preserving"
            );
        }
        // The model is x86-64 only; ARM instructions are not assumed to preserve
        // or write the flags here (the ARM callers never consult this).
        assert!(!preserves_flags(&step("mov", &["x0", "x1"]), "arm"));
    }

    #[test]
    fn an_unknown_mnemonic_stops_the_scan() {
        let steps = vec![
            step("cmp", &["r10", "rdi"]),
            step("mystery", &[]),
            step("jb", &["0x0"]),
        ];
        assert_eq!(
            reaching_flag_writer(&steps, 0, 2, "x86"),
            Some(1),
            "the unknown instruction, not the cmp, is the last possible writer"
        );
        let definition = reaching_flag_definition(&steps, 0, 2, "x86").expect("a writer is found");
        assert_eq!(definition.mnemonic, "mystery");
    }

    #[test]
    fn a_reordered_mov_between_compare_and_branch_finds_the_compare() {
        let steps = vec![
            step("cmp", &["r10", "rdi"]),
            step("mov", &["r14", "r15"]),
            step("jb", &["0x0"]),
        ];
        let definition =
            reaching_flag_definition(&steps, 0, 2, "x86").expect("the cmp is found past the mov");
        assert_eq!(definition.index, 0);
        assert_eq!(definition.mnemonic, "cmp");
        assert_eq!(definition.operands_at_comparison, ["r10", "rdi"]);
    }

    #[test]
    fn a_flag_writing_add_is_not_skipped() {
        let steps = vec![
            step("cmp", &["r10", "rdi"]),
            step("add", &["r10", "0x8"]),
            step("jb", &["0x0"]),
        ];
        let definition = reaching_flag_definition(&steps, 0, 2, "x86").expect("a writer is found");
        assert_eq!(
            definition.index, 1,
            "the add writes the flags and must not be skipped"
        );
        assert_eq!(definition.mnemonic, "add");
        assert_eq!(definition.operands_at_comparison, ["r10", "0x8"]);
        assert!(!preserves_flags(&steps[1], "x86"));
    }

    #[test]
    fn a_lea_between_compare_and_branch_finds_the_compare() {
        let steps = vec![
            step("cmp", &["r10", "rdi"]),
            step("lea", &["r12", "[rcx+rax*8]"]),
            step("jb", &["0x0"]),
        ];
        let definition =
            reaching_flag_definition(&steps, 0, 2, "x86").expect("the cmp is found past the lea");
        assert_eq!(definition.index, 0);
        assert_eq!(definition.mnemonic, "cmp");
        assert_eq!(definition.operands_at_comparison, ["r10", "rdi"]);
    }

    #[test]
    fn operands_are_the_comparison_values_not_the_branch_values() {
        // `mov r10,rbx` redefines `r10` between the compare and the branch, so
        // `r10` at the branch is a later SSA version than the one the flags were
        // computed from.  The definition's operand tokens are the compare's, at
        // the comparison point.
        let steps = vec![
            step("cmp", &["r10", "rdi"]),
            step("mov", &["r10", "rbx"]),
            step("jb", &["0x0"]),
        ];
        let definition = reaching_flag_definition(&steps, 0, 2, "x86").expect("the cmp is found");
        assert_eq!(definition.index, 0);
        assert_eq!(definition.mnemonic, "cmp");
        assert_eq!(
            definition.operands_at_comparison,
            ["r10", "rdi"],
            "the branch tests the compare's operands, not the post-mov values"
        );
        // The same register token `r10` names a different SSA version at the
        // branch because the `mov` rewrites it in the gap.
        assert_eq!(steps[0].operands[0], "r10");
        assert_eq!(steps[1].operands[0], "r10");
        assert_eq!(steps[1].mnemonic, "mov");
        assert!(preserves_flags(&steps[1], "x86"));
    }

    /// A step at an explicit address, so the CFG builder can resolve branch
    /// targets (x86 raw targets are trimmed by `X86_TRIM_BYTES = 4`).
    fn addressed(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
        let mut step = Step::new(
            index,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        );
        step.address = address;
        step
    }

    /// The fields a straight-line caller observes, for the agreement test.
    fn definition_view(definition: &FlagDefinition) -> (usize, String, Vec<String>, Vec<usize>) {
        (
            definition.index,
            definition.mnemonic.clone(),
            definition.operands_at_comparison.clone(),
            definition.operand_versions.clone(),
        )
    }

    #[test]
    fn the_cfg_scan_agrees_with_the_straight_line_scan_on_existing_shapes() {
        // Consolidation is behaviour-preserving: on the straight-line shapes the
        // callers already handled, the CFG-aware lookup names the same definition
        // as the old scan (compared on the observable fields; the CFG result also
        // carries its value definitions).
        let shapes: [&[(&str, &[&str])]; 5] = [
            &[
                ("cmp", &["r10", "rdi"]),
                ("mov", &["r14", "r15"]),
                ("jb", &["0x4"]),
            ],
            &[
                ("cmp", &["r10", "rdi"]),
                ("lea", &["r12", "[rcx+rax*8]"]),
                ("jb", &["0x4"]),
            ],
            &[
                ("cmp", &["r10", "rdi"]),
                ("add", &["r10", "0x8"]),
                ("jb", &["0x4"]),
            ],
            &[("cmp", &["r10", "rdi"]), ("mystery", &[]), ("jb", &["0x4"])],
            &[("dec", &["rdi"]), ("jne", &["0x4"])],
        ];
        for shape in shapes {
            let steps: Vec<Step> = shape
                .iter()
                .enumerate()
                .map(|(i, (mnemonic, operands))| addressed(i, (i as i64) * 4, mnemonic, operands))
                .collect();
            let cfg = crate::tools::cfg::build(&steps, "x86");
            let branch = steps.len() - 1;
            let linear =
                reaching_flag_definition(&steps, 0, branch, "x86").expect("a straight-line writer");
            let with_cfg = reaching_flag_definition_in_cfg(&steps, &cfg, branch, "x86");
            let ReachingDefinition::Unique(cfg_definition) = with_cfg else {
                panic!("shape {shape:?} resolved to {with_cfg:?}");
            };
            assert_eq!(
                definition_view(&cfg_definition),
                definition_view(&linear),
                "shape {shape:?}"
            );
        }
    }

    #[test]
    fn a_flag_preserving_instruction_in_an_intervening_block_finds_the_compare() {
        // (d) Positive control with the compare and the branch in different
        // blocks: `cmp; jmp L; mov; L: jb`.  The `mov` block is between the
        // compare block and the branch block.
        let steps = vec![
            addressed(0, 0, "cmp", &["r10", "rdi"]),
            addressed(1, 4, "jmp", &["0x10"]),
            addressed(2, 8, "mov", &["r14", "r15"]),
            addressed(3, 12, "jb", &["0x4"]),
        ];
        let cfg = crate::tools::cfg::build(&steps, "x86");
        let definitions =
            reaching_flag_definitions(&steps, &cfg, 3, "x86").expect("jb is a known condition");
        assert_eq!(definitions.flags.len(), 1);
        assert_eq!(definitions.flags[0].flag, FlagId::Cf);
        assert_eq!(
            definitions.flags[0].indices,
            [0],
            "the compare remains the CF definition across the intervening block"
        );
        let result = reaching_flag_definition_in_cfg(&steps, &cfg, 3, "x86");
        let ReachingDefinition::Unique(definition) = result else {
            panic!("expected a unique definition, got {result:?}");
        };
        assert_eq!(definition.index, 0);
        assert_eq!(definition.mnemonic, "cmp");
        assert_eq!(definition.operands_at_comparison, ["r10", "rdi"]);
    }

    #[test]
    fn a_flag_clobber_in_an_intervening_block_is_path_dependent() {
        // (e) Negative control: `cmp; jmp L; add; L: jb`.  The two backward
        // paths disagree.  The result names both paths; it is never collapsed to
        // the `add` by a linear scan.
        let steps = vec![
            addressed(0, 0, "cmp", &["r10", "rdi"]),
            addressed(1, 4, "jmp", &["0x10"]),
            addressed(2, 8, "add", &["r10", "0x8"]),
            addressed(3, 12, "jb", &["0x4"]),
        ];
        let cfg = crate::tools::cfg::build(&steps, "x86");
        let definitions =
            reaching_flag_definitions(&steps, &cfg, 3, "x86").expect("jb is a known condition");
        assert_eq!(
            definitions.flags[0].indices,
            [0, 2],
            "both backward paths contribute a CF definition"
        );
        let result = reaching_flag_definition_in_cfg(&steps, &cfg, 3, "x86");
        let ReachingDefinition::PathDependent(paths) = result else {
            panic!("expected a path-dependent result, got {result:?}");
        };
        let indices: BTreeSet<usize> = paths.iter().map(|path| path.definition.index).collect();
        assert_eq!(indices, BTreeSet::from([0, 2]));
        let summary = describe_paths(&paths);
        assert!(summary.contains("`cmp`@0"), "{summary}");
        assert!(summary.contains("`add`@2"), "{summary}");
    }

    #[test]
    fn a_redefined_operand_keeps_the_comparison_version_not_the_branch_version() {
        // (f) Reordered flag dependency: the compare's operand `r10` is redefined
        // by the flag-preserving `mov` between the compare and the branch.  The
        // definition must use the value at the comparison, not the branch-time
        // value.
        let steps = vec![
            addressed(0, 0, "cmp", &["r10", "rdi"]),
            addressed(1, 4, "mov", &["r10", "rbx"]),
            addressed(2, 8, "jb", &["0x10"]),
            addressed(3, 12, "ret", &[]),
        ];
        let cfg = crate::tools::cfg::build(&steps, "x86");
        let result = reaching_flag_definition_in_cfg(&steps, &cfg, 2, "x86");
        let ReachingDefinition::Unique(definition) = result else {
            panic!("expected the compare, got {result:?}");
        };
        assert_eq!(definition.index, 0);
        assert_eq!(definition.mnemonic, "cmp");
        assert_eq!(definition.operands_at_comparison, ["r10", "rdi"]);
        assert_eq!(
            definition.operand_versions,
            [0, 0],
            "r10/rdi at the comparison are their entry versions"
        );
        // At the branch, `r10` is the value written by the intervening `mov`, a
        // different definition from the compare-time entry value.
        let mut visiting = BTreeSet::new();
        let branch_value = reaching_value_definition(
            &steps,
            &cfg,
            cfg.block_of_step(2),
            2,
            "r10",
            "x86",
            &mut visiting,
        );
        assert_eq!(
            single_version(&branch_value),
            Some(2),
            "the mov at index 1 is version 2"
        );
        assert_ne!(
            definition.operand_versions[0],
            single_version(&branch_value).expect("a branch-time value")
        );
    }

    #[test]
    fn a_diamond_with_one_reaching_value_is_unique_and_merge_equal() {
        // (a) Both arms carry `r10` from the same pre-diamond `mov` to the join.
        // The join is an explicit Merge whose incoming definitions agree.
        let steps = vec![
            addressed(0, 0, "mov", &["r10", "rbx"]),
            addressed(1, 4, "test", &["rdi", "rdi"]),
            addressed(2, 8, "je", &["0x18"]),
            addressed(3, 12, "nop", &[]),
            addressed(4, 16, "jmp", &["0x1c"]),
            addressed(5, 20, "nop", &[]),
            addressed(6, 24, "cmp", &["r10", "rdi"]),
            addressed(7, 28, "jb", &["0x24"]),
            addressed(8, 32, "ret", &[]),
        ];
        let cfg = crate::tools::cfg::build(&steps, "x86");
        let result = reaching_flag_definition_in_cfg(&steps, &cfg, 7, "x86");
        let ReachingDefinition::Unique(definition) = result else {
            panic!("expected a unique definition, got {result:?}");
        };
        assert_eq!(definition.index, 6);
        assert_eq!(definition.mnemonic, "cmp");
        let ValueDefinition::Merge(incoming) = &definition.value_definitions[0] else {
            panic!(
                "expected an explicit merge, got {:?}",
                definition.value_definitions[0]
            );
        };
        assert_eq!(incoming.len(), 2, "one incoming definition per arm");
        let versions: BTreeSet<usize> = incoming
            .iter()
            .map(|edge| single_version(&edge.definition).expect("a single value per arm"))
            .collect();
        assert_eq!(
            versions,
            BTreeSet::from([1]),
            "the pre-diamond mov at index 0"
        );
        assert_eq!(definition.operand_versions[0], 1);
    }

    #[test]
    fn a_diamond_with_different_values_is_path_dependent() {
        // (b) The two arms write `r10` differently.  The value definition is
        // path-dependent and is never guessed from one arm.
        let steps = vec![
            addressed(0, 0, "test", &["rdi", "rdi"]),
            addressed(1, 4, "je", &["0x14"]),
            addressed(2, 8, "mov", &["r10", "rbx"]),
            addressed(3, 12, "jmp", &["0x18"]),
            addressed(4, 16, "mov", &["r10", "rcx"]),
            addressed(5, 20, "cmp", &["r10", "rdi"]),
            addressed(6, 24, "jb", &["0x20"]),
            addressed(7, 28, "ret", &[]),
        ];
        let cfg = crate::tools::cfg::build(&steps, "x86");
        let result = reaching_flag_definition_in_cfg(&steps, &cfg, 6, "x86");
        let ReachingDefinition::PathDependent(paths) = result else {
            panic!("expected a path-dependent value, got {result:?}");
        };
        assert_eq!(paths.len(), 2, "both arms name a path");
        assert!(paths.iter().all(|path| path.definition.index == 5));
        let defined: BTreeSet<usize> = paths
            .iter()
            .map(|path| match &path.definition.value_definitions[0] {
                ValueDefinition::Written { index } => *index,
                other => panic!("expected a written value, got {other:?}"),
            })
            .collect();
        assert_eq!(defined, BTreeSet::from([2, 4]));
    }

    #[test]
    fn a_loop_carried_value_is_loop_safe_and_does_not_diverge() {
        // (c) `mov r10,0; header: cmp r10,rdi; jae exit; add r10,1; jmp header`.
        // `r10` at the header compare is the entry value plus a back-edge
        // contribution.  The back edge is kept as LoopCarried, so the walk
        // terminates and the acyclic value is single-valued.
        let steps = vec![
            addressed(0, 0, "mov", &["r10", "0x0"]),
            addressed(1, 4, "cmp", &["r10", "rdi"]),
            addressed(2, 8, "jae", &["0x18"]),
            addressed(3, 12, "add", &["r10", "0x1"]),
            addressed(4, 16, "jmp", &["0x8"]),
            addressed(5, 20, "ret", &[]),
        ];
        let cfg = crate::tools::cfg::build(&steps, "x86");
        let result = reaching_flag_definition_in_cfg(&steps, &cfg, 2, "x86");
        let ReachingDefinition::Unique(definition) = &result else {
            panic!("expected a loop-safe unique definition, got {result:?}");
        };
        assert_eq!(definition.index, 1);
        assert_eq!(definition.mnemonic, "cmp");
        assert_eq!(definition.operand_versions[0], 1, "the pre-loop mov");
        let ValueDefinition::Merge(incoming) = &definition.value_definitions[0] else {
            panic!(
                "expected the entry/back-edge merge, got {:?}",
                definition.value_definitions[0]
            );
        };
        assert!(
            incoming
                .iter()
                .any(|edge| matches!(edge.definition, ValueDefinition::LoopCarried { .. })),
            "the back edge is represented explicitly: {incoming:?}"
        );
        // A second walk is deterministic and terminates (no recursion blow-up).
        assert_eq!(
            reaching_flag_definition_in_cfg(&steps, &cfg, 2, "x86"),
            result
        );
    }

    #[test]
    fn per_flag_definitions_follow_the_branch_condition() {
        // A `jb` reads only CF, which `inc` leaves alone; a `jne` reads ZF,
        // which `inc` writes.  The CFG walk names the compare for `jb` and the
        // `inc` for `jne`.
        let with = |branch: &str| {
            let steps = vec![
                addressed(0, 0, "cmp", &["r10", "rdi"]),
                addressed(1, 4, "inc", &["r10"]),
                addressed(2, 8, branch, &["0x4"]),
            ];
            let cfg = crate::tools::cfg::build(&steps, "x86");
            let definitions = reaching_flag_definitions(&steps, &cfg, 2, "x86")
                .expect("a known conditional branch");
            definitions
                .flags
                .iter()
                .map(|flag| (flag.flag, flag.indices.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(with("jb"), vec![(FlagId::Cf, vec![0])]);
        assert_eq!(with("jne"), vec![(FlagId::Zf, vec![1])]);
    }

    #[test]
    fn the_typed_effect_names_flags_memory_and_register() {
        let load =
            effect(&step("mov", &["rax", "qword ptr [rsi]"]), "x86").expect("mov is modelled");
        assert!(load.reads_memory && !load.writes_memory);
        assert!(load.writes_register && !load.writes_flags && !load.reads_flags);

        let store =
            effect(&step("mov", &["qword ptr [rsi]", "rax"]), "x86").expect("mov is modelled");
        assert!(store.writes_memory && !store.writes_register);

        let cmov = effect(&step("cmovne", &["rax", "rbx"]), "x86").expect("cmov is modelled");
        assert!(cmov.reads_flags && !cmov.writes_flags && cmov.writes_register);

        let push = effect(&step("push", &["rbx"]), "x86").expect("push is modelled");
        assert!(push.writes_memory && !push.writes_register);

        let pop = effect(&step("pop", &["rbx"]), "x86").expect("pop is modelled");
        assert!(pop.reads_memory && pop.writes_register);

        let nop = effect(&step("nop", &[]), "x86").expect("nop is modelled");
        assert_eq!(nop, InstructionEffect::default());

        assert!(effect(&step("cmp", &["r10", "rdi"]), "x86").is_none());
        assert!(effect(&step("mov", &["x0", "x1"]), "arm").is_none());
    }
}
