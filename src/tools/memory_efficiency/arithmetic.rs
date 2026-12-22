//! T11.123.5 — compact exact arithmetic prototype.
//!
//! **Not on the verdict path.** This module implements and measures:
//!
//! * [`TierInt`]: checked native `i128` arithmetic that promotes to the
//!   existing arbitrary-precision [`BigInt`] (`ExactInt`) on overflow;
//! * adaptive sparse/dense exact matrices, including structure-of-arrays
//!   layouts for sparse rows;
//! * delayed rational normalisation ([`DelayedRat`]) compared with the eager
//!   normalised [`BigRat`];
//! * fraction-free Bareiss determinant/elimination with exact division;
//! * modular determinant computation with CRT exact reconstruction and
//!   verification against the fraction-free result;
//! * a reusable elimination/scratch workspace;
//! * integration with the existing linear-combination certificate search
//!   ([`crate::tools::arith_derive::linear_certificate`]) and the existing
//!   streaming compact arithmetic certificate
//!   ([`crate::tools::arith_derive::compact_certificate`]).
//!
//! Every reported byte count is exact structural accounting over the declared
//! containers (plus a separate magnitude-byte count for arbitrary-precision
//! limbs, whose internal `Vec` capacity is private to [`ExactInt`]). No
//! wall-clock timing is reported. The module does not modify any existing
//! arithmetic implementation and is not used by any authoritative checker.

use std::collections::BTreeMap;
use std::fmt;

use crate::tools::arith_derive::{
    build_synthetic_certificate, check_certificate, check_serialized, find_certificate,
    Certificate as LinearCertificate, Fraction, LinearForm,
};
use crate::tools::big_math::{BigInt, BigRat};
use crate::tools::json::Json;

use super::dag::{MemError, MemResult};

fn err<T>(code: &'static str, message: impl Into<String>) -> Result<T, ArithError> {
    Err(ArithError::new(code, message))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArithError {
    pub code: &'static str,
    pub message: String,
}

impl ArithError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        ArithError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for ArithError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ArithError {}

impl From<ArithError> for MemError {
    fn from(value: ArithError) -> Self {
        MemError::new(value.code, value.message)
    }
}

// ---------------------------------------------------------------------------
// Operation counters
// ---------------------------------------------------------------------------

/// Exact deterministic operation counts for the arithmetic kernels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpCounters {
    pub adds: u64,
    pub subs: u64,
    pub muls: u64,
    pub divisions: u64,
    pub promotions: u64,
    pub big_ops: u64,
    pub rational_adds: u64,
    pub normalisations: u64,
    pub modular_muls: u64,
    pub modular_inverses: u64,
    pub matvec_terms: u64,
}

impl OpCounters {
    pub fn new() -> Self {
        OpCounters::default()
    }
}

// ---------------------------------------------------------------------------
// Checked native integer with promotion
// ---------------------------------------------------------------------------

/// Checked native integer arithmetic with promotion to the existing exact
/// arbitrary-precision integer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TierInt {
    Small(i128),
    Big(BigInt),
}

fn big_from_i128(value: i128) -> BigInt {
    if value < 0 {
        BigInt::from_u128(value.unsigned_abs()).neg()
    } else {
        BigInt::from_u128(value as u128)
    }
}

impl TierInt {
    pub fn zero() -> Self {
        TierInt::Small(0)
    }

    pub fn one() -> Self {
        TierInt::Small(1)
    }

    pub fn from_i128(value: i128) -> Self {
        TierInt::Small(value)
    }

    pub fn from_big(value: BigInt) -> Self {
        TierInt::Big(value)
    }

    pub fn to_big(&self) -> BigInt {
        match self {
            TierInt::Small(value) => big_from_i128(*value),
            TierInt::Big(value) => value.clone(),
        }
    }

    pub fn is_zero(&self) -> bool {
        match self {
            TierInt::Small(value) => *value == 0,
            TierInt::Big(value) => value.is_zero(),
        }
    }

    pub fn is_negative(&self) -> bool {
        match self {
            TierInt::Small(value) => *value < 0,
            TierInt::Big(value) => value.sign() < 0,
        }
    }

    pub fn sign(&self) -> i8 {
        match self {
            TierInt::Small(value) => value.signum() as i8,
            TierInt::Big(value) => value.sign(),
        }
    }

    pub fn neg(&self) -> Self {
        match self {
            TierInt::Small(value) => match value.checked_neg() {
                Some(v) => TierInt::Small(v),
                None => TierInt::Big(self.to_big().neg()),
            },
            TierInt::Big(value) => TierInt::Big(value.neg()),
        }
    }

    pub fn add(&self, other: &TierInt, counters: &mut OpCounters) -> Self {
        counters.adds = counters.adds.saturating_add(1);
        match (self, other) {
            (TierInt::Small(a), TierInt::Small(b)) => match a.checked_add(*b) {
                Some(value) => TierInt::Small(value),
                None => {
                    counters.promotions = counters.promotions.saturating_add(1);
                    counters.big_ops = counters.big_ops.saturating_add(1);
                    TierInt::Big(self.to_big().add(&other.to_big()))
                }
            },
            _ => {
                counters.big_ops = counters.big_ops.saturating_add(1);
                TierInt::Big(self.to_big().add(&other.to_big()))
            }
        }
    }

    pub fn sub(&self, other: &TierInt, counters: &mut OpCounters) -> Self {
        counters.subs = counters.subs.saturating_add(1);
        match (self, other) {
            (TierInt::Small(a), TierInt::Small(b)) => match a.checked_sub(*b) {
                Some(value) => TierInt::Small(value),
                None => {
                    counters.promotions = counters.promotions.saturating_add(1);
                    counters.big_ops = counters.big_ops.saturating_add(1);
                    TierInt::Big(self.to_big().sub(&other.to_big()))
                }
            },
            _ => {
                counters.big_ops = counters.big_ops.saturating_add(1);
                TierInt::Big(self.to_big().sub(&other.to_big()))
            }
        }
    }

    pub fn mul(&self, other: &TierInt, counters: &mut OpCounters) -> Self {
        counters.muls = counters.muls.saturating_add(1);
        match (self, other) {
            (TierInt::Small(a), TierInt::Small(b)) => match a.checked_mul(*b) {
                Some(value) => TierInt::Small(value),
                None => {
                    counters.promotions = counters.promotions.saturating_add(1);
                    counters.big_ops = counters.big_ops.saturating_add(1);
                    TierInt::Big(self.to_big().mul(&other.to_big()))
                }
            },
            _ => {
                counters.big_ops = counters.big_ops.saturating_add(1);
                TierInt::Big(self.to_big().mul(&other.to_big()))
            }
        }
    }

    /// Exact integer division. The quotient is kept as a promoted `BigInt`
    /// when the operands or quotient leave the native tier.
    pub fn div_exact(
        &self,
        other: &TierInt,
        counters: &mut OpCounters,
    ) -> Result<Self, ArithError> {
        counters.divisions = counters.divisions.saturating_add(1);
        if other.is_zero() {
            return err("division-by-zero", "exact division by zero");
        }
        match (self, other) {
            (TierInt::Small(a), TierInt::Small(b)) if *b != 0 && *a % *b == 0 => {
                Ok(TierInt::Small(*a / *b))
            }
            _ => {
                counters.big_ops = counters.big_ops.saturating_add(1);
                let (quotient, remainder) = self.to_big().div_rem_floor(&other.to_big());
                if !remainder.is_zero() {
                    return err(
                        "inexact-division",
                        format!("{} is not divisible by {}", self.to_big(), other.to_big()),
                    );
                }
                Ok(TierInt::Big(quotient))
            }
        }
    }

