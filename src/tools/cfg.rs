//! A control-flow graph over a decoded instruction slice.
//!
//! The graph is built from the same [`Step`] records the structural classifier
//! receives. It reads no instruction name from a problem statement, no ELF
//! path, ordinals or branch order, and no environment value: leaders, basic
//! blocks, edges, back edges, loop headers and loop bodies are derived from the
//! decoded branch structure alone.
//!
//! A **back edge** here is an address-backward branch that lies on a cycle
//! (`reach(target) ∋ source`). This is strictly stronger than "a branch to a
//! lower address", and it is what separates a loop latch from a branch *into* a
//! loop from a different arm. The x86 subtraction slice jumps back to its
//! shared fill loop from the second arm, but the fill loop cannot reach that
//! second arm, so the edge is an entry into the loop, not a back edge. The fill
//! region is therefore represented once, with several incoming edges.
//!
//! A loop body is the union, over its latches, of the blocks that are both
//! reachable from the header and can reach the latch: the blocks on a cycle
//! through the back edge. This keeps nested loops separate (the inner body is a
//! strict subset of the outer) and ignores an external entry that reaches the
//! loop's test but not its header.

use crate::tools::derive::Step;
use std::collections::{BTreeMap, BTreeSet};

/// How control leaves a basic block, or, once classified, how an edge relates
/// to the loop structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// The block's non-branch terminator falls through to the next block.
    Fallthrough,
    /// A taken branch that is not part of a cycle and does not enter a loop.
    Branch,
    /// An address-backward branch that lies on a cycle: a loop latch.
    BackEdge,
    /// A branch into a loop region from outside it (a shared tail's second
    /// contract, or a forward skip into a loop test).
    LoopEntry,
}

/// One directed edge between basic blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub kind: EdgeKind,
}

/// A maximal run of steps with a single entry and a single terminator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// First step index, inclusive.
    pub start: usize,
    /// One past the last step index, exclusive.
    pub end: usize,
    pub succs: Vec<usize>,
    pub preds: Vec<usize>,
}

impl Block {
    pub fn len(&self) -> usize {
        self.end - self.start
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

/// A recovered loop: one header, its latches, the blocks on its cycles, and
/// the edges that leave and enter the region.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loop {
    /// Block id of the header (the target of every back edge of this loop).
    pub header: usize,
    /// Block ids of the latches (the sources of the back edges).
    pub latches: Vec<usize>,
    /// Every block on a cycle through one of the latches, plus the header.
    pub body: BTreeSet<usize>,
    /// Edges from the body to outside it.
    pub exits: Vec<Edge>,
    /// Edges from outside the body into it. A shared tail has several.
    pub entries: Vec<Edge>,
}

/// A basic-block control-flow graph with loops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cfg {
    pub blocks: Vec<Block>,
    pub entry: usize,
    pub edges: Vec<Edge>,
    pub loops: Vec<Loop>,
    block_of_step: Vec<usize>,
}

impl Cfg {
    /// The block that contains `step`.
    pub fn block_of_step(&self, step: usize) -> usize {
        self.block_of_step[step]
    }

    /// The loop whose header is `step`, if `step` is a loop header.
    pub fn loop_at_step(&self, step: usize) -> Option<&Loop> {
        self.loops
            .iter()
            .find(|l| self.blocks[l.header].start == step)
    }

    /// Blocks with more than one distinct predecessor: a join (shared tail) is
    /// represented once, not once per incoming path.
    pub fn shared_tails(&self) -> Vec<usize> {
        (0..self.blocks.len())
            .filter(|&b| self.blocks[b].preds.len() > 1)
            .collect()
    }

