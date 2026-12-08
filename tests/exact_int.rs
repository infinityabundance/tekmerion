//! Independent validation of the certificate subsystem's `ExactInt` (T11.22.5).
//!
//! This file deliberately contains its **own** slow, obviously-correct signed
//! integer implementation, in base-10 digits.  It shares no code with
//! `arith_derive::ExactInt`: the differential and algebraic tests compare the
//! production type against this reference, so an arithmetic bug cannot be
//! invisible to both constructor and checker.
//!
//! These are differential/example/property tests.  They are evidence, **not** a
//! refinement proof: no theorem in this file shows that `ExactInt` implements
//! mathematical integers for all inputs, only that it agrees with the reference
//! on the cases exercised below.

use tekmerion::tools::arith_derive::{
    compose, BasePoly, ComposeSpec, ExactInt, LinearEquation, Quantity, SideCondition,
};

// ---------------------------------------------------------------------------
// Reference implementation: signed base-10 digits, little-endian.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
struct RefInt {
    negative: bool,
    /// Little-endian decimal digits.  Zero is the empty vector and is never
    /// negative.
    digits: Vec<u8>,
}

impl RefInt {
    fn new(negative: bool, mut digits: Vec<u8>) -> RefInt {
        while digits.last() == Some(&0) {
            digits.pop();
        }
        RefInt {
            negative: negative && !digits.is_empty(),
            digits,
        }
    }

    fn zero() -> RefInt {
        RefInt::new(false, Vec::new())
    }

    fn one() -> RefInt {
        RefInt::from_i64(1)
    }

    fn from_u128(mut value: u128) -> RefInt {
        let mut digits = Vec::new();
        while value > 0 {
            digits.push((value % 10) as u8);
            value /= 10;
        }
        RefInt::new(false, digits)
    }

    fn from_i64(value: i64) -> RefInt {
        RefInt::new(
            value < 0,
            RefInt::from_u128(value.unsigned_abs() as u128).digits,
        )
    }

    fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    fn sign(&self) -> i8 {
        if self.digits.is_empty() {
            0
        } else if self.negative {
            -1
        } else {
            1
        }
    }

    fn neg(&self) -> RefInt {
        RefInt::new(!self.negative, self.digits.clone())
    }

    fn cmp_mag(a: &[u8], b: &[u8]) -> std::cmp::Ordering {
        if a.len() != b.len() {
            return a.len().cmp(&b.len());
        }
        for index in (0..a.len()).rev() {
            if a[index] != b[index] {
                return a[index].cmp(&b[index]);
            }
        }
        std::cmp::Ordering::Equal
    }

    fn add_mag(a: &[u8], b: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut carry = 0u8;
        for index in 0..a.len().max(b.len()) {
            let sum =
                a.get(index).copied().unwrap_or(0) + b.get(index).copied().unwrap_or(0) + carry;
            out.push(sum % 10);
            carry = sum / 10;
        }
        if carry > 0 {
            out.push(carry);
        }
        RefInt::new(false, out).digits
    }

    /// `a - b`, requiring `a >= b` as magnitudes.
    fn sub_mag(a: &[u8], b: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut borrow = 0i8;
        for (index, &limb) in a.iter().enumerate() {
            let mut difference = limb as i8 - b.get(index).copied().unwrap_or(0) as i8 - borrow;
            if difference < 0 {
                difference += 10;
                borrow = 1;
            } else {
                borrow = 0;
            }
            out.push(difference as u8);
        }
        debug_assert_eq!(borrow, 0, "sub_mag requires a >= b");
        RefInt::new(false, out).digits
    }

    fn add(&self, other: &RefInt) -> RefInt {
        if self.negative == other.negative {
            RefInt::new(self.negative, RefInt::add_mag(&self.digits, &other.digits))
        } else {
            match RefInt::cmp_mag(&self.digits, &other.digits) {
                std::cmp::Ordering::Equal => RefInt::zero(),
                std::cmp::Ordering::Greater => {
                    RefInt::new(self.negative, RefInt::sub_mag(&self.digits, &other.digits))
                }
                std::cmp::Ordering::Less => {
                    RefInt::new(other.negative, RefInt::sub_mag(&other.digits, &self.digits))
                }
            }
        }
    }

