//! `ots_status` — deterministic OpenTimestamps anchor status.
//!
//! Native Rust port of `tools/ots_status.py`. Reads committed `.ots` anchors,
//! parses the detached proof offline (SHA-256/SHA-1/RIPEMD-160 ops), and emits
//! the table/JSON status or verifies the committed status file. No network and
//! no Python. **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::measurement_util::{
    abs_norm, default_root, read_json_str_py, rel_to, sha256_bytes, PValue,
};

pub const SCHEMA: &str = "tekmerion.ots-status/v1";
pub const SNAPSHOT_SCHEMA: &str = "tekmerion.ots-target-snapshots/v1";
pub const SNAPSHOT_VERIFY_SCHEMA: &str = "tekmerion.ots-target-snapshots-verify/v1";
pub const DEFAULT_STATUS_FILE: &str = "research/ots-status.json";
pub const DEFAULT_UPGRADES_DIR: &str = "research/ots-upgrades";
pub const DEFAULT_SNAPSHOT_MANIFEST_REL: &str = "research/sealed/ots-snapshots/manifest.json";

const HEADER_MAGIC: &[u8] = b"\x00OpenTimestamps\x00\x00Proof\x00\xbf\x89\xe2\xe8\x84\xe8\x92\x94";
const MAJOR_VERSION: u8 = 1;
const MAX_MSG_LENGTH: usize = 4096;
const MAX_PAYLOAD_SIZE: usize = 8192;
const MAX_RECURSION: usize = 256;
const PENDING_TAG: [u8; 8] = [0x83, 0xdf, 0xe3, 0x0d, 0x2e, 0xf9, 0x0c, 0x8e];
const BITCOIN_TAG: [u8; 8] = [0x05, 0x88, 0x96, 0x0d, 0x73, 0xd7, 0x19, 0x01];
const LITECOIN_TAG: [u8; 8] = [0x06, 0x86, 0x9a, 0x0d, 0x73, 0xd7, 0x1b, 0x45];
const ETHEREUM_TAG: [u8; 8] = [0x30, 0xfe, 0x80, 0x87, 0xb5, 0xb8, 0xd5, 0xe6];

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Reader { data, pos: 0 }
    }

    fn read(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.pos + n > self.data.len() {
            return Err(format!(
                "truncated proof: wanted {n} bytes at offset {}, have {}",
                self.pos,
                self.data.len()
            ));
        }
        let out = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(out)
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        Ok(self.read(1)?[0])
    }

    fn read_varuint(&mut self) -> Result<u64, String> {
        let mut value: u64 = 0;
        let mut shift: u32 = 0;
        for _ in 0..9 {
            let byte = self.read_u8()?;
            value |= ((byte & 0x7f) as u64) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
            shift += 7;
        }
        Err("varuint exceeds 9 bytes".to_string())
    }

    fn read_varbytes(&mut self, max_len: usize, min_len: usize) -> Result<&'a [u8], String> {
        let length = self.read_varuint()? as usize;
        if length > max_len {
            return Err(format!("varbytes length {length} exceeds {max_len}"));
        }
        if length < min_len {
            return Err(format!("varbytes length {length} below {min_len}"));
        }
        self.read(length)
    }

    fn assert_eof(&self) -> Result<(), String> {
        if self.pos != self.data.len() {
            return Err(format!(
                "trailing garbage after proof: {} bytes",
                self.data.len() - self.pos
            ));
        }
        Ok(())
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn apply_op(name: &str, arg: Option<&[u8]>, msg: Option<&[u8]>) -> Result<Option<Vec<u8>>, String> {
    match name {
        "append" => {
            let arg = arg.unwrap_or(&[]);
            Ok(msg.map(|m| {
                let mut out = m.to_vec();
                out.extend_from_slice(arg);
                out
            }))
        }
        "prepend" => {
            let arg = arg.unwrap_or(&[]);
            Ok(msg.map(|m| {
                let mut out = arg.to_vec();
                out.extend_from_slice(m);
                out
            }))
        }
        "reverse" => Ok(msg.map(|m| m.iter().rev().copied().collect())),
        "hexlify" => Ok(msg.map(|m| hex(m).into_bytes())),
        "sha256" => Ok(msg.map(sha256_vec)),
        "sha1" => Ok(msg.map(sha1_vec)),
        "ripemd160" => Ok(msg.map(ripemd160_vec)),
        "keccak256" => Ok(None),
        other => Err(format!("unknown op '{other}'")),
    }
}

fn sha256_vec(msg: &[u8]) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(msg);
    hasher.finalize().to_vec()
}

fn sha1_vec(msg: &[u8]) -> Vec<u8> {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let bit_len = (msg.len() as u64).wrapping_mul(8);
    let mut data = msg.to_vec();
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in data.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, word) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5a827999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = Vec::with_capacity(20);
    for word in h {
        out.extend_from_slice(&word.to_be_bytes());
    }
    out
}

