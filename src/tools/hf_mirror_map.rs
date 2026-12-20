//! `hf_mirror_map` — historical canonical -> Hugging Face mirror commit map
//! (T11.131.5 port of `tools/hf_mirror_map.py`). The committed map is a
//! historical artefact; `--check` verifies it and `--verify-direct` delegates
//! to the native direct-sync verifier. **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use crate::tools::gov_util::{
    self, py_list_repr, py_option_str, py_repr, splitlines_py, OrderedJson,
};
use crate::tools::hf_direct_sync;
use crate::tools::json;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const SCHEMA: &str = "tekmerion.hf-mirror-map/1";
pub const DECISION_RECORD: &str =
    "research/decisions/0001-canonical-history-and-mirror-provenance.md";
pub const SUPERSEDED_BY: &str = "research/decisions/0003-hf-direct-canonical-sync.md";
pub const DEFAULT_REMOTE: &str = "huggingface";
pub const DEFAULT_MIRROR: &str = "/tmp/hf-rebuild2";
pub const DEFAULT_CANONICAL_STAGING_REF: &str = "refs/heads/staging";
pub const DEFAULT_MIRROR_STAGING_REF: &str = "refs/heads/staging";
pub const DEFAULT_CANONICAL_MAIN_REF: &str = "refs/heads/main";
pub const DEFAULT_MIRROR_MAIN_REF: &str = "refs/remotes/hf/main";

fn default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn git(repo: &str, args: &[&str]) -> Result<String, String> {
    let mut argv = vec![
        "git".to_string(),
        "--no-optional-locks".to_string(),
        "-C".to_string(),
        repo.to_string(),
    ];
    argv.extend(args.iter().map(|arg| (*arg).to_string()));
    let output = subprocess::run(
        &argv,
        &SubprocessOptions {
            max_output_bytes: 64 * 1024 * 1024,
            new_process_group: false,
            ..SubprocessOptions::default()
        },
    )
    .map_err(|error| error.message)?;
    if !output.success {
        let stderr = output.stderr_lossy().trim().to_string();
        let stdout = output.stdout_lossy().trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(format!("git {} failed in {repo}: {detail}", args.join(" ")));
    }
    Ok(output.stdout_lossy())
}

pub fn rev_parse(repo: &str, reference: &str) -> Result<String, String> {
    let value = git(repo, &["rev-parse", "--verify", reference])?
        .trim()
        .to_string();
    if value.len() != 40 {
        return Err(format!(
            "unexpected object id for {reference} in {repo}: {}",
            py_repr(&value)
        ));
    }
    Ok(value)
}

#[derive(Debug, Clone)]
pub struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
    pub subject: String,
}

pub fn collect_commits(repo: &str, reference: &str) -> Result<Vec<Commit>, String> {
    let listing = git(repo, &["rev-list", "--reverse", reference])?;
    let hashes: Vec<String> = splitlines_py(&listing)
        .into_iter()
        .map(|line| line.to_string())
        .collect();
    if hashes.is_empty() {
        return Err(format!("no commits reachable from {reference} in {repo}"));
    }
    let log = git(repo, &["log", "--format=%H%x09%P%x09%s", reference])?;
    let mut metadata: BTreeMap<String, Commit> = BTreeMap::new();
    for line in splitlines_py(&log) {
        let parts: Vec<&str> = line.splitn(3, '\t').collect();
        if parts.len() != 3 {
            return Err(format!("unparseable log line in {repo}: {}", py_repr(line)));
        }
        let parents: Vec<String> = parts[1].split_whitespace().map(|s| s.to_string()).collect();
        metadata.insert(
            parts[0].to_string(),
            Commit {
                hash: parts[0].to_string(),
                parents,
                subject: parts[2].to_string(),
            },
        );
    }
    let mut commits = Vec::new();
    for hash in hashes {
        let meta = metadata
            .get(&hash)
            .cloned()
            .ok_or_else(|| format!("missing metadata for {hash} in {repo}"))?;
        commits.push(meta);
    }
    Ok(commits)
}

