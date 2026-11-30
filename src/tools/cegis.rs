//! CEGIS for helper lemmas over Tekmerion's own native calculus.
//!
//! This module is a **producer**, not a checker. It proposes candidate lemmas,
//! asks a SAT solver for counterexamples, generalises a refuted candidate, and
//! assembles kernel certificates that are then judged by [`crate::native::check`].
//! Nothing here is trusted: a lemma is "proved" only when the real checker accepts
//! the certificate this module hands it.
//!
//! # The loop
//!
//! For a Boolean proposition `P` (a [`Prop`], which is just a [`Term`] of sort
//! `Bool`):
//!
//! * [`counterexample`] bit-blasts the negation of `P` (the native bit-blaster
//!   asserts the negation of its argument, see [`crate::native::bitblast`]), runs
//!   `cadical`, and returns `Some(model)` exactly when the negation is satisfiable
//!   — i.e. `P` is falsifiable. It returns `None` when `cadical` reports UNSAT,
//!   i.e. `P` is valid.
//! * [`certify`] runs `cadical` on the same canonical CNF to obtain a text LRAT
//!   refutation, assembles a `bitblast` certificate in-process, and returns it only
//!   if [`crate::native::check`] accepts it. A refusal is recorded verbatim; the
//!   function never invents a proof.
//! * [`generalise`] turns a refuted proposition plus its counterexample into
//!   weaker (more general) propositions. Two rules are implemented:
//!   [`GeneraliseRule::ConstantToVariable`] and [`GeneraliseRule::SubtermToVariable`].
//! * [`run`] alternates the three until every goal is proved or the solver-call
//!   budget is exhausted, and reports per-lemma reuse.
//!
//! # What "weaker" means here, and how it is *checked*
//!
//! A generalisation `Q` of `P` is accepted only when `P` is an instance of `Q`:
//! there is a substitution mapping each fresh variable of `Q` to the subterm it
//! abstracted, and applying that substitution to `Q` recovers `P` *exactly as a
//! term*. [`verify_generalisation`] performs that substitution and compares terms;
//! the relation is never assumed. This is the "replace a constant by a fresh
//! variable" notion of generality (a weaker constraint on the constant).
//!
//! It is **not** logical weakening in the entailment sense. In this fragment — the
//! only Boolean constructors are `not` and word equality — there is no nontrivial
//! entailment-weakening of an atomic equality, so a false atom cannot be turned
//! into a valid one by weakening. A false lemma is therefore generalised and then
//! *dropped* if its generalisations are still false; it is never certified.
//!
//! # Reuse is structural
//!
//! A goal derivation is a [`Certificate`]. A lemma is counted as used by a
//! derivation iff some **proper ancestor** (transitive premise) of the
//! derivation's root step has a conclusion whose term digest equals the lemma's
//! proposition digest ([`LemmaPool::lemmas_used`]). The root itself is excluded, so
//! an independent direct proof of the same proposition is not counted as reuse.
//! A lemma is **reused** only when at least two *different* accepted goal
//! derivations use it.
//!
//! # Not a theory solver
//!
//! `cadical` is a propositional SAT solver over the bit-blasted formula. There is
//! no SMT theory solver, no model of the source program, and no `native::check`
//! input comes from here unless this module first produced bytes the checker
//! re-derives and accepts.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::native::{bitblast, check, Blob, BlobKind, Certificate, Error, Rule, Sort, Step, Term};
use crate::Digest;

/// A proposition: a Boolean term. Kept as a type alias so signatures read as in
/// the task description.
pub type Prop = Term;

/// Upper bound on the number of lemmas a single run will ever hold, so a false
/// proposition with many constants cannot make the run unbounded.
const MAX_LEMMAS: usize = 64;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Every way the producer machinery can fail. A failure is loud: it is either
/// returned (and reported by [`run`]) or, for the convenience wrappers, it panics
/// with this message. It is never silently treated as "valid" or "unsat".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CegisError {
    /// The solver could not be executed at all.
    SolverNotFound {
        /// The command names that were tried, joined with ", ".
        attempted: String,
        /// The exact last failure.
        detail: String,
    },
    /// The solver ran but did not answer SAT (10) or UNSAT (20).
    SolverFailed {
        /// The exact command line.
        command: String,
        /// The reported status.
        status: String,
        /// Captured standard error, trimmed.
        stderr: String,
    },
    /// A filesystem or encoding failure.
    Io(String),
}

impl fmt::Display for CegisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CegisError::SolverNotFound { attempted, detail } => write!(
                f,
                "cadical not found: tried {attempted}; {detail}. Install cadical 3.1.0 on PATH or set CADICAL."
            ),
            CegisError::SolverFailed {
                command,
                status,
                stderr,
            } => write!(f, "cadical failed: `{command}` {status}: {stderr}"),
            CegisError::Io(detail) => write!(f, "cegis io: {detail}"),
        }
    }
}

impl std::error::Error for CegisError {}

// ---------------------------------------------------------------------------
// Solver discovery
// ---------------------------------------------------------------------------

/// Resolve the `cadical` executable and prove it runs by asking for its version.
///
/// The environment variable `CADICAL` overrides the command name. If the command
/// cannot be executed, this returns [`CegisError::SolverNotFound`] with the exact
/// failure; callers that must not skip silently (the `cegis` binary) print it and
/// exit non-zero.
pub fn resolve_cadical() -> Result<String, CegisError> {
    let mut attempts: Vec<String> = Vec::new();
    if let Ok(value) = std::env::var("CADICAL") {
        if !value.is_empty() {
            attempts.push(value);
        }
    }
    if attempts.is_empty() {
        attempts.push("cadical".to_string());
    }
    let mut detail = String::new();
    for candidate in &attempts {
        match Command::new(candidate).arg("--version").output() {
            Ok(out) if out.status.success() => return Ok(candidate.clone()),
            Ok(out) => {
                detail = format!(
                    "`{candidate} --version` exited {}: {}",
                    out.status,
                    String::from_utf8_lossy(&out.stderr).trim()
                );
            }
            Err(e) => {
                detail = format!("cannot execute {candidate:?}: {e}");
            }
        }
    }
    Err(CegisError::SolverNotFound {
        attempted: attempts.join(", "),
        detail,
    })
}

