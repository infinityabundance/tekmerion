//! Native port of `tools/carry_mask_replay.py` (T11.131.7a).
//!
//! Fast arithmetic replay of the `CARRY_MASK_VALUE` identity:
//! `(d + B - (B - 1) * c) % B == (d + c) % B`. **Not a kernel proof and not
//! on the verdict path.** The authoritative check remains
//! `tools/carry_mask_check.ml`.

fn check_case(b: u128, d: u128, c: u128) -> bool {
    let lhs = (d + b - (b - 1) * c) % b;
    let rhs = (d + c) % b;
    lhs == rhs
}

/// Deterministic 64-bit SplitMix generator used only to draw sample operands.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        SplitMix64 { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

pub fn run_cli(_argv: &[String]) -> i32 {
    let mut checked: u64 = 0;
    let mut mismatches: u64 = 0;

    for b in 2u128..=16 {
        for c in [0u128, 1] {
            for d in 0..b {
                checked += 1;
                if !check_case(b, d, c) {
                    mismatches += 1;
                    eprintln!("MISMATCH B={b} d={d} c={c}");
                }
            }
        }
    }
    let small = checked;

    let mut rng = SplitMix64::new(0x5EED_477);
    let b = 1u128 << 64;
    let n64: u64 = 200_000;
    for _ in 0..n64 {
        let c = (rng.next_u64() & 1) as u128;
        let d = rng.next_u64() as u128;
        checked += 1;
        if !check_case(b, d, c) {
            mismatches += 1;
            eprintln!("MISMATCH B=2^64 d={d} c={c}");
        }
    }

    let mut counterexample: Option<(u128, u128, u128, u128, u128)> = None;
    'outer: for b in 2u128..=16 {
        for c in [0u128, 1] {
            for d in 0..b {
                let trunc = if d > (b - 1) * c { d - (b - 1) * c } else { 0 } % b;
                let exact = (d + c) % b;
                if trunc != exact {
                    counterexample = Some((b, d, c, trunc, exact));
                    break 'outer;
                }
            }
        }
    }

    println!("carry_mask_replay: CARRY_MASK_VALUE (wrapped machine value)");
    println!("  small-B exhaustive B=2..16, c in {{0,1}}, d in [0,B): checked={small}");
    println!("  64-bit random seed=0x5EED477 cases={n64} (B=2^64, c in {{0,1}})");
    println!("  total checked={checked} mismatches={mismatches}");
    if let Some((b, d, c, lhs, rhs)) = counterexample {
        println!(
            "  note: literal truncated form (d - (B-1)*c) is false; first counterexample B={b} d={d} c={c}: {lhs} != {rhs}"
        );
    }
    println!("  NOTE: fast arithmetic replay, NOT the kernel proof; the kernel check is tools/carry_mask_check.ml.");
    if mismatches == 0 {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_identity_holds() {
        for b in 2u128..=16 {
            for c in [0u128, 1] {
                for d in 0..b {
                    assert!(check_case(b, d, c));
                }
            }
        }
        assert!(check_case(1u128 << 64, u64::MAX as u128, 1));
        assert_eq!(check_case(2, 1, 1), true);
    }
}