#[derive(Debug, Clone)]
pub struct MapResult {
    pub pairs_count: usize,
    pub mapped_canonical: String,
    pub mapped_hf: String,
    pub tree_equals: bool,
    pub document: OrderedJson,
    pub text: String,
}

#[allow(clippy::too_many_arguments)]
pub fn build_map(
    canonical_repo: &str,
    mirror_repo: &str,
    canonical_staging_ref: &str,
    mirror_staging_ref: &str,
    canonical_main_ref: &str,
    mirror_main_ref: &str,
    anchor_canonical: Option<&str>,
    anchor_hf: Option<&str>,
) -> Result<MapResult, String> {
    let canonical = collect_commits(canonical_repo, canonical_staging_ref)?;
    let mirror = collect_commits(mirror_repo, mirror_staging_ref)?;
    if canonical.len() != mirror.len() {
        return Err(format!(
            "commit count mismatch: canonical {canonical_staging_ref} has {} commits, mirror {mirror_staging_ref} has {} commits; refusing to guess a map",
            canonical.len(),
            mirror.len()
        ));
    }
    let canonical_index: BTreeMap<String, usize> = canonical
        .iter()
        .enumerate()
        .map(|(index, commit)| (commit.hash.clone(), index))
        .collect();
    let mirror_index: BTreeMap<String, usize> = mirror
        .iter()
        .enumerate()
        .map(|(index, commit)| (commit.hash.clone(), index))
        .collect();

    for (index, (left, right)) in canonical.iter().zip(mirror.iter()).enumerate() {
        if left.subject != right.subject {
            return Err(format!(
                "subject mismatch at position {index}: canonical {} {} != mirror {} {}",
                left.hash,
                py_repr(&left.subject),
                right.hash,
                py_repr(&right.subject)
            ));
        }
        let mut expected_parents = Vec::new();
        for parent in &left.parents {
            let Some(parent_index) = canonical_index.get(parent) else {
                return Err(format!(
                    "canonical parent {parent} of {} is outside the staging map",
                    left.hash
                ));
            };
            expected_parents.push(mirror[*parent_index].hash.clone());
        }
        if right.parents != expected_parents {
            return Err(format!(
                "parent-chain mismatch at position {index}: canonical {} expects mirror parents {}, mirror {} has {}",
                left.hash,
                py_list_repr(&expected_parents),
                right.hash,
                py_list_repr(&right.parents)
            ));
        }
        for parent in &right.parents {
            if !mirror_index.contains_key(parent) {
                return Err(format!(
                    "mirror parent {parent} of {} is outside the staging map",
                    right.hash
                ));
            }
        }
    }

    let anchor_index = match anchor_canonical {
        None => canonical.len() - 1,
        Some(anchor) => match canonical_index.get(anchor) {
            Some(index) => *index,
            None => {
                return Err(format!(
                    "anchor canonical {anchor} is outside {canonical_staging_ref}"
                ))
            }
        },
    };
    if let Some(anchor_hf) = anchor_hf {
        if mirror[anchor_index].hash != anchor_hf {
            return Err(format!(
                "anchor mirror hash mismatch: canonical anchor {} maps to {}, not {anchor_hf}",
                canonical[anchor_index].hash, mirror[anchor_index].hash
            ));
        }
    }
    let pairs: Vec<(String, String)> = canonical[..=anchor_index]
        .iter()
        .zip(mirror[..=anchor_index].iter())
        .map(|(left, right)| (left.hash.clone(), right.hash.clone()))
        .collect();
    let canonical_staging = rev_parse(canonical_repo, canonical_staging_ref)?;
    let hf_staging = rev_parse(mirror_repo, mirror_staging_ref)?;
    if canonical_staging != canonical.last().unwrap().hash
        || hf_staging != mirror.last().unwrap().hash
    {
        return Err("rev-list tail does not equal the resolved staging head".to_string());
    }
    let canonical_main = rev_parse(canonical_repo, canonical_main_ref)?;
    let hf_main = rev_parse(mirror_repo, mirror_main_ref)?;
    let Some(main_index) = canonical_index.get(&canonical_main) else {
        return Err(format!(
            "canonical main {canonical_main} is not reachable from {canonical_staging_ref}"
        ));
    };
    let hf_main_staging_equivalent = mirror[*main_index].hash.clone();
    let canonical_tree = rev_parse(
        mirror_repo,
        &format!("{hf_main_staging_equivalent}^{{tree}}"),
    )?;
    let hf_main_tree = rev_parse(mirror_repo, &format!("{hf_main}^{{tree}}"))?;
    let tree_equals = canonical_tree == hf_main_tree;
    if !tree_equals {
        return Err(format!(
            "HF main tree does not equal the filtered tree of canonical main: canonical {canonical_main} -> mirror staging {hf_main_staging_equivalent} tree {canonical_tree}, HF main {hf_main} tree {hf_main_tree}"
        ));
    }

    let mapped_canonical = canonical[anchor_index].hash.clone();
    let mapped_hf = mirror[anchor_index].hash.clone();
    let document = OrderedJson::Obj(vec![
        ("schema".into(), OrderedJson::Str(SCHEMA.into())),
        (
            "name".into(),
            OrderedJson::Str("tekmerion Hugging Face mirror commit map".into()),
        ),
        (
            "description".into(),
            OrderedJson::Str("Deterministic one-to-one map from canonical (unrewritten) staging commit hashes to Hugging Face mirror staging commit hashes. The canonical history is the local and Gitea history with identical hashes; Hugging Face is the primary public publishing surface and a deterministic rewritten mirror. Receipts and evidence cite canonical hashes; translate them to HF hashes through this map.".into()),
        ),
        (
            "decision_record".into(),
            OrderedJson::Str(DECISION_RECORD.into()),
        ),
        (
            "canonical_history".into(),
            OrderedJson::Obj(vec![
                (
                    "remote".into(),
                    OrderedJson::Str("https://gitea.com/riaandebeer/tekmerion.git".into()),
                ),
                (
                    "role".into(),
                    OrderedJson::Str("canonical unrewritten history; receipts and evidence cite these hashes".into()),
                ),
                (
                    "staging_ref".into(),
                    OrderedJson::Str(canonical_staging_ref.into()),
                ),
                (
                    "main_ref".into(),
                    OrderedJson::Str(canonical_main_ref.into()),
                ),
            ]),
        ),
        (
            "hf_mirror".into(),
            OrderedJson::Obj(vec![
                (
                    "remote".into(),
                    OrderedJson::Str("https://huggingface.co/riaandebeer/tekmerion".into()),
                ),
                (
                    "role".into(),
                    OrderedJson::Str("primary public publishing surface; deterministic rewritten mirror".into()),
                ),
                (
                    "staging_ref".into(),
                    OrderedJson::Str(mirror_staging_ref.into()),
                ),
                ("main_ref".into(), OrderedJson::Str(mirror_main_ref.into())),
                ("main_is_snapshot".into(), OrderedJson::Bool(true)),
            ]),
        ),
        (
            "mapped_through".into(),
            OrderedJson::Obj(vec![
                ("canonical".into(), OrderedJson::Str(mapped_canonical.clone())),
                ("hf".into(), OrderedJson::Str(mapped_hf.clone())),
                ("position".into(), OrderedJson::Int(anchor_index as i64)),
                (
                    "note".into(),
                    OrderedJson::Str("pairs map the prefix through this commit; --check still verifies all later commits one-to-one by subject/parent chain, allowing a trailing map-update metadata commit without a self-referential hash".into()),
                ),
            ]),
        ),
        (
            "main_mapping".into(),
            OrderedJson::Obj(vec![
                (
                    "canonical_main_ref".into(),
                    OrderedJson::Str(canonical_main_ref.into()),
                ),
                (
                    "mirror_main_ref".into(),
                    OrderedJson::Str(mirror_main_ref.into()),
                ),
                (
                    "mapping_basis".into(),
                    OrderedJson::Str("HF main is a snapshot commit outside the staging one-to-one map; its tree equals the HF filtered tree of the mirror staging commit mapped from canonical main, verified by tree hash equality at check time".into()),
                ),
                (
                    "tree_equals_filtered_canonical_tree".into(),
                    OrderedJson::Bool(tree_equals),
                ),
                ("main_is_snapshot".into(), OrderedJson::Bool(true)),
            ]),
        ),
        (
            "generated_by".into(),
            OrderedJson::Str("tools/hf_mirror_map.py".into()),
        ),
        (
            "regenerate".into(),
            OrderedJson::Str("python3 tools/hf_mirror_map.py".into()),
        ),
        (
            "check".into(),
            OrderedJson::Str("python3 tools/hf_mirror_map.py --check research/hf-mirror-map.json".into()),
        ),
        (
            "mirror_filters".into(),
            OrderedJson::Arr(vec![
                OrderedJson::Str("excluded historical blob research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz".into()),
                OrderedJson::Str("Git LFS pointers for *.gz, *.o, *.ots, *.bin, *.out, *.proof, *.xz and *.crate".into()),
                OrderedJson::Str("author/committer identity normalised to Riaan de Beer <rdebeer.infinityabundance@gmail.com>".into()),
                OrderedJson::Str("Co-authored-by trailers stripped".into()),
            ]),
        ),
        (
            "notes".into(),
            OrderedJson::Arr(vec![
                OrderedJson::Str("Every pair is one-to-one by position in `git rev-list --reverse` order; the two staging histories have equal counts and their tail commits are checked structurally even when trailing the mapped anchor.".into()),
                OrderedJson::Str("Commit subjects match one-to-one and parent chains align; mirror commit bodies may differ where Co-authored-by trailers were stripped.".into()),
                OrderedJson::Str("Mirror commits have normalised author/committer identity, normalised message bodies with trailers stripped, and LFS/removed-blob filters applied, so their hashes differ from canonical hashes by design.".into()),
                OrderedJson::Str(format!("Canonical history is never rewritten; rewrites happen only on the HF mirror and are recorded/mapped here (decision record {DECISION_RECORD}).")),
            ]),
        ),
        (
            "pairs_count".into(),
            OrderedJson::Int(pairs.len() as i64),
        ),
        (
            "pairs".into(),
            OrderedJson::Arr(
                pairs
                    .into_iter()
                    .map(|(canonical, hf)| {
                        OrderedJson::Obj(vec![
                            ("canonical".into(), OrderedJson::Str(canonical)),
                            ("hf".into(), OrderedJson::Str(hf)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ]);
    let text = format!("{}\n", document.encode_pretty(2, false));
    Ok(MapResult {
        pairs_count: canonical[..=anchor_index].len(),
        mapped_canonical,
        mapped_hf,
        tree_equals,
        document,
        text,
    })
}

fn read_existing_anchor(path: &str) -> Option<(Option<String>, Option<String>)> {
    let text = fs::read_to_string(path).ok()?;
    let data = json::parse(text.as_bytes()).ok()?;
    let mapped = data.get("mapped_through").and_then(json::Json::as_obj)?;
    let anchor_canonical = mapped
        .get("canonical")
        .and_then(json::Json::as_str)
        .map(|s| s.to_string());
    let anchor_hf = mapped
        .get("hf")
        .and_then(json::Json::as_str)
        .map(|s| s.to_string());
    Some((anchor_canonical, anchor_hf))
}

struct CliArgs {
    canonical: String,
    mirror: String,
    output: String,
    canonical_staging_ref: String,
    mirror_staging_ref: String,
    canonical_main_ref: String,
    mirror_main_ref: String,
    anchor_canonical: Option<String>,
    anchor_hf: Option<String>,
    check: Option<String>,
    verify_direct: bool,
    remote: String,
    timeout: i64,
}

fn parse_cli(args: &[String]) -> Result<CliArgs, i32> {
    let root = default_root();
    let mut parsed = CliArgs {
        canonical: root.to_string_lossy().into_owned(),
        mirror: DEFAULT_MIRROR.to_string(),
        output: root
            .join("research/hf-mirror-map.json")
            .to_string_lossy()
            .into_owned(),
        canonical_staging_ref: DEFAULT_CANONICAL_STAGING_REF.to_string(),
        mirror_staging_ref: DEFAULT_MIRROR_STAGING_REF.to_string(),
        canonical_main_ref: DEFAULT_CANONICAL_MAIN_REF.to_string(),
        mirror_main_ref: DEFAULT_MIRROR_MAIN_REF.to_string(),
        anchor_canonical: None,
        anchor_hf: None,
        check: None,
        verify_direct: false,
        remote: DEFAULT_REMOTE.to_string(),
        timeout: 900,
    };
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--verify-direct" {
            parsed.verify_direct = true;
            i += 1;
            continue;
        }
        if arg == "-h" || arg == "--help" {
            println!("usage: hf_mirror_map [--canonical DIR] [--mirror DIR] [--check PATH] [--verify-direct] ...");
            return Err(0);
        }
        if !arg.starts_with("--") {
            eprintln!("hf_mirror_map: error: unrecognized arguments: {arg}");
            return Err(2);
        }
        if i + 1 >= args.len() {
            eprintln!("hf_mirror_map: error: argument {arg}: expected one argument");
            return Err(2);
        }
        let value = args[i + 1].clone();
        match arg {
            "--canonical" => parsed.canonical = value,
            "--mirror" => parsed.mirror = value,
            "--output" => parsed.output = value,
            "--canonical-staging-ref" => parsed.canonical_staging_ref = value,
            "--mirror-staging-ref" => parsed.mirror_staging_ref = value,
            "--canonical-main-ref" => parsed.canonical_main_ref = value,
            "--mirror-main-ref" => parsed.mirror_main_ref = value,
            "--anchor-canonical" => parsed.anchor_canonical = Some(value),
            "--anchor-hf" => parsed.anchor_hf = Some(value),
            "--check" => parsed.check = Some(value),
            "--remote" => parsed.remote = value,
            "--timeout" => match value.parse() {
                Ok(number) => parsed.timeout = number,
                Err(_) => {
                    eprintln!("hf_mirror_map: error: --timeout must be an integer");
                    return Err(2);
                }
            },
            other => {
                eprintln!("hf_mirror_map: error: unrecognized arguments: {other}");
                return Err(2);
            }
        }
        i += 2;
    }
    Ok(parsed)
}

pub fn run_cli(args: &[String]) -> i32 {
    let parsed = match parse_cli(args) {
        Ok(value) => value,
        Err(code) => return code,
    };
    if parsed.verify_direct {
        match hf_direct_sync::verify_remote(
            &parsed.canonical,
            &parsed.remote,
            &parsed.canonical_staging_ref,
            &parsed.canonical_main_ref,
            None,
            Some(parsed.timeout),
        ) {
            Err(error) => {
                eprintln!("hf_mirror_map: direct-check FAIL: {error}");
                return 2;
            }
            Ok(result) => {
                if result.ok {
                    let refs: Vec<String> = result
                        .heads
                        .iter()
                        .map(|(_, reference)| reference.clone())
                        .collect();
                    println!(
                        "hf_mirror_map: direct-check OK canonical_staging={} remote_staging={} remote_main={} heads={} tags=0",
                        result.canonical_staging,
                        py_option_str(result.remote_staging.as_deref()),
                        py_option_str(result.remote_main.as_deref()),
                        py_list_repr(&refs)
                    );
                    return 0;
                }
                println!(
                    "hf_mirror_map: direct-check FAIL canonical_staging={} remote_staging={} errors={}",
                    result.canonical_staging,
                    py_option_str(result.remote_staging.as_deref()),
                    result.errors.join(" | ")
                );
                return 1;
            }
        }
    }
    let mut anchor_canonical = parsed.anchor_canonical.clone();
    let mut anchor_hf = parsed.anchor_hf.clone();
    if let Some(check_path) = &parsed.check {
        if let Some((found_canonical, found_hf)) = read_existing_anchor(check_path) {
            anchor_canonical = found_canonical;
            anchor_hf = found_hf;
        }
    }
    let result = match build_map(
        &parsed.canonical,
        &parsed.mirror,
        &parsed.canonical_staging_ref,
        &parsed.mirror_staging_ref,
        &parsed.canonical_main_ref,
        &parsed.mirror_main_ref,
        anchor_canonical.as_deref(),
        anchor_hf.as_deref(),
    ) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("hf_mirror_map: FAIL: {error}");
            return 2;
        }
    };
    let tree_text = if result.tree_equals { "true" } else { "false" };
    if let Some(check_path) = &parsed.check {
        let existing_text = match fs::read_to_string(check_path) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("hf_mirror_map: FAIL: cannot read {check_path}: {error}");
                return 2;
            }
        };
        if existing_text != result.text {
            let existing = match json::parse(existing_text.as_bytes()) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("hf_mirror_map: FAIL: {check_path} is not valid JSON: {error}");
                    return 1;
                }
            };
            let regenerated = json::parse(result.text.as_bytes()).unwrap_or(json::Json::Null);
            if existing != regenerated {
                eprintln!("hf_mirror_map: FAIL: {check_path} differs from the regenerated map");
                return 1;
            }
            eprintln!("hf_mirror_map: FAIL: {check_path} differs only in JSON formatting");
            return 1;
        }
        println!(
            "hf_mirror_map: OK pairs={} mapped_canonical={} mapped_hf={} tree_equals={} historical=true superseded_by={SUPERSEDED_BY}",
            result.pairs_count, result.mapped_canonical, result.mapped_hf, tree_text
        );
        return 0;
    }
    let output_path = gov_util::abspath(&PathBuf::from(&parsed.output));
    if let Err(error) = crate::tools::fsutil::write_atomic(&output_path, result.text.as_bytes()) {
        eprintln!("hf_mirror_map: FAIL: {error}");
        return 2;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&output_path, fs::Permissions::from_mode(0o644));
    }
    let rel = gov_util::relpath(&output_path, &default_root());
    println!(
        "hf_mirror_map: wrote {} pairs={} mapped_canonical={} mapped_hf={} tree_equals={} historical=true superseded_by={SUPERSEDED_BY}",
        rel.display(),
        result.pairs_count,
        result.mapped_canonical,
        result.mapped_hf,
        tree_text
    );
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_serializes_with_python_spacing_and_insertion_order() {
        let doc = OrderedJson::Obj(vec![
            ("schema".into(), OrderedJson::Str(SCHEMA.into())),
            ("pairs_count".into(), OrderedJson::Int(1)),
            (
                "pairs".into(),
                OrderedJson::Arr(vec![OrderedJson::Obj(vec![
                    ("canonical".into(), OrderedJson::Str("a".into())),
                    ("hf".into(), OrderedJson::Str("b".into())),
                ])]),
            ),
        ]);
        assert_eq!(
            doc.encode_pretty(2, false),
            "{\n  \"schema\": \"tekmerion.hf-mirror-map/1\",\n  \"pairs_count\": 1,\n  \"pairs\": [\n    {\n      \"canonical\": \"a\",\n      \"hf\": \"b\"\n    }\n  ]\n}"
        );
    }
}
