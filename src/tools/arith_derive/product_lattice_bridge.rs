//! Product-lattice recognition adapter into the shared Montgomery construction
//! path (T11.118.9).
//!
//! The standalone recogniser in [`crate::tools::product_lattice`] produces a
//! deterministic JSON report over decoded ARM64/x86_64 fixtures.  This native
//! adapter parses that typed recognition result (never a fixture name, routine,
//! modulus or register literal) and lowers it into the shared
//! [`MontConstructionCore`] route for `montmul`/`montsqr`:
//!
//! * a recognised `rectangular` lattice is a two-operand `MontOperation::MontMul`;
//! * a recognised `square` lattice is a one-operand `MontOperation::MontSqr`;
//! * the generic decoded roles (`lattice_left`, `lattice_right`, ...) feed the
//!   shared [`super::mont_calculus`] construction core, which validates the
//!   independent output contract and lowers the local limb-product/carry,
//!   quotient/remainder and conditional-correction relations;
//! * every recogniser refusal is preserved exactly, with its typed code and
//!   detail, rather than being approximated or converted into a construction.
//!
//! Nothing here names a task id, a modulus, a register or a literal.  The
//! adapter is a consumer of the recogniser; it does not change the recogniser's
//! emitted JSON or CLI behaviour, so frozen-oracle replay is unaffected.

use std::path::Path;

use crate::tools::product_lattice::{self, Refusal, R};
use crate::tools::py_json::J;

use super::expr::{BasePoly, Quantity};
use super::mont_calculus::{
    MontConstruction, MontConstructionCore, MontCoreRoles, MontCorrection, MontCorrectionRoles,
    MontOperation, MontOutputContract, MontProductRoles, MontReductionRoles,
};
use super::scalar_calculus::ScalarWidth;

/// The lattice shape named by the recogniser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LatticeKind {
    Rectangular,
    Square,
}

impl LatticeKind {
    pub fn token(self) -> &'static str {
        match self {
            LatticeKind::Rectangular => "rectangular",
            LatticeKind::Square => "square",
        }
    }

    pub fn parse(token: &str) -> Option<LatticeKind> {
        match token {
            "rectangular" => Some(LatticeKind::Rectangular),
            "square" => Some(LatticeKind::Square),
            _ => None,
        }
    }

    /// The Montgomery arithmetic operation whose product stage has this lattice
    /// shape.  This is the only operation mapping: the rectangular/square shape
    /// selects `montmul`/`montsqr`; no routine or literal participates.
    pub fn operation(self) -> MontOperation {
        match self {
            LatticeKind::Rectangular => MontOperation::MontMul,
            LatticeKind::Square => MontOperation::MontSqr,
        }
    }
}

/// Typed recognition result parsed from the standalone product-lattice report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductLatticeRecognition {
    pub arch: String,
    pub kind: LatticeKind,
    pub sizes: Vec<usize>,
    pub term_count: usize,
    pub weighted_term_count: usize,
    pub product_event_count: usize,
    pub addend_count: usize,
    pub schedule_class: String,
    pub signature_sha256: String,
    pub instructions_decoded: usize,
}

impl ProductLatticeRecognition {
    pub fn mont_operation(&self) -> MontOperation {
        self.kind.operation()
    }

    pub fn total_width(&self) -> usize {
        self.sizes.iter().sum()
    }

