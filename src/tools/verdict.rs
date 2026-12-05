//! Strict adjudication for the claim-bearing path (TODO T7.24, T10.5).
//!
//! The residual loop used to accept the diagnostic string `No subgoals` as a
//! fallback and did not require the capture process to terminate successfully.
//! That is a prose path into a claim.  This module removes it: a proof is
//! accepted only when the capture process exited successfully **and** printed an
//! explicit, machine-readable verdict that is bound to the statement the caller
//! asked for.
//!
//! The types make the separation structural, not conventional:
//!
//! * [`CheckedVerdict`] has private fields and no public constructor.  The only
//!   way to obtain one is [`adjudicate`].
//! * [`Diagnostic`] is a different type.  There is no `From<Diagnostic>` for
//!   [`CheckedVerdict`], so a diagnostic cannot be used where a verdict is
//!   required, even by mistake.
//!
//! ```compile_fail
//! use tekmerion::tools::verdict::{CheckedVerdict, Diagnostic};
//! let d = Diagnostic { text: "No subgoals".to_string() };
//! let v: CheckedVerdict = d; // a diagnostic is not a verdict
//! ```
//!
//! # The structured verdict line
//!
//! The capture driver prints exactly one line of the form
//!
//! ```text
//! ===VERDICT=== status=checked theorem=<name> conclusion_sha256=<hex> hyp=<n> frees=<n> axiom_mask=<id,id,...> object_sha256=<hex>
//! ```
//!
//! only from the branch where the kernel's top goal stack has no remaining
//! subgoals and no tactic exception was raised.  `conclusion_sha256` is the
//! SHA-256 of the canonical pretty-printed conclusion term, `hyp` and `frees`
//! are the hypothesis and free-variable counts, `axiom_mask` is the theorem's
//! **own** stamp (`stamp_of th` in the stamp3 kernel; the session registry is
//! never consulted), and `object_sha256` is the SHA-256 of the ELF file the
//! kernel asserted the machine code from, hashed **inside the capture process**
//! from the bytes on disk.  The project's foundational mask is `[1,2,3]`
//! (`ETA_AX`, `SELECT_AX`, `INFINITY_AX`).
//!
//! [`adjudicate`] refuses a transcript that only prints a success marker, a
//! structured line naming a different theorem, a line whose conclusion hash
//! differs from the expected hash, a line with no axiom mask or a mask other
//! than the foundational one, a line with an undischarged hypothesis or a free
//! variable, and a line whose object digest differs from the expected binding.
//! It then binds four identities into the [`CheckedVerdict`]: the theorem name,
//! the conclusion hash, the SHA-256 of the emitted answer bytes, and the object
//! digest the capture process computed from the consumed ELF.
//!
//! # Where the object digest comes from (T11.3.2)
//!
//! The digest is **not** a caller argument.  [`ExpectedTheorem`] carries the
//! *expected* binding (normally read from `research/axis-a/artifact-bindings.csv`),
//! and the structured verdict carries the digest the producer computed.  The
//! producer is `report_structured` in `tools/w1_hol_capture.ml`: after the proof
//! closes, it reads the task's upstream proof text, finds the
//! `define_assert_from_elf "<mc>" "<path>"` call whose machine-code constant the
//! goal names, and hashes that file's bytes from disk.  `adjudicate` compares
//! the two and has no parameter through which a caller can substitute the
//! acceptance digest.  A transcript that prints a different `object_sha256` is
//! refused with [`Rejection::ObjectMismatch`].
//!
//! This binds the **bytes of the ELF file** that was on disk in the capture
//! process's working directory.  It does not establish that those bytes are the
//! ones the benchmark evaluator shipped, and it does not establish a semantic
//! equivalence between the ELF and the spec: it is a byte identity, checked
//! against an expected binding.
//!
//! # What this gate is, and what it is not (T10.5.3)
//!
//! Process-level adjudication — the capture process exits `0`, raises no tactic
//! exception, and reports an empty goal list — is **not** dependency-closed
//! theorem checking.  The process reports that its own kernel stack held no
//! subgoals; it does not prove that the accepted theorem was derived from the
//! foundational axioms alone, and it does not prove that the statement is the
//! one the benchmark's prose intended.  This module removes the two cheapest
//! forgeries (a self-printed marker, and an echoed name with no statement
//! binding) but it still trusts the capture process to report its own kernel
//! state faithfully.
//!
//! What the new gate establishes:
//!
//! * the accepted theorem *name* is the one the caller expected;
//! * the SHA-256 of the reported conclusion term is the expected hash, so the
//!   accepted object is bound to the statement the caller named;
//! * the axiom mask is exactly the foundational mask `[1,2,3]`, read from the
//!   proved theorem's own stamp rather than the session registry;
//! * the proved theorem has **no undischarged hypotheses** (`hyp = 0`) **and no
//!   free variables** (`frees = 0`): a theorem with either is a conditional or
//!   open result, not a closed proof of the goal (T11.3.1);
//! * the object digest in the verdict equals the expected binding, and that
//!   digest was computed inside the capture process from the consumed ELF, not
//!   supplied by the caller (T11.3.2);
//! * the emitted answer bytes have the expected identity.
//!
//! What it does **not** establish:
//!
//! * that the pretty-printed conclusion is *semantically* equivalent to the
//!   spec's prose — the hash binds the printed term, not its meaning;
//! * that the derivation is dependency-closed across the whole benchmark
//!   session — only that the theorem's own stamp is the foundational mask;
//! * that the capture process is honest against a *malicious candidate*.  The
//!   candidate tactic is OCaml code evaluated in the same process before the
//!   verdict is printed, and that process shares stdout with the producer.  A
//!   candidate can therefore print a forged `===VERDICT===` line ahead of the
//!   real one.  The kernel still protects the *proof evidence* (the theorem is
//!   built from primitive rules, and `stamp_of` comes from the theorem object),
//!   but the *verdict line itself* is validation-by-the-candidate.  Process
//!   separation inside one OCaml runtime is not logical isolation.
//!
//! # Trust boundary after T11.3.3 (T11.2.3 / T11.15.3)
//!
//! Process separation is not logical isolation.  After this change the four
//! pieces are classified as follows:
//!
//! * **Proof evidence** — *independently validated by the kernel.*  `top_thm`
//!   returns a theorem the kernel built from primitive inference rules; a tactic
//!   cannot fabricate one (without a soundness bug).  The verdict is emitted only
//!   when `concl th = goal`.
//! * **Dependencies** — *independently validated by the kernel.*  The mask is
//!   the theorem's own per-axiom stamp (`stamp_of th`), not a session-wide
//!   registry and not a claim the candidate makes.  It reflects the axioms this
//!   derivation actually used.
//! * **Binary identity** — *validation-by-the-candidate.*  The producer hashes
//!   the ELF file from disk, but it runs in the candidate's process family and
//!   shares stdout with the candidate.  A malicious tactic can print a forged
//!   verdict line.  The digest binds bytes, not a semantic equivalence, and the
//!   kernel does not validate the ELF container (it consumes the decoded code).
//! * **Statement** — *validation-by-the-candidate.*  The conclusion hash and the
//!   `concl th = goal` check are computed in the producer's process, and the
//!   expected conclusion digest is not yet an independently committed record
//!   (T11.1.4, tracked separately).
//!
//! In short: the kernel validates the derivation and its dependencies; the
//! candidate's process still produces the statement and binary identities.  This
//! change does **not** move the oracle out of the candidate's process; that is
//! T11.2.3.  A candidate that prints its own `===VERDICT===` line, or that
//! subverts the ML toplevel, is not stopped by this module.
//!
//! # Residual trust boundary (T11.20.5)
//!
//! Stated plainly, without overclaiming:
//!
//! * The **verdict producer and the candidate share one OCaml process.** The
//!   candidate is OCaml code evaluated before the producer prints its line; the
//!   capture driver, the prelude and the candidate all run in the same runtime
//!   and write to the same stdout.
//! * The adjudicator **validates a reported verdict, not an independently
//!   replayed proof object.** It parses the transcript and checks the claimed
//!   identities. It does not re-run the kernel, does not consume a proof object,
//!   and cannot distinguish a verdict printed by the producer from one printed
//!   by a candidate that shares the process.
//! * Therefore this is **not independent logical authority.** The kernel's own
//!   inference rules are the logical authority for the *theorem*; the verdict
//!   line is a report about that theorem, produced in the candidate's process.
//!
//! Which pieces are independently validated, and which are not:
//!
//! | Piece | Independently validated? | How |
//! |---|---|---|
//! | Proof evidence | **yes**, by the kernel | `top_thm()` returns a theorem built from primitive rules; a tactic cannot fabricate one without a soundness bug |
//! | Dependencies (axiom mask) | **yes**, by the kernel | the theorem's own per-axiom stamp `stamp_of th`, not a session registry or a candidate claim |
//! | Statement | **no** | the `concl th = goal` check and the conclusion hash are computed in the producer's process; the expected digest is not yet an independently committed record (T11.1.4) |
//! | Binary identity | **no** | the producer hashes the ELF from disk in the candidate's process family; the digest binds bytes, not a semantic equivalence, and the kernel does not validate the ELF container |
//!
//! A candidate that prints its own `===VERDICT===` line, or that subverts the ML
//! toplevel, is not stopped by this module. Closing that gap is T11.2.3; this
//! module only makes the report explicit and rejects the cheapest forgeries.

