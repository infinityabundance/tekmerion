//! Typed construction operators for the role-bound `cmadd` answer assembly.
//!
//! T11.108.3 / T11.104.16 (XCII.689): `cmadd_assembled_answer_from_repo` in
//! `cmadd.rs` previously built the whole judged answer from one
//! routine-specific hand-authored block of format text: the role-bound
//! register-list declarations, the span-128/other-span lemma splice, the
//! `bridge_notes_enabled` binding, the `try ... with` exception handler and the
//! outer parentheses.  Those pieces are construction operators, not proof
//! text, so this module gives each a typed operator and composes them through
//! [`StructuredAnswer`].
//!
//! The operators fail closed: an empty or malformed role identifier, an empty
//! library/tactic, an unexpanded `@@CMADD_*` placeholder, a span-specific
//! phrase that does not name its lemma, or a tactic that does not match the
//! selected span bound lemma is a typed `Err`, never a partial answer.  No
//! operator keys on a routine name, task id or numeric modulus: the committed
//! library lemma's encoded span is the named constant
//! [`COMMITTED_LIBRARY_SPAN`], and every other input comes from typed roles or
//! decoded parameters.

use super::cmadd::CmaddRoles;

/// The span that the committed `CMADD_NO_BOUND` library lemma hard-codes.
///
/// A decoded span equal to this value keeps the committed lemma and emits no
/// extra phrase; any other span gets a proved span-specific lemma in scope of
/// the tactic.
pub const COMMITTED_LIBRARY_SPAN: usize = 128;

/// Fail closed unless `value` is a canonical HOL identifier.
fn validate_identifier(kind: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("the {kind} is empty"));
    }
    if value.as_bytes()[0].is_ascii_digit()
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'\''))
    {
        return Err(format!(
            "the {kind} is not a canonical HOL identifier: {value:?}"
        ));
    }
    Ok(())
}

/// The role-bound register lists spliced after the helper library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleBoundRegisterLists {
    pub z: String,
    pub p: String,
    pub n: String,
}

impl RoleBoundRegisterLists {
    /// Construct the register-list operator from statement roles.
    pub fn from_roles(roles: &CmaddRoles) -> Self {
        Self {
            z: roles.z.clone(),
            p: roles.p.clone(),
            n: roles.n.clone(),
        }
    }

    /// Construct the register-list operator from raw role names.
    pub fn new(z: impl Into<String>, p: impl Into<String>, n: impl Into<String>) -> Self {
        Self {
            z: z.into(),
            p: p.into(),
            n: n.into(),
        }
    }

    /// Fail closed on an empty or malformed role.
    pub fn validate(&self) -> Result<(), String> {
        validate_identifier("register-list z role", &self.z)?;
        validate_identifier("register-list p role", &self.p)?;
        validate_identifier("register-list n role", &self.n)
    }

    /// Render the three `let CMADD_R*_REGS = ... in` declarations.
    pub fn render(&self) -> Result<String, String> {
        self.validate()?;
        Ok(format!(
            "let CMADD_R0_REGS = CMADD_REGS @ [`(memory :> bytes (word {z},8 * {p}))`] in\n\
             let CMADD_R1_REGS = CMADD_REGS @\n  \
               [`(memory :> bytes (word {z},8 * ({n} + 1)))`;\n   \
                `(memory :> bytes64 (word_add (word {z}) (word (8 * {n}))))`] in\n\
             let CMADD_R2_REGS = CMADD_REGS @\n  \
               [`(memory :> bytes (word {z},8 * {p}))`;\n   \
                `(memory :> bytes64 (word_add (word {z}) (word (8 * {n}))))`] in\n",
            z = self.z,
            p = self.p,
            n = self.n
        ))
    }
}

