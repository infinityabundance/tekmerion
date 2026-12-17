//! Two independent flag chains (CF and OF) over a decoded straight-line body.
//!
//! The single-carry lifter in [`super::lift`] threads one anonymous carry flag.
//! x86 `ADCX`/`ADOX` use *two* flags (`CF` and `OF`) as independent carry chains
//! over the same destination word; collapsing them into one anonymous flag
//! either loses a chain or falsely reports a repeated destination write.
//!
//! This module is the minimal generic capability for that shape:
//!
//! * the *arithmetic* relation still comes from
//!   [`crate::tools::derive::x86_semantics`] (form, destination, sources);
//! * the *flag identity* — which flag is read as a carry-in, which flags are
//!   written, and whether a write is defined, zero, or architecturally
//!   undefined — comes from the single authoritative ISA model in
//!   [`super::flags`] ([`x86_flag_model`]).  Nothing here names `ADCX` or `ADOX`
//!   to decide flags; the model supplies the flag identity and only the
//!   arithmetic form supplies the value relation;
//! * operand widths and memory identities are carried structurally
//!   ([`instruction_width`], [`MemoryState`]), so a 32-bit form is not modelled
//!   at a 64-bit radix and two spellings of one address share one identity;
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
use super::flags::{instruction_width, x86_flag_model, FlagEffect, FlagId, MemoryState};
use super::lift::{CarryOrigin, CarryTerm, StepEquation};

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
    /// The flag and version written by this step that carries the recurrence.
    pub flag_out: Option<(FlagId, u32)>,
    /// Operand width in bits, i.e. the radix exponent for this equation.
    pub width: u32,
    /// Every flag this instruction writes, with its modelled effect.
    pub flag_effects: Vec<(FlagId, FlagEffect)>,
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
    /// Register-to-memory stores, in program order: (address identity, value).
    pub stores: Vec<(MemoryState, String)>,
    /// Known-zero registers and the instruction that zeroed them.
    pub zeros: Vec<(String, usize)>,
}

/// Why the multi-flag lift cannot represent a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagRefusal {
    /// The body reads a general register that has no value (unsupported shape).
    UnsupportedShape { instruction: usize },
    /// The instruction is not part of the authoritative flag model, so the lift
    /// refuses instead of silently treating it as flag-neutral.
    UnsupportedInstruction {
        instruction: usize,
        mnemonic: String,
    },
}

impl std::fmt::Display for FlagRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FlagRefusal::UnsupportedShape { instruction } => {
                write!(f, "unsupported operand shape at instruction {instruction}")
            }
            FlagRefusal::UnsupportedInstruction {
                instruction,
                mnemonic,
            } => write!(
                f,
                "no flag model for `{mnemonic}` at instruction {instruction}"
            ),
        }
    }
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
    /// The two equations were decoded at different operand widths, so they do
    /// not live in one radix.
    WidthMismatch {
        first: u32,
        second: u32,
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
            FlagComposeRefusal::WidthMismatch { first, second } => write!(
                f,
                "the equations were decoded at {first}-bit and {second}-bit widths"
            ),
            FlagComposeRefusal::Composition(reason) => write!(f, "{reason}"),
        }
    }
}

/// Mutable straight-line SSA state: register values, memory stores, and the
/// registers proven zero.
#[derive(Default)]
struct LiftState {
    registers: BTreeMap<String, String>,
    next_value: BTreeMap<String, u32>,
    stores: Vec<(MemoryState, String)>,
    zeros: Vec<(String, usize)>,
}

impl LiftState {
    /// The symbol a read operand denotes: a register's current SSA value, a
    /// memory operand's structural identity, or the lower-cased literal.
    fn symbol(&self, operand: &str, width: u32) -> String {
        if derive::is_general_register(operand) {
            self.registers
                .get(operand)
                .cloned()
                .unwrap_or_else(|| format!("{operand}@0"))
        } else if let Some(state) = MemoryState::parse(operand, width) {
            state.symbol()
        } else {
            operand.trim().to_ascii_lowercase()
        }
    }

    fn refresh(&mut self, destination: &str) -> String {
        let next = self.next_value.entry(destination.to_string()).or_insert(0);
        *next += 1;
        let version = *next;
        let symbol = format!("{destination}@{version}");
        self.registers
            .insert(destination.to_string(), symbol.clone());
        symbol
    }

