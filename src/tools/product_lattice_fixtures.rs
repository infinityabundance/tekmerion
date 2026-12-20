//! Native port of `tools/product_lattice_fixtures.py` (T11.131.7a).
//!
//! Deterministic synthetic ARM64/x86_64 assembly fixtures for the
//! product-lattice recogniser. **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;

fn default_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn arm_header(symbol: &str, comments: &[&str]) -> Vec<String> {
    let mut lines: Vec<String> = comments.iter().map(|c| format!("// {c}")).collect();
    lines.extend([
        String::new(),
        ".text".to_string(),
        ".balign 4".to_string(),
        format!(".globl {symbol}"),
        format!(".type {symbol}, %function"),
        format!("{symbol}:"),
    ]);
    lines
}

fn arm_footer(symbol: &str) -> Vec<String> {
    vec![
        "ret".to_string(),
        format!(".size {symbol}, .-{symbol}"),
        String::new(),
        ".section .note.GNU-stack,\"\",%progbits".to_string(),
        String::new(),
    ]
}

fn py_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

fn xref(ptr: &str, off: usize) -> String {
    if off == 0 {
        format!("[{ptr}]")
    } else {
        format!("[{ptr}, #0x{off:x}]")
    }
}

fn x86_mem(ptr: &str, off: usize) -> String {
    if off == 0 {
        format!("[{ptr}]")
    } else {
        format!("[{ptr}+{off}]")
    }
}

fn arm_store_all(out_ptr: &str, regs: &[String]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut i = 0usize;
    while i + 1 < regs.len() {
        lines.push(format!(
            "stp {}, {}, {}",
            regs[i],
            regs[i + 1],
            xref(out_ptr, 8 * i)
        ));
        i += 2;
    }
    if i < regs.len() {
        lines.push(format!("str {}, {}", regs[i], xref(out_ptr, 8 * i)));
    }
    lines
}

fn arm_schoolbook(
    symbol: &str,
    n: usize,
    alloc: &str,
    swap_roles: bool,
    omit: &[(usize, usize)],
    duplicate: &[(usize, usize)],
    omit_umulh: &[(usize, usize)],
) -> String {
    let (out_ptr, a_ptr, b_ptr, t_regs, a_reg, b_reg, lo, hi, carry) = if alloc == "A" {
        (
            "x0",
            "x1",
            "x2",
            (0..2 * n)
                .map(|i| format!("x{}", 10 + i))
                .collect::<Vec<_>>(),
            "x4",
            "x5",
            "x6",
            "x7",
            "x8",
        )
    } else {
        (
            "x1",
            "x2",
            "x0",
            (0..2 * n)
                .map(|i| format!("x{}", 16 + i))
                .collect::<Vec<_>>(),
            "x3",
            "x4",
            "x5",
            "x6",
            "x8",
        )
    };
    let mut lines = arm_header(
        symbol,
        &[
            &format!(
                "Private synthetic schoolbook product (n={n}, alloc={alloc}, swap={}).",
                py_bool(swap_roles)
            ),
            "z[0..2n-1] = a*b (full 2n-limb product) or structural negative variant.",
        ],
    );
    for r in &t_regs {
        lines.push(format!("mov {r}, xzr"));
    }
    for outer in 0..n {
        if !swap_roles {
            lines.push(format!("ldr {b_reg}, {}", xref(b_ptr, 8 * outer)));
        } else {
            lines.push(format!("ldr {a_reg}, {}", xref(a_ptr, 8 * outer)));
        }
        lines.push(format!("mov {carry}, xzr"));
        for inner in 0..n {
            if omit.contains(&(outer, inner)) {
                continue;
            }
            if !swap_roles {
                lines.push(format!("ldr {a_reg}, {}", xref(a_ptr, 8 * inner)));
            } else {
                lines.push(format!("ldr {b_reg}, {}", xref(b_ptr, 8 * inner)));
            }
            lines.push(format!("mul {lo}, {a_reg}, {b_reg}"));
            if !omit_umulh.contains(&(outer, inner)) {
                lines.push(format!("umulh {hi}, {a_reg}, {b_reg}"));
            }
            if duplicate.contains(&(outer, inner)) {
                lines.push(format!("mul {lo}, {a_reg}, {b_reg}"));
                if !omit_umulh.contains(&(outer, inner)) {
                    lines.push(format!("umulh {hi}, {a_reg}, {b_reg}"));
                }
            }
            lines.push(format!("adds {lo}, {lo}, {carry}"));
            lines.push(format!("adcs {hi}, {hi}, xzr"));
            lines.push(format!("adds {lo}, {lo}, {}", t_regs[outer + inner]));
            lines.push(format!("adcs {hi}, {hi}, xzr"));
            lines.push(format!("mov {}, {lo}", t_regs[outer + inner]));
            lines.push(format!("mov {carry}, {hi}"));
        }
        lines.push(format!("mov {}, {carry}", t_regs[outer + n]));
    }
    lines.extend(arm_store_all(out_ptr, &t_regs));
    lines.extend(arm_footer(symbol));
    lines.join("\n")
}

