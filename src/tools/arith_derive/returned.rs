//! Derive the returned register from the decoded return transition (T11.30.4).
//!
//! The `madd` exit used to embed the source register of the final move as a
//! literal (`read X6`).  The value that crosses the loop boundary is the carried
//! endpoint's low word; the routine returns it by moving that word into the
//! architecture's ABI return register immediately before `ret` (an x86 epilogue
//! may interleave `pop`s).  This module reads that transition out of the decoded
//! instruction stream:
//!
//!  * the *returned* register is the destination of the terminal register move
//!    (`X0` on AArch64, `RAX` on x86-64),
//!  * the *endpoint* is its source (the carried low word, `X6` / `R13`),
//!  * the *high* word is the register that the endpoint was most recently
//!    loaded from by an earlier move (`X7` / `R14`).
//!
//! Nothing here names a routine, a curve or a theorem.  The only architecture
//! input is [`Arch`], which selects the backend's register spelling; the same
//! routine handles AArch64 and x86-64, so a different ABI register needs only a
//! different backend, not a second proof architecture.

use super::lift::Arch;
use crate::tools::derive::{self, Step};

/// The decoded register transfer at the end of the routine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnTransition {
    /// The destination of the terminal move, in HOL spelling (`X0`, `RAX`).
    pub returned: String,
    /// The carried endpoint's low word, the source of that move (`X6`, `R13`).
    pub endpoint: String,
    /// The carried endpoint's high word, if an earlier move feeds the endpoint
    /// (`X7`, `R14`).
    pub endpoint_high: Option<String>,
}

/// True when the instruction belongs to an ABI epilogue rather than the
/// routine's computational body: a return, a `pop`, `leave`, or a write to the
/// stack pointer.  These are skipped while searching backwards for the move
/// that transfers the carried word into the return register.
fn is_epilogue(step: &Step) -> bool {
    if matches!(
        step.mnemonic.as_str(),
        "ret" | "retq" | "pop" | "popq" | "leave"
    ) {
        return true;
    }
    step.operands
        .first()
        .map(|dst| {
            let d = dst.trim().trim_start_matches('%').to_ascii_lowercase();
            d == "sp" || d == "rsp" || d == "esp"
        })
        .unwrap_or(false)
}

fn hol_reg(operand: &str) -> String {
    operand.trim().trim_start_matches('%').to_ascii_uppercase()
}

fn is_move(step: &Step) -> bool {
    matches!(step.mnemonic.as_str(), "mov" | "movq" | "movl")
}

fn register_move(step: &Step) -> Option<(&str, &str)> {
    if !is_move(step) || step.operands.len() != 2 {
        return None;
    }
    let (dst, src) = (step.operands[0].as_str(), step.operands[1].as_str());
    if derive::is_general_register(dst) && derive::is_general_register(src) {
        Some((dst, src))
    } else {
        None
    }
}

/// Derive the returned register, the carried endpoint and its high word from the
/// decoded slice.  `ret_step` is the index of the terminating `ret`.
///
/// Returns `None` when the instruction immediately before the (possibly
/// epilogue-padded) return is not a register-to-register move, because then the
/// carried word does not determine the returned value by a move.
pub fn derive_return_transition(
    steps: &[Step],
    ret_step: usize,
    arch: Arch,
) -> Option<ReturnTransition> {
    // The backend decides the register spelling; both spellings are the
    // upper-case HOL names, but routing through `arch` keeps the derivation an
    // explicit function of the selected backend.
    let spell = |operand: &str| match arch {
        Arch::Arm | Arch::X86 => hol_reg(operand),
    };

    let limit = ret_step.min(steps.len());
    let return_move = (0..limit).rev().find_map(|index| {
        let step = &steps[index];
        if is_epilogue(step) {
            return None;
        }
        // The last non-epilogue instruction is the only candidate.  If it is not
        // a register move the return value is not a carried word by this path.
        Some(register_move(step).map(|(dst, src)| (dst.to_string(), src.to_string())))
    })??;

    let (returned, endpoint_src) = return_move;
    let endpoint = spell(&endpoint_src);

    // The carried high word is the source of the most recent move into the
    // endpoint before the return transfer (the epilogue rotation
    // `mov x6,x7` / `mov r13,r14`).
    let return_index = (0..limit)
        .rev()
        .find(|&index| {
            let step = &steps[index];
            !is_epilogue(step) && register_move(step).is_some()
        })
        .expect("the return move was just located");
    let endpoint_high = (0..return_index).rev().find_map(|index| {
        register_move(&steps[index]).and_then(|(dst, src)| {
            if spell(dst) == endpoint && derive::is_general_register(src) {
                Some(spell(src))
            } else {
                None
            }
        })
    });

    Some(ReturnTransition {
        returned: spell(&returned),
        endpoint,
        endpoint_high,
    })
}