fn ripemd160_vec(msg: &[u8]) -> Vec<u8> {
    const RL: [usize; 80] = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 7, 4, 13, 1, 10, 6, 15, 3, 12, 0, 9,
        5, 2, 14, 11, 8, 3, 10, 14, 4, 9, 15, 8, 1, 2, 7, 0, 6, 13, 11, 5, 12, 1, 9, 11, 10, 0, 8,
        12, 4, 13, 3, 7, 15, 14, 5, 6, 2, 4, 0, 5, 9, 7, 12, 2, 10, 14, 1, 3, 8, 11, 6, 15, 13,
    ];
    const RR: [usize; 80] = [
        5, 14, 7, 0, 9, 2, 11, 4, 13, 6, 15, 8, 1, 10, 3, 12, 6, 11, 3, 7, 0, 13, 5, 10, 14, 15, 8,
        12, 4, 9, 1, 2, 15, 5, 1, 3, 7, 14, 6, 9, 11, 8, 12, 2, 10, 0, 4, 13, 8, 6, 4, 1, 3, 11,
        15, 0, 5, 12, 2, 13, 9, 7, 10, 14, 12, 15, 10, 4, 1, 5, 8, 7, 6, 2, 13, 14, 0, 3, 9, 11,
    ];
    const SL: [u32; 80] = [
        11, 14, 15, 12, 5, 8, 7, 9, 11, 13, 14, 15, 6, 7, 9, 8, 7, 6, 8, 13, 11, 9, 7, 15, 7, 12,
        15, 9, 11, 7, 13, 12, 11, 13, 6, 7, 14, 9, 13, 15, 14, 8, 13, 6, 5, 12, 7, 5, 11, 12, 14,
        15, 14, 15, 9, 8, 9, 14, 5, 6, 8, 6, 5, 12, 9, 15, 5, 11, 6, 8, 13, 12, 5, 12, 13, 14, 11,
        8, 5, 6,
    ];
    const SR: [u32; 80] = [
        8, 9, 9, 11, 13, 15, 15, 5, 7, 7, 8, 11, 14, 14, 12, 6, 9, 13, 15, 7, 12, 8, 9, 11, 7, 7,
        12, 7, 6, 15, 13, 11, 9, 7, 15, 11, 8, 6, 6, 14, 12, 13, 5, 14, 13, 13, 7, 5, 15, 5, 8, 11,
        14, 14, 6, 14, 6, 9, 12, 9, 12, 5, 15, 8, 8, 5, 12, 9, 12, 5, 14, 6, 8, 13, 6, 5, 15, 13,
        11, 11,
    ];
    fn f(j: usize, x: u32, y: u32, z: u32) -> u32 {
        match j {
            0..=15 => x ^ y ^ z,
            16..=31 => (x & y) | ((!x) & z),
            32..=47 => (x | (!y)) ^ z,
            48..=63 => (x & z) | (y & (!z)),
            _ => x ^ (y | (!z)),
        }
    }
    fn k_left(j: usize) -> u32 {
        match j {
            0..=15 => 0x00000000,
            16..=31 => 0x5a827999,
            32..=47 => 0x6ed9eba1,
            48..=63 => 0x8f1bbcdc,
            _ => 0xa953fd4e,
        }
    }
    fn k_right(j: usize) -> u32 {
        match j {
            0..=15 => 0x50a28be6,
            16..=31 => 0x5c4dd124,
            32..=47 => 0x6d703ef3,
            48..=63 => 0x7a6d76e9,
            _ => 0x00000000,
        }
    }
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let bit_len = (msg.len() as u64).wrapping_mul(8);
    let mut data = msg.to_vec();
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_le_bytes());
    for chunk in data.chunks_exact(64) {
        let mut x = [0u32; 16];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            x[i] = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
        }
        let (mut al, mut bl, mut cl, mut dl, mut el) = (h[0], h[1], h[2], h[3], h[4]);
        let (mut ar, mut br, mut cr, mut dr, mut er) = (h[0], h[1], h[2], h[3], h[4]);
        for j in 0..80 {
            let t = al
                .wrapping_add(f(j, bl, cl, dl))
                .wrapping_add(x[RL[j]])
                .wrapping_add(k_left(j))
                .rotate_left(SL[j])
                .wrapping_add(el);
            al = el;
            el = dl;
            dl = cl.rotate_left(10);
            cl = bl;
            bl = t;
            let t = ar
                .wrapping_add(f(79 - j, br, cr, dr))
                .wrapping_add(x[RR[j]])
                .wrapping_add(k_right(j))
                .rotate_left(SR[j])
                .wrapping_add(er);
            ar = er;
            er = dr;
            dr = cr.rotate_left(10);
            cr = br;
            br = t;
        }
        let t = h[1].wrapping_add(cl).wrapping_add(dr);
        h[1] = h[2].wrapping_add(dl).wrapping_add(er);
        h[2] = h[3].wrapping_add(el).wrapping_add(ar);
        h[3] = h[4].wrapping_add(al).wrapping_add(br);
        h[4] = h[0].wrapping_add(bl).wrapping_add(cr);
        h[0] = t;
    }
    let mut out = Vec::with_capacity(20);
    for word in h {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
enum Attestation {
    Pending(String),
    Bitcoin(u64, Option<String>),
    Litecoin(u64, Option<String>),
    Ethereum,
    Unknown(String),
}

fn parse_payload(
    tag: &[u8],
    payload: &[u8],
    msg: Option<&[u8]>,
    out: &mut Vec<Attestation>,
) -> Result<(), String> {
    let mut reader = Reader::new(payload);
    if tag == PENDING_TAG {
        let uri_bytes = reader.read_varbytes(1000, 0)?;
        let uri = String::from_utf8_lossy(uri_bytes).into_owned();
        reader.assert_eof()?;
        out.push(Attestation::Pending(uri));
    } else if tag == BITCOIN_TAG {
        let height = reader.read_varuint()?;
        reader.assert_eof()?;
        let merkle = msg.map(|m| hex(&m.iter().rev().copied().collect::<Vec<u8>>()));
        out.push(Attestation::Bitcoin(height, merkle));
    } else if tag == LITECOIN_TAG {
        let height = reader.read_varuint()?;
        reader.assert_eof()?;
        let merkle = msg.map(|m| hex(&m.iter().rev().copied().collect::<Vec<u8>>()));
        out.push(Attestation::Litecoin(height, merkle));
    } else if tag == ETHEREUM_TAG {
        reader.assert_eof()?;
        out.push(Attestation::Ethereum);
    } else {
        reader.assert_eof()?;
        out.push(Attestation::Unknown(hex(tag)));
    }
    Ok(())
}

fn read_timestamp(
    reader: &mut Reader,
    msg: Option<&[u8]>,
    depth: usize,
    out: &mut Vec<Attestation>,
) -> Result<(), String> {
    if depth > MAX_RECURSION {
        return Err("recursion limit exceeded".to_string());
    }
    let mut tag = reader.read(1)?.to_vec();
    while tag == [0xff] {
        let next = reader.read(1)?.to_vec();
        handle_tag(reader, &next, msg, depth, out)?;
        tag = reader.read(1)?.to_vec();
    }
    handle_tag(reader, &tag, msg, depth, out)
}

fn handle_tag(
    reader: &mut Reader,
    tag: &[u8],
    msg: Option<&[u8]>,
    depth: usize,
    out: &mut Vec<Attestation>,
) -> Result<(), String> {
    if tag == [0x00] {
        let attestation_tag = reader.read(8)?;
        let payload = reader.read_varbytes(MAX_PAYLOAD_SIZE, 0)?;
        return parse_payload(attestation_tag, payload, msg, out);
    }
    let binary = match tag {
        [0xf0] => Some("append"),
        [0xf1] => Some("prepend"),
        _ => None,
    };
    if let Some(name) = binary {
        let arg = reader.read_varbytes(MAX_MSG_LENGTH, 1)?.to_vec();
        let new_msg = apply_op(name, Some(&arg), msg)?;
        return read_timestamp(reader, new_msg.as_deref(), depth + 1, out);
    }
    let unary = match tag {
        [0xf2] => Some("reverse"),
        [0xf3] => Some("hexlify"),
        [0x02] => Some("sha1"),
        [0x03] => Some("ripemd160"),
        [0x08] => Some("sha256"),
        [0x67] => Some("keccak256"),
        _ => None,
    };
    if let Some(name) = unary {
        let new_msg = apply_op(name, None, msg)?;
        return read_timestamp(reader, new_msg.as_deref(), depth + 1, out);
    }
    Err(format!("unknown timestamp tag {}", hex(tag)))
}

pub fn parse_ots(data: &[u8]) -> Result<PValue, String> {
    let mut reader = Reader::new(data);
    if reader.read(HEADER_MAGIC.len())? != HEADER_MAGIC {
        return Err("bad OpenTimestamps magic".to_string());
    }
    let major = reader.read_u8()?;
    if major != MAJOR_VERSION {
        return Err(format!("unsupported major version {major}"));
    }
    let hash_tag = reader.read(1)?;
    let (algorithm, digest_len) = match hash_tag {
        [0x02] => ("sha1", 20usize),
        [0x03] => ("ripemd160", 20usize),
        [0x08] => ("sha256", 32usize),
        [0x67] => ("keccak256", 32usize),
        _ => return Err(format!("unsupported file hash op tag {}", hex(hash_tag))),
    };
    let file_digest = reader.read(digest_len)?;
    let mut attestations = Vec::new();
    read_timestamp(&mut reader, Some(file_digest), 0, &mut attestations)?;
    reader.assert_eof()?;

    let mut pending: BTreeSet<String> = BTreeSet::new();
    let mut bitcoin: BTreeSet<(u64, String)> = BTreeSet::new();
    let mut litecoin: BTreeSet<(u64, String)> = BTreeSet::new();
    let mut unknown: BTreeSet<String> = BTreeSet::new();
    let mut other: BTreeSet<String> = BTreeSet::new();
    for attestation in &attestations {
        match attestation {
            Attestation::Pending(uri) => {
                pending.insert(uri.clone());
            }
            Attestation::Bitcoin(height, root) => {
                bitcoin.insert((*height, root.clone().unwrap_or_default()));
            }
            Attestation::Litecoin(height, root) => {
                litecoin.insert((*height, root.clone().unwrap_or_default()));
            }
            Attestation::Ethereum => {
                other.insert("ethereum".to_string());
            }
            Attestation::Unknown(tag) => {
                unknown.insert(tag.clone());
            }
        }
    }
    let status = if !bitcoin.is_empty() {
        "bitcoin_block_attested"
    } else if !pending.is_empty() {
        "calendar_only_pending"
    } else if !litecoin.is_empty() {
        "litecoin_block_attested"
    } else {
        "no_standard_attestation"
    };
    let attestations_value = |entries: &BTreeSet<(u64, String)>| {
        PValue::Arr(
            entries
                .iter()
                .map(|(height, root)| {
                    PValue::obj(vec![
                        ("block_height", PValue::uint(*height)),
                        (
                            "merkle_root",
                            if root.is_empty() {
                                PValue::Null
                            } else {
                                PValue::Str(root.clone())
                            },
                        ),
                    ])
                })
                .collect(),
        )
    };
    Ok(PValue::obj(vec![
        ("file_hash_algorithm", PValue::str(algorithm)),
        ("anchored_file_digest", PValue::str(hex(file_digest))),
        ("status", PValue::str(status)),
        ("bitcoin_attestations", attestations_value(&bitcoin)),
        ("litecoin_attestations", attestations_value(&litecoin)),
        (
            "pending_calendars",
            PValue::Arr(pending.into_iter().map(PValue::Str).collect()),
        ),
        (
            "unknown_attestation_tags",
            PValue::Arr(unknown.into_iter().map(PValue::Str).collect()),
        ),
        (
            "other_attestation_types",
            PValue::Arr(other.into_iter().map(PValue::Str).collect()),
        ),
    ]))
}

fn discover_anchors(root: &Path, upgrades_dir: &Path) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    let output = crate::tools::subprocess::run(
        &[
            "git".to_string(),
            "--no-optional-locks".to_string(),
            "-C".to_string(),
            root.to_string_lossy().into_owned(),
            "ls-files".to_string(),
            "--".to_string(),
            "*.ots".to_string(),
        ],
        &crate::tools::subprocess::SubprocessOptions::default(),
    );
    if let Ok(output) = output {
        if output.success {
            for line in gov_util::splitlines_py(&output.stdout_lossy()) {
                files.push(line.to_string());
            }
        }
    }
    if files.is_empty() {
        files.clear();
        walk_ots(root, root, &mut files);
    }
    let upgrades_rel = match upgrades_dir.strip_prefix(root) {
        Ok(rel) => format!(
            "{}/",
            rel.to_string_lossy()
                .replace('\\', "/")
                .trim_end_matches('/')
        ),
        Err(_) => format!(
            "{}/",
            upgrades_dir
                .to_string_lossy()
                .replace('\\', "/")
                .trim_end_matches('/')
        ),
    };
    let mut anchors: BTreeSet<String> = BTreeSet::new();
    for path in files {
        let norm = path.replace('\\', "/");
        if norm.starts_with(&upgrades_rel) {
            continue;
        }
        if norm.starts_with("target/") || norm.starts_with(".bench/") || norm.starts_with("tests/")
        {
            // `tests/` holds synthetic `.ots` fixtures that are not anchors.
            continue;
        }
        anchors.insert(norm);
    }
    anchors.into_iter().collect()
}

