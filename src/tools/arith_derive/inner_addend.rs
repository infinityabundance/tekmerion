//! Derive where the destination limb enters the inner accumulator relation from
//! the decoded loop code shape (T11.71.1b).
//!
//! The `madd` family has two code shapes for the per-pass destination limb, and
//! they place the limb in different parts of the conservation:
//!
//! * **loads-destination** -- the pass loads the destination limb into an
//!   accumulator register and adds it with carry before the products
//!   (AArch64 `ldr x8, [x1, x9, lsl #3]` then `adds`/`adcs`/`adc`).  The pass
//!   accumulator starts at `carried + z[i]`, so the accumulator relation carries
//!   a `val (read (memory ... z+8i))` addend.
//! * **stores-at-end** -- the pass accumulates only into registers and adds the
//!   destination limb at the store (x86 `add qword ptr [rsi], r13` at the inner
//!   end).  The pass accumulator has no destination addend; the limb enters the
//!   conservation at the store, not in the pass relation.
//!
//! The classification is read from the *decoded instruction effects*, never from
//! an architecture name:
//!
//!  * a step is a **load into the accumulator** when its modelled write set
//!    contains an accumulator register and one of its operand spellings is a
//!    memory operand (`lea` is excluded: it names memory but computes an
//!    address and reads no data);
//!  * a step is a **store of the accumulator** when it writes memory and one of
//!    its non-memory value operands is an accumulator register.
//!
//! A loop that loads the destination limb into the accumulator is
//! [`InnerAccumulatorAddend::LoadsDestination`] even if it also stores at the
//! end (the ARM shape does both).  A loop that accumulates only into registers
//! and stores at the end is [`InnerAccumulatorAddend::StoresAtEnd`].  A loop
//! that does neither is refused by name; nothing defaults to an ISA-shaped
//! guess.

use crate::tools::derive::{instruction_effects, Step};

/// Where the destination limb enters the inner accumulator relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InnerAccumulatorAddend {
    /// The loop loads the destination limb into the accumulator before the pass
    /// (the ARM shape): the relation carries a memory-read addend.
    LoadsDestination,
    /// The loop accumulates only into registers and adds the destination limb at
    /// the store (the x86 shape): the pass accumulator has no addend.
    StoresAtEnd,
}

/// Why the accumulator addend could not be placed from the decoded shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InnerAddendRefusal {
    /// No accumulator register was supplied to classify against.
    NoAccumulator,
    /// A decoded instruction has no modelled effect, so the write set is
    /// unknown and the shape cannot be attributed.
    UnknownSemantics(String),
    /// The decoded loop neither loads the destination limb into the accumulator
    /// nor stores the accumulator into memory.
    UnrecognizedShape,
}

impl std::fmt::Display for InnerAddendRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InnerAddendRefusal::NoAccumulator => {
                write!(f, "no accumulator register was supplied")
            }
            InnerAddendRefusal::UnknownSemantics(mnemonic) => {
                write!(f, "unknown semantics: {mnemonic}")
            }
            InnerAddendRefusal::UnrecognizedShape => write!(
                f,
                "the decoded loop neither loads the destination into the accumulator \
                 nor stores the accumulator at the end"
            ),
        }
    }
}

impl std::error::Error for InnerAddendRefusal {}

/// Canonicalise an operand spelling for register comparison.
fn lower(token: &str) -> String {
    token.trim().trim_start_matches('%').to_ascii_lowercase()
}

/// A memory operand in either decoded syntax (`[..]` AArch64/Intel, `(..)`
/// AT&T).
fn is_memory_operand(operand: &str) -> bool {
    operand.contains('[') || operand.contains('(')
}

fn names_accumulator(operand: &str, accumulator: &[String]) -> bool {
    let token = lower(operand);
    accumulator.iter().any(|register| lower(register) == token)
}