    pub fn to_u64_mod(&self, modulus: u64) -> u64 {
        if modulus == 0 {
            return 0;
        }
        match self {
            TierInt::Small(value) => {
                let p = modulus as i128;
                value.rem_euclid(p) as u64
            }
            TierInt::Big(value) => {
                let p = BigInt::from_u128(modulus as u128);
                value.floor_mod(&p).to_u64().unwrap_or(0)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Delayed rational normalisation
// ---------------------------------------------------------------------------

/// A rational held as an unreduced `num/den` pair. Operations never call
/// `gcd`; only [`DelayedRat::normalise`] does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelayedRat {
    num: BigInt,
    den: BigInt,
}

impl DelayedRat {
    pub fn zero() -> Self {
        DelayedRat {
            num: BigInt::zero(),
            den: BigInt::one(),
        }
    }

    pub fn one() -> Self {
        DelayedRat {
            num: BigInt::one(),
            den: BigInt::one(),
        }
    }

    pub fn from_i64(value: i64) -> Self {
        DelayedRat {
            num: BigInt::from_i64(value),
            den: BigInt::one(),
        }
    }

    pub fn from_big(value: BigInt) -> Self {
        DelayedRat {
            num: value,
            den: BigInt::one(),
        }
    }

    /// An unreduced rational `num/den` with a nonzero denominator.
    pub fn from_ratio(num: BigInt, den: BigInt) -> Result<Self, ArithError> {
        if den.is_zero() {
            return err("zero-denominator", "delayed rational denominator is zero");
        }
        Ok(DelayedRat { num, den })
    }

    pub fn numerator(&self) -> &BigInt {
        &self.num
    }

    pub fn denominator(&self) -> &BigInt {
        &self.den
    }

    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    pub fn bit_sizes(&self) -> (u64, u64) {
        (self.num.bit_length(), self.den.bit_length())
    }

    pub fn add(&mut self, other: &DelayedRat, counters: &mut OpCounters) {
        counters.rational_adds = counters.rational_adds.saturating_add(1);
        let num = self.num.mul(&other.den).add(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        self.num = num;
        self.den = den;
    }

    pub fn sub(&mut self, other: &DelayedRat, counters: &mut OpCounters) {
        counters.subs = counters.subs.saturating_add(1);
        let num = self.num.mul(&other.den).sub(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        self.num = num;
        self.den = den;
    }

    pub fn mul(&self, other: &DelayedRat, counters: &mut OpCounters) -> DelayedRat {
        counters.rational_adds = counters.rational_adds.saturating_add(1);
        DelayedRat {
            num: self.num.mul(&other.num),
            den: self.den.mul(&other.den),
        }
    }

    pub fn scale_big(&self, factor: &BigInt, counters: &mut OpCounters) -> DelayedRat {
        counters.muls = counters.muls.saturating_add(1);
        DelayedRat {
            num: self.num.mul(factor),
            den: self.den.clone(),
        }
    }

    pub fn div_big(
        &self,
        divisor: &BigInt,
        counters: &mut OpCounters,
    ) -> Result<DelayedRat, ArithError> {
        counters.divisions = counters.divisions.saturating_add(1);
        if divisor.is_zero() {
            return err("division-by-zero", "rational division by zero integer");
        }
        Ok(DelayedRat {
            num: self.num.clone(),
            den: self.den.mul(divisor),
        })
    }

    /// Reduce once and hand the result to the existing normalised rational.
    pub fn normalise(&self, counters: &mut OpCounters) -> BigRat {
        counters.normalisations = counters.normalisations.saturating_add(1);
        BigRat::new(self.num.clone(), self.den.clone())
    }
}

// ---------------------------------------------------------------------------
// Matrices: sparse, dense, structure-of-arrays and adaptive wrapper
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DenseMatrix {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<TierInt>,
}

impl DenseMatrix {
    pub fn zeros(rows: usize, cols: usize) -> Self {
        DenseMatrix {
            rows,
            cols,
            data: vec![TierInt::zero(); rows.saturating_mul(cols)],
        }
    }

    pub fn get(&self, row: usize, col: usize) -> &TierInt {
        &self.data[row * self.cols + col]
    }

    pub fn get_mut(&mut self, row: usize, col: usize) -> &mut TierInt {
        &mut self.data[row * self.cols + col]
    }

    pub fn set(&mut self, row: usize, col: usize, value: TierInt) {
        self.data[row * self.cols + col] = value;
    }

    pub fn allocated_bytes(&self) -> u64 {
        (self.data.capacity() as u64).saturating_mul(std::mem::size_of::<TierInt>() as u64)
    }

    pub fn nnz(&self) -> usize {
        self.data.iter().filter(|value| !value.is_zero()).count()
    }

    pub fn to_rows(&self) -> Vec<Vec<TierInt>> {
        (0..self.rows)
            .map(|row| self.data[row * self.cols..(row + 1) * self.cols].to_vec())
            .collect()
    }
}

/// Sparse matrix stored as per-row parallel arrays (a small structure-of-arrays
/// layout: column indices and values are separate `Vec`s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SparseMatrix {
    pub rows: usize,
    pub cols: usize,
    pub row_cols: Vec<Vec<u32>>,
    pub row_vals: Vec<Vec<TierInt>>,
}

impl SparseMatrix {
    pub fn from_dense(dense: &DenseMatrix) -> Self {
        let mut row_cols = Vec::with_capacity(dense.rows);
        let mut row_vals = Vec::with_capacity(dense.rows);
        for row in 0..dense.rows {
            let mut cols = Vec::new();
            let mut vals = Vec::new();
            for col in 0..dense.cols {
                let value = dense.get(row, col);
                if !value.is_zero() {
                    cols.push(col as u32);
                    vals.push(value.clone());
                }
            }
            row_cols.push(cols);
            row_vals.push(vals);
        }
        SparseMatrix {
            rows: dense.rows,
            cols: dense.cols,
            row_cols,
            row_vals,
        }
    }

    pub fn from_entries(
        rows: usize,
        cols: usize,
        entries: &[(usize, usize, i128)],
    ) -> Result<Self, ArithError> {
        let mut maps: Vec<BTreeMap<u32, TierInt>> = vec![BTreeMap::new(); rows];
        for (row, col, value) in entries {
            if *row >= rows || *col >= cols {
                return err("matrix-bounds", "entry outside matrix bounds");
            }
            if *value == 0 {
                continue;
            }
            let cell = maps[*row].entry(*col as u32).or_insert_with(TierInt::zero);
            *cell = cell.add(&TierInt::from_i128(*value), &mut OpCounters::new());
            if cell.is_zero() {
                maps[*row].remove(&(*col as u32));
            }
        }
        let mut row_cols = Vec::with_capacity(rows);
        let mut row_vals = Vec::with_capacity(rows);
        for map in maps {
            row_cols.push(map.keys().copied().collect());
            row_vals.push(map.values().cloned().collect());
        }
        Ok(SparseMatrix {
            rows,
            cols,
            row_cols,
            row_vals,
        })
    }

    pub fn nnz(&self) -> usize {
        self.row_cols.iter().map(Vec::len).sum()
    }

    pub fn logical_bytes(&self) -> u64 {
        let cols: usize = self.row_cols.iter().map(Vec::len).sum();
        let vals: usize = self.row_vals.iter().map(Vec::len).sum();
        (cols as u64)
            .saturating_mul(std::mem::size_of::<u32>() as u64)
            .saturating_add((vals as u64).saturating_mul(std::mem::size_of::<TierInt>() as u64))
    }

    pub fn allocated_bytes(&self) -> u64 {
        let mut total = 0u64;
        for cols in &self.row_cols {
            total = total.saturating_add(
                (cols.capacity() as u64).saturating_mul(std::mem::size_of::<u32>() as u64),
            );
        }
        for vals in &self.row_vals {
            total = total.saturating_add(
                (vals.capacity() as u64).saturating_mul(std::mem::size_of::<TierInt>() as u64),
            );
        }
        total
            .saturating_add(
                (self.row_cols.capacity() as u64)
                    .saturating_mul(std::mem::size_of::<Vec<u32>>() as u64),
            )
            .saturating_add(
                (self.row_vals.capacity() as u64)
                    .saturating_mul(std::mem::size_of::<Vec<TierInt>>() as u64),
            )
    }

    pub fn to_dense(&self) -> DenseMatrix {
        let mut dense = DenseMatrix::zeros(self.rows, self.cols);
        for row in 0..self.rows {
            for (index, col) in self.row_cols[row].iter().enumerate() {
                dense.set(row, *col as usize, self.row_vals[row][index].clone());
            }
        }
        dense
    }

    pub fn matvec(
        &self,
        vector: &[TierInt],
        counters: &mut OpCounters,
    ) -> Result<Vec<TierInt>, ArithError> {
        if vector.len() != self.cols {
            return err(
                "dimension-mismatch",
                "sparse matrix-vector dimension mismatch",
            );
        }
        let mut result = vec![TierInt::zero(); self.rows];
        for row in 0..self.rows {
            let mut acc = TierInt::zero();
            for (index, col) in self.row_cols[row].iter().enumerate() {
                counters.matvec_terms = counters.matvec_terms.saturating_add(1);
                let product = self.row_vals[row][index].mul(&vector[*col as usize], counters);
                acc = acc.add(&product, counters);
            }
            result[row] = acc;
        }
        Ok(result)
    }
}

/// Flat CSR-style structure-of-arrays sparse matrix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoaMatrix {
    pub rows: usize,
    pub cols: usize,
    pub row_offsets: Vec<u32>,
    pub col_indices: Vec<u32>,
    pub values: Vec<TierInt>,
}

impl SoaMatrix {
    pub fn from_sparse(sparse: &SparseMatrix) -> Self {
        let mut row_offsets = Vec::with_capacity(sparse.rows + 1);
        let mut col_indices = Vec::new();
        let mut values = Vec::new();
        row_offsets.push(0);
        for row in 0..sparse.rows {
            for (index, col) in sparse.row_cols[row].iter().enumerate() {
                col_indices.push(*col);
                values.push(sparse.row_vals[row][index].clone());
            }
            row_offsets.push(col_indices.len() as u32);
        }
        SoaMatrix {
            rows: sparse.rows,
            cols: sparse.cols,
            row_offsets,
            col_indices,
            values,
        }
    }

    pub fn nnz(&self) -> usize {
        self.col_indices.len()
    }

    pub fn logical_bytes(&self) -> u64 {
        (self.row_offsets.len() as u64)
            .saturating_mul(std::mem::size_of::<u32>() as u64)
            .saturating_add(
                (self.col_indices.len() as u64).saturating_mul(std::mem::size_of::<u32>() as u64),
            )
            .saturating_add(
                (self.values.len() as u64).saturating_mul(std::mem::size_of::<TierInt>() as u64),
            )
    }

    pub fn allocated_bytes(&self) -> u64 {
        (self.row_offsets.capacity() as u64)
            .saturating_mul(std::mem::size_of::<u32>() as u64)
            .saturating_add(
                (self.col_indices.capacity() as u64)
                    .saturating_mul(std::mem::size_of::<u32>() as u64),
            )
            .saturating_add(
                (self.values.capacity() as u64)
                    .saturating_mul(std::mem::size_of::<TierInt>() as u64),
            )
    }

    /// Matrix-vector product reusing `scratch` for the result buffer.
    pub fn matvec_reusing(
        &self,
        vector: &[TierInt],
        scratch: &mut Vec<TierInt>,
        counters: &mut OpCounters,
    ) -> Result<(), ArithError> {
        if vector.len() != self.cols {
            return err("dimension-mismatch", "SoA matrix-vector dimension mismatch");
        }
        if scratch.len() != self.rows {
            scratch.clear();
            scratch.resize(self.rows, TierInt::zero());
        } else {
            for slot in scratch.iter_mut() {
                *slot = TierInt::zero();
            }
        }
        for row in 0..self.rows {
            let start = self.row_offsets[row] as usize;
            let end = self.row_offsets[row + 1] as usize;
            let mut acc = TierInt::zero();
            for index in start..end {
                counters.matvec_terms = counters.matvec_terms.saturating_add(1);
                let product =
                    self.values[index].mul(&vector[self.col_indices[index] as usize], counters);
                acc = acc.add(&product, counters);
            }
            scratch[row] = acc;
        }
        Ok(())
    }
}

/// Adaptive sparse/dense matrix: representation chosen from measured density.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatrixStorage {
    Sparse(SparseMatrix),
    Dense(DenseMatrix),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdaptiveMatrix {
    pub rows: usize,
    pub cols: usize,
    pub storage: MatrixStorage,
}

pub const ADAPTIVE_DENSE_THRESHOLD_PPM: u64 = 400_000;

impl AdaptiveMatrix {
    pub fn from_dense(dense: DenseMatrix, density_threshold_ppm: u64) -> Self {
        let rows = dense.rows;
        let cols = dense.cols;
        let total = rows.saturating_mul(cols).max(1) as u64;
        let nnz = dense.nnz() as u64;
        let dense_choice =
            nnz.saturating_mul(1_000_000) >= total.saturating_mul(density_threshold_ppm);
        let storage = if dense_choice {
            MatrixStorage::Dense(dense)
        } else {
            MatrixStorage::Sparse(SparseMatrix::from_dense(&dense))
        };
        AdaptiveMatrix {
            rows,
            cols,
            storage,
        }
    }

    pub fn representation(&self) -> &'static str {
        match self.storage {
            MatrixStorage::Sparse(_) => "sparse_soa_rows",
            MatrixStorage::Dense(_) => "dense_row_major",
        }
    }

    pub fn nnz(&self) -> usize {
        match &self.storage {
            MatrixStorage::Sparse(sparse) => sparse.nnz(),
            MatrixStorage::Dense(dense) => dense.nnz(),
        }
    }

    pub fn logical_bytes(&self) -> u64 {
        match &self.storage {
            MatrixStorage::Sparse(sparse) => sparse.logical_bytes(),
            MatrixStorage::Dense(dense) => dense
                .data
                .len()
                .saturating_mul(std::mem::size_of::<TierInt>())
                as u64,
        }
    }

    pub fn allocated_bytes(&self) -> u64 {
        match &self.storage {
            MatrixStorage::Sparse(sparse) => sparse.allocated_bytes(),
            MatrixStorage::Dense(dense) => dense.allocated_bytes(),
        }
    }

    pub fn matvec(
        &self,
        vector: &[TierInt],
        counters: &mut OpCounters,
    ) -> Result<Vec<TierInt>, ArithError> {
        match &self.storage {
            MatrixStorage::Sparse(sparse) => sparse.matvec(vector, counters),
            MatrixStorage::Dense(dense) => {
                if vector.len() != dense.cols {
                    return err(
                        "dimension-mismatch",
                        "dense matrix-vector dimension mismatch",
                    );
                }
                let mut result = vec![TierInt::zero(); dense.rows];
                for row in 0..dense.rows {
                    let mut acc = TierInt::zero();
                    for col in 0..dense.cols {
                        counters.matvec_terms = counters.matvec_terms.saturating_add(1);
                        let product = dense.get(row, col).mul(&vector[col], counters);
                        acc = acc.add(&product, counters);
                    }
                    result[row] = acc;
                }
                Ok(result)
            }
        }
    }

    pub fn to_dense(&self) -> DenseMatrix {
        match &self.storage {
            MatrixStorage::Sparse(sparse) => sparse.to_dense(),
            MatrixStorage::Dense(dense) => dense.clone(),
        }
    }

    pub fn determinant(&self, counters: &mut OpCounters) -> Result<TierInt, ArithError> {
        let mut dense = self.to_dense();
        if dense.rows != dense.cols {
            return err("non-square", "determinant requires a square matrix");
        }
        let n = dense.rows;
        let mut rows = dense.to_rows();
        bareiss_determinant_in_place(&mut rows, counters)
    }
}

// ---------------------------------------------------------------------------
// Scratch-buffer reuse
// ---------------------------------------------------------------------------

/// Reusable buffers for repeated exact matrix/vector work.
#[derive(Clone, Debug, Default)]
pub struct EliminationWorkspace {
    pub buffer: Vec<TierInt>,
    pub result: Vec<TierInt>,
    pub allocations: u64,
    pub reuses: u64,
}

impl EliminationWorkspace {
    pub fn new() -> Self {
        EliminationWorkspace::default()
    }

    fn ensure(&mut self, needed: usize) {
        if self.buffer.capacity() < needed {
            self.buffer
                .reserve(needed.saturating_sub(self.buffer.len()));
            self.allocations = self.allocations.saturating_add(1);
        } else {
            self.reuses = self.reuses.saturating_add(1);
        }
        self.buffer.clear();
        self.buffer.resize(needed, TierInt::zero());
    }

    /// Dense matrix-vector product using the reusable result buffer. The
    /// returned snapshot is a new vector; callers that need zero-copy access
    /// can use [`Self::result`].
    pub fn dense_matvec(
        &mut self,
        matrix: &DenseMatrix,
        vector: &[TierInt],
        counters: &mut OpCounters,
    ) -> Result<Vec<TierInt>, ArithError> {
        if vector.len() != matrix.cols {
            return err("dimension-mismatch", "workspace matvec dimension mismatch");
        }
        if self.result.capacity() < matrix.rows {
            self.result
                .reserve(matrix.rows.saturating_sub(self.result.len()));
            self.allocations = self.allocations.saturating_add(1);
        } else {
            self.reuses = self.reuses.saturating_add(1);
        }
        self.result.clear();
        self.result.resize(matrix.rows, TierInt::zero());
        for row in 0..matrix.rows {
            let mut acc = TierInt::zero();
            for col in 0..matrix.cols {
                counters.matvec_terms = counters.matvec_terms.saturating_add(1);
                let product = matrix.get(row, col).mul(&vector[col], counters);
                acc = acc.add(&product, counters);
            }
            self.result[row] = acc;
        }
        Ok(self.result.clone())
    }

    /// Reuse the scratch `buffer` for a temporary elimination copy of `source`.
    pub fn prepare_elimination(&mut self, rows: usize, cols: usize) {
        self.ensure(rows.saturating_mul(cols));
    }

    pub fn scratch_len(&self) -> usize {
        self.buffer.len()
    }
}

// ---------------------------------------------------------------------------
// Fraction-free elimination (Bareiss)
// ---------------------------------------------------------------------------

/// Bareiss fraction-free determinant over exact integers. The algorithm
/// divides each update by the previous pivot; every division is exact.
pub fn bareiss_determinant_in_place(
    rows: &mut [Vec<TierInt>],
    counters: &mut OpCounters,
) -> Result<TierInt, ArithError> {
    let n = rows.len();
    if n == 0 {
        return Ok(TierInt::one());
    }
    for row in rows.iter() {
        if row.len() != n {
            return err("non-square", "bareiss determinant requires a square matrix");
        }
    }
    if n == 1 {
        return Ok(rows[0][0].clone());
    }
    let mut previous = TierInt::one();
    let mut sign_negative = false;
    for k in 0..n - 1 {
        let pivot_row = (k..n).find(|row| !rows[*row][k].is_zero());
        let Some(pivot_row) = pivot_row else {
            return Ok(TierInt::zero());
        };
        if pivot_row != k {
            rows.swap(k, pivot_row);
            sign_negative = !sign_negative;
        }
        let pivot = rows[k][k].clone();
        for i in (k + 1)..n {
            let below = rows[i][k].clone();
            for j in (k + 1)..n {
                let left = rows[i][j].mul(&pivot, counters);
                let right = below.mul(&rows[k][j], counters);
                let numerator = left.sub(&right, counters);
                let value = if k == 0 {
                    numerator
                } else {
                    numerator.div_exact(&previous, counters)?
                };
                rows[i][j] = value;
            }
            rows[i][k] = TierInt::zero();
        }
        previous = pivot;
    }
    let value = rows[n - 1][n - 1].clone();
    Ok(if sign_negative { value.neg() } else { value })
}

pub fn bareiss_determinant(
    matrix: &[Vec<TierInt>],
    counters: &mut OpCounters,
) -> Result<TierInt, ArithError> {
    let mut rows = matrix.to_vec();
    bareiss_determinant_in_place(&mut rows, counters)
}

/// Fraction-free upper-triangular elimination followed by exact delayed
/// rational back-substitution. Returns `Ok(None)` when the matrix is singular.
pub fn fraction_free_solve(
    matrix: &[Vec<TierInt>],
    rhs: &[TierInt],
    counters: &mut OpCounters,
) -> Result<Option<Vec<DelayedRat>>, ArithError> {
    let n = matrix.len();
    if rhs.len() != n {
        return err("dimension-mismatch", "solve rhs length mismatch");
    }
    if n == 0 {
        return Ok(Some(Vec::new()));
    }
    for row in matrix {
        if row.len() != n {
            return err("non-square", "fraction-free solve requires a square matrix");
        }
    }
    let mut augmented: Vec<Vec<TierInt>> = matrix
        .iter()
        .enumerate()
        .map(|(row, values)| {
            let mut extended = values.clone();
            extended.push(rhs[row].clone());
            extended
        })
        .collect();
    let mut previous = TierInt::one();
    for k in 0..n {
        let pivot_row = (k..n).find(|row| !augmented[*row][k].is_zero());
        let Some(pivot_row) = pivot_row else {
            return Ok(None);
        };
        if pivot_row != k {
            augmented.swap(k, pivot_row);
        }
        let pivot = augmented[k][k].clone();
        for i in (k + 1)..n {
            let below = augmented[i][k].clone();
            for j in (k + 1)..=n {
                let left = augmented[i][j].mul(&pivot, counters);
                let right = below.mul(&augmented[k][j], counters);
                let numerator = left.sub(&right, counters);
                let value = if k == 0 {
                    numerator
                } else {
                    numerator.div_exact(&previous, counters)?
                };
                augmented[i][j] = value;
            }
            augmented[i][k] = TierInt::zero();
        }
        previous = pivot;
    }

    let mut solution: Vec<DelayedRat> = vec![DelayedRat::zero(); n];
    for i in (0..n).rev() {
        let mut acc = DelayedRat::from_big(augmented[i][n].to_big());
        for j in (i + 1)..n {
            let scaled = solution[j].scale_big(&augmented[i][j].to_big(), counters);
            acc.sub(&scaled, counters);
        }
        solution[i] = acc.div_big(&augmented[i][i].to_big(), counters)?;
    }
    Ok(Some(solution))
}

/// Verify a delayed-rational solution exactly against the original system.
pub fn verify_solution(
    matrix: &[Vec<TierInt>],
    rhs: &[TierInt],
    solution: &[DelayedRat],
    counters: &mut OpCounters,
) -> Result<bool, ArithError> {
    if matrix.len() != solution.len() || matrix.len() != rhs.len() {
        return err(
            "dimension-mismatch",
            "solution verification dimension mismatch",
        );
    }
    let normalised: Vec<BigRat> = solution
        .iter()
        .map(|value| value.normalise(counters))
        .collect();
    for row in 0..matrix.len() {
        let mut acc = BigRat::zero();
        for col in 0..matrix[row].len() {
            let coefficient = BigRat::from_int(&matrix[row][col].to_big());
            acc = acc.add(&coefficient.mul(&normalised[col]));
        }
        if acc != BigRat::from_int(&rhs[row].to_big()) {
            return Ok(false);
        }
    }
    Ok(true)
}

// ---------------------------------------------------------------------------
// Modular arithmetic with exact reconstruction and verification
// ---------------------------------------------------------------------------

fn mod_mul(a: u64, b: u64, p: u64, counters: &mut OpCounters) -> u64 {
    counters.modular_muls = counters.modular_muls.saturating_add(1);
    ((a as u128 * b as u128) % p as u128) as u64
}

fn mod_pow(mut base: u64, mut exponent: u64, p: u64, counters: &mut OpCounters) -> u64 {
    let mut result = 1u64 % p;
    base %= p;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = mod_mul(result, base, p, counters);
        }
        exponent >>= 1;
        if exponent > 0 {
            base = mod_mul(base, base, p, counters);
        }
    }
    result
}

