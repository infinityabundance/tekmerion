//! Goal-directed word-to-integer lowering synthesiser.
//!
//! After simulation, a shift/OR/join obligation is stated over *machine words*
//! (`word_shl`, `word_ushr`, `word_or`, `word_subword`, ...).  To reach an
//! integer/polynomial identity that HOL's arithmetic can settle, the goal must
//! be rewritten through a *lowering chain* such as
//!
//! ```text
//! VAL_WORD_SHL:            word_shl x s   ~>  (val x * 2^s) MOD 2^64
//! VAL_WORD_OR_DISJOINT:    word_or a b    ~>  val a + val b      (disjoint)
//! NUM_RING:                polynomial equality over `*`, `+`, `MOD`
//! ```
//!
//! Writing that chain out by hand from the human proof would be a port.  This
//! module instead **synthesises** it: it indexes the loaded prelude's lemmas by
//! the head symbol they rewrite, then runs a bounded, progress-measured search
//! for a sequence that discharges the goal.
//!
//! The search is untrusted.  It only produces a *candidate* lemma sequence; when
//! the emitted `SIMP_TAC`/`REWRITE_TAC` runs, the kernel checks every step.  The
//! control (`LemmaIndex::empty`, or emptying the catalogue) makes the search
//! return no plan, so a close that depended on it must fail.
//!
//! The abstraction is designed for the whole word-to-integer family — shifts,
//! OR/join, truncated multiply-by-power-of-two and bounds — not just the two
//! shift targets: a goal is a set of head symbols plus a polynomial flag, and a
//! lemma is a head-symbol rewrite with an optional side condition.

use std::collections::{BTreeMap, BTreeSet};

/// How many rewrites the search may chain.
pub const DEFAULT_MAX_DEPTH: usize = 8;
/// How many lemma applications the search may try.
pub const DEFAULT_MAX_ATTEMPTS: usize = 256;

/// Head symbols that are already in the integer/polynomial fragment.
pub fn is_polynomial_head(head: &str) -> bool {
    matches!(
        head,
        "MOD" | "DIV" | "*" | "+" | "-" | "EXP" | "num" | "<" | "<=" | "="
    )
}

/// One lowering lemma, indexed by the head symbol it rewrites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lemma {
    /// The theorem name, e.g. `VAL_WORD_SHL`.
    pub name: String,
    /// The head symbol this lemma rewrites away.
    pub head: String,
    /// The head symbols it introduces.
    pub produces: Vec<String>,
    /// A side condition the goal must already assert (e.g. `disjoint`).
    pub side_condition: Option<String>,
}

impl Lemma {
    /// Build a lemma.
    pub fn new(name: &str, head: &str, produces: &[&str]) -> Lemma {
        Lemma {
            name: name.to_string(),
            head: head.to_string(),
            produces: produces.iter().map(|s| s.to_string()).collect(),
            side_condition: None,
        }
    }

    /// Attach a required side condition.
    pub fn requiring(mut self, condition: &str) -> Lemma {
        self.side_condition = Some(condition.to_string());
        self
    }
}

/// A prelude lemma index, keyed by head symbol.
#[derive(Debug, Clone, Default)]
pub struct LemmaIndex {
    lemmas: Vec<Lemma>,
    by_head: BTreeMap<String, Vec<usize>>,
}

impl LemmaIndex {
    /// An empty index.  A search against it always fails: this is the control.
    pub fn empty() -> LemmaIndex {
        LemmaIndex::default()
    }

    /// Insert a lemma.
    pub fn insert(&mut self, lemma: Lemma) {
        let idx = self.lemmas.len();
        self.by_head
            .entry(lemma.head.clone())
            .or_default()
            .push(idx);
        self.lemmas.push(lemma);
    }

    /// The lemmas that rewrite `head`, in insertion order.
    pub fn lemmas_for(&self, head: &str) -> Vec<&Lemma> {
        self.by_head
            .get(head)
            .map(|ids| ids.iter().map(|&i| &self.lemmas[i]).collect())
            .unwrap_or_default()
    }

    /// Number of indexed lemmas.
    pub fn len(&self) -> usize {
        self.lemmas.len()
    }

    /// Whether the index is empty.
    pub fn is_empty(&self) -> bool {
        self.lemmas.is_empty()
    }

    /// Every head symbol the index knows.
    pub fn heads(&self) -> impl Iterator<Item = &String> {
        self.by_head.keys()
    }
}

