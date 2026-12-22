//! System-generated instruction corpus independent of human routines
//! (T11.127.5).
//!
//! **Not on the verdict path.** A deterministic native generator samples
//! programs from an instruction grammar (carry-chained adds/subs, selects,
//! masks, shifts and multi-stage compositions) using a seeded SplitMix64 PRNG
//! with no external dependency. Each specification is derived from an exact
//! arithmetic oracle (exact `BigInt` add/sub carry and borrow equations plus
//! exact 64-bit word mask/shift/select equations), never from human judgement.
//!
//! Generated and private corpora are structurally separate buckets with
//! disjoint id prefixes and source labels; this module never opens a private
//! or protected corpus path. Difficulty levels are scheduled by a capability
//! score so the generator raises width, stage count and op variety as
//! capability grows. A provenance ledger records the seed, configuration and
//! per-item program/spec digests.

use std::collections::BTreeSet;
use std::fmt;

use crate::tools::big_math::BigInt;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.instruction-corpus/1";
pub const TASK: &str = "T11.127.5";
pub const GENERATOR_VERSION: &str = "tekmerion-instruction-corpus/1";
pub const DEFAULT_SEED: u64 = 0x0127_5EED_0000_0001;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorpusError {
    InvalidConfig { detail: String },
    InvalidProgram { detail: String },
    OracleMismatch { detail: String },
    Separation { detail: String },
    Schema { detail: String },
}

impl fmt::Display for CorpusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CorpusError::InvalidConfig { detail } => write!(f, "invalid config: {detail}"),
            CorpusError::InvalidProgram { detail } => write!(f, "invalid program: {detail}"),
            CorpusError::OracleMismatch { detail } => write!(f, "oracle mismatch: {detail}"),
            CorpusError::Separation { detail } => write!(f, "corpus separation: {detail}"),
            CorpusError::Schema { detail } => write!(f, "schema violation: {detail}"),
        }
    }
}

impl std::error::Error for CorpusError {}

fn err<T>(error: CorpusError) -> Result<T, CorpusError> {
    Err(error)
}

// ---------------------------------------------------------------------------
// Deterministic PRNG (SplitMix64, no external dependency)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        SplitMix64 { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_range(&mut self, bound: u64) -> u64 {
        if bound <= 1 {
            0
        } else {
            self.next_u64() % bound
        }
    }
}

// ---------------------------------------------------------------------------
// Grammar and programs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    AddCarry,
    SubBorrow,
    Mask,
    ShiftLeft,
    ShiftRight,
    Select,
}

impl OpKind {
    pub fn token(self) -> &'static str {
        match self {
            OpKind::AddCarry => "add_carry",
            OpKind::SubBorrow => "sub_borrow",
            OpKind::Mask => "mask",
            OpKind::ShiftLeft => "shl",
            OpKind::ShiftRight => "shr",
            OpKind::Select => "select",
        }
    }

    pub fn all() -> &'static [OpKind] {
        &[
            OpKind::AddCarry,
            OpKind::SubBorrow,
            OpKind::Mask,
            OpKind::ShiftLeft,
            OpKind::ShiftRight,
            OpKind::Select,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    AddCarryChain,
    SubBorrowChain,
    Mask { mask: u64 },
    ShiftLeft { bits: u32 },
    ShiftRight { bits: u32 },
    Select,
}

impl Op {
    pub fn kind(&self) -> OpKind {
        match self {
            Op::AddCarryChain => OpKind::AddCarry,
            Op::SubBorrowChain => OpKind::SubBorrow,
            Op::Mask { .. } => OpKind::Mask,
            Op::ShiftLeft { .. } => OpKind::ShiftLeft,
            Op::ShiftRight { .. } => OpKind::ShiftRight,
            Op::Select => OpKind::Select,
        }
    }