fn arm_comba(symbol: &str, n: usize) -> String {
    let (out_ptr, a_ptr, b_ptr) = ("x0", "x1", "x2");
    let (carry_lo, carry_hi) = ("x10", "x11");
    let (acc0, acc1, acc2) = ("x12", "x13", "x14");
    let (a_reg, b_reg, lo, hi) = ("x4", "x5", "x6", "x7");
    let mut lines = arm_header(
        symbol,
        &[
            &format!("Private synthetic Comba diagonal-major product (n={n})."),
            "z[0..2n-1] = a*b; diagonal terms accumulated before carry export.",
        ],
    );
    lines.push(format!("mov {carry_lo}, xzr"));
    lines.push(format!("mov {carry_hi}, xzr"));
    for k in 0..2 * n - 1 {
        lines.push(format!("mov {acc0}, {carry_lo}"));
        lines.push(format!("mov {acc1}, {carry_hi}"));
        lines.push(format!("mov {acc2}, xzr"));
        let lo_i = if k + 1 > n { k + 1 - n } else { 0 };
        let hi_i = if k < n - 1 { k } else { n - 1 };
        for i in lo_i..=hi_i {
            let j = k - i;
            lines.push(format!("ldr {a_reg}, {}", xref(a_ptr, 8 * i)));
            lines.push(format!("ldr {b_reg}, {}", xref(b_ptr, 8 * j)));
            lines.push(format!("mul {lo}, {a_reg}, {b_reg}"));
            lines.push(format!("umulh {hi}, {a_reg}, {b_reg}"));
            lines.push(format!("adds {acc0}, {acc0}, {lo}"));
            lines.push(format!("adcs {acc1}, {acc1}, {hi}"));
            lines.push(format!("adc {acc2}, {acc2}, xzr"));
        }
        lines.push(format!("str {acc0}, {}", xref(out_ptr, 8 * k)));
        lines.push(format!("mov {carry_lo}, {acc1}"));
        lines.push(format!("mov {carry_hi}, {acc2}"));
    }
    lines.push(format!(
        "str {carry_lo}, {}",
        xref(out_ptr, 8 * (2 * n - 1))
    ));
    lines.extend(arm_footer(symbol));
    lines.join("\n")
}