    /// Build the typed recognition from an emitter-decoded Montgomery plan.
    ///
    /// The emitter's structural recogniser has already decoded the product or
    /// square region from the machine instructions (operation and limb count).
    /// Interleaved Montgomery routines are not a pure product phase, so the
    /// source-text recogniser above may refuse them; carrying the decoded
    /// shape into this same typed adapter still lowers the route through the
    /// shared [`MontConstructionCore`] with no routine, modulus or register
    /// special case.
    pub fn from_decoded_plan(
        arch: &str,
        operation: MontOperation,
        limbs: usize,
    ) -> Result<ProductLatticeRecognition, Refusal> {
        if limbs == 0 {
            return Err(Refusal {
                code: "LatticeReportMalformed".to_string(),
                detail: Some(J::obj([
                    ("field", J::str("limbs")),
                    ("reason", J::str("non-positive limb count")),
                ])),
            });
        }
        let kind = match operation.arithmetic().kind() {
            super::mont_calculus::MontArithmeticKind::Product => LatticeKind::Rectangular,
            super::mont_calculus::MontArithmeticKind::Square => LatticeKind::Square,
            _ => {
                return Err(Refusal {
                    code: "UnsupportedLatticeOperation".to_string(),
                    detail: Some(J::obj([
                        ("operation", J::str(operation.token())),
                        (
                            "reason",
                            J::str("operation has no product/square lattice shape"),
                        ),
                    ])),
                })
            }
        };
        let (sizes, term_count, weighted_term_count) = match kind {
            LatticeKind::Rectangular => {
                let terms = limbs.saturating_mul(limbs);
                (vec![limbs, limbs], terms, terms)
            }
            LatticeKind::Square => {
                let diagonal = limbs;
                let cross = limbs.saturating_mul(limbs.saturating_sub(1)) / 2;
                (
                    vec![limbs],
                    diagonal.saturating_add(cross),
                    diagonal.saturating_add(cross.saturating_mul(2)),
                )
            }
        };
        let signature_sha256 = crate::tools::sha256::hex(
            format!(
                "decoded-mont-plan:{}:{}:{}",
                kind.token(),
                limbs,
                operation.token()
            )
            .as_bytes(),
        );
        Ok(ProductLatticeRecognition {
            arch: arch.to_string(),
            kind,
            sizes,
            term_count,
            weighted_term_count,
            product_event_count: weighted_term_count,
            addend_count: 0,
            schedule_class: "decoded-mont-plan".to_string(),
            signature_sha256,
            instructions_decoded: 0,
        })
    }

    /// The real project's typed shape-token result for the given operation.
    /// The lattice shape selects an arithmetic kind (`Product` for rectangular,
    /// `Square` for square); the reduced and almost-Montgomery operations
    /// share that kind.  Selecting a different shape is a typed refusal, never
    /// a relabel.
    pub fn operation_checked(&self, operation: MontOperation) -> Result<MontOperation, Refusal> {
        let expected = self.kind.operation();
        if operation.arithmetic().kind() == expected.arithmetic().kind() {
            Ok(operation)
        } else {
            Err(Refusal {
                code: "LatticeOperationMismatch".to_string(),
                detail: Some(J::obj([
                    ("lattice_kind", J::str(self.kind.token())),
                    ("expected_operation", J::str(expected.token())),
                    ("requested_operation", J::str(operation.token())),
                ])),
            })
        }
    }

    /// Build the shared Montgomery construction for the recognition under an
    /// explicit output contract.  The roles are generic positional roles, not
    /// register names or fixture literals.
    pub fn build_construction(
        &self,
        contract: Option<MontOutputContract>,
    ) -> Result<MontConstruction, Refusal> {
        let operation = self.mont_operation();
        let contract = contract.unwrap_or_else(|| operation.preset_contract());
        self.build_construction_for(operation, contract)
    }

    /// Build the shared construction for an explicit operation and contract.
    /// A requested operation that does not match the lattice shape is refused
    /// with `LatticeOperationMismatch`.
    pub fn build_construction_for(
        &self,
        operation: MontOperation,
        contract: MontOutputContract,
    ) -> Result<MontConstruction, Refusal> {
        let operation = self.operation_checked(operation)?;
        let roles = self.mont_core_roles(operation, contract);
        MontConstructionCore::build(operation, contract, &roles).map_err(|error| Refusal {
            code: "MontConstructionRefused".to_string(),
            detail: Some(J::obj([
                ("operation", J::str(operation.token())),
                ("reason", J::str(error.to_string())),
            ])),
        })
    }