    pub fn to_json(&self) -> Json {
        match self {
            Op::AddCarryChain => Json::object([("op", Json::Str("add_carry_chain".to_string()))]),
            Op::SubBorrowChain => Json::object([("op", Json::Str("sub_borrow_chain".to_string()))]),
            Op::Mask { mask } => Json::object([
                ("op", Json::Str("mask".to_string())),
                ("mask", Json::Str(format!("0x{mask:016x}"))),
            ]),
            Op::ShiftLeft { bits } => Json::object([
                ("op", Json::Str("shl".to_string())),
                ("bits", Json::UInt(*bits as u64)),
            ]),
            Op::ShiftRight { bits } => Json::object([
                ("op", Json::Str("shr".to_string())),
                ("bits", Json::UInt(*bits as u64)),
            ]),
            Op::Select => Json::object([("op", Json::Str("select".to_string()))]),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub width: usize,
    pub ops: Vec<Op>,
}

impl Program {
    pub fn validate(&self) -> Result<(), CorpusError> {
        if self.width == 0 || self.width > 32 {
            return err(CorpusError::InvalidConfig {
                detail: format!("program width {} out of range 1..=32", self.width),
            });
        }
        if self.ops.is_empty() || self.ops.len() > 8 {
            return err(CorpusError::InvalidConfig {
                detail: format!("program stage count {} out of range 1..=8", self.ops.len()),
            });
        }
        for op in &self.ops {
            match op {
                Op::ShiftLeft { bits } | Op::ShiftRight { bits } if *bits >= 64 => {
                    return err(CorpusError::InvalidProgram {
                        detail: format!("shift {bits} out of range 0..=63"),
                    });
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("width", Json::UInt(self.width as u64)),
            ("ops", Json::array(self.ops.iter().map(Op::to_json))),
        ])
    }

    pub fn digest(&self) -> String {
        sha256::hex(json::encode(&self.to_json()).as_bytes())
    }

    pub fn op_kinds(&self) -> BTreeSet<&'static str> {
        self.ops.iter().map(|op| op.kind().token()).collect()
    }
}

// ---------------------------------------------------------------------------
// Difficulty ladder
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DifficultyLevel {
    pub level: u8,
    pub min_capability_score: u32,
    pub min_width: usize,
    pub max_width: usize,
    pub min_stages: usize,
    pub max_stages: usize,
    pub allowed_ops: &'static [OpKind],
}

pub const DIFFICULTY_LEVELS: &[DifficultyLevel] = &[
    DifficultyLevel {
        level: 1,
        min_capability_score: 0,
        min_width: 1,
        max_width: 2,
        min_stages: 1,
        max_stages: 1,
        allowed_ops: &[OpKind::AddCarry, OpKind::SubBorrow],
    },
    DifficultyLevel {
        level: 2,
        min_capability_score: 10,
        min_width: 2,
        max_width: 3,
        min_stages: 1,
        max_stages: 2,
        allowed_ops: &[OpKind::AddCarry, OpKind::SubBorrow, OpKind::Mask],
    },
    DifficultyLevel {
        level: 3,
        min_capability_score: 25,
        min_width: 2,
        max_width: 4,
        min_stages: 2,
        max_stages: 2,
        allowed_ops: &[
            OpKind::AddCarry,
            OpKind::SubBorrow,
            OpKind::Mask,
            OpKind::ShiftLeft,
            OpKind::ShiftRight,
        ],
    },
    DifficultyLevel {
        level: 4,
        min_capability_score: 50,
        min_width: 3,
        max_width: 5,
        min_stages: 2,
        max_stages: 3,
        allowed_ops: &[
            OpKind::AddCarry,
            OpKind::SubBorrow,
            OpKind::Mask,
            OpKind::ShiftLeft,
            OpKind::ShiftRight,
            OpKind::Select,
        ],
    },
    DifficultyLevel {
        level: 5,
        min_capability_score: 100,
        min_width: 4,
        max_width: 8,
        min_stages: 3,
        max_stages: 4,
        allowed_ops: &[
            OpKind::AddCarry,
            OpKind::SubBorrow,
            OpKind::Mask,
            OpKind::ShiftLeft,
            OpKind::ShiftRight,
            OpKind::Select,
        ],
    },
];

pub fn difficulty_for_level(level: u8) -> Result<&'static DifficultyLevel, CorpusError> {
    DIFFICULTY_LEVELS
        .iter()
        .find(|entry| entry.level == level)
        .ok_or_else(|| CorpusError::InvalidConfig {
            detail: format!("unknown difficulty level {level}"),
        })
}

/// Raise the generator difficulty as a capability score grows.
pub fn difficulty_for_capability(score: u32) -> &'static DifficultyLevel {
    let mut selected = &DIFFICULTY_LEVELS[0];
    for entry in DIFFICULTY_LEVELS {
        if entry.min_capability_score <= score {
            selected = entry;
        }
    }
    selected
}

