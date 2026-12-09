//! T11.63.5 — the generic branch-resolution obligation.
//!
//! A conditional branch is decided from three decoded facts:
//!
//! * which flags the branch reads — [`ConditionCode`], the authoritative
//!   condition table in [`super::flags`];
//! * which flags the compare writes — [`x86_flag_model`], the authoritative
//!   effect table in the same module;
//! * a certificate for one edge, derived by the caller from the loop bounds and
//!   the decoded values (the numeric fact the flags reduce to).
//!
//! With a certificate the obligation **continues on the certified edge**; with
//! none it **splits into two typed paths** (the positive predicate and its
//! complement).  A compare that does not produce the branch's flags, a branch
//! whose condition is unknown, or a compare that leaves a read flag undefined is
//! **refused** rather than guessed.  Nothing here names a routine, a register or
//! a step number: the subject is the decoded instruction pair.
//!
//! The flag model is verified before the condition is accepted.  That ordering
//! matters: `jbe` after `inc` is a well-formed condition over `CF`/`ZF`, but
//! `inc` leaves `CF` alone, so the branch's `CF` belongs to an earlier
//! instruction and cannot be attributed to this compare.  The obligation refuses
//! that instead of silently using the stale flag.

use super::flags::{x86_flag_model, ConditionCode, FlagEffect, FlagId};
use crate::tools::derive::Step;

/// Which edge of a conditional branch a certificate establishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchEdge {
    /// The branch is taken (control transfers to the target).
    Taken,
    /// The branch falls through to the next instruction.
    NotTaken,
}

impl BranchEdge {
    /// `true` for the taken edge.
    pub fn taken(self) -> bool {
        matches!(self, BranchEdge::Taken)
    }
}

/// A certified fact about the compared values.
///
/// `numeric` is the predicate the condition reduces to once the flag writes are
/// read back (for a `sub a,b; jbe` this is `val a <= val b`); `premise` is the
/// loop-bound fact it follows from (for a PADOWN inner pass, `~(extent = 0)`
/// when the edge is not taken).  The caller proves `numeric` from `premise`; the
/// obligation only records that the edge is certified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchCertificate {
    pub edge: BranchEdge,
    pub numeric: String,
    pub premise: String,
}

/// The decoded subject of a branch: the compare that set the flags and the
/// branch that reads them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchSubject {
    pub compare_mnemonic: String,
    pub compare_operands: Vec<String>,
    pub branch_mnemonic: String,
    pub condition: ConditionCode,
}

impl BranchSubject {
    /// The flags the branch reads.
    pub fn flags_read(&self) -> &'static [FlagId] {
        self.condition.reads()
    }
}

/// The outcome of the obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchResolution {
    /// The condition and certificate select one edge.
    Resolved {
        subject: BranchSubject,
        edge: BranchEdge,
        /// The positive flag predicate (`read CF s \/ read ZF s`).
        predicate: String,
        /// The numeric fact the certificate supplied.
        numeric: String,
    },
    /// No certificate: the branch is split into two typed paths.
    Split {
        subject: BranchSubject,
        /// The predicate for the taken path.
        taken: String,
        /// The predicate for the not-taken path.
        not_taken: String,
    },
}

impl BranchResolution {
    /// The flag-level fact to assume before stepping the branch, when the edge is
    /// resolved: the predicate itself for the taken edge and its negation for the
    /// not-taken edge.  `None` for a split (both paths remain).
    pub fn assumption(&self) -> Option<String> {
        match self {
            BranchResolution::Resolved {
                edge, predicate, ..
            } => Some(if edge.taken() {
                predicate.clone()
            } else {
                format!("~{predicate}")
            }),
            BranchResolution::Split { .. } => None,
        }
    }
}

/// Why the obligation could not be formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchRefusal {
    /// The first instruction does not write any modelled flag.
    NotACompare { mnemonic: String },
    /// The second instruction is not a conditional branch.
    NotConditional { mnemonic: String },
    /// The flag model does not cover the compare.
    UnknownFlagModel { mnemonic: String },
    /// The compare does not write every flag the branch reads.
    FlagsNotProduced {
        branch: String,
        reads: Vec<FlagId>,
        compare_writes: Vec<FlagId>,
    },
    /// The compare leaves a flag the branch reads architecturally undefined.
    UndefinedComparison { branch: String, flags: Vec<FlagId> },
}

