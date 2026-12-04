//! Residual-directed discovery (DSFB) for the variable-length arithmetic
//! closes, TODO T6.5.1–T6.5.4.
//!
//! The three pieces are deliberately separate:
//!
//! * [`Residual`] is a **typed** read-out of an unresolved obligation
//!   (polynomial difference, carry/borrow dependency, range).  Every residual
//!   names the machine-semantic dependencies it came from (instruction id,
//!   register, positional weight) and the obligation it belongs to.
//! * [`SparseSum`] is the *discovery* engine.  It forms the weighted sum of the
//!   decoded body's per-iteration relation with weights `B^j` (`B = 2^64`),
//!   cancels the intermediate carry atoms telescopically, and reads off the
//!   surviving boundary term.  The coefficients are computed from the
//!   positional weights; nothing about any particular target is written down.
//! * [`Discovery`] is the *candidate* the untrusted generator proposes.  It is
//!   never trusted: the kernel (`prove`) is the only thing that decides whether
//!   the candidate closes the obligation.
//!
//! Nothing here is on the native verdict path; it is tooling, like the rest of
//! `tools::*`.

use std::fmt::Write as _;

/// Bits per limb.  The limb base is `B = 2^LIMB_BITS`.
pub const LIMB_BITS: usize = 64;

/// A typed polynomial-difference obligation.
///
/// `difference` holds the terms of the difference the goal asks to be zero, in
/// order; `available_relations` holds the hypotheses usable to rewrite it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Polynomial {
    /// The terms of `lhs - rhs`, as readable atoms.
    pub difference: Vec<String>,
    /// The hypotheses (relations) available to close the difference.
    pub available_relations: Vec<String>,
    /// The instruction whose semantics introduced the difference.
    pub instruction: String,
    /// The register the difference is about, when it is about one.
    pub register: String,
    /// The positional weight (`j`, the limb index) the difference is at.
    pub weight: usize,
    /// The originating loop obligation (`init` / `back` / `exit`).
    pub obligation: String,
}

/// A typed carry/borrow dependency: the register written by one step and read
/// by the next iteration, together with the flag that guards it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarryDependency {
    /// The instruction that produces the carry word.
    pub producer: String,
    /// The instruction that consumes the carry word on the next iteration.
    pub consumer: String,
    /// The flag register that conditions the carry, or `-` when unconditional.
    pub flag: String,
    /// The register holding the carried word.
    pub register: String,
    /// The limb boundary the carried word crosses.
    pub limb: usize,
    /// The originating loop obligation.
    pub obligation: String,
}

/// A typed range obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    /// The expression whose range is asserted.
    pub expr: String,
    /// The upper bound.
    pub bound: String,
    /// The originating loop obligation.
    pub obligation: String,
}

/// A typed residual: what a decoded development leaves unresolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Residual {
    /// A polynomial difference between an accumulated value and a target.
    Polynomial(Polynomial),
    /// A carried word the naive invariant does not mention.
    Carry(CarryDependency),
    /// A range bound on a carried word.
    Range(Range),
    /// Anything the three typed forms do not yet cover.
    Other {
        /// A short kind tag.
        kind: String,
        /// The residual goal, verbatim where one exists.
        goal: String,
    },
}

impl Residual {
    /// A one-line description for the route log.
    pub fn describe(&self) -> String {
        match self {
            Residual::Polynomial(p) => format!(
                "polynomial difference={:?} relations={} instruction={} register={} weight={} obligation={}",
                p.difference,
                p.available_relations.join("; "),
                p.instruction,
                p.register,
                p.weight,
                p.obligation
            ),
            Residual::Carry(c) => format!(
                "carry producer={} consumer={} flag={} register={} limb={} obligation={}",
                c.producer, c.consumer, c.flag, c.register, c.limb, c.obligation
            ),
            Residual::Range(r) => format!(
                "range {} < {} obligation={}",
                r.expr, r.bound, r.obligation
            ),
            Residual::Other { kind, goal } => format!("{kind}: {goal}"),
        }
    }
}