pub fn generate_program(
    rng: &mut SplitMix64,
    difficulty: &DifficultyLevel,
) -> Result<Program, CorpusError> {
    let width_span = (difficulty.max_width - difficulty.min_width + 1) as u64;
    let width = difficulty.min_width + rng.next_range(width_span) as usize;
    let stage_span = (difficulty.max_stages - difficulty.min_stages + 1) as u64;
    let stages = difficulty.min_stages + rng.next_range(stage_span) as usize;
    let mut ops = Vec::with_capacity(stages);
    let masks = [
        0xFFu64,
        0xFFFFu64,
        0xFFFF_FFFFu64,
        0xFFFF_FFFF_FFFF_0000u64,
        u64::MAX,
    ];
    for stage in 0..stages {
        let index = rng.next_range(difficulty.allowed_ops.len() as u64) as usize;
        let mut kind = difficulty.allowed_ops[index];
        // At stage > 0 in levels that allow compositions, prefer an op kind
        // that composes with the previous stage rather than repeating it.
        if stage > 0
            && difficulty.allowed_ops.len() > 1
            && ops.last().map(|op: &Op| op.kind()) == Some(kind)
        {
            let next = (index + 1) % difficulty.allowed_ops.len();
            kind = difficulty.allowed_ops[next];
        }
        let op = match kind {
            OpKind::AddCarry => Op::AddCarryChain,
            OpKind::SubBorrow => Op::SubBorrowChain,
            OpKind::Mask => {
                let index = rng.next_range(masks.len() as u64) as usize;
                Op::Mask { mask: masks[index] }
            }
            OpKind::ShiftLeft => Op::ShiftLeft {
                bits: rng.next_range(32) as u32,
            },
            OpKind::ShiftRight => Op::ShiftRight {
                bits: rng.next_range(32) as u32,
            },
            OpKind::Select => Op::Select,
        };
        ops.push(op);
    }
    let program = Program { width, ops };
    program.validate()?;
    Ok(program)
}

// ---------------------------------------------------------------------------
// Exact arithmetic oracle and equations
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExactEquation {
    AddStep {
        cur: u64,
        addend: u64,
        carry_in: u8,
        result: u64,
        carry_out: u8,
    },
    SubStep {
        cur: u64,
        subtrahend: u64,
        borrow_in: u8,
        result: u64,
        borrow_out: u8,
    },
    MaskStep {
        input: u64,
        mask: u64,
        output: u64,
    },
    ShiftLeftStep {
        input: u64,
        bits: u32,
        output: u64,
    },
    ShiftRightStep {
        input: u64,
        bits: u32,
        output: u64,
    },
    SelectStep {
        flag: u8,
        current: u64,
        alternate: u64,
        output: u64,
    },
}

const TWO_64: u128 = 1u128 << 64;
const MASK64: u64 = u64::MAX;

impl ExactEquation {
    /// Recompute the exact arithmetic relation using BigInt for add/sub and
    /// exact 64-bit word operations for the remaining grammar operations.
    pub fn holds(&self) -> bool {
        match self {
            ExactEquation::AddStep {
                cur,
                addend,
                carry_in,
                result,
                carry_out,
            } => {
                let lhs = BigInt::from_u128(*cur as u128)
                    .add(&BigInt::from_u128(*addend as u128))
                    .add(&BigInt::from_u128(*carry_in as u128));
                let base = BigInt::from_u128(TWO_64);
                let expected_result = lhs.floor_mod(&base).to_u64().unwrap_or(u64::MAX);
                let expected_carry = lhs.floor_div(&base).to_u64().unwrap_or(u64::MAX);
                expected_result == *result && expected_carry == *carry_out as u64
            }
            ExactEquation::SubStep {
                cur,
                subtrahend,
                borrow_in,
                result,
                borrow_out,
            } => {
                let lhs = BigInt::from_u128(*cur as u128)
                    .sub(&BigInt::from_u128(*subtrahend as u128))
                    .sub(&BigInt::from_u128(*borrow_in as u128));
                let base = BigInt::from_u128(TWO_64);
                let expected_borrow = if lhs.sign() < 0 { 1u8 } else { 0u8 };
                let adjusted = if expected_borrow == 1 {
                    lhs.add(&base)
                } else {
                    lhs
                };
                let expected_result = adjusted.floor_mod(&base).to_u64().unwrap_or(u64::MAX);
                expected_borrow == *borrow_out && expected_result == *result
            }
            ExactEquation::MaskStep {
                input,
                mask,
                output,
            } => (input & mask) == *output,
            ExactEquation::ShiftLeftStep {
                input,
                bits,
                output,
            } => {
                let shifted = ((*input as u128) << *bits) & (MASK64 as u128);
                shifted as u64 == *output
            }
            ExactEquation::ShiftRightStep {
                input,
                bits,
                output,
            } => (*input >> *bits) == *output,
            ExactEquation::SelectStep {
                flag,
                current,
                alternate,
                output,
            } => {
                let expected = if *flag != 0 { *current } else { *alternate };
                expected == *output
            }
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            ExactEquation::AddStep { .. } => "add_step",
            ExactEquation::SubStep { .. } => "sub_step",
            ExactEquation::MaskStep { .. } => "mask_step",
            ExactEquation::ShiftLeftStep { .. } => "shl_step",
            ExactEquation::ShiftRightStep { .. } => "shr_step",
            ExactEquation::SelectStep { .. } => "select_step",
        }
    }