use sha2::{Digest, Sha256};

/// The prefix of the explicit machine-readable verdict line.
pub const VERDICT_MARKER: &str = "===VERDICT===";

/// The marker the capture driver prints when the tactic raised.  Its presence
/// is always a rejection, whatever else the transcript contains.
pub const EXCEPTION_MARKER: &str = "===TACTIC EXCEPTION===";

/// The project's foundational axiom mask: `ETA_AX`, `SELECT_AX`, `INFINITY_AX`.
pub const FOUNDATIONAL_AXIOM_MASK: &[u32] = &[1, 2, 3];

/// The theorem the caller expects the capture to have proved.
///
/// The name and the conclusion hash are mandatory.  The source spec id is
/// optional and carried into the [`CheckedVerdict`] for the receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedTheorem {
    /// The exact theorem name (e.g. `BIGNUM_ADD_CORRECT`).
    pub name: String,
    /// Lowercase hex SHA-256 of the canonical pretty-printed conclusion term.
    pub conclusion_sha256: String,
    /// Lowercase hex SHA-256 of the compiled object the proof must consume.  This
    /// is the *expected* binding (normally `artifact-bindings.csv`); the
    /// acceptance digest is the one the capture process emits.
    pub object_sha256: String,
    /// Optional source specification id (e.g. `arm.bignum_add.BIGNUM_ADD_CORRECT`).
    pub source: Option<String>,
}

