//! Structure-dispatch tests: the classifier, its route table, and the
//! no-name/no-constant contract.
//!
//! The real-object cases read committed decoded fixtures under
//! `tests/fixtures/fastmul/` (the decoded instruction slice and its encodings,
//! the source object's SHA-256 as provenance, and a manifest). They need
//! neither `.bench` nor a committed object file, so a clean checkout runs the
//! same assertions in CI.
//!
//! `TEKMERION_REAL_OBJECTS=1` additionally cross-checks each fixture against
//! the live object under `.bench` (or `TEKMERION_BENCH_ROOT`). Unset, that one
//! test is a no-op; it never weakens the hermetic assertions above.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use sha2::{Digest, Sha256};

use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm;
use tekmerion::tools::emit;
use tekmerion::tools::emit::shape::{self, Class, MulClass, Shape};
use tekmerion::tools::guard::{self, GuardPolicy, Mode};
use tekmerion::tools::json::{self, Json};

const FIXTURE_ROOT: &str = "tests/fixtures/fastmul";
const MANIFEST: &str = "tests/fixtures/fastmul/manifest.json";
const REAL_OBJECTS_ENV: &str = "TEKMERION_REAL_OBJECTS";
const BENCH_ROOT_ENV: &str = "TEKMERION_BENCH_ROOT";

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture_root() -> PathBuf {
    repo().join(FIXTURE_ROOT)
}

/// The live benchmark tree. Only the opt-in cross-check reads it; every
/// hermetic test reads the committed fixtures instead.
fn bench_root() -> PathBuf {
    match std::env::var_os(BENCH_ROOT_ENV) {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => repo().join(".bench"),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn verify_pinned(bytes: &[u8], expected: &str, what: &str) {
    let got = sha256_hex(bytes);
    assert!(
        got == expected,
        "fixture integrity failure: {what} has SHA-256 {got}, the manifest pins {expected}"
    );
}

// --- committed fixture manifest -----------------------------------------

#[derive(Debug, Clone)]
struct Fixture {
    arch: String,
    dir: String,
    base: String,
    source: String,
    object_sha256: String,
    decoded: String,
    decoded_sha256: String,
    steps: usize,
    text_sha256: String,
    text_bytes: usize,
}

#[derive(Debug, Clone)]
struct Corpus {
    path: String,
    sha256: String,
    tasks: usize,
}

#[derive(Debug, Clone)]
struct Manifest {
    fixtures: Vec<Fixture>,
    corpus: Corpus,
}

fn string_field<'a>(object: &'a Json, key: &str, what: &str) -> &'a str {
    object
        .get(key)
        .and_then(Json::as_str)
        .unwrap_or_else(|| panic!("{MANIFEST}: {what} has no string field {key:?}"))
}

fn count_field(object: &Json, key: &str, what: &str) -> usize {
    match object.get(key) {
        Some(Json::Num(value)) if *value >= 0.0 && value.fract() == 0.0 => *value as usize,
        _ => panic!("{MANIFEST}: {what} has no non-negative integer field {key:?}"),
    }
}

fn load_manifest() -> Manifest {
    let path = repo().join(MANIFEST);
    let bytes = fs::read(&path).unwrap_or_else(|e| {
        panic!(
            "missing mandatory fixture manifest {}: {e}; the structure tests are \
             provisioned by committed fixtures, not by .bench",
            path.display()
        )
    });
    let document = json::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let entries = document
        .get("fixtures")
        .and_then(Json::as_array)
        .unwrap_or_else(|| panic!("{}: no `fixtures` array", path.display()));
    let mut fixtures = Vec::with_capacity(entries.len());
    for entry in entries {
        fixtures.push(Fixture {
            arch: string_field(entry, "arch", "a fixture").to_string(),
            dir: string_field(entry, "dir", "a fixture").to_string(),
            base: string_field(entry, "base", "a fixture").to_string(),
            source: string_field(entry, "source", "a fixture").to_string(),
            object_sha256: string_field(entry, "object_sha256", "a fixture").to_string(),
            decoded: string_field(entry, "decoded", "a fixture").to_string(),
            decoded_sha256: string_field(entry, "decoded_sha256", "a fixture").to_string(),
            steps: count_field(entry, "steps", "a fixture"),
            text_sha256: string_field(entry, "text_sha256", "a fixture").to_string(),
            text_bytes: count_field(entry, "text_bytes", "a fixture"),
        });
    }
    let corpus_object = document
        .get("corpus")
        .unwrap_or_else(|| panic!("{}: no `corpus` object", path.display()));
    let corpus = Corpus {
        path: string_field(corpus_object, "path", "corpus").to_string(),
        sha256: string_field(corpus_object, "sha256", "corpus").to_string(),
        tasks: count_field(corpus_object, "tasks", "corpus"),
    };
    Manifest { fixtures, corpus }
}

fn fixture_entry<'a>(manifest: &'a Manifest, arch: &str, dir: &str, base: &str) -> &'a Fixture {
    manifest
        .fixtures
        .iter()
        .find(|f| f.arch == arch && f.dir == dir && f.base == base)
        .unwrap_or_else(|| {
            panic!("{MANIFEST} does not pin {arch}/{dir}/{base}.o; regenerate the fixtures")
        })
}

/// One decoded fixture: the instruction slice the classifier reads, plus the
/// encoded bytes used to reconstruct a temporary object for the emit tests.
/// No object file is committed.
struct Decoded {
    steps: Vec<Step>,
    encodings: Vec<Vec<u8>>,
}

fn decode_hex(text: &str, what: &str) -> Vec<u8> {
    assert!(
        !text.is_empty() && text.len() % 2 == 0,
        "{what}: not a byte encoding: {text:?}"
    );
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut offset = 0;
    while offset < bytes.len() {
        let pair = std::str::from_utf8(&bytes[offset..offset + 2]).expect("ASCII encoding");
        out.push(u8::from_str_radix(pair, 16).unwrap_or_else(|_| {
            panic!("{what}: not a byte encoding: {text:?}")
        }));
        offset += 2;
    }
    out
}

/// Parse a decoded fixture:
/// `index<TAB>mnemonic<TAB>encoding<TAB>operand...` per line, with `#` header
/// lines ignored. `encoding` is the instruction's bytes in memory order as
/// lowercase hex; tabs cannot occur inside an operand.
fn decode_fixture(text: &str, what: &str) -> Decoded {
    let mut steps = Vec::new();
    let mut encodings = Vec::new();
    for (offset, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line_number = offset + 1;
        let mut parts = line.split('\t');
        let index_text = parts.next().unwrap_or_default();
        let index: usize = index_text
            .parse()
            .unwrap_or_else(|_| panic!("{what}:{line_number}: bad step index {index_text:?}"));
        let mnemonic = parts
            .next()
            .unwrap_or_else(|| panic!("{what}:{line_number}: missing mnemonic"))
            .to_string();
        assert!(!mnemonic.is_empty(), "{what}:{line_number}: empty mnemonic");
        let encoding_text = parts
            .next()
            .unwrap_or_else(|| panic!("{what}:{line_number}: missing encoding"));
        let encoding = decode_hex(encoding_text, &format!("{what}:{line_number}"));
        let operands: Vec<String> = parts.map(str::to_string).collect();
        steps.push(Step {
            index,
            mnemonic,
            operands,
            raw: String::new(),
            address: 0,
        });
        encodings.push(encoding);
    }
    assert!(!steps.is_empty(), "{what}: decoded slice is empty");
    Decoded { steps, encodings }
}

/// The `.text` the fixture reconstructs. For x86 the trimmed four-byte
/// `ENDBR64` prefix is restored, because the production decoder strips it.
fn synthetic_text(arch: &str, encodings: &[Vec<u8>]) -> Vec<u8> {
    let mut text = Vec::new();
    if arch == "x86" {
        text.extend_from_slice(disasm::x86_endbr64());
    }
    for encoding in encodings {
        text.extend_from_slice(encoding);
    }
    text
}