    pub fn to_json(&self) -> Json {
        let mut map = vec![("kind", Json::Str(self.kind().to_string()))];
        match self {
            ExactEquation::AddStep {
                cur,
                addend,
                carry_in,
                result,
                carry_out,
            } => {
                map.push(("cur", Json::UInt(*cur)));
                map.push(("addend", Json::UInt(*addend)));
                map.push(("carry_in", Json::UInt(*carry_in as u64)));
                map.push(("result", Json::UInt(*result)));
                map.push(("carry_out", Json::UInt(*carry_out as u64)));
            }
            ExactEquation::SubStep {
                cur,
                subtrahend,
                borrow_in,
                result,
                borrow_out,
            } => {
                map.push(("cur", Json::UInt(*cur)));
                map.push(("subtrahend", Json::UInt(*subtrahend)));
                map.push(("borrow_in", Json::UInt(*borrow_in as u64)));
                map.push(("result", Json::UInt(*result)));
                map.push(("borrow_out", Json::UInt(*borrow_out as u64)));
            }
            ExactEquation::MaskStep {
                input,
                mask,
                output,
            } => {
                map.push(("input", Json::UInt(*input)));
                map.push(("mask", Json::Str(format!("0x{mask:016x}"))));
                map.push(("output", Json::UInt(*output)));
            }
            ExactEquation::ShiftLeftStep {
                input,
                bits,
                output,
            } => {
                map.push(("input", Json::UInt(*input)));
                map.push(("bits", Json::UInt(*bits as u64)));
                map.push(("output", Json::UInt(*output)));
            }
            ExactEquation::ShiftRightStep {
                input,
                bits,
                output,
            } => {
                map.push(("input", Json::UInt(*input)));
                map.push(("bits", Json::UInt(*bits as u64)));
                map.push(("output", Json::UInt(*output)));
            }
            ExactEquation::SelectStep {
                flag,
                current,
                alternate,
                output,
            } => {
                map.push(("flag", Json::UInt(*flag as u64)));
                map.push(("current", Json::UInt(*current)));
                map.push(("alternate", Json::UInt(*alternate)));
                map.push(("output", Json::UInt(*output)));
            }
        }
        Json::object(map)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OracleCase {
    pub a: Vec<u64>,
    pub b: Vec<u64>,
    pub flag: u8,
    pub output: Vec<u64>,
    pub final_carry: u8,
    pub equations: Vec<ExactEquation>,
}

impl OracleCase {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("a", Json::array(self.a.iter().map(|v| Json::UInt(*v)))),
            ("b", Json::array(self.b.iter().map(|v| Json::UInt(*v)))),
            ("flag", Json::UInt(self.flag as u64)),
            (
                "output",
                Json::array(self.output.iter().map(|v| Json::UInt(*v))),
            ),
            ("final_carry", Json::UInt(self.final_carry as u64)),
            (
                "equations",
                Json::array(self.equations.iter().map(ExactEquation::to_json)),
            ),
        ])
    }
}