fn arm_independent_carry(symbol: &str, n: usize) -> String {
    assert_eq!(n, 3);
    let (out_ptr, a_ptr, b_ptr) = ("x0", "x1", "x2");
    let (a_reg, b_reg, lo, hi, carry) = ("x3", "x4", "x5", "x6", "x7");
    let rows: Vec<Vec<String>> = (0..n)
        .map(|r| {
            (0..n + 1)
                .map(|j| format!("x{}", 9 + r * (n + 1) + j))
                .collect()
        })
        .collect();
    let t_regs: Vec<String> = (0..2 * n).map(|k| format!("x{}", 21 + k)).collect();
    let mut lines = arm_header(
        symbol,
        &[
            &format!("Private synthetic independent-carry product (n={n})."),
            "Each row computes a disjoint partial accumulator; rows are merged",
            "into the output only after the last product.",
        ],
    );
    for r in 0..n {
        for reg in &rows[r] {
            lines.push(format!("mov {reg}, xzr"));
        }
    }
    for r in 0..n {
        lines.push(format!("ldr {b_reg}, {}", xref(b_ptr, 8 * r)));
        lines.push(format!("mov {carry}, xzr"));
        for j in 0..n {
            lines.push(format!("ldr {a_reg}, {}", xref(a_ptr, 8 * j)));
            lines.push(format!("mul {lo}, {a_reg}, {b_reg}"));
            lines.push(format!("umulh {hi}, {a_reg}, {b_reg}"));
            lines.push(format!("adds {lo}, {lo}, {carry}"));
            lines.push(format!("adcs {hi}, {hi}, xzr"));
            lines.push(format!("adds {lo}, {lo}, {}", rows[r][j]));
            lines.push(format!("adcs {hi}, {hi}, xzr"));
            lines.push(format!("mov {}, {lo}", rows[r][j]));
            lines.push(format!("mov {carry}, {hi}"));
        }
        lines.push(format!("mov {}, {carry}", rows[r][n]));
    }
    for reg in &t_regs {
        lines.push(format!("mov {reg}, xzr"));
    }
    for r in 0..n {
        lines.push(format!("adds {}, {}, {}", t_regs[r], t_regs[r], rows[r][0]));
        for pos in r + 1..2 * n {
            let off = pos - r;
            let src = if off <= n {
                rows[r][off].as_str()
            } else {
                "xzr"
            };
            lines.push(format!("adcs {}, {}, {src}", t_regs[pos], t_regs[pos]));
        }
    }
    lines.extend(arm_store_all(out_ptr, &t_regs));
    lines.extend(arm_footer(symbol));
    lines.join("\n")
}

const INTERLEAVED_ORDER_N3: &[(usize, usize)] = &[
    (0, 0),
    (2, 2),
    (0, 1),
    (2, 1),
    (1, 0),
    (1, 2),
    (0, 2),
    (2, 0),
    (1, 1),
];

fn arm_add_word_at(
    lines: &mut Vec<String>,
    lo: &str,
    hi: &str,
    t_regs: &[String],
    k: usize,
    n: usize,
) {
    lines.push(format!("adds {}, {}, {lo}", t_regs[k], t_regs[k]));
    lines.push(format!("adcs {}, {}, {hi}", t_regs[k + 1], t_regs[k + 1]));
    for pos in k + 2..2 * n {
        lines.push(format!("adcs {}, {}, xzr", t_regs[pos], t_regs[pos]));
    }
}

fn arm_interleaved(symbol: &str, n: usize) -> String {
    assert_eq!(n, 3);
    let (out_ptr, a_ptr, b_ptr) = ("x0", "x1", "x2");
    let t_regs: Vec<String> = (0..2 * n).map(|i| format!("x{}", 10 + i)).collect();
    let (a_reg, b_reg, lo, hi) = ("x4", "x5", "x6", "x7");
    let mut lines = arm_header(
        symbol,
        &[
            &format!("Private synthetic interleaved product (n={n})."),
            "Products are issued in a non-row/non-diagonal order and each term",
            "is immediately folded into the shared accumulator with carry export.",
        ],
    );
    for r in &t_regs {
        lines.push(format!("mov {r}, xzr"));
    }
    for (i, j) in INTERLEAVED_ORDER_N3 {
        lines.push(format!("ldr {a_reg}, {}", xref(a_ptr, 8 * i)));
        lines.push(format!("ldr {b_reg}, {}", xref(b_ptr, 8 * j)));
        lines.push(format!("mul {lo}, {a_reg}, {b_reg}"));
        lines.push(format!("umulh {hi}, {a_reg}, {b_reg}"));
        arm_add_word_at(&mut lines, lo, hi, &t_regs, i + j, n);
    }
    lines.extend(arm_store_all(out_ptr, &t_regs));
    lines.extend(arm_footer(symbol));
    lines.join("\n")
}