    /// Whether every path from `root` to `block` that stays inside `region`
    /// passes through `dominator`.
    ///
    /// This is the "on every path" predicate a loop-domain certificate needs:
    /// an induction update is a per-pass transition only if it dominates the
    /// latch of the cycle. The walk is restricted to `region`, so an entry edge
    /// from outside the loop cannot manufacture a path that bypasses the update.
    /// `root`, `dominator` and `block` must belong to `region`; a `block` not
    /// reachable from `root` inside the region returns `false`.
    pub fn dominates_in(
        &self,
        region: &BTreeSet<usize>,
        root: usize,
        dominator: usize,
        block: usize,
    ) -> bool {
        if !region.contains(&root) || !region.contains(&block) {
            return false;
        }
        // Forward reachability from `root`, restricted to `region`.
        let mut reach = BTreeSet::new();
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            if region.contains(&node) && reach.insert(node) {
                stack.extend(self.blocks[node].succs.iter().copied());
            }
        }
        if !reach.contains(&block) {
            return false;
        }
        // Iterative dominator sets over the region.
        let mut dom: Vec<Option<BTreeSet<usize>>> = vec![None; self.blocks.len()];
        dom[root] = Some(BTreeSet::from([root]));
        let mut changed = true;
        while changed {
            changed = false;
            for &node in &reach {
                if node == root {
                    continue;
                }
                let preds: Vec<usize> = self.blocks[node]
                    .preds
                    .iter()
                    .copied()
                    .filter(|pred| reach.contains(pred))
                    .collect();
                let mut next: Option<BTreeSet<usize>> = None;
                for pred in preds {
                    let pred_dom = dom[pred].clone().unwrap_or_else(|| reach.clone());
                    next = Some(match next {
                        None => pred_dom,
                        Some(current) => current.intersection(&pred_dom).copied().collect(),
                    });
                }
                let mut next = next.unwrap_or_else(|| reach.clone());
                next.insert(node);
                if dom[node].as_ref() != Some(&next) {
                    dom[node] = Some(next);
                    changed = true;
                }
            }
        }
        dom[block]
            .as_ref()
            .map(|set| set.contains(&dominator))
            .unwrap_or(false)
    }

    /// Every address-backward branch as `(tail_step, head_step)`, in increasing
    /// address order. This includes both real loop latches and a branch into a
    /// loop header from another arm; callers that need only cycles use
    /// [`Cfg::loops`].
    pub fn backward_branches(&self, steps: &[Step]) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = self
            .edges
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    EdgeKind::Branch | EdgeKind::BackEdge | EdgeKind::LoopEntry
                )
            })
            .filter(|e| {
                steps[self.blocks[e.from].end - 1].address > steps[self.blocks[e.to].start].address
            })
            .map(|e| (self.blocks[e.from].end - 1, self.blocks[e.to].start))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Build the control-flow graph of `steps` for `arch` (`"arm"` or `"x86"`).
pub fn build(steps: &[Step], arch: &str) -> Cfg {
    if steps.is_empty() {
        return Cfg {
            blocks: Vec::new(),
            entry: 0,
            edges: Vec::new(),
            loops: Vec::new(),
            block_of_step: Vec::new(),
        };
    }
    // Leaders: the entry, every branch target, and the instruction after every
    // branch or return.
    let mut leaders = BTreeSet::new();
    leaders.insert(0usize);
    for (i, step) in steps.iter().enumerate() {
        if is_branch(&step.mnemonic) {
            if let Some(target) = resolve_target(steps, arch, step) {
                leaders.insert(target);
            }
            if i + 1 < steps.len() {
                leaders.insert(i + 1);
            }
        } else if is_ret(&step.mnemonic) && i + 1 < steps.len() {
            leaders.insert(i + 1);
        }
    }
    let leader_list: Vec<usize> = leaders.into_iter().collect();
    let mut block_of_step = vec![0usize; steps.len()];
    let mut blocks: Vec<Block> = Vec::with_capacity(leader_list.len());
    for (id, &start) in leader_list.iter().enumerate() {
        let end = leader_list.get(id + 1).copied().unwrap_or(steps.len());
        for slot in block_of_step.iter_mut().take(end).skip(start) {
            *slot = id;
        }
        blocks.push(Block {
            start,
            end,
            succs: Vec::new(),
            preds: Vec::new(),
        });
    }
    // Raw edges from each block's terminator.
    let mut kinds: BTreeMap<(usize, usize), EdgeKind> = BTreeMap::new();
    for (id, block) in blocks.iter().enumerate() {
        let term = &steps[block.end - 1];
        let fallthrough = block_of_step.get(block.end).copied();
        if is_ret(&term.mnemonic) {
            continue;
        }
        if is_branch(&term.mnemonic) {
            if let Some(target) = resolve_target(steps, arch, term) {
                insert_edge(&mut kinds, id, block_of_step[target], EdgeKind::Branch);
            }
            if !is_unconditional(&term.mnemonic) {
                if let Some(next) = fallthrough {
                    insert_edge(&mut kinds, id, next, EdgeKind::Fallthrough);
                }
            }
        } else if let Some(next) = fallthrough {
            insert_edge(&mut kinds, id, next, EdgeKind::Fallthrough);
        }
    }
    let mut edges: Vec<Edge> = kinds
        .into_iter()
        .map(|((from, to), kind)| Edge { from, to, kind })
        .collect();
    for edge in &edges {
        blocks[edge.from].succs.push(edge.to);
        blocks[edge.to].preds.push(edge.from);
    }
    for block in &mut blocks {
        block.succs.sort_unstable();
        block.succs.dedup();
        block.preds.sort_unstable();
        block.preds.dedup();
    }
    let forward = reachable(&blocks, false);
    // A back edge is address-backward *and* on a cycle. A branch into a loop
    // header from an arm the header cannot reach is not a latch.
    for edge in &mut edges {
        if edge.kind == EdgeKind::Branch
            && steps[blocks[edge.from].end - 1].address > steps[blocks[edge.to].start].address
            && forward[edge.to].contains(&edge.from)
        {
            edge.kind = EdgeKind::BackEdge;
        }
    }
    let headers: BTreeSet<usize> = edges
        .iter()
        .filter(|e| e.kind == EdgeKind::BackEdge)
        .map(|e| e.to)
        .collect();
    for edge in &mut edges {
        if edge.kind == EdgeKind::Branch
            && headers.contains(&edge.to)
            && !forward[edge.to].contains(&edge.from)
        {
            edge.kind = EdgeKind::LoopEntry;
        }
    }
    // Group latches by header and take the union of the cycles through them.
    let mut latches: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for edge in &edges {
        if edge.kind == EdgeKind::BackEdge {
            latches.entry(edge.to).or_default().push(edge.from);
        }
    }
    let mut loops = Vec::with_capacity(latches.len());
    for (header, mut latch_list) in latches {
        latch_list.sort_unstable();
        latch_list.dedup();
        let mut body = BTreeSet::new();
        body.insert(header);
        for &latch in &latch_list {
            body.extend(cycle_body(&blocks, &forward, header, latch));
        }
        let entries = edges
            .iter()
            .filter(|e| body.contains(&e.to) && !body.contains(&e.from))
            .cloned()
            .collect();
        let exits = edges
            .iter()
            .filter(|e| body.contains(&e.from) && !body.contains(&e.to))
            .cloned()
            .collect();
        loops.push(Loop {
            header,
            latches: latch_list,
            body,
            exits,
            entries,
        });
    }
    Cfg {
        blocks,
        entry: 0,
        edges,
        loops,
        block_of_step,
    }
}