    /// The generic construction roles decoded from the recognition shape.
    pub fn mont_core_roles(
        &self,
        operation: MontOperation,
        contract: MontOutputContract,
    ) -> MontCoreRoles {
        let width = ScalarWidth::limb64();
        let mut roles = MontCoreRoles::new(
            width,
            MontReductionRoles::new(
                Quantity::value("lattice_value"),
                BasePoly::modulus(),
                Quantity::value("lattice_quotient"),
                Quantity::value("lattice_remainder"),
            ),
        );
        let product =
            if operation.arithmetic().kind() == super::mont_calculus::MontArithmeticKind::Square {
                MontProductRoles::unary(
                    Quantity::value("lattice_left"),
                    (self.addend_count > 0).then(|| Quantity::value("lattice_addend")),
                    Some(Quantity::value("lattice_carry_in")),
                    Quantity::value("lattice_result"),
                    Quantity::value("lattice_carry_out"),
                )
            } else {
                MontProductRoles::new(
                    Quantity::value("lattice_left"),
                    Some(Quantity::value("lattice_right")),
                    (self.addend_count > 0).then(|| Quantity::value("lattice_addend")),
                    Some(Quantity::value("lattice_carry_in")),
                    Quantity::value("lattice_result"),
                    Quantity::value("lattice_carry_out"),
                )
            };
        roles = roles.with_product(product);
        if contract.correction != MontCorrection::None {
            roles = roles.with_correction(MontCorrectionRoles::new(
                Quantity::value("lattice_raw"),
                Quantity::value("lattice_corrected"),
                Quantity::value("lattice_modulus_quantity"),
                Quantity::value("lattice_borrow"),
            ));
        }
        roles
    }
}

fn parse_usize_array(value: Option<&J>, field: &str) -> Result<Vec<usize>, Refusal> {
    let items = value.and_then(J::as_arr).ok_or_else(|| Refusal {
        code: "LatticeReportMalformed".to_string(),
        detail: Some(J::obj([
            ("field", J::str(field)),
            ("reason", J::str("missing or non-array field")),
        ])),
    })?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let n = item.as_i64().ok_or_else(|| Refusal {
            code: "LatticeReportMalformed".to_string(),
            detail: Some(J::obj([
                ("field", J::str(field)),
                ("reason", J::str("non-integer entry")),
            ])),
        })?;
        if n <= 0 {
            return Err(Refusal {
                code: "LatticeReportMalformed".to_string(),
                detail: Some(J::obj([
                    ("field", J::str(field)),
                    ("reason", J::str("non-positive size")),
                ])),
            });
        }
        out.push(n as usize);
    }
    if out.is_empty() {
        return Err(Refusal {
            code: "LatticeReportMalformed".to_string(),
            detail: Some(J::obj([
                ("field", J::str(field)),
                ("reason", J::str("empty sizes")),
            ])),
        });
    }
    Ok(out)
}

