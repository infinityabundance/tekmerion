//! T11.130.15 acceptance tests: bounded collapsible critical-path tree
//! rendering, presentation-only theme selection, and PTY automation for
//! terminal restoration/refresh/resize. Native Rust only (libc PTY); no
//! Python, no network, no full-screen TUI.

use std::ffi::CStr;
use std::fs::{self, File, OpenOptions};

use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tekmerion::tools::flight_recorder::{
    render_critical_path_tree_with, TreeRenderOptions, TreeView, MAX_CRITICAL_PATH_NODES,
    MAX_TREE_DEPTH,
};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::observability::Theme;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_tekmerion")
}

fn temp_dir(label: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-130-15-{label}-{}-{}-{}",
        std::process::id(),
        tekmerion::tools::proc::now_unix_ms(),
        serial
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
    stdout_bytes: Vec<u8>,
    stderr_bytes: Vec<u8>,
}

fn run_clean(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(args);
    for key in [
        "CI",
        "GITHUB_ACTIONS",
        "GITLAB_CI",
        "BUILDKITE",
        "TEAMCITY_VERSION",
        "NO_COLOR",
        "COLUMNS",
        "TEKMERION_THEME",
        "TEKMERION_ASCII",
        "TEKMERION_REDUCED_MOTION",
        "TEKMERION_CONFIG",
        "TEKMERION_PROFILE",
        "TEKMERION_STATE_DIR",
    ] {
        command.env_remove(key);
    }
    command.env("TERM", "xterm-256color");
    for (key, value) in env {
        command.env(key, value);
    }
    let output = command.output().expect("run tekmerion");
    Output {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        stdout_bytes: output.stdout,
        stderr_bytes: output.stderr,
    }
}

fn run(args: &[&str]) -> Output {
    run_clean(args, &[])
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes())
        .unwrap_or_else(|error| panic!("expected JSON: {error}\n{text}"))
}

fn string_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

