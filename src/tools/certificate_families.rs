//! Arithmetic-family certificate ledger and generic linear-transfer checker
//! (T11.124.8). **Not on the verdict path.**
//!
//! This module records a deterministic stage ledger over ten arithmetic
//! families (ADD carry, SUB borrow, CMUL weighted scalar, CMADD/MADD
//! accumulation, MUL/SQR product-lattice identities, TOMONT conversion, DEMONT
//! reduction/output, MONTMUL cancellation, MONTSQR symmetric products and
//! modular quotient/remainder where linear). Each entry separates the linear
//! fragment from the nonlinear, inequality and machine-correspondence parts
//! that require their own certified constructions, and labels its wiring
//! honestly (`native-prototype`, not production-wired into the HOL verdict
//! path).
//!
//! The generic transfer builds local weighted-carry equations and a weighted
//! target from supplied limb data, asks the existing
//! [`crate::tools::arith_derive::linear_certificate`] sparse elimination to
//! produce a scaled linear-combination certificate, verifies the integer
//! combination independently and re-checks the concrete instance with the
//! existing [`crate::tools::certificate_generalisation`] weighted-carry
//! telescope. No routine name, modulus or literal is special-cased.

use std::fmt;

use crate::tools::arith_derive::{
    find_certificate_with_budgets, BudgetExceeded, Budgets, Fraction, LinearForm,
};
use crate::tools::big_math::BigInt;
use crate::tools::certificate_generalisation::{
    GeneralisationRefusal, WeightedCarryTelescopeCertificate,
};
use crate::tools::json::{self, Json};

pub const SCHEMA: &str = "tekmerion.certificate-family-ledger/1";
pub const TASK: &str = "T11.124.8";
pub const MEASUREMENT_WIDTHS: &[usize] = &[2, 3, 4, 5, 6, 7, 8, 9];

/// Which arithmetic family a generic linear-transfer fixture instantiates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferFamily {
    AddCarry,
    SubBorrow,
    WeightedScalar,
}

impl TransferFamily {
    pub fn id(self) -> &'static str {
        match self {
            TransferFamily::AddCarry => "add_carry_conservation",
            TransferFamily::SubBorrow => "sub_borrow_conservation",
            TransferFamily::WeightedScalar => "cmul_weighted_scalar",
        }
    }

    pub fn all() -> [TransferFamily; 3] {
        [
            TransferFamily::AddCarry,
            TransferFamily::SubBorrow,
            TransferFamily::WeightedScalar,
        ]
    }
}

/// Typed refusal from the generic linear transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferRefusal {
    InvalidFixture {
        detail: String,
    },
    BudgetExceeded {
        kind: String,
        limit: u64,
        observed: u64,
    },
    OutOfSpan {
        detail: String,
    },
    NotCertified {
        detail: String,
    },
    CertificateMismatch {
        detail: String,
    },
    ConcreteRefused(GeneralisationRefusal),
    ConcreteCarryMismatch {
        derived: Vec<String>,
        expected: Vec<String>,
    },
}

impl fmt::Display for TransferRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransferRefusal::InvalidFixture { detail } => {
                write!(f, "invalid fixture: {detail}")
            }
            TransferRefusal::BudgetExceeded {
                kind,
                limit,
                observed,
            } => write!(
                f,
                "budget exceeded: {kind} limit {limit} observed {observed}"
            ),
            TransferRefusal::OutOfSpan { detail } => {
                write!(f, "target not in linear fact span: {detail}")
            }
            TransferRefusal::NotCertified { detail } => {
                write!(
                    f,
                    "certificate search produced no integer certificate: {detail}"
                )
            }
            TransferRefusal::CertificateMismatch { detail } => {
                write!(
                    f,
                    "recomputed linear combination differs from target: {detail}"
                )
            }
            TransferRefusal::ConcreteRefused(error) => {
                write!(f, "concrete telescope refused: {error}")
            }
            TransferRefusal::ConcreteCarryMismatch { derived, expected } => {
                write!(
                    f,
                    "concrete carries differ: derived {derived:?} expected {expected:?}"
                )
            }
        }
    }
}

impl std::error::Error for TransferRefusal {}

fn err<T>(error: TransferRefusal) -> Result<T, TransferRefusal> {
    Err(error)
}

fn bi(value: i64) -> BigInt {
    BigInt::from_i64(value)
}

/// A concrete weighted-carry fixture:
/// `c*a_i + b_i + k_i = r_i + B*k_{i+1}` for `i = 0..width-1`, with
/// nonnegative boundary carries `k_0..k_width` and result limbs `r_i`.
///
/// The fixture is data. [``certify_linear_telescope``] does not inspect the
/// family token to choose equations; it always builds the same local form and
/// weighted target from the supplied values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferFixture {
    pub family: TransferFamily,
    pub base: i64,
    pub coefficient: i64,
    pub width: usize,
    pub a: Vec<i64>,
    pub b: Vec<i64>,
    pub r: Vec<i64>,
    pub carries: Vec<i64>,
}

