//! Structure-dispatch tests: the classifier, its route table, and the
//! no-name/no-constant contract.
//!
//! The real-object cases read the decoded instruction stream only. They use no
//! proof file, no corpus entry and no environment switch.

use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm;
use tekmerion::tools::emit;
use tekmerion::tools::emit::shape::{self, Class, MulClass, Shape};
use tekmerion::tools::guard::{self, GuardPolicy, Mode};
use tekmerion::tools::json;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bench_object(dir: &str, base: &str) -> PathBuf {
    repo()
        .join(".bench/s2n-bignum/arm")
        .join(dir)
        .join(format!("{base}.o"))
}

fn classify_path(path: &Path) -> Option<Shape> {
    if !path.is_file() {
        return None;
    }
    let steps = disasm::disassemble(path, None, None).expect("disassemble");
    Some(shape::classify(&steps))
}

#[test]
fn the_doubling_postcondition_is_parsed_by_the_emitter() {
    let path = repo().join(".bench/problems.json");
    if !path.is_file() {
        eprintln!("skip: {} is absent", path.display());
        return;
    }
    let corpus = json::parse(&fs::read(&path).unwrap()).unwrap();
    let rows = [
        (
            "arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT",
            "p_25519",
        ),
        ("arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT", "p_256"),
        (
            "arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT",
            "p_256k1",
        ),
        ("arm.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT", "p_384"),
        ("arm.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT", "p_521"),
        ("arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT", "p_sm2"),
    ];
    for (task, modulus) in rows {
        let query = corpus
            .get(task)
            .and_then(|entry| entry.get("query"))
            .and_then(|query| query.as_str())
            .expect("query");
        let spec = emit::parse_spec(query).expect("parse");
        assert!(
            matches!(spec.conclusion, emit::Conclusion::NatMulN { k: 2, .. }),
            "{task}"
        );
        assert_eq!(spec.conclusion.modulus(), modulus, "{task}");
    }
}

#[test]
fn the_classifier_takes_only_the_decoded_slice() {
    let _: fn(&[Step]) -> Shape = shape::classify;
}

#[test]
fn held_out_doubling_objects_classify_by_shape() {
    let rows = [
        ("curve25519", "bignum_double_p25519", Class::D1, 4),
        ("p256", "bignum_double_p256", Class::D2, 4),
        ("secp256k1", "bignum_double_p256k1", Class::D3, 4),
        ("p384", "bignum_double_p384", Class::D2, 6),
        ("p521", "bignum_double_p521", Class::D4, 9),
        ("sm2", "bignum_double_sm2", Class::D2, 4),
    ];
    let mut seen = 0;
    for (dir, base, expected, limbs) in rows {
        let path = bench_object(dir, base);
        let shape = match classify_path(&path) {
            Some(shape) => shape,
            None => {
                eprintln!("skip: {} is absent", path.display());
                continue;
            }
        };
        println!(
            "CLASSIFIED {}/{}.o class={} correction={} selector={} operands={} limbs={} reason={}",
            dir,
            base,
            shape.class.token(),
            shape.correction,
            shape.selector,
            shape.operands,
            shape.limbs,
            shape.reason
        );
        assert_eq!(shape.class, expected, "{dir}/{base}");
        assert_eq!(shape.limbs, limbs, "{dir}/{base}");
        seen += 1;
    }
    if seen == 0 {
        eprintln!("skip: no benchmark objects present");
    }
}

#[test]
fn adjacent_shapes_are_not_forced_into_a_d_class() {
    let rows = [
        ("generic", "bignum_moddouble"),
        ("p256", "bignum_triple_p256"),
        ("secp256k1", "bignum_triple_p256k1"),
        ("p521", "bignum_triple_p521"),
        ("p256", "bignum_half_p256"),
        ("secp256k1", "bignum_half_p256k1"),
    ];
    for (dir, base) in rows {
        let path = bench_object(dir, base);
        let shape = match classify_path(&path) {
            Some(shape) => shape,
            None => continue,
        };
        println!(
            "ADJACENT {}/{}.o class={} reason={}",
            dir,
            base,
            shape.class.token(),
            shape.reason
        );
        assert_eq!(shape.class, Class::Unknown, "{dir}/{base}");
        assert!(!shape.reason.is_empty(), "{dir}/{base}");
        assert!(shape.route().is_none(), "{dir}/{base}");
    }
}