impl ExpectedTheorem {
    /// An expected theorem with a name, a conclusion hash and an object digest.
    pub fn new(
        name: impl Into<String>,
        conclusion_sha256: impl Into<String>,
        object_sha256: impl Into<String>,
    ) -> ExpectedTheorem {
        ExpectedTheorem {
            name: name.into(),
            conclusion_sha256: conclusion_sha256.into(),
            object_sha256: object_sha256.into(),
            source: None,
        }
    }

    /// Attach the source specification id.
    pub fn with_source(mut self, source: impl Into<String>) -> ExpectedTheorem {
        self.source = Some(source.into());
        self
    }
}

/// A checked theorem.  The fields are private and there is no public
/// constructor: [`adjudicate`] is the only producer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CheckedVerdict {
    theorem: String,
    conclusion_sha256: String,
    answer_sha256: String,
    object_sha256: String,
    hypothesis_count: usize,
    free_variable_count: usize,
    axiom_mask: Vec<u32>,
    source: Option<String>,
}

impl CheckedVerdict {
    /// The theorem identity the kernel's verdict named.
    pub fn theorem(&self) -> &str {
        &self.theorem
    }

    /// The accepted theorem name, bound to the expected identity.
    pub fn theorem_name(&self) -> &str {
        &self.theorem
    }

    /// SHA-256 of the canonical pretty-printed conclusion term.
    pub fn conclusion_sha256(&self) -> &str {
        &self.conclusion_sha256
    }

    /// SHA-256 of the emitted answer bytes.
    pub fn answer_sha256(&self) -> &str {
        &self.answer_sha256
    }

    /// SHA-256 of the compiled object from `artifact-bindings.csv`.
    pub fn object_sha256(&self) -> &str {
        &self.object_sha256
    }

    /// Number of hypotheses on the proved theorem.
    pub fn hypothesis_count(&self) -> usize {
        self.hypothesis_count
    }

    /// Number of free variables in the conclusion.
    pub fn free_variable_count(&self) -> usize {
        self.free_variable_count
    }

    /// The axiom mask read from the proved theorem object.
    pub fn axiom_mask(&self) -> &[u32] {
        &self.axiom_mask
    }

    /// The optional source specification id.
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }
}

/// A diagnostic string.  This is deliberately **not** a verdict and there is no
/// conversion into one; the type-level separation prevents a diagnostic from
/// being carried into acceptance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// The diagnostic text, kept for the receipt.
    pub text: String,
}

impl Diagnostic {
    /// Wrap a diagnostic string.
    pub fn new(text: impl Into<String>) -> Diagnostic {
        Diagnostic { text: text.into() }
    }
}

/// Why an attempt was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    /// The capture process did not exit successfully.
    ProcessFailed {
        /// The exit code, when the process produced one.
        code: Option<i32>,
    },
    /// The transcript recorded a tactic exception.  Never accepted, even if the
    /// goal stack happened to be empty afterwards.
    TacticException {
        /// The diagnostic detail.
        detail: Diagnostic,
    },
    /// The process exited successfully but printed no explicit verdict.
    MissingVerdict {
        /// The diagnostic detail (what was seen instead).
        detail: Diagnostic,
    },
    /// An explicit verdict line was present but malformed or not `checked`.
    MalformedVerdict {
        /// The diagnostic detail.
        detail: Diagnostic,
    },
    /// The structured verdict named a theorem other than the expected one.
    TheoremMismatch {
        /// The expected theorem name.
        expected: String,
        /// The name the verdict actually carried.
        found: String,
    },
    /// The structured verdict's conclusion hash differed from the expected one.
    ConclusionMismatch {
        /// The expected conclusion hash.
        expected: String,
        /// The hash the verdict actually carried.
        found: String,
    },
    /// The structured verdict carried no axiom mask.
    MissingAxiomMask,
    /// The structured verdict's axiom mask is not exactly the foundational mask.
    NonFoundationalAxiomMask {
        /// The mask the verdict actually carried.
        found: Vec<u32>,
    },
    /// The proved theorem still carries undischarged hypotheses.  A theorem with
    /// hypotheses is conditional: it does not close the goal it was posed for.
    UndischargedHypotheses {
        /// The hypothesis count the verdict actually carried.
        count: usize,
    },
    /// The proved theorem's conclusion contains free variables.  An open result
    /// is not a closed proof of the goal (T11.3.1).
    FreeVariables {
        /// The free-variable count the verdict actually carried.
        count: usize,
    },
    /// The object digest the capture process computed from the consumed ELF does
    /// not equal the expected binding.  A caller-supplied digest cannot override
    /// this: the only acceptance digest is the one in the verdict (T11.3.2).
    ObjectMismatch {
        /// The expected object digest.
        expected: String,
        /// The digest the verdict actually carried.
        found: String,
    },
    /// One of the identities the checked verdict must bind was absent.
    MissingIdentity {
        /// The field name (`conclusion_sha256`, `answer_sha256`, `object_sha256`).
        field: &'static str,
    },
    /// The answer digest recorded at the point the answer was fed to the kernel
    /// does not match the answer file being adjudicated.  The acceptance digest
    /// is the recorded one, so a file swapped after the kernel ran is refused
    /// (T11.20.2).
    AnswerDigestMismatch {
        /// The digest recorded at feed time.
        recorded: String,
        /// The digest of the answer file now.
        found: String,
    },
}