/// Evaluate a program with the exact oracle, recording every exact step
/// equation.
pub fn evaluate_program_exact(
    program: &Program,
    a: &[u64],
    b: &[u64],
    flag: u8,
) -> Result<OracleCase, CorpusError> {
    program.validate()?;
    if a.len() != program.width || b.len() != program.width {
        return err(CorpusError::InvalidConfig {
            detail: format!(
                "input length mismatch: program width {} a={} b={}",
                program.width,
                a.len(),
                b.len()
            ),
        });
    }
    let mut cur = a.to_vec();
    let mut carry_state: u8 = 0;
    let mut borrow_state: u8 = 0;
    let mut equations: Vec<ExactEquation> = Vec::new();
    let mut final_carry: u8 = 0;
    for op in &program.ops {
        match op {
            Op::AddCarryChain => {
                let mut carry = 0u8;
                let mut next = Vec::with_capacity(program.width);
                for index in 0..program.width {
                    let sum = BigInt::from_u128(cur[index] as u128)
                        .add(&BigInt::from_u128(b[index] as u128))
                        .add(&BigInt::from_u128(carry as u128));
                    let base = BigInt::from_u128(TWO_64);
                    let result = sum.floor_mod(&base).to_u64().unwrap_or(0);
                    let carry_out = sum.floor_div(&base).to_u64().unwrap_or(0) as u8;
                    equations.push(ExactEquation::AddStep {
                        cur: cur[index],
                        addend: b[index],
                        carry_in: carry,
                        result,
                        carry_out,
                    });
                    next.push(result);
                    carry = carry_out;
                }
                cur = next;
                carry_state = carry;
                final_carry = carry;
            }
            Op::SubBorrowChain => {
                let mut borrow = 0u8;
                let mut next = Vec::with_capacity(program.width);
                for index in 0..program.width {
                    let diff = BigInt::from_u128(cur[index] as u128)
                        .sub(&BigInt::from_u128(b[index] as u128))
                        .sub(&BigInt::from_u128(borrow as u128));
                    let base = BigInt::from_u128(TWO_64);
                    let borrow_out = if diff.sign() < 0 { 1u8 } else { 0u8 };
                    let adjusted = if borrow_out == 1 {
                        diff.add(&base)
                    } else {
                        diff
                    };
                    let result = adjusted.floor_mod(&base).to_u64().unwrap_or(0);
                    equations.push(ExactEquation::SubStep {
                        cur: cur[index],
                        subtrahend: b[index],
                        borrow_in: borrow,
                        result,
                        borrow_out,
                    });
                    next.push(result);
                    borrow = borrow_out;
                }
                cur = next;
                borrow_state = borrow;
                final_carry = borrow;
            }
            Op::Mask { mask } => {
                for index in 0..program.width {
                    let input = cur[index];
                    let output = input & mask;
                    equations.push(ExactEquation::MaskStep {
                        input,
                        mask: *mask,
                        output,
                    });
                    cur[index] = output;
                }
            }
            Op::ShiftLeft { bits } => {
                for index in 0..program.width {
                    let input = cur[index];
                    let output = (((input as u128) << *bits) & (MASK64 as u128)) as u64;
                    equations.push(ExactEquation::ShiftLeftStep {
                        input,
                        bits: *bits,
                        output,
                    });
                    cur[index] = output;
                }
            }
            Op::ShiftRight { bits } => {
                for index in 0..program.width {
                    let input = cur[index];
                    let output = input >> *bits;
                    equations.push(ExactEquation::ShiftRightStep {
                        input,
                        bits: *bits,
                        output,
                    });
                    cur[index] = output;
                }
            }
            Op::Select => {
                for index in 0..program.width {
                    let current = cur[index];
                    let alternate = b[index];
                    let output = if flag != 0 { current } else { alternate };
                    equations.push(ExactEquation::SelectStep {
                        flag,
                        current,
                        alternate,
                        output,
                    });
                    cur[index] = output;
                }
            }
        }
    }
    let _ = (carry_state, borrow_state);
    Ok(OracleCase {
        a: a.to_vec(),
        b: b.to_vec(),
        flag,
        output: cur,
        final_carry,
        equations,
    })
}

fn deterministic_inputs(
    rng: &mut SplitMix64,
    width: usize,
    edge_index: usize,
) -> (Vec<u64>, Vec<u64>, u8) {
    match edge_index {
        0 => {
            let a: Vec<u64> = (0..width)
                .map(|i| if i == 0 { u64::MAX } else { 0 })
                .collect();
            let b: Vec<u64> = (0..width)
                .map(|i| if i == 1 { 1 } else { u64::MAX })
                .collect();
            (a, b, 1)
        }
        _ => {
            let a: Vec<u64> = (0..width).map(|_| rng.next_u64()).collect();
            let b: Vec<u64> = (0..width).map(|_| rng.next_u64()).collect();
            let flag = (rng.next_range(2)) as u8;
            (a, b, flag)
        }
    }
}

// ---------------------------------------------------------------------------
// Corpus entries, separation and provenance ledger
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorpusSource {
    Generated,
    Private,
}