const ROUTINE_BASENAMES: &[&str] = &[
    "bignum_double_p25519",
    "bignum_double_p256",
    "bignum_double_p256k1",
    "bignum_double_p384",
    "bignum_double_p521",
    "bignum_double_sm2",
];

const THEOREM_PREFIXES: &[&str] = &[
    "BIGNUM_DOUBLE_P25519",
    "BIGNUM_DOUBLE_P256",
    "BIGNUM_DOUBLE_P256K1",
    "BIGNUM_DOUBLE_P384",
    "BIGNUM_DOUBLE_P521",
    "BIGNUM_DOUBLE_SM2",
];

const FAMILY_TOKENS: &[&str] = &["p25519", "p256", "p256k1", "p384", "p521", "sm2"];

const FIELD_LITERALS: &[&str] = &[
    "57896044618658097711785492504343953926634992332820282019728792003956564819949",
    "115792089210356248762697446949407573530086143415290314195533631308867097853951",
    "0xfffffffffffffffffffffffffffffffffffffffffffffffffffffffefffffc2f",
    "39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319",
    "6864797660130609714981900799081393217269435300143305409394463459185543183397656052122559640661454554977296311391480858037121987999716643812574028291115057151",
    "0xfffffffeffffffffffffffffffffffffffffffff00000000ffffffffffffffff",
];

const FORBIDDEN_WORDS: &[&str] = &[
    "task",
    "family",
    "theorem",
    "human-baseline",
    "proofs/",
    ".ml",
    "TEKMERION",
    "ALG_CLOSE",
];

#[test]
fn the_classifier_source_names_no_routine_and_no_field_constant() {
    let src = fs::read_to_string(repo().join("src/tools/shape.rs")).expect("read classifier");
    let low = src.to_lowercase();
    for token in ROUTINE_BASENAMES {
        assert!(
            !low.contains(&token.to_lowercase()),
            "classifier source names {token:?}"
        );
    }
    for token in THEOREM_PREFIXES {
        assert!(
            !low.contains(&token.to_lowercase()),
            "classifier source names {token:?}"
        );
    }
    for token in FAMILY_TOKENS {
        assert!(
            !low.contains(&token.to_lowercase()),
            "classifier source names {token:?}"
        );
    }
    for token in FIELD_LITERALS {
        assert!(
            !low.contains(&token.to_lowercase()),
            "classifier source contains a field literal"
        );
    }
    for word in FORBIDDEN_WORDS {
        assert!(
            !low.contains(&word.to_lowercase()),
            "classifier source contains {word:?}"
        );
    }
}

#[test]
fn the_route_table_names_no_routine_and_no_field_constant() {
    for route in shape::ROUTE_TABLE {
        for field in [route.class, route.entry, route.goal_op] {
            let low = field.to_lowercase();
            for token in ROUTINE_BASENAMES {
                assert!(!low.contains(&token.to_lowercase()), "{field:?}");
            }
            for token in THEOREM_PREFIXES {
                assert!(!low.contains(&token.to_lowercase()), "{field:?}");
            }
            for token in FAMILY_TOKENS {
                assert!(!low.contains(&token.to_lowercase()), "{field:?}");
            }
            for token in FIELD_LITERALS {
                assert!(!low.contains(&token.to_lowercase()), "{field:?}");
            }
        }
    }
}

#[test]
fn the_recognised_classes_are_routed() {
    assert_eq!(
        shape::route_for(Class::D1).map(|r| r.entry),
        Some("BRIDGE_ADD_REF_ALG_TAC")
    );
    for class in [Class::D2, Class::D3, Class::D4] {
        assert_eq!(
            shape::route_for(class).map(|r| r.entry),
            Some("BRIDGE_ADD_REF_TAC"),
            "{}",
            class.token()
        );
    }
    assert!(shape::route_for(Class::Unknown).is_none());
}

#[test]
fn the_folded_additive_close_does_not_require_distinct_operands() {
    let src = fs::read_to_string(repo().join("tools/bridge.ml")).expect("read close");
    let plan = src
        .split("let bridge_add_residue_plan")
        .nth(1)
        .expect("plan")
        .split("let bridge_add_residue_dispatch")
        .next()
        .expect("plan end");
    let low = plan.to_lowercase();
    assert!(plan.contains("let hm = bound mt and hn = bound nt"));
    assert!(!low.contains("distinct"));
    assert!(!plan.contains("mt <> nt"));
}