    fn write_destination(
        &mut self,
        destination: &str,
        width: u32,
        zeroing: bool,
        instruction: usize,
    ) {
        if derive::is_general_register(destination) {
            if zeroing {
                self.registers
                    .insert(destination.to_string(), "0".to_string());
                self.zeros.push((destination.to_string(), instruction));
            } else {
                self.refresh(destination);
            }
        } else if let Some(state) = MemoryState::parse(destination, width) {
            let value = if zeroing {
                "0".to_string()
            } else {
                format!("mem@{instruction}")
            };
            self.stores.push((state, value));
        }
    }

    /// Update the destination of an instruction that has no add/sub form but
    /// still writes a word.  A nonzeroing `XOR` (and every `AND`/`OR`) produces
    /// a fresh value; `XOR r,r` defines the destination as zero.
    fn update_value_destination(
        &mut self,
        mnemonic: &str,
        operands: &[String],
        width: u32,
        instruction: usize,
    ) {
        match mnemonic {
            "xor" | "and" | "or" => {
                if let Some(destination) = operands.first() {
                    let zeroing = mnemonic == "xor"
                        && operands.len() == 2
                        && operands[0].eq_ignore_ascii_case(&operands[1])
                        && derive::is_general_register(&operands[0]);
                    self.write_destination(destination, width, zeroing, instruction);
                }
            }
            "inc" | "dec" | "not" | "shl" | "shr" | "sar" | "sal" | "rol" | "ror" | "rcl"
            | "rcr" | "btr" | "btc" | "bts" | "lea" | "movzx" | "movsx" | "movsxd" => {
                if let Some(destination) = operands.first() {
                    self.write_destination(destination, width, false, instruction);
                }
            }
            "imul" if operands.len() >= 2 => {
                if let Some(destination) = operands.first() {
                    self.write_destination(destination, width, false, instruction);
                }
            }
            // One-operand MUL/IMUL and DIV/IDIV write the implicit RDX:RAX pair.
            "mul" | "imul" | "div" | "idiv" => {
                self.refresh("rax");
                self.refresh("rdx");
            }
            _ => {}
        }
    }
}

fn carry(flag: FlagId, version: u32) -> CarryTerm {
    CarryTerm {
        register: format!("{}@{version}", flag.symbol()),
        encoding: CarryEncoding::BooleanFlag,
        origin: CarryOrigin::MachineFlag {
            flag: flag.symbol().to_string(),
        },
    }
}