/// The span-selected nonoverlapping bound lemma operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpanBoundOperator {
    /// The committed library lemma `CMADD_NO_BOUND` (span
    /// [`COMMITTED_LIBRARY_SPAN`]); it emits no extra phrase.
    Committed,
    /// A proved span-specific lemma `CMADD_NO_BOUND_SPAN` for a decoded span
    /// other than [`COMMITTED_LIBRARY_SPAN`].
    SpanSpecific { span: usize, phrase: String },
}

impl SpanBoundOperator {
    pub const COMMITTED_LEMMA: &'static str = "CMADD_NO_BOUND";
    pub const SPAN_SPECIFIC_LEMMA: &'static str = "CMADD_NO_BOUND_SPAN";

    /// The committed lemma operator for the decoded span.
    pub fn committed() -> Self {
        SpanBoundOperator::Committed
    }

    /// Select the committed lemma for [`COMMITTED_LIBRARY_SPAN`] and otherwise
    /// generate and validate a span-specific lemma phrase.
    pub fn select(
        span: usize,
        span_specific_phrase: impl FnOnce(usize) -> Result<String, String>,
    ) -> Result<Self, String> {
        if span == 0 {
            return Err("the span bound operator requires a non-zero span".to_string());
        }
        if span == COMMITTED_LIBRARY_SPAN {
            Ok(Self::committed())
        } else {
            Self::span_specific(span, span_specific_phrase(span)?)
        }
    }

    /// Validate and construct a span-specific lemma operator.
    pub fn span_specific(span: usize, phrase: impl Into<String>) -> Result<Self, String> {
        if span == 0 {
            return Err("the span bound operator requires a non-zero span".to_string());
        }
        if span == COMMITTED_LIBRARY_SPAN {
            return Err(format!(
                "the committed library lemma already fixes span {COMMITTED_LIBRARY_SPAN}; a span-specific lemma is not used"
            ));
        }
        let phrase = phrase.into();
        if phrase.trim().is_empty() {
            return Err(format!("the span-{span} bound lemma phrase is empty"));
        }
        if phrase.contains("@@CMADD_") {
            return Err(format!(
                "the span-{span} bound lemma phrase still contains an unexpanded placeholder"
            ));
        }
        if !phrase.contains(Self::SPAN_SPECIFIC_LEMMA) {
            return Err(format!(
                "the span-{span} bound lemma phrase does not name {span_specific_lemma}",
                span_specific_lemma = Self::SPAN_SPECIFIC_LEMMA
            ));
        }
        Ok(SpanBoundOperator::SpanSpecific { span, phrase })
    }

    /// The bound lemma name the tactic must call.
    pub fn lemma_name(&self) -> &'static str {
        match self {
            SpanBoundOperator::Committed => Self::COMMITTED_LEMMA,
            SpanBoundOperator::SpanSpecific { .. } => Self::SPAN_SPECIFIC_LEMMA,
        }
    }

    /// The extra phrase emitted before the register lists (empty for the
    /// committed lemma).
    pub fn phrase(&self) -> &str {
        match self {
            SpanBoundOperator::Committed => "",
            SpanBoundOperator::SpanSpecific { phrase, .. } => phrase,
        }
    }

    /// The span this operator describes.
    pub fn span(&self) -> usize {
        match self {
            SpanBoundOperator::Committed => COMMITTED_LIBRARY_SPAN,
            SpanBoundOperator::SpanSpecific { span, .. } => *span,
        }
    }

    /// Fail closed unless the tactic calls exactly this operator's bound lemma.
    pub fn validate_tactic(&self, tactic: &str) -> Result<(), String> {
        let (required, forbidden) = match self {
            SpanBoundOperator::Committed => (
                format!("{})", Self::COMMITTED_LEMMA),
                Self::SPAN_SPECIFIC_LEMMA.to_string(),
            ),
            SpanBoundOperator::SpanSpecific { .. } => (
                format!("{})", Self::SPAN_SPECIFIC_LEMMA),
                format!("{})", Self::COMMITTED_LEMMA),
            ),
        };
        if !tactic.contains(&required) || tactic.contains(&forbidden) {
            return Err(format!(
                "the cmadd tactic does not match the span-{} bound lemma",
                self.span()
            ));
        }
        Ok(())
    }
}