// --- multiplication slice: schoolbook vs Karatsuba -----------------------

fn steps_of(dir: &str, base: &str) -> Option<Vec<Step>> {
    let path = bench_object(dir, base);
    if !path.is_file() {
        return None;
    }
    Some(disasm::disassemble(&path, None, None).expect("disassemble"))
}

#[test]
fn schoolbook_square_is_recognised_by_its_decoded_relations() {
    let alt = match steps_of("fastmul", "bignum_sqr_4_8_alt") {
        Some(s) => s,
        None => {
            eprintln!("skip: bignum_sqr_4_8_alt.o absent");
            return;
        }
    };
    assert_eq!(shape::classify_mul(&alt), MulClass::Schoolbook);

    // The sibling Karatsuba object is refused for the relations it has, each
    // of which is outside the unsigned column-sum engine.
    if let Some(kar) = steps_of("fastmul", "bignum_sqr_4_8") {
        let class = shape::classify_mul(&kar);
        assert!(!class.is_schoolbook(), "Karatsuba must not be schoolbook");
        assert!(
            matches!(
                class,
                MulClass::Other("widen-multiply")
                    | MulClass::Other("borrow-chain")
                    | MulClass::Other("shifted-accumulate")
                    | MulClass::Other("sign-or-select-correction")
                    | MulClass::Other("sign-extraction")
            ),
            "expected a named structural reason, got {class:?}"
        );
    }
}

#[test]
fn the_schoolbook_square_routes_and_the_karatsuba_square_refuses() {
    // The decision is on the decoded object, so a Develop policy (no held-out
    // manifest) is enough to reach `build_arm`.
    let policy = GuardPolicy::new(Mode::Develop, None, &repo(), &guard::default_held_out())
        .expect("develop policy");
    let alt = "arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT";
    let info = match emit::build_arm("sqr", alt, &policy, &repo()) {
        Ok(info) => info,
        Err(e) => {
            eprintln!("skip: corpus or object absent ({e})");
            return;
        }
    };
    assert!(info.tactic.contains("TEKMERION_ARM_ACCSTEPS_TAC"), "{}", info.tactic);
    assert!(info.tactic.contains("REAL_ARITH_TAC"), "{}", info.tactic);
    assert!(info.tactic.contains("EXPAND_TAC \"a\""), "{}", info.tactic);
    assert!(info.accumulate.contains(&2) && info.accumulate.contains(&3));

    let kar = "arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT";
    let err = match emit::build_arm("sqr", kar, &policy, &repo()) {
        Ok(_) => panic!("Karatsuba must be refused"),
        Err(e) => e,
    };
    assert!(
        err.to_string().contains("not schoolbook-shaped"),
        "{err}"
    );
}

/// The real `.o` files of the fastmul family, keyed by
/// `(base, op, digits, executed_steps)`.  `digits` is the number of limbs in
/// each input (the result is twice that); `executed_steps` is the queried
/// `(end - entry) / 4` span, which differs from the instruction count when a
/// prologue is skipped or an epilogue is excluded.
const SCHOOLBOOK_ALT: &[(&str, &str, usize, usize)] = &[
    ("bignum_sqr_4_8_alt", "sqr", 4, 49),
    ("bignum_mul_4_8_alt", "mul", 4, 71),
    ("bignum_sqr_6_12_alt", "sqr", 6, 99),
    ("bignum_mul_6_12_alt", "mul", 6, 155),
    ("bignum_sqr_8_16_alt", "sqr", 8, 166),
    ("bignum_mul_8_16_alt", "mul", 8, 271),
];

/// The non-`alt` siblings are Karatsuba / recursive; none may classify as
/// schoolbook.
const KARATSUBA_SIBLINGS: &[&str] = &[
    "bignum_sqr_4_8",
    "bignum_mul_4_8",
    "bignum_sqr_6_12",
    "bignum_mul_6_12",
    "bignum_sqr_8_16",
    "bignum_mul_8_16",
];

#[test]
fn every_schoolbook_alt_object_is_classified_by_its_relations() {
    let mut seen = 0;
    for (base, _, _, _) in SCHOOLBOOK_ALT {
        let Some(steps) = steps_of("fastmul", base) else {
            continue;
        };
        assert_eq!(shape::classify_mul(&steps), MulClass::Schoolbook, "{base}");
        seen += 1;
    }
    assert!(seen > 0, "no fastmul objects present");
}

