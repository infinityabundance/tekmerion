//! Shared native helpers for the red-team refusal suites (T11.131.6g).
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::tools::gov_util;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sealed_clean_capture;
use crate::tools::sha256;

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn shell_quote(text: &str) -> String {
    if text.is_empty() {
        return "''".to_string();
    }
    let safe = text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c));
    if safe {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

pub fn write_bytes(path: &Path, data: &[u8]) -> Result<PathBuf, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path.to_path_buf())
}

pub fn write_text(path: &Path, text: &str) -> Result<PathBuf, String> {
    write_bytes(path, text.as_bytes())
}

pub fn write_csv(path: &Path, header: &[&str], rows: &[Vec<String>]) -> Result<PathBuf, String> {
    let mut out = String::new();
    let line = |fields: &[String]| -> String {
        fields
            .iter()
            .map(|f| {
                if f.contains(',') || f.contains('"') || f.contains('\n') {
                    format!("\"{}\"", f.replace('"', "\"\""))
                } else {
                    f.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(",")
    };
    out.push_str(&line(
        &header.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
    ));
    out.push('\n');
    for row in rows {
        out.push_str(&line(row));
        out.push('\n');
    }
    write_text(path, &out)
}

pub fn synthetic_elf(machine: u16, extra: &[u8]) -> Vec<u8> {
    let mut ident = vec![0x7fu8, b'E', b'L', b'F', 2, 1, 1, 0];
    ident.extend_from_slice(&[0u8; 8]);
    let mut header = Vec::with_capacity(64);
    header.extend_from_slice(&ident);
    header.extend_from_slice(&1u16.to_le_bytes());
    header.extend_from_slice(&machine.to_le_bytes());
    header.extend_from_slice(&1u32.to_le_bytes());
    header.extend_from_slice(&0u64.to_le_bytes());
    header.extend_from_slice(&0u64.to_le_bytes());
    header.extend_from_slice(&0u64.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&64u16.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(&64u16.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(extra);
    header
}

pub fn synthetic_elf_full(
    machine: u16,
    e_type: u16,
    shoff: u64,
    shnum: u16,
    extra: &[u8],
) -> Vec<u8> {
    let mut ident = vec![0x7fu8, b'E', b'L', b'F', 2, 1, 1, 0];
    ident.extend_from_slice(&[0u8; 8]);
    let mut header = Vec::with_capacity(64);
    header.extend_from_slice(&ident);
    header.extend_from_slice(&e_type.to_le_bytes());
    header.extend_from_slice(&machine.to_le_bytes());
    header.extend_from_slice(&1u32.to_le_bytes());
    header.extend_from_slice(&0u64.to_le_bytes());
    header.extend_from_slice(&0u64.to_le_bytes());
    header.extend_from_slice(&shoff.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&64u16.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(&64u16.to_le_bytes());
    header.extend_from_slice(&shnum.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(extra);
    header
}

fn parse_json(text: &str) -> Result<J, String> {
    py_json::parse(text, ParseOptions::relaxed()).map_err(|e| format!("{e:?}"))
}

pub fn normalize_dynamic(text: &str) -> String {
    let mut out = String::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if text[i..].starts_with("group=") {
            let mut j = i + "group=".len();
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            let boundary_before =
                i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if boundary_before && j > i + "group=".len() {
                out.push_str("group=<pid>");
                i = j;
                continue;
            }
        }
        if text[i..].starts_with("elapsed_s=")
            || text[i..].starts_with("available_gb=")
            || text[i..].starts_with("sampled_group_peak_rss_kb=")
            || text[i..].starts_with("max_process_vmhwm_kb=")
        {
            let key_end = text[i..].find('=').unwrap() + i;
            let key = &text[i..=key_end];
            let mut j = key_end + 1;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                j += 1;
            }
            if j > key_end + 1 {
                let boundary_before =
                    i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
                if boundary_before {
                    let replacement = match key {
                        "elapsed_s=" => "elapsed_s=<elapsed>",
                        "available_gb=" => "available_gb=<gb>",
                        "sampled_group_peak_rss_kb=" => "sampled_group_peak_rss_kb=<kb>",
                        "max_process_vmhwm_kb=" => "max_process_vmhwm_kb=<kb>",
                        _ => "",
                    };
                    out.push_str(replacement);
                    i = j;
                    continue;
                }
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

pub struct Suite {
    pub tmp: PathBuf,
    pub repo: PathBuf,
    pub results: Vec<J>,
    tmp_variants: Vec<String>,
    pub normalizer: Box<dyn Fn(&str) -> String>,
    excerpt_limit: usize,
}

pub struct CliOptions<'a> {
    pub env_extra: BTreeMap<String, String>,
    pub timeout: i64,
    pub cwd: Option<&'a Path>,
}

impl Default for CliOptions<'_> {
    fn default() -> Self {
        CliOptions {
            env_extra: BTreeMap::new(),
            timeout: 30,
            cwd: None,
        }
    }
}

impl Suite {
    pub fn new(tmp: &Path, normalizer: Box<dyn Fn(&str) -> String>) -> Suite {
        let repo = sealed_clean_capture::repo_root();
        let mut variants = vec![
            tmp.to_string_lossy().to_string(),
            gov_util::realpath_string(tmp),
            crate::tools::evidence_util::repo_relative(&repo, tmp),
            tmp.file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default(),
        ];
        variants.retain(|v| !v.is_empty() && v != ".");
        variants.sort_by_key(|v| std::cmp::Reverse(v.len()));
        variants.dedup();
        Suite {
            tmp: tmp.to_path_buf(),
            repo,
            results: Vec::new(),
            tmp_variants: variants,
            normalizer,
            excerpt_limit: 640,
        }
    }

    pub fn with_excerpt_limit(mut self, limit: usize) -> Suite {
        self.excerpt_limit = limit;
        self
    }

    pub fn norm_text(&self, text: &str) -> String {
        let mut value = text.to_string();
        for raw in &self.tmp_variants {
            value = value.replace(raw, "<TMP>");
        }
        (self.normalizer)(&value)
    }

    pub fn excerpt(&self, text: &str, limit: usize) -> String {
        let flat: String = self
            .norm_text(text)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let chars: Vec<char> = flat.chars().collect();
        if chars.len() > limit {
            let tail: String = chars[chars.len() - (limit - 3)..].iter().collect();
            format!("...{tail}")
        } else {
            flat
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_record(
        &mut self,
        attack_id: &str,
        category: &str,
        target: &str,
        attack: &str,
        expected_refusal: &str,
        actual_rc: Option<i64>,
        actual_outcome: &str,
        refused: bool,
        evidence: &str,
        command: &str,
    ) {
        let excerpt = self.excerpt(
            if evidence.is_empty() {
                actual_outcome
            } else {
                evidence
            },
            self.excerpt_limit,
        );
        let norm_outcome = self.norm_text(actual_outcome);
        let norm_command = self.norm_text(command);
        let evidence_sha256 = sha256_bytes(excerpt.as_bytes());
        self.results.push(J::obj([
            ("id", J::str(attack_id.to_string())),
            ("category", J::str(category.to_string())),
            ("target", J::str(target.to_string())),
            ("attack", J::str(attack.to_string())),
            ("expected_refusal", J::str(expected_refusal.to_string())),
            ("command", J::str(norm_command)),
            ("actual_rc", actual_rc.map(J::int).unwrap_or(J::Null)),
            ("actual_outcome", J::str(norm_outcome)),
            ("refused", J::Bool(refused)),
            ("evidence_excerpt", J::str(excerpt)),
            ("evidence_sha256", J::str(evidence_sha256)),
        ]));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn cli(
        &mut self,
        attack_id: &str,
        category: &str,
        target: &str,
        attack: &str,
        expected_refusal: &str,
        argv: &[String],
        token: &str,
        opts: CliOptions<'_>,
    ) {
        if argv.is_empty() {
            self.add_record(
                attack_id,
                category,
                target,
                attack,
                expected_refusal,
                None,
                "empty argv",
                false,
                "empty argv",
                "",
            );
            return;
        }
        let mut cmd = Command::new(&argv[0]);
        cmd.args(&argv[1..])
            .current_dir(opts.cwd.unwrap_or(&self.repo))
            .envs(opts.env_extra.iter())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        let start = Instant::now();
        let result = (|| -> Result<(i64, String), ()> {
            let mut child = cmd.spawn().map_err(|_| ())?;
            let mut stdout_pipe = child.stdout.take().unwrap();
            let mut stderr_pipe = child.stderr.take().unwrap();
            let out_handle = std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = stdout_pipe.read_to_end(&mut buf);
                buf
            });
            let err_handle = std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = stderr_pipe.read_to_end(&mut buf);
                buf
            });
            let deadline = start + Duration::from_secs(opts.timeout.max(1) as u64);
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        let rc = status.code().unwrap_or(1) as i64;
                        let out = String::from_utf8_lossy(&out_handle.join().unwrap_or_default())
                            .into_owned();
                        let err = String::from_utf8_lossy(&err_handle.join().unwrap_or_default())
                            .into_owned();
                        return Ok((rc, format!("{out}{err}")));
                    }
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    _ => {
                        let pid = child.id() as i32;
                        unsafe {
                            libc::kill(-pid, libc::SIGKILL);
                        }
                        let _ = child.wait();
                        return Err(());
                    }
                }
            }
        })();
        let (rc, output, refused, outcome) = match result {
            Ok((rc, output)) => {
                let refused = rc != 0 && output.contains(token);
                let outcome = if output.contains(token) {
                    format!("rc={rc} refused-token={token}")
                } else {
                    format!("rc={rc} missing-token={token}")
                };
                (Some(rc), output, refused, outcome)
            }
            Err(()) => (
                None,
                format!("timeout after {}s", opts.timeout),
                false,
                "timeout".to_string(),
            ),
        };
        let mut command = argv
            .iter()
            .map(|a| shell_quote(&self.norm_text(a)))
            .collect::<Vec<_>>()
            .join(" ");
        if !opts.env_extra.is_empty() {
            let prefix = opts
                .env_extra
                .iter()
                .map(|(k, v)| format!("{k}={}", shell_quote(&self.norm_text(v))))
                .collect::<Vec<_>>()
                .join(" ");
            command = format!("{prefix} {command}");
        }
        self.add_record(
            attack_id,
            category,
            target,
            attack,
            expected_refusal,
            rc,
            &outcome,
            refused,
            &output,
            &command,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn function_check(
        &mut self,
        attack_id: &str,
        category: &str,
        target: &str,
        attack: &str,
        expected_refusal: &str,
        command: &str,
        outcome: &str,
        token: &str,
        refused: Option<bool>,
    ) {
        let refused = refused.unwrap_or_else(|| !outcome.is_empty() && outcome.contains(token));
        self.add_record(
            attack_id,
            category,
            target,
            attack,
            expected_refusal,
            None,
            outcome,
            refused,
            outcome,
            command,
        );
    }

    pub fn expect_exception_result(
        &mut self,
        attack_id: &str,
        category: &str,
        target: &str,
        attack: &str,
        expected_refusal: &str,
        command: &str,
        result: Result<(), (String, String)>,
        exception_names: &[&str],
        token: &str,
    ) {
        let (outcome, refused) = match result {
            Ok(()) => ("NO-REFUSAL returned=None".to_string(), false),
            Err((kind, reason)) => {
                let outcome = format!("{kind}:{reason}");
                let refused = exception_names.contains(&kind.as_str()) && outcome.contains(token);
                (outcome, refused)
            }
        };
        self.function_check(
            attack_id,
            category,
            target,
            attack,
            expected_refusal,
            command,
            &outcome,
            token,
            Some(refused),
        );
    }
}

pub fn tool_path(name: &str) -> Result<PathBuf, String> {
    if let Ok(dir) = std::env::var("TEKMERION_BIN_DIR") {
        let candidate = PathBuf::from(dir).join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    sealed_clean_capture::sibling_tool(name)
}

pub fn parse_json_file(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{e}"))?;
    parse_json(&text)
}

pub fn write_json_file(
    path: &Path,
    value: &J,
    indent: bool,
    sort: bool,
) -> Result<PathBuf, String> {
    let text = if indent {
        format!("{}\n", value.dumps_pretty(2, sort, true))
    } else {
        value.dumps_canonical(true)
    };
    write_text(path, &text)
}

pub fn chmod_executable(path: &Path) -> Result<(), String> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub fn xz_compress(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut child = Command::new("xz")
        .args(["-6", "-T1", "-c"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("xz: {e}"))?;
    use std::io::Write;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(data).map_err(|e| format!("{e}"))?;
    }
    let output = child.wait_with_output().map_err(|e| format!("{e}"))?;
    if !output.status.success() {
        return Err(format!(
            "xz failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(output.stdout)
}

pub fn tail_chars(text: &str, count: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= count {
        text.to_string()
    } else {
        chars[chars.len() - count..].iter().collect()
    }
}

pub fn tail_lines(text: &str, count: usize) -> Vec<J> {
    let lines: Vec<&str> = text.trim().lines().collect();
    let start = lines.len().saturating_sub(count);
    lines[start..]
        .iter()
        .map(|l| J::str((*l).to_string()))
        .collect()
}
