//! Two independent flag chains (CF and OF) over a decoded straight-line body.
//!
//! The single-carry lifter in [`super::lift`] threads one anonymous carry flag.
//! x86 `ADCX`/`ADOX` use *two* flags (`CF` and `OF`) as independent carry chains
//! over the same destination word; collapsing them into one anonymous flag
//! either loses a chain or falsely reports a repeated destination write.
//!
//! This module is the minimal generic capability for that shape:
//!
//! * each instruction's *arithmetic* relation still comes from
//!   [`crate::tools::derive::x86_semantics`] (form, destination, sources);
//! * the *flag identity* comes from a small decoded table
//!   ([`x86_flag_identity`]): `ADCX`/`ADC` read and write `CF`, `ADOX` reads and
//!   writes `OF`, `ADD`/`SUB` write `CF`, and a register-zeroing `XOR` clears
//!   both flags.  Nothing in the composition below mentions `ADCX` or `ADOX`;
//!   the mnemonics only supply which decoded flag a read or write names.
//! * reaching definitions are tracked separately per flag and per register, so
//!   a flag write between a producer and a consumer changes the consumer's
//!   carry-in version.  [`compose_flag_pair`] refuses to join two equations
//!   across such a clobber instead of silently connecting the wrong carries.
//!
//! The composed relation is a [`Composition`] built by the existing exact
//! eliminator ([`super::eliminate::compose`]); it is a *candidate* relation,
//! not a checked proof.

use std::collections::BTreeMap;

use crate::tools::derive::{self, Step};
use crate::tools::proof_ir::CarryEncoding;

use super::check::SideCondition;
use super::eliminate::{compose, ComposeSpec, Composition, CompositionRefusal};
use super::expr::Quantity;
use super::lift::{CarryTerm, StepEquation};

/// The two x86 integer flags used as independent carry chains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FlagId {
    Cf,
    Of,
}

impl FlagId {
    pub fn symbol(self) -> &'static str {
        match self {
            FlagId::Cf => "CF",
            FlagId::Of => "OF",
        }
    }
}

/// The decoded flag use of one mnemonic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FlagOp {
    pub reads: Option<FlagId>,
    /// Flags written.  `XOR r,r` writes both (and zeroes them).
    pub writes: &'static [FlagId],
    /// The write stores a known zero (`XOR r,r`).
    pub writes_zero: bool,
}

const CF_ONLY: &[FlagId] = &[FlagId::Cf];
const BOTH: &[FlagId] = &[FlagId::Cf, FlagId::Of];

/// Decoded x86 flag identities.  This is the only table that names `CF`/`OF`;
/// the arithmetic content of every instruction still comes from `derive`.
pub fn x86_flag_identity(mnemonic: &str, operands: &[String]) -> FlagOp {
    match mnemonic {
        "adc" | "adcx" => FlagOp {
            reads: Some(FlagId::Cf),
            writes: CF_ONLY,
            writes_zero: false,
        },
        "adox" => FlagOp {
            reads: Some(FlagId::Of),
            writes: &[FlagId::Of],
            writes_zero: false,
        },
        "sbb" => FlagOp {
            reads: Some(FlagId::Cf),
            writes: CF_ONLY,
            writes_zero: false,
        },
        "add" | "sub" | "neg" => FlagOp {
            reads: None,
            writes: CF_ONLY,
            writes_zero: false,
        },
        "and" | "or" | "test" => FlagOp {
            reads: None,
            writes: BOTH,
            writes_zero: false,
        },
        "xor" => {
            let same = operands.len() == 2
                && operands[0].eq_ignore_ascii_case(&operands[1])
                && derive::is_general_register(&operands[0]);
            FlagOp {
                reads: None,
                writes: BOTH,
                writes_zero: same,
            }
        }
        _ => FlagOp::default(),
    }
}

/// One lifted add/sub-with-flag step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagEquation {
    /// Zero-based instruction position in the input body.
    pub instruction: usize,
    pub mnemonic: String,
    /// The exact per-instruction equation.
    pub equation: StepEquation,
    /// The flag read, its reaching-definition version, and whether the
    /// reaching definition was a known zero (so no carry term is present).
    pub flag_in: Option<(FlagId, u32)>,
    pub flag_in_is_zero: bool,
    /// The flag and version written by this step.
    pub flag_out: Option<(FlagId, u32)>,
}