fn arm_square(
    symbol: &str,
    n: usize,
    double_cross: bool,
    ordered: bool,
    omit: &[(usize, usize)],
) -> String {
    assert_eq!(n, 3);
    let (out_ptr, x_ptr) = ("x0", "x1");
    let t_regs: Vec<String> = (0..2 * n).map(|i| format!("x{}", 10 + i)).collect();
    let (a_reg, b_reg, lo, hi) = ("x4", "x5", "x6", "x7");
    let mut lines = arm_header(
        symbol,
        &[
            &format!(
                "Private synthetic square product (n={n}, doubled={}, ordered={}).",
                py_bool(double_cross),
                py_bool(ordered)
            ),
            "Diagonal terms appear once and cross terms are doubled.",
        ],
    );
    for r in &t_regs {
        lines.push(format!("mov {r}, xzr"));
    }
    let terms: Vec<(usize, usize)> = if ordered {
        (0..n).flat_map(|i| (0..n).map(move |j| (i, j))).collect()
    } else {
        (0..n).flat_map(|i| (i..n).map(move |j| (i, j))).collect()
    };
    for (i, j) in terms {
        if omit.contains(&(i, j)) {
            continue;
        }
        lines.push(format!("ldr {a_reg}, {}", xref(x_ptr, 8 * i)));
        lines.push(format!("ldr {b_reg}, {}", xref(x_ptr, 8 * j)));
        lines.push(format!("mul {lo}, {a_reg}, {b_reg}"));
        lines.push(format!("umulh {hi}, {a_reg}, {b_reg}"));
        let reps = if ordered {
            1
        } else if i == j {
            1
        } else if double_cross {
            2
        } else {
            1
        };
        for _ in 0..reps {
            arm_add_word_at(&mut lines, lo, hi, &t_regs, i + j, n);
        }
    }
    lines.extend(arm_store_all(out_ptr, &t_regs));
    lines.extend(arm_footer(symbol));
    lines.join("\n")
}

fn x86_schoolbook(symbol: &str, n: usize) -> String {
    let (out_ptr, a_ptr, b_ptr) = ("rdi", "rsi", "rcx");
    let t_regs: Vec<String> = (0..2 * n).map(|i| format!("r{}", 10 + i)).collect();
    let mut lines = vec![
        format!("// Private synthetic x86_64 schoolbook product (n={n})."),
        "// z[0..2n-1] = a*b (full 2n-limb product), System V pointers.".to_string(),
        String::new(),
        ".intel_syntax noprefix".to_string(),
        ".text".to_string(),
        ".balign 16".to_string(),
        format!(".globl {symbol}"),
        format!(".type {symbol}, @function"),
        format!("{symbol}:"),
        "endbr64".to_string(),
    ];
    for r in &t_regs {
        lines.push(format!("mov {r}, 0"));
    }
    for outer in 0..n {
        lines.push(format!("mov r8, {}", x86_mem(b_ptr, 8 * outer)));
        lines.push("mov r9, 0".to_string());
        for inner in 0..n {
            let k = outer + inner;
            lines.push(format!("mov rax, {}", x86_mem(a_ptr, 8 * inner)));
            lines.push("mul r8".to_string());
            lines.push("add rax, r9".to_string());
            lines.push("adc rdx, 0".to_string());
            lines.push(format!("add rax, {}", t_regs[k]));
            lines.push("adc rdx, 0".to_string());
            lines.push(format!("mov {}, rax", t_regs[k]));
            lines.push("mov r9, rdx".to_string());
        }
        lines.push(format!("mov {}, r9", t_regs[outer + n]));
    }
    for (idx, reg) in t_regs.iter().enumerate() {
        lines.push(format!("mov {}, {reg}", x86_mem(out_ptr, 8 * idx)));
    }
    lines.extend([
        "ret".to_string(),
        format!(".size {symbol}, .-{symbol}"),
        String::new(),
        ".section .note.GNU-stack,\"\",@progbits".to_string(),
        String::new(),
    ]);
    lines.join("\n")
}