    fn sub(&self, other: &RefInt) -> RefInt {
        self.add(&other.neg())
    }

    fn mul(&self, other: &RefInt) -> RefInt {
        if self.is_zero() || other.is_zero() {
            return RefInt::zero();
        }
        let mut product = vec![0u32; self.digits.len() + other.digits.len()];
        for (i, &left) in self.digits.iter().enumerate() {
            for (j, &right) in other.digits.iter().enumerate() {
                product[i + j] += left as u32 * right as u32;
            }
        }
        let mut out = Vec::new();
        let mut carry = 0u32;
        for digit in product {
            let value = digit + carry;
            out.push((value % 10) as u8);
            carry = value / 10;
        }
        while carry > 0 {
            out.push((carry % 10) as u8);
            carry /= 10;
        }
        RefInt::new(self.negative != other.negative, out)
    }

    fn to_decimal(&self) -> String {
        if self.digits.is_empty() {
            return "0".to_string();
        }
        let mut out = String::new();
        if self.negative {
            out.push('-');
        }
        for digit in self.digits.iter().rev() {
            out.push(char::from(b'0' + digit));
        }
        out
    }
}

impl std::cmp::Ord for RefInt {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self.sign(), other.sign()) {
            (a, b) if a != b => a.cmp(&b),
            (1, 1) => RefInt::cmp_mag(&self.digits, &other.digits),
            (-1, -1) => RefInt::cmp_mag(&other.digits, &self.digits),
            _ => std::cmp::Ordering::Equal,
        }
    }
}

impl std::cmp::PartialOrd for RefInt {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

// ---------------------------------------------------------------------------
// Shared construction and comparison helpers.
// ---------------------------------------------------------------------------

fn exact_from_limbs(limbs: &[u64]) -> ExactInt {
    let base = ExactInt::from_u128(1u128 << 64);
    let mut value = ExactInt::zero();
    for &limb in limbs.iter().rev() {
        value = value.mul(&base).add(&ExactInt::from_u128(limb as u128));
    }
    value
}

fn reference_from_limbs(limbs: &[u64], negative: bool) -> RefInt {
    let base = RefInt::from_u128(1u128 << 64);
    let mut value = RefInt::zero();
    for &limb in limbs.iter().rev() {
        value = value.mul(&base).add(&RefInt::from_u128(limb as u128));
    }
    if negative {
        value.neg()
    } else {
        value
    }
}

fn exact_pow2(exponent: usize) -> ExactInt {
    let mut value = ExactInt::one();
    let two = ExactInt::from_i64(2);
    for _ in 0..exponent {
        value = value.mul(&two);
    }
    value
}

fn reference_pow2(exponent: usize) -> RefInt {
    let mut value = RefInt::one();
    let two = RefInt::from_i64(2);
    for _ in 0..exponent {
        value = value.mul(&two);
    }
    value
}

fn assert_pair_agrees(a: &ExactInt, ra: &RefInt, b: &ExactInt, rb: &RefInt) {
    let cases = [
        ("add", a.add(b), ra.add(rb)),
        ("sub", a.sub(b), ra.sub(rb)),
        ("mul", a.mul(b), ra.mul(rb)),
        ("neg", a.neg(), ra.neg()),
    ];
    for (operation, exact, reference) in cases {
        assert_eq!(
            format!("{exact}"),
            reference.to_decimal(),
            "{operation} disagrees for a = {a}, b = {b}"
        );
    }
    assert_eq!(a.cmp(b), ra.cmp(rb), "cmp disagrees for a = {a}, b = {b}");
    assert_eq!(a.sign(), ra.sign(), "sign disagrees for a = {a}, b = {b}");
    assert!(a.sub(a).is_zero(), "a - a is not zero for a = {a}");
    assert_eq!(
        format!("{}", a.sub(a)),
        RefInt::zero().to_decimal(),
        "a - a disagrees for a = {a}"
    );
}

// ---------------------------------------------------------------------------
// Deterministic PRNG.
// ---------------------------------------------------------------------------

/// Fixed seed for every randomised test in this file.
const SEED: u64 = 0x5EED_0BAD_F00D_1234;
const RANDOM_PAIRS: usize = 2000;
const RANDOM_TRIPLES: usize = 500;

/// A small deterministic LCG.  The arithmetic under test is unrelated to it.
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Lcg {
        Lcg(seed)
    }

