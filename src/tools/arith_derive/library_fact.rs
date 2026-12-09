//! Decoded library facts the derivation is allowed to cite.
//!
//! A fact is admitted only when its theorem exists in the stamped HOL Light
//! image or in a committed script that is kernel-checked there.  The derivation
//! records the fact by id and exact statement; it never re-states an identity as
//! a fresh axiom, and it never accepts a facts-free rewrite silently.
//!
//! T11.59.5.1: the constant-factor law over a weighted positional sum is
//! `NSUM_LMUL` (a stamped-image library lemma).  [`NSUM_LMUL_WEIGHTED`] is the
//! exact `Σ_k B^k (c·f_k) = c·Σ_k B^k f_k` instance the inner Montgomery fold
//! uses to turn `Σ_k B^k (d·m_k)` into `d·(Σ_k B^k m_k)`.  Both are checked in
//! `tools/conservation_check.ml`.
//!
//! T11.62.4 adds two facts for the Montgomery reduction's first limb (both
//! proved in `tools/conservation_check.ml`): the specification precondition
//! [`MONT_INVERSE_PRECONDITION`] (`w·n0 ≡ -1 (mod B)` normalised to
//! `(n0·w + 1) MOD B = 0`), and [`MONT_ENTRY_CARRY`], the algebraic step that
//! combines the low-add carry and the high product word into one carried value.

/// An admitted library fact: its theorem id, exact HOL statement, and where it
/// is proved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LibraryFact {
    /// The HOL theorem id (`NSUM_LMUL`).
    pub id: &'static str,
    /// The exact HOL statement, as it is admitted.
    pub statement: &'static str,
    /// The script or image that proves it.
    pub source: &'static str,
}

impl LibraryFact {
    pub const fn new(
        id: &'static str,
        statement: &'static str,
        source: &'static str,
    ) -> LibraryFact {
        LibraryFact {
            id,
            statement,
            source,
        }
    }

    /// `ID: statement`.
    pub fn render(&self) -> String {
        format!("{}: {}", self.id, self.statement)
    }
}

/// `NSUM_LMUL` — a constant factors out of a finite sum:
/// `nsum s (\x. c * f x) = c * nsum s f`.
pub const NSUM_LMUL: LibraryFact = LibraryFact::new(
    "NSUM_LMUL",
    "!f c s. nsum s (\\x. c * f(x)) = c * nsum s f",
    "HOL Light Library/iterate.ml (stamped image)",
);

/// The weighted positional instance (T11.59.5.1), proved in
/// `tools/conservation_check.ml` directly from `NSUM_LMUL`:
/// `Σ_{k<n} B^k·(c·f_k) = c·Σ_{k<n} B^k·f_k`.
pub const NSUM_LMUL_WEIGHTED: LibraryFact = LibraryFact::new(
    "NSUM_LMUL_WEIGHTED",
    "!B c n f. nsum {k | k < n} (\\k. (B EXP k) * (c * f k)) = \
     c * nsum {k | k < n} (\\k. (B EXP k) * f k)",
    "tools/conservation_check.ml (from NSUM_LMUL)",
);

/// The distributed form the Montgomery fold states, `Σ_k B^k (a·h_k)`, and the
/// factoring bridge to `a·Σ_k B^k h_k` (same theorem, reversed orientation).
pub const NSUM_FACTOR: LibraryFact = LibraryFact::new(
    "NSUM_FACTOR",
    "!B a n h. a * nsum {k | k < n} (\\k. (B EXP k) * h k) = \
     nsum {k | k < n} (\\k. (B EXP k) * (a * h k))",
    "tools/conservation_check.ml (from NSUM_LMUL)",
);