fn put_u16(out: &mut [u8], offset: usize, value: u16) {
    out[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(out: &mut [u8], offset: usize, value: u32) {
    out[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_u64(out: &mut [u8], offset: usize, value: u64) {
    out[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

/// A minimal ELF64 relocatable object carrying one `.text` section. This is a
/// test-time transport for the committed decoded bytes, not a committed
/// artefact: `objdump` and `elf_arch` see a normal object with the same
/// instruction stream as the pinned source.
fn build_elf64(machine: u16, text: &[u8]) -> Vec<u8> {
    const SHSTRTAB: &[u8] = b"\0.text\0.shstrtab\0";
    let text_offset = 64usize;
    let strtab_offset = text_offset + text.len();
    let section_offset = (strtab_offset + SHSTRTAB.len() + 7) & !7;
    let mut out = vec![0u8; section_offset + 3 * 64];

    out[0..4].copy_from_slice(b"\x7fELF");
    out[4] = 2; // ELFCLASS64
    out[5] = 1; // ELFDATA2LSB
    out[6] = 1; // EV_CURRENT
    put_u16(&mut out, 16, 1); // ET_REL
    put_u16(&mut out, 18, machine);
    put_u32(&mut out, 20, 1); // EV_CURRENT
    put_u64(&mut out, 40, section_offset as u64);
    put_u16(&mut out, 52, 64); // e_ehsize
    put_u16(&mut out, 58, 64); // e_shentsize
    put_u16(&mut out, 60, 3); // e_shnum
    put_u16(&mut out, 62, 2); // e_shstrndx

    out[text_offset..text_offset + text.len()].copy_from_slice(text);
    out[strtab_offset..strtab_offset + SHSTRTAB.len()].copy_from_slice(SHSTRTAB);

    // Section 0 (null) is already zeroed.
    let text_header = section_offset + 64;
    put_u32(&mut out, text_header, 1); // sh_name = ".text"
    put_u32(&mut out, text_header + 4, 1); // SHT_PROGBITS
    put_u64(&mut out, text_header + 8, 0x6); // ALLOC | EXECINSTR
    put_u64(&mut out, text_header + 24, text_offset as u64);
    put_u64(&mut out, text_header + 32, text.len() as u64);
    put_u64(&mut out, text_header + 48, 4); // sh_addralign

    let strtab_header = section_offset + 128;
    put_u32(&mut out, strtab_header, 7); // sh_name = ".shstrtab"
    put_u32(&mut out, strtab_header + 4, 3); // SHT_STRTAB
    put_u64(&mut out, strtab_header + 24, strtab_offset as u64);
    put_u64(&mut out, strtab_header + 32, SHSTRTAB.len() as u64);
    put_u64(&mut out, strtab_header + 48, 1); // sh_addralign

    out
}

fn synthetic_object(arch: &str, decoded: &Decoded) -> Vec<u8> {
    let machine = match arch {
        "arm" => 0xb7,
        "x86" => 0x3e,
        other => panic!("{MANIFEST}: unknown arch {other:?}"),
    };
    build_elf64(machine, &synthetic_text(arch, &decoded.encodings))
}

/// The decoded instruction slice the classifier consumes, checked against the
/// manifest hash, the recorded step count, and the reconstructed-text hash.
fn pinned_decoded(entry: &Fixture) -> Decoded {
    let path = fixture_root().join(&entry.decoded);
    let bytes = fs::read(&path)
        .unwrap_or_else(|e| panic!("missing decoded fixture {}: {e}", path.display()));
    verify_pinned(&bytes, &entry.decoded_sha256, &path.display().to_string());
    let text = std::str::from_utf8(&bytes)
        .unwrap_or_else(|e| panic!("{}: decoded fixture is not UTF-8: {e}", path.display()));
    let decoded = decode_fixture(text, &path.display().to_string());
    assert_eq!(
        decoded.steps.len(),
        entry.steps,
        "{}: decoded step count disagrees with the manifest",
        path.display()
    );
    for (position, encoding) in decoded.encodings.iter().enumerate() {
        match entry.arch.as_str() {
            "arm" => assert_eq!(
                encoding.len(),
                4,
                "{}: step {} is not one AArch64 word",
                path.display(),
                position + 1
            ),
            "x86" => assert!(
                (1..=15).contains(&encoding.len()),
                "{}: step {} has an impossible x86 encoding length",
                path.display(),
                position + 1
            ),
            other => panic!("{MANIFEST}: unknown arch {other:?}"),
        }
    }
    let reconstructed = synthetic_text(&entry.arch, &decoded.encodings);
    assert_eq!(
        reconstructed.len(),
        entry.text_bytes,
        "{}: reconstructed text length disagrees with the manifest",
        path.display()
    );
    verify_pinned(
        &reconstructed,
        &entry.text_sha256,
        &format!("reconstructed text for {}", path.display()),
    );
    decoded
}

/// The decoded instruction slice for one pinned fixture. A missing file or a
/// hash mismatch is a failure, never a skip.
fn fixture_steps(arch: &str, dir: &str, base: &str) -> Vec<Step> {
    let manifest = load_manifest();
    let entry = fixture_entry(&manifest, arch, dir, base);
    pinned_decoded(entry).steps
}

// --- hermetic repository root for the emit tests -------------------------

static SEQ: AtomicUsize = AtomicUsize::new(0);

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Tmp {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tek-structure-{}-{}-{}",
            std::process::id(),
            tag,
            n
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Tmp(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Materialise the decoded fixtures into a temporary `.bench`: a minimal ELF
/// object reconstructed from each committed instruction slice, plus the corpus
/// excerpt. `emit::build_arm` / `build_x86` therefore read only committed text
/// fixtures; no object file is committed or copied.
fn hermetic_bench(tag: &str) -> Tmp {
    let manifest = load_manifest();
    let tmp = Tmp::new(tag);
    let s2n = tmp.path().join(".bench/s2n-bignum");
    for entry in &manifest.fixtures {
        let decoded = pinned_decoded(entry);
        let object = synthetic_object(&entry.arch, &decoded);
        let destination = s2n
            .join(&entry.arch)
            .join(&entry.dir)
            .join(format!("{}.o", entry.base));
        fs::create_dir_all(destination.parent().expect("object parent")).unwrap();
        fs::write(&destination, object).unwrap();
    }
    let corpus_path = fixture_root().join(&manifest.corpus.path);
    let bytes = fs::read(&corpus_path)
        .unwrap_or_else(|e| panic!("missing corpus fixture {}: {e}", corpus_path.display()));
    verify_pinned(&bytes, &manifest.corpus.sha256, &corpus_path.display().to_string());
    fs::write(tmp.path().join(".bench/problems.json"), bytes).unwrap();
    tmp
}

// --- the pinned object set ----------------------------------------------

/// ARM doubling objects the classifier is tested on:
/// `(dir, base, expected class, limbs)`.
const DOUBLING_ROWS: &[(&str, &str, Class, usize)] = &[
    ("curve25519", "bignum_double_p25519", Class::D1, 4),
    ("p256", "bignum_double_p256", Class::D2, 4),
    ("secp256k1", "bignum_double_p256k1", Class::D3, 4),
    ("p384", "bignum_double_p384", Class::D2, 6),
    ("p521", "bignum_double_p521", Class::D4, 9),
    ("sm2", "bignum_double_sm2", Class::D2, 4),
];

/// Adjacent ARM shapes that must stay `Unknown`.
const ADJACENT_ROWS: &[(&str, &str)] = &[
    ("generic", "bignum_moddouble"),
    ("p256", "bignum_triple_p256"),
    ("secp256k1", "bignum_triple_p256k1"),
    ("p521", "bignum_triple_p521"),
    ("p256", "bignum_half_p256"),
    ("secp256k1", "bignum_half_p256k1"),
];

const FAST_MUL_BASES: &[&str] = &[
    "bignum_sqr_4_8_alt",
    "bignum_mul_4_8_alt",
    "bignum_sqr_6_12_alt",
    "bignum_mul_6_12_alt",
    "bignum_sqr_8_16_alt",
    "bignum_mul_8_16_alt",
    "bignum_sqr_4_8",
    "bignum_mul_4_8",
    "bignum_sqr_6_12",
    "bignum_mul_6_12",
    "bignum_sqr_8_16",
    "bignum_mul_8_16",
];

#[test]
fn the_doubling_postcondition_is_parsed_by_the_emitter() {
    let manifest = load_manifest();
    let path = fixture_root().join(&manifest.corpus.path);
    let bytes = fs::read(&path)
        .unwrap_or_else(|e| panic!("missing corpus fixture {}: {e}", path.display()));
    verify_pinned(&bytes, &manifest.corpus.sha256, &path.display().to_string());
    let corpus = json::parse(&bytes).expect("parse corpus fixture");
    let entries = corpus
        .as_obj()
        .expect("corpus fixture is an object")
        .len();
    assert_eq!(
        entries, manifest.corpus.tasks,
        "corpus fixture task count disagrees with the manifest"
    );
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
            .unwrap_or_else(|| panic!("corpus fixture has no query for {task}"));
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
    for &(dir, base, expected, limbs) in DOUBLING_ROWS {
        let steps = fixture_steps("arm", dir, base);
        let shape = shape::classify(&steps);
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
    }
}

#[test]
fn adjacent_shapes_are_not_forced_into_a_d_class() {
    for &(dir, base) in ADJACENT_ROWS {
        let steps = fixture_steps("arm", dir, base);
        let shape = shape::classify(&steps);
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

#[test]
fn schoolbook_square_is_recognised_by_its_decoded_relations() {
    let alt = fixture_steps("arm", "fastmul", "bignum_sqr_4_8_alt");
    assert_eq!(shape::classify_mul(&alt), MulClass::Schoolbook);

    // The sibling Karatsuba object is refused for the relations it has, each
    // of which is outside the unsigned column-sum engine.
    let kar = fixture_steps("arm", "fastmul", "bignum_sqr_4_8");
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

#[test]
fn the_schoolbook_square_routes_and_the_karatsuba_square_takes_the_signed_close() {
    // The decision is on the decoded object, so a Develop policy (no held-out
    // manifest) is enough to reach `build_arm`. The objects and corpus come
    // from the committed fixtures materialised into a temporary `.bench`.
    let bench = hermetic_bench("routes");
    let policy = GuardPolicy::new(Mode::Develop, None, bench.path(), &guard::default_held_out())
        .expect("develop policy");
    let alt = "arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT";
    let info = emit::build_arm("sqr", alt, &policy, bench.path())
        .unwrap_or_else(|e| panic!("{alt}: {e}"));
    assert!(info.tactic.contains("TEKMERION_ARM_ACCSTEPS_TAC"), "{}", info.tactic);
    assert!(info.tactic.contains("REAL_ARITH_TAC"), "{}", info.tactic);
    assert!(info.tactic.contains("EXPAND_TAC \"a\""), "{}", info.tactic);
    assert!(info.accumulate.contains(&2) && info.accumulate.contains(&3));

    // The Karatsuba sibling is now closed by the signed/mixed-width route: its
    // relations match the recogniser, so it must emit an answer rather than
    // refuse.  The answer is the structure-derived block proof, not a schoolbook
    // column sum.
    let kar = "arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT";
    let info = emit::build_arm("sqr", kar, &policy, bench.path())
        .unwrap_or_else(|e| panic!("{kar}: {e}"));
    assert!(info.tactic.contains("BIGNUM_LDIGITIZE_TAC"), "{}", info.tactic);
    assert!(info.tactic.contains("BRIDGE_UMULL32_LIFT"), "{}", info.tactic);
    assert!(info.tactic.contains("BRIDGE_WORD_SPLIT32"), "{}", info.tactic);
    assert!(info.tactic.contains("carry_s48"), "{}", info.tactic);
    assert!(
        info.tactic.contains("BIGNUM_OF_WORDLIST_SPLIT_RULE(2,2)"),
        "{}",
        info.tactic
    );
    assert!(
        emit::route_support_sources(&info.tactic).contains(&"tools/bridge_signed.ml"),
        "the signed close must inline its certificate"
    );
    assert_eq!(info.accumulate, KARATSUBA_SQR_4_8_ACCUMULATE);
}

// --- Karatsuba signed/mixed-width square recogniser ----------------------

/// The accumulate set derived from the decoded block structure of the 4x8
/// Karatsuba square (the union of the three `sqr2` carry chains, the borrow
/// difference, the `H+L_hi` add and the `-M` combine).  This is the same set the
/// upstream human proof lists by hand; here it comes from the blocks.
const KARATSUBA_SQR_4_8_ACCUMULATE: &[usize] = &[
    7, 9, 14, 16, 18, 19, 20, 21, 22, 23, 24, 29, 31, 36, 38, 40, 41, 42, 43, 44, 45, 46, 47,
    48, 51, 53, 54, 55, 56, 57, 62, 64, 69, 71, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84,
    85, 86, 87, 88, 89, 90,
];

/// The 3-limb-half ADK square's derived accumulate set: every `mul`/`adds`/
/// `adcs`/`adc` whose destination is not `xzr`.  This equals the upstream
/// `bignum_sqr_6_12` hand list, but here it is read off the decoded slice.
const KARATSUBA_SQR_6_12_ACCUMULATE: &[usize] = &[
    4, 5, 6, 7, 9, 10, 12, 14, 16, 20, 21, 22, 23, 24, 25, 27, 29, 31, 33, 35, 36, 37, 38, 40,
    41, 43, 45, 47, 51, 52, 53, 54, 55, 56, 58, 60, 62, 64, 66, 67, 68, 72, 73, 74, 75, 76,
    77, 78, 79, 80, 81, 82, 88, 94, 95, 96, 97, 98, 104, 110, 111, 112, 113, 119, 125, 126,
    127, 128, 129, 130, 131, 132, 133, 134, 136, 139, 142, 145, 148, 151, 154, 157, 160,
];

#[test]
fn the_karatsuba_square_recogniser_reads_the_decoded_blocks() {
    let steps = fixture_steps("arm", "fastmul", "bignum_sqr_4_8");
    let plan = shape::classify_karatsuba_sqr(&steps, 4, 94)
        .unwrap_or_else(|e| panic!("sqr_4_8 must be recognised, got {e}"));
    assert_eq!(plan.limbs, 4);
    assert_eq!(plan.half, 2);
    assert_eq!((plan.lo_limb, plan.hi_limb), (0, 2));
    assert_eq!(plan.lo_sq.in_lo, "x2");
    assert_eq!(plan.lo_sq.in_hi, "x3");
    assert_eq!(plan.hi_sq.in_lo, "x4");
    assert_eq!(plan.hi_sq.in_hi, "x5");
    assert_eq!(plan.lo_sq.out_step, [7, 22, 23, 24]);
    assert_eq!(plan.hi_sq.out_step, [29, 44, 45, 46]);
    assert_eq!(plan.diff.out_step, [51, 53]);
    assert_eq!(plan.diff.borrow_step, 48);
    assert_eq!(plan.aug.out_step, [54, 55, 56, 57]);
    assert_eq!(plan.mid_sq.out_step, [62, 77, 78, 79]);
    assert_eq!((plan.final_first, plan.final_last), (80, 90));
    assert_eq!(plan.last, 94);
    assert_eq!(plan.accumulate, KARATSUBA_SQR_4_8_ACCUMULATE);
}

#[test]
fn the_karatsuba_recogniser_refuses_objects_whose_relations_differ() {
    // The schoolbook sibling has no `sqr2` blocks at all.
    let alt = fixture_steps("arm", "fastmul", "bignum_sqr_4_8_alt");
    assert!(shape::classify_karatsuba_sqr(&alt, 4, 49).is_err());

    // The product sibling uses `lsl #32`/sign-magnitude, not the square pattern.
    let mul = fixture_steps("arm", "fastmul", "bignum_mul_4_8");
    assert!(shape::classify_karatsuba_sqr(&mul, 4, 136).is_err());

    // The larger recursive Karatsuba squares do not have the three-block
    // 2-way shape; they must be refused, not reproved.
    for (base, limbs, executed) in [
        ("bignum_sqr_6_12", 6, 161),
        ("bignum_sqr_8_16", 8, 368),
    ] {
        let steps = fixture_steps("arm", "fastmul", base);
        assert!(
            shape::classify_karatsuba_sqr(&steps, limbs, executed).is_err(),
            "{base} must not match the 2-way square recogniser"
        );
    }

    // A single wrong relation in an otherwise matching slice is caught: the
    // `H + L_hi` addend must be the top two limbs of L.
    let mut broken = fixture_steps("arm", "fastmul", "bignum_sqr_4_8");
    let aug = &mut broken[53]; // step 54: `adds x10, x10, x8`
    assert_eq!(aug.mnemonic, "adds");
    aug.operands[2] = "x99".to_string();
    assert_eq!(
        shape::classify_karatsuba_sqr(&broken, 4, 94),
        Err("karatsuba-augment-addend")
    );
}

// --- Karatsuba signed product recogniser (muldiffn, sign register) -------

#[test]
fn the_karatsuba_product_recogniser_reads_the_decoded_blocks() {
    let steps = fixture_steps("arm", "fastmul", "bignum_mul_4_8");
    let plan = shape::classify_karatsuba_mul(&steps, 4, 136)
        .unwrap_or_else(|e| panic!("mul_4_8 must be recognised, got {e}"));
    assert_eq!(plan.limbs, 4);
    assert_eq!(plan.half, 2);
    assert_eq!((plan.lo_limb, plan.hi_limb), (0, 2));

    // The `lsl #32` split names (x3,x4) x (x5,x6) for both halves; the high
    // half is the same registers reloaded at offset 2 limbs.
    assert_eq!(
        (plan.lo.in_lo.as_str(), plan.lo.in_hi.as_str()),
        ("x3", "x4")
    );
    assert_eq!(
        (plan.lo.other_lo.as_str(), plan.lo.other_hi.as_str()),
        ("x5", "x6")
    );
    assert_eq!(plan.lo.out, ["x7", "x8", "x9", "x10"]);
    assert_eq!(plan.lo.out_step, [12, 32, 34, 35]);
    assert_eq!(plan.hi.out, ["x11", "x12", "x13", "x14"]);
    assert_eq!(plan.hi.out_step, [47, 67, 69, 70]);

    // The sign-magnitude differences: x_hi - x_lo and y_lo - y_hi.
    assert_eq!(plan.diff_x.minuend, ["x3", "x4"]);
    assert_eq!(plan.diff_x.subtrahend, ["x15", "x16"]);
    assert_eq!(plan.diff_x.mag, ["x3", "x4"]);
    assert_eq!(plan.diff_x.borrow_step, 74);
    assert_eq!(plan.diff_x.mask, "x16");
    assert_eq!(plan.diff_y.minuend, ["x15", "x17"]);
    assert_eq!(plan.diff_y.subtrahend, ["x5", "x6"]);
    assert_eq!(plan.diff_y.mag, ["x5", "x6"]);
    assert_eq!(plan.diff_y.borrow_step, 78);
    assert_eq!(plan.diff_y.mask, "x17");
    assert_eq!(plan.sign_step, 88);
    assert_eq!(plan.sign_reg, "x16");

    assert_eq!(plan.aug.out_step, [89, 90, 91, 92]);
    assert_eq!(plan.aug.addend, ["x9", "x10"]);
    assert_eq!(plan.mid.out, ["x2", "x17", "x15", "x1"]);
    assert_eq!(plan.mid.out_step, [93, 112, 114, 115]);
    assert_eq!((plan.final_first, plan.final_last), (116, 132));
    assert_eq!(
        plan.final_out,
        ["x7", "x8", "x9", "x10", "x11", "x12", "x13", "x14"]
    );
    assert_eq!(plan.final_out_step, [12, 32, 124, 126, 128, 130, 131, 132]);
    assert_eq!(plan.last, 136);
}

#[test]
fn the_karatsuba_product_recogniser_flips_on_one_relation() {
    // A single mutated relation in an otherwise matching slice changes the
    // verdict: the `H + L_hi` addend must be the top two limbs of L, and the
    // middle product must consume the two magnitudes.
    let mut broken = fixture_steps("arm", "fastmul", "bignum_mul_4_8");
    let aug = &mut broken[88]; // step 89: `adds x11, x11, x9`
    assert_eq!(aug.mnemonic, "adds");
    aug.operands[2] = "x99".to_string();
    assert_eq!(
        shape::classify_karatsuba_mul(&broken, 4, 136),
        Err("karatsuba-mul-augment-addend")
    );

    let mut wrong_mid = fixture_steps("arm", "fastmul", "bignum_mul_4_8");
    let m = &mut wrong_mid[92]; // step 93: `mul x2, x3, x5`
    assert_eq!(m.mnemonic, "mul");
    m.operands[1] = "x99".to_string();
    assert_eq!(
        shape::classify_karatsuba_mul(&wrong_mid, 4, 136),
        Err("karatsuba-mul-middle-low-input")
    );
}

#[test]
fn the_karatsuba_product_recogniser_refuses_other_recursions() {
    // The schoolbook sibling has none of the `muldiffn` blocks.
    let alt = fixture_steps("arm", "fastmul", "bignum_mul_4_8_alt");
    assert!(shape::classify_karatsuba_mul(&alt, 4, 71).is_err());

    // The 3-limb-half objects use the ADK 3x3 macro, and the 8_16 objects are
    // SIMD; none has the 2x2 `muldiffn` product shape.
    for (base, limbs, executed) in [
        ("bignum_mul_6_12", 6, 271),
        ("bignum_mul_8_16", 8, 499),
    ] {
        let steps = fixture_steps("arm", "fastmul", base);
        assert!(
            shape::classify_karatsuba_mul(&steps, limbs, executed).is_err(),
            "{base} must not match the 2x2 product recogniser"
        );
    }

    // The square sibling must not be admitted by the product recogniser either.
    let sqr = fixture_steps("arm", "fastmul", "bignum_sqr_4_8");
    assert!(shape::classify_karatsuba_mul(&sqr, 4, 94).is_err());
}

// --- Karatsuba 3-limb-half ADK square (direct halves + signed cross) ------

#[test]
fn the_karatsuba_adk_square_recogniser_reads_the_decoded_blocks() {
    let steps = fixture_steps("arm", "fastmul", "bignum_sqr_6_12");
    let plan = shape::classify_karatsuba_sqr_adk(&steps, 6, 161)
        .unwrap_or_else(|e| panic!("sqr_6_12 must be recognised, got {e}"));
    assert_eq!(plan.limbs, 6);
    assert_eq!(plan.half, 3);
    assert_eq!((plan.lo_limb, plan.hi_limb), (0, 3));
    assert_eq!(plan.lo_sq.input, ["x2", "x3", "x4"]);
    assert_eq!(plan.hi_sq.input, ["x5", "x6", "x7"]);
    assert_eq!(plan.cross_first, 66);
    assert_eq!(plan.cross_out, ["x8", "x9", "x10", "x11", "x12", "x13"]);
    assert_eq!(plan.last, 161);
    // The accumulate set is derived from the slice: every `mul`/`adds`/`adcs`/
    // `adc` whose destination is not `xzr`.  It equals the upstream hand list.
    assert_eq!(
        plan.accumulate,
        vec![
            4, 5, 6, 7, 9, 10, 12, 14, 16, 20, 21, 22, 23, 24, 25, 27, 29, 31, 33, 35, 36,
            37, 38, 40, 41, 43, 45, 47, 51, 52, 53, 54, 55, 56, 58, 60, 62, 64, 66, 67, 68,
            72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 88, 94, 95, 96, 97, 98, 104, 110,
            111, 112, 113, 119, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 136, 139,
            142, 145, 148, 151, 154, 157, 160,
        ]
    );
}

#[test]
fn the_karatsuba_adk_square_recogniser_flips_on_one_relation() {
    // The cross term must multiply `low[i]` by `high[i]`; changing one operand
    // of the first cross `mul` breaks that decoded relation.
    let mut broken = fixture_steps("arm", "fastmul", "bignum_sqr_6_12");
    let cross = &mut broken[65]; // step 66: `mul x8, x2, x5`
    assert_eq!(cross.mnemonic, "mul");
    cross.operands[1] = "x99".to_string();
    assert_eq!(
        shape::classify_karatsuba_sqr_adk(&broken, 6, 161),
        Err("karatsuba-adk-square-cross-operand")
    );

    // A correction that compares registers outside the halves is refused too.
    let mut wrong = fixture_steps("arm", "fastmul", "bignum_sqr_6_12");
    let corr = &mut wrong[82]; // step 83: `subs x17, x2, x3`
    assert_eq!(corr.mnemonic, "subs");
    corr.operands[2] = "x99".to_string();
    assert_eq!(
        shape::classify_karatsuba_sqr_adk(&wrong, 6, 161),
        Err("karatsuba-adk-square-correction-low")
    );
}

#[test]
fn the_karatsuba_adk_square_recogniser_refuses_other_recursions() {
    let mul = fixture_steps("arm", "fastmul", "bignum_mul_6_12");
    assert!(shape::classify_karatsuba_sqr_adk(&mul, 6, 269).is_err());

    let sqr48 = fixture_steps("arm", "fastmul", "bignum_sqr_4_8");
    assert!(shape::classify_karatsuba_sqr_adk(&sqr48, 4, 94).is_err());

    let sqr816 = fixture_steps("arm", "fastmul", "bignum_sqr_8_16");
    assert!(shape::classify_karatsuba_sqr_adk(&sqr816, 8, 368).is_err());
}

// --- Karatsuba 3-limb-half ADK product (`mul3` + `muldiffnadd`) -----------

#[test]
fn the_karatsuba_adk_product_recogniser_reads_the_decoded_blocks() {
    let steps = fixture_steps("arm", "fastmul", "bignum_mul_6_12");
    let plan = shape::classify_karatsuba_mul_adk(&steps, 6, 269)
        .unwrap_or_else(|e| panic!("mul_6_12 must be recognised, got {e}"));
    assert_eq!(plan.limbs, 6);
    assert_eq!(plan.half, 3);
    assert_eq!((plan.lo_limb, plan.hi_limb), (0, 3));
    assert_eq!(plan.lo, ["x3", "x4", "x5"]);
    assert_eq!(plan.other, ["x6", "x7", "x8"]);
    assert_eq!(plan.lo_first, 6);
    assert_eq!(plan.hi_first, 75);
    assert_eq!(plan.mid_first, 175);
    assert_eq!(plan.last, 269);
}

#[test]
fn the_karatsuba_adk_product_recogniser_flips_on_one_relation() {
    // The upper ADK block must multiply the same register file as the lower
    // one; changing one operand makes it a different (wrong) product.
    let mut broken = fixture_steps("arm", "fastmul", "bignum_mul_6_12");
    let hi = &mut broken[74]; // step 75: `mul x20, x3, x6`
    assert_eq!(hi.mnemonic, "mul");
    hi.operands[2] = "x99".to_string();
    assert_eq!(
        shape::classify_karatsuba_mul_adk(&broken, 6, 269),
        Err("karatsuba-adk-mul-half-registers")
    );
}

#[test]
fn the_karatsuba_adk_product_recogniser_refuses_other_recursions() {
    let sqr = fixture_steps("arm", "fastmul", "bignum_sqr_6_12");
    assert!(shape::classify_karatsuba_mul_adk(&sqr, 6, 161).is_err());

    let mul48 = fixture_steps("arm", "fastmul", "bignum_mul_4_8");
    assert!(shape::classify_karatsuba_mul_adk(&mul48, 4, 136).is_err());

    let mul816 = fixture_steps("arm", "fastmul", "bignum_mul_8_16");
    assert!(shape::classify_karatsuba_mul_adk(&mul816, 8, 499).is_err());
}

#[test]
fn the_karatsuba_adk_siblings_take_their_closes() {
    let bench = hermetic_bench("adk-routes");
    let policy = GuardPolicy::new(Mode::Develop, None, bench.path(), &guard::default_held_out())
        .expect("develop policy");

    let sqr = "arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT";
    let info = emit::build_arm("sqr", sqr, &policy, bench.path())
        .unwrap_or_else(|e| panic!("{sqr}: {e}"));
    assert!(info.tactic.contains("BIGNUM_DIGITIZE_TAC"), "{}", info.tactic);
    assert!(info.tactic.contains("BRIDGE_SIGN_REGISTER"), "{}", info.tactic);
    assert!(
        info.tactic.contains("BRIDGE_SIGN_MAGNITUDE_PRODUCT"),
        "{}",
        info.tactic
    );
    assert_eq!(info.accumulate, KARATSUBA_SQR_6_12_ACCUMULATE);
    assert!(
        emit::route_support_sources(&info.tactic).contains(&"tools/bridge_signed.ml"),
        "the signed close must inline its certificate"
    );

    // The product sibling is the ported upstream staged proof, gated by the ADK
    // product recogniser.
    let mul = "arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT";
    let info = emit::build_arm("mul", mul, &policy, bench.path())
        .unwrap_or_else(|e| panic!("{mul}: {e}"));
    assert!(info.tactic.contains("ADK_36_TAC"), "{}", info.tactic);
    assert!(info.tactic.contains("BIGNUM_MUL_6_12_EXEC"), "{}", info.tactic);
}

/// The real fastmul family, keyed by
/// `(base, op, digits, entry_steps, executed_steps)`.  `digits` is the number
/// of limbs in each input (the result is twice that); `entry_steps` is the
/// prologue decoded at `entry/4` and `executed_steps` is the queried
/// `(end - entry) / 4` span.  The simulated state labels are decoded positions
/// (the coordinate `TEKMERION_LIVENESS` consumes), so the emitted range is
/// `(entry_steps + 1 -- entry_steps + executed_steps)`.
const SCHOOLBOOK_ALT: &[(&str, &str, usize, usize, usize)] = &[
    ("bignum_sqr_4_8_alt", "sqr", 4, 0, 49),
    ("bignum_mul_4_8_alt", "mul", 4, 0, 71),
    ("bignum_sqr_6_12_alt", "sqr", 6, 1, 99),
    ("bignum_mul_6_12_alt", "mul", 6, 1, 155),
    ("bignum_sqr_8_16_alt", "sqr", 8, 4, 166),
    ("bignum_mul_8_16_alt", "mul", 8, 3, 271),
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
    for &(base, _, _, _, _) in SCHOOLBOOK_ALT {
        let steps = fixture_steps("arm", "fastmul", base);
        assert_eq!(shape::classify_mul(&steps), MulClass::Schoolbook, "{base}");
    }
}

#[test]
fn every_karatsuba_sibling_is_refused_on_its_relations() {
    // This is the *schoolbook column-sum* classifier only: none of the six
    // Karatsuba siblings has the 64x64 mul/umulh + unsigned adds/adcs shape.
    // `sqr_4_8` is admitted separately by `classify_karatsuba_sqr` (see the
    // recogniser tests above); the signed route never widens this classifier.
    for &base in KARATSUBA_SIBLINGS {
        let steps = fixture_steps("arm", "fastmul", base);
        let class = shape::classify_mul(&steps);
        assert!(!class.is_schoolbook(), "{base} must not be schoolbook");
        assert!(
            matches!(class, MulClass::Other(reason) if reason != "no-partial-product"),
            "{base}: expected a named structural reason, got {class:?}"
        );
    }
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
    let bench = hermetic_bench("arm-column-sum");
    let policy = GuardPolicy::new(Mode::Develop, None, bench.path(), &guard::default_held_out())
        .expect("develop policy");
    for &(base, op, _digits, entry_steps, executed) in SCHOOLBOOK_ALT {
        let task = format!("arm.{base}.{}_CORRECT", base.to_uppercase());
        let info = emit::build_arm(op, &task, &policy, bench.path())
            .unwrap_or_else(|e| panic!("{task}: {e}"));
        let t = &info.tactic;
        assert!(t.contains("ACCSTEPS_TAC"), "{base}: {t}");
        // The state labels are decoded instruction positions, the coordinate
        // the emitted liveness filter consumes.  A non-zero entry therefore
        // starts the range after the prologue; naming the first executed
        // instruction `s1` made the filter read the wrong flag epochs and drop
        // live carry facts.
        let first = entry_steps + 1;
        let stop = entry_steps + executed;
        assert!(
            t.contains(&format!("({first}--{stop})")),
            "{base}: expected the decoded-position span ({first}--{stop}): {t}"
        );
        if entry_steps > 0 {
            assert!(
                !t.contains(&format!("(1--{executed})")),
                "{base}: the old execution-ordinal span (1--{executed}) must be gone: {t}"
            );
        }
        assert!(info.last == stop, "{base}: last={} expected={stop}", info.last);
        assert!(t.contains("ACCUMULATOR_POP_ASSUM_LIST"), "{base}: {t}");
        assert!(t.contains("DECARRY_RULE"), "{base}: {t}");
        assert!(t.ends_with("REAL_ARITH_TAC"), "{base}: does not close with REAL_ARITH_TAC");
        // A square substitutes one operand; a product substitutes both.  The
        // shape of the tail follows the parsed conclusion, not the task id.
        if op == "sqr" {
            assert!(t.contains("EXPAND_TAC \"a\""), "{base}: {t}");
            assert!(!t.contains("MAP_EVERY EXPAND_TAC"), "{base}: {t}");
        } else {
            assert!(
                t.contains("MAP_EVERY EXPAND_TAC [\"a\"; \"b\"]"),
                "{base}: {t}"
            );
        }
        assert_balanced(t);
    }
}

// --- x86 multiplication slice -------------------------------------------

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
    for &(base, _) in X86_SCHOOLBOOK_ALT {
        let steps = fixture_steps("x86", "fastmul", base);
        assert_eq!(
            shape::classify_mul_x86(&steps),
            MulClass::Schoolbook,
            "{base}"
        );
    }
}

#[test]
fn every_x86_karatsuba_sibling_is_refused_on_its_relations() {
    for &base in X86_KARATSUBA_SIBLINGS {
        let steps = fixture_steps("x86", "fastmul", base);
        let class = shape::classify_mul_x86(&steps);
        assert!(!class.is_schoolbook(), "{base} must not be schoolbook");
        assert!(
            matches!(class, MulClass::Other(reason) if reason != "no-partial-product"),
            "{base}: expected a named structural reason, got {class:?}"
        );
    }
}

/// The six non-`alt` x86 objects are a single `mulx` + dual-carry structure:
/// the schoolbook rule refuses them, while the dedicated recogniser reads the
/// products and both carry chains from the same decoded slice.
#[test]
fn every_x86_non_alt_object_is_a_recognised_mulx_dual_carry_slice() {
    for &base in X86_KARATSUBA_SIBLINGS {
        let steps = fixture_steps("x86", "fastmul", base);
        let plan = shape::classify_mulx_dual_carry(&steps)
            .unwrap_or_else(|e| panic!("{base}: refused with {e}"));
        assert!(!plan.mulx.is_empty(), "{base}: no mulx product");
        assert!(!plan.adcx.is_empty(), "{base}: no adcx chain");
        assert!(!plan.adox.is_empty(), "{base}: no adox chain");
    }
}

/// One flipped relation on a pinned object must refuse the slice.
#[test]
fn one_flipped_mulx_relation_refuses_a_real_object() {
    let steps = fixture_steps("x86", "fastmul", "bignum_mul_4_8");
    assert!(shape::classify_mulx_dual_carry(&steps).is_ok());
    let mut flipped = steps.clone();
    let adcx = flipped
        .iter()
        .position(|s| s.mnemonic == "adcx")
        .expect("the fixture has an adcx");
    flipped[adcx].operands[1] = "rbp".to_string();
    let verdict = shape::classify_mulx_dual_carry(&flipped);
    assert!(
        matches!(verdict, Err("mulx-half-unused") | Err("dual-carry-source-not-product")),
        "expected a named refusal, got {verdict:?}"
    );
}

#[test]
fn every_x86_non_alt_size_emits_the_full_span_column_sum_answer() {
    let bench = hermetic_bench("x86-mulx-column-sum");
    let policy = GuardPolicy::new(Mode::Develop, None, bench.path(), &guard::default_held_out())
        .expect("develop policy");
    let roles: &[(&str, &str)] = &[
        ("bignum_mul_4_8", "mul"),
        ("bignum_sqr_4_8", "sqr"),
        ("bignum_mul_6_12", "mul"),
        ("bignum_sqr_6_12", "sqr"),
        ("bignum_mul_8_16", "mul"),
        ("bignum_sqr_8_16", "sqr"),
    ];
    for &(base, op) in roles {
        let task = format!("x86.{base}.{}_CORRECT", base.to_uppercase());
        let info = emit::build_x86(op, &task, &policy, bench.path())
            .unwrap_or_else(|e| panic!("{task}: {e}"));
        let t = &info.tactic;
        assert!(t.contains("X86_ACCSTEPS_TAC"), "{base}: {t}");
        assert!(t.contains("ACCUMULATOR_POP_ASSUM_LIST"), "{base}: {t}");
        assert!(t.contains("DECARRY_RULE"), "{base}: {t}");
        assert!(t.ends_with("REAL_ARITH_TAC"), "{base}: {t}");
        // The `mulx` route accumulates the whole decoded span: every carry
        // relation (both chains) and every product is in the set.
        let span: Vec<usize> = (1..=info.last).collect();
        assert_eq!(info.accumulate, span, "{base}: not the full decoded span");
        assert_balanced(t);
    }
}

#[test]
fn every_x86_schoolbook_alt_size_emits_the_x86_column_sum_answer() {
    let bench = hermetic_bench("x86-column-sum");
    let policy = GuardPolicy::new(Mode::Develop, None, bench.path(), &guard::default_held_out())
        .expect("develop policy");
    for &(base, op) in X86_SCHOOLBOOK_ALT {
        let task = format!("x86.{base}.{}_CORRECT", base.to_uppercase());
        let info = emit::build_x86(op, &task, &policy, bench.path())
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
        if op == "sqr" {
            assert!(t.contains("EXPAND_TAC \"a\""), "{base}: {t}");
            assert!(!t.contains("MAP_EVERY EXPAND_TAC"), "{base}: {t}");
        } else {
            assert!(
                t.contains("MAP_EVERY EXPAND_TAC [\"a\"; \"b\"]"),
                "{base}: {t}"
            );
        }
        assert_balanced(t);
    }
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

// --- opt-in cross-check against the live bench ---------------------------

/// With `TEKMERION_REAL_OBJECTS=1`, prove the committed fixtures still agree
/// with the live objects under `.bench` (or `TEKMERION_BENCH_ROOT`). Unset, the
/// test does nothing; it never replaces or weakens the hermetic assertions.
#[test]
fn pinned_fixtures_agree_with_live_bench_objects() {
    let opt_in = std::env::var(REAL_OBJECTS_ENV).ok().as_deref() == Some("1");
    if !opt_in {
        return;
    }
    let manifest = load_manifest();
    let bench = bench_root();
    let mut checked = 0;
    for entry in &manifest.fixtures {
        let relative = entry
            .source
            .strip_prefix(".bench/")
            .unwrap_or(&entry.source);
        let live = bench.join(relative);
        let bytes = fs::read(&live).unwrap_or_else(|e| {
            panic!(
                "{REAL_OBJECTS_ENV}=1 but the live object {} is unreadable: {e}",
                live.display()
            )
        });
        verify_pinned(
            &bytes,
            &entry.object_sha256,
            &format!("live object {}", live.display()),
        );
        let arch = if entry.arch == "x86" { Some("x86") } else { None };
        let live_steps = disasm::disassemble(&live, None, arch)
            .unwrap_or_else(|e| panic!("{}: {e}", live.display()));
        let pinned = pinned_decoded(entry);
        assert_eq!(
            live_steps.len(),
            pinned.steps.len(),
            "{}: live step count",
            live.display()
        );
        for (live_step, pinned_step) in live_steps.iter().zip(&pinned.steps) {
            assert_eq!(
                (
                    live_step.index,
                    live_step.mnemonic.as_str(),
                    live_step.operands.as_slice()
                ),
                (
                    pinned_step.index,
                    pinned_step.mnemonic.as_str(),
                    pinned_step.operands.as_slice()
                ),
                "{}: decoded slice disagrees at step {}",
                live.display(),
                live_step.index
            );
        }
        checked += 1;
    }
    assert!(checked > 0, "the manifest pins no fixtures");

    let live_corpus_path = bench.join("problems.json");
    let live_corpus = json::parse(
        &fs::read(&live_corpus_path)
            .unwrap_or_else(|e| panic!("{}: {e}", live_corpus_path.display())),
    )
    .unwrap_or_else(|e| panic!("{}: {e}", live_corpus_path.display()));
    let pinned_corpus_path = fixture_root().join(&manifest.corpus.path);
    let pinned_corpus = json::parse(
        &fs::read(&pinned_corpus_path)
            .unwrap_or_else(|e| panic!("{}: {e}", pinned_corpus_path.display())),
    )
    .unwrap_or_else(|e| panic!("{}: {e}", pinned_corpus_path.display()));
    for (task, pinned_entry) in pinned_corpus.as_obj().expect("pinned corpus object") {
        let live_entry = live_corpus
            .get(task)
            .unwrap_or_else(|| panic!("{}: live corpus has no {task}", live_corpus_path.display()));
        assert_eq!(
            pinned_entry.get("query").and_then(Json::as_str),
            live_entry.get("query").and_then(Json::as_str),
            "{task}: query disagrees with the live corpus"
        );
        let theorem = |entry: &Json| {
            entry
                .get("json")
                .and_then(|j| j.get("theorem_name"))
                .and_then(Json::as_str)
                .map(str::to_string)
        };
        assert_eq!(
            theorem(pinned_entry),
            theorem(live_entry),
            "{task}: theorem_name disagrees with the live corpus"
        );
    }
    eprintln!(
        "cross-check: {checked} objects and {} corpus entries agree with {}",
        pinned_corpus.as_obj().map_or(0, BTreeMap::len),
        bench.display()
    );
}

/// The Montgomery recogniser's flip on a live object: the 4-limb word-carry
/// object is accepted, changing the `n'`-constant (the constant multiply) is
/// refused, and changing every shifted `m*n` add is refused.  Opt-in via
/// `TEKMERION_REAL_OBJECTS=1`; reads `.bench`, commits no object file.
#[test]
#[ignore]
fn the_montgomery_recogniser_flips_on_a_real_object() {
    if std::env::var(REAL_OBJECTS_ENV).ok().as_deref() != Some("1") {
        return;
    }
    let obj = bench_root().join("s2n-bignum/arm/p256/bignum_montmul_p256_alt.o");
    let steps = disasm::disassemble(&obj, None, None)
        .unwrap_or_else(|e| panic!("{}: {e}", obj.display()));
    let plan = shape::classify_montmul(&steps, shape::ModMulOp::Mul, 4)
        .expect("live Montgomery object is recognised");
    assert_eq!(plan.idiom, shape::MontIdiom::WordCarry);
    assert_eq!(plan.selects, 4);

    // (1) Change the n'-constant load.  Every rotation multiplies by it, so the
    // relation `m = t0*n'` is gone and the recogniser must refuse.
    let mut no_constant = steps.clone();
    // The assembler encodes `n' = 0xFFFFFFFF00000001` as `mov xN, #-0xffffffff`.
    let constant = no_constant
        .iter()
        .position(|s| {
            matches!(s.mnemonic.as_str(), "mov" | "movz")
                && s.operands.iter().skip(1).any(|o| o == "#-0xffffffff")
        })
        .expect("the n' constant load is decoded");
    let imm = no_constant[constant]
        .operands
        .iter()
        .position(|o| o == "#-0xffffffff")
        .unwrap();
    no_constant[constant].operands[imm] = "#-0xfffffffd".to_string();
    assert!(
        shape::classify_montmul(&no_constant, shape::ModMulOp::Mul, 4).is_err(),
        "changing the n' constant must change the verdict"
    );

    // (2) Change every `lsl #32` in the shifted `m*n` add.  No rotation has
    // the carry-cancelling shift any more, so the recogniser must refuse.
    let mut no_shift = steps.clone();
    let mut changed = 0;
    for step in &mut no_shift {
        if step.mnemonic == "adds" {
            for operand in &mut step.operands {
                if operand.contains("lsl") && operand.contains("#32") {
                    *operand = "lsl #31".to_string();
                    changed += 1;
                }
            }
        }
    }
    assert!(changed > 0, "the object has a shifted add");
    assert!(
        shape::classify_montmul(&no_shift, shape::ModMulOp::Mul, 4).is_err(),
        "changing the shifted m*n add must change the verdict"
    );
}

/// The x86 `_alt` Montgomery recogniser on the live objects: all six are
/// recognised with the expected idiom and result-store boundary; removing a
/// `cmov` select (4-limb), the `sbb`/`sub` borrow chain (6-limb), or the 9-bit
/// `shrd` fold (9-limb) changes the verdict.  Opt-in via
/// `TEKMERION_REAL_OBJECTS=1`; reads `.bench`, commits no object file.
#[test]
#[ignore]
fn the_x86_montgomery_recogniser_flips_on_real_objects() {
    if std::env::var(REAL_OBJECTS_ENV).ok().as_deref() != Some("1") {
        return;
    }
    let cases = [
        (
            "s2n-bignum/x86/p256/bignum_montmul_p256_alt.o",
            9i64,
            4usize,
            shape::ModMulOp::Mul,
            shape::MontIdiom::WordCarry,
            167usize,
        ),
        (
            "s2n-bignum/x86/p256/bignum_montsqr_p256_alt.o",
            9,
            4,
            shape::ModMulOp::Sqr,
            shape::MontIdiom::WordCarry,
            137,
        ),
        (
            "s2n-bignum/x86/p384/bignum_montmul_p384_alt.o",
            10,
            6,
            shape::ModMulOp::Mul,
            shape::MontIdiom::WordCarry,
            362,
        ),
        (
            "s2n-bignum/x86/p384/bignum_montsqr_p384_alt.o",
            10,
            6,
            shape::ModMulOp::Sqr,
            shape::MontIdiom::WordCarry,
            284,
        ),
        (
            "s2n-bignum/x86/p521/bignum_montmul_p521_alt.o",
            12,
            9,
            shape::ModMulOp::Mul,
            shape::MontIdiom::FoldRotate,
            479,
        ),
        (
            "s2n-bignum/x86/p521/bignum_montsqr_p521_alt.o",
            13,
            9,
            shape::ModMulOp::Sqr,
            shape::MontIdiom::FoldRotate,
            365,
        ),
    ];
    let mut plans = Vec::new();
    for (rel, entry, limbs, op, idiom, last) in cases {
        let obj = bench_root().join(rel);
        let steps = disasm::disassemble(&obj, None, Some("x86"))
            .unwrap_or_else(|e| panic!("{}: {e}", obj.display()));
        let steps = disasm::enter_at(steps, entry)
            .unwrap_or_else(|e| panic!("{rel}: {e}"));
        let plan = shape::classify_mont_x86(&steps, op, limbs, false)
            .unwrap_or_else(|e| panic!("{rel}: refused ({e})"));
        assert_eq!(plan.idiom, idiom, "{rel}");
        assert_eq!(plan.limbs, limbs, "{rel}");
        assert_eq!(plan.last, last, "{rel}");
        plans.push(steps);
    }

    // (1) 4-limb word-carry: a `cmov` select removed leaves `limbs - 1`.
    let mut no_select = plans[0].clone();
    let select = no_select
        .iter()
        .position(|s| s.mnemonic.starts_with("cmov"))
        .expect("decoded select");
    no_select[select].mnemonic = "mov".to_string();
    assert_eq!(
        shape::classify_mont_x86(&no_select, shape::ModMulOp::Mul, 4, false),
        Err("montgomery-x86-select-count"),
        "removing a select must change the verdict"
    );

    // (2) 6-limb word-carry: no `sbb`/`sub` borrow chain in the reduction.
    let mut no_borrow = plans[2].clone();
    let mut changed = 0;
    for step in &mut no_borrow {
        if matches!(step.mnemonic.as_str(), "sbb" | "sub") {
            step.mnemonic = "add".to_string();
            changed += 1;
        }
    }
    assert!(changed > 0, "the object has a borrow chain");
    assert_eq!(
        shape::classify_mont_x86(&no_borrow, shape::ModMulOp::Mul, 6, false),
        Err("montgomery-x86-no-borrow-chain"),
        "removing the borrow chain must change the verdict"
    );

    // (3) 9-limb fold: the 9-bit `shrd` fold retargeted to 8 bits.
    let mut no_fold = plans[4].clone();
    let mut changed = 0;
    for step in &mut no_fold {
        if step.mnemonic == "shrd" && step.operands.last().map(|o| o == "0x9").unwrap_or(false)
        {
            *step.operands.last_mut().unwrap() = "0x8".to_string();
            changed += 1;
        }
    }
    assert!(changed > 0, "the object has a 9-bit fold");
    assert_eq!(
        shape::classify_mont_x86(&no_fold, shape::ModMulOp::Mul, 9, false),
        Err("montgomery-x86-rotate-no-9-shift"),
        "removing the 9-bit fold must change the verdict"
    );
}

/// The x86 non-`_alt` (`mulx` dual-carry) recogniser on the live objects: all
/// six are recognised with the `MulxDualCarry` idiom and their result-store
/// boundary, and the almost variant of the two `_alt` word-carry objects is
/// recorded.  Breaking the OF chain (4-limb) or the 9-bit fold (9-limb) changes
/// the verdict.  Opt-in via `TEKMERION_REAL_OBJECTS=1`; reads `.bench`,
/// commits no object file.
#[test]
#[ignore]
fn the_x86_mulx_montgomery_recogniser_flips_on_real_objects() {
    if std::env::var(REAL_OBJECTS_ENV).ok().as_deref() != Some("1") {
        return;
    }
    let cases = [
        ("s2n-bignum/x86/p256/bignum_montmul_p256.o", 9i64, 4usize, shape::ModMulOp::Mul, 114usize),
        ("s2n-bignum/x86/p256/bignum_montsqr_p256.o", 10, 4, shape::ModMulOp::Sqr, 100),
        ("s2n-bignum/x86/p384/bignum_montmul_p384.o", 10, 6, shape::ModMulOp::Mul, 264),
        ("s2n-bignum/x86/p384/bignum_montsqr_p384.o", 10, 6, shape::ModMulOp::Sqr, 230),
        ("s2n-bignum/x86/p521/bignum_montmul_p521.o", 14, 9, shape::ModMulOp::Mul, 325),
        ("s2n-bignum/x86/p521/bignum_montsqr_p521.o", 13, 9, shape::ModMulOp::Sqr, 243),
    ];
    let mut plans = Vec::new();
    for (rel, entry, limbs, op, last) in cases {
        let obj = bench_root().join(rel);
        let steps = disasm::disassemble(&obj, None, Some("x86"))
            .unwrap_or_else(|e| panic!("{}: {e}", obj.display()));
        let steps = disasm::enter_at(steps, entry).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let plan = shape::classify_mont_x86(&steps, op, limbs, false)
            .unwrap_or_else(|e| panic!("{rel}: refused ({e})"));
        assert_eq!(plan.idiom, shape::MontIdiom::MulxDualCarry, "{rel}");
        assert_eq!(plan.limbs, limbs, "{rel}");
        assert_eq!(plan.last, last, "{rel}");
        plans.push(steps);
    }

    // The 4-limb square keeps the OF chain; removing it drops the `mulx`
    // product relation and the slice is refused.
    let mut no_of = plans[1].clone();
    let mut changed = 0;
    for step in &mut no_of {
        if step.mnemonic == "adox" {
            step.mnemonic = "adc".to_string();
            changed += 1;
        }
    }
    assert!(changed > 0, "the object has an OF chain");
    assert!(
        shape::classify_mont_x86(&no_of, shape::ModMulOp::Sqr, 4, false).is_err(),
        "removing the OF chain must change the verdict"
    );

    // The 9-limb square's 9-bit fold retargeted to 8 bits.
    let mut no_fold = plans[5].clone();
    let mut changed = 0;
    for step in &mut no_fold {
        if step.mnemonic == "shrd" && step.operands.last().map(|o| o == "0x9").unwrap_or(false)
        {
            *step.operands.last_mut().unwrap() = "0x8".to_string();
            changed += 1;
        }
    }
    assert!(changed > 0, "the object has a 9-bit fold");
    assert_eq!(
        shape::classify_mont_x86(&no_fold, shape::ModMulOp::Sqr, 9, false),
        Err("montgomery-x86-rotate-no-9-shift"),
        "removing the 9-bit fold must change the verdict"
    );

    // The almost-Montgomery statement shares the `_alt` object's slice.
    for (rel, entry, limbs, last) in [
        ("s2n-bignum/x86/p256/bignum_montmul_p256_alt.o", 9i64, 4usize, 167usize),
        ("s2n-bignum/x86/p384/bignum_montmul_p384_alt.o", 10, 6, 362),
    ] {
        let obj = bench_root().join(rel);
        let steps = disasm::disassemble(&obj, None, Some("x86"))
            .unwrap_or_else(|e| panic!("{}: {e}", obj.display()));
        let steps = disasm::enter_at(steps, entry).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let plan = shape::classify_mont_x86(&steps, shape::ModMulOp::Mul, limbs, true)
            .unwrap_or_else(|e| panic!("{rel}: almost refused ({e})"));
        assert!(plan.almost, "{rel}");
        assert_eq!(plan.idiom, shape::MontIdiom::WordCarry, "{rel}");
        assert_eq!(plan.last, last, "{rel}");
    }
}

/// The Karatsuba-product Montgomery recogniser on live non-`_alt` objects: the
/// 4-limb product is recognised (not the word-carry or fold-rotate idioms),
/// removing every `cneg` removes the sign-magnitude relation, and removing the
/// tail `and` removes the mask correction.  The 9-limb object must classify as
/// Karatsuba rather than FoldRotate: it carries the same fold markers but a
/// Karatsuba product.  Opt-in via `TEKMERION_REAL_OBJECTS=1`; reads `.bench`,
/// commits no object file.
#[test]
#[ignore]
fn the_karatsuba_montgomery_recogniser_flips_on_a_real_object() {
    if std::env::var(REAL_OBJECTS_ENV).ok().as_deref() != Some("1") {
        return;
    }
    let obj = bench_root().join("s2n-bignum/arm/p256/bignum_montmul_p256.o");
    let steps =
        disasm::disassemble(&obj, None, None).unwrap_or_else(|e| panic!("{}: {e}", obj.display()));
    let plan = shape::classify_montmul(&steps, shape::ModMulOp::Mul, 4)
        .expect("live Karatsuba Montgomery object is recognised");
    assert_eq!(plan.idiom, shape::MontIdiom::KaratsubaProduct);
    assert!(plan.product_last <= plan.reduction_first);
    assert!(plan.reduction_first <= plan.reduction_last);
    assert!(plan.reduction_last < plan.correction_first);
    assert!(plan.correction_first <= plan.correction_last);

    // (1) Remove every sign-magnitude difference.  The vector partial products
    // remain, so the slice reaches the Karatsuba recogniser and is refused for
    // the missing relation.
    let mut no_sign = steps.clone();
    let mut flipped = 0;
    for step in &mut no_sign {
        if step.mnemonic == "cneg" {
            step.mnemonic = "add".to_string();
            flipped += 1;
        }
    }
    assert!(flipped > 0, "the object has a sign-magnitude difference");
    assert_eq!(
        shape::classify_montmul(&no_sign, shape::ModMulOp::Mul, 4),
        Err("montgomery-karatsuba-no-sign-magnitude")
    );

    // (2) Remove the tail mask.  The correction no longer selects `t` or
    // `t - p`, so the recogniser refuses.
    let mut no_mask = steps.clone();
    for step in &mut no_mask {
        if step.mnemonic == "and" {
            step.mnemonic = "add".to_string();
        }
    }
    assert_eq!(
        shape::classify_montmul(&no_mask, shape::ModMulOp::Mul, 4),
        Err("montgomery-karatsuba-no-correction")
    );

    // (3) The 9-limb non-`_alt` object folds the high part like the `_alt`
    // object but its product is Karatsuba; the Karatsuba recogniser must win.
    let obj521 = bench_root().join("s2n-bignum/arm/p521/bignum_montmul_p521.o");
    let steps521 = disasm::disassemble(&obj521, None, None)
        .unwrap_or_else(|e| panic!("{}: {e}", obj521.display()));
    let plan521 = shape::classify_montmul(&steps521, shape::ModMulOp::Mul, 9)
        .expect("live 9-limb Karatsuba Montgomery object is recognised");
    assert_eq!(plan521.idiom, shape::MontIdiom::KaratsubaProduct);
}

// --- fixture recording (explicit, not part of the default suite) ---------

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    let mut eight = [0u8; 8];
    eight.copy_from_slice(&bytes[offset..offset + 8]);
    u64::from_le_bytes(eight)
}

/// The `.text` bytes of a live ELF object and the section's virtual address.
fn text_section(path: &Path) -> (Vec<u8>, i64) {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(
        bytes.len() >= 64 && &bytes[..4] == b"\x7fELF" && bytes[4] == 2 && bytes[5] == 1,
        "{}: not a 64-bit little-endian ELF object",
        path.display()
    );
    let section_offset = read_u64(&bytes, 0x28) as usize;
    let entry_size = read_u16(&bytes, 0x3a) as usize;
    let count = read_u16(&bytes, 0x3c) as usize;
    let names_index = read_u16(&bytes, 0x3e) as usize;
    assert!(
        entry_size >= 64 && section_offset + count * entry_size <= bytes.len(),
        "{}: malformed section table",
        path.display()
    );
    let section = |index: usize| {
        let base = section_offset + index * entry_size;
        (
            read_u32(&bytes, base) as usize,
            read_u64(&bytes, base + 16) as i64,
            read_u64(&bytes, base + 24) as usize,
            read_u64(&bytes, base + 32) as usize,
        )
    };
    let (_, _, names_offset, names_size) = section(names_index);
    let names = &bytes[names_offset..names_offset + names_size];
    for index in 0..count {
        let (name, address, offset, size) = section(index);
        let tail = &names[name..];
        let end = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
        if &tail[..end] == b".text" {
            return (bytes[offset..offset + size].to_vec(), address);
        }
    }
    panic!("{}: no .text section", path.display());
}

/// `(address, byte length, mnemonic)` for every decoded instruction line in a
/// raw `objdump -d` stream. The bytes themselves are read from the ELF `.text`
/// section, so the recorded encoding is in memory order regardless of how the
/// disassembler renders an AArch64 word.
fn raw_instructions(tool: &str, arch: &str, object: &Path) -> Vec<(i64, usize, String)> {
    let mut command = Command::new(tool);
    command.arg("-d");
    if arch == "x86" {
        command.arg("-M").arg("intel");
    }
    command.arg(object);
    let output = command
        .output()
        .unwrap_or_else(|e| panic!("cannot run {tool}: {e}"));
    assert!(
        output.status.success(),
        "{tool} failed on {}: {}",
        object.display(),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let text = String::from_utf8_lossy(&output.stdout);
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let mut hex_len = 0;
        for byte in trimmed.bytes() {
            if byte.is_ascii_hexdigit() {
                hex_len += 1;
            } else {
                break;
            }
        }
        if hex_len == 0 {
            continue;
        }
        let Some(rest) = trimmed[hex_len..].strip_prefix(':') else {
            continue;
        };
        if !rest.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        let address = i64::from_str_radix(&trimmed[..hex_len], 16).expect("instruction address");
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        let mut byte_len = 0usize;
        let mut consumed = 0usize;
        while consumed < tokens.len() {
            let token = tokens[consumed];
            let is_hex = token.bytes().all(|b| b.is_ascii_hexdigit());
            let width = if arch == "arm" && token.len() == 8 && is_hex {
                4
            } else if token.len() == 2 && is_hex {
                1
            } else {
                break;
            };
            byte_len += width;
            consumed += 1;
            if arch == "arm" && byte_len >= 4 {
                break;
            }
        }
        assert!(
            consumed < tokens.len() && byte_len > 0,
            "{tool}: cannot read an encoding and mnemonic from {line:?}"
        );
        out.push((address, byte_len, tokens[consumed].to_lowercase()));
    }
    out
}

fn fixture_json(entry: &Fixture, disassembler: &str) -> Json {
    let mut members = BTreeMap::new();
    members.insert("arch".to_string(), Json::Str(entry.arch.clone()));
    members.insert("dir".to_string(), Json::Str(entry.dir.clone()));
    members.insert("base".to_string(), Json::Str(entry.base.clone()));
    members.insert("source".to_string(), Json::Str(entry.source.clone()));
    members.insert(
        "object_sha256".to_string(),
        Json::Str(entry.object_sha256.clone()),
    );
    members.insert("decoded".to_string(), Json::Str(entry.decoded.clone()));
    members.insert(
        "decoded_sha256".to_string(),
        Json::Str(entry.decoded_sha256.clone()),
    );
    members.insert("steps".to_string(), Json::Num(entry.steps as f64));
    members.insert(
        "text_sha256".to_string(),
        Json::Str(entry.text_sha256.clone()),
    );
    members.insert("text_bytes".to_string(), Json::Num(entry.text_bytes as f64));
    members.insert(
        "disassembler".to_string(),
        Json::Str(disassembler.to_string()),
    );
    Json::Obj(members)
}

/// Re-record `tests/fixtures/fastmul/` from the pinned objects. This is a
/// deliberate act, never part of `cargo test` by default:
///
/// ```text
/// cargo test --offline --test structure_dispatch -- --ignored record_fixtures
/// ```
#[test]
#[ignore = "records tests/fixtures/fastmul from .bench; run explicitly with --ignored"]
fn record_fixtures_from_the_pinned_bench() {
    let bench = bench_root();
    let identity = |arch: &str| {
        disasm::disassembler_identity(arch).expect("disassembler identity")
    };
    let arm_identity = identity("arm");
    let x86_identity = identity("x86");
    let describe = |identity: &disasm::DisassemblerIdentity| {
        format!(
            "{} {} sha256={}",
            identity.name, identity.version, identity.sha256
        )
    };
    let arm_tool = describe(&arm_identity);
    let x86_tool = describe(&x86_identity);

    let mut pinned: Vec<(&str, &str, &str)> = Vec::new();
    for &(dir, base, _, _) in DOUBLING_ROWS {
        pinned.push(("arm", dir, base));
    }
    for &(dir, base) in ADJACENT_ROWS {
        pinned.push(("arm", dir, base));
    }
    for &base in FAST_MUL_BASES {
        pinned.push(("arm", "fastmul", base));
        pinned.push(("x86", "fastmul", base));
    }

    let mut entries: Vec<(Fixture, String)> = Vec::new();
    for (arch, dir, base) in pinned {
        let live = bench
            .join("s2n-bignum")
            .join(arch)
            .join(dir)
            .join(format!("{base}.o"));
        let bytes = fs::read(&live)
            .unwrap_or_else(|e| panic!("cannot record {}: {e}", live.display()));
        let arch_argument = if arch == "x86" { Some("x86") } else { None };
        let steps = disasm::disassemble(&live, None, arch_argument)
            .unwrap_or_else(|e| panic!("{}: {e}", live.display()));

        let tool = if arch == "x86" {
            &x86_identity.path
        } else {
            &arm_identity.path
        };
        let raw = raw_instructions(tool, arch, &live);
        let raw_for_steps = if arch == "x86" {
            assert_eq!(
                raw.len(),
                steps.len() + 1,
                "{}: raw/trimmed step count",
                live.display()
            );
            assert_eq!(raw[0].2, "endbr64", "{}: first x86 step", live.display());
            &raw[1..]
        } else {
            assert_eq!(
                raw.len(),
                steps.len(),
                "{}: raw/decoded step count",
                live.display()
            );
            &raw[..]
        };
        let (text_bytes, text_address) = text_section(&live);
        let mut encodings: Vec<Vec<u8>> = Vec::with_capacity(steps.len());
        for (step, (address, length, mnemonic)) in steps.iter().zip(raw_for_steps) {
            assert_eq!(
                &step.mnemonic,
                mnemonic,
                "{}: mnemonic disagreement at step {}",
                live.display(),
                step.index
            );
            let start = usize::try_from(*address - text_address)
                .unwrap_or_else(|_| panic!("{}: negative .text offset", live.display()));
            assert!(
                start + *length <= text_bytes.len(),
                "{}: encoding past the end of .text",
                live.display()
            );
            encodings.push(text_bytes[start..start + *length].to_vec());
        }

        let mut text = String::new();
        text.push_str(&format!(
            "# source: .bench/s2n-bignum/{arch}/{dir}/{base}.o\n"
        ));
        text.push_str(&format!("# object_sha256: {}\n", sha256_hex(&bytes)));
        text.push_str(&format!("# arch: {arch}\n"));
        text.push_str("# encoding: instruction bytes in memory order, lowercase hex\n");
        text.push_str(&format!("# steps: {}\n", steps.len()));
        for (step, encoding) in steps.iter().zip(&encodings) {
            text.push_str(&format!(
                "{}\t{}\t{}",
                step.index,
                step.mnemonic,
                hex_lower(encoding)
            ));
            for operand in &step.operands {
                text.push('\t');
                text.push_str(operand);
            }
            text.push('\n');
        }
        let decoded_relative = format!("decoded/{arch}/{dir}/{base}.txt");
        let decoded_path = fixture_root().join(&decoded_relative);
        fs::create_dir_all(decoded_path.parent().expect("decoded parent")).unwrap();
        fs::write(&decoded_path, &text).unwrap();

        let reconstructed = synthetic_text(arch, &encodings);
        entries.push((
            Fixture {
                arch: arch.to_string(),
                dir: dir.to_string(),
                base: base.to_string(),
                source: format!(".bench/s2n-bignum/{arch}/{dir}/{base}.o"),
                object_sha256: sha256_hex(&bytes),
                decoded: decoded_relative,
                decoded_sha256: sha256_hex(text.as_bytes()),
                steps: steps.len(),
                text_sha256: sha256_hex(&reconstructed),
                text_bytes: reconstructed.len(),
            },
            if arch == "x86" {
                x86_tool.clone()
            } else {
                arm_tool.clone()
            },
        ));
    }
    entries.sort_by(|a, b| {
        (&a.0.arch, &a.0.dir, &a.0.base).cmp(&(&b.0.arch, &b.0.dir, &b.0.base))
    });

    // The corpus excerpt: only the tasks the structure tests consume, with the
    // host-specific `filename` and `inlined_locations` fields dropped.
    let live_corpus_path = bench.join("problems.json");
    let live_corpus_bytes = fs::read(&live_corpus_path)
        .unwrap_or_else(|e| panic!("cannot record {}: {e}", live_corpus_path.display()));
    let live_corpus = json::parse(&live_corpus_bytes).expect("live corpus");
    let mut tasks: Vec<String> = Vec::new();
    for &(_, base, _, _) in DOUBLING_ROWS {
        tasks.push(format!("arm.{base}.{}_CORRECT", base.to_uppercase()));
    }
    for &base in FAST_MUL_BASES {
        tasks.push(format!("arm.{base}.{}_CORRECT", base.to_uppercase()));
        tasks.push(format!("x86.{base}.{}_CORRECT", base.to_uppercase()));
    }
    tasks.sort();
    tasks.dedup();

    let mut excerpt = String::from("{\n");
    for (position, task) in tasks.iter().enumerate() {
        let source = live_corpus
            .get(task)
            .unwrap_or_else(|| panic!("{} has no {task}", live_corpus_path.display()));
        let mut kept = BTreeMap::new();
        if let Some(category) = source.get("category") {
            kept.insert("category".to_string(), category.clone());
        }
        if let Some(theorem) = source.get("json").and_then(|j| j.get("theorem_name")) {
            let mut inner = BTreeMap::new();
            inner.insert("theorem_name".to_string(), theorem.clone());
            kept.insert("json".to_string(), Json::Obj(inner));
        }
        kept.insert(
            "query".to_string(),
            source
                .get("query")
                .cloned()
                .unwrap_or_else(|| panic!("{task}: no query")),
        );
        if position > 0 {
            excerpt.push_str(",\n");
        }
        excerpt.push_str(&json::encode(&Json::Str(task.clone())));
        excerpt.push_str(": ");
        excerpt.push_str(&json::encode(&Json::Obj(kept)));
    }
    excerpt.push_str("\n}\n");
    let corpus_relative = "problems.json";
    let corpus_path = fixture_root().join(corpus_relative);
    fs::write(&corpus_path, &excerpt).unwrap();

    let mut manifest = String::from("{\n  \"version\": 1,\n  \"fixtures\": [\n");
    for (position, (entry, tool)) in entries.iter().enumerate() {
        if position > 0 {
            manifest.push_str(",\n");
        }
        manifest.push_str("    ");
        manifest.push_str(&json::encode(&fixture_json(entry, tool)));
    }
    manifest.push_str("\n  ],\n  \"corpus\": ");
    let mut corpus = BTreeMap::new();
    corpus.insert("path".to_string(), Json::Str(corpus_relative.to_string()));
    corpus.insert("sha256".to_string(), Json::Str(sha256_hex(excerpt.as_bytes())));
    corpus.insert(
        "source".to_string(),
        Json::Str(".bench/problems.json".to_string()),
    );
    corpus.insert(
        "source_sha256".to_string(),
        Json::Str(sha256_hex(&live_corpus_bytes)),
    );
    corpus.insert("tasks".to_string(), Json::Num(tasks.len() as f64));
    manifest.push_str(&json::encode(&Json::Obj(corpus)));
    manifest.push_str("\n}\n");
    let manifest_path = repo().join(MANIFEST);
    fs::write(&manifest_path, &manifest).unwrap();

    eprintln!(
        "recorded {} fixtures and {} corpus entries under {}",
        entries.len(),
        tasks.len(),
        fixture_root().display()
    );
}