impl std::fmt::Display for BranchRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BranchRefusal::NotACompare { mnemonic } => {
                write!(f, "`{mnemonic}` writes no flag, so it is not a compare")
            }
            BranchRefusal::NotConditional { mnemonic } => {
                write!(f, "`{mnemonic}` is not a conditional branch")
            }
            BranchRefusal::UnknownFlagModel { mnemonic } => {
                write!(f, "no flag model for `{mnemonic}`")
            }
            BranchRefusal::FlagsNotProduced {
                branch,
                reads,
                compare_writes,
            } => write!(
                f,
                "`{branch}` reads {:?}, but the compare writes only {:?}",
                reads, compare_writes
            ),
            BranchRefusal::UndefinedComparison { branch, flags } => write!(
                f,
                "`{branch}` reads {:?}, which the compare leaves undefined",
                flags
            ),
        }
    }
}

impl std::error::Error for BranchRefusal {}

/// Decode the branch subject, verifying the flag model of the compare.
///
/// The branch condition is accepted only when *every* flag it reads is written
/// (and defined) by the compare.  An `Undefined` write is refused: the branch
/// would be reading a value the architecture does not define.
pub fn decode_branch(compare: &Step, branch: &Step) -> Result<BranchSubject, BranchRefusal> {
    let condition = ConditionCode::from_mnemonic(&branch.mnemonic).ok_or_else(|| {
        BranchRefusal::NotConditional {
            mnemonic: branch.mnemonic.clone(),
        }
    })?;
    let model = x86_flag_model(&compare.mnemonic, &compare.operands).map_err(|error| {
        BranchRefusal::UnknownFlagModel {
            mnemonic: error_display(error),
        }
    })?;
    if !model.writes_any() {
        return Err(BranchRefusal::NotACompare {
            mnemonic: compare.mnemonic.clone(),
        });
    }
    let writes: Vec<(FlagId, FlagEffect)> = model.writes().collect();
    let compare_writes: Vec<FlagId> = writes.iter().map(|(flag, _)| *flag).collect();
    let reads = condition.reads();
    // Every read flag must be written by this compare.
    let missing: Vec<FlagId> = reads
        .iter()
        .copied()
        .filter(|flag| !writes.iter().any(|(written, _)| written == flag))
        .collect();
    if !missing.is_empty() {
        return Err(BranchRefusal::FlagsNotProduced {
            branch: branch.mnemonic.clone(),
            reads: missing,
            compare_writes,
        });
    }
    let undefined: Vec<FlagId> = reads
        .iter()
        .copied()
        .filter(|flag| {
            writes
                .iter()
                .any(|(written, effect)| written == flag && *effect == FlagEffect::Undefined)
        })
        .collect();
    if !undefined.is_empty() {
        return Err(BranchRefusal::UndefinedComparison {
            branch: branch.mnemonic.clone(),
            flags: undefined,
        });
    }
    Ok(BranchSubject {
        compare_mnemonic: compare.mnemonic.clone(),
        compare_operands: compare.operands.clone(),
        branch_mnemonic: branch.mnemonic.clone(),
        condition,
    })
}

fn error_display(error: super::flags::FlagModelRefusal) -> String {
    use super::flags::FlagModelRefusal::*;
    match error {
        Unsupported { mnemonic } => mnemonic,
    }
}