/// A parsed structured verdict, before identity binding.
#[derive(Debug, Clone, PartialEq, Eq)]
struct StructuredVerdict {
    theorem: String,
    conclusion_sha256: String,
    hypothesis_count: usize,
    free_variable_count: usize,
    axiom_mask: Vec<u32>,
    object_sha256: String,
}

/// SHA-256 of `bytes`, lowercase hex.
fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
        out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
    }
    out
}

fn is_hex64(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Parse the comma-separated axiom mask, accepting an optional `[...]` wrapper.
fn parse_axiom_mask(value: &str) -> Result<Vec<u32>, String> {
    let value = value.trim().trim_start_matches('[').trim_end_matches(']');
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let mut ids = Vec::new();
    for part in value.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err("axiom mask has an empty id".to_string());
        }
        let id: u32 = part
            .parse()
            .map_err(|_| format!("axiom id {part:?} is not an integer"))?;
        ids.push(id);
    }
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

/// Parse the first structured verdict line out of a transcript.
///
/// Returns `Ok(None)` when no verdict line is present.  Returns `Err` for a
/// malformed line or a line missing a mandatory field.
fn structured_verdict(transcript: &str) -> Result<Option<StructuredVerdict>, Rejection> {
    for line in transcript.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix(VERDICT_MARKER) else {
            continue;
        };
        let mut status = None;
        let mut theorem = None;
        let mut conclusion = None;
        let mut hyp = None;
        let mut frees = None;
        let mut mask = None;
        let mut object_sha = None;
        for field in rest.split_whitespace() {
            if let Some(value) = field.strip_prefix("status=") {
                status = Some(value.to_string());
            } else if let Some(value) = field.strip_prefix("theorem=") {
                theorem = Some(value.to_string());
            } else if let Some(value) = field.strip_prefix("conclusion_sha256=") {
                conclusion = Some(value.to_string());
            } else if let Some(value) = field.strip_prefix("hyp=") {
                hyp = Some(value.to_string());
            } else if let Some(value) = field.strip_prefix("frees=") {
                frees = Some(value.to_string());
            } else if let Some(value) = field.strip_prefix("axiom_mask=") {
                mask = Some(value.to_string());
            } else if let Some(value) = field.strip_prefix("object_sha256=") {
                object_sha = Some(value.to_string());
            }
        }
        match status.as_deref() {
            Some("checked") => {}
            Some(other) => {
                return Err(Rejection::MalformedVerdict {
                    detail: Diagnostic::new(format!("verdict status {other:?} is not `checked`")),
                });
            }
            None => {
                return Err(Rejection::MalformedVerdict {
                    detail: Diagnostic::new("verdict line has no status field"),
                });
            }
        }
        let theorem = match theorem {
            Some(name) if !name.is_empty() => name,
            _ => {
                return Err(Rejection::MalformedVerdict {
                    detail: Diagnostic::new("verdict line has no theorem identity"),
                });
            }
        };
        let conclusion_sha256 = match conclusion {
            Some(hash) if is_hex64(&hash) => hash,
            Some(_) => {
                return Err(Rejection::MalformedVerdict {
                    detail: Diagnostic::new(
                        "verdict conclusion_sha256 is not a 64-character hex digest",
                    ),
                });
            }
            None => {
                return Err(Rejection::MissingIdentity {
                    field: "conclusion_sha256",
                });
            }
        };
        let parse_count = |value: Option<String>, field: &'static str| {
            value
                .ok_or_else(|| Rejection::MalformedVerdict {
                    detail: Diagnostic::new(format!("verdict line has no {field} field")),
                })
                .and_then(|raw| {
                    raw.parse::<usize>()
                        .map_err(|_| Rejection::MalformedVerdict {
                            detail: Diagnostic::new(format!(
                                "verdict {field} {raw:?} is not a non-negative integer"
                            )),
                        })
                })
        };
        let hypothesis_count = parse_count(hyp, "hyp")?;
        let free_variable_count = parse_count(frees, "frees")?;
        let object_sha256 = match object_sha {
            Some(value) if is_hex64(&value) => value.to_ascii_lowercase(),
            Some(_) => {
                return Err(Rejection::MalformedVerdict {
                    detail: Diagnostic::new(
                        "verdict object_sha256 is not a 64-character hex digest",
                    ),
                });
            }
            None => {
                return Err(Rejection::MissingIdentity {
                    field: "object_sha256",
                });
            }
        };
        let axiom_mask = match mask {
            Some(raw) => {
                let parsed =
                    parse_axiom_mask(&raw).map_err(|reason| Rejection::MalformedVerdict {
                        detail: Diagnostic::new(reason),
                    })?;
                if parsed.is_empty() {
                    return Err(Rejection::MissingAxiomMask);
                }
                parsed
            }
            None => return Err(Rejection::MissingAxiomMask),
        };
        return Ok(Some(StructuredVerdict {
            theorem,
            conclusion_sha256,
            hypothesis_count,
            free_variable_count,
            axiom_mask,
            object_sha256,
        }));
    }
    Ok(None)
}