/// The factored Montgomery window fold (the inner discovery object), proved in
/// `tools/conservation_check.ml` from `RADIX_FOLD` + `NSUM_LMUL`:
/// `Σ B^k s_k + B^N c_N = Σ B^k z_k + d·(Σ B^k m_k) + c_0`.
pub const MONT_FOLD_FACTOR: LibraryFact = LibraryFact::new(
    "MONT_FOLD_FACTOR",
    "!B d n m z s c cin. 0 < B /\\ c 0 = cin /\\ \
     (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\\ \
     (!k. k < n ==> s k = (z k + d * m k + c k) MOD B) \
     ==> nsum {k | k < n} (\\k. (B EXP k) * s k) + (B EXP n) * c n \
         = nsum {k | k < n} (\\k. (B EXP k) * z k) \
           + d * nsum {k | k < n} (\\k. (B EXP k) * m k) + cin",
    "tools/conservation_check.ml (from RADIX_FOLD)",
);

/// The Montgomery inverse precondition `w·n0 ≡ -1 (mod B)` (T11.62.4.1),
/// normalised to the kernel form `(n0·w + 1) MOD B = 0`.
///
/// This is the routine's *specification* precondition: the caller supplies the
/// precomputed inverse `w`.  The kernel statement is the normalised consequence
/// proved from the congruence; it is not a theorem about the routine's code.
pub const MONT_INVERSE_PRECONDITION: LibraryFact = LibraryFact::new(
    "MONT_INVERSE_PRECONDITION",
    "!B n0 w. 0 < B /\\ (n0 * w) MOD B = (B - 1) MOD B ==> (n0 * w + 1) MOD B = 0",
    "bignum_montredc specification precondition; normalised form proved in \
     tools/conservation_check.ml",
);

/// The first-limb entry cancellation for the **truncated** decoded product
/// (T11.63.1).  The decoded `mul` keeps only the low word `q = (z0·w) MOD B`, so
/// with the discarded high word `u = (z0·w) DIV B` the machine relation is
/// `z0·w = q + B·u`, not `q = z0·w`.
///
/// Given the scaled precondition `z0 + z0·w·n0 = B·(z0·C_inv)`, the scaled
/// truncation `z0·w·n0 = q·n0 + B·(u·n0)`, the scaled carry definition
/// `B·e + B·(u·n0) = B·(z0·C_inv)`, and the decoded product split
/// `q·n0 = low + B·high`, the machine entry carry is
/// `e = z0·C_inv − u·n0` and both `z0 + q·n0 = B·e` and
/// `z0 + low + B·high = B·e` hold.  The old premise `e = z0·C_inv` is only the
/// special case `u = 0` (`z0·w < B`), which this fact does not assume.
pub const MONT_ENTRY_CARRY: LibraryFact = LibraryFact::new(
    "MONT_ENTRY_CARRY",
    "!B z0 n0 w q u cinv low high e. \
     z0 + z0 * w * n0 = B * (z0 * cinv) /\\ \
     z0 * w * n0 = q * n0 + B * (u * n0) /\\ \
     B * e + B * (u * n0) = B * (z0 * cinv) /\\ \
     q * n0 = low + B * high \
     ==> z0 + q * n0 = B * e /\\ z0 + low + B * high = B * e",
    "tools/conservation_check.ml (linear form of the truncated entry, from \
     MONT_INVERSE_PRECONDITION)",
);

/// The outer coefficient law that makes the modulus `N` a *coefficient*:
/// `N·(Σ_p B^p d_p) = Σ_p N·(B^p d_p)`, i.e. `N·Q` is linear in `Q`
/// (T11.59.5.2).  Proved in `tools/conservation_check.ml` from `NSUM_LMUL`.
pub const MONT_OUTER_LINEAR: LibraryFact = LibraryFact::new(
    "MONT_OUTER_LINEAR",
    "!B N d n. N * nsum {p | p < n} (\\p. (B EXP p) * d p) = \
     nsum {p | p < n} (\\p. N * ((B EXP p) * d p))",
    "tools/conservation_check.ml (from NSUM_LMUL)",
);