/// The blocks on a cycle through `header` and `latch`: every block that can
/// reach the latch without passing through the header, restricted to the
/// header's reachable set (so an external entry that reaches the latch but not
/// the header is not absorbed into the region).  A self-loop's latch is the
/// header itself and its cycle body is just the header block.
fn cycle_body(
    blocks: &[Block],
    forward: &[BTreeSet<usize>],
    header: usize,
    latch: usize,
) -> BTreeSet<usize> {
    let mut body = BTreeSet::new();
    let mut stack = vec![latch];
    while let Some(block) = stack.pop() {
        if block == header {
            continue;
        }
        if body.insert(block) {
            stack.extend(blocks[block].preds.iter().copied());
        }
    }
    body.retain(|b| forward[header].contains(b));
    body
}

fn insert_edge(
    kinds: &mut BTreeMap<(usize, usize), EdgeKind>,
    from: usize,
    to: usize,
    kind: EdgeKind,
) {
    match kinds.get_mut(&(from, to)) {
        Some(existing) => {
            if kind == EdgeKind::Branch {
                *existing = EdgeKind::Branch;
            }
        }
        None => {
            kinds.insert((from, to), kind);
        }
    }
}

/// Transitive reachability from every block (forward, over successors) or to
/// every block (backward, over predecessors). Each set contains its origin.
fn reachable(blocks: &[Block], reverse: bool) -> Vec<BTreeSet<usize>> {
    (0..blocks.len())
        .map(|start| {
            let mut seen = BTreeSet::new();
            let mut stack = vec![start];
            while let Some(block) = stack.pop() {
                if seen.insert(block) {
                    let next = if reverse {
                        &blocks[block].preds
                    } else {
                        &blocks[block].succs
                    };
                    stack.extend(next.iter().copied());
                }
            }
            seen
        })
        .collect()
}

fn is_ret(mnemonic: &str) -> bool {
    matches!(mnemonic, "ret" | "retq")
}

fn is_branch(mnemonic: &str) -> bool {
    mnemonic == "b"
        || mnemonic.starts_with("b.")
        || matches!(mnemonic, "cbz" | "cbnz" | "tbz" | "tbnz")
        || mnemonic.starts_with('j')
        || mnemonic == "loop"
}

fn is_unconditional(mnemonic: &str) -> bool {
    matches!(mnemonic, "b" | "jmp")
}