/// Classify the per-pass destination-limb placement from the decoded body.
///
/// The three ranges are 1-based, inclusive step numbers exactly as the emitter's
/// [`super::BodyDecomposition`] states them.  Steps outside `steps` are skipped;
/// an instruction with no modelled effect is a named refusal rather than an
/// unknown write set.
pub fn derive_inner_addend(
    steps: &[Step],
    prologue: (usize, usize),
    inner: (usize, usize),
    epilogue: (usize, usize),
    accumulator: &[String],
    arch: &str,
) -> Result<InnerAccumulatorAddend, InnerAddendRefusal> {
    if accumulator.is_empty() {
        return Err(InnerAddendRefusal::NoAccumulator);
    }
    let mut loads = false;
    let mut stores = false;
    for (lo, hi) in [prologue, inner, epilogue] {
        for abs in lo..=hi {
            if abs == 0 {
                continue;
            }
            let Some(step) = steps.get(abs.saturating_sub(1)) else {
                continue;
            };
            let effects = instruction_effects(step, arch)
                .map_err(|error| InnerAddendRefusal::UnknownSemantics(error.to_string()))?;
            let writes_accumulator = effects
                .registers
                .iter()
                .any(|register| names_accumulator(register, accumulator));
            let reads_memory = step
                .operands
                .iter()
                .any(|operand| is_memory_operand(operand));
            let is_lea = step.mnemonic.eq_ignore_ascii_case("lea");
            if writes_accumulator && reads_memory && !is_lea {
                loads = true;
            }
            if effects.writes_memory
                && step
                    .operands
                    .iter()
                    .filter(|operand| !is_memory_operand(operand))
                    .any(|operand| names_accumulator(operand, accumulator))
            {
                stores = true;
            }
        }
    }
    match (loads, stores) {
        (true, _) => Ok(InnerAccumulatorAddend::LoadsDestination),
        (false, true) => Ok(InnerAccumulatorAddend::StoresAtEnd),
        (false, false) => Err(InnerAddendRefusal::UnrecognizedShape),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
        Step {
            index,
            mnemonic: mnemonic.to_string(),
            operands: operands.iter().map(|s| s.to_string()).collect(),
            raw: String::new(),
            address: index as i64 * 4,
        }
    }

    fn acc() -> Vec<String> {
        vec!["r13".to_string(), "r14".to_string(), "r15".to_string()]
    }

    #[test]
    fn a_load_into_the_accumulator_carries_a_memory_addend() {
        // The ARM prologue: `ldr x8, [x1, x9, lsl #3]` into the high word.
        let steps = vec![
            step(0, "ldr", &["x8", "[x1, x9, lsl #3]"]),
            step(1, "adds", &["x6", "x6", "x8"]),
            step(2, "str", &["x6", "[x1, x9, lsl #3]"]),
        ];
        assert_eq!(
            derive_inner_addend(
                &steps,
                (1, 1),
                (2, 2),
                (3, 3),
                &["x6".to_string(), "x7".to_string(), "x8".to_string()],
                "arm"
            ),
            Ok(InnerAccumulatorAddend::LoadsDestination)
        );
    }

    #[test]
    fn a_store_of_the_accumulator_at_the_end_has_no_addend() {
        // The x86 body: accumulate registers, then `add qword ptr [rsi], r13`.
        let steps = vec![
            step(0, "add", &["r13", "rax"]),
            step(1, "adc", &["r14", "rdx"]),
            step(2, "adc", &["r15", "0x0"]),
            step(3, "add", &["[rsi]", "r13"]),
        ];
        assert_eq!(
            derive_inner_addend(&steps, (1, 1), (1, 3), (4, 4), &acc(), "x86"),
            Ok(InnerAccumulatorAddend::StoresAtEnd)
        );
    }

    #[test]
    fn a_loop_with_neither_access_is_refused_by_name() {
        let steps = vec![step(0, "add", &["r13", "rax"])];
        assert_eq!(
            derive_inner_addend(&steps, (1, 1), (1, 1), (1, 1), &acc(), "x86"),
            Err(InnerAddendRefusal::UnrecognizedShape)
        );
    }

    #[test]
    fn no_accumulator_is_refused_by_name() {
        let steps = vec![step(0, "add", &["[rsi]", "r13"])];
        assert_eq!(
            derive_inner_addend(&steps, (1, 1), (1, 1), (1, 1), &[], "x86"),
            Err(InnerAddendRefusal::NoAccumulator)
        );
    }

    #[test]
    fn an_unmodelled_instruction_is_refused_by_name() {
        let steps = vec![step(0, "frobnicate", &["r13", "r14"])];
        assert!(matches!(
            derive_inner_addend(&steps, (1, 1), (1, 1), (1, 1), &acc(), "x86"),
            Err(InnerAddendRefusal::UnknownSemantics(_))
        ));
    }

    #[test]
    fn a_lea_naming_memory_is_not_a_load_into_the_accumulator() {
        // `lea` computes an address; it must not be read as a destination load.
        let steps = vec![step(0, "lea", &["r13", "[rcx + rax*8]"])];
        assert_eq!(
            derive_inner_addend(&steps, (1, 1), (1, 1), (1, 1), &acc(), "x86"),
            Err(InnerAddendRefusal::UnrecognizedShape)
        );
    }

    #[test]
    fn a_load_that_still_stores_at_the_end_is_loads_destination() {
        // The ARM shape does both; the load dominates the classification.
        let steps = vec![
            step(0, "ldr", &["x8", "[x1, x9, lsl #3]"]),
            step(1, "str", &["x6", "[x1, x9, lsl #3]"]),
        ];
        assert_eq!(
            derive_inner_addend(
                &steps,
                (1, 1),
                (1, 1),
                (2, 2),
                &["x6".to_string(), "x7".to_string(), "x8".to_string()],
                "arm"
            ),
            Ok(InnerAccumulatorAddend::LoadsDestination)
        );
    }
}