/// Adjudicate one kernel attempt against the expected theorem.
///
/// Acceptance requires all of:
///
/// 1. the capture process exited successfully (`exit_success`),
/// 2. the transcript does not record a tactic exception,
/// 3. an explicit structured verdict line whose theorem name is `expected.name`,
///    whose conclusion hash is `expected.conclusion_sha256`, and whose axiom
///    mask is exactly [`FOUNDATIONAL_AXIOM_MASK`],
/// 4. a hypothesis count of **zero** on the proved theorem (`hyp = 0`): a theorem
///    with undischarged hypotheses is conditional and is not a closed proof,
/// 5. a free-variable count of **zero** on the proved theorem (`frees = 0`): an
///    open result is not a closed proof of the goal (T11.3.1),
/// 6. a non-empty emitted answer, and
/// 7. a 64-character hex object digest **in the verdict** equal to
///    `expected.object_sha256`.  The digest is not a parameter (T11.3.2): a
///    caller cannot supply the acceptance digest.
///
/// Prose is never consulted: `No subgoals`, `===CLOSED===` and any other string
/// are diagnostics only and cannot produce a [`CheckedVerdict`].  A marker that
/// names a theorem without reporting a conclusion hash, an axiom mask and an
/// object digest is refused; a name alone no longer authorises acceptance.
/// Adjudicate one kernel attempt against the expected theorem, without a
/// separately recorded answer digest.  This is [`adjudicate_with_answer_digest`]
/// with `recorded_answer_sha256 = None`; prefer the latter on the claim-bearing
/// path so the response bytes are bound to what was fed to the kernel.
pub fn adjudicate(
    exit_code: Option<i32>,
    exit_success: bool,
    transcript: &str,
    expected: &ExpectedTheorem,
    answer_bytes: &[u8],
) -> Result<CheckedVerdict, Rejection> {
    adjudicate_with_answer_digest(
        exit_code,
        exit_success,
        transcript,
        expected,
        answer_bytes,
        None,
    )
}