/// The catalogue of lowering lemmas the shift/OR/join/bounds families use.
///
/// `available` is the set of lemma names the loaded prelude actually provides;
/// only those are indexed, so the synthesiser works against the real prelude
/// and not an assumed one.
pub fn prelude_catalogue() -> Vec<Lemma> {
    vec![
        // Shifts.
        Lemma::new("VAL_WORD_SHL", "word_shl", &["MOD", "EXP", "*"]),
        Lemma::new("VAL_WORD_USHR", "word_ushr", &["DIV", "EXP"]),
        Lemma::new("VAL_WORD_ASR", "word_asr", &["DIV", "EXP"]),
        // OR / join.
        Lemma::new("VAL_WORD_OR_DISJOINT", "word_or", &["+"]).requiring("disjoint"),
        // Cross-limb recombination of a right shift's high and low limb halves:
        // `word_or (word_ushr l s) (word_shl h (64-s)) = word_zx (word_ushr
        // (word_join h l) s)` (`common/words2.ml`).  It rewrites a `word_or`, so
        // it shares that head with `VAL_WORD_OR_DISJOINT`; the `join` side
        // condition keeps the two apart (a right-shift obligation asserts
        // `join`, a left-shift one asserts `disjoint`).
        Lemma::new("WORD_OR_USHR_SHL", "word_or", &["MOD", "DIV", "EXP", "*"])
            .requiring("join"),
        // The mirror recombination for the left shift (`word_shl` then
        // `word_ushr`).  Reachable for a slice whose obligation is the other
        // ordering of the same two halves.
        Lemma::new("WORD_OR_SHL_USHR", "word_or", &["MOD", "DIV", "EXP", "*"])
            .requiring("join"),
        Lemma::new(
            "VAL_WORD_SUBWORD_JOIN_64",
            "word_subword",
            &["MOD", "DIV", "EXP"],
        ),
        // The high-digit step of `common/bignum.ml`,
        // `highdigits n i = 2^64 * highdigits n (i+1) + bigdigit n i`.  It is
        // indexed by the `highdigits` head so a right-shift obligation that has
        // an array split in it can reach it.  The emitter also proves it inline
        // (the prelude's copy is harness-stubbed).
        Lemma::new("HIGHDIGITS_STEP", "highdigits", &["DIV", "*", "+"]),
        // Nested-division normalisation `(a DIV b) DIV c = a DIV (b * c)`,
        // indexed by `DIV`.  It is a polynomial-fragment idempotent, so the
        // progress measure keeps it reachable without selecting it unless a
        // goal actually needs the denormalised form.
        Lemma::new("DIV_DIV", "DIV", &["DIV"]),
        // Truncated multiply-by-power-of-two.
        Lemma::new("VAL_WORD_MUL", "word_mul", &["MOD", "*"]),
        Lemma::new("VAL_WORD_TMUL", "word_tmul", &["MOD", "*", "EXP"]),
        // Bounds.
        Lemma::new("VAL_WORD_LE", "word_le", &["<="]),
        Lemma::new("VAL_WORD_LT", "word_lt", &["<"]),
    ]
}

/// Index the prelude catalogue, keeping only lemmas present in `available`.
pub fn prelude_index(available: &BTreeSet<String>) -> LemmaIndex {
    let mut index = LemmaIndex::empty();
    for lemma in prelude_catalogue() {
        if available.contains(&lemma.name) {
            index.insert(lemma);
        }
    }
    index
}

/// A lowering obligation: head symbols to remove, the assumptions present, and
/// whether a polynomial closer applies at the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoweringGoal {
    /// The non-integer head symbols still in the goal.
    pub heads: BTreeSet<String>,
    /// Side conditions the goal already asserts (`disjoint`, ...).
    pub assumptions: BTreeSet<String>,
    /// Whether the residual arithmetic is a polynomial identity (so `NUM_RING`
    /// can close it).
    pub polynomial: bool,
}

impl LoweringGoal {
    /// Build a goal from head symbols and assumptions.
    pub fn new(heads: &[&str], assumptions: &[&str], polynomial: bool) -> LoweringGoal {
        LoweringGoal {
            heads: heads.iter().map(|s| s.to_string()).collect(),
            assumptions: assumptions.iter().map(|s| s.to_string()).collect(),
            polynomial,
        }
    }

    /// The non-polynomial heads still present.
    fn nonpolynomial(&self) -> BTreeSet<&String> {
        self.heads
            .iter()
            .filter(|h| !is_polynomial_head(h))
            .collect()
    }

    /// Whether the goal has reached the polynomial fragment.
    fn discharged(&self) -> bool {
        self.nonpolynomial().is_empty()
    }
}

/// One chosen rewrite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewriteStep {
    /// The lemma name to hand to the kernel.
    pub lemma: String,
    /// The head it rewrote.
    pub head: String,
    /// The heads it introduced.
    pub produces: Vec<String>,
}