fn strip_ansi(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == 0x1b && index + 1 < bytes.len() && bytes[index + 1] == b'[' {
            index += 2;
            while index < bytes.len() {
                let byte = bytes[index];
                index += 1;
                if (0x40..=0x7e).contains(&byte) {
                    break;
                }
            }
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn contains_braille(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{2800}'..='\u{28ff}').contains(&ch))
}

fn has_escape(bytes: &[u8]) -> bool {
    bytes.contains(&0x1b)
}

fn tree_section(text: &str) -> &str {
    match text.find("critical path (") {
        Some(index) => &text[index..],
        None => "",
    }
}

fn synthetic_critical_path() -> Json {
    let raw = r#"{
      "schema": "tekmerion.critical-path/1",
      "available": true,
      "reason": null,
      "target": "fixture-target",
      "root_id": "root",
      "blocking_dependency": null,
      "truncated": false,
      "nodes": [
        {"id":"root","label":"NODE_ROOT","state":"established","source":"meta","parent":null,"blocking":false},
        {"id":"a","label":"NODE_ALPHA","state":"established","source":"s","parent":"root","blocking":false},
        {"id":"a1","label":"NODE_ALPHA_ONE","state":"established","source":"s","parent":"a","blocking":false},
        {"id":"a2","label":"NODE_ALPHA_TWO","state":"pending","source":"s","parent":"a","blocking":false},
        {"id":"e","label":"NODE_ECHO","state":"established","source":"s","parent":"root","blocking":false},
        {"id":"e1","label":"NODE_ECHO_ONE","state":"established","source":"s","parent":"e","blocking":false},
        {"id":"e2","label":"NODE_ECHO_TWO","state":"established","source":"s","parent":"e","blocking":false},
        {"id":"b","label":"NODE_BRAVO","state":"active","source":"s","parent":"root","blocking":false},
        {"id":"b1","label":"NODE_BRAVO_ONE","state":"active","source":"s","parent":"b","blocking":false},
        {"id":"c","label":"NODE_CHARLIE","state":"pending","source":"s","parent":"root","blocking":true},
        {"id":"d","label":"NODE_DELTA","state":"error","source":"s","parent":"root","blocking":false}
      ]
    }"#;
    json::parse(raw.as_bytes()).expect("synthetic critical-path doc")
}

fn opts() -> TreeRenderOptions {
    TreeRenderOptions::new(false).with_width(240)
}

#[test]
fn t11_130_15_tree_collapse_expand_honesty_theme_and_bounds() {
    let doc = synthetic_critical_path();

    // Expanded default: every node visible, bounded, no ANSI by default.
    let expanded = render_critical_path_tree_with(&doc, &opts());
    for label in [
        "NODE_ROOT",
        "NODE_ALPHA",
        "NODE_ALPHA_ONE",
        "NODE_ALPHA_TWO",
        "NODE_ECHO",
        "NODE_ECHO_ONE",
        "NODE_ECHO_TWO",
        "NODE_BRAVO",
        "NODE_BRAVO_ONE",
        "NODE_CHARLIE",
        "NODE_DELTA",
    ] {
        assert!(
            expanded.contains(label),
            "expanded tree missing {label}:\n{expanded}"
        );
    }
    assert!(expanded.contains("[BLOCKING pending] NODE_CHARLIE"));
    assert!(expanded.contains("blocking dependency: none"));
    assert!(!expanded.contains("[collapsed]"));
    assert!(!expanded.contains('\u{1b}'));

    // Compact: established-only subtrees collapse with exact hidden counts;
    // pending, active, blocking and error nodes stay visible.
    let compact_doc = opts().with_view(TreeView::Compact);
    let compact = render_critical_path_tree_with(&doc, &compact_doc);
    assert!(compact.contains("NODE_ALPHA"), "{compact}");
    assert!(compact.contains("NODE_ALPHA_TWO"), "{compact}");
    assert!(!compact.contains("NODE_ALPHA_ONE"), "{compact}");
    assert!(compact.contains("NODE_BRAVO"), "{compact}");
    assert!(compact.contains("NODE_CHARLIE"), "{compact}");
    assert!(compact.contains("NODE_DELTA"), "{compact}");
    assert!(!compact.contains("NODE_ECHO"), "{compact}");
    assert!(!compact.contains("NODE_ECHO_ONE"), "{compact}");
    assert!(!compact.contains("NODE_ECHO_TWO"), "{compact}");
    assert!(
        compact.contains(
            "[collapsed] 3 hidden node(s) (established=3 pending=0 active=0 other=0 blocking=0) [collapsed by --tree compact]"
        ),
        "{compact}"
    );
    assert!(
        compact.contains(
            "[collapsed] 1 hidden node(s) (established=1 pending=0 active=0 other=0 blocking=0) [collapsed by --tree compact]"
        ),
        "{compact}"
    );

    // Collapsed: non-salient subtrees collapse; active/blocking/error stay
    // visible and adjacent hidden summaries merge with exact counts.
    let collapsed_doc = opts().with_view(TreeView::Collapsed);
    let collapsed = render_critical_path_tree_with(&doc, &collapsed_doc);
    assert!(!collapsed.contains("NODE_ALPHA"), "{collapsed}");
    assert!(!collapsed.contains("NODE_ALPHA_ONE"), "{collapsed}");
    assert!(!collapsed.contains("NODE_ALPHA_TWO"), "{collapsed}");
    assert!(!collapsed.contains("NODE_ECHO"), "{collapsed}");
    assert!(collapsed.contains("NODE_BRAVO"), "{collapsed}");
    assert!(collapsed.contains("NODE_BRAVO_ONE"), "{collapsed}");
    assert!(
        collapsed.contains("[BLOCKING pending] NODE_CHARLIE"),
        "{collapsed}"
    );
    assert!(collapsed.contains("NODE_DELTA"), "{collapsed}");
    assert!(
        collapsed.contains(
            "[collapsed] 6 hidden node(s) (established=5 pending=1 active=0 other=0 blocking=0) [collapsed by --tree collapsed]"
        ),
        "{collapsed}"
    );

    // Explicit depth limit: nodes past depth 1 are summarized with exact counts
    // and salient hidden nodes are named rather than silently dropped.
    let depth_doc = opts().with_max_depth(1);
    let depth = render_critical_path_tree_with(&doc, &depth_doc);
    assert!(depth.contains("NODE_ALPHA "), "{depth}");
    assert!(depth.contains("NODE_ECHO "), "{depth}");
    assert!(depth.contains("NODE_BRAVO "), "{depth}");
    assert!(!depth.contains("NODE_ALPHA_ONE"), "{depth}");
    assert!(!depth.contains("NODE_ALPHA_TWO"), "{depth}");
    assert!(!depth.contains("NODE_ECHO_ONE"), "{depth}");
    assert!(!depth.contains("NODE_BRAVO_ONE"), "{depth}");
    assert!(
        depth.contains(
            "[collapsed] 2 hidden node(s) (established=1 pending=1 active=0 other=0 blocking=0) [beyond --tree-depth 1]"
        ),
        "{depth}"
    );
    assert!(
        depth.contains(
            "[collapsed] 1 hidden node(s) (established=0 pending=0 active=1 other=0 blocking=0) [beyond --tree-depth 1]; notable hidden: b1 [active]"
        ),
        "{depth}"
    );
    assert_eq!(TreeRenderOptions::new(false).with_max_depth(0).max_depth, 1);
    assert_eq!(
        TreeRenderOptions::new(false).with_max_depth(99).max_depth,
        MAX_TREE_DEPTH
    );

    // ASCII fallback and narrow width bound every line.
    let mut ascii_opts = opts();
    ascii_opts.ascii = true;
    let ascii = render_critical_path_tree_with(&doc, &ascii_opts);
    assert!(!ascii.contains('└') && !ascii.contains('├') && !ascii.contains('│'));
    assert!(ascii.contains("|- ") || ascii.contains("`- "), "{ascii}");
    let mut narrow_opts = opts().with_width(30);
    narrow_opts.ascii = true;
    let narrow = render_critical_path_tree_with(&doc, &narrow_opts);
    for line in narrow.lines() {
        assert!(
            line.chars().count() <= 30,
            "narrow tree line exceeded 30 chars ({}): {line}",
            line.chars().count()
        );
    }
    assert!(narrow.contains("..."), "{narrow}");

    // Themes style markers only; plain semantics are identical across themes,
    // monochrome suppresses styling, and color-off emits zero escapes.
    let plain = render_critical_path_tree_with(&doc, &opts().with_view(TreeView::Collapsed));
    let mono_color = render_critical_path_tree_with(
        &doc,
        &opts()
            .with_view(TreeView::Collapsed)
            .with_color(true)
            .with_theme(Theme::Monochrome),
    );
    assert!(!mono_color.contains('\u{1b}'));
    assert_eq!(strip_ansi(&mono_color), plain);

    let default_color = render_critical_path_tree_with(
        &doc,
        &opts()
            .with_view(TreeView::Collapsed)
            .with_color(true)
            .with_theme(Theme::Default),
    );
    assert!(default_color.contains("\u{1b}[32m"), "{default_color}");
    assert!(default_color.contains("\u{1b}[31m"), "{default_color}");
    assert_eq!(strip_ansi(&default_color), plain);

    let high_color = render_critical_path_tree_with(
        &doc,
        &opts()
            .with_view(TreeView::Collapsed)
            .with_color(true)
            .with_theme(Theme::HighContrast),
    );
    assert!(high_color.contains("\u{1b}[1;92m"), "{high_color}");
    assert!(high_color.contains("\u{1b}[1;91m"), "{high_color}");
    assert_eq!(strip_ansi(&high_color), plain);

    let high_no_color = render_critical_path_tree_with(
        &doc,
        &opts()
            .with_view(TreeView::Collapsed)
            .with_color(false)
            .with_theme(Theme::HighContrast),
    );
    assert!(!high_no_color.contains('\u{1b}'));
    assert_eq!(high_no_color, plain);

    // Node budget: bounded to MAX_CRITICAL_PATH_NODES and remaining nodes are
    // reported with exact hidden counts.
    let mut nodes = vec![
        r#"{"id":"root","label":"NODE_ROOT","state":"established","source":"meta","parent":null,"blocking":false}"#.to_string(),
    ];
    for index in 0..140 {
        nodes.push(format!(
            r#"{{"id":"n{index}","label":"LEAF_{index}","state":"established","source":"s","parent":"root","blocking":false}}"#
        ));
    }
    let big_raw = format!(
        r#"{{"schema":"tekmerion.critical-path/1","available":true,"target":"big","root_id":"root","blocking_dependency":null,"nodes":[{}]}}"#,
        nodes.join(",")
    );
    let big = json::parse(big_raw.as_bytes()).expect("big doc");
    let big_out = render_critical_path_tree_with(&big, &opts());
    let rendered_leaves = big_out
        .lines()
        .filter(|line| line.contains("LEAF_"))
        .count();
    assert_eq!(
        rendered_leaves,
        MAX_CRITICAL_PATH_NODES - 1,
        "bounded node budget"
    );
    assert!(big_out.contains("LEAF_126"), "{big_out}");
    assert!(!big_out.contains("LEAF_127"), "{big_out}");
    assert!(
        big_out.contains(
            "[collapsed] 13 hidden node(s) (established=13 pending=0 active=0 other=0 blocking=0) [node budget reached]"
        ),
        "{big_out}"
    );

    // Unavailable critical path degrades honestly without inventing a tree.
    let unavailable = json::parse(
        br#"{"schema":"tekmerion.critical-path/1","available":false,"reason":"no recorded dependency data"}"#,
    )
    .unwrap();
    let unavailable_out = render_critical_path_tree_with(&unavailable, &opts());
    assert!(unavailable_out.contains("unavailable: no recorded dependency data"));
}

#[test]
fn t11_130_15_cli_tree_theme_flags_semantics_and_error_paths() {
    let state = temp_dir("cli");
    let state_text = state.to_str().unwrap().to_string();
    let verify = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &state_text,
        "--recompute",
        "--json",
        "--quiet",
    ]);
    assert_eq!(verify.code, 0, "stderr: {}", verify.stderr);

    // JSON semantics are byte-identical across presentation-only tree/theme
    // flags; the verdict is unchanged.
    let base = run(&[
        "runs",
        "explain",
        "latest",
        "--critical-path",
        "--state-dir",
        &state_text,
        "--json",
    ]);
    assert_eq!(base.code, 0, "stderr: {}", base.stderr);
    let base_doc = parse_json(&base.stdout);
    assert_eq!(string_field(&base_doc, "verdict"), Some("verified"));
    assert_eq!(
        string_field(&base_doc, "schema"),
        Some("tekmerion.run-explain/1")
    );
    let combos: Vec<Vec<&str>> = vec![
        vec!["--tree", "compact", "--theme", "monochrome"],
        vec!["--tree", "collapsed", "--theme", "high-contrast"],
        vec!["--tree", "expanded", "--theme", "default"],
        vec!["--tree-depth", "1"],
        vec!["--tree-expand", "2", "--theme=high-contrast"],
        vec!["--tree=compact", "--theme=monochrome"],
    ];
    for combo in &combos {
        let mut args = vec![
            "runs",
            "explain",
            "latest",
            "--critical-path",
            "--state-dir",
            state_text.as_str(),
            "--json",
        ];
        args.extend(combo.iter().copied());
        let out = run(&args);
        assert_eq!(out.code, 0, "combo {combo:?} failed: {}", out.stderr);
        assert_eq!(
            out.stdout_bytes, base.stdout_bytes,
            "JSON output changed for presentation-only flags {combo:?}"
        );
    }

    // Human tree output: compact/collapsed state exact hidden counts; the
    // non-tree part of the explanation is unchanged.
    let wide = [("COLUMNS", "240")];
    let human_base = run_clean(
        &[
            "runs",
            "explain",
            "latest",
            "--critical-path",
            "--state-dir",
            &state_text,
            "--format",
            "human",
        ],
        &wide,
    );
    assert_eq!(human_base.code, 0, "stderr: {}", human_base.stderr);
    assert!(!has_escape(&human_base.stdout_bytes));
    let base_tree = tree_section(&human_base.stdout);
    assert!(base_tree.contains("[established]"), "{base_tree}");
    assert!(
        base_tree.contains('├') || base_tree.contains('└'),
        "{base_tree}"
    );
    assert_eq!(
        base_tree
            .lines()
            .filter(|line| line.contains("├── ") || line.contains("└── "))
            .count(),
        10,
        "{base_tree}"
    );

    let human_compact = run_clean(
        &[
            "runs",
            "explain",
            "latest",
            "--critical-path",
            "--tree",
            "compact",
            "--state-dir",
            &state_text,
            "--format",
            "human",
        ],
        &wide,
    );
    assert_eq!(human_compact.code, 0, "stderr: {}", human_compact.stderr);
    assert!(!has_escape(&human_compact.stdout_bytes));
    let compact_tree = tree_section(&human_compact.stdout);
    assert!(
        compact_tree.contains(
            "[collapsed] 10 hidden node(s) (established=10 pending=0 active=0 other=0 blocking=0) [collapsed by --tree compact]"
        ),
        "{compact_tree}"
    );
    assert!(!compact_tree.contains("checker stage"), "{compact_tree}");
    assert_eq!(
        compact_tree.matches("(source:").count(),
        1,
        "{compact_tree}"
    );
    assert_eq!(
        human_compact.stdout.split("critical path (").next(),
        human_base.stdout.split("critical path (").next(),
        "tree presentation must not change non-tree semantics"
    );

    let human_collapsed = run_clean(
        &[
            "runs",
            "explain",
            "latest",
            "--critical-path",
            "--tree",
            "collapsed",
            "--state-dir",
            &state_text,
            "--format",
            "human",
        ],
        &wide,
    );
    assert_eq!(
        human_collapsed.code, 0,
        "stderr: {}",
        human_collapsed.stderr
    );
    let collapsed_tree = tree_section(&human_collapsed.stdout);
    assert!(
        collapsed_tree.contains(
            "[collapsed] 10 hidden node(s) (established=10 pending=0 active=0 other=0 blocking=0) [collapsed by --tree collapsed]"
        ),
        "{collapsed_tree}"
    );

    // Non-TTY/NO_COLOR: zero escape bytes for every theme, even with
    // --color always.
    for theme in ["default", "monochrome", "high-contrast"] {
        for extra_env in [vec![], vec![("NO_COLOR", "1")]] {
            let mut env = extra_env.clone();
            env.push(("COLUMNS", "240"));
            let out = run_clean(
                &[
                    "verify",
                    "tests/fixtures/native/add_comm_8.cert",
                    "--state-dir",
                    &state_text,
                    "--recompute",
                    "--presentation",
                    "detailed",
                    "--format",
                    "human",
                    "--color",
                    "always",
                    "--theme",
                    theme,
                    "--quiet",
                ],
                &env,
            );
            assert_eq!(out.code, 0, "theme {theme} failed: {}", out.stderr);
            assert!(
                !has_escape(&out.stdout_bytes) && !has_escape(&out.stderr_bytes),
                "non-TTY theme {theme} env {extra_env:?} leaked escape bytes"
            );
            assert!(out.stdout.contains("verdict: verified"));
            let tree_out = run_clean(
                &[
                    "runs",
                    "explain",
                    "latest",
                    "--critical-path",
                    "--tree",
                    "collapsed",
                    "--state-dir",
                    &state_text,
                    "--format",
                    "human",
                    "--color",
                    "always",
                    "--theme",
                    theme,
                ],
                &env,
            );
            assert_eq!(tree_out.code, 0, "tree theme {theme} failed");
            assert!(
                !has_escape(&tree_out.stdout_bytes) && !has_escape(&tree_out.stderr_bytes),
                "non-TTY tree theme {theme} env {extra_env:?} leaked escape bytes"
            );
            assert!(tree_out.stdout.contains("[collapsed] 10 hidden node(s)"));
        }
    }

    // Invalid values fail closed with structured invalid-input errors.
    let invalid_cases: Vec<Vec<&str>> = vec![
        vec!["--tree", "bogus"],
        vec!["--tree-depth", "0"],
        vec!["--tree-depth", "9"],
        vec!["--tree-expand", "x"],
        vec!["--theme", "bogus"],
        vec!["--theme", "default", "--theme", "monochrome"],
    ];
    for case in &invalid_cases {
        let mut args: Vec<&str> = case.clone();
        args.extend([
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &state_text,
            "--format",
            "json",
        ]);
        let out = run(&args);
        assert_eq!(out.code, 2, "case {case:?}: {}", out.stderr);
        let err = parse_json(&out.stdout);
        assert_eq!(
            string_field(&err, "code"),
            Some("invalid-input"),
            "case {case:?}: {}",
            out.stdout
        );
    }

    // Unknown TEKMERION_THEME fails closed; an explicit --theme overrides both
    // = the env value and an invalid env value (flag > env > default).
    let env_bad = run_clean(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &state_text,
            "--format",
            "json",
        ],
        &[("TEKMERION_THEME", "bogus")],
    );
    assert_eq!(env_bad.code, 2, "stderr: {}", env_bad.stderr);
    let env_bad_doc = parse_json(&env_bad.stdout);
    assert_eq!(
        string_field(&env_bad_doc, "code"),
        Some("invalid-input"),
        "{}",
        env_bad.stdout
    );
    assert!(string_field(&env_bad_doc, "message")
        .is_some_and(|message| message.contains("TEKMERION_THEME")));
    let env_overridden = run_clean(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &state_text,
            "--theme",
            "default",
            "--json",
            "--quiet",
        ],
        &[("TEKMERION_THEME", "bogus")],
    );
    assert_eq!(
        env_overridden.code, 0,
        "flag must override invalid env theme: {}",
        env_overridden.stderr
    );

    // Blocking evidence stays visible under collapse on a real failure run.
    let bad_state = temp_dir("cli-bad");
    let bad_cert = temp_dir("cli-bad-cert").join("truncated.cert");
    fs::write(&bad_cert, b"tekmerion-native-cert v1\ntheorem 0\n").unwrap();
    let bad_verify = run(&[
        "verify",
        bad_cert.to_str().unwrap(),
        "--state-dir",
        bad_state.to_str().unwrap(),
        "--json",
        "--quiet",
    ]);
    assert_eq!(bad_verify.code, 6, "stderr: {}", bad_verify.stderr);
    let bad_human = run_clean(
        &[
            "runs",
            "explain",
            "latest",
            "--critical-path",
            "--tree",
            "collapsed",
            "--state-dir",
            bad_state.to_str().unwrap(),
            "--format",
            "human",
        ],
        &wide,
    );
    assert_eq!(bad_human.code, 0, "stderr: {}", bad_human.stderr);
    let bad_tree = tree_section(&bad_human.stdout);
    assert!(bad_tree.contains("[BLOCKING"), "{bad_tree}");
    assert!(bad_tree.contains("checker stage parse"), "{bad_tree}");
    assert!(
        bad_tree.contains("blocking dependency: stage:parse"),
        "{bad_tree}"
    );

    // Documentation surfaces stay in sync.
    let help = run(&["help"]);
    assert_eq!(help.code, 0);
    assert!(help
        .stdout
        .contains("--theme default|monochrome|high-contrast"));
    assert!(help.stdout.contains("--tree expanded|compact|collapsed"));
    assert!(help.stdout.contains("--tree-depth <1..8>"));
    let capabilities = run(&["capabilities", "--format", "json"]);
    assert_eq!(capabilities.code, 0, "stderr: {}", capabilities.stderr);
    for needle in ["--theme", "--tree", "--tree-depth", "--tree-expand"] {
        assert!(
            capabilities.stdout.contains(needle),
            "capabilities missing {needle}"
        );
    }
    let bash = run(&["completion", "bash"]);
    assert_eq!(bash.code, 0);
    assert!(bash.stdout.contains("--theme)"));
    assert!(bash.stdout.contains("--tree)"));

    // Broken-pipe safety on the new presentation flags: exit and verdict
    // survive a closed stdout without panicking.
    let mut fds = [0i32; 2];
    // SAFETY: pipe(2) fills a two-element array; both fds are consumed/closed.
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
    // SAFETY: closing the read end makes the child's stdout writes fail EPIPE.
    unsafe {
        libc::close(fds[0]);
    }
    let write_fd = fds[1];
    let child = Command::new(bin())
        .current_dir(repo_root())
        .args([
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &state_text,
            "--recompute",
            "--presentation",
            "detailed",
            "--format",
            "human",
            "--theme",
            "high-contrast",
            "--color",
            "always",
            "--quiet",
        ])
        .stdout(Stdio::from(unsafe { File::from_raw_fd(write_fd) }))
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn closed-pipe child");
    let output = child.wait_with_output().expect("wait closed-pipe child");
    assert_eq!(
        output.status.code(),
        Some(0),
        "broken pipe must not change verdict; stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!String::from_utf8_lossy(&output.stderr).contains("panicked at"));

    let _ = fs::remove_dir_all(&state);
    let _ = fs::remove_dir_all(&bad_state);
    let _ = fs::remove_dir_all(bad_cert.parent().unwrap());
}