/// Adjudicate one kernel attempt against the expected theorem, binding the
/// answer bytes that were actually fed to the kernel (T11.20.2).
///
/// When `recorded_answer_sha256` is `Some`, the acceptance digest is that
/// recorded value: the answer file must hash to it, or the attempt is refused
/// with [`Rejection::AnswerDigestMismatch`].  The capture driver records the
/// digest at the point the answer is written into the kernel unit, so a file
/// swapped after the kernel ran cannot be accepted by re-hashing it here.  When
/// it is `None` the file is hashed in place (the historic behaviour); the sealed
/// driver always supplies the recorded digest.
pub fn adjudicate_with_answer_digest(
    exit_code: Option<i32>,
    exit_success: bool,
    transcript: &str,
    expected: &ExpectedTheorem,
    answer_bytes: &[u8],
    recorded_answer_sha256: Option<&str>,
) -> Result<CheckedVerdict, Rejection> {
    if !exit_success {
        return Err(Rejection::ProcessFailed { code: exit_code });
    }
    if transcript.contains(EXCEPTION_MARKER) {
        return Err(Rejection::TacticException {
            detail: Diagnostic::new("the capture recorded a tactic exception"),
        });
    }
    let verdict = match structured_verdict(transcript)? {
        Some(verdict) => verdict,
        None => {
            return Err(Rejection::MissingVerdict {
                detail: Diagnostic::new(
                    "the process exited successfully but printed no explicit verdict",
                ),
            });
        }
    };
    if verdict.theorem != expected.name {
        return Err(Rejection::TheoremMismatch {
            expected: expected.name.clone(),
            found: verdict.theorem,
        });
    }
    if verdict.conclusion_sha256 != expected.conclusion_sha256.to_ascii_lowercase() {
        return Err(Rejection::ConclusionMismatch {
            expected: expected.conclusion_sha256.clone(),
            found: verdict.conclusion_sha256,
        });
    }
    if verdict.axiom_mask.as_slice() != FOUNDATIONAL_AXIOM_MASK {
        return Err(Rejection::NonFoundationalAxiomMask {
            found: verdict.axiom_mask,
        });
    }
    // A theorem with undischarged hypotheses is a conditional result, not a
    // closed proof.  The capture reports `hyp = List.length (hyp th)` from the
    // proved object; a nonzero count means the attempt did not close the goal.
    if verdict.hypothesis_count != 0 {
        return Err(Rejection::UndischargedHypotheses {
            count: verdict.hypothesis_count,
        });
    }
    // An open result (free variables in the conclusion) is not a closed proof of
    // the goal.  The counts come from the proved theorem object (T11.3.1).
    if verdict.free_variable_count != 0 {
        return Err(Rejection::FreeVariables {
            count: verdict.free_variable_count,
        });
    }
    if answer_bytes.is_empty() {
        return Err(Rejection::MissingIdentity {
            field: "answer_sha256",
        });
    }
    // T11.20.2: bind the answer bytes that were fed to the kernel.  The recorded
    // digest is the acceptance identity; a file that no longer hashes to it is
    // refused rather than re-hashed into acceptance.
    let file_digest = sha256_hex(answer_bytes);
    let answer_sha256 = match recorded_answer_sha256 {
        Some(recorded) => {
            let recorded = recorded.to_ascii_lowercase();
            if !is_hex64(&recorded) {
                return Err(Rejection::MissingIdentity {
                    field: "answer_sha256",
                });
            }
            if recorded != file_digest {
                return Err(Rejection::AnswerDigestMismatch {
                    recorded,
                    found: file_digest,
                });
            }
            recorded
        }
        None => file_digest,
    };
    // The object digest is the one the producer computed from the consumed ELF.
    // There is no parameter through which a caller can substitute it (T11.3.2).
    let expected_object = expected.object_sha256.to_ascii_lowercase();
    if !is_hex64(&expected_object) {
        return Err(Rejection::MissingIdentity {
            field: "object_sha256",
        });
    }
    if verdict.object_sha256 != expected_object {
        return Err(Rejection::ObjectMismatch {
            expected: expected_object,
            found: verdict.object_sha256,
        });
    }
    Ok(CheckedVerdict {
        theorem: verdict.theorem,
        conclusion_sha256: verdict.conclusion_sha256,
        answer_sha256,
        object_sha256: verdict.object_sha256,
        hypothesis_count: verdict.hypothesis_count,
        free_variable_count: verdict.free_variable_count,
        axiom_mask: verdict.axiom_mask,
        source: expected.source.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONCLUSION_ADD: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    const CONCLUSION_OTHER: &str =
        "2222222222222222222222222222222222222222222222222222222222222222";
    const OBJECT_ADD: &str = "69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1";
    const OBJECT_OTHER: &str = "0000000000000000000000000000000000000000000000000000000000000001";
    const ANSWER: &[u8] = b"arm.bignum_add proof answer";

    fn expected_add() -> ExpectedTheorem {
        ExpectedTheorem::new("BIGNUM_ADD_CORRECT", CONCLUSION_ADD, OBJECT_ADD)
            .with_source("arm.bignum_add.BIGNUM_ADD_CORRECT")
    }

    /// Build a structured verdict line.  `object` is `None` to omit the field.
    fn verdict_line(
        theorem: &str,
        conclusion: &str,
        hyp: usize,
        frees: usize,
        mask: Option<&str>,
        object: Option<&str>,
    ) -> String {
        let mask = match mask {
            Some(mask) => format!(" axiom_mask={mask}"),
            None => String::new(),
        };
        let object = match object {
            Some(object) => format!(" object_sha256={object}"),
            None => String::new(),
        };
        format!(
            "===CLOSED===\n===VERDICT=== status=checked theorem={theorem} \
             conclusion_sha256={conclusion} hyp={hyp} frees={frees}{mask}{object}\n"
        )
    }

    fn structured_line(theorem: &str, conclusion: &str, mask: Option<&str>) -> String {
        verdict_line(theorem, conclusion, 0, 0, mask, Some(OBJECT_ADD))
    }

    #[test]
    fn prose_only_with_nonzero_exit_is_rejected() {
        let transcript = "===CLOSED===\nNo subgoals!";
        let r = adjudicate(Some(1), false, transcript, &expected_add(), ANSWER);
        assert!(matches!(r, Err(Rejection::ProcessFailed { code: Some(1) })));
    }

    #[test]
    fn prose_only_with_zero_exit_is_rejected() {
        let transcript = "===CLOSED===\nNo subgoals!";
        let r = adjudicate(Some(0), true, transcript, &expected_add(), ANSWER);
        assert!(matches!(r, Err(Rejection::MissingVerdict { .. })));
    }

    #[test]
    fn a_tactic_exception_is_rejected_even_with_a_verdict() {
        let transcript = format!(
            "===TACTIC EXCEPTION===\n{}",
            structured_line("BIGNUM_ADD_CORRECT", CONCLUSION_ADD, Some("1,2,3"))
        );
        let r = adjudicate(Some(0), true, &transcript, &expected_add(), ANSWER);
        assert!(matches!(r, Err(Rejection::TacticException { .. })));
    }

    /// A success marker with no structured verdict block is not an acceptance,
    /// even when the exit code is zero and the goal list is empty.
    #[test]
    fn a_marker_without_a_structured_verdict_is_refused() {
        let transcript = "===CLOSED===\nNo subgoals!";
        let r = adjudicate(Some(0), true, transcript, &expected_add(), ANSWER);
        match r {
            Err(Rejection::MissingVerdict { detail }) => {
                assert!(detail.text.contains("no explicit verdict"));
            }
            other => panic!("expected MissingVerdict, got {other:?}"),
        }
    }

    /// A structured verdict for `WRONG_THEOREM` is refused even though every
    /// other field is valid and the name is syntactically well formed.
    #[test]
    fn a_verdict_for_a_different_theorem_is_refused() {
        let transcript = structured_line("WRONG_THEOREM", CONCLUSION_ADD, Some("1,2,3"));
        let r = adjudicate(Some(0), true, &transcript, &expected_add(), ANSWER);
        match r {
            Err(Rejection::TheoremMismatch { expected, found }) => {
                assert_eq!(expected, "BIGNUM_ADD_CORRECT");
                assert_eq!(found, "WRONG_THEOREM");
            }
            other => panic!("expected TheoremMismatch, got {other:?}"),
        }
    }

    /// The right name with the wrong conclusion hash is bound to a different
    /// statement and is refused.
    #[test]
    fn a_verdict_with_a_different_conclusion_hash_is_refused() {
        let transcript = structured_line("BIGNUM_ADD_CORRECT", CONCLUSION_OTHER, Some("1,2,3"));
        let r = adjudicate(Some(0), true, &transcript, &expected_add(), ANSWER);
        match r {
            Err(Rejection::ConclusionMismatch { expected, found }) => {
                assert_eq!(expected, CONCLUSION_ADD);
                assert_eq!(found, CONCLUSION_OTHER);
            }
            other => panic!("expected ConclusionMismatch, got {other:?}"),
        }
    }

    /// No axiom mask means the derivation's foundational status is unknown, so
    /// the verdict is refused.
    #[test]
    fn a_verdict_without_an_axiom_mask_is_refused() {
        let transcript = structured_line("BIGNUM_ADD_CORRECT", CONCLUSION_ADD, None);
        let r = adjudicate(Some(0), true, &transcript, &expected_add(), ANSWER);
        assert!(matches!(r, Err(Rejection::MissingAxiomMask)));
    }

    /// A mask with an extra axiom is not the foundational mask and is refused.
    #[test]
    fn a_non_foundational_axiom_mask_is_refused() {
        let transcript = structured_line("BIGNUM_ADD_CORRECT", CONCLUSION_ADD, Some("1,2,3,4"));
        let r = adjudicate(Some(0), true, &transcript, &expected_add(), ANSWER);
        assert!(matches!(
            r,
            Err(Rejection::NonFoundationalAxiomMask { found }) if found == vec![1, 2, 3, 4]
        ));
    }

    /// A theorem with an undischarged hypothesis is conditional, not a closed
    /// proof, so it is refused even when every other field is valid (T10.5.1).
    #[test]
    fn a_verdict_with_hypotheses_is_refused() {
        let transcript = verdict_line(
            "BIGNUM_ADD_CORRECT",
            CONCLUSION_ADD,
            1,
            0,
            Some("1,2,3"),
            Some(OBJECT_ADD),
        );
        let r = adjudicate(Some(0), true, &transcript, &expected_add(), ANSWER);
        assert!(matches!(
            r,
            Err(Rejection::UndischargedHypotheses { count: 1 })
        ));
    }

    /// T11.3.1: a theorem with a free variable is an open result, not a closed
    /// proof, and is refused even when every other field is valid.
    #[test]
    fn a_verdict_with_free_variables_is_refused() {
        let transcript = verdict_line(
            "BIGNUM_ADD_CORRECT",
            CONCLUSION_ADD,
            0,
            1,
            Some("1,2,3"),
            Some(OBJECT_ADD),
        );
        let r = adjudicate(Some(0), true, &transcript, &expected_add(), ANSWER);
        assert!(matches!(r, Err(Rejection::FreeVariables { count: 1 })));
    }

    /// T11.3.2: the acceptance digest is the one the producer put in the
    /// verdict, not a value the caller passes.  A transcript that carries a
    /// different digest (the only way a caller can inject one) is refused.
    #[test]
    fn a_verdict_with_a_caller_supplied_object_digest_is_refused() {
        let transcript = verdict_line(
            "BIGNUM_ADD_CORRECT",
            CONCLUSION_ADD,
            0,
            0,
            Some("1,2,3"),
            Some(OBJECT_OTHER),
        );
        let r = adjudicate(Some(0), true, &transcript, &expected_add(), ANSWER);
        match r {
            Err(Rejection::ObjectMismatch { expected, found }) => {
                assert_eq!(expected, OBJECT_ADD);
                assert_eq!(found, OBJECT_OTHER);
            }
            other => panic!("expected ObjectMismatch, got {other:?}"),
        }
    }

    /// The positive case: name, conclusion hash, free-variable count, answer
    /// hash and producer-computed object hash are all bound, and the axiom mask
    /// is the foundational one.
    #[test]
    fn a_verdict_binding_the_three_identities_is_accepted() {
        let transcript = structured_line("BIGNUM_ADD_CORRECT", CONCLUSION_ADD, Some("1,2,3"));
        let v = adjudicate(Some(0), true, &transcript, &expected_add(), ANSWER)
            .expect("checked verdict");
        assert_eq!(v.theorem_name(), "BIGNUM_ADD_CORRECT");
        assert_eq!(v.conclusion_sha256(), CONCLUSION_ADD);
        assert_eq!(v.answer_sha256(), sha256_hex(ANSWER));
        assert_eq!(v.object_sha256(), OBJECT_ADD);
        assert_eq!(v.hypothesis_count(), 0);
        assert_eq!(v.free_variable_count(), 0);
        assert_eq!(v.axiom_mask(), &[1, 2, 3]);
        assert_eq!(v.source(), Some("arm.bignum_add.BIGNUM_ADD_CORRECT"));
    }

    /// A marker that carries the right name but no hashes is not a structured
    /// verdict; this is the historic forgery (a name alone).
    #[test]
    fn a_name_only_marker_is_not_a_structured_verdict() {
        let transcript = "===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT\n";
        let r = adjudicate(Some(0), true, transcript, &expected_add(), ANSWER);
        assert!(matches!(
            r,
            Err(Rejection::MissingIdentity {
                field: "conclusion_sha256"
            })
        ));
    }

    /// A verdict that omits the producer-computed object identity is not
    /// `Checked`.
    #[test]
    fn a_verdict_without_the_object_identity_is_not_checked() {
        let transcript = verdict_line(
            "BIGNUM_ADD_CORRECT",
            CONCLUSION_ADD,
            0,
            0,
            Some("1,2,3"),
            None,
        );
        let r = adjudicate(Some(0), true, &transcript, &expected_add(), ANSWER);
        assert!(matches!(
            r,
            Err(Rejection::MissingIdentity {
                field: "object_sha256"
            })
        ));
    }

    #[test]
    fn a_malformed_verdict_is_rejected() {
        let transcript = "===VERDICT=== status=maybe theorem=T";
        let r = adjudicate(Some(0), true, transcript, &expected_add(), ANSWER);
        assert!(matches!(r, Err(Rejection::MalformedVerdict { .. })));
        let transcript = "===VERDICT=== status=checked";
        let r = adjudicate(Some(0), true, transcript, &expected_add(), ANSWER);
        assert!(matches!(r, Err(Rejection::MalformedVerdict { .. })));
    }

    #[test]
    fn diagnostic_and_verdict_are_different_types() {
        // The separation is enforced by the type system (no `From<Diagnostic>`
        // for `CheckedVerdict`, private fields, no public constructor).  This
        // test names it so a future refactor that collapses the types fails
        // here as well as at the compile_fail doctest.
        assert_ne!(
            std::any::type_name::<Diagnostic>(),
            std::any::type_name::<CheckedVerdict>()
        );
        // A diagnostic can only ever be produced by the non-accepting arms.
        let rejection = adjudicate(Some(0), true, "No subgoals", &expected_add(), ANSWER);
        match rejection {
            Err(Rejection::MissingVerdict { detail }) => {
                assert!(detail.text.contains("no explicit verdict"));
            }
            other => panic!("expected MissingVerdict, got {other:?}"),
        }
    }

    /// T11.20.2: the answer digest recorded at the point the answer was fed to
    /// the kernel is the acceptance identity.  A recorded digest that differs
    /// from the answer file is refused; a matching one is bound into the
    /// verdict.
    #[test]
    fn a_recorded_answer_digest_that_differs_from_the_file_is_refused() {
        let transcript = structured_line("BIGNUM_ADD_CORRECT", CONCLUSION_ADD, Some("1,2,3"));
        let recorded = "0".repeat(64);
        let r = adjudicate_with_answer_digest(
            Some(0),
            true,
            &transcript,
            &expected_add(),
            ANSWER,
            Some(&recorded),
        );
        match r {
            Err(Rejection::AnswerDigestMismatch {
                recorded: got,
                found,
            }) => {
                assert_eq!(got, recorded);
                assert_eq!(found, sha256_hex(ANSWER));
            }
            other => panic!("expected AnswerDigestMismatch, got {other:?}"),
        }

        let good = sha256_hex(ANSWER);
        let verdict = adjudicate_with_answer_digest(
            Some(0),
            true,
            &transcript,
            &expected_add(),
            ANSWER,
            Some(&good),
        )
        .expect("the recorded digest matches the file");
        assert_eq!(verdict.answer_sha256(), good);
    }
}
