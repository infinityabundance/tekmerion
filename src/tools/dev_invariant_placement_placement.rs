//! Native Rust port of `dev/invariant_placement/placement.py` (T11.131.7e).
//!
//! Residual-directed invariant placement prototype over a tiny abstract CFG.
//! Development-only symbolic-affine model; no proof checking, no kernel.

use std::collections::{BTreeMap, BTreeSet};

pub const RADIX: i128 = 1i128 << 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlacementError {
    Placement(String),
    UnknownInstruction(String),
    SelectionRefused(String),
    CutUnreachable(String),
}

impl std::fmt::Display for PlacementError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlacementError::Placement(msg)
            | PlacementError::UnknownInstruction(msg)
            | PlacementError::SelectionRefused(msg)
            | PlacementError::CutUnreachable(msg) => f.write_str(msg),
        }
    }
}

pub fn py_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

fn py_str_repr(text: &str) -> String {
    crate::tools::gov_util::py_repr(text)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Affine {
    pub constant: i128,
    pub terms: Vec<(String, i128)>,
}

impl Affine {
    pub fn new(constant: i128, terms: BTreeMap<String, i128>) -> Self {
        let mut kept: Vec<(String, i128)> =
            terms.into_iter().filter(|(_, coeff)| *coeff != 0).collect();
        kept.sort_by(|a, b| a.0.cmp(&b.0));
        Affine {
            constant,
            terms: kept,
        }
    }

    pub fn constant(value: i128) -> Self {
        Affine {
            constant: value,
            terms: Vec::new(),
        }
    }

    pub fn symbol(name: &str, coeff: i128) -> Self {
        if coeff == 0 {
            return Self::constant(0);
        }
        Affine {
            constant: 0,
            terms: vec![(name.to_string(), coeff)],
        }
    }

    pub fn add(&self, other: &Affine) -> Affine {
        let mut acc: BTreeMap<String, i128> = BTreeMap::new();
        for (name, coeff) in &self.terms {
            *acc.entry(name.clone()).or_insert(0) += *coeff;
        }
        for (name, coeff) in &other.terms {
            *acc.entry(name.clone()).or_insert(0) += *coeff;
        }
        Affine::new(self.constant + other.constant, acc)
    }

    pub fn neg(&self) -> Affine {
        let acc: BTreeMap<String, i128> = self
            .terms
            .iter()
            .map(|(name, coeff)| (name.clone(), -*coeff))
            .collect();
        Affine::new(-self.constant, acc)
    }

    pub fn sub(&self, other: &Affine) -> Affine {
        self.add(&other.neg())
    }

    pub fn scale(&self, factor: i128) -> Affine {
        let acc: BTreeMap<String, i128> = self
            .terms
            .iter()
            .map(|(name, coeff)| (name.clone(), *coeff * factor))
            .collect();
        Affine::new(self.constant * factor, acc)
    }

    pub fn is_zero(&self) -> bool {
        self.constant == 0 && self.terms.is_empty()
    }

    pub fn num_monomials(&self) -> usize {
        self.terms.len() + if self.constant != 0 { 1 } else { 0 }
    }

    pub fn format(&self) -> String {
        let mut out = if self.constant != 0 {
            self.constant.to_string()
        } else {
            String::new()
        };
        for (name, coeff) in &self.terms {
            let magnitude = coeff.abs();
            let body = if magnitude == 1 {
                name.clone()
            } else {
                format!("{magnitude}*{name}")
            };
            if out.is_empty() {
                out = format!("{}{}", if *coeff > 0 { "" } else { "-" }, body);
            } else {
                out.push_str(if *coeff > 0 { " + " } else { " - " });
                out.push_str(&body);
            }
        }
        if out.is_empty() {
            "0".to_string()
        } else {
            out
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    Reg(String),
    Imm(i128),
}

impl Operand {
    pub fn reg(name: &str) -> Operand {
        Operand::Reg(name.to_string())
    }

    pub fn imm(value: i128) -> Operand {
        Operand::Imm(value)
    }

    fn py_repr(&self) -> String {
        match self {
            Operand::Reg(name) => py_str_repr(name),
            Operand::Imm(value) => value.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instr {
    pub op: String,
    pub args: Vec<Operand>,
    pub target: Option<String>,
    pub text: String,
}

impl Instr {
    pub fn new(op: &str, args: Vec<Operand>, target: Option<&str>, text: Option<&str>) -> Instr {
        let rendered = match text {
            Some(text) => text.to_string(),
            None => {
                let joined = args
                    .iter()
                    .map(|arg| match arg {
                        Operand::Reg(name) => name.clone(),
                        Operand::Imm(value) => value.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let mut text = format!("{} {}", op, joined).trim().to_string();
                if let Some(target) = target {
                    text = format!("{} {}", text, target);
                }
                text
            }
        };
        Instr {
            op: op.to_string(),
            args,
            target: target.map(str::to_string),
            text: rendered,
        }
    }

    fn py_repr(&self) -> String {
        let args = self.args.iter().map(Operand::py_repr).collect::<Vec<_>>();
        let args_repr = if args.len() == 1 {
            format!("({},)", args[0])
        } else {
            format!("({})", args.join(", "))
        };
        let target = match &self.target {
            Some(t) => py_str_repr(t),
            None => "None".into(),
        };
        format!(
            "Instr(op={}, args={}, target={}, text={})",
            py_str_repr(&self.op),
            args_repr,
            target,
            py_str_repr(&self.text)
        )
    }
}

pub fn i_instr(op: &str, args: &[Operand], target: Option<&str>, text: Option<&str>) -> Instr {
    Instr::new(op, args.to_vec(), target, text)
}

pub fn i(op: &str, args: &[Operand]) -> Instr {
    Instr::new(op, args.to_vec(), None, None)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub uid: usize,
    pub block: String,
    pub index: usize,
    pub instr: Option<Instr>,
    pub succ: Vec<usize>,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub blocks: Vec<(String, Vec<Instr>)>,
    pub seeds: BTreeMap<String, String>,
    pub carry_seed: String,
    pub nodes: BTreeMap<usize, Node>,
    pub order: Vec<usize>,
    pub end_uid: usize,
    pub entry_uid: usize,
    pub exit_uid: usize,
}

fn py_tuple_repr(args: &[Operand]) -> String {
    let items: Vec<String> = args.iter().map(Operand::py_repr).collect();
    if items.len() == 1 {
        format!("({},)", items[0])
    } else {
        format!("({})", items.join(", "))
    }
}

impl Program {
    pub fn new(
        blocks: Vec<(String, Vec<Instr>)>,
        entry_block: &str,
        seeds: BTreeMap<String, String>,
        carry_seed: &str,
    ) -> Result<Program, PlacementError> {
        let blocks: Vec<(String, Vec<Instr>)> = blocks
            .into_iter()
            .map(|(name, instrs)| (name, instrs))
            .collect();
        let mut nodes: BTreeMap<usize, Node> = BTreeMap::new();
        let mut order: Vec<usize> = Vec::new();
        let mut block_first: BTreeMap<String, usize> = BTreeMap::new();
        let mut block_nodes: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut uid = 0usize;
        for (name, instrs) in &blocks {
            block_first.insert(name.clone(), uid);
            let mut ns: Vec<usize> = Vec::new();
            for (index, ins) in instrs.iter().enumerate() {
                let label = format!("{}[{}] {}", name, index, ins.text);
                nodes.insert(
                    uid,
                    Node {
                        uid,
                        block: name.clone(),
                        index,
                        instr: Some(ins.clone()),
                        succ: Vec::new(),
                        label,
                    },
                );
                order.push(uid);
                ns.push(uid);
                uid += 1;
            }
            block_nodes.insert(name.clone(), ns);
        }
        let end_uid = uid;
        nodes.insert(
            end_uid,
            Node {
                uid: end_uid,
                block: "<end>".to_string(),
                index: 0,
                instr: None,
                succ: Vec::new(),
                label: "END".to_string(),
            },
        );
        order.push(end_uid);

        let mut next_block: BTreeMap<String, Option<String>> = BTreeMap::new();
        for (idx, (name, _)) in blocks.iter().enumerate() {
            next_block.insert(
                name.clone(),
                if idx + 1 < blocks.len() {
                    Some(blocks[idx + 1].0.clone())
                } else {
                    None
                },
            );
        }

        let require_target =
            |ins: &Instr, known: &BTreeMap<String, usize>| -> Result<String, PlacementError> {
                let Some(target) = &ins.target else {
                    return Err(PlacementError::Placement(format!(
                        "branch {} has no target",
                        ins.py_repr()
                    )));
                };
                if !known.contains_key(target) {
                    return Err(PlacementError::Placement(format!(
                        "branch target {} is not a block",
                        py_str_repr(target)
                    )));
                }
                Ok(target.clone())
            };

        for (name, _) in &blocks {
            let ns = block_nodes.get(name).cloned().unwrap_or_default();
            for (index, node_uid) in ns.iter().enumerate() {
                let ins = nodes
                    .get(node_uid)
                    .and_then(|node| node.instr.clone())
                    .expect("instr present");
                let mut succ: Vec<usize> = Vec::new();
                if ins.op == "halt" {
                    succ.push(end_uid);
                } else if ins.op == "jmp" {
                    let target = require_target(&ins, &block_first)?;
                    succ.push(block_first[&target]);
                } else if ins.op == "jb" {
                    let target = require_target(&ins, &block_first)?;
                    succ.push(block_first[&target]);
                    let fallthrough = if index + 1 < ns.len() {
                        ns[index + 1]
                    } else if let Some(next) = next_block.get(name).and_then(|n| n.clone()) {
                        block_first[&next]
                    } else {
                        end_uid
                    };
                    if !succ.contains(&fallthrough) {
                        succ.push(fallthrough);
                    }
                } else if index + 1 < ns.len() {
                    succ.push(ns[index + 1]);
                } else if let Some(next) = next_block.get(name).and_then(|n| n.clone()) {
                    succ.push(block_first[&next]);
                } else {
                    succ.push(end_uid);
                }
                if let Some(node) = nodes.get_mut(node_uid) {
                    node.succ = succ;
                }
            }
        }

        let entry_uid = match block_first.get(entry_block) {
            Some(uid) => *uid,
            None => {
                return Err(PlacementError::Placement(format!(
                    "unknown entry block {}",
                    py_str_repr(entry_block)
                )))
            }
        };
        let mut exit_uid = end_uid;
        for node_uid in &order {
            if let Some(ins) = nodes.get(node_uid).and_then(|n| n.instr.as_ref()) {
                if ins.op == "halt" {
                    exit_uid = *node_uid;
                    break;
                }
            }
        }
        Ok(Program {
            blocks,
            seeds,
            carry_seed: carry_seed.to_string(),
            nodes,
            order,
            end_uid,
            entry_uid,
            exit_uid,
        })
    }

    pub fn instr(&self, uid: usize) -> Option<&Instr> {
        self.nodes.get(&uid).and_then(|node| node.instr.as_ref())
    }

    pub fn succ(&self, uid: usize) -> &[usize] {
        self.nodes
            .get(&uid)
            .map(|node| node.succ.as_slice())
            .unwrap_or(&[])
    }

    pub fn label(&self, uid: usize) -> &str {
        self.nodes
            .get(&uid)
            .map(|node| node.label.as_str())
            .unwrap_or("")
    }

    pub fn points(&self) -> Vec<usize> {
        self.order.clone()
    }

    pub fn find(&self, op: &str, args: &[Operand]) -> Result<usize, PlacementError> {
        for node_uid in &self.order {
            if let Some(ins) = self.instr(*node_uid) {
                if ins.op == op && ins.args.as_slice() == args {
                    return Ok(*node_uid);
                }
            }
        }
        Err(PlacementError::Placement(format!(
            "no instruction {} {}",
            op,
            py_tuple_repr(args)
        )))
    }

    pub fn reachable(&self, start: usize, target: usize, avoid: Option<usize>) -> bool {
        if Some(start) == avoid {
            return start == target;
        }
        if Some(target) == avoid {
            return false;
        }
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        seen.insert(start);
        let mut stack = vec![start];
        while let Some(current) = stack.pop() {
            if current == target {
                return true;
            }
            for nxt in self.succ(current) {
                if Some(*nxt) == avoid || seen.contains(nxt) {
                    continue;
                }
                seen.insert(*nxt);
                stack.push(*nxt);
            }
        }
        false
    }

    pub fn intercepts_all(&self, cut: usize, entry: usize, exit_uid: usize) -> bool {
        if !self.reachable(entry, cut, None) {
            return false;
        }
        if !self.reachable(cut, exit_uid, None) {
            return false;
        }
        if self.reachable(entry, exit_uid, Some(cut)) {
            return false;
        }
        true
    }

    pub fn forward_path(&self, origin: usize, target: usize) -> Option<Vec<usize>> {
        fn dfs(
            program: &Program,
            node: usize,
            path: Vec<usize>,
            target: usize,
        ) -> Option<Vec<usize>> {
            if node == target {
                return Some(path);
            }
            if path.len() > program.order.len() + 1 {
                return None;
            }
            for nxt in program.succ(node) {
                if path.contains(nxt) {
                    continue;
                }
                let mut next_path = path.clone();
                next_path.push(*nxt);
                if let Some(found) = dfs(program, *nxt, next_path, target) {
                    return Some(found);
                }
            }
            None
        }
        dfs(self, origin, vec![origin], target)
    }
}

pub const SUPPORTED_OPS: &[&str] = &[
    "mov", "add", "adc", "sub", "sbb", "mul", "cmp", "jb", "jmp", "halt",
];

fn read(regs: &BTreeMap<String, Affine>, src: &Operand) -> Affine {
    match src {
        Operand::Imm(value) => Affine::constant(*value),
        Operand::Reg(name) => regs
            .get(name)
            .cloned()
            .unwrap_or_else(|| Affine::constant(0)),
    }
}

fn step(
    ins: &Instr,
    regs: &mut BTreeMap<String, Affine>,
    carry: &Affine,
    uid: usize,
) -> Result<Affine, PlacementError> {
    let op = ins.op.as_str();
    match op {
        "mov" => {
            if ins.args.len() != 2 {
                return Err(PlacementError::Placement("mov expects two operands".into()));
            }
            let dst = match &ins.args[0] {
                Operand::Reg(name) => name.clone(),
                _ => {
                    return Err(PlacementError::Placement(
                        "mov destination is not a register".into(),
                    ))
                }
            };
            regs.insert(dst, read(regs, &ins.args[1]));
            Ok(carry.clone())
        }
        "add" | "sub" => {
            if ins.args.len() != 2 {
                return Err(PlacementError::Placement(format!(
                    "{op} expects two operands"
                )));
            }
            let dst = match &ins.args[0] {
                Operand::Reg(name) => name.clone(),
                _ => {
                    return Err(PlacementError::Placement(format!(
                        "{op} destination is not a register"
                    )))
                }
            };
            let left = read(regs, &ins.args[0]);
            let right = read(regs, &ins.args[1]);
            let value = if op == "add" {
                left.add(&right)
            } else {
                left.sub(&right)
            };
            regs.insert(dst, value);
            Ok(Affine::symbol(&format!("cf_{uid}"), 1))
        }
        "adc" | "sbb" => {
            if ins.args.len() != 2 {
                return Err(PlacementError::Placement(format!(
                    "{op} expects two operands"
                )));
            }
            let dst = match &ins.args[0] {
                Operand::Reg(name) => name.clone(),
                _ => {
                    return Err(PlacementError::Placement(format!(
                        "{op} destination is not a register"
                    )))
                }
            };
            let left = read(regs, &ins.args[0]);
            let right = read(regs, &ins.args[1]);
            let value = if op == "adc" {
                left.add(&right).add(carry)
            } else {
                left.sub(&right).sub(carry)
            };
            regs.insert(dst, value);
            Ok(Affine::symbol(&format!("cf_{uid}"), 1))
        }
        "mul" => {
            if ins.args.len() != 4 {
                return Err(PlacementError::Placement(
                    "mul expects four operands".into(),
                ));
            }
            let lo = match &ins.args[0] {
                Operand::Reg(name) => name.clone(),
                _ => {
                    return Err(PlacementError::Placement(
                        "mul low destination is not a register".into(),
                    ))
                }
            };
            let hi = match &ins.args[1] {
                Operand::Reg(name) => name.clone(),
                _ => {
                    return Err(PlacementError::Placement(
                        "mul high destination is not a register".into(),
                    ))
                }
            };
            regs.insert(lo, Affine::symbol(&format!("mulLo_{uid}"), 1));
            regs.insert(hi, Affine::symbol(&format!("mulHi_{uid}"), 1));
            Ok(carry.clone())
        }
        "cmp" => Ok(Affine::symbol(&format!("cf_{uid}"), 1)),
        "jb" | "jmp" | "halt" => Ok(carry.clone()),
        _ => Err(PlacementError::UnknownInstruction(format!(
            "unsupported opcode {} at node {} ({}); refusing rather than guessing",
            py_str_repr(op),
            uid,
            ins.text
        ))),
    }
}

pub fn symbolic_state(
    program: &Program,
    cut: usize,
    seeds: Option<&BTreeMap<String, String>>,
) -> Result<(BTreeMap<String, Affine>, Affine), PlacementError> {
    let seed_map = seeds.unwrap_or(&program.seeds);
    let path = match program.forward_path(program.entry_uid, cut) {
        Some(path) => path,
        None => {
            return Err(PlacementError::CutUnreachable(format!(
                "cut {} is not reachable from entry {}",
                cut, program.entry_uid
            )))
        }
    };
    let mut regs: BTreeMap<String, Affine> = seed_map
        .iter()
        .map(|(reg, name)| (reg.clone(), Affine::symbol(name, 1)))
        .collect();
    let mut carry = Affine::symbol(&program.carry_seed, 1);
    for uid in &path[..path.len().saturating_sub(1)] {
        let ins = program
            .instr(*uid)
            .ok_or_else(|| PlacementError::Placement(format!("node {uid} has no instruction")))?;
        carry = step(ins, &mut regs, &carry, *uid)?;
    }
    Ok((regs, carry))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invariant {
    pub name: String,
    pub low_word: String,
    pub high_word: String,
    pub expected_high: String,
    pub radix: i128,
}

impl Invariant {
    pub fn new(name: &str, low_word: &str, high_word: &str, expected_high: &str) -> Self {
        Invariant {
            name: name.to_string(),
            low_word: low_word.to_string(),
            high_word: high_word.to_string(),
            expected_high: expected_high.to_string(),
            radix: RADIX,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Residual {
    pub cut: usize,
    pub label: String,
    pub difference: Affine,
    pub monomials: usize,
    pub contributions_equal: bool,
    pub low: Affine,
    pub high: Affine,
    pub expected: Affine,
}

impl Residual {
    pub fn describe(&self) -> String {
        format!(
            "cut n{} {}: a13b={} | a14b={} | expected(R15)={} | residual={} (monomials={}, contributions_equal={})",
            self.cut,
            self.label,
            self.low.format(),
            self.high.format(),
            self.expected.format(),
            self.difference.format(),
            self.monomials,
            py_bool(self.contributions_equal)
        )
    }
}

pub fn residual(
    program: &Program,
    cut: usize,
    invariant: &Invariant,
) -> Result<Residual, PlacementError> {
    let (regs, _carry) = symbolic_state(program, cut, None)?;
    let low = regs
        .get(&invariant.low_word)
        .cloned()
        .unwrap_or_else(|| Affine::constant(0));
    let high = regs
        .get(&invariant.high_word)
        .cloned()
        .unwrap_or_else(|| Affine::constant(0));
    let expected = regs
        .get(&invariant.expected_high)
        .cloned()
        .unwrap_or_else(|| Affine::constant(0));
    let difference = high.sub(&expected);
    Ok(Residual {
        cut,
        label: program.label(cut).to_string(),
        monomials: difference.num_monomials(),
        contributions_equal: low == high,
        difference,
        low,
        high,
        expected,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementResult {
    pub selected: Residual,
    pub evaluated: Vec<(usize, String, String)>,
    pub program: Program,
    pub invariant: Invariant,
}

pub fn select_cut(
    program: &Program,
    invariant: &Invariant,
    candidates: Option<&[usize]>,
    entry: Option<usize>,
    exit_uid: Option<usize>,
    require_distinct: bool,
) -> Result<PlacementResult, PlacementError> {
    let entry_uid = entry.unwrap_or(program.entry_uid);
    let exit_node = exit_uid.unwrap_or(program.exit_uid);
    let cands: Vec<usize> = match candidates {
        Some(items) => items.to_vec(),
        None => program.points(),
    };
    let mut evaluated: Vec<(usize, String, String)> = Vec::new();
    let mut admissible: Vec<Residual> = Vec::new();
    for cut in cands {
        let label = program.label(cut).to_string();
        if !program.intercepts_all(cut, entry_uid, exit_node) {
            evaluated.push((
                cut,
                label,
                "refused: does not intercept every entry->exit path".to_string(),
            ));
            continue;
        }
        let res = match residual(program, cut, invariant) {
            Ok(res) => res,
            Err(PlacementError::CutUnreachable(message)) => {
                evaluated.push((cut, label, format!("refused: {message}")));
                continue;
            }
            Err(error) => return Err(error),
        };
        if require_distinct && res.contributions_equal {
            evaluated.push((
                cut,
                label,
                "refused: residual proves a13b == a14b (transport premise fails)".to_string(),
            ));
            continue;
        }
        admissible.push(res.clone());
        evaluated.push((
            cut,
            label,
            format!(
                "admissible: monomials={} contributions_equal={}",
                res.monomials,
                py_bool(res.contributions_equal)
            ),
        ));
    }
    if admissible.is_empty() {
        let detail = evaluated
            .iter()
            .map(|(_, label, status)| format!("{label} -> {status}"))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(PlacementError::SelectionRefused(format!(
            "no cut satisfies placement obligations ({detail})"
        )));
    }
    admissible.sort_by(|a, b| (a.monomials, a.cut).cmp(&(b.monomials, b.cut)));
    let chosen = admissible.remove(0);
    Ok(PlacementResult {
        selected: chosen,
        evaluated,
        program: program.clone(),
        invariant: invariant.clone(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obligation {
    pub name: String,
    pub status: String,
    pub detail: String,
}

fn termination_measure(program: &Program) -> Option<(String, i128)> {
    let mut counter: Option<String> = None;
    let mut delta = 0i128;
    for node_uid in &program.order {
        if let Some(ins) = program.instr(*node_uid) {
            if ins.op == "add" && ins.args.len() == 2 {
                if let Operand::Reg(reg) = &ins.args[0] {
                    if let Operand::Imm(amount) = &ins.args[1] {
                        if *amount > 0 {
                            counter = Some(reg.clone());
                            delta = *amount;
                        }
                    }
                }
            }
        }
    }
    let counter = counter?;
    let has_test = program.order.iter().any(|uid| {
        program
            .instr(*uid)
            .map(|ins| ins.op == "cmp" || ins.op == "jb")
            .unwrap_or(false)
    });
    if !has_test {
        return None;
    }
    Some((counter, delta))
}

pub fn check_obligations(
    program: &Program,
    invariant: &Invariant,
    selected_cut: usize,
) -> Result<Vec<Obligation>, PlacementError> {
    let mut results = Vec::new();
    let entry_res = residual(program, program.entry_uid, invariant)?;
    let init_ok = !entry_res.contributions_equal;
    results.push(Obligation {
        name: "initialisation".into(),
        status: if init_ok { "holds" } else { "fails" }.into(),
        detail: format!(
            "at entry n{} {}: a13b={}, a14b={} (distinct={})",
            program.entry_uid,
            program.label(program.entry_uid),
            entry_res.low.format(),
            entry_res.high.format(),
            py_bool(!entry_res.contributions_equal)
        ),
    });
    let sel = residual(program, selected_cut, invariant)?;
    let pres_ok = sel.monomials == 0 && !sel.contributions_equal;
    results.push(Obligation {
        name: "preservation".into(),
        status: if pres_ok { "holds" } else { "fails" }.into(),
        detail: format!(
            "at selected cut n{} {}: residual={}, distinct={}",
            selected_cut,
            program.label(selected_cut),
            sel.difference.format(),
            py_bool(!sel.contributions_equal)
        ),
    });
    let exit_res = residual(program, program.exit_uid, invariant)?;
    let exit_ok = exit_res.monomials == 0 && !exit_res.contributions_equal;
    results.push(Obligation {
        name: "exit".into(),
        status: if exit_ok { "holds" } else { "fails" }.into(),
        detail: format!(
            "at exit n{} {}: residual={}, distinct={}",
            program.exit_uid,
            program.label(program.exit_uid),
            exit_res.difference.format(),
            py_bool(!exit_res.contributions_equal)
        ),
    });
    match termination_measure(program) {
        Some((counter, delta)) => results.push(Obligation {
            name: "termination".into(),
            status: "structural".into(),
            detail: format!(
                "counter {} advances by +{} per iteration and the loop branch tests it (structural check only, not a termination proof)",
                counter, delta
            ),
        }),
        None => results.push(Obligation {
            name: "termination".into(),
            status: "fails".into(),
            detail: "no positive counter advance feeding the loop test was found".into(),
        }),
    }
    Ok(results)
}
