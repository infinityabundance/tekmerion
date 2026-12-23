//! T11.137.2: simulate the decoded ARM development `tomont_p384` routine with
//! the native decoded-code interpreter (`concrete_counterexample`) and record
//! `carry_s36` / `carry_s48` across random inputs and extremes.
//!
//! Instruction numbering is 1-based over the decoded object (the numbering
//! the s2n-bignum symbolic simulation uses for `sum_sK` / `carry_sK`):
//! instruction 36 is `adcs x6, x6, xzr`, instruction 37 is `adc x11, x11, xzr`
//! and instruction 48 is `adc x6, x6, x11`.  For an add/adc/adcs the
//! mathematical carry-out of that step is the bridge's `carry_sK` regardless
//! of the flag-writing suffix.  No kernel run; the decoded object is the
//! public development `.bench/s2n-bignum/arm/p384/bignum_tomont_p384.o`.

use std::collections::BTreeMap;
use std::path::Path;

use tekmerion::tools::big_math::BigInt;
use tekmerion::tools::concrete_counterexample as cc;
use tekmerion::tools::dev_corpus_common::Rng;
use tekmerion::tools::disasm;

const P384: &str =
    "39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319";
const DEV_OBJECT: &str = ".bench/s2n-bignum/arm/p384/bignum_tomont_p384.o";
const DEV_OBJECT_SHA256: &str = "ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da";

fn read64_output(ex: &cc::Execution, out_ptr: u64) -> BigInt {
    let mut value = BigInt::zero();
    for i in 0..6u64 {
        let limb = cc::read_memory64(&ex.memory, out_ptr + 8 * i);
        value = value.add(&BigInt::from_u128(limb as u128).shl(64 * i));
    }
    value
}

fn prefix_execute(
    routine: &cc::Routine,
    count: usize,
    regs: &[u64],
    mem: &BTreeMap<u64, u8>,
) -> cc::Execution {
    let mut prefix = routine.clone();
    prefix.ops = routine.ops[..count].to_vec();
    prefix.ops.push(cc::Op::Ret);
    cc::execute(&prefix, regs, mem, None, None).expect("prefix execution")
}