/// The `let <name> = ref <initial> in` binding that disables bridge notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeBinding {
    pub name: String,
    pub initial: String,
}

impl BridgeBinding {
    /// The `bridge_notes_enabled` binding the verified answer carries.
    pub fn notes_disabled() -> Self {
        Self {
            name: "bridge_notes_enabled".to_string(),
            initial: "ref false".to_string(),
        }
    }

    /// Fail closed on an empty binding or a malformed initialiser.
    pub fn validate(&self) -> Result<(), String> {
        validate_identifier("bridge binding name", &self.name)?;
        if self.initial.trim().is_empty() || self.initial.contains('\n') {
            return Err("the bridge binding initialiser is empty or multiline".to_string());
        }
        Ok(())
    }

    /// Render the binding.
    pub fn render(&self) -> Result<String, String> {
        self.validate()?;
        Ok(format!("let {} = {}\nin\n", self.name, self.initial))
    }
}

/// The `try ... with` exception handler that wraps the expanded tactic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExceptionHandler {
    pub label: String,
}

impl ExceptionHandler {
    /// The `ANSWER_EXCEPTION` handler the verified answer carries.
    pub fn answer_exception() -> Self {
        Self {
            label: "ANSWER_EXCEPTION".to_string(),
        }
    }

    /// Fail closed on a malformed diagnostic label.
    pub fn validate(&self) -> Result<(), String> {
        if self.label.is_empty()
            || self.label.contains('"')
            || self.label.chars().any(char::is_control)
        {
            return Err(format!(
                "the exception handler label is empty or unsafe: {:?}",
                self.label
            ));
        }
        Ok(())
    }

    /// Wrap the expanded tactic in the handler, failing closed on an empty
    /// tactic or an unexpanded placeholder.
    pub fn wrap(&self, tactic: &str) -> Result<String, String> {
        self.validate()?;
        if tactic.trim().is_empty() {
            return Err("the cmadd tactic is empty".to_string());
        }
        if tactic.contains("@@CMADD_") {
            return Err("the cmadd tactic still contains an unexpanded placeholder".to_string());
        }
        Ok(format!(
            "(fun g ->\n  try\n    ({tactic}) g\n  with e ->\n    \
             Printf.printf \"{label}: %s\\n%!\" (Printexc.to_string e);\n    \
             raise e)\n",
            label = self.label,
            tactic = tactic
        ))
    }
}

/// The complete structured answer composed from the typed operators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuredAnswer {
    pub library: String,
    pub helper_library: String,
    pub span_bound: SpanBoundOperator,
    pub register_lists: RoleBoundRegisterLists,
    pub bridge_binding: BridgeBinding,
    pub tactic: String,
    pub exception_handler: ExceptionHandler,
}

impl StructuredAnswer {
    /// Construct the answer from its typed parts.
    pub fn new(
        library: impl Into<String>,
        helper_library: impl Into<String>,
        span_bound: SpanBoundOperator,
        register_lists: RoleBoundRegisterLists,
        tactic: impl Into<String>,
    ) -> Self {
        Self {
            library: library.into(),
            helper_library: helper_library.into(),
            span_bound,
            register_lists,
            bridge_binding: BridgeBinding::notes_disabled(),
            tactic: tactic.into(),
            exception_handler: ExceptionHandler::answer_exception(),
        }
    }

    /// Fail closed before any bytes are composed.
    pub fn validate(&self) -> Result<(), String> {
        if self.library.trim().is_empty() {
            return Err("the outer cmadd library is empty".to_string());
        }
        if self.helper_library.trim().is_empty() {
            return Err("the cmadd helper library is empty".to_string());
        }
        if self.tactic.trim().is_empty() {
            return Err("the cmadd tactic is empty".to_string());
        }
        if self.tactic.contains("@@CMADD_") {
            return Err("the cmadd tactic still contains an unexpanded placeholder".to_string());
        }
        self.span_bound.validate_tactic(&self.tactic)?;
        self.register_lists.validate()?;
        self.bridge_binding.validate()?;
        self.exception_handler.validate()
    }