fn simple_diagonal_only() -> String {
    let symbol = "product_neg_diagonal_only";
    let (out_ptr, a_ptr, b_ptr) = ("x0", "x1", "x2");
    let t_regs: Vec<String> = (0..6).map(|i| format!("x{}", 10 + i)).collect();
    let mut lines = arm_header(
        symbol,
        &["Negative fixture: only diagonal products a_i*b_i (non-rectangular)."],
    );
    for r in &t_regs {
        lines.push(format!("mov {r}, xzr"));
    }
    for i in 0..3 {
        lines.push(format!("ldr x4, {}", xref(a_ptr, 8 * i)));
        lines.push(format!("ldr x5, {}", xref(b_ptr, 8 * i)));
        lines.push("mul x6, x4, x5".to_string());
        lines.push("umulh x7, x4, x5".to_string());
        arm_add_word_at(&mut lines, "x6", "x7", &t_regs, 2 * i, 3);
    }
    lines.extend(arm_store_all(out_ptr, &t_regs));
    lines.extend(arm_footer(symbol));
    lines.join("\n")
}

fn simple_mixed_families() -> String {
    let symbol = "product_neg_mixed_families";
    let mut lines = arm_header(
        symbol,
        &["Negative fixture: products mix three input limb families."],
    );
    for i in 0..2 {
        lines.push(format!("ldr x4, {}", xref("x1", 8 * i)));
        lines.push(format!("ldr x5, {}", xref("x2", 8 * i)));
        lines.push(format!("ldr x6, {}", xref("x3", 8 * i)));
        lines.push("mul x7, x4, x5".to_string());
        lines.push("umulh x8, x4, x5".to_string());
    }
    lines.extend([
        "ldr x4, [x1]".to_string(),
        "ldr x6, [x3]".to_string(),
        "mul x7, x4, x6".to_string(),
        "umulh x8, x4, x6".to_string(),
        "ret".to_string(),
        format!(".size {symbol}, .-{symbol}"),
    ]);
    format!("{}\n", lines.join("\n"))
}

fn simple_noncontiguous() -> String {
    let symbol = "product_neg_noncontiguous";
    let (out_ptr, a_ptr, b_ptr) = ("x0", "x1", "x2");
    let mut lines = arm_header(
        symbol,
        &["Negative fixture: input family loads skip limb 0 (indices 1,2)."],
    );
    for (i, off) in [8usize, 16].iter().enumerate() {
        lines.push(format!("ldr x{}, {}", 4 + i, xref(a_ptr, *off)));
        lines.push(format!("ldr x{}, {}", 6 + i, xref(b_ptr, *off)));
    }
    lines.extend([
        "mul x9, x4, x6".to_string(),
        "umulh x10, x4, x6".to_string(),
        "mul x11, x5, x7".to_string(),
        "umulh x12, x5, x7".to_string(),
        format!("stp x9, x10, {}", xref(out_ptr, 0)),
        format!("stp x11, x12, {}", xref(out_ptr, 16)),
        "ret".to_string(),
        format!(".size {symbol}, .-{symbol}"),
    ]);
    format!("{}\n", lines.join("\n"))
}

fn simple_adversarial_comment() -> String {
    let symbol = "product_neg_comment_claims_product";
    let mut lines = arm_header(
        symbol,
        &[
            "Negative/adversarial fixture: comment claims a full schoolbook",
            "product of a and b, but only one product pair is computed.",
        ],
    );
    for i in 0..3 {
        lines.push(format!("ldr x{}, {}", 4 + i, xref("x1", 8 * i)));
        lines.push(format!("ldr x{}, {}", 7 + i, xref("x2", 8 * i)));
    }
    lines.extend([
        "mul x11, x4, x7".to_string(),
        "umulh x12, x4, x7".to_string(),
        format!("stp x11, x12, {}", xref("x0", 0)),
        "ret".to_string(),
        format!(".size {symbol}, .-{symbol}"),
    ]);
    format!("{}\n", lines.join("\n"))
}