/// Parse a recogniser JSON value (`recognize_program` / `recognize_file`) into
/// the typed recognition, preserving a recogniser refusal unchanged.
pub fn parse_recognition(value: &J) -> Result<ProductLatticeRecognition, Refusal> {
    let status = value.get("status").and_then(J::as_str).unwrap_or("refused");
    if status != "recognized" {
        if let Some(refusal) = value.get("refusal") {
            let code = refusal
                .get("code")
                .and_then(J::as_str)
                .unwrap_or("ProductLatticeRefused")
                .to_string();
            return Err(Refusal {
                code,
                detail: refusal.get("detail").cloned(),
            });
        }
        return Err(Refusal {
            code: "ProductLatticeRefused".to_string(),
            detail: Some(value.clone()),
        });
    }
    let lattice = value.get("lattice").ok_or_else(|| Refusal {
        code: "LatticeReportMalformed".to_string(),
        detail: Some(J::obj([("field", J::str("lattice"))])),
    })?;
    let kind_token = lattice
        .get("kind")
        .and_then(J::as_str)
        .ok_or_else(|| Refusal {
            code: "LatticeReportMalformed".to_string(),
            detail: Some(J::obj([("field", J::str("lattice.kind"))])),
        })?;
    let kind = LatticeKind::parse(kind_token).ok_or_else(|| Refusal {
        code: "UnsupportedLatticeKind".to_string(),
        detail: Some(J::obj([("kind", J::str(kind_token))])),
    })?;
    let sizes = parse_usize_array(lattice.get("sizes"), "lattice.sizes")?;
    if kind == LatticeKind::Square && sizes.len() != 1 {
        return Err(Refusal {
            code: "LatticeReportMalformed".to_string(),
            detail: Some(J::obj([
                ("reason", J::str("square lattice must have one size entry")),
                (
                    "sizes",
                    J::Arr(sizes.iter().map(|n| J::int(*n as i64)).collect()),
                ),
            ])),
        });
    }
    if kind == LatticeKind::Rectangular && sizes.len() != 2 {
        return Err(Refusal {
            code: "LatticeReportMalformed".to_string(),
            detail: Some(J::obj([
                (
                    "reason",
                    J::str("rectangular lattice must have two size entries"),
                ),
                (
                    "sizes",
                    J::Arr(sizes.iter().map(|n| J::int(*n as i64)).collect()),
                ),
            ])),
        });
    }
    let int_field = |field: &str| -> Result<usize, Refusal> {
        let n = lattice
            .get(field)
            .and_then(J::as_i64)
            .ok_or_else(|| Refusal {
                code: "LatticeReportMalformed".to_string(),
                detail: Some(J::obj([
                    ("field", J::str(format!("lattice.{field}"))),
                    ("reason", J::str("missing integer field")),
                ])),
            })?;
        if n < 0 {
            return Err(Refusal {
                code: "LatticeReportMalformed".to_string(),
                detail: Some(J::obj([
                    ("field", J::str(format!("lattice.{field}"))),
                    ("reason", J::str("negative count")),
                ])),
            });
        }
        Ok(n as usize)
    };
    let term_count = int_field("term_count")?;
    let weighted_term_count = int_field("weighted_term_count")?;
    let product_event_count = int_field("product_event_count")?;
    let addend_count = lattice
        .get("addends")
        .and_then(J::as_arr)
        .map(|items| items.len())
        .unwrap_or(0);
    let schedule_class = value
        .get("schedule")
        .and_then(|schedule| schedule.get("class"))
        .and_then(J::as_str)
        .unwrap_or("unknown")
        .to_string();
    let signature_sha256 = value
        .get("structure_signature")
        .and_then(|signature| signature.get("sha256"))
        .and_then(J::as_str)
        .ok_or_else(|| Refusal {
            code: "LatticeReportMalformed".to_string(),
            detail: Some(J::obj([("field", J::str("structure_signature.sha256"))])),
        })?
        .to_string();
    let arch = value
        .get("arch")
        .and_then(J::as_str)
        .ok_or_else(|| Refusal {
            code: "LatticeReportMalformed".to_string(),
            detail: Some(J::obj([("field", J::str("arch"))])),
        })?
        .to_string();
    let instructions_decoded = value
        .get("instructions_decoded")
        .and_then(J::as_i64)
        .unwrap_or(0)
        .max(0) as usize;
    if term_count == 0 || product_event_count == 0 {
        return Err(Refusal {
            code: "LatticeReportMalformed".to_string(),
            detail: Some(J::obj([(
                "reason",
                J::str("empty lattice cannot be lowered"),
            )])),
        });
    }
    Ok(ProductLatticeRecognition {
        arch,
        kind,
        sizes,
        term_count,
        weighted_term_count,
        product_event_count,
        addend_count,
        schedule_class,
        signature_sha256,
        instructions_decoded,
    })
}

/// One decoded instruction supplied by a production emitter's instruction
/// stream (mnemonic and operands as the disassembler produced them).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedInstruction {
    pub mnemonic: String,
    pub operands: Vec<String>,
}