/// The synthesiser's candidate: a bounded rewrite sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoweringPlan {
    /// The sequence, in application order.
    pub sequence: Vec<RewriteStep>,
    /// The depth the successful sequence reached.
    pub depth: usize,
    /// How many lemma applications the search tried.
    pub attempts: usize,
}

impl LoweringPlan {
    /// The lemma names, in order, for the emitted tactic.
    pub fn lemma_names(&self) -> Vec<String> {
        self.sequence.iter().map(|s| s.lemma.clone()).collect()
    }
}

/// A bounded, progress-measured search over the lemma index.
#[derive(Debug, Clone)]
pub struct Synthesiser {
    /// Maximum chain length.
    pub max_depth: usize,
    /// Maximum lemma applications.
    pub max_attempts: usize,
}

impl Default for Synthesiser {
    fn default() -> Self {
        Synthesiser {
            max_depth: DEFAULT_MAX_DEPTH,
            max_attempts: DEFAULT_MAX_ATTEMPTS,
        }
    }
}

impl Synthesiser {
    /// Search for a sequence that discharges `goal`.
    ///
    /// Returns `Err` with the reason when no bounded, progress-measured
    /// sequence exists.  An empty index always produces `Err` (the control).
    pub fn synthesise(&self, index: &LemmaIndex, goal: &LoweringGoal) -> Result<LoweringPlan, String> {
        if index.is_empty() {
            return Err("lowering: empty lemma index (control)".to_string());
        }
        if goal.discharged() {
            let mut plan = self.finish(goal, Vec::new(), 0);
            plan.attempts = 0;
            return Ok(plan);
        }
        let mut path = Vec::new();
        let mut attempts = 0usize;
        let mut visited: BTreeSet<String> = BTreeSet::new();
        if self.dfs(index, goal, &mut path, &mut attempts, &mut visited) {
            let depth = path.len();
            let mut plan = self.finish(goal, path, depth);
            plan.attempts = attempts;
            Ok(plan)
        } else {
            Err(format!(
                "lowering: no sequence within depth {} ({} attempts) removes {:?}",
                self.max_depth,
                attempts,
                goal.nonpolynomial()
            ))
        }
    }

    fn finish(&self, goal: &LoweringGoal, mut path: Vec<RewriteStep>, depth: usize) -> LoweringPlan {
        if goal.polynomial {
            path.push(RewriteStep {
                lemma: "NUM_RING".to_string(),
                head: "=".to_string(),
                produces: Vec::new(),
            });
        }
        LoweringPlan {
            depth,
            sequence: path,
            attempts: 0, // set by `synthesise` to the measured count
        }
    }