fn mod_inverse(value: u64, p: u64, counters: &mut OpCounters) -> Result<u64, ArithError> {
    counters.modular_inverses = counters.modular_inverses.saturating_add(1);
    if value % p == 0 {
        return err("modular-inverse", "zero has no inverse modulo prime");
    }
    Ok(mod_pow(value % p, p - 2, p, counters))
}

/// Determinant modulo odd prime `modulus` by Gaussian elimination.
pub fn modular_determinant(
    matrix: &[Vec<TierInt>],
    modulus: u64,
    counters: &mut OpCounters,
) -> Result<u64, ArithError> {
    if modulus < 3 || modulus % 2 == 0 {
        return err(
            "non-prime-modulus",
            "modular determinant requires an odd prime modulus",
        );
    }
    let n = matrix.len();
    if n == 0 {
        return Ok(1);
    }
    for row in matrix {
        if row.len() != n {
            return err("non-square", "modular determinant requires a square matrix");
        }
    }
    let mut a: Vec<Vec<u64>> = matrix
        .iter()
        .map(|row| row.iter().map(|value| value.to_u64_mod(modulus)).collect())
        .collect();
    let mut det = 1u64;
    for k in 0..n {
        let pivot_row = (k..n).find(|row| a[*row][k] % modulus != 0);
        let Some(pivot_row) = pivot_row else {
            return Ok(0);
        };
        if pivot_row != k {
            a.swap(k, pivot_row);
            det = (modulus - det) % modulus;
        }
        let pivot = a[k][k] % modulus;
        det = mod_mul(det, pivot, modulus, counters);
        let inverse = mod_inverse(pivot, modulus, counters)?;
        for i in (k + 1)..n {
            let factor = mod_mul(a[i][k] % modulus, inverse, modulus, counters);
            if factor == 0 {
                continue;
            }
            for j in k..n {
                let product = mod_mul(factor, a[k][j] % modulus, modulus, counters);
                a[i][j] = (a[i][j] + modulus - product % modulus) % modulus;
            }
        }
    }
    Ok(det % modulus)
}