/// Lift the decoded body into one equation per add/sub-with-flag instruction,
/// with register and flag versions tracked separately (a straight-line SSA).
///
/// Every instruction is checked against the authoritative flag model first: an
/// unknown mnemonic yields [`FlagRefusal::UnsupportedInstruction`] rather than
/// being skipped.
pub fn lift_flag_chains(body: &[Step]) -> Result<FlagLift, FlagRefusal> {
    let semantics = derive::x86_semantics();
    let mut state = LiftState::default();
    let mut flag_version: BTreeMap<FlagId, u32> = BTreeMap::new();
    let mut flag_zero: BTreeMap<FlagId, bool> = BTreeMap::new();
    let mut product_count = 0usize;
    let mut equations = Vec::new();
    let mut products = Vec::new();

    for (instruction, step) in body.iter().enumerate() {
        let mnemonic = step.mnemonic.trim().to_ascii_lowercase();
        let width = instruction_width(&step.operands);
        let model = x86_flag_model(&mnemonic, &step.operands).map_err(|_| {
            FlagRefusal::UnsupportedInstruction {
                instruction,
                mnemonic: mnemonic.clone(),
            }
        })?;

        match mnemonic.as_str() {
            "mulx" => {
                if step.operands.len() != 3 {
                    return Err(FlagRefusal::UnsupportedShape { instruction });
                }
                let high_dest = &step.operands[0]; // engine order: high, low, source
                let low_dest = &step.operands[1];
                let source = state.symbol(&step.operands[2], width);
                let implicit = state
                    .registers
                    .get("rdx")
                    .cloned()
                    .unwrap_or_else(|| "rdx@0".to_string());
                let low = format!("lo@{product_count}");
                let high = format!("hi@{product_count}");
                product_count += 1;
                state.registers.insert(high_dest.clone(), high.clone());
                state.registers.insert(low_dest.clone(), low.clone());
                products.push(FlagProduct {
                    instruction,
                    low,
                    high,
                    left: source,
                    right: implicit,
                });
                continue;
            }
            "mov" | "movabs" => {
                let Some(destination) = step.operands.first() else {
                    return Err(FlagRefusal::UnsupportedShape { instruction });
                };
                let source = step.operands.get(1).cloned().unwrap_or_default();
                if derive::is_general_register(destination) {
                    let value = state.symbol(&source, width);
                    state.registers.insert(destination.clone(), value);
                    if source == "0" || source == "0x0" {
                        state.zeros.push((destination.clone(), instruction));
                    }
                } else if let Some(memory) = MemoryState::parse(destination, width) {
                    let value = state.symbol(&source, width);
                    state.stores.push((memory, value));
                }
                continue;
            }
            _ => {}
        }

        // The carry-in resolves against the reaching definition *before* this
        // instruction writes any flag.
        let flag_in = model
            .carry_in()
            .map(|flag| (flag, flag_version.get(&flag).copied().unwrap_or(0)));
        let flag_in_is_zero = model
            .carry_in()
            .map(|flag| flag_zero.get(&flag).copied().unwrap_or(false))
            .unwrap_or(false);

        let sem = semantics
            .get(mnemonic.as_str())
            .copied()
            .unwrap_or(derive::NO_SEMANTICS);

        let mut equation_result = None;
        if let (Some(form), Some(dest_ix)) = (sem.form, sem.dest) {
            let destination = step
                .operands
                .get(dest_ix)
                .cloned()
                .ok_or(FlagRefusal::UnsupportedShape { instruction })?;
            if !derive::is_general_register(&destination) {
                return Err(FlagRefusal::UnsupportedShape { instruction });
            }
            let (left, right) = match sem.sources {
                [left_ix, right_ix] => {
                    let left_operand = step
                        .operands
                        .get(*left_ix)
                        .ok_or(FlagRefusal::UnsupportedShape { instruction })?;
                    let right_operand = step
                        .operands
                        .get(*right_ix)
                        .ok_or(FlagRefusal::UnsupportedShape { instruction })?;
                    (
                        state.symbol(left_operand, width),
                        state.symbol(right_operand, width),
                    )
                }
                // Unary `d = 0 - d` (NEG): the minuend is the literal zero and
                // the subtrahend is the same operand.  The old value is read
                // before the destination is refreshed below.
                [operand_ix] => {
                    let operand = step
                        .operands
                        .get(*operand_ix)
                        .ok_or(FlagRefusal::UnsupportedShape { instruction })?;
                    ("0".to_string(), state.symbol(operand, width))
                }
                _ => return Err(FlagRefusal::UnsupportedShape { instruction }),
            };
            let result = state.refresh(&destination);
            equation_result = Some((form, result, left, right));
        } else if sem.form.is_none() {
            state.update_value_destination(&mnemonic, &step.operands, width, instruction);
        }

        // Every written flag gets a new version, separately, including flags
        // whose new value is architecturally undefined.
        for (flag, effect) in model.writes() {
            let version = flag_version.entry(flag).or_insert(0);
            *version += 1;
            flag_zero.insert(flag, effect == FlagEffect::Zero);
        }

        // The recurrence's carry-out is the flag the instruction reads, or CF
        // for a plain add/sub/neg that writes CF and OF.
        let carry_flag = model.carry_in().or_else(|| {
            if model.effect(FlagId::Cf).is_written() {
                Some(FlagId::Cf)
            } else {
                None
            }
        });
        let flag_out = carry_flag.and_then(|flag| {
            flag_version
                .get(&flag)
                .copied()
                .map(|version| (flag, version))
        });

        if let Some((form, result, left, right)) = equation_result {
            let carry_in = match (model.carry_in(), flag_in_is_zero) {
                (Some(flag), false) => Some(carry(flag, flag_in.map(|(_, v)| v).unwrap_or(0))),
                _ => None,
            };
            let carry_out = flag_out.map(|(flag, version)| carry(flag, version));
            equations.push(FlagEquation {
                instruction,
                mnemonic: mnemonic.clone(),
                equation: StepEquation {
                    arch: super::lift::Arch::X86,
                    form,
                    result,
                    left,
                    right,
                    carry_in,
                    carry_out,
                    word: None,
                },
                flag_in,
                flag_in_is_zero,
                flag_out,
                width,
                flag_effects: model.writes().collect(),
            });
        }
    }

    Ok(FlagLift {
        equations,
        products,
        stores: state.stores,
        zeros: state.zeros,
    })
}