impl TransferFixture {
    pub fn validate(&self) -> Result<(), TransferRefusal> {
        if self.base < 2 {
            return err(TransferRefusal::InvalidFixture {
                detail: format!("base {} is below 2", self.base),
            });
        }
        if self.width == 0 {
            return err(TransferRefusal::InvalidFixture {
                detail: "width must be positive".to_string(),
            });
        }
        if self.a.len() != self.width
            || self.b.len() != self.width
            || self.r.len() != self.width
            || self.carries.len() != self.width + 1
        {
            return err(TransferRefusal::InvalidFixture {
                detail: "limb/carry vector lengths do not match width".to_string(),
            });
        }
        if self.carries.iter().any(|value| *value < 0) {
            return err(TransferRefusal::InvalidFixture {
                detail: "carries must be nonnegative".to_string(),
            });
        }
        Ok(())
    }
}

/// Construct a fixture generically from `(family, width, base, coefficient)`.
///
/// No family token changes the equation shape: only the supplied limb values
/// differ. For subtraction the role mapping is `a=result`, `b=subtrahend`,
/// `r=minuend`, `carries=borrow`, so `z_i + y_i + borrow_i = x_i + B*borrow_{i+1}`
/// has the same weighted-carry form.
pub fn build_fixture(
    family: TransferFamily,
    width: usize,
    base: i64,
    coefficient: i64,
) -> Result<TransferFixture, TransferRefusal> {
    if width == 0 {
        return err(TransferRefusal::InvalidFixture {
            detail: "width must be positive".to_string(),
        });
    }
    if base < 2 {
        return err(TransferRefusal::InvalidFixture {
            detail: format!("base {base} is below 2"),
        });
    }
    if family == TransferFamily::SubBorrow && coefficient != 1 {
        return err(TransferRefusal::InvalidFixture {
            detail: "subtraction borrow conservation requires coefficient 1".to_string(),
        });
    }
    let mut a = Vec::with_capacity(width);
    let mut b = Vec::with_capacity(width);
    let mut r = Vec::with_capacity(width);
    let mut carries = Vec::with_capacity(width + 1);
    match family {
        TransferFamily::AddCarry => {
            carries.push(0i64);
            for i in 0..width {
                let ai = (i as i64) % base;
                let bi = ((2 * i as i64) + 1) % base;
                let total = coefficient * ai + bi + carries[i];
                a.push(ai);
                b.push(bi);
                r.push(total.rem_euclid(base));
                carries.push(total.div_euclid(base));
            }
        }
        TransferFamily::SubBorrow => {
            // x - y = z with borrows: x_i + B*b_{i+1} = z_i + y_i + b_i.
            // Generic form: z_i + y_i + b_i = x_i + B*b_{i+1}.
            carries.push(0i64);
            for i in 0..width {
                let zi = ((3 * i as i64) + 2) % base;
                let yi = (i as i64) % base;
                let borrow_in = carries[i];
                let sum = coefficient * zi + yi + borrow_in;
                let xi = sum.rem_euclid(base);
                let borrow_out = sum.div_euclid(base);
                // Ensure the borrow stays binary for a limb subtraction.
                if borrow_out > 1 {
                    return err(TransferRefusal::InvalidFixture {
                        detail: format!("sub fixture borrow {borrow_out} exceeds 1 at limb {i}"),
                    });
                }
                a.push(zi);
                b.push(yi);
                r.push(xi);
                carries.push(borrow_out);
            }
        }
        TransferFamily::WeightedScalar => {
            carries.push(0i64);
            for i in 0..width {
                let ai = ((i as i64) + 1) % base;
                let bi = ((2 * i as i64) + 3) % base;
                let total = coefficient * ai + bi + carries[i];
                a.push(ai);
                b.push(bi);
                r.push(total.rem_euclid(base));
                carries.push(total.div_euclid(base));
            }
        }
    }
    let fixture = TransferFixture {
        family,
        base,
        coefficient,
        width,
        a,
        b,
        r,
        carries,
    };
    fixture.validate()?;
    Ok(fixture)
}

/// Measurement of one generic certified linear transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinearTransferMeasurement {
    pub family: TransferFamily,
    pub width: usize,
    pub base: i64,
    pub coefficient: i64,
    pub facts: usize,
    pub atoms: usize,
    pub eliminations: u64,
    pub fill_in: u64,
    pub rank_facts: usize,
    pub rank_with_target: usize,
    pub integral_certificate: bool,
    pub denominator: String,
    pub lambda: Vec<String>,
    pub certificate_canonical_bytes: usize,
    pub concrete_certificate_canonical_bytes: usize,
    pub concrete_verified: bool,
}