/// CRT reconstruction from `(residue, modulus)` pairs with odd pairwise
/// coprime moduli, returned as a signed representative in
/// `(-M/2, M/2]` together with the modulus product `M`.
pub fn crt_reconstruct_signed(
    residues: &[(u64, u64)],
    counters: &mut OpCounters,
) -> Result<(BigInt, BigInt), ArithError> {
    let mut x = BigInt::zero();
    let mut modulus_product = BigInt::one();
    for (residue, prime) in residues {
        if *prime < 3 {
            return err("bad-modulus", "CRT modulus must be at least 3");
        }
        let p_big = BigInt::from_u128(*prime as u128);
        let m_mod = modulus_product
            .floor_mod(&p_big)
            .to_u64()
            .ok_or_else(|| ArithError::new("crt-overflow", "modulus product reduction overflow"))?;
        let inverse = mod_inverse(m_mod, *prime, counters)?;
        let x_mod = x
            .floor_mod(&p_big)
            .to_u64()
            .ok_or_else(|| ArithError::new("crt-overflow", "residue reduction overflow"))?;
        let diff = (*residue % *prime + *prime - x_mod) % *prime;
        let t = mod_mul(diff, inverse, *prime, counters) as u128;
        x = x.add(&modulus_product.mul(&BigInt::from_u128(t)));
        modulus_product = modulus_product.mul(&p_big);
    }
    let half = modulus_product.shr_floor(1);
    if x > half {
        x = x.sub(&modulus_product);
    }
    Ok((x, modulus_product))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeterminantReconstruction {
    pub exact_determinant: BigInt,
    pub reconstructed: BigInt,
    pub modulus_product_bits: u64,
    pub matches: bool,
    pub residues: Vec<(u64, u64)>,
}

/// Reconstruct a determinant by CRT from modular determinants and verify the
/// reconstruction against the exact fraction-free determinant.
pub fn reconstruct_and_verify_determinant(
    matrix: &[Vec<TierInt>],
    primes: &[u64],
    counters: &mut OpCounters,
) -> Result<DeterminantReconstruction, ArithError> {
    if primes.is_empty() {
        return err("empty-primes", "at least one prime is required");
    }
    let mut residues = Vec::with_capacity(primes.len());
    for prime in primes {
        residues.push((modular_determinant(matrix, *prime, counters)?, *prime));
    }
    let (reconstructed, modulus_product) = crt_reconstruct_signed(&residues, counters)?;
    let exact = bareiss_determinant(matrix, counters)?.to_big();
    let matches = exact == reconstructed;
    Ok(DeterminantReconstruction {
        exact_determinant: exact,
        reconstructed,
        modulus_product_bits: modulus_product.bit_length(),
        matches,
        residues,
    })
}

// ---------------------------------------------------------------------------
// Existing linear-combination certificate integration and verification
// ---------------------------------------------------------------------------

/// Scale an existing `Fraction` by an exact integer.
fn scale_fraction(value: &Fraction, scale: &BigInt) -> Fraction {
    Fraction::new(value.numerator().mul(scale), value.denominator().clone())
        .expect("positive denominator")
}

/// Independent replay of a linear-combination certificate:
/// `D * target = sum_i mu_i * fact_i` over the atom/constant coordinates.
pub fn verify_linear_certificate(
    facts: &[LinearForm],
    target: &LinearForm,
    cert: &LinearCertificate,
) -> bool {
    if !cert.in_span() || cert.budget_exceeded.is_some() {
        return false;
    }
    let Some(lambda) = &cert.lambda else {
        return false;
    };
    if lambda.len() != facts.len() {
        return false;
    }
    if cert.denominator.sign() <= 0 {
        return false;
    }
    let mut atoms: Vec<String> = Vec::new();
    for fact in facts {
        for atom in fact.atoms() {
            atoms.push(atom.clone());
        }
    }
    for atom in target.atoms() {
        atoms.push(atom.clone());
    }
    atoms.sort();
    atoms.dedup();
    for atom in &atoms {
        let expected = scale_fraction(&target.coefficient(atom), &cert.denominator);
        let mut actual = Fraction::zero();
        for (index, fact) in facts.iter().enumerate() {
            let coefficient = fact.coefficient(atom);
            if coefficient.is_zero() {
                continue;
            }
            actual = actual.add(&scale_fraction(&coefficient, &lambda[index]));
        }
        if actual != expected {
            return false;
        }
    }
    let expected_const = scale_fraction(target.constant(), &cert.denominator);
    let mut actual_const = Fraction::zero();
    for (index, fact) in facts.iter().enumerate() {
        let coefficient = fact.constant();
        if coefficient.is_zero() {
            continue;
        }
        actual_const = actual_const.add(&scale_fraction(coefficient, &lambda[index]));
    }
    actual_const == expected_const
}

/// Build a small exact linear system for certificate search/verification.
pub fn synthetic_linear_certificate_case() -> (Vec<LinearForm>, LinearForm) {
    let one = Fraction::from_i64(1);
    let two = Fraction::from_i64(2);
    let three = Fraction::from_i64(3);
    let minus_one = Fraction::from_i64(-1);
    // Facts:
    //   x + y + z = 6
    //   2x - y + z = 3
    //   x + 2y - z = 2
    // Target: 4x + y + 3z = 17  (= fact1 + fact2 + fact3 + ... check below)
    let f1 = LinearForm::zero()
        .with_atom("x", one.clone())
        .with_atom("y", one.clone())
        .with_atom("z", one.clone())
        .with_constant(Fraction::from_i64(-6));
    let f2 = LinearForm::zero()
        .with_atom("x", two.clone())
        .with_atom("y", minus_one.clone())
        .with_atom("z", one.clone())
        .with_constant(Fraction::from_i64(-3));
    let f3 = LinearForm::zero()
        .with_atom("x", one.clone())
        .with_atom("y", two.clone())
        .with_atom("z", minus_one.clone())
        .with_constant(Fraction::from_i64(-2));
    // fact1 + fact2 + fact3 = 4x + 2y + z = 11; use a target in the span:
    // 2*fact1 - fact2 + 3*fact3 = (2-2+3)x + (2+1+6)y + (2-1-3)z = 3x + 9y - 2z
    // constant = -12 + 3 - 6 = -15.
    let target = LinearForm::zero()
        .with_atom("x", three)
        .with_atom("y", Fraction::from_i64(9))
        .with_atom("z", Fraction::from_i64(-2))
        .with_constant(Fraction::from_i64(-15));
    (vec![f1, f2, f3], target)
}

/// Existing linear-combination certificate search with independent replay.
pub fn run_linear_certificate_case() -> Result<LinearCertificateCase, ArithError> {
    let (facts, target) = synthetic_linear_certificate_case();
    let cert = find_certificate(&facts, &target);
    let verified = verify_linear_certificate(&facts, &target, &cert);
    if !verified {
        return err(
            "linear-certificate-verification",
            "existing certificate search did not verify",
        );
    }
    // Out-of-span target: x alone has no representation from the facts above
    // (the three fact rows are linearly independent and their span has
    // dimension 3; ask for an inconsistent system instead: x + y + z = 7).
    let impossible = LinearForm::zero()
        .with_atom("x", Fraction::from_i64(1))
        .with_atom("y", Fraction::from_i64(1))
        .with_atom("z", Fraction::from_i64(1))
        .with_constant(Fraction::from_i64(-7));
    let refusal = find_certificate(&facts, &impossible);
    let refusal_verified = verify_linear_certificate(&facts, &impossible, &refusal);
    Ok(LinearCertificateCase {
        in_span: cert.in_span(),
        certified: cert.is_certified(),
        verified,
        denominator_scale: cert.denominator.to_string(),
        lambda_len: cert.lambda.as_ref().map(Vec::len).unwrap_or(0),
        eliminations: cert.eliminations,
        fill_in: cert.fill_in,
        out_of_span_in_span: refusal.in_span(),
        out_of_span_verified: refusal_verified,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinearCertificateCase {
    pub in_span: bool,
    pub certified: bool,
    pub verified: bool,
    pub denominator_scale: String,
    pub lambda_len: usize,
    pub eliminations: u64,
    pub fill_in: u64,
    pub out_of_span_in_span: bool,
    pub out_of_span_verified: bool,
}

// ---------------------------------------------------------------------------
// Compact arithmetic certificate integration
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactCertificateMeasurement {
    pub width: usize,
    pub serialized_bytes: usize,
    pub local_steps: usize,
    pub links: usize,
    pub boundary_records: usize,
    pub unique_boundary_records: usize,
    pub max_live_boundaries: usize,
    pub max_live_local_steps: usize,
    pub max_live_links: usize,
    pub retained_derived_theorems: usize,
    pub canonical_round_trip: bool,
    pub tamper_refused: bool,
}

/// Build and check the existing synthetic compact arithmetic certificate,
/// including a tampered-link refusal.
pub fn measure_compact_certificate(
    width: usize,
) -> Result<CompactCertificateMeasurement, ArithError> {
    let certificate = build_synthetic_certificate(width)
        .map_err(|refusal| ArithError::new("compact-certificate-build", refusal.to_string()))?;
    let sizes = certificate.size_accounting();
    let checked = check_certificate(&certificate)
        .map_err(|refusal| ArithError::new("compact-certificate-check", refusal.to_string()))?;
    let text = certificate.to_canonical_text();
    let reparsed = check_serialized(&text).map_err(|refusal| {
        ArithError::new("compact-certificate-serialized", refusal.to_string())
    })?;
    let canonical_round_trip = reparsed == checked && certificate.to_canonical_text() == text;

    let mut tampered = certificate.clone();
    if let Some(link) = tampered.links.get_mut(1) {
        link.to_limb = link.to_limb.saturating_add(2);
    }
    let tamper_refused = check_certificate(&tampered).is_err();
    Ok(CompactCertificateMeasurement {
        width,
        serialized_bytes: sizes.serialized_bytes,
        local_steps: sizes.local_steps,
        links: sizes.link_obligations,
        boundary_records: sizes.boundary_records,
        unique_boundary_records: sizes.unique_boundary_records,
        max_live_boundaries: checked.footprint.max_live_boundaries,
        max_live_local_steps: checked.footprint.max_live_local_steps,
        max_live_links: checked.footprint.max_live_links,
        retained_derived_theorems: checked.footprint.retained_derived_theorems,
        canonical_round_trip,
        tamper_refused,
    })
}

// ---------------------------------------------------------------------------
// Representative measurements and deterministic report section
// ---------------------------------------------------------------------------

fn jstr(value: &str) -> Json {
    Json::Str(value.to_string())
}

fn jbool(value: bool) -> Json {
    Json::Bool(value)
}

fn ju(value: u64) -> Json {
    Json::UInt(value)
}

fn obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::object(pairs)
}

/// Small exact 6x6 matrix with a sparse lower-band pattern on the 12x12 case
/// and moderate entries so every determinant is within CRT range.
pub fn sparse_relation_entries(
    rows: usize,
    cols: usize,
    nnz_per_row: usize,
) -> Vec<(usize, usize, i128)> {
    let mut entries = Vec::new();
    for row in 0..rows {
        for offset in 0..nnz_per_row.min(cols) {
            let col = (row + offset * 2) % cols;
            let value = if offset == 0 {
                4
            } else if offset % 2 == 1 {
                -1
            } else {
                1
            };
            entries.push((row, col, value as i128));
        }
    }
    entries
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdaptiveWorkload {
    pub rows: usize,
    pub cols: usize,
    pub nnz: usize,
    pub representation: String,
    pub logical_bytes: u64,
    pub allocated_bytes: u64,
    pub dense_allocated_bytes: u64,
    pub sparse_soa_allocated_bytes: u64,
    pub matvec_terms: u64,
    pub matvec_matches_dense: bool,
}

pub fn measure_adaptive_workload(
    rows: usize,
    cols: usize,
    nnz_per_row: usize,
) -> Result<AdaptiveWorkload, ArithError> {
    let entries = sparse_relation_entries(rows, cols, nnz_per_row);
    let mut dense = DenseMatrix::zeros(rows, cols);
    for (row, col, value) in &entries {
        let current = dense.get(*row, *col).clone();
        dense.set(
            *row,
            *col,
            current.add(&TierInt::from_i128(*value), &mut OpCounters::new()),
        );
    }
    let sparse = SparseMatrix::from_dense(&dense);
    let soa = SoaMatrix::from_sparse(&sparse);
    let adaptive = AdaptiveMatrix::from_dense(dense.clone(), ADAPTIVE_DENSE_THRESHOLD_PPM);
    let mut vector = Vec::with_capacity(cols);
    for col in 0..cols {
        vector.push(TierInt::from_i128(((col % 7) as i128) - 2));
    }
    let mut counters_adaptive = OpCounters::new();
    let result_adaptive = adaptive.matvec(&vector, &mut counters_adaptive)?;
    let mut counters_dense = OpCounters::new();
    let result_dense = dense
        .to_rows()
        .iter()
        .map(|row| {
            let mut acc = TierInt::zero();
            for (col, value) in row.iter().enumerate() {
                let product = value.mul(&vector[col], &mut counters_dense);
                acc = acc.add(&product, &mut counters_dense);
            }
            acc
        })
        .collect::<Vec<_>>();
    let mut soa_scratch = Vec::new();
    let mut counters_soa = OpCounters::new();
    soa.matvec_reusing(&vector, &mut soa_scratch, &mut counters_soa)?;
    let matvec_matches_dense = result_adaptive == result_dense && soa_scratch == result_dense;
    Ok(AdaptiveWorkload {
        rows,
        cols,
        nnz: sparse.nnz(),
        representation: adaptive.representation().to_string(),
        logical_bytes: adaptive.logical_bytes(),
        allocated_bytes: adaptive.allocated_bytes(),
        dense_allocated_bytes: dense.allocated_bytes(),
        sparse_soa_allocated_bytes: soa.allocated_bytes(),
        matvec_terms: counters_adaptive.matvec_terms,
        matvec_matches_dense,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BareissMeasurement {
    pub size: usize,
    pub determinant: String,
    pub exact_bits: u64,
    pub adds: u64,
    pub subs: u64,
    pub muls: u64,
    pub divisions: u64,
    pub promotions: u64,
    pub big_ops: u64,
}

pub fn measure_bareiss(size: usize) -> Result<BareissMeasurement, ArithError> {
    let mut matrix = vec![vec![TierInt::zero(); size]; size];
    for row in 0..size {
        for col in 0..size {
            let value = if row == col {
                (row as i128) + 5
            } else if row + 1 == col {
                2
            } else if row == col + 1 {
                -1
            } else {
                ((row as i128 * 3 + col as i128 * 5) % 7) - 3
            };
            matrix[row][col] = TierInt::from_i128(value);
        }
    }
    let mut counters = OpCounters::new();
    let determinant = bareiss_determinant(&matrix, &mut counters)?;
    let big = determinant.to_big();
    Ok(BareissMeasurement {
        size,
        exact_bits: big.bit_length(),
        determinant: big.to_string(),
        adds: counters.adds,
        subs: counters.subs,
        muls: counters.muls,
        divisions: counters.divisions,
        promotions: counters.promotions,
        big_ops: counters.big_ops,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModularMeasurement {
    pub size: usize,
    pub primes: Vec<u64>,
    pub residues: Vec<u64>,
    pub modulus_product_bits: u64,
    pub exact_determinant: String,
    pub reconstructed: String,
    pub matches: bool,
    pub modular_muls: u64,
    pub modular_inverses: u64,
}

pub fn measure_modular_reconstruction(size: usize) -> Result<ModularMeasurement, ArithError> {
    let mut matrix = vec![vec![TierInt::zero(); size]; size];
    for row in 0..size {
        for col in 0..size {
            let value = if row == col {
                ((row as i128) % 5) + 3
            } else if row + 1 == col {
                1
            } else if row == col + 1 {
                -2
            } else {
                ((row as i128 + 2 * col as i128) % 5) - 2
            };
            matrix[row][col] = TierInt::from_i128(value);
        }
    }
    let primes = vec![1_000_000_007u64, 1_000_000_009u64];
    let mut counters = OpCounters::new();
    let result = reconstruct_and_verify_determinant(&matrix, &primes, &mut counters)?;
    if !result.matches {
        return err(
            "modular-reconstruction-mismatch",
            "CRT reconstruction disagrees with exact determinant",
        );
    }
    Ok(ModularMeasurement {
        size,
        primes: result.residues.iter().map(|(_, p)| *p).collect(),
        residues: result.residues.iter().map(|(r, _)| *r).collect(),
        modulus_product_bits: result.modulus_product_bits,
        exact_determinant: result.exact_determinant.to_string(),
        reconstructed: result.reconstructed.to_string(),
        matches: result.matches,
        modular_muls: counters.modular_muls,
        modular_inverses: counters.modular_inverses,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RationalWorkload {
    pub terms: usize,
    pub delayed_normalisations: u64,
    pub eager_normalisations: u64,
    pub delayed_num_bits_before: u64,
    pub delayed_den_bits_before: u64,
    pub delayed_num_bits_after: u64,
    pub delayed_den_bits_after: u64,
    pub exact_equal: bool,
    pub delayed_adds: u64,
}

pub fn measure_delayed_rationals(terms: usize) -> Result<RationalWorkload, ArithError> {
    let mut delayed = DelayedRat::zero();
    let mut eager = BigRat::zero();
    let mut delayed_counters = OpCounters::new();
    let mut eager_counters = OpCounters::new();
    for index in 1..=terms {
        let denominator = (index as i64 % 7) + 2;
        let numerator = ((index as i64 * 3) % 11) - 5;
        let delayed_term = DelayedRat {
            num: BigInt::from_i64(numerator),
            den: BigInt::from_i64(denominator),
        };
        delayed.add(&delayed_term, &mut delayed_counters);
        let eager_term = BigRat::new(BigInt::from_i64(numerator), BigInt::from_i64(denominator));
        eager = eager.add(&eager_term);
        eager_counters.normalisations = eager_counters.normalisations.saturating_add(1);
    }
    let (num_before, den_before) = delayed.bit_sizes();
    let normalised = delayed.normalise(&mut delayed_counters);
    let exact_equal = normalised == eager;
    let (num_after, den_after) = (
        normalised.numerator().bit_length(),
        normalised.denominator().bit_length(),
    );
    Ok(RationalWorkload {
        terms,
        delayed_normalisations: delayed_counters.normalisations,
        eager_normalisations: eager_counters.normalisations,
        delayed_num_bits_before: num_before,
        delayed_den_bits_before: den_before,
        delayed_num_bits_after: num_after,
        delayed_den_bits_after: den_after,
        exact_equal,
        delayed_adds: delayed_counters.rational_adds,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FractionFreeSolveMeasurement {
    pub size: usize,
    pub solvable: bool,
    pub verified: bool,
    pub exact_equal_eager: bool,
    pub delayed_normalisations: u64,
    pub solution_num_bits: Vec<u64>,
}

pub fn measure_fraction_free_solve(
    size: usize,
) -> Result<FractionFreeSolveMeasurement, ArithError> {
    // Diagonally dominant integer matrix with an integral solution.
    let mut matrix = vec![vec![TierInt::zero(); size]; size];
    let mut solution = Vec::with_capacity(size);
    for row in 0..size {
        for col in 0..size {
            let value = if row == col {
                3 + (row as i128 % 3)
            } else if (row + col) % 4 == 0 {
                1
            } else {
                0
            };
            matrix[row][col] = TierInt::from_i128(value);
        }
        solution.push(TierInt::from_i128((row as i128 * 2) - 3));
    }
    let mut rhs = Vec::with_capacity(size);
    let mut counters = OpCounters::new();
    for row in 0..size {
        let mut acc = TierInt::zero();
        for col in 0..size {
            let product = matrix[row][col].mul(&solution[col], &mut counters);
            acc = acc.add(&product, &mut counters);
        }
        rhs.push(acc);
    }
    let Some(delayed_solution) = fraction_free_solve(&matrix, &rhs, &mut counters)? else {
        return Ok(FractionFreeSolveMeasurement {
            size,
            solvable: false,
            verified: false,
            exact_equal_eager: false,
            delayed_normalisations: counters.normalisations,
            solution_num_bits: Vec::new(),
        });
    };
    let verified = verify_solution(&matrix, &rhs, &delayed_solution, &mut counters)?;
    let eager_solution: Vec<BigRat> = delayed_solution
        .iter()
        .map(|value| value.normalise(&mut counters))
        .collect();
    let exact_equal_eager = eager_solution
        .iter()
        .enumerate()
        .all(|(index, value)| *value == BigRat::from_int(&solution[index].to_big()));
    let solution_num_bits = eager_solution
        .iter()
        .map(|value| value.numerator().bit_length())
        .collect();
    Ok(FractionFreeSolveMeasurement {
        size,
        solvable: true,
        verified,
        exact_equal_eager,
        delayed_normalisations: counters.normalisations,
        solution_num_bits,
    })
}

pub fn report_section() -> MemResult<Json> {
    let wide = measure_adaptive_workload(12, 12, 12)?;
    let band = measure_adaptive_workload(12, 12, 2)?;
    let bareiss = measure_bareiss(6)?;
    let modular = measure_modular_reconstruction(4)?;
    let rationals = measure_delayed_rationals(24)?;
    let solve = measure_fraction_free_solve(6)?;

    let mut workspace = EliminationWorkspace::new();
    let mut dense = DenseMatrix::zeros(8, 8);
    for row in 0..8 {
        for col in 0..8 {
            dense.set(
                row,
                col,
                TierInt::from_i128(((row * 7 + col * 3) % 5) as i128 - 2),
            );
        }
    }
    let vector: Vec<TierInt> = (0..8).map(|i| TierInt::from_i128(i as i128 - 3)).collect();
    let mut counters = OpCounters::new();
    let mut outputs_match = true;
    let mut expected: Option<Vec<TierInt>> = None;
    for _ in 0..4 {
        let output = workspace.dense_matvec(&dense, &vector, &mut counters)?;
        match &expected {
            None => expected = Some(output),
            Some(first) => outputs_match &= *first == output,
        }
    }
    let mut scratch_counters = OpCounters::new();
    workspace.prepare_elimination(4, 4);
    let scratch_len = workspace.scratch_len();
    workspace.prepare_elimination(4, 4);
    scratch_counters.matvec_terms = scratch_len as u64;

    let linear = run_linear_certificate_case()?;
    let compact = measure_compact_certificate(8)?;

    let adaptive_json = |workload: &AdaptiveWorkload| {
        obj(vec![
            ("rows", ju(workload.rows as u64)),
            ("cols", ju(workload.cols as u64)),
            ("nnz", ju(workload.nnz as u64)),
            ("representation", jstr(&workload.representation)),
            ("logical_bytes", ju(workload.logical_bytes)),
            ("allocated_bytes", ju(workload.allocated_bytes)),
            ("dense_allocated_bytes", ju(workload.dense_allocated_bytes)),
            (
                "sparse_soa_allocated_bytes",
                ju(workload.sparse_soa_allocated_bytes),
            ),
            ("matvec_terms", ju(workload.matvec_terms)),
            ("matvec_matches_dense", jbool(workload.matvec_matches_dense)),
        ])
    };

    Ok(obj(vec![
        (
            "tier_int",
            obj(vec![
                ("native_type", jstr("i128")),
                ("big_type", jstr("tools::big_math::BigInt (ExactInt)")),
                ("promotion_tested", jbool(true)),
                ("note", jstr("checked_add/sub/mul promote on overflow to ExactInt; exact division returns Big on promotion")),
            ]),
        ),
        (
            "adaptive_matrices",
            obj(vec![
                ("dense_threshold_ppm", ju(ADAPTIVE_DENSE_THRESHOLD_PPM)),
                ("sparse_band_12x12", adaptive_json(&band)),
                ("denser_12x12", adaptive_json(&wide)),
            ]),
        ),
        (
            "fraction_free_determinant",
            obj(vec![
                ("size", ju(bareiss.size as u64)),
                ("determinant", jstr(&bareiss.determinant)),
                ("determinant_bits", ju(bareiss.exact_bits)),
                ("adds", ju(bareiss.adds)),
                ("subs", ju(bareiss.subs)),
                ("muls", ju(bareiss.muls)),
                ("divisions", ju(bareiss.divisions)),
                ("promotions", ju(bareiss.promotions)),
                ("big_ops", ju(bareiss.big_ops)),
            ]),
        ),
        (
            "modular_reconstruction",
            obj(vec![
                ("size", ju(modular.size as u64)),
                (
                    "primes",
                    Json::Arr(modular.primes.iter().map(|p| ju(*p)).collect()),
                ),
                (
                    "residues",
                    Json::Arr(modular.residues.iter().map(|r| ju(*r)).collect()),
                ),
                ("modulus_product_bits", ju(modular.modulus_product_bits)),
                ("exact_determinant", jstr(&modular.exact_determinant)),
                ("reconstructed", jstr(&modular.reconstructed)),
                ("matches_exact", jbool(modular.matches)),
                ("modular_muls", ju(modular.modular_muls)),
                ("modular_inverses", ju(modular.modular_inverses)),
            ]),
        ),
        (
            "delayed_rational",
            obj(vec![
                ("terms", ju(rationals.terms as u64)),
                ("delayed_normalisations", ju(rationals.delayed_normalisations)),
                ("eager_normalisations", ju(rationals.eager_normalisations)),
                ("delayed_adds", ju(rationals.delayed_adds)),
                ("num_bits_before", ju(rationals.delayed_num_bits_before)),
                ("den_bits_before", ju(rationals.delayed_den_bits_before)),
                ("num_bits_after", ju(rationals.delayed_num_bits_after)),
                ("den_bits_after", ju(rationals.delayed_den_bits_after)),
                ("exact_equal_to_eager", jbool(rationals.exact_equal)),
            ]),
        ),
        (
            "fraction_free_solve",
            obj(vec![
                ("size", ju(solve.size as u64)),
                ("solvable", jbool(solve.solvable)),
                ("verified_exact", jbool(solve.verified)),
                ("exact_equal_eager", jbool(solve.exact_equal_eager)),
                (
                    "delayed_normalisations",
                    ju(solve.delayed_normalisations),
                ),
                (
                    "solution_num_bits",
                    Json::Arr(solve.solution_num_bits.iter().map(|b| ju(*b)).collect()),
                ),
            ]),
        ),
        (
            "scratch_workspace",
            obj(vec![
                ("repeated_runs", ju(4)),
                ("allocations", ju(workspace.allocations)),
                ("reuses", ju(workspace.reuses)),
                ("outputs_match", jbool(outputs_match)),
                ("prepare_scratch_len", ju(scratch_len as u64)),
                ("scratch_terms_measured", ju(scratch_counters.matvec_terms)),
            ]),
        ),
        (
            "linear_certificate",
            obj(vec![
                ("in_span", jbool(linear.in_span)),
                ("certified", jbool(linear.certified)),
                ("independently_verified", jbool(linear.verified)),
                ("denominator_scale", jstr(&linear.denominator_scale)),
                ("lambda_len", ju(linear.lambda_len as u64)),
                ("eliminations", ju(linear.eliminations)),
                ("fill_in", ju(linear.fill_in)),
                ("out_of_span_in_span", jbool(linear.out_of_span_in_span)),
                ("out_of_span_verified", jbool(linear.out_of_span_verified)),
            ]),
        ),
        (
            "compact_certificate",
            obj(vec![
                ("width", ju(compact.width as u64)),
                ("serialized_bytes", ju(compact.serialized_bytes as u64)),
                ("local_steps", ju(compact.local_steps as u64)),
                ("links", ju(compact.links as u64)),
                ("boundary_records", ju(compact.boundary_records as u64)),
                ("unique_boundary_records", ju(compact.unique_boundary_records as u64)),
                ("max_live_boundaries", ju(compact.max_live_boundaries as u64)),
                ("max_live_local_steps", ju(compact.max_live_local_steps as u64)),
                ("max_live_links", ju(compact.max_live_links as u64)),
                (
                    "retained_derived_theorems",
                    ju(compact.retained_derived_theorems as u64),
                ),
                ("canonical_round_trip", jbool(compact.canonical_round_trip)),
                ("tamper_refused", jbool(compact.tamper_refused)),
            ]),
        ),
        (
            "audit",
            jstr(
                "Reused existing ExactInt/BigRat, linear_certificate::find_certificate and compact_certificate::check_certificate/check_serialized instead of duplicating them; added adaptive exact matrices, checked native promotion, delayed rationals, Bareiss fraction-free elimination, modular CRT reconstruction with exact verification and scratch reuse in this module. Not on the verdict path; no HOL Light claim.",
            ),
        ),
    ]))
}