/// One decoded widening product (`MULX`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagProduct {
    pub instruction: usize,
    /// Symbolic low/high words and the decoded source/implicit operands.
    pub low: String,
    pub high: String,
    pub left: String,
    pub right: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagLift {
    pub equations: Vec<FlagEquation>,
    pub products: Vec<FlagProduct>,
    /// Register-to-memory stores, in program order: (destination, value).
    pub stores: Vec<(String, String)>,
    /// Known-zero registers and the instruction that zeroed them.
    pub zeros: Vec<(String, usize)>,
}

/// Why the multi-flag lift cannot represent a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagRefusal {
    /// The body reads a general register that has no value (unsupported shape).
    UnsupportedShape { instruction: usize },
}

/// Why two flagged equations cannot be joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagComposeRefusal {
    /// The second equation does not consume the first result.
    NotASharedValue {
        first_result: String,
        second_left: String,
    },
    /// The second equation reads the same flag at a different version: an
    /// intervening write clobbered the chain while the earlier output was live.
    FlagClobbered {
        flag: FlagId,
        producer_version: u32,
        consumer_version: u32,
    },
    Composition(CompositionRefusal),
}

impl std::fmt::Display for FlagComposeRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FlagComposeRefusal::NotASharedValue {
                first_result,
                second_left,
            } => write!(
                f,
                "the first result {first_result} is not the second equation's left operand {second_left}"
            ),
            FlagComposeRefusal::FlagClobbered {
                flag,
                producer_version,
                consumer_version,
            } => write!(
                f,
                "{} was clobbered: producer version {} but consumer reads version {}",
                flag.symbol(),
                producer_version,
                consumer_version
            ),
            FlagComposeRefusal::Composition(reason) => write!(f, "{reason}"),
        }
    }
}

fn symbol_of(registers: &BTreeMap<String, String>, operand: &str) -> String {
    if derive::is_general_register(operand) {
        registers
            .get(operand)
            .cloned()
            .unwrap_or_else(|| format!("{operand}@0"))
    } else {
        operand.trim().to_ascii_lowercase()
    }
}

fn carry(flag: FlagId, version: u32) -> CarryTerm {
    CarryTerm {
        register: format!("{}@{version}", flag.symbol()),
        encoding: CarryEncoding::BooleanFlag,
    }
}