    /// Render the complete judged answer.
    pub fn render(&self) -> Result<String, String> {
        self.validate()?;
        let registers = self.register_lists.render()?;
        let bridge = self.bridge_binding.render()?;
        let wrapped = self.exception_handler.wrap(&self.tactic)?;
        let mut out = String::new();
        out.push_str("(\n");
        out.push_str(&self.library);
        out.push_str("(\n\n");
        out.push_str(&self.helper_library);
        out.push_str(self.span_bound.phrase());
        out.push_str(&registers);
        out.push_str(&bridge);
        out.push_str(&wrapped);
        out.push_str(")\n\n)\n");
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roles() -> CmaddRoles {
        CmaddRoles {
            p: "p".to_string(),
            z: "z".to_string(),
            c: "c".to_string(),
            n: "n".to_string(),
            x: "x".to_string(),
            d: "d".to_string(),
            a: "a".to_string(),
        }
    }

    #[test]
    fn register_lists_render_from_typed_roles() {
        let lists = RoleBoundRegisterLists::from_roles(&roles());
        let text = lists.render().expect("canonical roles render");
        assert_eq!(
            text,
            "let CMADD_R0_REGS = CMADD_REGS @ [`(memory :> bytes (word z,8 * p))`] in\n\
             let CMADD_R1_REGS = CMADD_REGS @\n  \
               [`(memory :> bytes (word z,8 * (n + 1)))`;\n   \
                `(memory :> bytes64 (word_add (word z) (word (8 * n))))`] in\n\
             let CMADD_R2_REGS = CMADD_REGS @\n  \
               [`(memory :> bytes (word z,8 * p))`;\n   \
                `(memory :> bytes64 (word_add (word z) (word (8 * n))))`] in\n"
        );
        let empty = RoleBoundRegisterLists::new("z", "", "n");
        assert!(empty.render().unwrap_err().contains("empty"));
        let malformed = RoleBoundRegisterLists::new("z", "p;", "n");
        assert!(malformed
            .render()
            .unwrap_err()
            .contains("canonical HOL identifier"));
    }

    #[test]
    fn span_operator_selects_committed_and_span_specific_with_refusal() {
        let committed = SpanBoundOperator::select(COMMITTED_LIBRARY_SPAN, |_| {
            panic!("the committed span must not generate a span-specific phrase")
        })
        .expect("the committed span selects the committed lemma");
        assert_eq!(committed.lemma_name(), "CMADD_NO_BOUND");
        assert_eq!(committed.phrase(), "");
        assert!(committed
            .validate_tactic("... CMADD_NO_BOUND) THEN ...")
            .is_ok());
        assert!(committed
            .validate_tactic("... CMADD_NO_BOUND_SPAN) THEN ...")
            .unwrap_err()
            .contains("does not match"));
        assert!(committed
            .validate_tactic("... CMADD_NO_BOUND, CMADD_NO_BOUND_SPAN ...")
            .unwrap_err()
            .contains("does not match"));

        let specific = SpanBoundOperator::select(127, |span| {
            Ok(format!(
                "let CMADD_NO_BOUND_SPAN = prove (span {span}) in\n"
            ))
        })
        .expect("a non-committed span selects a span-specific lemma");
        assert_eq!(specific.lemma_name(), "CMADD_NO_BOUND_SPAN");
        assert!(specific
            .phrase()
            .contains("let CMADD_NO_BOUND_SPAN = prove"));
        assert!(specific
            .validate_tactic("... CMADD_NO_BOUND_SPAN) THEN ...")
            .is_ok());
        assert!(specific
            .validate_tactic("... CMADD_NO_BOUND) THEN ...")
            .unwrap_err()
            .contains("span-127"));
        assert!(
            SpanBoundOperator::span_specific(127, "let OTHER = prove (`T`, ALL_TAC) in")
                .unwrap_err()
                .contains("does not name CMADD_NO_BOUND_SPAN")
        );
        assert!(
            SpanBoundOperator::span_specific(127, "let CMADD_NO_BOUND_SPAN = @@CMADD_X@@ in")
                .unwrap_err()
                .contains("unexpanded placeholder")
        );
        assert!(
            SpanBoundOperator::span_specific(COMMITTED_LIBRARY_SPAN, "CMADD_NO_BOUND_SPAN")
                .unwrap_err()
                .contains("already fixes span")
        );
        assert!(SpanBoundOperator::select(0, |_| Ok(String::new()))
            .unwrap_err()
            .contains("non-zero"));
    }

    #[test]
    fn answer_composition_is_structured_and_fails_closed() {
        let registers = RoleBoundRegisterLists::from_roles(&roles());
        let mut answer = StructuredAnswer::new(
            "let LIB = 1 in\n",
            "let HELPER = 2 in\n",
            SpanBoundOperator::committed(),
            registers.clone(),
            "TACTIC CMADD_NO_BOUND)",
        );
        let rendered = answer.render().expect("the structured answer renders");
        assert_eq!(
            rendered,
            format!(
                "(\nlet LIB = 1 in\n(\n\nlet HELPER = 2 in\n{}\
                 let bridge_notes_enabled = ref false\nin\n\
                 (fun g ->\n  try\n    (TACTIC CMADD_NO_BOUND)) g\n  with e ->\n    \
                 Printf.printf \"ANSWER_EXCEPTION: %s\\n%!\" (Printexc.to_string e);\n    \
                 raise e)\n)\n\n)\n",
                registers.render().unwrap()
            )
        );

        answer.tactic = "TACTIC @@CMADD_LEFT@@ CMADD_NO_BOUND)".to_string();
        assert!(answer
            .render()
            .unwrap_err()
            .contains("unexpanded placeholder"));

        answer.tactic = "TACTIC CMADD_NO_BOUND_SPAN)".to_string();
        assert!(answer.render().unwrap_err().contains("does not match"));

        let mut span_specific = StructuredAnswer::new(
            "let LIB = 1 in\n",
            "let HELPER = 2 in\n",
            SpanBoundOperator::span_specific(
                127,
                "let CMADD_NO_BOUND_SPAN = prove (`T`, ALL_TAC) in\n",
            )
            .unwrap(),
            registers,
            "TACTIC CMADD_NO_BOUND_SPAN)",
        );
        assert!(span_specific.render().is_ok());
        span_specific.helper_library = String::new();
        assert!(span_specific
            .render()
            .unwrap_err()
            .contains("helper library is empty"));
    }

    #[test]
    fn exception_handler_and_bridge_refuse_unsafe_inputs() {
        let handler = ExceptionHandler::answer_exception();
        let wrapped = handler.wrap("TACTIC").expect("a safe handler wraps");
        assert!(wrapped.starts_with("(fun g ->\n  try\n    (TACTIC) g\n"));
        assert!(wrapped.contains("Printf.printf \"ANSWER_EXCEPTION: %s\\n%!\""));
        assert!(handler.wrap("").unwrap_err().contains("empty"));
        assert!(handler
            .wrap("TACTIC @@CMADD_X@@")
            .unwrap_err()
            .contains("placeholder"));
        let bad = ExceptionHandler {
            label: "BAD\"LABEL".to_string(),
        };
        assert!(bad.wrap("TACTIC").unwrap_err().contains("unsafe"));
        let bridge = BridgeBinding::notes_disabled();
        assert_eq!(
            bridge.render().unwrap(),
            "let bridge_notes_enabled = ref false\nin\n"
        );
    }
}