    fn next_u64(&mut self) -> u64 {
        // Numerical Recipes LCG constants.
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    /// A limb biased towards the carry/borrow boundaries.
    fn limb(&mut self) -> u64 {
        match self.next_u64() % 8 {
            0 => 0,
            1 => u64::MAX,
            2 => 1,
            3 => 1u64 << 63,
            4 => u64::MAX - 1,
            5 => (1u64 << 32) - 1,
            6 => self.next_u64() >> 32,
            _ => self.next_u64(),
        }
    }
}

fn random_exact(rng: &mut Lcg) -> (ExactInt, RefInt) {
    let count = (rng.next_u64() as usize) % 7; // 0..=6 limbs
    let limbs: Vec<u64> = (0..count).map(|_| rng.limb()).collect();
    let negative = rng.next_u64() & 1 == 1;
    let exact = exact_from_limbs(&limbs);
    let exact = if negative { exact.neg() } else { exact };
    let reference = reference_from_limbs(&limbs, negative);
    (exact, reference)
}

// ---------------------------------------------------------------------------
// Differential tests.
// ---------------------------------------------------------------------------

#[test]
fn differential_random_inputs_match_the_reference() {
    let mut rng = Lcg::new(SEED);
    for case in 0..RANDOM_PAIRS {
        let (a, ra) = random_exact(&mut rng);
        let (b, rb) = random_exact(&mut rng);
        assert_pair_agrees(&a, &ra, &b, &rb);
        assert!(
            case < RANDOM_PAIRS,
            "the case counter cannot overrun; this assertion only documents the loop bound"
        );
    }
    eprintln!("differential random pairs: {RANDOM_PAIRS} (seed {SEED:#018x})");
}

#[test]
fn differential_limb_boundaries_match_the_reference() {
    // Values around the limb boundaries, including negatives, zero and mixed
    // signs.  Each is built twice: once with `ExactInt`, once with the base-10
    // reference.
    let mut values: Vec<(ExactInt, RefInt)> = Vec::new();
    let mut push = |exact: ExactInt, reference: RefInt| values.push((exact, reference));

    push(ExactInt::zero(), RefInt::zero());
    push(ExactInt::one(), RefInt::one());
    push(ExactInt::from_i64(-1), RefInt::from_i64(-1));
    push(ExactInt::from_i64(i64::MAX), RefInt::from_i64(i64::MAX));
    push(ExactInt::from_i64(i64::MIN), RefInt::from_i64(i64::MIN));
    let pow63 = exact_pow2(63);
    let refpow63 = reference_pow2(63);
    push(pow63.sub(&ExactInt::one()), refpow63.sub(&RefInt::one()));
    push(pow63.clone(), refpow63.clone());
    push(pow63.neg(), refpow63.neg());
    let pow64 = exact_pow2(64);
    let refpow64 = reference_pow2(64);
    push(pow64.sub(&ExactInt::one()), refpow64.sub(&RefInt::one()));
    push(
        (pow64.sub(&ExactInt::one())).neg(),
        (refpow64.sub(&RefInt::one())).neg(),
    );
    push(pow64.clone(), refpow64.clone());
    push(pow64.neg(), refpow64.neg());
    push(pow64.add(&ExactInt::one()), refpow64.add(&RefInt::one()));
    push(
        (pow64.add(&ExactInt::one())).neg(),
        (refpow64.add(&RefInt::one())).neg(),
    );
    let pow128 = pow64.mul(&pow64);
    let refpow128 = refpow64.mul(&refpow64);
    push(pow128.sub(&ExactInt::one()), refpow128.sub(&RefInt::one()));
    push(pow128.clone(), refpow128.clone());
    push(pow128.neg(), refpow128.neg());
    push(pow128.add(&ExactInt::one()), refpow128.add(&RefInt::one()));

    for (a, ra) in &values {
        for (b, rb) in &values {
            assert_pair_agrees(a, ra, b, rb);
        }
    }
    eprintln!(
        "limb-boundary pairs: {} (values: {})",
        values.len() * values.len(),
        values.len()
    );
}

// ---------------------------------------------------------------------------
// Algebraic properties.
// ---------------------------------------------------------------------------

#[test]
fn the_algebraic_properties_hold() {
    let mut rng = Lcg::new(SEED ^ 0xA5A5_A5A5_A5A5_A5A5);
    for _ in 0..RANDOM_TRIPLES {
        let (a, _) = random_exact(&mut rng);
        let (b, _) = random_exact(&mut rng);
        let (c, _) = random_exact(&mut rng);

        assert_eq!(
            a.add(&b).add(&c),
            a.add(&b.add(&c)),
            "addition is associative"
        );
        assert_eq!(
            a.mul(&b).mul(&c),
            a.mul(&b.mul(&c)),
            "multiplication is associative"
        );
        assert_eq!(
            a.mul(&b.add(&c)),
            a.mul(&b).add(&a.mul(&c)),
            "multiplication distributes over addition on the left"
        );
        assert_eq!(
            a.add(&b).mul(&c),
            a.mul(&c).add(&b.mul(&c)),
            "multiplication distributes over addition on the right"
        );
        assert_eq!(a.neg().neg(), a, "negation is an involution");
        assert!(a.sub(&a).is_zero(), "a - a is zero");
        assert_eq!(a.add(&a.neg()), ExactInt::zero(), "a + (-a) is zero");
        assert_eq!(
            a.cmp(&b).reverse(),
            b.cmp(&a),
            "cmp is antisymmetric under reversal"
        );
    }
    eprintln!(
        "algebraic triples: {RANDOM_TRIPLES} (seed {:#018x})",
        SEED ^ 0xA5A5_A5A5_A5A5_A5A5
    );
}

// ---------------------------------------------------------------------------
// Adversarial carry/borrow chains.
// ---------------------------------------------------------------------------

#[test]
fn adversarial_carry_and_borrow_chains_agree() {
    // All-ones limbs: B^k - 1.  Adding one overflows into a fresh limb;
    // subtracting one borrows through every limb.
    for limb_count in 1..=5 {
        let bound = 64 * limb_count;
        let all_ones = exact_pow2(bound).sub(&ExactInt::one());
        let reference_all_ones = reference_pow2(bound).sub(&RefInt::one());
        assert_eq!(format!("{all_ones}"), reference_all_ones.to_decimal());

        let plus_one = all_ones.add(&ExactInt::one());
        assert_eq!(
            format!("{plus_one}"),
            reference_pow2(bound).to_decimal(),
            "B^{bound} - 1 + 1 does not agree"
        );

        let minus_one = all_ones.sub(&ExactInt::one());
        assert_eq!(
            format!("{minus_one}"),
            reference_all_ones.sub(&RefInt::one()).to_decimal(),
            "B^{bound} - 1 - 1 does not agree"
        );

        // Multiplying an all-ones value by itself exercises the full
        // schoolbook carry chain.
        assert_eq!(
            format!("{}", all_ones.mul(&all_ones)),
            reference_all_ones.mul(&reference_all_ones).to_decimal(),
            "(B^{bound} - 1)^2 does not agree"
        );
    }

    // Single-limb overflow: the largest u64 plus one is exactly B.
    let max_limb = ExactInt::from_u128(u64::MAX as u128);
    assert_eq!(max_limb.add(&ExactInt::one()), exact_pow2(64));
    assert_eq!(
        max_limb.mul(&max_limb),
        exact_pow2(128).sub(&exact_pow2(65)).add(&ExactInt::one()),
        "(B - 1)^2 = B^2 - 2B + 1"
    );

    // Alternating signs: a long signed carry/borrow chain with no zero in the
    // middle.  The reference must agree at every step.
    let mut exact = ExactInt::zero();
    let mut reference = RefInt::zero();
    for step in 0..40usize {
        let term = exact_pow2(step * 7 + 1).add(&ExactInt::from_u128(u64::MAX as u128));
        let reference_term = reference_pow2(step * 7 + 1).add(&RefInt::from_u128(u64::MAX as u128));
        if step % 2 == 0 {
            exact = exact.add(&term);
            reference = reference.add(&reference_term);
        } else {
            exact = exact.sub(&term);
            reference = reference.sub(&reference_term);
        }
        assert_eq!(
            format!("{exact}"),
            reference.to_decimal(),
            "alternating chain diverges at step {step}"
        );
    }
}

// ---------------------------------------------------------------------------
// Huge coefficient: B^4 through the polynomial constructor and the checker.
// ---------------------------------------------------------------------------

#[test]
fn a_huge_b_to_the_four_coefficient_agrees_between_constructor_and_checker() {
    let base = exact_pow2(64);
    let b4 = base.mul(&base).mul(&base).mul(&base); // B^4 = 2^256
    assert_eq!(b4, exact_pow2(256), "B^4 is 2^256");
    let reference_b4 = reference_pow2(256);
    assert_eq!(format!("{b4}"), reference_b4.to_decimal());

    // The polynomial constructor `B^4` and the same polynomial rebuilt from
    // exact coefficients agree: the coefficient of degree 4 is one.
    let constructed = BasePoly::base_pow(4);
    let rebuilt = BasePoly::from_exact_coeffs(vec![
        ExactInt::zero(),
        ExactInt::zero(),
        ExactInt::zero(),
        ExactInt::zero(),
        ExactInt::one(),
    ]);
    assert_eq!(constructed, rebuilt, "B^4 polynomial construction agrees");
    assert_eq!(
        constructed.coeffs().expect("B^4 is Z[B]")[4],
        ExactInt::one()
    );

    // A *coefficient* of B^4 is the huge value: the multiplier is a constant
    // polynomial whose single exact coefficient is 2^256.
    let huge = BasePoly::from_exact_coeffs(vec![b4.clone()]);
    assert_eq!(huge.coeffs().expect("a constant is Z[B]"), &[b4]);

    // The checker replays a certificate whose multiplier is exactly B^4:
    //   first  = x + t - a
    //   second = z + B^4*t - b
    // eliminating `t` with multipliers (B^4, -1).
    let mut first = LinearEquation::zero();
    first.add_term(Quantity::value("x"), BasePoly::constant(1));
    first.add_term(Quantity::value("t"), BasePoly::constant(1));
    first.add_term(Quantity::value("a"), BasePoly::constant(-1));
    let mut second = LinearEquation::zero();
    second.add_term(Quantity::value("z"), BasePoly::constant(1));
    second.add_term(Quantity::value("t"), huge.clone());
    second.add_term(Quantity::value("b"), BasePoly::constant(-1));
    let spec = ComposeSpec {
        eliminate: vec![Quantity::value("t")],
        result: Quantity::value("z"),
        base_bits: 64,
        side_conditions: vec![SideCondition::LimbBase { base_bits: 64 }],
    };
    let composition = compose(&first, &second, &spec).expect("the B^4 elimination composes");
    composition
        .certificate
        .check()
        .expect("the checker replays the B^4 certificate");
    assert_eq!(
        composition.certificate.multipliers[0], huge,
        "the reconstructed multiplier is exactly B^4"
    );
    assert_eq!(
        composition.relation.coefficient(&Quantity::value("x")),
        Some(&huge),
        "the composed relation carries the exact B^4 coefficient"
    );
}