/// The step index a branch names, with the x86 disassembler's pre-trim target
/// folded onto its rebased addresses.
fn resolve_target(steps: &[Step], arch: &str, step: &Step) -> Option<usize> {
    let raw = step.operands.last().and_then(|o| parse_target(o))?;
    let target = if arch == "x86" {
        raw - crate::tools::disasm::X86_TRIM_BYTES
    } else {
        raw
    };
    steps.iter().position(|s| s.address == target)
}

/// Parse a branch target operand. objdump prints ARM targets with a `0x`
/// prefix and x86 targets as bare hex; both are hex, and the `<label>` suffix
/// is discarded.
fn parse_target(operand: &str) -> Option<i64> {
    let head = operand.split_whitespace().next()?.trim();
    let body = head.strip_prefix("0x").unwrap_or(head);
    i64::from_str_radix(body, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(rows: &[(i64, &str, &str)]) -> Vec<Step> {
        rows.iter()
            .enumerate()
            .map(|(i, (address, mnemonic, operands))| Step {
                index: i + 1,
                mnemonic: (*mnemonic).to_string(),
                operands: operands.split_whitespace().map(|o| o.to_string()).collect(),
                raw: String::new(),
                address: *address,
            })
            .collect()
    }

    #[test]
    fn a_straight_line_slice_is_one_block() {
        let s = steps(&[
            (0x0, "ldr", "x9 [x1]"),
            (0x4, "add", "x10 x10 #0x1"),
            (0x8, "str", "x9 [x2]"),
            (0xc, "ret", ""),
        ]);
        let cfg = build(&s, "arm");
        assert_eq!(cfg.blocks.len(), 1);
        assert!(cfg.edges.is_empty(), "a return has no successor");
        assert!(cfg.loops.is_empty());
    }

    #[test]
    fn a_single_loop_has_one_latch_and_an_exit() {
        let s = steps(&[
            (0x0, "mov", "x0 xzr"),
            (0x4, "ldr", "x9 [x1,x10,lsl#3]"),
            (0x8, "add", "x10 x10 #0x1"),
            (0xc, "cmp", "x10 x2"),
            (0x10, "b.lo", "0x4"),
            (0x14, "ret", ""),
        ]);
        let cfg = build(&s, "arm");
        assert_eq!(cfg.loops.len(), 1);
        let lp = &cfg.loops[0];
        assert_eq!(s[cfg.blocks[lp.header].start].address, 0x4);
        assert_eq!(lp.latches.len(), 1);
        let back = cfg
            .edges
            .iter()
            .find(|e| e.kind == EdgeKind::BackEdge)
            .expect("back edge");
        assert_eq!(back.to, lp.header);
        assert_eq!(s[cfg.blocks[back.from].end - 1].address, 0x10);
        // A simple loop is one block: the target is the block's first step and
        // the branch is its last, with no other leader inside.
        assert_eq!(lp.body.len(), 1);
        assert_eq!(lp.latches, vec![lp.header]);
        assert!(lp
            .exits
            .iter()
            .any(|e| s[cfg.blocks[e.to].start].address == 0x14));
        // The preheader enters the loop.
        assert!(lp
            .entries
            .iter()
            .any(|e| s[cfg.blocks[e.from].start].address == 0x0));
    }

    #[test]
    fn a_shared_tail_is_one_region_with_two_entries() {
        // The shape of x86 subtraction: the x arm falls into the fill loop at
        // 0x14; the y arm (0x20..0x2c) jumps *back* to the same header. The
        // fill loop jumps past the y arm on exit, so the header cannot reach
        // the y-arm branch: that edge is an entry, not a latch.
        let s = steps(&[
            (0x0, "cmp", "rdi rsi"),
            (0x4, "jne", "0x20"),
            (0x8, "mov", "rax [rcx]"),
            (0xc, "dec", "rdi"),
            (0x10, "jne", "0x8"),
            (0x14, "mov", "[rsi] rax"),
            (0x18, "jne", "0x14"),
            (0x1c, "jmp", "0x30"),
            (0x20, "mov", "rax [rdx]"),
            (0x24, "dec", "rsi"),
            (0x28, "jne", "0x20"),
            (0x2c, "jmp", "0x14"),
            (0x30, "ret", ""),
        ]);
        let cfg = build(&s, "arm");
        let fill = cfg.loop_at_step(5).expect("shared fill loop");
        assert_eq!(s[cfg.blocks[fill.header].start].address, 0x14);
        // One region, one latch, one back edge.
        assert_eq!(fill.latches.len(), 1);
        assert_eq!(
            cfg.edges
                .iter()
                .filter(|e| e.kind == EdgeKind::BackEdge && e.to == fill.header)
                .count(),
            1
        );
        // Two incoming contracts: the x-arm fallthrough and the y-arm branch.
        assert_eq!(fill.entries.len(), 2, "entries: {:?}", fill.entries);
        assert_eq!(
            fill.entries
                .iter()
                .filter(|e| e.kind == EdgeKind::LoopEntry)
                .count(),
            1,
            "the y-arm jump is the shared entry contract"
        );
        assert!(fill.body.len() == 1);
        // The header is a join represented once, with three distinct preds
        // (itself, the x-arm fallthrough and the y-arm entry).
        let header = fill.header;
        assert!(cfg.shared_tails().contains(&header));
        assert_eq!(cfg.blocks[header].preds.len(), 3);
        // The x and y arms are their own loops, not part of the fill body.
        assert_eq!(cfg.loops.len(), 3);
        let y_arm = s.iter().position(|st| st.address == 0x20).unwrap();
        assert!(!fill.body.contains(&cfg.block_of_step(y_arm)));
    }

    #[test]
    fn nested_loops_stay_separate_regions() {
        let s = steps(&[
            (0x0, "mov", "x6 xzr"),
            (0x4, "ldr", "x9 [x1,x10,lsl#3]"),
            (0x8, "adds", "x6 x6 x9"),
            (0xc, "add", "x11 x10 #0x1"),
            (0x10, "cmp", "x11 x2"),
            (0x14, "b.lo", "0x18"),
            (0x18, "ldr", "x12 [x3,x13,lsl#3]"),
            (0x1c, "sub", "x13 x13 #0x1"),
            (0x20, "cbnz", "x13 0x18"),
            (0x24, "add", "x10 x10 #0x1"),
            (0x28, "cmp", "x10 x0"),
            (0x2c, "b.lo", "0x4"),
            (0x30, "ret", ""),
        ]);
        let cfg = build(&s, "arm");
        assert_eq!(cfg.loops.len(), 2);
        let outer_step = s.iter().position(|st| st.address == 0x4).unwrap();
        let inner_step = s.iter().position(|st| st.address == 0x18).unwrap();
        let outer = cfg.loop_at_step(outer_step).expect("outer loop");
        let inner = cfg.loop_at_step(inner_step).expect("inner loop");
        assert!(
            inner.body.is_subset(&outer.body),
            "inner={:?} outer={:?}",
            inner.body,
            outer.body
        );
        assert!(
            inner.body.len() < outer.body.len(),
            "inner={:?} outer={:?}",
            inner.body,
            outer.body
        );
        // The outer body is not the SCC of everything: it excludes the exit.
        let exit = s.iter().position(|st| st.address == 0x30).unwrap();
        assert!(!outer.body.contains(&cfg.block_of_step(exit)));
    }

    #[test]
    fn a_conditional_branch_ends_its_block() {
        let s = steps(&[
            (0x0, "cmp", "x0 x1"),
            (0x4, "b.eq", "0x10"),
            (0x8, "mov", "x2 x3"),
            (0xc, "ret", ""),
            (0x10, "mov", "x2 x4"),
            (0x14, "ret", ""),
        ]);
        let cfg = build(&s, "arm");
        // 0x0..0x8 (cmp, b.eq), 0x8..0x10 (mov, ret), 0x10..0x18.
        assert_eq!(cfg.blocks.len(), 3);
        assert_eq!(s[cfg.blocks[0].start].address, 0x0);
        assert_eq!(s[cfg.blocks[0].end].address, 0x8);
        assert!(cfg.blocks[0].succs.contains(&2));
        assert!(cfg.blocks[0].succs.contains(&1));
    }

    #[test]
    fn an_x86_branch_target_is_resolved_after_the_trim() {
        // The disassembler rebases addresses by four bytes but leaves branch
        // operands pre-trim: `jne 0x8` targets the rebased step at 0x4.
        let s = steps(&[
            (0x0, "nop", ""),
            (0x4, "dec", "rdi"),
            (0x8, "jne", "0x8"),
            (0xc, "ret", ""),
        ]);
        let cfg = build(&s, "x86");
        let back = cfg
            .edges
            .iter()
            .find(|e| e.kind == EdgeKind::BackEdge)
            .expect("trimmed back edge");
        assert_eq!(s[cfg.blocks[back.to].start].address, 0x4);
    }
}