impl LinearTransferMeasurement {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("family", Json::Str(self.family.id().to_string())),
            ("width", Json::UInt(self.width as u64)),
            ("base", Json::Int(self.base)),
            ("coefficient", Json::Int(self.coefficient)),
            ("facts", Json::UInt(self.facts as u64)),
            ("atoms", Json::UInt(self.atoms as u64)),
            ("eliminations", Json::UInt(self.eliminations)),
            ("fill_in", Json::UInt(self.fill_in)),
            ("rank_facts", Json::UInt(self.rank_facts as u64)),
            ("rank_with_target", Json::UInt(self.rank_with_target as u64)),
            (
                "integral_certificate",
                Json::Bool(self.integral_certificate),
            ),
            ("denominator", Json::Str(self.denominator.clone())),
            (
                "lambda",
                Json::Arr(self.lambda.iter().cloned().map(Json::Str).collect()),
            ),
            (
                "certificate_canonical_bytes",
                Json::UInt(self.certificate_canonical_bytes as u64),
            ),
            (
                "concrete_certificate_canonical_bytes",
                Json::UInt(self.concrete_certificate_canonical_bytes as u64),
            ),
            ("concrete_verified", Json::Bool(self.concrete_verified)),
        ])
    }
}

fn build_facts_and_target(fixture: &TransferFixture) -> (Vec<LinearForm>, LinearForm, Vec<String>) {
    let base = Fraction::from_i64(fixture.base);
    let coefficient = Fraction::from_i64(fixture.coefficient);
    let mut facts = Vec::with_capacity(fixture.width);
    for i in 0..fixture.width {
        let mut form = LinearForm::zero();
        form.atom(&format!("a{i}"), coefficient.clone());
        form.atom(&format!("b{i}"), Fraction::one());
        form.atom(&format!("k{i}"), Fraction::one());
        form.atom(&format!("r{i}"), Fraction::one().neg());
        form.atom(&format!("k{}", i + 1), base.neg());
        facts.push(form);
    }
    let mut target = LinearForm::zero();
    let mut power = Fraction::one();
    for i in 0..fixture.width {
        target.atom(&format!("a{i}"), coefficient.mul(&power));
        target.atom(&format!("b{i}"), power.clone());
        target.atom(&format!("r{i}"), power.neg());
        power = power.mul(&base);
    }
    target.atom("k0", Fraction::one());
    target.atom(&format!("k{}", fixture.width), power.neg());
    let atoms: Vec<String> = {
        let mut names = Vec::new();
        for form in facts.iter().chain(std::iter::once(&target)) {
            for atom in form.atoms() {
                names.push(atom.clone());
            }
        }
        names.sort();
        names.dedup();
        names
    };
    (facts, target, atoms)
}