// ---------------------------------------------------------------------------
// Temporary files
// ---------------------------------------------------------------------------

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// A set of temporary paths removed when dropped.
struct TempFiles {
    paths: Vec<PathBuf>,
}

impl TempFiles {
    fn new() -> Self {
        TempFiles { paths: Vec::new() }
    }

    fn alloc(&mut self, tag: &str) -> PathBuf {
        let n = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let mut path = std::env::temp_dir();
        path.push(format!(
            "tekmerion-cegis-{}-{tag}-{n}.tmp",
            std::process::id()
        ));
        self.paths.push(path.clone());
        path
    }
}

impl Drop for TempFiles {
    fn drop(&mut self) {
        for path in &self.paths {
            let _ = fs::remove_file(path);
        }
    }
}

// ---------------------------------------------------------------------------
// Counterexamples
// ---------------------------------------------------------------------------

/// A witness that a proposition is falsifiable.
///
/// The preserved DIMACS variable numbering of the bit-blaster is deliberately not
/// exported, so the model cannot be mapped back to named term variables without
/// duplicating checker internals. What is guaranteed here is enough for CEGIS: the
/// proposition is satisfiable-by-negation (a counterexample exists), the digest
/// identifies the exact CNF, and the raw DIMACS literals `cadical` printed are
/// kept for inspection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    /// Digest of the proposition this model witnesses; [`generalise`] refuses a
    /// model bound to a different proposition.
    pub proposition_digest: Digest,
    /// Digest of the canonical CNF (`bitblast(prop)`) whose negation-model this is.
    pub dimacs_digest: Digest,
    /// The raw DIMACS model literals from `cadical` (empty if the solver printed
    /// no `v` line; the satisfiability verdict is taken from the exit status).
    pub literals: Vec<i32>,
}

fn parse_model(stdout: &[u8]) -> Vec<i32> {
    let text = String::from_utf8_lossy(stdout);
    let mut literals = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("v ") {
            for token in rest.split_whitespace() {
                if token == "0" {
                    break;
                }
                if let Ok(value) = token.parse::<i32>() {
                    literals.push(value);
                }
            }
        }
    }
    literals
}

/// Fallible form of [`counterexample`].
pub fn counterexample_result(prop: &Prop) -> Result<Option<Model>, CegisError> {
    let cnf = bitblast(prop).map_err(|e| CegisError::Io(format!("bitblast: {e}")))?;
    let cadical = resolve_cadical()?;
    let mut temp = TempFiles::new();
    let cnf_path = temp.alloc("ce-cnf");
    fs::write(&cnf_path, cnf.to_dimacs().as_bytes())
        .map_err(|e| CegisError::Io(format!("{}: {e}", cnf_path.display())))?;
    let out = Command::new(&cadical)
        .arg(&cnf_path)
        .output()
        .map_err(|e| CegisError::Io(format!("{}: {e}", cadical)))?;
    match out.status.code() {
        Some(10) => Ok(Some(Model {
            proposition_digest: prop.digest(),
            dimacs_digest: cnf.digest(),
            literals: parse_model(&out.stdout),
        })),
        Some(20) => Ok(None),
        other => Err(CegisError::SolverFailed {
            command: format!("{cadical} {}", cnf_path.display()),
            status: match other {
                Some(code) => format!("exited {code}"),
                None => format!("terminated by signal ({})", out.status),
            },
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        }),
    }
}

/// Return a counterexample to `prop`, or `None` when `prop` is valid.
///
/// The negated proposition is the canonical CNF produced by
/// [`crate::native::bitblast`], which asserts the negation of its argument. A
/// satisfiable answer is therefore a genuine assignment making `prop` false.
///
/// # Panics
///
/// Panics (with the exact message) if `cadical` cannot be executed. The `cegis`
/// binary preflights with [`resolve_cadical`] so this path is not reached there.
pub fn counterexample(prop: &Prop) -> Option<Model> {
    counterexample_result(prop).unwrap_or_else(|e| panic!("cegis::counterexample: {e}"))
}

// ---------------------------------------------------------------------------
// Certification
// ---------------------------------------------------------------------------

/// The result of one certification attempt, including the verbatim refusal when
/// the certificate was not accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertifyOutcome {
    /// The accepted certificate, if any.
    pub certificate: Option<Certificate>,
    /// A verbatim refusal when no certificate was produced or the checker refused.
    pub refusal: Option<String>,
}