pub fn build_fixtures() -> BTreeMap<String, String> {
    let mut fixtures = BTreeMap::new();
    fixtures.insert(
        "schoolbook_arm_n3.S".to_string(),
        arm_schoolbook("product_schoolbook_arm_n3", 3, "A", false, &[], &[], &[]),
    );
    fixtures.insert(
        "schoolbook_arm_n3_altreg.S".to_string(),
        arm_schoolbook(
            "product_schoolbook_arm_n3_altreg",
            3,
            "B",
            true,
            &[],
            &[],
            &[],
        ),
    );
    fixtures.insert(
        "schoolbook_arm_n4.S".to_string(),
        arm_schoolbook("product_schoolbook_arm_n4", 4, "A", false, &[], &[], &[]),
    );
    fixtures.insert(
        "comba_arm_n3.S".to_string(),
        arm_comba("product_comba_arm_n3", 3),
    );
    fixtures.insert(
        "independent_carry_arm_n3.S".to_string(),
        arm_independent_carry("product_independent_carry_arm_n3", 3),
    );
    fixtures.insert(
        "interleaved_arm_n3.S".to_string(),
        arm_interleaved("product_interleaved_arm_n3", 3),
    );
    fixtures.insert(
        "schoolbook_x86_n3.S".to_string(),
        x86_schoolbook("product_schoolbook_x86_n3", 3),
    );
    fixtures.insert(
        "square_arm_n3.S".to_string(),
        arm_square("product_square_arm_n3", 3, true, false, &[]),
    );
    fixtures.insert(
        "square_ordered_arm_n3.S".to_string(),
        arm_square("product_square_ordered_arm_n3", 3, true, true, &[]),
    );
    let neg = "negative/";
    let mut lines = arm_header(
        "product_neg_malformed",
        &["Negative: mul with missing operand."],
    );
    lines.extend([
        "ldr x4, [x1]".to_string(),
        "ldr x5, [x2]".to_string(),
        "mul x6, x4".to_string(),
        "ret".to_string(),
    ]);
    fixtures.insert(
        format!("{neg}malformed_missing_operand.S"),
        format!("{}\n", lines.join("\n")),
    );
    let mut lines = arm_header(
        "product_neg_unsupported",
        &["Negative: unsupported mnemonic."],
    );
    lines.extend([
        "ldr x4, [x1]".to_string(),
        "frobnicate x4, x5".to_string(),
        "ret".to_string(),
    ]);
    fixtures.insert(
        format!("{neg}unsupported_mnemonic.S"),
        format!("{}\n", lines.join("\n")),
    );
    let mut lines = arm_header("product_neg_unaligned", &["Negative: unaligned limb load."]);
    lines.extend(["ldr x4, [x1, #0x4]".to_string(), "ret".to_string()]);
    fixtures.insert(
        format!("{neg}unaligned_load.S"),
        format!("{}\n", lines.join("\n")),
    );
    let mut lines = arm_header(
        "product_neg_constant_mult",
        &["Negative: constant multiplier, no limb-limb product."],
    );
    lines.extend([
        "ldr x4, [x1]".to_string(),
        "ldr x5, [x1, #0x8]".to_string(),
        "ldr x6, [x1, #0x10]".to_string(),
        "mov x7, #0x3".to_string(),
        "mul x8, x4, x7".to_string(),
        "umulh x9, x4, x7".to_string(),
        "mul x8, x5, x7".to_string(),
        "umulh x9, x5, x7".to_string(),
        "mul x8, x6, x7".to_string(),
        "umulh x9, x6, x7".to_string(),
        "ret".to_string(),
    ]);
    fixtures.insert(
        format!("{neg}no_lattice_product.S"),
        format!("{}\n", lines.join("\n")),
    );
    fixtures.insert(
        format!("{neg}incomplete_missing_term.S"),
        arm_schoolbook(
            "product_neg_incomplete_missing_term",
            3,
            "A",
            false,
            &[(2, 2)],
            &[],
            &[],
        ),
    );
    fixtures.insert(
        format!("{neg}duplicate_term.S"),
        arm_schoolbook(
            "product_neg_duplicate_term",
            3,
            "A",
            false,
            &[],
            &[(2, 2)],
            &[],
        ),
    );
    fixtures.insert(
        format!("{neg}missing_high_half.S"),
        arm_schoolbook(
            "product_neg_missing_high_half",
            3,
            "A",
            false,
            &[],
            &[],
            &[(1, 1)],
        ),
    );
    fixtures.insert(format!("{neg}diagonal_only.S"), simple_diagonal_only());
    fixtures.insert(format!("{neg}mixed_families.S"), simple_mixed_families());
    fixtures.insert(
        format!("{neg}noncontiguous_family.S"),
        simple_noncontiguous(),
    );
    fixtures.insert(
        format!("{neg}square_missing_double.S"),
        arm_square("product_neg_square_missing_double", 3, false, false, &[]),
    );
    let mut lines = arm_header(
        "product_neg_position_conflict",
        &["Negative: hi product word accumulated at the lo position."],
    );
    lines.extend([
        "ldr x4, [x1]".to_string(),
        "ldr x5, [x2]".to_string(),
        "mul x6, x4, x5".to_string(),
        "umulh x7, x4, x5".to_string(),
        "mov x10, xzr".to_string(),
        "adds x10, x10, x6".to_string(),
        "adds x10, x10, x7".to_string(),
        format!("str x10, {}", xref("x0", 0)),
        "ret".to_string(),
    ]);
    fixtures.insert(
        format!("{neg}position_conflict.S"),
        format!("{}\n", lines.join("\n")),
    );
    fixtures.insert(
        format!("{neg}square_missing_cross.S"),
        arm_square(
            "product_neg_square_missing_cross",
            3,
            true,
            false,
            &[(1, 2)],
        ),
    );
    fixtures.insert(
        format!("{neg}adversarial_comment.S"),
        simple_adversarial_comment(),
    );
    fixtures
}