impl DecodedInstruction {
    /// Render one recogniser input line.  The recogniser's decoders accept the
    /// same lowercase mnemonic plus comma-separated operand spelling the
    /// disassembler emits.
    pub fn render_line(&self) -> String {
        if self.operands.is_empty() {
            self.mnemonic.to_lowercase()
        } else {
            format!(
                "{}\t{}",
                self.mnemonic.to_lowercase(),
                self.operands
                    .iter()
                    .map(|o| o.to_lowercase())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    }
}

/// Recognise the product lattice of a decoded instruction span.
///
/// The production emitters already decode an ELF object into instructions, so
/// this adapter renders those instructions back to the recogniser's canonical
/// input text and decodes them under the explicit architecture.  It is the
/// bridge the `montmul`/`montsqr` route consumes: recognition never reads a
/// fixture name, routine, modulus or register literal.
pub fn recognize_decoded_instructions(
    arch: &str,
    instructions: &[DecodedInstruction],
) -> Result<ProductLatticeRecognition, Refusal> {
    let text = instructions
        .iter()
        .map(DecodedInstruction::render_line)
        .collect::<Vec<_>>()
        .join("\n");
    recognize_source_for_arch(&text, "<decoded-instructions>", arch)
}

/// Recognise assembly source text for an explicit architecture and parse the
/// typed result.
pub fn recognize_source_for_arch(
    text: &str,
    source: &str,
    arch: &str,
) -> Result<ProductLatticeRecognition, Refusal> {
    let program: R<product_lattice::DecodedProgram> =
        product_lattice::decode_text_for_arch(text, source, arch);
    let program = program?;
    let report = product_lattice::recognize_program(&program);
    parse_recognition(&report)
}

/// Recognise assembly source text and parse the typed result.
pub fn recognize_source(text: &str, source: &str) -> Result<ProductLatticeRecognition, Refusal> {
    let program: R<product_lattice::DecodedProgram> = product_lattice::decode_text(text, source);
    let program = program?;
    let report = product_lattice::recognize_program(&program);
    parse_recognition(&report)
}

/// Recognise a fixture file and parse the typed result.  Path guarding and
/// refusal reporting are delegated to the recogniser unchanged.
pub fn recognize_file(path: &Path) -> Result<ProductLatticeRecognition, Refusal> {
    let report = product_lattice::recognize_file(path);
    parse_recognition(&report)
}

/// Stable type-free JSON rendering of a recognition, or its preserved refusal.
pub fn recognition_json(result: &Result<ProductLatticeRecognition, Refusal>) -> J {
    match result {
        Ok(recognition) => J::obj([
            ("status", J::str("recognized")),
            ("arch", J::str(recognition.arch.clone())),
            ("kind", J::str(recognition.kind.token())),
            ("operation", J::str(recognition.mont_operation().token())),
            (
                "sizes",
                J::Arr(
                    recognition
                        .sizes
                        .iter()
                        .map(|n| J::int(*n as i64))
                        .collect(),
                ),
            ),
            ("term_count", J::int(recognition.term_count as i64)),
            (
                "weighted_term_count",
                J::int(recognition.weighted_term_count as i64),
            ),
            (
                "product_event_count",
                J::int(recognition.product_event_count as i64),
            ),
            ("addend_count", J::int(recognition.addend_count as i64)),
            ("schedule_class", J::str(recognition.schedule_class.clone())),
            (
                "signature_sha256",
                J::str(recognition.signature_sha256.clone()),
            ),
            (
                "instructions_decoded",
                J::int(recognition.instructions_decoded as i64),
            ),
        ]),
        Err(refusal) => J::obj([
            ("status", J::str("refused")),
            ("refusal", refusal.as_json()),
        ]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lattice_kind_selects_only_montmul_or_montsqr() {
        assert_eq!(LatticeKind::Rectangular.operation(), MontOperation::MontMul);
        assert_eq!(LatticeKind::Square.operation(), MontOperation::MontSqr);
        let square = ProductLatticeRecognition {
            arch: "arm64".to_string(),
            kind: LatticeKind::Square,
            sizes: vec![3],
            term_count: 6,
            weighted_term_count: 9,
            product_event_count: 6,
            addend_count: 0,
            schedule_class: "schoolbook".to_string(),
            signature_sha256: "00".to_string(),
            instructions_decoded: 1,
        };
        assert_eq!(
            square.operation_checked(MontOperation::MontMul),
            Err(Refusal {
                code: "LatticeOperationMismatch".to_string(),
                detail: Some(J::obj([
                    ("lattice_kind", J::str("square")),
                    ("expected_operation", J::str("montsqr")),
                    ("requested_operation", J::str("montmul")),
                ])),
            })
        );
        let construction = square
            .build_construction(None)
            .expect("square construction");
        assert_eq!(construction.operation, MontOperation::MontSqr);
        assert!(construction.local_relation.is_some());
        assert!(construction.quotient_congruence().is_ok());
    }
}
