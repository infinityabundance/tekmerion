//! Raw SHA-256 hex digest, shared by the Slice D receipt tools.
//!
//! This is a thin wrapper over the already-vendored `sha2` crate. It is
//! deliberately *not* [`crate::Digest`]: that type is domain-separated and is
//! used for evidence identities, whereas the receipt tools need the plain digest
//! of a file's bytes (the same thing `sha256sum` and Python's `hashlib` print).
//!
//! **Not on the verdict path.**

use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest as _, Sha256};

/// Lowercase hex SHA-256 of `bytes` (64 characters).
pub fn hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
        out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
    }
    out
}

/// Lowercase hex SHA-256 of a file, streamed in bounded chunks.
pub fn hex_file(path: &Path) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
        out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
    }
    Ok(out)
}

/// Lowercase hex SHA-256 of a streaming reader, in bounded chunks.
pub fn hex_reader(mut reader: impl Read) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| format!("cannot read: {error}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
        out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
    }
    Ok(out)
}

/// True when `text` is exactly 64 ASCII hex characters (either case).
pub fn is_hex_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Validate a hex digest and normalise it to lowercase.
pub fn normalize_hex_digest(text: &str) -> Result<String, String> {
    if !is_hex_digest(text) {
        return Err(format!(
            "expected 64 hexadecimal characters, got {} bytes",
            text.len()
        ));
    }
    Ok(text.to_ascii_lowercase())
}

/// Compare bytes to a recorded hex digest, refusing malformed digests.
pub fn bytes_match_digest(bytes: &[u8], expected_hex: &str) -> bool {
    match normalize_hex_digest(expected_hex.trim()) {
        Ok(expected) => hex(bytes) == expected,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_known_vectors() {
        assert_eq!(
            hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn matches_multiblock_nist_vectors() {
        assert_eq!(
            hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            hex(b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"),
            "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
        );
    }

    #[test]
    fn matches_padding_and_block_boundaries() {
        let check = |bytes: &[u8], expected: &str| assert_eq!(hex(bytes), expected);
        check(
            &[b'a'; 55],
            "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318",
        );
        check(
            &[b'a'; 56],
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a",
        );
        check(
            &[b'a'; 63],
            "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34",
        );
        check(
            &[b'a'; 64],
            "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb",
        );
        check(
            &[b'a'; 128],
            "6836cf13bac400e9105071cd6af47084dfacad4e5e302c94bfed24e013afb73e",
        );
    }

    #[test]
    fn file_and_digest_helpers() {
        let path = std::env::temp_dir().join(format!(
            "tekmerion-sha256-test-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(
            hex_file(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let _ = std::fs::remove_file(&path);
        assert!(hex_file(Path::new("/nonexistent/tekmerion-sha")).is_err());
        let digest = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD";
        assert!(is_hex_digest(digest));
        assert!(!is_hex_digest("abc"));
        assert_eq!(
            normalize_hex_digest(digest).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(normalize_hex_digest("zz").is_err());
        assert!(bytes_match_digest(b"abc", digest));
        assert!(!bytes_match_digest(b"abc", "not-a-digest"));
        assert_eq!(hex_reader(&b"abc"[..]).unwrap(), hex(b"abc"));
    }
}