/// Generic linear transfer: derive the weighted combination certificate for a
/// supplied fixture with explicit budgets, verify the exact combination, and
/// independently check the concrete weighted-carry telescope.
///
/// The implementation never branches on `fixture.family`; only fixture values
/// flow through the linear system and the concrete checker.
pub fn certify_linear_telescope_with_budgets(
    fixture: &TransferFixture,
    budgets: &Budgets,
) -> Result<LinearTransferMeasurement, TransferRefusal> {
    fixture.validate()?;
    let (facts, target, atoms) = build_facts_and_target(fixture);
    let cert = match find_certificate_with_budgets(&facts, &target, budgets) {
        Ok(cert) => cert,
        Err(BudgetExceeded {
            kind,
            limit,
            observed,
        }) => {
            return err(TransferRefusal::BudgetExceeded {
                kind: format!("{kind:?}"),
                limit,
                observed,
            });
        }
    };
    if !cert.in_span() {
        return err(TransferRefusal::OutOfSpan {
            detail: format!(
                "rank_facts={} rank_with_target={} budget_exceeded={:?}",
                cert.rank_facts, cert.rank_with_target, cert.budget_exceeded
            ),
        });
    }
    let Some(lambda) = cert.lambda.clone() else {
        return err(TransferRefusal::NotCertified {
            detail: "in span but no integer numerator vector".to_string(),
        });
    };
    if lambda.len() != facts.len() {
        return err(TransferRefusal::CertificateMismatch {
            detail: format!(
                "lambda length {} differs from facts length {}",
                lambda.len(),
                facts.len()
            ),
        });
    }
    // Independently recompute D*target - sum_i mu_i*fact_i and require zero.
    let scale = Fraction::from_exact_int(cert.scale().clone());
    let mut residual = target.scale(&scale);
    for (fact, value) in facts.iter().zip(lambda.iter()) {
        let mu = Fraction::from_exact_int(value.clone());
        residual = residual.sub(&fact.scale(&mu));
    }
    if !residual.is_zero() {
        return err(TransferRefusal::CertificateMismatch {
            detail: "nonzero residual after exact certificate replay".to_string(),
        });
    }
    // Concrete independent check through the existing weighted-carry telescope.
    let big_a: Vec<BigInt> = fixture.a.iter().map(|value| bi(*value)).collect();
    let big_b: Vec<BigInt> = fixture.b.iter().map(|value| bi(*value)).collect();
    let big_r: Vec<BigInt> = fixture.r.iter().map(|value| bi(*value)).collect();
    let concrete = WeightedCarryTelescopeCertificate::derive_from_data(
        &bi(fixture.base),
        &bi(fixture.coefficient),
        &big_a,
        &big_b,
        &big_r,
        &bi(fixture.carries[0]),
    )
    .map_err(TransferRefusal::ConcreteRefused)?;
    concrete.check().map_err(TransferRefusal::ConcreteRefused)?;
    let derived_carries: Vec<i64> = concrete
        .carries
        .iter()
        .map(|value| value.to_i64().unwrap_or(i64::MIN))
        .collect();
    if derived_carries != fixture.carries {
        return err(TransferRefusal::ConcreteCarryMismatch {
            derived: derived_carries.iter().map(i64::to_string).collect(),
            expected: fixture.carries.iter().map(i64::to_string).collect(),
        });
    }
    let lambda_strings: Vec<String> = lambda.iter().map(|value| value.to_string()).collect();
    let cert_summary = Json::object([
        ("facts", Json::UInt(facts.len() as u64)),
        ("denominator", Json::Str(cert.scale().to_string())),
        (
            "lambda",
            Json::Arr(lambda_strings.iter().cloned().map(Json::Str).collect()),
        ),
    ]);
    let certificate_canonical_bytes = json::encode(&cert_summary).len();
    Ok(LinearTransferMeasurement {
        family: fixture.family,
        width: fixture.width,
        base: fixture.base,
        coefficient: fixture.coefficient,
        facts: facts.len(),
        atoms: atoms.len(),
        eliminations: cert.eliminations,
        fill_in: cert.fill_in,
        rank_facts: cert.rank_facts,
        rank_with_target: cert.rank_with_target,
        integral_certificate: cert.is_unscaled(),
        denominator: cert.scale().to_string(),
        lambda: lambda_strings,
        certificate_canonical_bytes,
        concrete_certificate_canonical_bytes: concrete.canonical_bytes(),
        concrete_verified: true,
    })
}

pub fn certify_linear_telescope(
    fixture: &TransferFixture,
) -> Result<LinearTransferMeasurement, TransferRefusal> {
    certify_linear_telescope_with_budgets(fixture, &Budgets::default())
}

/// A negative refusal check with its observed typed refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegativeCheck {
    pub id: &'static str,
    pub refused: bool,
    pub refusal_code: String,
}

impl NegativeCheck {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("id", Json::Str(self.id.to_string())),
            ("refused", Json::Bool(self.refused)),
            ("refusal_code", Json::Str(self.refusal_code.clone())),
        ])
    }
}

fn refusal_code(error: &TransferRefusal) -> String {
    match error {
        TransferRefusal::InvalidFixture { .. } => "invalid-fixture".to_string(),
        TransferRefusal::BudgetExceeded { .. } => "budget-exceeded".to_string(),
        TransferRefusal::OutOfSpan { .. } => "out-of-span".to_string(),
        TransferRefusal::NotCertified { .. } => "not-certified".to_string(),
        TransferRefusal::CertificateMismatch { .. } => "certificate-mismatch".to_string(),
        TransferRefusal::ConcreteRefused(_) => "concrete-refused".to_string(),
        TransferRefusal::ConcreteCarryMismatch { .. } => "concrete-carry-mismatch".to_string(),
    }
}