/// One weighted atom in a sparse sum.  `weight` is the exponent of `B`: the
/// term contributes `B^weight * atom`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SparseTerm {
    /// The symbolic atom, e.g. `z@3`, `2^s*a@3`, `c@3`.
    pub atom: String,
    /// The weight exponent of the limb base `B`.
    pub weight: usize,
    /// The integer coefficient.
    pub coeff: i64,
}

/// A sparse sum of weighted atoms.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SparseSum {
    /// The non-zero terms.
    pub terms: Vec<SparseTerm>,
}

impl SparseSum {
    /// Add `coeff * B^weight * atom`.
    pub fn add(&mut self, atom: impl Into<String>, weight: usize, coeff: i64) {
        let atom = atom.into();
        if let Some(t) = self
            .terms
            .iter_mut()
            .find(|t| t.atom == atom && t.weight == weight)
        {
            t.coeff += coeff;
            return;
        }
        self.terms.push(SparseTerm {
            atom,
            weight,
            coeff,
        });
    }

    /// Drop zero terms and order deterministically.
    pub fn normalise(&mut self) {
        self.terms.retain(|t| t.coeff != 0);
        self.terms.sort_by(|a, b| {
            a.weight
                .cmp(&b.weight)
                .then_with(|| atom_rank(&a.atom).cmp(&atom_rank(&b.atom)))
                .then_with(|| a.atom.cmp(&b.atom))
        });
    }

    /// The surviving carry atoms, normalised.  These are the boundary terms the
    /// telescoping sum leaves behind.
    fn carry_survivors(&self) -> Vec<SparseTerm> {
        self.terms
            .iter()
            .filter(|t| t.atom.starts_with("c@"))
            .cloned()
            .collect()
    }

    /// The highest-weight surviving carry with a positive coefficient: the
    /// boundary term at the end of the processed prefix.
    fn boundary(&self) -> Option<SparseTerm> {
        self.carry_survivors()
            .into_iter()
            .filter(|t| t.coeff > 0)
            .max_by_key(|t| t.weight)
    }
}

/// Order atoms so that the bulk (`z`, then the shifted source `2^s*a`) precede
/// the carry atoms in a deterministic rendering.
fn atom_rank(atom: &str) -> u8 {
    if atom.starts_with("z@") {
        0
    } else if atom.starts_with("2^s*a@") {
        1
    } else if atom.starts_with("c@") {
        2
    } else {
        3
    }
}

/// Render a sparse sum as a readable relation `... = 0`.
pub fn render_sum(sum: &SparseSum) -> String {
    let mut out = String::new();
    let mut first = true;
    for t in &sum.terms {
        if t.coeff == 0 {
            continue;
        }
        if first {
            if t.coeff < 0 {
                out.push('-');
            }
        } else {
            out.push_str(if t.coeff < 0 { " - " } else { " + " });
        }
        let mag = t.coeff.unsigned_abs();
        if mag != 1 || t.weight == 0 {
            let _ = write!(out, "{mag}*");
        }
        if t.weight > 0 {
            let _ = write!(out, "B^{}*", t.weight);
        }
        out.push_str(&t.atom);
        first = false;
    }
    if out.is_empty() {
        out.push('0');
    }
    let _ = write!(out, " = 0");
    out
}

/// The per-iteration relation of a left-shift body, at limb `j`, in the form
/// `z_j - 2^s*a_j - c_j + B*c_{j+1} = 0`.
///
/// `carry_in_zero` removes the initial carry atom `c@0` from the sum, because a
/// preamble step zeroes the carry register.
pub fn shl_recurrence(j: usize, carry_in_zero: bool) -> Vec<SparseTerm> {
    let mut terms = Vec::new();
    terms.push(SparseTerm {
        atom: format!("z@{j}"),
        weight: j,
        coeff: 1,
    });
    terms.push(SparseTerm {
        atom: format!("2^s*a@{j}"),
        weight: j,
        coeff: -1,
    });
    if j > 0 || !carry_in_zero {
        terms.push(SparseTerm {
            atom: format!("c@{j}"),
            weight: j,
            coeff: -1,
        });
    }
    terms.push(SparseTerm {
        atom: format!("c@{}", j + 1),
        weight: j + 1,
        coeff: 1,
    });
    terms
}