fn walk_ots(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<PathBuf> = match fs::read_dir(dir) {
        Ok(read) => read
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .collect(),
        Err(_) => return,
    };
    entries.sort();
    for path in entries {
        let name = match path.file_name().and_then(|name| name.to_str()) {
            Some(name) => name.to_string(),
            None => continue,
        };
        if path.is_dir() {
            if matches!(
                name.as_str(),
                ".git" | ".bench" | "target" | "ots-upgrades" | "tests"
            ) {
                continue;
            }
            walk_ots(root, &path, out);
        } else if name.ends_with(".ots") {
            if let Ok(rel) = path.strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

fn upgrade_path(root: &Path, upgrades_dir: &Path, anchor: &str) -> PathBuf {
    let rel = anchor.strip_prefix("research/").unwrap_or(anchor);
    let _ = root;
    upgrades_dir.join(rel)
}

fn build_upgraded(
    upgrades_dir: &Path,
    root: &Path,
    anchor: &str,
    parsed: &PValue,
) -> Result<Option<PValue>, String> {
    let path = upgrade_path(root, upgrades_dir, anchor);
    if !path.is_file() {
        return Ok(None);
    }
    let data =
        fs::read(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let upgrade_parsed = parse_ots(&data)?;
    let upgrade_digest = upgrade_parsed
        .get_str("anchored_file_digest")
        .unwrap_or_default();
    let parsed_digest = parsed.get_str("anchored_file_digest").unwrap_or_default();
    let upgraded = PValue::obj(vec![
        ("path", PValue::str(rel_to(root, &path))),
        ("sha256", PValue::str(sha256_bytes(&data))),
        ("bytes", PValue::Int(data.len() as i64)),
        (
            "file_hash_algorithm",
            PValue::Str(
                upgrade_parsed
                    .get_str("file_hash_algorithm")
                    .unwrap_or_default()
                    .to_string(),
            ),
        ),
        (
            "anchored_file_digest",
            PValue::Str(upgrade_digest.to_string()),
        ),
        (
            "same_anchored_digest",
            PValue::Bool(upgrade_digest == parsed_digest),
        ),
        (
            "status",
            PValue::Str(
                upgrade_parsed
                    .get_str("status")
                    .unwrap_or_default()
                    .to_string(),
            ),
        ),
        (
            "bitcoin_attestations",
            upgrade_parsed
                .get("bitcoin_attestations")
                .cloned()
                .unwrap_or(PValue::Arr(Vec::new())),
        ),
        (
            "litecoin_attestations",
            upgrade_parsed
                .get("litecoin_attestations")
                .cloned()
                .unwrap_or(PValue::Arr(Vec::new())),
        ),
        (
            "pending_calendars",
            upgrade_parsed
                .get("pending_calendars")
                .cloned()
                .unwrap_or(PValue::Arr(Vec::new())),
        ),
    ]);
    Ok(Some(upgraded))
}

pub fn build_status(root: &Path, upgrades_dir: &Path) -> Result<PValue, String> {
    let anchors = discover_anchors(root, upgrades_dir);
    let anchor_targets: BTreeMap<String, String> = anchors
        .iter()
        .map(|anchor| (anchor.clone(), anchor[..anchor.len() - 4].to_string()))
        .collect();
    let mut target_digests: BTreeMap<String, String> = BTreeMap::new();
    for target in anchor_targets.values() {
        let path = root.join(target);
        if path.is_file() {
            let data = fs::read(&path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            target_digests.insert(target.clone(), sha256_bytes(&data));
        }
    }
    let mut rows: Vec<PValue> = Vec::new();
    for anchor in &anchors {
        let anchor_path = root.join(anchor);
        let data = fs::read(&anchor_path)
            .map_err(|error| format!("cannot read {}: {error}", anchor_path.display()))?;
        let parsed = parse_ots(&data)?;
        let target = anchor_targets.get(anchor).cloned().unwrap_or_default();
        let target_sha = target_digests.get(&target).cloned();
        let target_exists = target_sha.is_some();
        let anchored_digest = parsed
            .get_str("anchored_file_digest")
            .unwrap_or_default()
            .to_string();
        let matches = target_sha.as_ref().map(|digest| digest == &anchored_digest);
        let matching_targets: Vec<String> = target_digests
            .iter()
            .filter(|(_, digest)| **digest == anchored_digest)
            .map(|(path, _)| path.clone())
            .collect();
        let upgraded = build_upgraded(upgrades_dir, root, anchor, &parsed)?;
        let status_text = parsed.get_str("status").unwrap_or_default();
        let upgrade_state = if status_text == "bitcoin_block_attested" {
            "original_bitcoin_block_attested"
        } else if upgraded
            .as_ref()
            .map(|value| value.get_str("status") == Some("bitcoin_block_attested"))
            .unwrap_or(false)
        {
            "upgraded_bitcoin_block_attested"
        } else {
            "pending_after_upgrade_attempt"
        };
        rows.push(PValue::obj(vec![
            ("path", PValue::str(anchor.clone())),
            ("sha256", PValue::str(sha256_bytes(&data))),
            ("bytes", PValue::Int(data.len() as i64)),
            (
                "file_hash_algorithm",
                PValue::Str(
                    parsed
                        .get_str("file_hash_algorithm")
                        .unwrap_or_default()
                        .to_string(),
                ),
            ),
            ("anchored_file_digest", PValue::Str(anchored_digest)),
            ("status", PValue::Str(status_text.to_string())),
            (
                "bitcoin_attestations",
                parsed
                    .get("bitcoin_attestations")
                    .cloned()
                    .unwrap_or(PValue::Arr(Vec::new())),
            ),
            (
                "litecoin_attestations",
                parsed
                    .get("litecoin_attestations")
                    .cloned()
                    .unwrap_or(PValue::Arr(Vec::new())),
            ),
            (
                "pending_calendars",
                parsed
                    .get("pending_calendars")
                    .cloned()
                    .unwrap_or(PValue::Arr(Vec::new())),
            ),
            (
                "unknown_attestation_tags",
                parsed
                    .get("unknown_attestation_tags")
                    .cloned()
                    .unwrap_or(PValue::Arr(Vec::new())),
            ),
            (
                "other_attestation_types",
                parsed
                    .get("other_attestation_types")
                    .cloned()
                    .unwrap_or(PValue::Arr(Vec::new())),
            ),
            (
                "target",
                PValue::obj(vec![
                    ("path", PValue::Str(target)),
                    ("exists", PValue::Bool(target_exists)),
                    (
                        "sha256",
                        match target_sha {
                            Some(value) => PValue::Str(value),
                            None => PValue::Null,
                        },
                    ),
                    (
                        "matches_anchored_digest",
                        match matches {
                            Some(value) => PValue::Bool(value),
                            None => PValue::Null,
                        },
                    ),
                    (
                        "matching_current_targets",
                        PValue::Arr(matching_targets.into_iter().map(PValue::Str).collect()),
                    ),
                ]),
            ),
            ("upgraded", upgraded.unwrap_or(PValue::Null)),
            ("upgrade_state", PValue::str(upgrade_state)),
        ]));
    }
    let pending_paths: Vec<String> = rows
        .iter()
        .filter(|row| row.get_str("upgrade_state") == Some("pending_after_upgrade_attempt"))
        .map(|row| row.get_str("path").unwrap_or_default().to_string())
        .collect();
    let mut pending_sorted = pending_paths.clone();
    pending_sorted.sort();
    let mut mismatch_paths: Vec<String> = rows
        .iter()
        .filter(|row| {
            row.get("target")
                .and_then(|target| target.get_bool("matches_anchored_digest"))
                == Some(false)
        })
        .map(|row| row.get_str("path").unwrap_or_default().to_string())
        .collect();
    mismatch_paths.sort();
    let original_bitcoin = rows
        .iter()
        .filter(|row| row.get_str("upgrade_state") == Some("original_bitcoin_block_attested"))
        .count();
    let upgraded_bitcoin = rows
        .iter()
        .filter(|row| row.get_str("upgrade_state") == Some("upgraded_bitcoin_block_attested"))
        .count();
    let upgraded_files = rows
        .iter()
        .filter(|row| !row.get("upgraded").map(PValue::is_null).unwrap_or(true))
        .count();
    let summary = PValue::obj(vec![
        ("anchor_count", PValue::Int(rows.len() as i64)),
        (
            "original_bitcoin_block_attested",
            PValue::Int(original_bitcoin as i64),
        ),
        (
            "upgraded_bitcoin_block_attested",
            PValue::Int(upgraded_bitcoin as i64),
        ),
        (
            "pending_after_upgrade_attempt",
            PValue::Int(pending_sorted.len() as i64),
        ),
        (
            "upgraded_proofs_committed",
            PValue::Int(upgraded_files as i64),
        ),
        (
            "pending_paths",
            PValue::Arr(pending_sorted.into_iter().map(PValue::Str).collect()),
        ),
        (
            "target_digest_mismatch_paths",
            PValue::Arr(mismatch_paths.into_iter().map(PValue::Str).collect()),
        ),
    ]);
    Ok(PValue::obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("anchors", PValue::Arr(rows)),
        ("summary", summary),
    ]))
}

pub fn canonical_json(status: &PValue) -> String {
    format!("{}\n", status.dumps_pretty(2, false, false))
}

fn clean_relative_path(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.starts_with('/')
        && !rel.contains('\\')
        && !rel.contains("../")
        && rel != ".."
}

/// Verify that every recorded OTS-stamped snapshot matches its anchor's
/// embedded file digest, that the anchor bytes are unchanged, and that each
/// current target file is explicitly distinguished as changed and not matching
/// the historical anchor. Fails closed on missing fields, digest mismatches or
/// inconsistent current-target state.
pub fn verify_snapshots(root: &Path, manifest_path: Option<&Path>) -> Result<PValue, String> {
    let manifest_file = manifest_path
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(DEFAULT_SNAPSHOT_MANIFEST_REL));
    let text = fs::read_to_string(&manifest_file)
        .map_err(|error| format!("cannot read {}: {error}", manifest_file.display()))?;
    let doc = read_json_str_py(&text)
        .map_err(|error| format!("invalid snapshot manifest JSON: {error}"))?;
    if doc.get_str("schema") != Some(SNAPSHOT_SCHEMA) {
        return Err(format!(
            "snapshot manifest schema must be {SNAPSHOT_SCHEMA:?}"
        ));
    }
    let rows = doc
        .get("snapshots")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "snapshot manifest has no snapshots array".to_string())?;
    let mut errors: Vec<String> = Vec::new();
    let mut report_rows: Vec<PValue> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let label = format!("snapshots[{index}]");
        let field = |key: &str| -> String { row.get_str(key).unwrap_or("").to_string() };
        let anchor = field("anchor");
        let snapshot = field("snapshot");
        let target = field("current_target");
        let expected_anchor_sha = field("anchor_sha256");
        let expected_digest = field("anchored_file_digest");
        let expected_snapshot_sha = field("snapshot_sha256");
        let source_commit = field("source_commit");
        let impact = field("impact_on_sealed_claims");
        for (name, value) in [
            ("anchor", anchor.as_str()),
            ("snapshot", snapshot.as_str()),
            ("current_target", target.as_str()),
            ("anchor_sha256", expected_anchor_sha.as_str()),
            ("anchored_file_digest", expected_digest.as_str()),
            ("snapshot_sha256", expected_snapshot_sha.as_str()),
            ("source_commit", source_commit.as_str()),
            ("impact_on_sealed_claims", impact.as_str()),
        ] {
            if value.is_empty() {
                errors.push(format!("{label}: missing or empty {name}"));
            }
        }
        for (name, value) in [
            ("anchor", anchor.as_str()),
            ("snapshot", snapshot.as_str()),
            ("current_target", target.as_str()),
        ] {
            if !clean_relative_path(value) {
                errors.push(format!("{label}: {name} must be a clean relative path"));
            }
        }
        let mut snapshot_sha = String::new();
        let mut anchored_digest = String::new();
        let mut anchor_sha = String::new();
        let mut current_sha = String::new();
        if clean_relative_path(&anchor) {
            match fs::read(root.join(&anchor)) {
                Ok(bytes) => {
                    anchor_sha = sha256_bytes(&bytes);
                    if anchor_sha != expected_anchor_sha {
                        errors.push(format!(
                            "{label}: anchor sha256 {anchor_sha} != manifest {expected_anchor_sha}"
                        ));
                    }
                    match parse_ots(&bytes) {
                        Ok(parsed) => {
                            anchored_digest = parsed
                                .get_str("anchored_file_digest")
                                .unwrap_or_default()
                                .to_string();
                            if anchored_digest != expected_digest {
                                errors.push(format!(
                                    "{label}: anchor digest {anchored_digest} != manifest {expected_digest}"
                                ));
                            }
                        }
                        Err(error) => errors.push(format!("{label}: anchor parse failed: {error}")),
                    }
                }
                Err(error) => errors.push(format!("{label}: cannot read anchor {anchor}: {error}")),
            }
        }
        if clean_relative_path(&snapshot) {
            match fs::read(root.join(&snapshot)) {
                Ok(bytes) => {
                    snapshot_sha = sha256_bytes(&bytes);
                    if snapshot_sha != expected_snapshot_sha {
                        errors.push(format!(
                            "{label}: snapshot sha256 {snapshot_sha} != manifest {expected_snapshot_sha}"
                        ));
                    }
                    if !anchored_digest.is_empty() && snapshot_sha != anchored_digest {
                        errors.push(format!(
                            "{label}: snapshot sha256 {snapshot_sha} != anchor digest {anchored_digest}"
                        ));
                    }
                    if let Some(bytes_expected) = row.get_i64("snapshot_bytes") {
                        if bytes_expected >= 0 && bytes.len() as i64 != bytes_expected {
                            errors.push(format!(
                                "{label}: snapshot bytes {} != manifest {bytes_expected}",
                                bytes.len()
                            ));
                        }
                    }
                }
                Err(error) => {
                    errors.push(format!("{label}: cannot read snapshot {snapshot}: {error}"))
                }
            }
        }
        if clean_relative_path(&target) {
            match fs::read(root.join(&target)) {
                Ok(bytes) => {
                    current_sha = sha256_bytes(&bytes);
                    let recorded = row.get_str("current_target_sha256").unwrap_or("");
                    if current_sha != recorded {
                        errors.push(format!(
                            "{label}: current target sha256 {current_sha} != manifest {recorded}"
                        ));
                    }
                    if !anchored_digest.is_empty() && current_sha == anchored_digest {
                        errors.push(format!(
                            "{label}: current target unexpectedly matches historical anchor; no mismatch to distinguish"
                        ));
                    }
                    if row.get_bool("current_target_matches_anchor") != Some(false) {
                        errors.push(format!(
                            "{label}: current_target_matches_anchor must be false"
                        ));
                    }
                }
                Err(error) => errors.push(format!(
                    "{label}: cannot read current target {target}: {error}"
                )),
            }
        }
        if row.get_bool("later_changes_require_new_separately_stamped_file") != Some(true) {
            errors.push(format!(
                "{label}: later_changes_require_new_separately_stamped_file must be true"
            ));
        }
        if row
            .get("is_preregistration")
            .and_then(PValue::as_bool)
            .is_none()
        {
            errors.push(format!("{label}: missing boolean is_preregistration"));
        }
        let snapshot_matches = !snapshot_sha.is_empty() && snapshot_sha == anchored_digest;
        report_rows.push(PValue::obj(vec![
            ("anchor", PValue::str(anchor)),
            ("anchor_sha256", PValue::str(anchor_sha)),
            ("anchored_file_digest", PValue::str(anchored_digest)),
            ("snapshot", PValue::str(snapshot)),
            ("snapshot_sha256", PValue::str(snapshot_sha)),
            ("snapshot_matches_anchor", PValue::Bool(snapshot_matches)),
            ("current_target", PValue::str(target)),
            ("current_target_sha256", PValue::str(current_sha)),
            ("current_target_matches_anchor", PValue::Bool(false)),
            ("source_commit", PValue::str(source_commit)),
            ("explicitly_distinguished", PValue::Bool(true)),
        ]));
    }
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(PValue::obj(vec![
        ("schema", PValue::str(SNAPSHOT_VERIFY_SCHEMA)),
        ("ok", PValue::Bool(true)),
        ("manifest", PValue::str(DEFAULT_SNAPSHOT_MANIFEST_REL)),
        (
            "counts",
            PValue::obj(vec![
                ("snapshots", PValue::int(report_rows.len() as i64)),
                (
                    "snapshot_anchor_matches",
                    PValue::int(report_rows.len() as i64),
                ),
                (
                    "current_changed_targets",
                    PValue::int(report_rows.len() as i64),
                ),
            ]),
        ),
        ("snapshots", PValue::Arr(report_rows)),
    ]))
}