/// Fallible form of [`certify`].
pub fn certify_result(prop: &Prop) -> Result<CertifyOutcome, CegisError> {
    let cnf = bitblast(prop).map_err(|e| CegisError::Io(format!("bitblast: {e}")))?;
    let cadical = resolve_cadical()?;
    let mut temp = TempFiles::new();
    let cnf_path = temp.alloc("cert-cnf");
    let lrat_path = temp.alloc("cert-lrat");
    fs::write(&cnf_path, cnf.to_dimacs().as_bytes())
        .map_err(|e| CegisError::Io(format!("{}: {e}", cnf_path.display())))?;
    let out = Command::new(&cadical)
        .args(["--lrat", "--binary=false", "--plain"])
        .arg(&cnf_path)
        .arg(&lrat_path)
        .output()
        .map_err(|e| CegisError::Io(format!("{}: {e}", cadical)))?;
    match out.status.code() {
        Some(20) => {}
        Some(10) => {
            return Ok(CertifyOutcome {
                certificate: None,
                refusal: Some(
                    "cadical returned SAT (rc=10): the proposition is not valid, so there is no \
                     refutation to certify"
                        .to_string(),
                ),
            });
        }
        other => {
            return Err(CegisError::SolverFailed {
                command: format!("{cadical} --lrat {}", cnf_path.display()),
                status: match other {
                    Some(code) => format!("exited {code}"),
                    None => format!("terminated by signal ({})", out.status),
                },
                stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
            });
        }
    }

    let lrat_bytes = fs::read(&lrat_path)
        .map_err(|e| CegisError::Io(format!("{}: {e}", lrat_path.display())))?;
    let cnf_blob = Blob::new(BlobKind::Cnf, cnf.to_dimacs().into_bytes());
    let lrat_blob = Blob::new(BlobKind::Lrat, lrat_bytes);
    let step = Step::bitblast(0, cnf_blob.digest(), lrat_blob.digest(), prop.clone());
    let cert = match Certificate::new(0, vec![step], vec![cnf_blob, lrat_blob]) {
        Ok(cert) => cert,
        Err(error) => {
            return Ok(CertifyOutcome {
                certificate: None,
                refusal: Some(format!("certificate construction refused: {error}")),
            });
        }
    };
    match check(&cert) {
        Ok(theorem) if theorem.proposition() == prop => Ok(CertifyOutcome {
            certificate: Some(cert),
            refusal: None,
        }),
        Ok(theorem) => Ok(CertifyOutcome {
            certificate: None,
            refusal: Some(format!(
                "native::check accepted a different proposition: {}",
                theorem.render()
            )),
        }),
        Err(error) => Ok(CertifyOutcome {
            certificate: None,
            refusal: Some(format!("native::check refused the certificate: {error}")),
        }),
    }
}

/// Certify `prop`, returning a certificate only if [`crate::native::check`]
/// accepts it and its proposition is exactly `prop`.
///
/// # Panics
///
/// Panics (with the exact message) if `cadical` cannot be executed. See
/// [`counterexample`].
pub fn certify(prop: &Prop) -> Option<Certificate> {
    match certify_result(prop) {
        Ok(outcome) => outcome.certificate,
        Err(e) => panic!("cegis::certify: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Generalisation
// ---------------------------------------------------------------------------

/// The generalisation rules this pilot implements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneraliseRule {
    /// Replace every occurrence of one constant value by one fresh variable.
    ConstantToVariable,
    /// Replace one compound (`add`/`sub`) subterm by a fresh variable.
    SubtermToVariable,
}

impl GeneraliseRule {
    pub fn name(self) -> &'static str {
        match self {
            GeneraliseRule::ConstantToVariable => "constant_to_variable",
            GeneraliseRule::SubtermToVariable => "subterm_to_variable",
        }
    }
}

/// One generalisation together with the substitution that witnesses it.
///
/// `replacements` maps each fresh variable to the constant or subterm it
/// abstracted. Applying it to `proposition` must recover the original exactly;
/// [`verify_generalisation`] is that check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generalisation {
    /// The weaker (more general) proposition.
    pub proposition: Prop,
    /// Which rule produced it.
    pub rule: GeneraliseRule,
    /// Fresh variable name -> the subterm it replaced.
    pub replacements: BTreeMap<String, Term>,
}

/// Instantiate the fresh variables of `term` with their replacement subterms.
fn instantiate(term: &Term, substitutions: &BTreeMap<String, Term>) -> Result<Term, Error> {
    match term {
        Term::Bool(_) | Term::Const { .. } => Ok(term.clone()),
        Term::Var { width, name } => match substitutions.get(name) {
            Some(replacement) => {
                if replacement.width() != Some(*width) {
                    return Err(Error::WidthMismatch {
                        left: *width,
                        right: replacement.width().unwrap_or(0),
                    });
                }
                Ok(replacement.clone())
            }
            None => Ok(term.clone()),
        },
        Term::Not(inner) => Ok(Term::not(instantiate(inner, substitutions)?)?),
        Term::Eq { left, right, .. } => Ok(Term::eq(
            instantiate(left, substitutions)?,
            instantiate(right, substitutions)?,
        )?),
        Term::Add { left, right, .. } => Ok(Term::add(
            instantiate(left, substitutions)?,
            instantiate(right, substitutions)?,
        )?),
        Term::Sub { left, right, .. } => Ok(Term::sub(
            instantiate(left, substitutions)?,
            instantiate(right, substitutions)?,
        )?),
    }
}

/// Check, rather than assume, that `generalisation` is a generalisation of
/// `original`: substituting each fresh variable back with the subterm it abstracted
/// must recover `original` exactly.
pub fn verify_generalisation(generalisation: &Generalisation, original: &Prop) -> bool {
    match instantiate(&generalisation.proposition, &generalisation.replacements) {
        Ok(recovered) => recovered == *original,
        Err(_) => false,
    }
}

fn collect_var_names(term: &Term, out: &mut BTreeSet<String>) {
    match term {
        Term::Var { name, .. } => {
            out.insert(name.clone());
        }
        Term::Not(inner) => collect_var_names(inner, out),
        Term::Eq { left, right, .. }
        | Term::Add { left, right, .. }
        | Term::Sub { left, right, .. } => {
            collect_var_names(left, out);
            collect_var_names(right, out);
        }
        Term::Bool(_) | Term::Const { .. } => {}
    }
}