/// Lift the decoded body into one equation per add/sub-with-flag instruction,
/// with register and flag versions tracked separately (a straight-line SSA).
pub fn lift_flag_chains(body: &[Step]) -> Result<FlagLift, FlagRefusal> {
    let semantics = derive::x86_semantics();
    let mut registers: BTreeMap<String, String> = BTreeMap::new();
    let mut flag_version: BTreeMap<FlagId, u32> = BTreeMap::new();
    let mut flag_zero: BTreeMap<FlagId, bool> = BTreeMap::new();
    let mut next_value: BTreeMap<String, u32> = BTreeMap::new();
    let mut product_count = 0usize;
    let mut equations = Vec::new();
    let mut products = Vec::new();
    let mut stores = Vec::new();
    let mut zeros = Vec::new();

    for (instruction, step) in body.iter().enumerate() {
        let mnemonic = step.mnemonic.as_str();
        match mnemonic {
            "mulx" => {
                if step.operands.len() != 3 {
                    return Err(FlagRefusal::UnsupportedShape { instruction });
                }
                let high_dest = &step.operands[0]; // engine order: high, low, source
                let low_dest = &step.operands[1];
                let source = symbol_of(&registers, &step.operands[2]);
                let implicit = registers
                    .get("rdx")
                    .cloned()
                    .unwrap_or_else(|| "rdx@0".to_string());
                let low = format!("lo@{product_count}");
                let high = format!("hi@{product_count}");
                product_count += 1;
                registers.insert(high_dest.clone(), high.clone());
                registers.insert(low_dest.clone(), low.clone());
                products.push(FlagProduct {
                    instruction,
                    low,
                    high,
                    left: source,
                    right: implicit,
                });
                continue;
            }
            "mov" => {
                let Some(dest) = step.operands.first() else {
                    return Err(FlagRefusal::UnsupportedShape { instruction });
                };
                let source = step.operands.get(1).cloned().unwrap_or_default();
                if derive::is_general_register(dest) {
                    let value = symbol_of(&registers, &source);
                    registers.insert(dest.clone(), value);
                    if source == "0" || source == "0x0" {
                        zeros.push((dest.clone(), instruction));
                    }
                } else {
                    let value = symbol_of(&registers, &source);
                    stores.push((dest.clone(), value));
                }
                continue;
            }
            _ => {}
        }

        let sem = semantics
            .get(mnemonic)
            .copied()
            .unwrap_or(derive::NO_SEMANTICS);
        let flagop = x86_flag_identity(mnemonic, &step.operands);
        if sem.form.is_none() && flagop.writes.is_empty() {
            continue;
        }

        // Flag reads resolve against the current reaching definition.
        let flag_in = flagop.reads.map(|flag| {
            let version = flag_version.get(&flag).copied().unwrap_or(0);
            (flag, version)
        });
        let flag_in_is_zero = flagop
            .reads
            .map(|flag| flag_zero.get(&flag).copied().unwrap_or(false))
            .unwrap_or(false);

        // A register-zeroing XOR is also a zero *value*: the register reads as
        // the literal 0 afterwards, so a zero high word disappears from the
        // recurrence instead of appearing as an opaque register.
        if flagop.writes_zero && step.operands.len() == 2 {
            let dest = &step.operands[0];
            if derive::is_general_register(dest) {
                registers.insert(dest.clone(), "0".to_string());
                zeros.push((dest.clone(), instruction));
            }
        }

        // Every written flag gets a new version, separately.  This happens once
        // per instruction, before the equation records its carry-out.
        let mut first_out: Option<(FlagId, u32)> = None;
        for flag in flagop.writes {
            let v = flag_version.entry(*flag).or_insert(0);
            *v += 1;
            if first_out.is_none() {
                first_out = Some((*flag, *v));
            }
            flag_zero.insert(*flag, flagop.writes_zero);
        }

        let mut equation_result = None;
        if let (Some(form), Some(dest_ix)) = (sem.form, sem.dest) {
            let dest = step
                .operands
                .get(dest_ix)
                .cloned()
                .ok_or(FlagRefusal::UnsupportedShape { instruction })?;
            if !derive::is_general_register(&dest) {
                return Err(FlagRefusal::UnsupportedShape { instruction });
            }
            let (left_ix, right_ix) = match sem.sources {
                [left, right] => (*left, *right),
                _ => return Err(FlagRefusal::UnsupportedShape { instruction }),
            };
            let left = symbol_of(
                &registers,
                step.operands
                    .get(left_ix)
                    .ok_or(FlagRefusal::UnsupportedShape { instruction })?,
            );
            let right = symbol_of(
                &registers,
                step.operands
                    .get(right_ix)
                    .ok_or(FlagRefusal::UnsupportedShape { instruction })?,
            );
            let next = next_value.entry(dest.clone()).or_insert(0);
            *next += 1;
            let version = *next;
            let result = format!("{dest}@{version}");
            registers.insert(dest.clone(), result.clone());

            let carry_in = match (flagop.reads, flag_in_is_zero) {
                (Some(flag), false) => Some(carry(flag, flag_in.map(|(_, v)| v).unwrap_or(0))),
                _ => None,
            };
            let carry_out = first_out.map(|(flag, version)| carry(flag, version));
            equation_result = Some(StepEquation {
                arch: super::lift::Arch::X86,
                form,
                result,
                left,
                right,
                carry_in,
                carry_out,
                word: None,
            });
        }

        if let Some(equation) = equation_result {
            equations.push(FlagEquation {
                instruction,
                mnemonic: mnemonic.to_string(),
                equation,
                flag_in,
                flag_in_is_zero,
                flag_out: first_out,
            });
        }
    }

    Ok(FlagLift {
        equations,
        products,
        stores,
        zeros,
    })
}