/// Deterministic negative-transfer checks (out-of-span target, tight budgets,
/// tampered concrete limb, invalid base). All must be refused fail-closed.
pub fn negative_refusal_checks() -> Vec<NegativeCheck> {
    let mut out = Vec::new();
    let fixture = build_fixture(TransferFamily::AddCarry, 4, 16, 1).expect("fixture");

    // 1. Out-of-span target: add an unrelated atom to the target only.
    {
        let (facts, mut target, _) = build_facts_and_target(&fixture);
        target.atom("unrelated_atom", Fraction::one());
        let cert = find_certificate_with_budgets(&facts, &target, &Budgets::default());
        let (refused, code) = match cert {
            Ok(cert) if !cert.in_span() => (true, "out-of-span".to_string()),
            Ok(_) => (false, "unexpected-in-span".to_string()),
            Err(error) => (true, format!("budget-exceeded:{:?}", error.kind)),
        };
        out.push(NegativeCheck {
            id: "out_of_span_target",
            refused,
            refusal_code: code,
        });
    }

    // 2. Tight budget: width-4 system with max_rows=1 must be refused.
    {
        let tight = Budgets {
            max_rows: 1,
            ..Budgets::default()
        };
        let result = certify_linear_telescope_with_budgets(&fixture, &tight);
        match result {
            Err(error) => out.push(NegativeCheck {
                id: "budget_exceeded",
                refused: true,
                refusal_code: refusal_code(&error),
            }),
            Ok(_) => out.push(NegativeCheck {
                id: "budget_exceeded",
                refused: false,
                refusal_code: "unexpected-certificate".to_string(),
            }),
        }
    }

    // 3. Tampered concrete result limb: derive/check must refuse.
    {
        let mut tampered = fixture.clone();
        tampered.r[0] += 1;
        let result = certify_linear_telescope(&tampered);
        match result {
            Err(error) => out.push(NegativeCheck {
                id: "tampered_concrete_result",
                refused: true,
                refusal_code: refusal_code(&error),
            }),
            Ok(_) => out.push(NegativeCheck {
                id: "tampered_concrete_result",
                refused: false,
                refusal_code: "unexpected-certificate".to_string(),
            }),
        }
    }

    // 4. Invalid base fixture: must be refused before any certificate work.
    {
        let invalid = TransferFixture {
            family: TransferFamily::AddCarry,
            base: 1,
            coefficient: 1,
            width: 1,
            a: vec![1],
            b: vec![1],
            r: vec![0],
            carries: vec![0, 1],
        };
        match certify_linear_telescope(&invalid) {
            Err(error) => out.push(NegativeCheck {
                id: "invalid_base_fixture",
                refused: true,
                refusal_code: refusal_code(&error),
            }),
            Ok(_) => out.push(NegativeCheck {
                id: "invalid_base_fixture",
                refused: false,
                refusal_code: "unexpected-certificate".to_string(),
            }),
        }
    }

    out
}

// ---------------------------------------------------------------------------
// Family-stage ledger
// ---------------------------------------------------------------------------

/// One arithmetic family stage entry. Each stage names what the linear
/// certificate covers and what requires a separate certified construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilyStageEntry {
    pub family: &'static str,
    pub linear_mechanism: &'static str,
    pub linear_status: &'static str,
    pub nonlinear_parts: &'static [&'static str],
    pub inequality_parts: &'static [&'static str],
    pub machine_correspondence_parts: &'static [&'static str],
    pub separate_construction: &'static str,
    pub wiring: &'static str,
    pub existing_native_support: &'static [&'static str],
}

impl FamilyStageEntry {
    pub fn to_json(&self) -> Json {
        let list = |items: &[&str]| {
            Json::Arr(
                items
                    .iter()
                    .map(|item| Json::Str((*item).to_string()))
                    .collect(),
            )
        };
        Json::object([
            ("family", Json::Str(self.family.to_string())),
            (
                "linear_mechanism",
                Json::Str(self.linear_mechanism.to_string()),
            ),
            ("linear_status", Json::Str(self.linear_status.to_string())),
            (
                "nonlinear_stage",
                Json::object([
                    ("required", Json::Bool(!self.nonlinear_parts.is_empty())),
                    ("parts", list(self.nonlinear_parts)),
                ]),
            ),
            (
                "inequality_stage",
                Json::object([
                    ("required", Json::Bool(!self.inequality_parts.is_empty())),
                    ("parts", list(self.inequality_parts)),
                ]),
            ),
            (
                "machine_correspondence_stage",
                Json::object([
                    (
                        "required",
                        Json::Bool(!self.machine_correspondence_parts.is_empty()),
                    ),
                    ("parts", list(self.machine_correspondence_parts)),
                ]),
            ),
            (
                "separate_construction",
                Json::Str(self.separate_construction.to_string()),
            ),
            ("wiring", Json::Str(self.wiring.to_string())),
            (
                "existing_native_support",
                list(self.existing_native_support),
            ),
        ])
    }
}