/// Resolve a branch.
///
/// `state` names the state variable the branch's flags are read from (the
/// pre-state of the branch step).  With `certificate` the obligation continues on
/// the certified edge and [`BranchResolution::assumption`] gives the flag fact to
/// assume; without one it splits into the two typed paths.
pub fn resolve_branch(
    compare: &Step,
    branch: &Step,
    state: &str,
    certificate: Option<&BranchCertificate>,
) -> Result<BranchResolution, BranchRefusal> {
    let subject = decode_branch(compare, branch)?;
    let predicate = subject.condition.render(state);
    match certificate {
        Some(cert) => Ok(BranchResolution::Resolved {
            subject,
            edge: cert.edge,
            predicate,
            numeric: cert.numeric.clone(),
        }),
        None => {
            let not_taken = subject.condition.negate().render(state);
            Ok(BranchResolution::Split {
                subject,
                taken: predicate,
                not_taken,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(mnemonic: &str, operands: &[&str]) -> Step {
        Step {
            index: 0,
            mnemonic: mnemonic.to_string(),
            operands: operands.iter().map(|s| s.to_string()).collect(),
            raw: String::new(),
            address: 0,
        }
    }

    fn sub_jbe() -> (Step, Step) {
        (step("sub", &["rbx", "rax"]), step("jbe", &["0x6b"]))
    }

    #[test]
    fn taken_edge_continues_on_the_predicate() {
        let (compare, branch) = sub_jbe();
        let cert = BranchCertificate {
            edge: BranchEdge::Taken,
            numeric: "val a <= val b".into(),
            premise: "extent = 0".into(),
        };
        let resolution = resolve_branch(&compare, &branch, "s11", Some(&cert)).expect("resolved");
        assert_eq!(
            resolution.assumption().as_deref(),
            Some("(read CF s11 \\/ read ZF s11)")
        );
        assert!(matches!(
            resolution,
            BranchResolution::Resolved {
                edge: BranchEdge::Taken,
                ..
            }
        ));
    }

    #[test]
    fn not_taken_edge_continues_on_the_complement() {
        let (compare, branch) = sub_jbe();
        let cert = BranchCertificate {
            edge: BranchEdge::NotTaken,
            numeric: "val a > val b".into(),
            premise: "~(extent = 0)".into(),
        };
        let resolution = resolve_branch(&compare, &branch, "s11", Some(&cert)).expect("resolved");
        assert_eq!(
            resolution.assumption().as_deref(),
            Some("~(read CF s11 \\/ read ZF s11)")
        );
    }

    #[test]
    fn no_certificate_splits_into_two_paths() {
        let (compare, branch) = sub_jbe();
        let resolution = resolve_branch(&compare, &branch, "s11", None).expect("split");
        match resolution {
            BranchResolution::Split {
                taken, not_taken, ..
            } => {
                assert_eq!(taken, "(read CF s11 \\/ read ZF s11)");
                assert_eq!(not_taken, "(~read CF s11 /\\ ~read ZF s11)");
            }
            other => panic!("expected a split, got {other:?}"),
        }
    }

    #[test]
    fn a_compare_that_does_not_write_the_read_flag_is_refused() {
        // `inc` writes ZF but deliberately leaves CF alone, so `jb` cannot be
        // attributed to it.
        let (compare, branch) = (step("inc", &["rbx"]), step("jb", &["0x6b"]));
        assert_eq!(
            decode_branch(&compare, &branch),
            Err(BranchRefusal::FlagsNotProduced {
                branch: "jb".into(),
                reads: vec![FlagId::Cf],
                compare_writes: vec![FlagId::Of, FlagId::Sf, FlagId::Zf, FlagId::Af, FlagId::Pf],
            })
        );
    }

    #[test]
    fn an_undefined_comparison_is_refused() {
        // `mul` defines CF/OF but leaves ZF undefined; `jbe` reads ZF.
        let (compare, branch) = (step("mul", &["rcx"]), step("jbe", &["0x6b"]));
        assert_eq!(
            decode_branch(&compare, &branch),
            Err(BranchRefusal::UndefinedComparison {
                branch: "jbe".into(),
                flags: vec![FlagId::Zf],
            })
        );
    }

    #[test]
    fn non_compare_and_non_conditional_forms_are_refused() {
        let (mov, jbe) = (step("mov", &["rbx", "rax"]), step("jbe", &["0x6b"]));
        assert_eq!(
            decode_branch(&mov, &jbe),
            Err(BranchRefusal::NotACompare {
                mnemonic: "mov".into()
            })
        );
        let (sub, jmp) = (step("sub", &["rbx", "rax"]), step("jmp", &["0x6b"]));
        assert_eq!(
            decode_branch(&sub, &jmp),
            Err(BranchRefusal::NotConditional {
                mnemonic: "jmp".into()
            })
        );
    }

    #[test]
    fn width_suffixed_mnemonics_resolve() {
        let (compare, branch) = (step("subq", &["rbx", "rax"]), step("jbe", &["0x6b"]));
        assert!(decode_branch(&compare, &branch).is_ok());
    }
}