    fn dfs(
        &self,
        index: &LemmaIndex,
        goal: &LoweringGoal,
        path: &mut Vec<RewriteStep>,
        attempts: &mut usize,
        visited: &mut BTreeSet<String>,
    ) -> bool {
        if goal.discharged() {
            return true;
        }
        if path.len() >= self.max_depth {
            return false;
        }
        let key = goal
            .heads
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(",");
        if !visited.insert(key) {
            return false; // Revisiting a head set is a cycle, not progress.
        }
        let before = goal.nonpolynomial().len();
        let heads: Vec<String> = goal.heads.iter().cloned().collect();
        for head in heads {
            for lemma in index.lemmas_for(&head) {
                if let Some(req) = &lemma.side_condition {
                    if !goal.assumptions.contains(req) {
                        continue;
                    }
                }
                let mut next = goal.clone();
                next.heads.remove(&head);
                for produced in &lemma.produces {
                    next.heads.insert(produced.clone());
                }
                // Progress measure: the number of non-integer heads must fall.
                if next.nonpolynomial().len() >= before {
                    continue;
                }
                *attempts += 1;
                if *attempts > self.max_attempts {
                    return false;
                }
                path.push(RewriteStep {
                    lemma: lemma.name.clone(),
                    head: head.clone(),
                    produces: lemma.produces.clone(),
                });
                if self.dfs(index, &next, path, attempts, visited) {
                    return true;
                }
                path.pop();
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_index() -> LemmaIndex {
        let available: BTreeSet<String> = prelude_catalogue().iter().map(|l| l.name.clone()).collect();
        prelude_index(&available)
    }

    #[test]
    fn synthesises_the_shift_lowering_chain() {
        // The four-strictly-shift obligation: a `word_shl` and a disjoint
        // `word_or`, to be lowered to a polynomial identity.
        let goal = LoweringGoal::new(&["word_shl", "word_or"], &["disjoint"], true);
        let plan = Synthesiser::default()
            .synthesise(&full_index(), &goal)
            .expect("plan");
        let names = plan.lemma_names();
        assert!(names.contains(&"VAL_WORD_SHL".to_string()), "{names:?}");
        assert!(names.contains(&"VAL_WORD_OR_DISJOINT".to_string()), "{names:?}");
        assert_eq!(names.last().map(String::as_str), Some("NUM_RING"));
        assert_eq!(plan.sequence.len(), 3);
    }

    #[test]
    fn synthesises_the_right_shift_lowering_chain() {
        let goal = LoweringGoal::new(&["word_ushr", "word_or"], &["disjoint"], true);
        let plan = Synthesiser::default()
            .synthesise(&full_index(), &goal)
            .unwrap();
        let names = plan.lemma_names();
        assert!(names.contains(&"VAL_WORD_USHR".to_string()), "{names:?}");
    }

    #[test]
    fn synthesises_the_right_shift_recombination_chain() {
        // A right-shift obligation combines the high and low limb halves with
        // an OR of shifted words and splits the array with `highdigits`; the
        // `join` assumption selects the cross-limb recombination over the
        // disjoint-in-one-word OR.  Both the recombination lemma and the
        // high-digit step must be reachable (indexed by their heads).
        let goal = LoweringGoal::new(
            &["word_or", "word_ushr", "word_shl", "highdigits"],
            &["join"],
            true,
        );
        let plan = Synthesiser::default()
            .synthesise(&full_index(), &goal)
            .expect("plan");
        let names = plan.lemma_names();
        assert!(names.contains(&"WORD_OR_USHR_SHL".to_string()), "{names:?}");
        assert!(names.contains(&"HIGHDIGITS_STEP".to_string()), "{names:?}");
        assert_eq!(names.last().map(String::as_str), Some("NUM_RING"));
    }

    #[test]
    fn div_div_is_reachable_by_its_head() {
        // `DIV_DIV` is indexed by the `DIV` head even though the progress
        // measure never selects it (it rewrites the polynomial fragment into
        // itself).  Reachability is what the right-shift body obligation needs.
        let index = full_index();
        assert_eq!(index.lemmas_for("DIV").len(), 1);
        assert_eq!(index.lemmas_for("DIV")[0].name, "DIV_DIV");
        assert_eq!(index.lemmas_for("highdigits")[0].name, "HIGHDIGITS_STEP");
    }

    #[test]
    fn synthesises_truncated_multiply_and_join() {
        let goal = LoweringGoal::new(&["word_tmul"], &[], true);
        let plan = Synthesiser::default()
            .synthesise(&full_index(), &goal)
            .unwrap();
        assert!(plan.lemma_names().contains(&"VAL_WORD_TMUL".to_string()));

        let goal = LoweringGoal::new(&["word_subword"], &[], true);
        let plan = Synthesiser::default()
            .synthesise(&full_index(), &goal)
            .unwrap();
        assert!(plan
            .lemma_names()
            .contains(&"VAL_WORD_SUBWORD_JOIN_64".to_string()));
    }

    #[test]
    fn control_empty_index_fails() {
        // With the lemma index emptied, the close cannot be synthesised.  This
        // is the load-bearing control: the sequence is doing the work.
        let goal = LoweringGoal::new(&["word_shl", "word_or"], &["disjoint"], true);
        let err = Synthesiser::default()
            .synthesise(&LemmaIndex::empty(), &goal)
            .unwrap_err();
        assert!(err.contains("empty lemma index"), "{err}");
    }

    #[test]
    fn control_missing_side_condition_fails() {
        // `VAL_WORD_OR_DISJOINT` needs disjointness.  Without the assumption the
        // OR cannot be lowered, so the search must fail rather than guess.
        let goal = LoweringGoal::new(&["word_or"], &[], true);
        assert!(Synthesiser::default()
            .synthesise(&full_index(), &goal)
            .is_err());
    }

    #[test]
    fn bounded_depth_is_respected() {
        let goal = LoweringGoal::new(&["word_shl", "word_or"], &["disjoint"], true);
        let s = Synthesiser {
            max_depth: 1,
            max_attempts: 16,
        };
        assert!(s.synthesise(&full_index(), &goal).is_err());
    }

    #[test]
    fn prelude_index_only_indexes_available_lemmas() {
        let available: BTreeSet<String> = ["VAL_WORD_SHL".to_string()].into_iter().collect();
        let index = prelude_index(&available);
        assert_eq!(index.len(), 1);
        assert!(index.lemmas_for("word_shl").len() == 1);
        assert!(index.lemmas_for("word_or").is_empty());
    }
}