/// Ten-family stage ledger. Statuses are native-prototype honest: existing
/// Rust modules contain components for several families, but none is wired
/// into the HOL Light emitter/kernel verdict path here.
pub const FAMILY_LEDGER: [FamilyStageEntry; 10] = [
    FamilyStageEntry {
        family: "add_carry_conservation",
        linear_mechanism: "local carry rows c*a_i+b_i+k_i = r_i+B*k_{i+1} telescoped with weights B^i; generic linear-combination certificate searches the exact weights",
        linear_status: "implemented-native-generic-transfer (certified across widths 2..9 and multiple bases)",
        nonlinear_parts: &[],
        inequality_parts: &["limb bounds and nonnegative carry bounds when not encoded in exact limb data"],
        machine_correspondence_parts: &["instruction-to-local-equation decoding and word masks"],
        separate_construction: "decoded range/inequality certificate plus machine-correspondence certificate; the linear telescoping identity itself is certified here",
        wiring: "standalone-native-prototype; not wired into the HOL verdict path",
        existing_native_support: &[
            "src/tools/arith_derive/linear_certificate.rs",
            "src/tools/certificate_generalisation.rs",
            "src/tools/arith_derive/lift.rs",
        ],
    },
    FamilyStageEntry {
        family: "sub_borrow_conservation",
        linear_mechanism: "borrow rows x_i+B*b_{i+1} = z_i+y_i+b_i mapped to the same generic form c*a_i+b_i+k_i = r_i+B*k_{i+1} (a=result, b=subtrahend, r=minuend, k=borrow)",
        linear_status: "implemented-native-generic-transfer (certified across widths 2..9 and multiple bases)",
        nonlinear_parts: &[],
        inequality_parts: &["binary borrow bound 0 <= b_i <= 1 and limb bounds"],
        machine_correspondence_parts: &["ARM SBCS borrow encoding and x86 borrow-flag decoding"],
        separate_construction: "binary-borrow/limb range certificate and machine flag correspondence; linear telescoping is certified here",
        wiring: "standalone-native-prototype; not wired into the HOL verdict path",
        existing_native_support: &[
            "src/tools/arith_derive/linear_certificate.rs",
            "src/tools/certificate_generalisation.rs",
            "src/tools/arith_derive/lift.rs",
        ],
    },
    FamilyStageEntry {
        family: "cmul_weighted_scalar",
        linear_mechanism: "weighted scalar carry rows c*a_i+b_i+k_i = r_i+B*k_{i+1} with coefficient c != 1; generic linear-combination certificate over supplied c and base",
        linear_status: "implemented-native-generic-transfer (certified across widths 2..9 with coefficient 3)",
        nonlinear_parts: &["symbolic scalar-times-limb product when c is not a supplied integer coefficient"],
        inequality_parts: &["carry and limb range bounds"],
        machine_correspondence_parts: &["decoded scalar multiply/add instruction chain correspondence"],
        separate_construction: "range certificate and decoded machine transition; supplied integer scalar weighting is certified linearly here",
        wiring: "standalone-native-prototype; not wired into the HOL verdict path",
        existing_native_support: &[
            "src/tools/arith_derive/linear_certificate.rs",
            "src/tools/certificate_generalisation.rs",
            "src/tools/arith_derive/scalar_calculus.rs",
        ],
    },
    FamilyStageEntry {
        family: "cmadd_madd_product_accumulation",
        linear_mechanism: "linear accumulation rows over product-term atoms plus weighted carry conservation",
        linear_status: "native-components-present; not transferred by the generic linear transfer here",
        nonlinear_parts: &["per-limb product identity and cross-term expansion of multiplied limbs"],
        inequality_parts: &["carry bounds, word bounds and conditional guard predicates"],
        machine_correspondence_parts: &["accumulator/write-set instruction correspondence and multiply-add guard semantics"],
        separate_construction: "product-identity certificate plus inequality/guard certificate and machine transition certificate",
        wiring: "standalone-native-prototype; not wired into the HOL verdict path",
        existing_native_support: &[
            "src/tools/arith_derive/cmadd.rs",
            "src/tools/arith_derive/cmadd_frame.rs",
            "src/tools/arith_derive/madd_library.rs",
            "src/tools/arith_derive/montgomery.rs",
        ],
    },
    FamilyStageEntry {
        family: "mul_sqr_product_lattice_identities",
        linear_mechanism: "linear combination of product-atom terms and weighted carry rows when products are abstracted as atoms",
        linear_status: "native-components-present; product-lattice identities not transferred by the generic linear transfer here",
        nonlinear_parts: &["a*b product identities", "a^2 square identities", "symmetry a*b=b*a and cross-term lattice"],
        inequality_parts: &["carry bounds and limb ranges"],
        machine_correspondence_parts: &["decoded product-lattice recognition and schedule correspondence"],
        separate_construction: "product-identity certificate plus lattice/machine correspondence certificate",
        wiring: "standalone-native-prototype; not wired into the HOL verdict path",
        existing_native_support: &[
            "src/tools/arith_derive/product_lattice_bridge.rs",
            "src/tools/arith_derive/relational_ir.rs",
            "src/tools/arith_derive/montgomery.rs",
        ],
    },
    FamilyStageEntry {
        family: "tomont_conversion",
        linear_mechanism: "linear quotient/remainder relation and weighted carry telescope over conversion accumulators",
        linear_status: "native-components-present; quotient/conversion rows not transferred by the generic linear transfer here",
        nonlinear_parts: &["product terms inside the conversion accumulator"],
        inequality_parts: &["quotient atom bounds, 0/1 branch ranges and Chvatal-Gomory style integer rounding"],
        machine_correspondence_parts: &["decoded bridge/domain quotient correspondence and branch selection"],
        separate_construction: "integer rounding/branch certificate plus product identity and machine correspondence; linear rows reuse quotient_calculus/linear_bound_cert components",
        wiring: "standalone-native-prototype; production bridge blocked by T11.135.1 OCaml WIP; not wired into the HOL verdict path",
        existing_native_support: &[
            "src/tools/quotient_calculus.rs",
            "src/tools/arith_derive/mont_calculus.rs",
            "src/tools/arith_derive/montgomery.rs",
            "src/tools/linear_bound_cert.rs",
        ],
    },
    FamilyStageEntry {
        family: "demont_reduction_output",
        linear_mechanism: "Montgomery reduction quotient/remainder linear rows and weighted carry conservation",
        linear_status: "native-components-present; reduction rows not transferred by the generic linear transfer here",
        nonlinear_parts: &["accumulator product terms"],
        inequality_parts: &["final conditional-subtraction predicate and output range bound (reduced output < 2p/ < p)"],
        machine_correspondence_parts: &["decoded reduction/output write-set and correction branch correspondence"],
        separate_construction: "range/inequality certificate for correction and machine transition; linear reduction rows reuse existing Montgomery/quotient components",
        wiring: "standalone-native-prototype; not wired into the HOL verdict path",
        existing_native_support: &[
            "src/tools/arith_derive/mont_calculus.rs",
            "src/tools/arith_derive/montgomery.rs",
            "src/tools/quotient_calculus.rs",
            "src/tools/arith_derive/remainder.rs",
        ],
    },
    FamilyStageEntry {
        family: "montmul_cancellation",
        linear_mechanism: "Montgomery entry cancellation/low-word vanishing plus weighted carry conservation",
        linear_status: "native-components-present; cancellation rows not transferred by the generic linear transfer here",
        nonlinear_parts: &["widenening product high/low split identity"],
        inequality_parts: &["carry bounds and final reduction range"],
        machine_correspondence_parts: &["Montgomery multiply instruction/accumulator correspondence"],
        separate_construction: "product split/identity certificate plus range and machine transition certificates",
        wiring: "standalone-native-prototype; not wired into the HOL verdict path",
        existing_native_support: &[
            "src/tools/arith_derive/montgomery.rs",
            "src/tools/arith_derive/mont_calculus.rs",
            "src/tools/arith_derive/linear_certificate.rs",
        ],
    },
    FamilyStageEntry {
        family: "montsqr_symmetric_products",
        linear_mechanism: "weighted accumulation and carry conservation over symmetric term atoms",
        linear_status: "native-components-present; symmetric product rows not transferred by the generic linear transfer here",
        nonlinear_parts: &["square terms x_i*x_i and doubled cross terms x_i*x_j (i<j)", "symmetry relation"],
        inequality_parts: &["carry bounds and final reduction range"],
        machine_correspondence_parts: &["decoded symmetric square schedule and accumulator correspondence"],
        separate_construction: "symmetric product-identity certificate plus range and machine transition certificates",
        wiring: "standalone-native-prototype; not wired into the HOL verdict path",
        existing_native_support: &[
            "src/tools/arith_derive/mont_calculus.rs",
            "src/tools/arith_derive/montgomery.rs",
            "src/tools/arith_derive/relational_ct.rs",
        ],
    },
    FamilyStageEntry {
        family: "modular_quotient_remainder",
        linear_mechanism: "floor/ceiling division identities, x = q*p + r linear relation and linear quotient-error bounds",
        linear_status: "native-components-present (quotient_calculus exact checkers); not transferred by the generic linear transfer here",
        nonlinear_parts: &["reciprocal/high-word product terms when the reciprocal is symbolic"],
        inequality_parts: &["0 <= r < p remainder bound, quotient integer rounding and Barrett correction counts"],
        machine_correspondence_parts: &["decoded word/quotient atom correspondence and conditional-correction branch"],
        separate_construction: "quotient/remainder bound certificate plus integer rounding/conditional-correction certificate and machine correspondence",
        wiring: "standalone-native-prototype; not wired into the HOL verdict path",
        existing_native_support: &[
            "src/tools/quotient_calculus.rs",
            "src/tools/arith_derive/remainder.rs",
            "src/tools/arith_derive/linear_certificate.rs",
            "src/tools/linear_bound_cert.rs",
        ],
    },
];