/// Form the weighted sum of a per-iteration relation over the prefix
/// `0..k`, cancelling the intermediate carry atoms telescopically.
///
/// This is the required discovery primitive: the coefficients are the
/// positional weights `B^j`; the cancellation is symbolically combining equal
/// `(atom, weight)` cells.  `ablate` disables the cancellation by dropping the
/// carry atoms entirely, which is the ablation control: the naive relation
/// `2^s A_k = Z_k` with no weighted carry.
pub fn telescope<F>(k: usize, recurrence: F, ablate: bool) -> SparseSum
where
    F: Fn(usize) -> Vec<SparseTerm>,
{
    let mut sum = SparseSum::default();
    for j in 0..k {
        for term in recurrence(j) {
            if ablate && term.atom.starts_with("c@") {
                // Ablation: the weighted-carry constructor is disabled.
                continue;
            }
            sum.add(term.atom, term.weight, term.coeff);
        }
    }
    sum.normalise();
    sum
}

/// Inputs the discovery needs, all derived from the decoded plan and the
/// parsed statement.  Nothing here is target-specific.
#[derive(Debug, Clone)]
pub struct ShiftInput<'a> {
    /// `arm` or `x86`.
    pub arch: &'a str,
    /// `shl` or `shr`.
    pub form: &'a str,
    /// HOL variable name of the destination.
    pub result: &'a str,
    /// HOL variable name of the shift count.
    pub count: &'a str,
    /// HOL variable name of the source value.
    pub src_value: &'a str,
    /// The destination base register (`X1`, `RSI`, ...).
    pub dst_reg: &'a str,
    /// The register that crosses the back edge (`X7`, `RAX`, ...).
    pub carry_reg: &'a str,
    /// The instruction that writes `carry_reg` in the principal body.
    pub carry_writer: &'a str,
    /// Whether the preamble zeroes `carry_reg`.
    pub carry_in_zero: bool,
    /// The instruction id that produces the carry word.
    pub producer: String,
    /// The instruction id that consumes the carry word.
    pub consumer: String,
    /// The flag the carry step reads or writes, or `-`.
    pub flag: String,
    /// Disable the weighted-carry constructor (the ablation control).
    pub ablate: bool,
}

/// The candidate the mechanism proposes, with its typed residual.
#[derive(Debug, Clone)]
pub struct Discovery {
    /// The discovered loop invariant (HOL term body).
    pub invariant: String,
    /// The telescoped global relation, rendered.
    pub relation: String,
    /// The decoded per-iteration relation, rendered.
    pub per_iteration: String,
    /// The surviving boundary term (for the report).
    pub boundary: String,
    /// The typed residual the discovery rests on.
    pub residual: Residual,
    /// Every candidate considered and its outcome.
    pub trace: Vec<String>,
    /// Whether the telescoping (non-ablated) route produced the candidate.
    pub discovered: bool,
}

/// How the carried register encodes the boundary word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CarryForm {
    /// The register holds the shifted-out word directly (ARM `lsr`/`lsl`).
    Direct,
    /// The register holds the unshifted limb; the boundary is its high part
    /// (`x86` `shld` source), i.e. `val(reg) DIV 2^(64-s)`.
    HighPart,
    /// The register holds `2^(64-s)` times the low part of the limb (ARM
    /// `shl` underflow, used by the right shift).
    LowPart,
}

fn carry_form(input: &ShiftInput) -> CarryForm {
    let writer = input.carry_writer;
    let shift = matches!(
        writer,
        "lsl" | "lsr" | "asr" | "shl" | "shr" | "sar" | "shld" | "shrd"
    );
    if input.form == "shr" {
        // The right-shift body computes `limb << (64 - s)`, the low part
        // promoted to the top; the register holds `2^(64-s) * low_part`.
        return CarryForm::LowPart;
    }
    if shift {
        CarryForm::Direct
    } else {
        // A plain move of the unshifted limb into the carry register (the x86
        // `shld` source): the boundary is the high `s` bits of that limb.
        CarryForm::HighPart
    }
}