#[test]
fn every_karatsuba_sibling_is_refused_on_its_relations() {
    let mut seen = 0;
    for base in KARATSUBA_SIBLINGS {
        let Some(steps) = steps_of("fastmul", base) else {
            continue;
        };
        let class = shape::classify_mul(&steps);
        assert!(!class.is_schoolbook(), "{base} must not be schoolbook");
        assert!(
            matches!(class, MulClass::Other(reason) if reason != "no-partial-product"),
            "{base}: expected a named structural reason, got {class:?}"
        );
        seen += 1;
    }
    assert!(seen > 0, "no fastmul objects present");
}

/// A coarse structural well-formedness check standing in for the evaluator's
/// `unit -> tactic` compile: balanced delimiters in the emitted tactic text.
fn assert_balanced(text: &str) {
    let mut stack = Vec::new();
    let mut in_string = false;
    let mut escaped = false;
    for c in text.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '(' | '[' | '{' => stack.push(c),
            ')' | ']' | '}' => {
                let open = stack.pop().expect("unbalanced closing delimiter");
                let ok = matches!((open, c), ('(', ')') | ('[', ']') | ('{', '}'));
                assert!(ok, "mismatched delimiter {open} vs {c}");
            }
            _ => {}
        }
    }
    assert!(stack.is_empty(), "unclosed delimiters: {stack:?}");
    assert!(!in_string, "unterminated string literal");
}

#[test]
fn every_schoolbook_alt_size_emits_a_well_formed_column_sum_answer() {
    // The decision is on the decoded object, so a Develop policy (no held-out
    // manifest) is enough to reach `build_arm`.
    let policy = GuardPolicy::new(Mode::Develop, None, &repo(), &guard::default_held_out())
        .expect("develop policy");
    let mut built = 0;
    for (base, op, _digits, executed) in SCHOOLBOOK_ALT {
        if !bench_object("fastmul", base).is_file() {
            continue;
        }
        let task = format!("arm.{base}.{}_CORRECT", base.to_uppercase());
        let info = emit::build_arm(op, &task, &policy, &repo())
            .unwrap_or_else(|e| panic!("{task}: {e}"));
        let t = &info.tactic;
        assert!(t.contains("ACCSTEPS_TAC"), "{base}: {t}");
        assert!(
            t.contains(&format!("(1--{executed})")),
            "{base}: expected the queried {executed}-step span: {t}"
        );
        assert!(info.last == *executed, "{base}: last={} executed={executed}", info.last);
        assert!(t.contains("ACCUMULATOR_POP_ASSUM_LIST"), "{base}: {t}");
        assert!(t.contains("DECARRY_RULE"), "{base}: {t}");
        assert!(t.ends_with("REAL_ARITH_TAC"), "{base}: does not close with REAL_ARITH_TAC");
        // A square substitutes one operand; a product substitutes both.  The
        // shape of the tail follows the parsed conclusion, not the task id.
        if *op == "sqr" {
            assert!(t.contains("EXPAND_TAC \"a\""), "{base}: {t}");
            assert!(!t.contains("MAP_EVERY EXPAND_TAC"), "{base}: {t}");
        } else {
            assert!(
                t.contains("MAP_EVERY EXPAND_TAC [\"a\"; \"b\"]"),
                "{base}: {t}"
            );
        }
        assert_balanced(t);
        built += 1;
    }
    assert!(built > 0, "no fastmul objects present");
}

// --- x86 multiplication slice -------------------------------------------

fn x86_bench_object(dir: &str, base: &str) -> PathBuf {
    repo()
        .join(".bench/s2n-bignum/x86")
        .join(dir)
        .join(format!("{base}.o"))
}

fn x86_steps_of(dir: &str, base: &str) -> Option<Vec<Step>> {
    let path = x86_bench_object(dir, base);
    if !path.is_file() {
        return None;
    }
    Some(disasm::disassemble(&path, None, Some("x86")).expect("disassemble x86"))
}

/// `(base, op)` for the six x86 schoolbook `_alt` objects.  The op is used only
/// to build the task id in the test; the classifier reads instructions.
const X86_SCHOOLBOOK_ALT: &[(&str, &str)] = &[
    ("bignum_mul_4_8_alt", "mul"),
    ("bignum_sqr_4_8_alt", "sqr"),
    ("bignum_mul_6_12_alt", "mul"),
    ("bignum_sqr_6_12_alt", "sqr"),
    ("bignum_mul_8_16_alt", "mul"),
    ("bignum_sqr_8_16_alt", "sqr"),
];