fn fresh_name(term: &Term, base: &str) -> String {
    let mut names = BTreeSet::new();
    collect_var_names(term, &mut names);
    let mut index = 0u64;
    loop {
        let candidate = format!("{base}{index}");
        if !names.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn collect_constants(term: &Term, out: &mut Vec<(u32, u64)>) {
    match term {
        Term::Const { width, value } => {
            if !out.contains(&(*width, *value)) {
                out.push((*width, *value));
            }
        }
        Term::Not(inner) => collect_constants(inner, out),
        Term::Eq { left, right, .. }
        | Term::Add { left, right, .. }
        | Term::Sub { left, right, .. } => {
            collect_constants(left, out);
            collect_constants(right, out);
        }
        Term::Bool(_) | Term::Var { .. } => {}
    }
}

fn replace_constant(term: &Term, width: u32, value: u64, name: &str) -> Result<Term, Error> {
    match term {
        Term::Const { width: w, value: v } if *w == width && *v == value => Term::var(width, name),
        Term::Bool(_) | Term::Const { .. } | Term::Var { .. } => Ok(term.clone()),
        Term::Not(inner) => Ok(Term::not(replace_constant(inner, width, value, name)?)?),
        Term::Eq { left, right, .. } => Ok(Term::eq(
            replace_constant(left, width, value, name)?,
            replace_constant(right, width, value, name)?,
        )?),
        Term::Add { left, right, .. } => Ok(Term::add(
            replace_constant(left, width, value, name)?,
            replace_constant(right, width, value, name)?,
        )?),
        Term::Sub { left, right, .. } => Ok(Term::sub(
            replace_constant(left, width, value, name)?,
            replace_constant(right, width, value, name)?,
        )?),
    }
}

/// Paths (0 = left, 1 = right) to every `add`/`sub` node, in pre-order.
fn compound_paths(term: &Term) -> Vec<Vec<usize>> {
    fn walk(term: &Term, prefix: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        match term {
            Term::Add { left, right, .. } | Term::Sub { left, right, .. } => {
                out.push(prefix.clone());
                prefix.push(0);
                walk(left, prefix, out);
                prefix.pop();
                prefix.push(1);
                walk(right, prefix, out);
                prefix.pop();
            }
            Term::Eq { left, right, .. } => {
                prefix.push(0);
                walk(left, prefix, out);
                prefix.pop();
                prefix.push(1);
                walk(right, prefix, out);
                prefix.pop();
            }
            Term::Not(inner) => {
                prefix.push(0);
                walk(inner, prefix, out);
                prefix.pop();
            }
            Term::Bool(_) | Term::Const { .. } | Term::Var { .. } => {}
        }
    }
    let mut out = Vec::new();
    walk(term, &mut Vec::new(), &mut out);
    out
}

fn subterm_at<'a>(term: &'a Term, path: &[usize]) -> Option<&'a Term> {
    let mut current = term;
    for &index in path {
        current = match current {
            Term::Not(inner) => {
                if index == 0 {
                    inner.as_ref()
                } else {
                    return None;
                }
            }
            Term::Eq { left, right, .. }
            | Term::Add { left, right, .. }
            | Term::Sub { left, right, .. } => {
                if index == 0 {
                    left.as_ref()
                } else if index == 1 {
                    right.as_ref()
                } else {
                    return None;
                }
            }
            Term::Bool(_) | Term::Const { .. } | Term::Var { .. } => return None,
        };
    }
    Some(current)
}

fn replace_at(term: &Term, path: &[usize], replacement: &Term) -> Result<Term, Error> {
    if path.is_empty() {
        return Ok(replacement.clone());
    }
    let head = path[0];
    let rest = &path[1..];
    if head > 1 {
        return Err(Error::RuleMismatch("generalisation path is out of range"));
    }
    match term {
        Term::Not(inner) => {
            if head != 0 {
                return Err(Error::RuleMismatch("generalisation path is out of range"));
            }
            Ok(Term::not(replace_at(inner, rest, replacement)?)?)
        }
        Term::Eq { left, right, .. } => Ok(Term::eq(
            if head == 0 {
                replace_at(left, rest, replacement)?
            } else {
                left.as_ref().clone()
            },
            if head == 1 {
                replace_at(right, rest, replacement)?
            } else {
                right.as_ref().clone()
            },
        )?),
        Term::Add { left, right, .. } => Ok(Term::add(
            if head == 0 {
                replace_at(left, rest, replacement)?
            } else {
                left.as_ref().clone()
            },
            if head == 1 {
                replace_at(right, rest, replacement)?
            } else {
                right.as_ref().clone()
            },
        )?),
        Term::Sub { left, right, .. } => Ok(Term::sub(
            if head == 0 {
                replace_at(left, rest, replacement)?
            } else {
                left.as_ref().clone()
            },
            if head == 1 {
                replace_at(right, rest, replacement)?
            } else {
                right.as_ref().clone()
            },
        )?),
        Term::Bool(_) | Term::Const { .. } | Term::Var { .. } => {
            Err(Error::RuleMismatch("generalisation path runs into a leaf"))
        }
    }
}

/// Generate every generalisation of `prop` under the two rules, keeping only
/// those that [`verify_generalisation`] accepts. Deterministic order: constants
/// first (pre-order of first occurrence), then compound subterms (pre-order).
pub fn generalise_detailed(prop: &Prop) -> Vec<Generalisation> {
    let mut out: Vec<Generalisation> = Vec::new();
    let mut seen: BTreeSet<Digest> = BTreeSet::new();

    let mut constants = Vec::new();
    collect_constants(prop, &mut constants);
    for (width, value) in constants {
        let name = fresh_name(prop, "g");
        if let Ok(proposition) = replace_constant(prop, width, value, &name) {
            if let Ok(replacement) = Term::constant(width, value) {
                let mut replacements = BTreeMap::new();
                replacements.insert(name, replacement);
                push_candidate(
                    &mut out,
                    &mut seen,
                    proposition,
                    GeneraliseRule::ConstantToVariable,
                    replacements,
                );
            }
        }
    }

    for path in compound_paths(prop) {
        let Some(subterm) = subterm_at(prop, &path) else {
            continue;
        };
        let Some(width) = subterm.width() else {
            continue;
        };
        let name = fresh_name(prop, "s");
        if let Ok(variable) = Term::var(width, &name) {
            if let Ok(proposition) = replace_at(prop, &path, &variable) {
                let mut replacements = BTreeMap::new();
                replacements.insert(name, subterm.clone());
                push_candidate(
                    &mut out,
                    &mut seen,
                    proposition,
                    GeneraliseRule::SubtermToVariable,
                    replacements,
                );
            }
        }
    }

    out.retain(|candidate| verify_generalisation(candidate, prop));
    out
}