// ---------------------------------------------------------------------------
// PTY harness (libc only; copied pattern from the existing cli_quality tests)
// ---------------------------------------------------------------------------

struct PtySession {
    master: File,
    child: Child,
    pid: i32,
}

struct PtyRun {
    code: Option<i32>,
    output: Vec<u8>,
    timed_out: bool,
}

fn spawn_pty(args: &[&str], env: &[(&str, &str)], columns: u16) -> Result<PtySession, String> {
    // SAFETY: posix_openpt returns a fresh master fd or -1.
    let master_fd = unsafe { libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC) };
    if master_fd < 0 {
        return Err("posix_openpt failed".to_string());
    }
    // SAFETY: valid master fd; grantpt/unlockpt return 0 on success.
    if unsafe { libc::grantpt(master_fd) } != 0 || unsafe { libc::unlockpt(master_fd) } != 0 {
        unsafe { libc::close(master_fd) };
        return Err("grantpt/unlockpt failed".to_string());
    }
    let slave_path = unsafe {
        let ptr = libc::ptsname(master_fd);
        if ptr.is_null() {
            libc::close(master_fd);
            return Err("ptsname failed".to_string());
        }
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    };
    let master = unsafe { File::from_raw_fd(master_fd) };
    // SAFETY: fcntl on a valid fd.
    unsafe {
        let flags = libc::fcntl(master_fd, libc::F_GETFD);
        if flags >= 0 {
            libc::fcntl(master_fd, libc::F_SETFD, flags | libc::FD_CLOEXEC);
        }
    }
    let slave = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&slave_path)
        .map_err(|error| format!("open {}: {error}", slave_path))?;
    let slave_raw = slave.into_raw_fd();
    let winsize = libc::winsize {
        ws_row: 24,
        ws_col: columns.max(1),
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: TIOCSWINSZ fills the kernel window size struct.
    unsafe {
        libc::ioctl(slave_raw, libc::TIOCSWINSZ, &winsize);
    }
    let stdin = unsafe { File::from_raw_fd(libc::dup(slave_raw)) };
    let stdout = unsafe { File::from_raw_fd(libc::dup(slave_raw)) };
    let stderr = unsafe { File::from_raw_fd(libc::dup(slave_raw)) };
    unsafe { libc::close(slave_raw) };
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(args);
    command
        .stdin(Stdio::from(stdin))
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    for key in [
        "CI",
        "GITHUB_ACTIONS",
        "GITLAB_CI",
        "BUILDKITE",
        "TEAMCITY_VERSION",
        "NO_COLOR",
        "TEKMERION_ASCII",
        "TEKMERION_REDUCED_MOTION",
        "TEKMERION_THEME",
        "TEKMERION_CONFIG",
        "TEKMERION_PROFILE",
        "TEKMERION_STATE_DIR",
        "COLUMNS",
    ] {
        command.env_remove(key);
    }
    command.env("TERM", "xterm-256color");
    for (key, value) in env {
        command.env(key, value);
    }
    let child = command
        .spawn()
        .map_err(|error| format!("spawn pty child: {error}"))?;
    let pid = child.id() as i32;
    drop(command);
    // SAFETY: fcntl on valid master fd.
    unsafe {
        let flags = libc::fcntl(master_fd, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(master_fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
    Ok(PtySession { master, child, pid })
}

fn poll_pty_output(
    session: &mut PtySession,
    buf: &mut Vec<u8>,
    deadline: Instant,
) -> Option<Option<i32>> {
    let master_fd = session.master.as_raw_fd();
    let mut read_buf = [0u8; 4096];
    loop {
        let mut poll_fd = libc::pollfd {
            fd: master_fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: poll with one valid pollfd.
        let rc = unsafe { libc::poll(&mut poll_fd, 1, 20) };
        if rc > 0 && (poll_fd.revents & libc::POLLIN) != 0 {
            // SAFETY: read into a fixed stack buffer from a valid fd.
            let count = unsafe {
                libc::read(
                    master_fd,
                    read_buf.as_mut_ptr() as *mut libc::c_void,
                    read_buf.len(),
                )
            };
            if count > 0 {
                buf.extend_from_slice(&read_buf[..count as usize]);
            }
        }
        match session.child.try_wait().ok().flatten() {
            Some(status) => {
                loop {
                    // SAFETY: read remaining bytes from the valid master fd.
                    let count = unsafe {
                        libc::read(
                            master_fd,
                            read_buf.as_mut_ptr() as *mut libc::c_void,
                            read_buf.len(),
                        )
                    };
                    if count > 0 {
                        buf.extend_from_slice(&read_buf[..count as usize]);
                    } else {
                        break;
                    }
                }
                return Some(status.code());
            }
            None => {}
        }
        if Instant::now() >= deadline {
            return None;
        }
    }
}

fn collect_pty(session: &mut PtySession, timeout_ms: u64) -> PtyRun {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut output = Vec::new();
    match poll_pty_output(session, &mut output, deadline) {
        Some(code) => PtyRun {
            code,
            output,
            timed_out: false,
        },
        None => {
            // SAFETY: pid is our own child.
            unsafe {
                libc::kill(session.pid, libc::SIGKILL);
            }
            let _ = session.child.wait();
            PtyRun {
                code: None,
                output,
                timed_out: true,
            }
        }
    }
}

fn pty_run(args: &[&str], env: &[(&str, &str)], columns: u16, timeout_ms: u64) -> PtyRun {
    let mut session = spawn_pty(args, env, columns).expect("spawn pty");
    collect_pty(&mut session, timeout_ms)
}

fn wait_for_run_dir(state: &Path) {
    let runs_dir = state.join("runs");
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        if fs::read_dir(&runs_dir)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false)
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn set_pty_winsize(master: &File, columns: u16) {
    let winsize = libc::winsize {
        ws_row: 24,
        ws_col: columns.max(1),
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: TIOCSWINSZ on a valid master fd updates the pty window size.
    unsafe {
        libc::ioctl(master.as_raw_fd(), libc::TIOCSWINSZ, &winsize);
    }
}

#[test]
fn t11_130_15_pty_interactive_tree_themes_restoration_resize_and_signals() {
    // Prepare committed inputs and a state directory with a real verified run.
    let state = temp_dir("pty");
    let state_text = state.to_str().unwrap().to_string();
    let prep = run(&[
        "verify",
        "tests/fixtures/native/add_comm_8.cert",
        "--state-dir",
        &state_text,
        "--recompute",
        "--json",
        "--quiet",
    ]);
    assert_eq!(prep.code, 0, "stderr: {}", prep.stderr);

    // 1. Interactive TTY with high-contrast theme animates, styles with the
    // theme, restores the terminal line, and stays bounded.
    let run_hc = pty_run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &state_text,
            "--recompute",
            "--presentation",
            "interactive",
            "--format",
            "human",
            "--color",
            "always",
            "--theme",
            "high-contrast",
        ],
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "25")],
        140,
        5000,
    );
    assert!(!run_hc.timed_out, "high-contrast interactive PTY timed out");
    assert_eq!(
        run_hc.code,
        Some(0),
        "pty output: {}",
        String::from_utf8_lossy(&run_hc.output)
    );
    let hc_text = String::from_utf8_lossy(&run_hc.output).into_owned();
    assert!(
        hc_text.contains("\u{1b}[1;96m"),
        "expected high-contrast SGR: {hc_text}"
    );
    assert!(contains_braille(&hc_text));
    assert!(hc_text.contains("verdict: verified"));
    assert!(hc_text.contains("completion: verified"));
    assert!(hc_text.ends_with('\n'), "terminal line must be restored");
    assert!(!hc_text.contains("\u{1b}[?1049"), "no alternate screen UI");
    assert!(!hc_text.contains("panicked at"));
    assert!(
        run_hc.output.len() < 1_048_576,
        "bounded refresh output, got {} bytes",
        run_hc.output.len()
    );

    // 2. Monochrome on a real TTY with --color always emits no styling SGR and
    // leaves the verdict unchanged.
    let run_mono = pty_run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &state_text,
            "--recompute",
            "--presentation",
            "detailed",
            "--format",
            "human",
            "--color",
            "always",
            "--theme",
            "monochrome",
        ],
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "20")],
        140,
        5000,
    );
    assert!(!run_mono.timed_out);
    assert_eq!(
        run_mono.code,
        Some(0),
        "pty output: {}",
        String::from_utf8_lossy(&run_mono.output)
    );
    let mono_text = String::from_utf8_lossy(&run_mono.output).into_owned();
    assert!(
        !has_escape(&run_mono.output),
        "monochrome TTY output must not emit ANSI escapes: {mono_text}"
    );
    assert!(mono_text.contains("verdict: verified"));
    assert!(mono_text.ends_with('\n'));

    // 3. Env monochrome also suppresses color on a TTY.
    let run_env_mono = pty_run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &state_text,
            "--recompute",
            "--presentation",
            "detailed",
            "--format",
            "human",
            "--color",
            "always",
        ],
        &[
            ("TEKMERION_TEST_PHASE_DELAY_MS", "20"),
            ("TEKMERION_THEME", "monochrome"),
        ],
        140,
        5000,
    );
    assert!(!run_env_mono.timed_out);
    assert_eq!(run_env_mono.code, Some(0));
    assert!(
        !has_escape(&run_env_mono.output),
        "TEKMERION_THEME=monochrome leaked escapes"
    );

    // 4. NO_COLOR on a TTY suppresses every theme's escapes.
    let run_no_color = pty_run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &state_text,
            "--recompute",
            "--presentation",
            "detailed",
            "--format",
            "human",
            "--color",
            "always",
            "--theme",
            "high-contrast",
        ],
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "20"), ("NO_COLOR", "1")],
        140,
        5000,
    );
    assert!(!run_no_color.timed_out);
    assert_eq!(run_no_color.code, Some(0));
    assert!(
        !has_escape(&run_no_color.output),
        "NO_COLOR TTY output leaked escapes"
    );

    // 5. PTY runs explain with collapsible tree + high-contrast theme, and env
    // vs flag theme precedence (explicit --theme wins over TEKMERION_THEME).
    let explain_base = vec![
        "runs",
        "explain",
        "latest",
        "--critical-path",
        "--tree",
        "collapsed",
        "--state-dir",
        &state_text,
        "--format",
        "human",
        "--color",
        "always",
    ];
    let run_tree_hc = pty_run(
        &explain_base,
        &[("TEKMERION_THEME", "high-contrast")],
        180,
        5000,
    );
    assert!(!run_tree_hc.timed_out);
    assert_eq!(
        run_tree_hc.code,
        Some(0),
        "pty output: {}",
        String::from_utf8_lossy(&run_tree_hc.output)
    );
    let tree_hc_text = String::from_utf8_lossy(&run_tree_hc.output).into_owned();
    assert!(tree_hc_text.contains("\u{1b}[1;92m"), "{tree_hc_text}");
    assert!(
        strip_ansi(&tree_hc_text).contains("[collapsed] 10 hidden node(s)"),
        "{tree_hc_text}"
    );
    assert!(tree_hc_text.ends_with('\n'));
    assert!(!tree_hc_text.contains("panicked at"));

    let mut flag_override = explain_base.clone();
    flag_override.extend(["--theme", "default"]);
    let run_flag = pty_run(
        &flag_override,
        &[("TEKMERION_THEME", "high-contrast")],
        180,
        5000,
    );
    assert!(!run_flag.timed_out);
    assert_eq!(run_flag.code, Some(0));
    let flag_text = String::from_utf8_lossy(&run_flag.output).into_owned();
    assert!(flag_text.contains("\u{1b}[32m"), "{flag_text}");
    assert!(!flag_text.contains("\u{1b}[1;92m"), "{flag_text}");

    let mut override_invalid_env = explain_base.clone();
    override_invalid_env.extend(["--theme", "default"]);
    let run_override_invalid = pty_run(
        &override_invalid_env,
        &[("TEKMERION_THEME", "bogus")],
        180,
        5000,
    );
    assert!(!run_override_invalid.timed_out);
    assert_eq!(
        run_override_invalid.code,
        Some(0),
        "flag must override invalid env: {}",
        String::from_utf8_lossy(&run_override_invalid.output)
    );
    let override_invalid_text = String::from_utf8_lossy(&run_override_invalid.output).into_owned();
    assert!(override_invalid_text.contains("\u{1b}[32m"));

    let mut mono_tree = explain_base.clone();
    mono_tree.extend(["--theme", "monochrome"]);
    let run_tree_mono = pty_run(&mono_tree, &[], 180, 5000);
    assert!(!run_tree_mono.timed_out);
    assert_eq!(run_tree_mono.code, Some(0));
    assert!(
        !has_escape(&run_tree_mono.output),
        "monochrome tree output must have zero ESC"
    );

    // 6. Narrow PTY + ASCII fallback: no panics, ASCII connectors/spinner,
    // terminal restored.
    let run_narrow_ascii = pty_run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &state_text,
            "--recompute",
            "--presentation",
            "interactive",
            "--format",
            "human",
            "--color",
            "always",
            "--theme",
            "high-contrast",
            "--ascii",
        ],
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "20")],
        30,
        5000,
    );
    assert!(!run_narrow_ascii.timed_out);
    assert_eq!(
        run_narrow_ascii.code,
        Some(0),
        "pty output: {}",
        String::from_utf8_lossy(&run_narrow_ascii.output)
    );
    let narrow_text = String::from_utf8_lossy(&run_narrow_ascii.output).into_owned();
    assert!(!contains_braille(&narrow_text));
    assert!(narrow_text.contains("..."));
    assert!(narrow_text.ends_with('\n'));
    assert!(!narrow_text.contains("panicked at"));

    let run_tree_ascii = pty_run(
        &[
            "runs",
            "explain",
            "latest",
            "--critical-path",
            "--tree",
            "collapsed",
            "--ascii",
            "--state-dir",
            &state_text,
            "--format",
            "human",
            "--color",
            "always",
        ],
        &[],
        60,
        5000,
    );
    assert!(!run_tree_ascii.timed_out);
    assert_eq!(run_tree_ascii.code, Some(0));
    let tree_ascii_text = String::from_utf8_lossy(&run_tree_ascii.output).into_owned();
    assert!(!tree_ascii_text.contains('└'));
    assert!(!tree_ascii_text.contains('├'));
    assert!(!tree_ascii_text.contains('│'));
    assert!(tree_ascii_text.contains("[collapsed]"));
    assert!(tree_ascii_text.ends_with('\n'));

    // 7. Resize during an interactive run: no panic, terminal restored.
    let resize_state = temp_dir("pty-resize");
    let resize_state_text = resize_state.to_str().unwrap().to_string();
    let mut session = spawn_pty(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &resize_state_text,
            "--recompute",
            "--presentation",
            "interactive",
            "--format",
            "human",
            "--color",
            "always",
            "--theme",
            "high-contrast",
        ],
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "100")],
        120,
    )
    .expect("spawn resize PTY");
    wait_for_run_dir(&resize_state);
    std::thread::sleep(Duration::from_millis(80));
    set_pty_winsize(&session.master, 40);
    std::thread::sleep(Duration::from_millis(60));
    set_pty_winsize(&session.master, 160);
    let resized = collect_pty(&mut session, 5000);
    assert!(!resized.timed_out, "resize PTY timed out");
    assert_eq!(
        resized.code,
        Some(0),
        "pty output: {}",
        String::from_utf8_lossy(&resized.output)
    );
    let resized_text = String::from_utf8_lossy(&resized.output).into_owned();
    assert!(resized_text.contains("verdict: verified"));
    assert!(resized_text.ends_with('\n'));
    assert!(!resized_text.contains("panicked at"));
    assert!(!resized_text.contains("\u{1b}[?1049"));
    let _ = fs::remove_dir_all(&resize_state);

    // 8. SIGINT and SIGTERM restore the terminal line, report interrupted and
    // leave no orphan process.
    for (name, signal) in [("SIGINT", libc::SIGINT), ("SIGTERM", libc::SIGTERM)] {
        let sig_state = temp_dir(&format!("pty-{}", name.to_ascii_lowercase()));
        let sig_state_text = sig_state.to_str().unwrap().to_string();
        let mut session = spawn_pty(
            &[
                "verify",
                "tests/fixtures/native/add_comm_8.cert",
                "--state-dir",
                &sig_state_text,
                "--recompute",
                "--presentation",
                "interactive",
                "--format",
                "human",
                "--theme",
                "high-contrast",
            ],
            &[("TEKMERION_TEST_PHASE_DELAY_MS", "150")],
            120,
        )
        .expect("spawn signal PTY");
        wait_for_run_dir(&sig_state);
        std::thread::sleep(Duration::from_millis(60));
        // SAFETY: sending a signal to our own child process.
        unsafe {
            libc::kill(session.pid, signal);
        }
        let pid = session.pid;
        let run_sig = collect_pty(&mut session, 5000);
        assert!(!run_sig.timed_out, "{name} PTY did not exit");
        assert_eq!(
            run_sig.code,
            Some(7),
            "{name} pty output: {}",
            String::from_utf8_lossy(&run_sig.output)
        );
        let sig_text = String::from_utf8_lossy(&run_sig.output).into_owned();
        assert!(sig_text.contains("interrupted"), "{name}: {sig_text}");
        assert!(
            sig_text.ends_with('\n'),
            "{name} terminal line not restored"
        );
        assert!(!sig_text.contains("panicked at"));
        assert!(!sig_text.contains("\u{1b}[?1049"));
        assert!(
            !Path::new("/proc").join(pid.to_string()).exists(),
            "{name} left orphan pid {pid}"
        );
        let _ = fs::remove_dir_all(&sig_state);
    }

    // 9. Error outcome and invalid-input paths on a PTY still produce bounded,
    // restored output with no panic and no alternate screen.
    let bad_state = temp_dir("pty-bad");
    let bad_cert = temp_dir("pty-bad-cert").join("truncated.cert");
    fs::write(&bad_cert, b"tekmerion-native-cert v1\ntheorem 0\n").unwrap();
    let run_bad = pty_run(
        &[
            "verify",
            bad_cert.to_str().unwrap(),
            "--state-dir",
            bad_state.to_str().unwrap(),
            "--recompute",
            "--presentation",
            "interactive",
            "--format",
            "human",
        ],
        &[("TEKMERION_TEST_PHASE_DELAY_MS", "20")],
        120,
        5000,
    );
    assert!(!run_bad.timed_out);
    assert_eq!(
        run_bad.code,
        Some(6),
        "pty output: {}",
        String::from_utf8_lossy(&run_bad.output)
    );
    let bad_text = String::from_utf8_lossy(&run_bad.output).into_owned();
    assert!(bad_text.contains("inconclusive"), "{bad_text}");
    assert!(bad_text.ends_with('\n'));
    assert!(!bad_text.contains("panicked at"));
    assert!(!bad_text.contains("\u{1b}[?1049"));
    let _ = fs::remove_dir_all(&bad_state);
    let _ = fs::remove_dir_all(bad_cert.parent().unwrap());

    let run_invalid = pty_run(
        &[
            "verify",
            "tests/fixtures/native/add_comm_8.cert",
            "--state-dir",
            &state_text,
            "--tree",
            "bogus",
            "--format",
            "json",
        ],
        &[],
        120,
        5000,
    );
    assert!(!run_invalid.timed_out);
    assert_eq!(run_invalid.code, Some(2));
    let invalid_text = String::from_utf8_lossy(&run_invalid.output).into_owned();
    assert!(invalid_text.contains("unknown --tree"), "{invalid_text}");
    assert!(invalid_text.ends_with('\n'));
    assert!(!invalid_text.contains("panicked at"));
    assert!(!invalid_text.contains("\u{1b}[?1049"));

    let _ = fs::remove_dir_all(&state);
}