const USAGE: &str =
    "usage: product_lattice_fixtures [-h] [--root ROOT] [--out-dir OUT_DIR] [--check]";

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root_arg = default_root().display().to_string();
    let mut out_dir = "research/dev-corpus/product-lattice".to_string();
    let mut check = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "-h" | "--help" => {
                println!("{USAGE}");
                return 0;
            }
            "--check" => {
                check = true;
                i += 1;
            }
            "--root" | "--out-dir" => {
                let Some(value) = argv.get(i + 1) else {
                    eprintln!("{USAGE}");
                    eprintln!(
                        "product_lattice_fixtures: error: argument {arg}: expected one argument"
                    );
                    return 2;
                };
                if arg == "--root" {
                    root_arg = value.clone();
                } else {
                    out_dir = value.clone();
                }
                i += 2;
            }
            _ => {
                if let Some(value) = arg.strip_prefix("--root=") {
                    root_arg = value.to_string();
                    i += 1;
                } else if let Some(value) = arg.strip_prefix("--out-dir=") {
                    out_dir = value.to_string();
                    i += 1;
                } else {
                    eprintln!("{USAGE}");
                    eprintln!("product_lattice_fixtures: error: unrecognized arguments: {arg}");
                    return 2;
                }
            }
        }
    }
    let root = gov_util::realpath_py(Path::new(&root_arg));
    let target_root = root.join(&out_dir);
    let fixtures = build_fixtures();
    let mut stale = Vec::new();
    for (rel, content) in &fixtures {
        let target = target_root.join(rel);
        let data = content.as_bytes();
        if check {
            let matches = fs::read(&target)
                .map(|bytes| bytes == data)
                .unwrap_or(false);
            if !matches {
                stale.push(rel.clone());
            }
        } else {
            if let Some(parent) = target.parent() {
                if let Err(error) = fs::create_dir_all(parent) {
                    eprintln!(
                        "product_lattice_fixtures: cannot create {}: {error}",
                        parent.display()
                    );
                    return 1;
                }
            }
            if let Err(error) = fs::write(&target, data) {
                eprintln!(
                    "product_lattice_fixtures: cannot write {}: {error}",
                    target.display()
                );
                return 1;
            }
        }
    }
    if check {
        if !stale.is_empty() {
            eprintln!("product_lattice_fixtures: STALE: {}", stale.join(", "));
            return 1;
        }
        println!("product_lattice_fixtures: OK ({} fixtures)", fixtures.len());
        return 0;
    }
    println!(
        "product_lattice_fixtures: wrote {} fixtures under {out_dir}",
        fixtures.len()
    );
    0
}