fn push_candidate(
    out: &mut Vec<Generalisation>,
    seen: &mut BTreeSet<Digest>,
    proposition: Prop,
    rule: GeneraliseRule,
    replacements: BTreeMap<String, Term>,
) {
    if !seen.insert(proposition.digest()) {
        return;
    }
    out.push(Generalisation {
        proposition,
        rule,
        replacements,
    });
}

/// Generalise a refuted proposition, guided by its counterexample.
///
/// The model must be bound to `prop` (same proposition digest); a model for a
/// different proposition yields no generalisations rather than a silent guess.
/// The rules themselves are structural over `prop`; the preserved DIMACS model
/// cannot be mapped to named variables without duplicating checker internals, so
/// its role here is to certify that `prop` is genuinely falsifiable and to bind the
/// call to that specific proposition.
pub fn generalise(prop: &Prop, model: &Model) -> Vec<Prop> {
    if model.proposition_digest != prop.digest() {
        return Vec::new();
    }
    generalise_detailed(prop)
        .into_iter()
        .map(|candidate| candidate.proposition)
        .collect()
}

// ---------------------------------------------------------------------------
// Goals and the lemma pool
// ---------------------------------------------------------------------------

/// A proposition the run is asked to prove.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goal {
    pub name: String,
    pub proposition: Prop,
}

impl Goal {
    pub fn new(name: impl Into<String>, proposition: Prop) -> Self {
        Goal {
            name: name.into(),
            proposition,
        }
    }
}

/// A seed lemma supplied to [`run`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lemma {
    pub name: String,
    pub proposition: Prop,
}

impl Lemma {
    pub fn new(name: impl Into<String>, proposition: Prop) -> Self {
        Lemma {
            name: name.into(),
            proposition,
        }
    }
}

/// Where a pooled lemma came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Supplied by the caller.
    Seed,
    /// Produced by generalising another proposition.
    Generalised {
        /// The name of the proposition it generalises (a lemma or a goal).
        from: String,
        /// The rule that produced it.
        rule: GeneraliseRule,
    },
}

/// One lemma and everything the run knows about it.
#[derive(Clone, Debug)]
pub struct PoolLemma {
    pub name: String,
    pub proposition: Prop,
    pub origin: Origin,
    pub proved: bool,
    /// The accepted kernel certificate, if proved.
    pub certificate: Option<Certificate>,
    /// The CNF digest of a counterexample, if the proposition is falsifiable.
    pub counterexample: Option<Digest>,
    /// A refusal or explanatory note.
    pub note: Option<String>,
}

/// A deterministic, insertion-ordered pool of lemmas keyed by name and by
/// proposition digest.
#[derive(Default)]
pub struct LemmaPool {
    lemmas: Vec<PoolLemma>,
    by_name: BTreeMap<String, usize>,
    by_digest: BTreeMap<Digest, usize>,
}

impl LemmaPool {
    pub fn new() -> Self {
        LemmaPool::default()
    }

    /// Insert a seed lemma. Returns `false` if the name or proposition already
    /// exists.
    pub fn insert_seed(&mut self, lemma: Lemma) -> bool {
        self.insert(lemma, Origin::Seed)
    }

    /// Insert a generalised lemma. Returns `false` if the name or proposition
    /// already exists.
    pub fn insert_generalised(&mut self, lemma: Lemma, from: &str, rule: GeneraliseRule) -> bool {
        self.insert(
            lemma,
            Origin::Generalised {
                from: from.to_string(),
                rule,
            },
        )
    }

    fn insert(&mut self, lemma: Lemma, origin: Origin) -> bool {
        if self.by_name.contains_key(&lemma.name) {
            return false;
        }
        let digest = lemma.proposition.digest();
        if self.by_digest.contains_key(&digest) {
            return false;
        }
        let index = self.lemmas.len();
        self.by_name.insert(lemma.name.clone(), index);
        self.by_digest.insert(digest, index);
        self.lemmas.push(PoolLemma {
            name: lemma.name,
            proposition: lemma.proposition,
            origin,
            proved: false,
            certificate: None,
            counterexample: None,
            note: None,
        });
        true
    }

    pub fn len(&self) -> usize {
        self.lemmas.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lemmas.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &PoolLemma> {
        self.lemmas.iter()
    }

    pub fn get(&self, name: &str) -> Option<&PoolLemma> {
        self.by_name.get(name).map(|&index| &self.lemmas[index])
    }

    fn proposition(&self, name: &str) -> Option<&Prop> {
        self.get(name).map(|lemma| &lemma.proposition)
    }

    fn mark_proved(&mut self, name: &str, certificate: Certificate) {
        if let Some(&index) = self.by_name.get(name) {
            let lemma = &mut self.lemmas[index];
            lemma.proved = true;
            lemma.certificate = Some(certificate);
            lemma.note = None;
        }
    }

    fn set_note(&mut self, name: &str, note: String) {
        if let Some(&index) = self.by_name.get(name) {
            self.lemmas[index].note = Some(note);
        }
    }

    fn set_counterexample(&mut self, name: &str, digest: Digest) {
        if let Some(&index) = self.by_name.get(name) {
            self.lemmas[index].counterexample = Some(digest);
        }
    }

    /// Lemmas contained in `cert`'s derivation, decided structurally: a lemma is
    /// used iff a **proper ancestor** of the root step concludes a term whose
    /// digest equals the lemma's proposition digest.
    pub fn lemmas_used(&self, cert: &Certificate) -> Vec<String> {
        let ancestors = strict_ancestors(cert, cert.theorem_id());
        let digests: BTreeSet<Digest> = ancestors
            .iter()
            .filter_map(|id| cert.step(*id))
            .map(|step| step.conclusion().digest())
            .collect();
        self.lemmas
            .iter()
            .filter(|lemma| lemma.proved && digests.contains(&lemma.proposition.digest()))
            .map(|lemma| lemma.name.clone())
            .collect()
    }
}

/// Every step reachable from `root` via premises, excluding `root` itself.
fn strict_ancestors(cert: &Certificate, root: u32) -> BTreeSet<u32> {
    let mut seen = BTreeSet::new();
    let mut stack: Vec<u32> = cert
        .step(root)
        .map(|step| step.premises().to_vec())
        .unwrap_or_default();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(step) = cert.step(id) {
            for &premise in step.premises() {
                stack.push(premise);
            }
        }
    }
    seen
}