impl CorpusSource {
    pub fn token(self) -> &'static str {
        match self {
            CorpusSource::Generated => "generated",
            CorpusSource::Private => "private",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusEntry {
    pub id: String,
    pub source: CorpusSource,
    pub difficulty: u8,
    pub program: Program,
    pub spec: Vec<OracleCase>,
    pub config_digest: String,
    pub program_digest: String,
    pub spec_digest: String,
}

impl CorpusEntry {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("id", Json::Str(self.id.clone())),
            ("source", Json::Str(self.source.token().to_string())),
            ("difficulty", Json::UInt(self.difficulty as u64)),
            ("program", self.program.to_json()),
            (
                "op_kinds",
                Json::array(
                    self.program
                        .op_kinds()
                        .iter()
                        .map(|kind| Json::Str((*kind).to_string())),
                ),
            ),
            (
                "spec",
                Json::array(self.spec.iter().map(OracleCase::to_json)),
            ),
            ("config_digest", Json::Str(self.config_digest.clone())),
            ("program_digest", Json::Str(self.program_digest.clone())),
            ("spec_digest", Json::Str(self.spec_digest.clone())),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DifficultyConfig {
    pub level: u8,
    pub min_capability_score: u32,
    pub min_width: usize,
    pub max_width: usize,
    pub min_stages: usize,
    pub max_stages: usize,
    pub allowed_ops: Vec<&'static str>,
}

impl DifficultyConfig {
    pub fn from_level(level: &DifficultyLevel) -> Self {
        DifficultyConfig {
            level: level.level,
            min_capability_score: level.min_capability_score,
            min_width: level.min_width,
            max_width: level.max_width,
            min_stages: level.min_stages,
            max_stages: level.max_stages,
            allowed_ops: level.allowed_ops.iter().map(|kind| kind.token()).collect(),
        }
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("level", Json::UInt(self.level as u64)),
            (
                "min_capability_score",
                Json::UInt(self.min_capability_score as u64),
            ),
            ("min_width", Json::UInt(self.min_width as u64)),
            ("max_width", Json::UInt(self.max_width as u64)),
            ("min_stages", Json::UInt(self.min_stages as u64)),
            ("max_stages", Json::UInt(self.max_stages as u64)),
            (
                "allowed_ops",
                Json::array(
                    self.allowed_ops
                        .iter()
                        .map(|op| Json::Str((*op).to_string())),
                ),
            ),
        ])
    }

    pub fn digest(&self) -> String {
        sha256::hex(json::encode(&self.to_json()).as_bytes())
    }
}

pub fn generate_corpus(
    seed: u64,
    difficulty_level: u8,
    count: usize,
) -> Result<Vec<CorpusEntry>, CorpusError> {
    if count == 0 || count > 64 {
        return err(CorpusError::InvalidConfig {
            detail: format!("count {count} out of range 1..=64"),
        });
    }
    let difficulty = difficulty_for_level(difficulty_level)?;
    let config = DifficultyConfig::from_level(difficulty);
    let config_digest = config.digest();
    let mut rng = SplitMix64::new(seed);
    let mut entries = Vec::with_capacity(count);
    for index in 0..count {
        let program = generate_program(&mut rng, difficulty)?;
        let mut spec = Vec::new();
        for case_index in 0..2 {
            let (a, b, flag) = deterministic_inputs(&mut rng, program.width, case_index);
            let case = evaluate_program_exact(&program, &a, &b, flag)?;
            for equation in &case.equations {
                if !equation.holds() {
                    return err(CorpusError::OracleMismatch {
                        detail: format!(
                            "generated equation {:?} for item {index} case {case_index} does not hold",
                            equation.kind()
                        ),
                    });
                }
            }
            spec.push(case);
        }
        let program_digest = program.digest();
        let spec_digest = sha256::hex(
            json::encode(&Json::array(spec.iter().map(OracleCase::to_json))).as_bytes(),
        );
        entries.push(CorpusEntry {
            id: format!(
                "gen-d{}-s{}-i{}",
                difficulty.level,
                seed & 0xFFFF_FFFF,
                index
            ),
            source: CorpusSource::Generated,
            difficulty: difficulty.level,
            program,
            spec,
            config_digest: config_digest.clone(),
            program_digest,
            spec_digest,
        });
    }
    Ok(entries)
}

/// A synthetic private-labelled fixture used only to test bucket separation.
/// It does not read any private or protected corpus file.
pub fn synthetic_private_fixture() -> Result<CorpusEntry, CorpusError> {
    let programme = Program {
        width: 2,
        ops: vec![
            Op::AddCarryChain,
            Op::Mask { mask: 0xFFFF_FFFF },
            Op::Select,
        ],
    };
    programme.validate()?;
    let a = vec![0xFFFF_FFFF_FFFF_FFFFu64, 0x0000_0000_0000_0001];
    let b = vec![0x0000_0000_0000_0001, 0x0000_0000_0000_0002];
    let spec = vec![evaluate_program_exact(&programme, &a, &b, 1)?];
    let difficulty = difficulty_for_level(4)?;
    let config = DifficultyConfig::from_level(difficulty);
    let spec_digest =
        sha256::hex(json::encode(&Json::array(spec.iter().map(OracleCase::to_json))).as_bytes());
    Ok(CorpusEntry {
        id: "private-synthetic-fixture-001".to_string(),
        source: CorpusSource::Private,
        difficulty: 4,
        program_digest: programme.digest(),
        program: programme,
        spec,
        config_digest: config.digest(),
        spec_digest,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeparationCheck {
    pub generated_count: usize,
    pub private_count: usize,
    pub generated_prefix_valid: bool,
    pub private_prefix_valid: bool,
    pub disjoint_ids: bool,
    pub sources_valid: bool,
    pub passed: bool,
}

impl SeparationCheck {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("generated_count", Json::UInt(self.generated_count as u64)),
            ("private_count", Json::UInt(self.private_count as u64)),
            (
                "generated_prefix_valid",
                Json::Bool(self.generated_prefix_valid),
            ),
            (
                "private_prefix_valid",
                Json::Bool(self.private_prefix_valid),
            ),
            ("disjoint_ids", Json::Bool(self.disjoint_ids)),
            ("sources_valid", Json::Bool(self.sources_valid)),
            ("passed", Json::Bool(self.passed)),
        ])
    }
}

/// Check that generated and private corpora are separate: id prefixes, source
/// labels and disjoint ids. Also refuses duplicate ids inside one bucket.
pub fn check_separation(
    generated: &[CorpusEntry],
    private: &[CorpusEntry],
) -> Result<SeparationCheck, CorpusError> {
    let mut generated_ids: BTreeSet<&str> = BTreeSet::new();
    let mut generated_prefix_valid = true;
    let mut sources_valid = true;
    for entry in generated {
        if !entry.id.starts_with("gen-") {
            generated_prefix_valid = false;
        }
        if entry.source != CorpusSource::Generated {
            sources_valid = false;
        }
        if !generated_ids.insert(entry.id.as_str()) {
            return err(CorpusError::Separation {
                detail: format!("duplicate generated id {:?}", entry.id),
            });
        }
    }
    let mut private_ids: BTreeSet<&str> = BTreeSet::new();
    let mut private_prefix_valid = true;
    for entry in private {
        if !entry.id.starts_with("private-") {
            private_prefix_valid = false;
        }
        if entry.source != CorpusSource::Private {
            sources_valid = false;
        }
        if !private_ids.insert(entry.id.as_str()) {
            return err(CorpusError::Separation {
                detail: format!("duplicate private id {:?}", entry.id),
            });
        }
    }
    let disjoint_ids = generated_ids.is_disjoint(&private_ids);
    let passed = generated_prefix_valid && private_prefix_valid && disjoint_ids && sources_valid;
    if !passed {
        return err(CorpusError::Separation {
            detail: "generated and private corpus buckets are not separate".to_string(),
        });
    }
    Ok(SeparationCheck {
        generated_count: generated.len(),
        private_count: private.len(),
        generated_prefix_valid,
        private_prefix_valid,
        disjoint_ids,
        sources_valid,
        passed,
    })
}

/// Deterministic sample report with a small generated corpus per difficulty
/// level, a synthetic private fixture and the provenance ledger.
pub fn build_report() -> Result<Json, CorpusError> {
    let mut generated_entries: Vec<CorpusEntry> = Vec::new();
    let mut configs: Vec<DifficultyConfig> = Vec::new();
    let mut by_difficulty: Vec<Json> = Vec::new();
    for level in DIFFICULTY_LEVELS {
        let config = DifficultyConfig::from_level(level);
        let entries = generate_corpus(
            DEFAULT_SEED ^ (level.level as u64).wrapping_mul(0x9E37_79B9),
            level.level,
            1,
        )?;
        let entry = &entries[0];
        let kinds = entry.program.op_kinds();
        by_difficulty.push(Json::object([
            ("level", Json::UInt(level.level as u64)),
            (
                "min_capability_score",
                Json::UInt(level.min_capability_score as u64),
            ),
            ("width", Json::UInt(entry.program.width as u64)),
            ("stages", Json::UInt(entry.program.ops.len() as u64)),
            ("distinct_op_kinds", Json::UInt(kinds.len() as u64)),
            (
                "op_kinds",
                Json::array(kinds.iter().map(|kind| Json::Str((*kind).to_string()))),
            ),
            ("configured_max_width", Json::UInt(level.max_width as u64)),
            ("configured_max_stages", Json::UInt(level.max_stages as u64)),
            (
                "configured_allowed_op_count",
                Json::UInt(level.allowed_ops.len() as u64),
            ),
        ]));
        generated_entries.extend(entries);
        configs.push(config);
    }
    let private = vec![synthetic_private_fixture()?];
    let separation = check_separation(&generated_entries, &private)?;

    let mut equations_checked = 0usize;
    let mut oracle_cases = 0usize;
    let mut all_hold = true;
    for entry in generated_entries.iter().chain(private.iter()) {
        for case in &entry.spec {
            oracle_cases += 1;
            for equation in &case.equations {
                equations_checked += 1;
                if !equation.holds() {
                    all_hold = false;
                }
            }
        }
    }
    if !all_hold {
        return err(CorpusError::OracleMismatch {
            detail: "at least one generated exact equation did not hold".to_string(),
        });
    }

    // Capability-score scaling check.
    let scores = [0u32, 9, 10, 24, 25, 49, 50, 99, 100, 200];
    let mut scaling_levels = Vec::new();
    let mut previous = 0u8;
    let mut nondecreasing = true;
    for score in scores {
        let level = difficulty_for_capability(score);
        if level.level < previous {
            nondecreasing = false;
        }
        previous = level.level;
        scaling_levels.push(Json::object([
            ("capability_score", Json::UInt(score as u64)),
            ("difficulty_level", Json::UInt(level.level as u64)),
            ("max_width", Json::UInt(level.max_width as u64)),
            ("max_stages", Json::UInt(level.max_stages as u64)),
        ]));
    }

    let mut item_digests: Vec<Json> = Vec::new();
    let mut ledger_material = String::new();
    for entry in generated_entries.iter().chain(private.iter()) {
        item_digests.push(Json::object([
            ("id", Json::Str(entry.id.clone())),
            ("source", Json::Str(entry.source.token().to_string())),
            ("config_digest", Json::Str(entry.config_digest.clone())),
            ("program_digest", Json::Str(entry.program_digest.clone())),
            ("spec_digest", Json::Str(entry.spec_digest.clone())),
        ]));
        ledger_material.push_str(&entry.id);
        ledger_material.push(':');
        ledger_material.push_str(&entry.program_digest);
        ledger_material.push(':');
        ledger_material.push_str(&entry.spec_digest);
        ledger_material.push('\n');
    }
    let ledger_digest = sha256::hex(ledger_material.as_bytes());
    let config_json: Vec<Json> = configs.iter().map(DifficultyConfig::to_json).collect();

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "deterministic native instruction-grammar generator with an exact arithmetic oracle; not on the verdict path and not a HOL Light proof"
                    .to_string(),
            ),
        ),
        (
            "provenance_ledger",
            Json::object([
                ("generator_version", Json::Str(GENERATOR_VERSION.to_string())),
                ("seed", Json::UInt(DEFAULT_SEED)),
                ("prng", Json::Str("SplitMix64".to_string())),
                ("configs", Json::array(config_json)),
                ("item_digests", Json::array(item_digests)),
                ("ledger_digest", Json::Str(ledger_digest)),
            ]),
        ),
        (
            "generated_corpus",
            Json::array(generated_entries.iter().map(CorpusEntry::to_json)),
        ),
        (
            "private_corpus",
            Json::array(private.iter().map(CorpusEntry::to_json)),
        ),
        ("separation", separation.to_json()),
        (
            "difficulty_scaling",
            Json::object([
                ("levels", Json::array(by_difficulty)),
                ("capability_scores", Json::array(scaling_levels)),
                ("nondecreasing", Json::Bool(nondecreasing)),
            ]),
        ),
        (
            "oracle_measurements",
            Json::object([
                ("oracle_cases", Json::UInt(oracle_cases as u64)),
                ("equations_checked", Json::UInt(equations_checked as u64)),
                ("all_equations_hold", Json::Bool(all_hold)),
            ]),
        ),
        (
            "limitations",
            Json::array([
                Json::Str(
                    "programs are synthetic limb-pipeline programs in this native grammar, not emitted machine-code routines"
                        .to_string(),
                ),
                Json::Str(
                    "the private corpus is represented by a synthetic private-labelled fixture; no private or protected corpus path is opened"
                        .to_string(),
                ),
                Json::Str(
                    "the exact oracle checks word-level arithmetic identities, not a HOL Light kernel proof of a machine-code routine"
                        .to_string(),
                ),
            ]),
        ),
    ]))
}

pub fn validate_report(report: &Json, schema_path: &std::path::Path) -> Result<(), CorpusError> {
    crate::tools::schema_validate::validate_file(schema_path, report).map_err(|errors| {
        CorpusError::Schema {
            detail: errors.join("; "),
        }
    })
}