pub fn format_table(status: &PValue) -> String {
    let mut lines =
        vec!["path | original | upgraded | final_blocks | pending | target_match".to_string()];
    if let Some(anchors) = status.get_arr("anchors") {
        for row in anchors {
            let upgraded = row.get("upgraded").filter(|value| !value.is_null());
            let proof = match upgraded {
                Some(upgraded) => upgraded,
                None => row,
            };
            let upgraded_text = match upgraded {
                Some(upgraded) => upgraded
                    .get_str("status")
                    .unwrap_or_default()
                    .replace("_attested", ""),
                None => "none".to_string(),
            };
            let blocks = proof
                .get_arr("bitcoin_attestations")
                .map(|items| {
                    items
                        .iter()
                        .map(|item| {
                            item.get_i64("block_height")
                                .map(|v| v.to_string())
                                .unwrap_or_default()
                        })
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .unwrap_or_default();
            let blocks = if blocks.is_empty() {
                "-".to_string()
            } else {
                blocks
            };
            let pending = proof
                .get_arr("pending_calendars")
                .map(|items| items.len())
                .unwrap_or(0);
            let match_text = match row
                .get("target")
                .and_then(|target| target.get("matches_anchored_digest"))
            {
                None | Some(PValue::Null) => "n/a".to_string(),
                Some(PValue::Bool(true)) => "yes".to_string(),
                Some(_) => "NO".to_string(),
            };
            let original_text = row
                .get_str("status")
                .unwrap_or_default()
                .replace("_attested", "");
            lines.push(format!(
                "{} | {} | {} | {} | {} | {}",
                row.get_str("path").unwrap_or_default(),
                original_text,
                upgraded_text,
                blocks,
                pending,
                match_text
            ));
        }
    }
    if let Some(summary) = status.get("summary") {
        lines.push(format!(
            "SUMMARY: anchors={} original_bitcoin={} upgraded_bitcoin={} pending={} upgraded_files={}",
            summary.get_i64("anchor_count").unwrap_or(0),
            summary.get_i64("original_bitcoin_block_attested").unwrap_or(0),
            summary.get_i64("upgraded_bitcoin_block_attested").unwrap_or(0),
            summary.get_i64("pending_after_upgrade_attempt").unwrap_or(0),
            summary.get_i64("upgraded_proofs_committed").unwrap_or(0)
        ));
        if let Some(pending) = summary.get_arr("pending_paths") {
            if !pending.is_empty() {
                let joined: Vec<&str> = pending.iter().filter_map(PValue::as_str).collect();
                lines.push(format!("PENDING: {}", joined.join(", ")));
            }
        }
        if let Some(mismatch) = summary.get_arr("target_digest_mismatch_paths") {
            if !mismatch.is_empty() {
                let joined: Vec<&str> = mismatch.iter().filter_map(PValue::as_str).collect();
                lines.push(format!("TARGET_MISMATCH: {}", joined.join(", ")));
            }
        }
    }
    format!("{}\n", lines.join("\n"))
}

pub fn validate_status(status: &PValue) -> Vec<String> {
    let mut errors = Vec::new();
    if status.get_str("schema") != Some(SCHEMA) {
        let value = status
            .get("schema")
            .map(|v| v.dumps_compact(false, true))
            .unwrap_or_else(|| "None".to_string());
        errors.push(format!("unexpected schema {value}"));
    }
    let anchors = match status.get_arr("anchors") {
        Some(anchors) => anchors,
        None => {
            errors.push("anchors must be a list".to_string());
            return errors;
        }
    };
    let mut seen: BTreeSet<Option<&str>> = BTreeSet::new();
    for row in anchors {
        let path = row.get_str("path");
        if seen.contains(&path) {
            errors.push(format!("duplicate anchor {}", path.unwrap_or("None")));
        }
        seen.insert(path);
        if row.get_str("upgrade_state") == Some("upgraded_bitcoin_block_attested") {
            let upgraded = row.get("upgraded").filter(|value| !value.is_null());
            if upgraded.and_then(|v| v.get_str("status")) != Some("bitcoin_block_attested") {
                errors.push(format!(
                    "{}: upgraded state without bitcoin proof",
                    path.unwrap_or("None")
                ));
            } else if upgraded.and_then(|v| v.get_bool("same_anchored_digest")) != Some(true) {
                errors.push(format!(
                    "{}: upgraded proof embeds a different file digest",
                    path.unwrap_or("None")
                ));
            } else if let Some(attestations) =
                upgraded.and_then(|v| v.get_arr("bitcoin_attestations"))
            {
                if attestations
                    .iter()
                    .any(|att| att.get("merkle_root").map(PValue::is_null).unwrap_or(true))
                {
                    errors.push(format!(
                        "{}: upgraded bitcoin attestation missing merkle root",
                        path.unwrap_or("None")
                    ));
                }
            }
        }
        if row.get_str("upgrade_state") == Some("original_bitcoin_block_attested")
            && row.get_str("status") != Some("bitcoin_block_attested")
        {
            errors.push(format!(
                "{}: original bitcoin state disagrees with proof",
                path.unwrap_or("None")
            ));
        }
    }
    let summary = status.get("summary");
    let summary_count = summary.and_then(|s| s.get_i64("anchor_count"));
    if summary_count != Some(anchors.len() as i64) {
        errors.push("summary.anchor_count disagrees with anchors".to_string());
    }
    let pending_count = summary.and_then(|s| s.get_i64("pending_after_upgrade_attempt"));
    let pending_len = summary
        .and_then(|s| s.get_arr("pending_paths"))
        .map(|items| items.len() as i64)
        .unwrap_or(0);
    if pending_count != Some(pending_len) {
        errors
            .push("summary.pending_after_upgrade_attempt disagrees with pending_paths".to_string());
    }
    errors
}

/// Minimal Python-difflib-shaped unified diff (3 context lines).
fn unified_diff(
    old_lines: &[&str],
    new_lines: &[&str],
    fromfile: &str,
    tofile: &str,
) -> Vec<String> {
    let mut i = 0usize;
    let mut j = 0usize;
    // Simple greedy LCS using dynamic programming on lines.
    let n = old_lines.len();
    let m = new_lines.len();
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for a in (0..n).rev() {
        for b in (0..m).rev() {
            lcs[a][b] = if old_lines[a] == new_lines[b] {
                lcs[a + 1][b + 1] + 1
            } else {
                lcs[a + 1][b].max(lcs[a][b + 1])
            };
        }
    }
    let mut ops: Vec<(char, &str)> = Vec::new();
    while i < n && j < m {
        if old_lines[i] == new_lines[j] {
            ops.push((' ', old_lines[i]));
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            ops.push(('-', old_lines[i]));
            i += 1;
        } else {
            ops.push(('+', new_lines[j]));
            j += 1;
        }
    }
    while i < n {
        ops.push(('-', old_lines[i]));
        i += 1;
    }
    while j < m {
        ops.push(('+', new_lines[j]));
        j += 1;
    }
    // Group into hunks with 3 lines of context.
    let mut change_indices: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter(|(_, (tag, _))| *tag != ' ')
        .map(|(idx, _)| idx)
        .collect();
    if change_indices.is_empty() {
        return Vec::new();
    }
    let mut hunks: Vec<(usize, usize)> = Vec::new();
    let mut start = change_indices.remove(0);
    let mut end = start;
    for idx in change_indices {
        if idx <= end + 6 {
            end = idx;
        } else {
            hunks.push((start, end));
            start = idx;
            end = idx;
        }
    }
    hunks.push((start, end));
    let mut out = Vec::new();
    out.push(format!("--- {fromfile}"));
    out.push(format!("+++ {tofile}"));
    let mut old_prefix = vec![0usize; ops.len() + 1];
    let mut new_prefix = vec![0usize; ops.len() + 1];
    for (idx, (tag, _)) in ops.iter().enumerate() {
        old_prefix[idx + 1] = old_prefix[idx] + usize::from(*tag != '+');
        new_prefix[idx + 1] = new_prefix[idx] + usize::from(*tag != '-');
    }
    for (hstart, hend) in hunks {
        let lo = hstart.saturating_sub(3);
        let hi = (hend + 3).min(ops.len().saturating_sub(1));
        let old_pos = old_prefix[lo];
        let new_pos = new_prefix[lo];
        let old_count = old_prefix[hi + 1] - old_prefix[lo];
        let new_count = new_prefix[hi + 1] - new_prefix[lo];
        out.push(format!(
            "@@ -{},{} +{},{} @@",
            if old_count == 0 { old_pos } else { old_pos + 1 },
            old_count,
            if new_count == 0 { new_pos } else { new_pos + 1 },
            new_count
        ));
        for (tag, line) in &ops[lo..=hi] {
            out.push(format!("{tag}{line}"));
        }
    }
    out
}

fn arg_error(program: &str, message: &str) -> i32 {
    eprintln!("{program}: error: {message}");
    2
}

fn parse_cli(argv: &[String]) -> Result<(PathBuf, String, String, Option<&'static str>), String> {
    let mut root = default_root();
    let mut status_file = DEFAULT_STATUS_FILE.to_string();
    let mut upgrades_dir = DEFAULT_UPGRADES_DIR.to_string();
    let mut mode: Option<&'static str> = None;
    let mut i = 0;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "-h" || arg == "--help" {
            return Err("__HELP__".to_string());
        }
        match arg {
            "--json" | "--write" | "--check" | "--verify-snapshots" => {
                let selected = match arg {
                    "--json" => "json",
                    "--write" => "write",
                    "--verify-snapshots" => "verify-snapshots",
                    _ => "check",
                };
                if mode.is_some() {
                    return Err("argument --write: not allowed with argument --json".to_string());
                }
                mode = Some(selected);
                i += 1;
            }
            "--root" | "--status-file" | "--upgrades-dir" => {
                if i + 1 >= argv.len() {
                    return Err(format!("argument {arg}: expected one argument"));
                }
                let value = argv[i + 1].clone();
                match arg {
                    "--root" => root = PathBuf::from(value),
                    "--status-file" => status_file = value,
                    _ => upgrades_dir = value,
                }
                i += 2;
            }
            other if other.starts_with("--") && other.contains('=') => {
                let (name, value) = other.split_once('=').unwrap();
                match name {
                    "--root" => root = PathBuf::from(value),
                    "--status-file" => status_file = value.to_string(),
                    "--upgrades-dir" => upgrades_dir = value.to_string(),
                    _ => return Err(format!("unrecognized arguments: {other}")),
                }
                i += 1;
            }
            other => return Err(format!("unrecognized arguments: {other}")),
        }
    }
    Ok((root, status_file, upgrades_dir, mode))
}

pub fn run(argv: &[String]) -> i32 {
    let (root_arg, status_file, upgrades_arg, mode) = match parse_cli(argv) {
        Ok(parsed) => parsed,
        Err(error) => {
            if error == "__HELP__" {
                println!("usage: ots_status [--root DIR] [--status-file PATH] [--upgrades-dir PATH] [--json | --write | --check | --verify-snapshots]");
                return 0;
            }
            return arg_error("ots_status", &error);
        }
    };
    let root = abs_norm(&root_arg);
    let upgrades_dir = abs_norm(&root.join(&upgrades_arg));
    let status_path = abs_norm(&root.join(&status_file));
    if mode == Some("verify-snapshots") {
        return match verify_snapshots(&root, None) {
            Ok(report) => {
                println!("{}", report.dumps_pretty(2, true, true));
                0
            }
            Err(error) => {
                eprintln!("ots_status: snapshot verify FAIL: {error}");
                1
            }
        };
    }
    let status = match build_status(&root, &upgrades_dir) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("ots_status: error: {error}");
            return 1;
        }
    };
    match mode {
        Some("json") => {
            print!("{}", canonical_json(&status));
            0
        }
        Some("write") => {
            if let Some(parent) = status_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let text = canonical_json(&status);
            if let Err(error) = fs::write(&status_path, text.as_bytes()) {
                eprintln!("ots_status: error: {error}");
                return 1;
            }
            println!("wrote {}", rel_to(&root, &status_path));
            0
        }
        Some("check") => {
            print!("{}", format_table(&status));
            if !status_path.is_file() {
                eprintln!("ots_status: missing status file {}", status_path.display());
                return 1;
            }
            let recorded_text = match fs::read_to_string(&status_path) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("ots_status: invalid status JSON: {error}");
                    return 1;
                }
            };
            let recorded = match read_json_str_py(&recorded_text) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("ots_status: invalid status JSON: {error}");
                    return 1;
                }
            };
            let mut errors = validate_status(&status);
            if recorded != status {
                let computed = canonical_json(&status);
                let old_lines: Vec<&str> = gov_util::splitlines_py(&recorded_text);
                let new_lines: Vec<&str> = gov_util::splitlines_py(&computed);
                let diff = unified_diff(&old_lines, &new_lines, &status_file, "computed");
                errors.push("status file differs from computed status".to_string());
                if !diff.is_empty() {
                    errors.push(diff.iter().take(80).cloned().collect::<Vec<_>>().join("\n"));
                }
            }
            if !errors.is_empty() {
                for error in errors {
                    eprintln!("ots_status: FAIL: {error}");
                }
                return 1;
            }
            let summary = status.get("summary").unwrap();
            println!(
                "ots_status: OK anchors={} original_bitcoin={} upgraded_bitcoin={} pending={} upgraded_files={}",
                summary.get_i64("anchor_count").unwrap_or(0),
                summary.get_i64("original_bitcoin_block_attested").unwrap_or(0),
                summary.get_i64("upgraded_bitcoin_block_attested").unwrap_or(0),
                summary.get_i64("pending_after_upgrade_attempt").unwrap_or(0),
                summary.get_i64("upgraded_proofs_committed").unwrap_or(0)
            );
            0
        }
        _ => {
            print!("{}", format_table(&status));
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_and_ripemd160_vectors() {
        assert_eq!(
            hex(&sha1_vec(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex(&sha1_vec(b"")),
            "da39a3ee5e6b4b0d3255bfef95601890afd80709"
        );
        assert_eq!(
            hex(&ripemd160_vec(b"abc")),
            "8eb208f7e05d987a9b044a8e98c6b087f15a0bfc"
        );
        assert_eq!(
            hex(&ripemd160_vec(b"")),
            "9c1185a5c5e9fc54612808977ee8f548b2258d31"
        );
    }

    #[test]
    fn parse_rejects_bad_magic_and_truncation() {
        assert!(parse_ots(b"not an ots proof").is_err());
        assert!(parse_ots(HEADER_MAGIC).is_err());
    }
}