fn certificate_digest(cert: &Certificate) -> Digest {
    let mut canon = crate::Canon::new("tekmerion/cegis/certificate/v1");
    canon.bytes(cert.render().as_bytes());
    canon.finish()
}

// ---------------------------------------------------------------------------
// Building lemma-using derivations
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum RootRule {
    Congr,
    Sym,
}

/// Renumber a certificate's steps to `0..n-1` and return the old->new map.
fn renumber(cert: &Certificate) -> (Vec<Step>, BTreeMap<u32, u32>) {
    let mut map = BTreeMap::new();
    for (index, step) in cert.steps().iter().enumerate() {
        map.insert(step.id(), index as u32);
    }
    let steps = cert
        .steps()
        .iter()
        .map(|step| {
            let id = map[&step.id()];
            let conclusion = step.conclusion().clone();
            match step.rule() {
                Rule::Refl => Step::refl(id, conclusion),
                Rule::Sym => Step::sym(id, map[&step.premises()[0]], conclusion),
                Rule::Trans => Step::trans(
                    id,
                    map[&step.premises()[0]],
                    map[&step.premises()[1]],
                    conclusion,
                ),
                Rule::Congr => Step::congr(id, map[&step.premises()[0]], conclusion),
                Rule::Bitblast { cnf, lrat } => Step::bitblast(id, *cnf, *lrat, conclusion),
            }
        })
        .collect();
    (steps, map)
}

/// Try to extend a lemma's certificate with a single `congr`/`sym` root step whose
/// conclusion is `goal`. Returns a structurally valid certificate; it is the
/// caller's job to run the real checker.
fn compose(base: &Certificate, goal: &Prop, rule: RootRule) -> Option<Certificate> {
    let (mut steps, map) = renumber(base);
    let premise = *map.get(&base.theorem_id())?;
    let new_id = steps.len() as u32;
    let step = match rule {
        RootRule::Congr => Step::congr(new_id, premise, goal.clone()),
        RootRule::Sym => Step::sym(new_id, premise, goal.clone()),
    };
    steps.push(step);
    Certificate::new(new_id, steps, base.blobs().to_vec()).ok()
}