/// Deterministic measurement report for the family ledger and generic transfer.
pub fn build_report() -> Result<Json, TransferRefusal> {
    let families = Json::Arr(
        FAMILY_LEDGER
            .iter()
            .map(FamilyStageEntry::to_json)
            .collect(),
    );
    let mut transfers = Vec::new();
    let bases = [10i64, 16, 256];
    let mut total_facts = 0usize;
    let mut total_bytes = 0usize;
    let mut total_eliminations = 0u64;
    let mut total_fill_in = 0u64;
    for family in TransferFamily::all() {
        for (index, &width) in MEASUREMENT_WIDTHS.iter().enumerate() {
            let base = bases[(index + family as usize) % bases.len()];
            let coefficient = match family {
                TransferFamily::WeightedScalar => 3,
                TransferFamily::AddCarry | TransferFamily::SubBorrow => 1,
            };
            let fixture = build_fixture(family, width, base, coefficient)?;
            let measurement = certify_linear_telescope(&fixture)?;
            total_facts += measurement.facts;
            total_bytes += measurement.certificate_canonical_bytes;
            total_eliminations += measurement.eliminations;
            total_fill_in += measurement.fill_in;
            transfers.push(measurement.to_json());
        }
    }
    let negatives: Vec<NegativeCheck> = negative_refusal_checks();
    let all_refused = negatives.iter().all(|check| check.refused);
    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "scope",
            Json::Str(
                "Rust-native exact algebraic linear-transfer checker and deterministic family-stage ledger; not a HOL Light kernel proof, not wired into the verdict path, and not a production emitter integration"
                    .to_string(),
            ),
        ),
        ("measurement_widths", Json::Arr(MEASUREMENT_WIDTHS.iter().map(|w| Json::UInt(*w as u64)).collect())),
        ("families", families),
        ("generic_transfers", Json::Arr(transfers)),
        (
            "totals",
            Json::object([
                ("families", Json::UInt(FAMILY_LEDGER.len() as u64)),
                (
                    "transferred_families",
                    Json::UInt(TransferFamily::all().len() as u64),
                ),
                (
                    "transfer_instances",
                    Json::UInt((MEASUREMENT_WIDTHS.len() * TransferFamily::all().len()) as u64),
                ),
                ("facts_checked_sum", Json::UInt(total_facts as u64)),
                ("certificate_canonical_bytes_sum", Json::UInt(total_bytes as u64)),
                ("eliminations_sum", Json::UInt(total_eliminations)),
                ("fill_in_sum", Json::UInt(total_fill_in)),
                ("negative_checks", Json::UInt(negatives.len() as u64)),
                ("negative_checks_refused", Json::Bool(all_refused)),
            ]),
        ),
        (
            "negative_refusals",
            Json::Arr(negatives.iter().map(NegativeCheck::to_json).collect()),
        ),
        (
            "limitations",
            Json::Arr(
                [
                    "The linear transfer certifies supplied exact limb equations and a concrete weighted-carry instance; it is not a universally quantified HOL kernel theorem.",
                    "Nonlinear product identities, inequality/rounding certificates and machine-correspondence certificates are listed per family and are not claimed implemented by this module.",
                    "No production wiring, HOL proof build, or emitted-proof measurement is claimed.",
                ]
                .iter()
                .map(|text| Json::Str((*text).to_string()))
                .collect(),
            ),
        ),
    ]))
}