const X86_KARATSUBA_SIBLINGS: &[&str] = &[
    "bignum_sqr_4_8",
    "bignum_mul_4_8",
    "bignum_sqr_6_12",
    "bignum_mul_6_12",
    "bignum_sqr_8_16",
    "bignum_mul_8_16",
];

#[test]
fn every_x86_schoolbook_alt_object_is_classified_by_its_relations() {
    let mut seen = 0;
    for (base, _) in X86_SCHOOLBOOK_ALT {
        let Some(steps) = x86_steps_of("fastmul", base) else {
            continue;
        };
        assert_eq!(
            shape::classify_mul_x86(&steps),
            MulClass::Schoolbook,
            "{base}"
        );
        seen += 1;
    }
    assert!(seen > 0, "no x86 fastmul objects present");
}

#[test]
fn every_x86_karatsuba_sibling_is_refused_on_its_relations() {
    let mut seen = 0;
    for base in X86_KARATSUBA_SIBLINGS {
        let Some(steps) = x86_steps_of("fastmul", base) else {
            continue;
        };
        let class = shape::classify_mul_x86(&steps);
        assert!(!class.is_schoolbook(), "{base} must not be schoolbook");
        assert!(
            matches!(class, MulClass::Other(reason) if reason != "no-partial-product"),
            "{base}: expected a named structural reason, got {class:?}"
        );
        seen += 1;
    }
    assert!(seen > 0, "no x86 fastmul objects present");
}

#[test]
fn every_x86_schoolbook_alt_size_emits_the_x86_column_sum_answer() {
    let policy = GuardPolicy::new(Mode::Develop, None, &repo(), &guard::default_held_out())
        .expect("develop policy");
    let mut built = 0;
    for (base, op) in X86_SCHOOLBOOK_ALT {
        if !x86_bench_object("fastmul", base).is_file() {
            continue;
        }
        let task = format!("x86.{base}.{}_CORRECT", base.to_uppercase());
        let info = emit::build_x86(op, &task, &policy, &repo())
            .unwrap_or_else(|e| panic!("{task}: {e}"));
        let t = &info.tactic;
        assert!(t.contains("X86_ACCSTEPS_TAC"), "{base}: {t}");
        assert!(t.contains("ACCUMULATOR_POP_ASSUM_LIST"), "{base}: {t}");
        assert!(t.contains("DECARRY_RULE"), "{base}: {t}");
        assert!(
            t.ends_with("REAL_ARITH_TAC"),
            "{base}: does not close with REAL_ARITH_TAC"
        );
        assert!(!info.accumulate.is_empty(), "{base}: empty accumulate set");
        assert!(
            info.accumulate.iter().all(|&n| n >= 1 && n <= info.last),
            "{base}: accumulate {:?} outside 1--{}",
            info.accumulate,
            info.last
        );
        if *op == "sqr" {
            assert!(t.contains("EXPAND_TAC \"a\""), "{base}: {t}");
            assert!(!t.contains("MAP_EVERY EXPAND_TAC"), "{base}: {t}");
        } else {
            assert!(
                t.contains("MAP_EVERY EXPAND_TAC [\"a\"; \"b\"]"),
                "{base}: {t}"
            );
        }
        assert_balanced(t);
        built += 1;
    }
    assert!(built > 0, "no x86 fastmul objects present");
}

#[test]
fn the_column_sum_mechanism_names_no_task_id() {
    let src = fs::read_to_string(repo().join("src/tools/emit.rs")).expect("read emit.rs");
    let start = src.find("fn schoolbook_accumulate").expect("mechanism start");
    let end = src[start..]
        .find("} else if let Some(classified) = classified {")
        .map(|i| start + i)
        .expect("mechanism end");
    let mechanism = &src[start..end];
    for needle in [
        "arm.bignum_",
        ".BIGNUM_",
        "bignum_sqr_",
        "bignum_mul_",
        "_4_8",
        "_6_12",
        "_8_16",
    ] {
        assert!(
            !mechanism.contains(needle),
            "the column-sum mechanism must not name {needle:?}"
        );
    }
}