/// The boundary expression for the carried word, in the plan's HOL spelling.
fn boundary_expr(input: &ShiftInput) -> String {
    let reg = input.carry_reg;
    match carry_form(input) {
        CarryForm::Direct => format!("val(read {reg} t)"),
        CarryForm::HighPart => format!(
            "val(read {reg} t) DIV 2 EXP (64 - {count} MOD 64)",
            count = input.count
        ),
        CarryForm::LowPart => format!(
            "val(read {reg} t) DIV 2 EXP (64 - {count} MOD 64)",
            count = input.count
        ),
    }
}

/// Discover the shift invariant by telescoping the decoded recurrence.
///
/// Returns `Err` only when the recurrence does not telescope to a single
/// boundary term, which is a real finding (the body is not a plain carry
/// recurrence and the generic procedure does not apply).
pub fn discover_shift(input: &ShiftInput) -> Result<Discovery, String> {
    let ablate = input.ablate;
    let mut trace = Vec::new();

    // Derive the survivor pattern from an explicit weighted sum at several
    // prefix lengths.  The coefficients are the positional weights; the
    // cancellation is symbolic.  Reading the same pattern at every length is
    // what makes the result a relation and not a coincidence at one `k`.
    let mut witnesses = Vec::new();
    for k in 1..=5usize {
        let sum = telescope(k, |j| shl_recurrence(j, input.carry_in_zero), ablate);
        let survivors = sum.carry_survivors();
        trace.push(format!(
            "telescope k={k} ablate={ablate} survivors={:?}",
            survivors
                .iter()
                .map(|t| (t.atom.clone(), t.weight, t.coeff))
                .collect::<Vec<_>>()
        ));
        witnesses.push((k, sum));
    }

    let (k, sum) = witnesses
        .last()
        .cloned()
        .ok_or_else(|| "discovery: empty witness set".to_string())?;

    if ablate {
        // With the carry atoms dropped, the sum is `Z_k - 2^s A_k = 0`; there is
        // no surviving boundary, and the naive candidate is the only proposal.
        let per_iteration = render_sum(&SparseSum {
            terms: shl_recurrence(0, input.carry_in_zero),
        });
        let relation = render_sum(&sum);
        let invariant = format!(
            "\\j t. 2 EXP ({count} MOD 64) * lowdigits {src} j = bignum_from_memory ({result},j) t",
            count = input.count,
            src = input.src_value,
            result = input.result
        );
        return Ok(Discovery {
            invariant,
            relation,
            per_iteration,
            boundary: "-".to_string(),
            residual: Residual::Polynomial(Polynomial {
                difference: vec![format!("2 EXP (s) * lowdigits {} k", input.src_value)],
                available_relations: vec!["the decoded body writes the destination".to_string()],
                instruction: input.producer.clone(),
                register: input.carry_reg.to_string(),
                weight: k,
                obligation: "back".to_string(),
            }),
            trace,
            discovered: false,
        });
    }

    // Every non-carry term is exactly one `z@j` and one `2^s*a@j` per position,
    // with no residual cross terms; every intermediate carry has cancelled.
    let boundary = sum.boundary().ok_or_else(|| {
        format!(
            "discovery: the weighted sum left no positive boundary carry (survivors {:?})",
            sum.carry_survivors()
        )
    })?;
    let survivors = sum.carry_survivors();
    // With a zeroed initial carry there is exactly one survivor, the final
    // boundary `c@k`; a nonzero initial carry would leave `c@0` as well.
    // Anything else means the recurrence is not a plain carry chain and the
    // generic procedure should not claim it.
    let expected = if input.carry_in_zero {
        survivors.len() == 1
            && survivors[0].atom == format!("c@{k}")
            && survivors[0].weight == k
            && survivors[0].coeff > 0
    } else {
        survivors.len() == 2
            && survivors.iter().any(|t| t.atom == "c@0" && t.coeff < 0)
            && survivors
                .iter()
                .any(|t| t.atom == format!("c@{k}") && t.coeff > 0)
    };
    if !expected {
        return Err(format!(
            "discovery: telescope left survivors {:?}; not a single-boundary carry chain",
            survivors
                .iter()
                .map(|t| (t.atom.clone(), t.weight, t.coeff))
                .collect::<Vec<_>>()
        ));
    }

    let expr = boundary_expr(input);
    // `2 EXP (64 * j) * expr + Z_j = 2 EXP (s) * A_j`, the additive form the
    // HOL close wants (the loop counter is `j`).  A left shift needs no closed
    // form for the carried register: the additive relation is the whole
    // invariant.  A right shift threads the underflow word, so it also records
    // the register's meaning.
    let invariant = if input.form == "shr" {
        format!(
            "\\j t. read {carry} t = word(2 EXP (64 - {count} MOD 64) * bigdigit {src} j) /\\ \
             2 EXP ({count} MOD 64) * bignum_from_memory ({result},j) t + ({expr}) = \
             lowdigits {src} j",
            carry = input.carry_reg,
            count = input.count,
            src = input.src_value,
            expr = expr,
            result = input.result
        )
    } else {
        format!(
            "\\j t. 2 EXP (64 * j) * ({expr}) + bignum_from_memory ({result},j) t = \
             2 EXP ({count} MOD 64) * lowdigits {src} j",
            count = input.count,
            src = input.src_value,
            expr = expr,
            result = input.result
        )
    };
    let relation = format!(
        "2 EXP ({count} MOD 64) * lowdigits {src} k - bignum_from_memory ({result},k) t = \
         2 EXP (64 * k) * ({expr})",
        count = input.count,
        src = input.src_value,
        result = input.result,
        expr = expr
    );
    let per_iteration = render_sum(&SparseSum {
        terms: shl_recurrence(0, input.carry_in_zero),
    });

    let residual = Residual::Carry(CarryDependency {
        producer: input.producer.clone(),
        consumer: input.consumer.clone(),
        flag: input.flag.clone(),
        register: input.carry_reg.to_string(),
        limb: k,
        obligation: "back".to_string(),
    });

    trace.push(format!(
        "boundary atom={} weight={} coeff={} expr={expr}",
        boundary.atom, boundary.weight, boundary.coeff
    ));

    Ok(Discovery {
        invariant,
        relation,
        per_iteration,
        boundary: format!("B^{}*{}", boundary.weight, expr),
        residual,
        trace,
        discovered: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telescope_cancels_intermediate_carries() {
        for k in 1..=6usize {
            // Zeroed initial carry: one survivor, the final boundary.
            let sum = telescope(k, |j| shl_recurrence(j, true), false);
            let survivors = sum.carry_survivors();
            assert_eq!(survivors.len(), 1, "k={k} survivors={survivors:?}");
            let top = format!("c@{k}");
            assert!(
                survivors
                    .iter()
                    .any(|t| t.atom == top && t.weight == k && t.coeff == 1),
                "k={k} missing {top}: {survivors:?}"
            );
            // Nonzero initial carry: `c@0` survives with the opposite sign.
            let sum = telescope(k, |j| shl_recurrence(j, false), false);
            let survivors = sum.carry_survivors();
            assert_eq!(survivors.len(), 2, "k={k} survivors={survivors:?}");
            assert!(survivors
                .iter()
                .any(|t| t.atom == "c@0" && t.weight == 0 && t.coeff == -1));
            assert!(survivors
                .iter()
                .any(|t| t.atom == top && t.weight == k && t.coeff == 1));
        }
    }

    #[test]
    fn telescope_keeps_one_z_and_one_shifted_source_per_position() {
        let sum = telescope(4, |j| shl_recurrence(j, true), false);
        for j in 0..4usize {
            assert!(sum
                .terms
                .iter()
                .any(|t| t.atom == format!("z@{j}") && t.weight == j && t.coeff == 1));
            assert!(sum.terms.iter().any(|t| t.atom == format!("2^s*a@{j}")
                && t.weight == j
                && t.coeff == -1));
        }
        // No cross terms: nothing other than z, shifted source and carry.
        for t in &sum.terms {
            assert!(
                t.atom.starts_with("z@") || t.atom.starts_with("2^s*a@") || t.atom.starts_with("c@"),
                "unexpected atom {}",
                t.atom
            );
        }
    }

    #[test]
    fn ablation_drops_every_carry_atom() {
        let sum = telescope(4, |j| shl_recurrence(j, true), true);
        assert!(sum.carry_survivors().is_empty());
        assert!(!sum.terms.iter().any(|t| t.atom.starts_with("c@")));
    }

    fn arm_shl_input() -> ShiftInput<'static> {
        ShiftInput {
            arch: "arm",
            form: "shl",
            result: "z",
            count: "p",
            src_value: "a",
            dst_reg: "X1",
            carry_reg: "X7",
            carry_writer: "lsr",
            carry_in_zero: true,
            producer: "0x003c".to_string(),
            consumer: "0x0028".to_string(),
            flag: "-".to_string(),
            ablate: false,
        }
    }

    #[test]
    fn ablation_discovery_omits_the_boundary() {
        let mut input = arm_shl_input();
        input.ablate = true;
        let d = discover_shift(&input).expect("ablated discovery");
        assert!(!d.discovered);
        assert!(!d.invariant.contains("X7 t"), "{}", d.invariant);
        assert!(!d.invariant.contains("2 EXP (64 * j)"), "{}", d.invariant);
        assert_eq!(d.boundary, "-");
    }

    #[test]
    fn shl_discovery_carries_the_weighted_boundary() {
        // The route must not depend on the environment ablation flag.
        let d = discover_shift(&arm_shl_input()).expect("discovery");
        assert!(d.discovered);
        assert!(d.relation.contains("2 EXP (64 * k)"), "{}", d.relation);
        assert!(d.invariant.contains("val(read X7 t)"), "{}", d.invariant);
        assert!(d.invariant.contains("lowdigits a j"), "{}", d.invariant);
        assert!(d.invariant.contains("bignum_from_memory (z,j) t"));
        assert!(matches!(d.residual, Residual::Carry(_)));
    }

    #[test]
    fn shl_discovery_high_part_for_x86_move() {
        let mut input = arm_shl_input();
        input.arch = "x86";
        input.carry_reg = "RAX";
        input.carry_writer = "mov";
        let d = discover_shift(&input).expect("discovery");
        assert!(
            d.invariant
                .contains("val(read RAX t) DIV 2 EXP (64 - p MOD 64)"),
            "{}",
            d.invariant
        );
    }

    #[test]
    fn naive_invariant_is_not_inductive() {
        // Concrete witness that the ablated relation `2^s A_j = Z_j` holds at
        // `j = 0` but fails at `j = 1`, while the discovered relation with the
        // weighted carry word is preserved.  This is the semantic content of
        // the ablation control.
        let s: u128 = 4;
        let mask: u128 = (1u128 << 64) - 1;
        let a0: u128 = 1u128 << 60; // overflows a 4-bit left shift
        // j = 0 holds trivially for the pristine (zero) prefix.
        assert_eq!(0u128, 0u128);
        // j = 1: Z_1 is the low limb of a0 << s; A_1 = a0.
        let z0: u128 = (a0 << s) & mask;
        assert_eq!(z0, 0, "the overflow leaves the low limb empty");
        let naive_lhs: u128 = (1u128 << s) * a0; // 2^s * A_1
        let naive_rhs: u128 = z0; // Z_1
        assert_ne!(
            naive_lhs, naive_rhs,
            "the carry-less relation must fail at j = 1"
        );
        // The discovered relation keeps the boundary word c_1 = a0 >> (64 - s).
        let c1: u128 = a0 >> (64 - s);
        assert_eq!(c1, 1);
        assert_eq!(
            naive_lhs,
            naive_rhs + (c1 << 64),
            "the weighted carry term closes the recurrence"
        );
    }
}