/// Parse a fixture JSON object emitted by [`build_fixture`]/report for tests.
pub fn parse_fixture_json(value: &Json) -> Result<TransferFixture, TransferRefusal> {
    let family = match value.get_str("family") {
        Some("add_carry_conservation") => TransferFamily::AddCarry,
        Some("sub_borrow_conservation") => TransferFamily::SubBorrow,
        Some("cmul_weighted_scalar") => TransferFamily::WeightedScalar,
        other => {
            return err(TransferRefusal::InvalidFixture {
                detail: format!("unknown family token {other:?}"),
            })
        }
    };
    let read_vec = |key: &str| -> Result<Vec<i64>, TransferRefusal> {
        let Some(items) = value.get_array(key) else {
            return err(TransferRefusal::InvalidFixture {
                detail: format!("missing array {key}"),
            });
        };
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let Some(v) = item.as_i64() else {
                return err(TransferRefusal::InvalidFixture {
                    detail: format!("non-integer entry in {key}"),
                });
            };
            out.push(v);
        }
        Ok(out)
    };
    let Some(base) = value.get_i64("base") else {
        return err(TransferRefusal::InvalidFixture {
            detail: "missing base".to_string(),
        });
    };
    let Some(coefficient) = value.get_i64("coefficient") else {
        return err(TransferRefusal::InvalidFixture {
            detail: "missing coefficient".to_string(),
        });
    };
    let Some(width) = value.get_u64("width") else {
        return err(TransferRefusal::InvalidFixture {
            detail: "missing width".to_string(),
        });
    };
    let fixture = TransferFixture {
        family,
        base,
        coefficient,
        width: width as usize,
        a: read_vec("a")?,
        b: read_vec("b")?,
        r: read_vec("r")?,
        carries: read_vec("carries")?,
    };
    fixture.validate()?;
    Ok(fixture)
}