/// Join two equations that share one intermediate value.
///
/// The shared value is eliminated exactly; every flag read by the second
/// equation that the first wrote must use the version the first produced,
/// otherwise the chain was clobbered and the join is refused.
pub fn compose_flag_pair(
    first: &FlagEquation,
    second: &FlagEquation,
) -> Result<Composition, FlagComposeRefusal> {
    if first.equation.result != second.equation.left {
        return Err(FlagComposeRefusal::NotASharedValue {
            first_result: first.equation.result.clone(),
            second_left: second.equation.left.clone(),
        });
    }
    if let (Some((out_flag, out_version)), Some((in_flag, in_version))) =
        (first.flag_out, second.flag_in)
    {
        if out_flag == in_flag && out_version != in_version {
            return Err(FlagComposeRefusal::FlagClobbered {
                flag: out_flag,
                producer_version: out_version,
                consumer_version: in_version,
            });
        }
    }
    let spec = ComposeSpec {
        eliminate: vec![Quantity::value(&first.equation.result)],
        result: Quantity::value(&second.equation.result),
        base_bits: 64,
        side_conditions: vec![SideCondition::LimbBase { base_bits: 64 }],
    };
    compose(
        &first.equation.linear_over_labels(),
        &second.equation.linear_over_labels(),
        &spec,
    )
    .map_err(FlagComposeRefusal::Composition)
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

    #[test]
    fn two_flag_chains_compose_into_one_carry() {
        let mut body = zero_flags();
        body.push(step("adcx", &["rax", "rdx"]));
        body.push(step("adox", &["rax", "rsi"]));
        let lift = lift_flag_chains(&body).expect("the body lifts");
        assert_eq!(lift.equations.len(), 2);
        assert_eq!(lift.equations[0].flag_in, Some((FlagId::Cf, 1)));
        assert!(lift.equations[0].flag_in_is_zero);
        assert_eq!(lift.equations[1].flag_in, Some((FlagId::Of, 1)));
        assert!(lift.equations[1].flag_in_is_zero);
        let composed = compose_flag_pair(&lift.equations[0], &lift.equations[1])
            .expect("the two chains share the low word");
        let text = composed.render_with(super::super::expr::Base::Symbol);
        println!("TWO_CHAIN {text}");
        assert!(
            text.contains("B*CF@2"),
            "the CF chain contributes B*CF: {text}"
        );
        assert!(
            text.contains("B*OF@2"),
            "the OF chain contributes B*OF: {text}"
        );
        assert!(
            !text.contains("CF@0"),
            "a zeroed CF input is omitted: {text}"
        );
        assert!(
            !text.contains("OF@0"),
            "a zeroed OF input is omitted: {text}"
        );
        assert!(text.contains("lo@0") && text.contains("hi@0"));
    }

    #[test]
    fn one_flag_chain_has_no_of_term() {
        let mut body = zero_flags();
        body.push(step("adcx", &["rax", "rbx"]));
        let lift = lift_flag_chains(&body).expect("the body lifts");
        assert_eq!(lift.equations.len(), 1);
        let relation = lift.equations[0].equation.linear_over_labels();
        let order: Vec<Quantity> = relation
            .quantity_terms()
            .map(|(quantity, _)| quantity.clone())
            .collect();
        let text = relation.render_with(super::super::expr::Base::Symbol, &order);
        println!("ONE_CHAIN {text}");
        assert!(text.contains("CF@2"));
        assert!(!text.contains("OF"));
    }

    #[test]
    fn a_clobbered_live_chain_is_refused() {
        let mut body = zero_flags();
        body.push(step("adcx", &["rax", "rbx"]));
        // ADD writes CF, so the next ADCX reads the ADD's CF, not ADCX's.
        body.push(step("add", &["rcx", "rdx"]));
        body.push(step("adcx", &["rax", "rdi"]));
        let lift = lift_flag_chains(&body).expect("the body lifts");
        let first = &lift.equations[0];
        let second = &lift.equations[2];
        let refusal = compose_flag_pair(first, second).expect_err("the CF chain was clobbered");
        println!("CLOBBER {refusal}");
        assert!(matches!(
            refusal,
            FlagComposeRefusal::FlagClobbered {
                flag: FlagId::Cf,
                ..
            }
        ));
    }
}