#[test]
fn decoded_tomont_p384_carry_s36_is_zero_and_carry_s48_is_recorded() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let object = root.join(DEV_OBJECT);
    if !object.is_file() {
        eprintln!("skipping: development object {DEV_OBJECT} is absent");
        return;
    }
    let sha = tekmerion::tools::sha256::hex_file(&object).expect("hash dev object");
    assert_eq!(sha, DEV_OBJECT_SHA256, "development object changed");

    let steps = disasm::disassemble(&object, None, Some("arm")).expect("disassemble");
    let lines: Vec<String> = steps
        .iter()
        .map(|s| {
            if s.operands.is_empty() {
                s.mnemonic.clone()
            } else {
                format!("{} {}", s.mnemonic, s.operands.join(", "))
            }
        })
        .collect();
    assert_eq!(lines.len(), 202);
    assert_eq!(lines[35], "adcs x6, x6, xzr");
    assert_eq!(lines[36], "adc x11, x11, xzr");
    assert_eq!(lines[47], "adc x6, x6, x11");
    assert_eq!(lines[201], "ret");
    let routine = cc::compile_routine("bignum_tomont_p384", "arm", &lines).expect("compile");

    let p = BigInt::from_decimal(P384).unwrap();
    let r = BigInt::one().shl(384);
    let two_pow_320 = BigInt::one().shl(320);
    let top_base = r.sub(&two_pow_320);
    let max = r.sub(&BigInt::one());
    let mut cases: Vec<(String, BigInt)> = vec![
        ("zero".into(), BigInt::zero()),
        ("one".into(), BigInt::one()),
        ("p-1".into(), p.sub(&BigInt::one())),
        ("p".into(), p.clone()),
        ("p+1".into(), p.add(&BigInt::one())),
        ("max/all-ones limbs".into(), max.clone()),
        ("top_limb_base".into(), top_base.clone()),
    ];
    let mut rng = Rng::new(1372);
    for i in 0..2000 {
        cases.push((format!("rand{i}"), rng.rand_below(&r)));
    }
    let span_ltp = p.sub(&top_base);
    for j in 0..500 {
        let off = rng.rand_below(&span_ltp);
        cases.push((format!("branch_ltp{j}"), top_base.add(&off)));
    }
    let span_gep = r.sub(&p);
    for j in 0..500 {
        let off = rng.rand_below(&span_gep);
        cases.push((format!("branch_gep{j}"), p.add(&off)));
    }

    let in_ptr = 0x10000u64;
    let out_ptr = 0x20000u64;
    let mut c36_count = 0u64;
    let mut c48_count = 0u64;
    let mut branch_ltp = 0u64;
    let mut branch_ltp_c48_nonzero = 0u64;
    let mut output_mismatches = 0u64;
    let mut row_mismatches = 0u64;
    for (name, a) in &cases {
        let mut mem = BTreeMap::new();
        for (i, limb) in cc::limbs_u64(a, 6).into_iter().enumerate() {
            cc::write_memory64(&mut mem, in_ptr + (8 * i) as u64, limb);
        }
        let mut regs = vec![0u64; 31];
        regs[0] = out_ptr;
        regs[1] = in_ptr;
        let ex = cc::execute(&routine, &regs, &mem, None, None).expect("full execution");
        if read64_output(&ex, out_ptr) != (r.mul(a)).floor_mod(&p) {
            output_mismatches += 1;
        }
        // carry_s36: carry-out of instruction 36 (adcs x6, x6, xzr).
        let e35 = prefix_execute(&routine, 35, &regs, &mem);
        let x6_35 = e35.registers[6];
        let c35 = e35.flags["C"] as u64;
        let e36 = prefix_execute(&routine, 36, &regs, &mem);
        let c36 = e36.flags["C"] as u64;
        let s36 = e36.registers[6];
        if (u128::from(c36) << 64) + (s36 as u128) != (x6_35 as u128) + (c35 as u128) {
            row_mismatches += 1;
        }
        // carry_s48: mathematical carry-out of instruction 48 (adc x6,x6,x11).
        let e47 = prefix_execute(&routine, 47, &regs, &mem);
        let x6_47 = e47.registers[6];
        let x11_47 = e47.registers[11];
        let c47 = e47.flags["C"] as u64;
        let sum48 = (x6_47 as u128) + (x11_47 as u128) + (c47 as u128);
        let c48 = (sum48 >> 64) as u64;
        let s48 = sum48 as u64;
        let e48 = prefix_execute(&routine, 48, &regs, &mem);
        if e48.registers[6] != s48 {
            row_mismatches += 1;
        }
        c36_count += c36;
        c48_count += c48;
        if name.starts_with("branch_ltp") {
            branch_ltp += 1;
            if c48 != 0 {
                branch_ltp_c48_nonzero += 1;
            }
        }
    }
    println!(
        "decoded tomont_p384: cases={} outputs_ok={} c36_nonzero={} c48_ones={} branch_ltp={} branch_ltp_c48_nonzero={} row_mismatches={}",
        cases.len(),
        cases.len() as u64 - output_mismatches,
        c36_count,
        c48_count,
        branch_ltp,
        branch_ltp_c48_nonzero,
        row_mismatches
    );
    assert_eq!(output_mismatches, 0, "decoded routine output mismatches");
    assert_eq!(row_mismatches, 0, "accumulator row identity mismatches");
    assert_eq!(
        c36_count, 0,
        "carry_s36 was nonzero for {c36_count} sampled input(s); the hypothesis that it is always 0 is false on the samples"
    );
    assert_eq!(
        branch_ltp_c48_nonzero, 0,
        "carry_s48 was nonzero on the dump branch a5=max, a<p"
    );
}