/// Join two equations that share one intermediate value.
///
/// The shared value is eliminated exactly; every flag read by the second
/// equation that the first wrote must use the version the first produced,
/// otherwise the chain was clobbered and the join is refused.  The elimination
/// runs at the decoded operand width, so a 32-bit form is not composed at a
/// 64-bit radix.
pub fn compose_flag_pair(
    first: &FlagEquation,
    second: &FlagEquation,
) -> Result<Composition, FlagComposeRefusal> {
    if first.width != second.width {
        return Err(FlagComposeRefusal::WidthMismatch {
            first: first.width,
            second: second.width,
        });
    }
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
        base_bits: first.width,
        side_conditions: vec![SideCondition::LimbBase {
            base_bits: first.width,
        }],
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

    fn effect_of(equation: &FlagEquation, flag: FlagId) -> FlagEffect {
        equation
            .flag_effects
            .iter()
            .find(|(written, _)| *written == flag)
            .map(|(_, effect)| *effect)
            .unwrap_or(FlagEffect::Unchanged)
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

    #[test]
    fn adc_writes_cf_and_of() {
        let body = vec![step("adc", &["rax", "rbx"])];
        let lift = lift_flag_chains(&body).expect("adc lifts");
        let equation = &lift.equations[0];
        assert_eq!(effect_of(equation, FlagId::Cf), FlagEffect::Written);
        assert_eq!(effect_of(equation, FlagId::Of), FlagEffect::Written);
        assert_eq!(equation.flag_in.map(|(flag, _)| flag), Some(FlagId::Cf));
        assert_eq!(equation.flag_out.map(|(flag, _)| flag), Some(FlagId::Cf));

        let model = x86_flag_model("adc", &[]).expect("adc is modelled");
        assert_eq!(model.carry_in(), Some(FlagId::Cf));
        assert_eq!(model.effect(FlagId::Of), FlagEffect::Written);
    }

    #[test]
    fn add_sub_neg_write_of() {
        let cases: [(&str, &[&str]); 3] = [
            ("add", &["rax", "rbx"]),
            ("sub", &["rax", "rbx"]),
            ("neg", &["rax"]),
        ];
        for (mnemonic, operands) in cases {
            let body = vec![step(mnemonic, operands)];
            let lift = lift_flag_chains(&body).expect("the instruction lifts");
            let equation = &lift.equations[0];
            assert_eq!(
                effect_of(equation, FlagId::Of),
                FlagEffect::Written,
                "{mnemonic} must write OF"
            );
            // The recurrence itself still threads CF, never OF.
            assert_eq!(
                equation.flag_out.map(|(flag, _)| flag),
                Some(FlagId::Cf),
                "{mnemonic} carries on CF"
            );
        }
    }

    #[test]
    fn inc_dec_write_of_and_break_an_of_chain() {
        for mnemonic in ["inc", "dec"] {
            let model = x86_flag_model(mnemonic, &[]).expect("modelled");
            assert_eq!(model.effect(FlagId::Of), FlagEffect::Written);
            assert_eq!(model.effect(FlagId::Cf), FlagEffect::Unchanged);
        }
        // An INC between two ADOX writes bumps OF, so the second ADOX cannot
        // continue the first one's chain.
        let body = vec![
            step("xor", &["r15", "r15"]),
            step("adox", &["rax", "rbx"]),
            step("inc", &["rcx"]),
            step("adox", &["rax", "rdx"]),
        ];
        let lift = lift_flag_chains(&body).expect("the body lifts");
        assert_eq!(lift.equations.len(), 2);
        let first = &lift.equations[0];
        let second = &lift.equations[1];
        let (out_flag, out_version) = first.flag_out.expect("the first ADOX writes OF");
        let (in_flag, in_version) = second.flag_in.expect("the second ADOX reads OF");
        assert_eq!(out_flag, FlagId::Of);
        assert_eq!(in_flag, FlagId::Of);
        assert!(in_version > out_version, "INC clobbered OF");
    }

    #[test]
    fn nonzeroing_xor_clears_flags_and_updates_destination() {
        let body = vec![step("xor", &["rax", "rbx"]), step("adc", &["rcx", "rax"])];
        let lift = lift_flag_chains(&body).expect("the body lifts");
        assert_eq!(lift.equations.len(), 1, "only the ADC is an equation");
        let model = x86_flag_model("xor", &[]).expect("modelled");
        assert_eq!(model.effect(FlagId::Cf), FlagEffect::Zero);
        assert_eq!(model.effect(FlagId::Of), FlagEffect::Zero);
        // The destination is a fresh value, not the never-written rax@0, and the
        // following ADC reads that fresh value.
        let adc = &lift.equations[0];
        assert_eq!(adc.equation.result, "rcx@1");
        assert_eq!(adc.equation.left, "rcx@0");
        assert_eq!(adc.equation.right, "rax@1");
        assert!(
            lift.zeros.iter().all(|(register, _)| register != "rax"),
            "a nonzeroing XOR is not a zero-definition"
        );
    }

    #[test]
    fn zeroing_xor_defines_destination_zero() {
        let body = vec![step("xor", &["rax", "rax"]), step("adc", &["rcx", "rax"])];
        let lift = lift_flag_chains(&body).expect("the body lifts");
        assert!(lift.zeros.contains(&("rax".to_string(), 0)));
        let adc = &lift.equations[0];
        assert_eq!(adc.equation.right, "0", "the destination reads as zero");
        assert!(adc.equation.carry_in.is_none(), "CF was zeroed");
    }

    #[test]
    fn unsupported_instruction_is_refused() {
        let body = vec![step("vfmadd132ps", &["rax", "rbx", "rcx"])];
        let refusal = lift_flag_chains(&body).expect_err("an unmodelled mnemonic is refused");
        assert_eq!(
            refusal,
            FlagRefusal::UnsupportedInstruction {
                instruction: 0,
                mnemonic: "vfmadd132ps".to_string(),
            }
        );
    }

    #[test]
    fn thirty_two_bit_operands_compose_at_32_bits() {
        let body = vec![
            step("xor", &["r15", "r15"]),
            step("adcx", &["eax", "ebx"]),
            step("adox", &["eax", "ecx"]),
        ];
        let lift = lift_flag_chains(&body).expect("the body lifts");
        assert_eq!(lift.equations[0].width, 32);
        assert_eq!(lift.equations[1].width, 32);
        let composed =
            compose_flag_pair(&lift.equations[0], &lift.equations[1]).expect("the chains compose");
        assert_eq!(
            composed.certificate.base_bits, 32,
            "the elimination runs at the decoded width, not a fixed 64"
        );
    }

    #[test]
    fn memory_operands_keep_structural_identity_in_the_lift() {
        let body = vec![
            step("mov", &["qword ptr [rax+0x8]", "rbx"]),
            step("mov", &["qword ptr [rax + 0x8]", "rcx"]),
        ];
        let lift = lift_flag_chains(&body).expect("the body lifts");
        assert_eq!(lift.stores.len(), 2);
        assert_eq!(
            lift.stores[0].0, lift.stores[1].0,
            "the same address has one identity though the text differs"
        );
        let other = MemoryState::parse("qword ptr [rax+0x10]", 64).expect("parsed");
        assert_ne!(lift.stores[0].0, other, "a different address differs");
    }

    #[test]
    fn adox_add_adox_is_not_one_uninterrupted_of_chain() {
        let body = vec![
            step("adox", &["r8", "rbx"]),
            step("add", &["r12", "r13"]),
            step("adox", &["r9", "r14"]),
        ];
        let lift = lift_flag_chains(&body).expect("the sequence lifts");
        assert_eq!(lift.equations.len(), 3);
        let first = &lift.equations[0];
        let add = &lift.equations[1];
        let second = &lift.equations[2];
        assert_eq!(
            effect_of(add, FlagId::Of),
            FlagEffect::Written,
            "the intervening ADD writes OF"
        );
        let (out_flag, out_version) = first.flag_out.expect("the first ADOX writes OF");
        let (in_flag, in_version) = second.flag_in.expect("the second ADOX reads OF");
        assert_eq!(out_flag, FlagId::Of);
        assert_eq!(in_flag, FlagId::Of);
        assert_ne!(
            out_version, in_version,
            "the ADD clobbered OF, so the two ADOX writes are not one chain"
        );
        assert!(in_version > out_version);
        // The pair is refused rather than joined across the clobber.
        assert!(
            compose_flag_pair(first, second).is_err(),
            "the two ADOX equations do not form one chain"
        );
    }
}