/// Search the proved lemmas for a one-step `congr` or `sym` derivation of `goal`
/// and return the first certificate the real checker accepts. Deterministic:
/// pool insertion order, `congr` before `sym`.
fn derive_from_lemmas(goal: &Prop, pool: &LemmaPool) -> Option<Certificate> {
    for lemma in pool.iter() {
        if !lemma.proved {
            continue;
        }
        let Some(base) = &lemma.certificate else {
            continue;
        };
        for rule in [RootRule::Congr, RootRule::Sym] {
            if let Some(cert) = compose(base, goal, rule) {
                if let Ok(theorem) = check(&cert) {
                    if theorem.proposition() == goal {
                        return Some(cert);
                    }
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// The report
// ---------------------------------------------------------------------------

/// What happened to one goal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoalReport {
    pub name: String,
    pub proposition: Prop,
    pub proved: bool,
    /// Lemmas used, decided by the strict-ancestor digest rule.
    pub lemmas_used: Vec<String>,
    pub certificate_digest: Option<Digest>,
    pub checker_accept: bool,
    /// A counterexample, refusal, or budget note.
    pub note: Option<String>,
}

/// What happened to one lemma.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LemmaReport {
    pub name: String,
    pub proposition: Prop,
    pub proved: bool,
    /// How many distinct accepted goal derivations use this lemma.
    pub times_used: usize,
    /// The names of those goals, in goal order.
    pub goals_using: Vec<String>,
    pub certificate_digest: Option<Digest>,
    pub checker_accept: bool,
    pub origin: Origin,
    pub note: Option<String>,
}

impl LemmaReport {
    /// A lemma is reused only when at least two different goal derivations use it.
    pub fn reused(&self) -> bool {
        self.times_used >= 2
    }
}

/// The full outcome of [`run`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub goals: Vec<GoalReport>,
    pub lemmas: Vec<LemmaReport>,
    pub budget: usize,
    pub solver_calls: usize,
    pub exhausted: bool,
    /// A solver failure, if the run could not continue.
    pub error: Option<String>,
}

impl Report {
    /// The lemmas used by at least two different accepted goal derivations.
    pub fn reused(&self) -> Vec<&LemmaReport> {
        self.lemmas.iter().filter(|lemma| lemma.reused()).collect()
    }
}

struct GoalOutcome {
    report: GoalReport,
    certificate: Option<Certificate>,
}

struct RunState {
    pool: LemmaPool,
    budget: usize,
    solver_calls: usize,
    exhausted: bool,
    error: Option<String>,
}

impl RunState {
    fn new(budget: usize) -> Self {
        RunState {
            pool: LemmaPool::new(),
            budget,
            solver_calls: 0,
            exhausted: false,
            error: None,
        }
    }

    /// Reserve one solver call, or mark the budget exhausted.
    fn can_call(&mut self) -> bool {
        if self.error.is_some() {
            return false;
        }
        if self.solver_calls >= self.budget {
            self.exhausted = true;
            return false;
        }
        true
    }

    fn fail(&mut self, error: CegisError) {
        if self.error.is_none() {
            self.error = Some(error.to_string());
        }
        self.exhausted = true;
    }

    /// Try to prove a pooled lemma. Returns the names of generalised candidates it
    /// added, so the caller can queue them.
    fn prove_lemma(&mut self, name: &str, allow_generalise: bool) -> Vec<String> {
        let Some(prop) = self.pool.proposition(name).cloned() else {
            return Vec::new();
        };
        if self
            .pool
            .get(name)
            .map(|lemma| lemma.proved)
            .unwrap_or(true)
        {
            return Vec::new();
        }
        if prop.sort() != Sort::Bool {
            self.pool
                .set_note(name, "not a Boolean proposition".to_string());
            return Vec::new();
        }
        if !self.can_call() {
            self.pool
                .set_note(name, "budget exhausted before counterexample".to_string());
            return Vec::new();
        }
        let counterexample = match counterexample_result(&prop) {
            Ok(value) => {
                self.solver_calls += 1;
                value
            }
            Err(error) => {
                self.solver_calls += 1;
                self.fail(error);
                return Vec::new();
            }
        };
        match counterexample {
            None => {
                if !self.can_call() {
                    self.pool
                        .set_note(name, "budget exhausted before certification".to_string());
                    return Vec::new();
                }
                let outcome = match certify_result(&prop) {
                    Ok(value) => {
                        self.solver_calls += 1;
                        value
                    }
                    Err(error) => {
                        self.solver_calls += 1;
                        self.fail(error);
                        return Vec::new();
                    }
                };
                match outcome.certificate {
                    Some(certificate) => match check(&certificate) {
                        Ok(theorem) if theorem.proposition() == &prop => {
                            self.pool.mark_proved(name, certificate);
                        }
                        Ok(theorem) => self.pool.set_note(
                            name,
                            format!(
                                "certificate was accepted for a different proposition: {}",
                                theorem.render()
                            ),
                        ),
                        Err(error) => self
                            .pool
                            .set_note(name, format!("native::check refused: {error}")),
                    },
                    None => self.pool.set_note(
                        name,
                        outcome
                            .refusal
                            .unwrap_or_else(|| "no certificate and no refusal".to_string()),
                    ),
                }
                Vec::new()
            }
            Some(model) => {
                self.pool.set_counterexample(name, model.dimacs_digest);
                self.pool.set_note(
                    name,
                    format!(
                        "counterexample witnessed by CNF {}",
                        model.dimacs_digest.hex()
                    ),
                );
                if !allow_generalise {
                    return Vec::new();
                }
                let mut added = Vec::new();
                for (index, candidate) in generalise_detailed(&prop).into_iter().enumerate() {
                    if self.pool.len() >= MAX_LEMMAS {
                        break;
                    }
                    if !verify_generalisation(&candidate, &prop) {
                        continue;
                    }
                    let lemma = Lemma::new(
                        format!("{name}_g{index}_{}", candidate.rule.name()),
                        candidate.proposition.clone(),
                    );
                    let candidate_name = lemma.name.clone();
                    if self.pool.insert_generalised(lemma, name, candidate.rule) {
                        added.push(candidate_name);
                    }
                }
                added
            }
        }
    }

    fn attempt_goal(&mut self, goal: &Goal) -> GoalOutcome {
        let prop = &goal.proposition;
        if prop.sort() != Sort::Bool || prop.validate().is_err() {
            return GoalOutcome {
                report: unproved_goal(goal, Some("not a Boolean proposition".to_string())),
                certificate: None,
            };
        }
        if self.exhausted {
            return GoalOutcome {
                report: unproved_goal(goal, Some("budget exhausted".to_string())),
                certificate: None,
            };
        }

        // 1. A derivation that genuinely uses a pooled lemma.
        if let Some(certificate) = derive_from_lemmas(prop, &self.pool) {
            if let Ok(theorem) = check(&certificate) {
                if theorem.proposition() == prop {
                    let lemmas_used = self.pool.lemmas_used(&certificate);
                    return GoalOutcome {
                        report: GoalReport {
                            name: goal.name.clone(),
                            proposition: prop.clone(),
                            proved: true,
                            lemmas_used,
                            certificate_digest: Some(certificate_digest(&certificate)),
                            checker_accept: true,
                            note: None,
                        },
                        certificate: Some(certificate),
                    };
                }
            }
        }

        // 2. A direct proof, if the goal is valid.
        if !self.can_call() {
            return GoalOutcome {
                report: unproved_goal(goal, Some("budget exhausted".to_string())),
                certificate: None,
            };
        }
        let counterexample = match counterexample_result(prop) {
            Ok(value) => {
                self.solver_calls += 1;
                value
            }
            Err(error) => {
                self.solver_calls += 1;
                let message = error.to_string();
                self.fail(error);
                return GoalOutcome {
                    report: unproved_goal(goal, Some(message)),
                    certificate: None,
                };
            }
        };
        match counterexample {
            None => {
                if !self.can_call() {
                    return GoalOutcome {
                        report: unproved_goal(goal, Some("budget exhausted".to_string())),
                        certificate: None,
                    };
                }
                let outcome = match certify_result(prop) {
                    Ok(value) => {
                        self.solver_calls += 1;
                        value
                    }
                    Err(error) => {
                        self.solver_calls += 1;
                        let message = error.to_string();
                        self.fail(error);
                        return GoalOutcome {
                            report: unproved_goal(goal, Some(message)),
                            certificate: None,
                        };
                    }
                };
                match outcome.certificate {
                    Some(certificate) => match check(&certificate) {
                        Ok(theorem) if theorem.proposition() == prop => {
                            let lemmas_used = self.pool.lemmas_used(&certificate);
                            GoalOutcome {
                                report: GoalReport {
                                    name: goal.name.clone(),
                                    proposition: prop.clone(),
                                    proved: true,
                                    lemmas_used,
                                    certificate_digest: Some(certificate_digest(&certificate)),
                                    checker_accept: true,
                                    note: None,
                                },
                                certificate: Some(certificate),
                            }
                        }
                        Ok(theorem) => GoalOutcome {
                            report: unproved_goal(
                                goal,
                                Some(format!(
                                    "certificate was accepted for a different proposition: {}",
                                    theorem.render()
                                )),
                            ),
                            certificate: None,
                        },
                        Err(error) => GoalOutcome {
                            report: unproved_goal(
                                goal,
                                Some(format!("native::check refused: {error}")),
                            ),
                            certificate: None,
                        },
                    },
                    None => GoalOutcome {
                        report: unproved_goal(
                            goal,
                            outcome
                                .refusal
                                .or_else(|| Some("no certificate and no refusal".to_string())),
                        ),
                        certificate: None,
                    },
                }
            }
            Some(model) => {
                // The goal is false. Generalise it into candidate lemmas and try
                // to prove them; the goal itself stays unproved.
                let mut added = Vec::new();
                for (index, candidate) in generalise_detailed(prop).into_iter().enumerate() {
                    if self.pool.len() >= MAX_LEMMAS {
                        break;
                    }
                    if !verify_generalisation(&candidate, prop) {
                        continue;
                    }
                    let lemma = Lemma::new(
                        format!("{}_g{index}_{}", goal.name, candidate.rule.name()),
                        candidate.proposition.clone(),
                    );
                    let candidate_name = lemma.name.clone();
                    if self
                        .pool
                        .insert_generalised(lemma, &goal.name, candidate.rule)
                    {
                        added.push(candidate_name);
                    }
                }
                for candidate_name in added {
                    if self.exhausted {
                        break;
                    }
                    self.prove_lemma(&candidate_name, false);
                }
                GoalOutcome {
                    report: unproved_goal(
                        goal,
                        Some(format!(
                            "counterexample witnessed by CNF {}",
                            model.dimacs_digest.hex()
                        )),
                    ),
                    certificate: None,
                }
            }
        }
    }
}

fn unproved_goal(goal: &Goal, note: Option<String>) -> GoalReport {
    GoalReport {
        name: goal.name.clone(),
        proposition: goal.proposition.clone(),
        proved: false,
        lemmas_used: Vec::new(),
        certificate_digest: None,
        checker_accept: false,
        note,
    }
}

/// Run the CEGIS loop.
///
/// `budget` is the maximum number of solver invocations (`cadical` runs) the whole
/// run may spend; each counterexample query and each certification attempt costs
/// one. The run stops cleanly when the budget is exhausted and says so in the
/// report. Seed lemmas are proved first; then goals are attempted in order, each
/// preferring a pooled-lemma derivation over a direct proof; false propositions are
/// generalised (depth one) and their candidates attempted. Reuse is computed at the
/// end, structurally, over the stored accepted goal derivations.
pub fn run(goals: &[Goal], seed_lemmas: &[Lemma], budget: usize) -> Report {
    let mut state = RunState::new(budget);
    for lemma in seed_lemmas {
        state.pool.insert_seed(lemma.clone());
    }

    // Prove seed lemmas, then any generalisations they spawn (depth one).
    let mut queue: Vec<(String, bool)> = state
        .pool
        .iter()
        .map(|lemma| (lemma.name.clone(), true))
        .collect();
    let mut index = 0;
    while index < queue.len() {
        if state.exhausted {
            break;
        }
        let (name, allow_generalise) = queue[index].clone();
        index += 1;
        if state
            .pool
            .get(&name)
            .map(|lemma| lemma.proved)
            .unwrap_or(true)
        {
            continue;
        }
        for added in state.prove_lemma(&name, allow_generalise) {
            queue.push((added, false));
        }
    }

    let mut outcomes: Vec<GoalOutcome> =
        goals.iter().map(|goal| state.attempt_goal(goal)).collect();

    // Reuse: count, for each lemma, the distinct accepted goal derivations whose
    // strict premise closure contains it.
    let mut usage: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for lemma in state.pool.iter() {
        usage.insert(lemma.name.clone(), Vec::new());
    }
    for outcome in &outcomes {
        if let Some(certificate) = &outcome.certificate {
            for lemma in state.pool.lemmas_used(certificate) {
                if let Some(goals_using) = usage.get_mut(&lemma) {
                    goals_using.push(outcome.report.name.clone());
                }
            }
        }
    }

    let lemmas: Vec<LemmaReport> = state
        .pool
        .iter()
        .map(|lemma| {
            let goals_using = usage.get(&lemma.name).cloned().unwrap_or_default();
            LemmaReport {
                name: lemma.name.clone(),
                proposition: lemma.proposition.clone(),
                proved: lemma.proved,
                times_used: goals_using.len(),
                goals_using,
                certificate_digest: lemma.certificate.as_ref().map(certificate_digest),
                checker_accept: lemma.proved,
                origin: lemma.origin.clone(),
                note: lemma.note.clone(),
            }
        })
        .collect();

    let goal_reports = outcomes.drain(..).map(|outcome| outcome.report).collect();

    let (budget, solver_calls, exhausted, error) = (
        state.budget,
        state.solver_calls,
        state.exhausted,
        state.error,
    );

    Report {
        goals: goal_reports,
        lemmas,
        budget,
        solver_calls,
        exhausted,
        error,
    }
}
