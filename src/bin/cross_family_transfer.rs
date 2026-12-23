//! `cross_family_transfer` native measurement CLI (T11.118.20).
//!
//! **Not on the verdict path.** Generates the fresh machine-code fixture
//! population, writes/verifies the preregistration record, and runs the
//! matched-budget within-linear-carry-arithmetic transfer measurement (36
//! generated tasks in three related families; not cross-family transfer). No
//! Python is invoked and
//! no protected/sealed path is touched.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use tekmerion::tools::cross_family_transfer as cft;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::sha256;

struct CountingAlloc;

static CURRENT: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            let current =
                CURRENT.fetch_add(layout.size() as u64, Ordering::Relaxed) + layout.size() as u64;
            let mut peak = PEAK.load(Ordering::Relaxed);
            while current > peak {
                match PEAK.compare_exchange_weak(
                    peak,
                    current,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => break,
                    Err(observed) => peak = observed,
                }
            }
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
        CURRENT.fetch_sub(layout.size() as u64, Ordering::Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = System.realloc(ptr, layout, new_size);
        if !new_ptr.is_null() {
            let old = layout.size() as u64;
            let new = new_size as u64;
            if new >= old {
                let delta = new - old;
                let current = CURRENT.fetch_add(delta, Ordering::Relaxed) + delta;
                let mut peak = PEAK.load(Ordering::Relaxed);
                while current > peak {
                    match PEAK.compare_exchange_weak(
                        peak,
                        current,
                        Ordering::Relaxed,
                        Ordering::Relaxed,
                    ) {
                        Ok(_) => break,
                        Err(observed) => peak = observed,
                    }
                }
            } else {
                CURRENT.fetch_sub(old - new, Ordering::Relaxed);
            }
        }
        new_ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc_zeroed(layout);
        if !ptr.is_null() {
            let current =
                CURRENT.fetch_add(layout.size() as u64, Ordering::Relaxed) + layout.size() as u64;
            let mut peak = PEAK.load(Ordering::Relaxed);
            while current > peak {
                match PEAK.compare_exchange_weak(
                    peak,
                    current,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => break,
                    Err(observed) => peak = observed,
                }
            }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: CountingAlloc = CountingAlloc;

fn reset_peak() {
    PEAK.store(CURRENT.load(Ordering::Relaxed), Ordering::Relaxed);
}

fn peak_bytes() -> u64 {
    PEAK.load(Ordering::Relaxed)
}

fn repo_root() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn add_fields(mut value: Json, fields: Vec<(&str, Json)>) -> Json {
    if let Json::Obj(ref mut map) = value {
        for (key, field) in fields {
            map.insert(key.to_string(), field);
        }
    }
    value
}

fn usage() -> &'static str {
    "usage: cross_family_transfer <command>\n\
     commands:\n\
       --write-fixtures <dir> [--no-assemble]\n\
       --check-fixtures <dir>\n\
       --write-prereg <file> [--fixture-manifest <file>]\n\
       --check-prereg <file> [--fixture-manifest <file>]\n\
       --run [--prereg <file>] [--fixture-dir <dir>] [--out <file>]\n\
            [--emit-bin <file>] [--emit-x86-bin <file>]\n"
}

fn check_fixtures(dir: &Path) -> Result<(), String> {
    let manifest_path = dir.join("manifest.json");
    let bytes = fs::read(&manifest_path)
        .map_err(|error| format!("read {}: {error}", manifest_path.display()))?;
    let manifest =
        json::parse(&bytes).map_err(|error| format!("{}: {error}", manifest_path.display()))?;
    let fixtures = manifest
        .get_array("fixtures")
        .ok_or_else(|| "manifest missing fixtures".to_string())?;
    let mut checked = 0usize;
    for entry in fixtures {
        let sub = dir.join(entry.get_str("dir").unwrap_or(""));
        for (field, sha_field) in [
            ("source", "source_sha256"),
            ("query", "query_sha256"),
            ("object", "object_sha256"),
        ] {
            let name = entry.get_str(field).unwrap_or("");
            let path = sub.join(name);
            let data =
                fs::read(&path).map_err(|error| format!("read {}: {error}", path.display()))?;
            let digest = sha256::hex(&data);
            let expected = entry.get_str(sha_field).unwrap_or("");
            if digest != expected {
                return Err(format!(
                    "{}: sha256 {digest} differs from manifest {expected}",
                    path.display()
                ));
            }
            checked += 1;
        }
        let obj_bytes = fs::metadata(sub.join(entry.get_str("object").unwrap_or("")))
            .map(|m| m.len())
            .unwrap_or(0);
        if obj_bytes != entry.get_u64("object_bytes").unwrap_or(0) {
            return Err(format!(
                "{}: object bytes {obj_bytes} differ from manifest",
                entry.get_str("id").unwrap_or("")
            ));
        }
    }
    println!(
        "cross_family_transfer: fixtures OK count={} files_checked={} manifest_sha256={}",
        fixtures.len(),
        checked,
        sha256::hex(&bytes)
    );
    Ok(())
}

fn run_measurement(
    root: &Path,
    prereg: &Path,
    fixture_dir: &Path,
    emit_bin: &str,
    emit_x86_bin: &str,
    out: Option<&Path>,
) -> Result<Json, String> {
    let fixture_manifest = fixture_dir.join("manifest.json");
    cft::verify_preregistration(root, Some(&fixture_manifest), prereg)?;
    let witnesses = cft::evaluate_private_witnesses()?;
    let tasks = cft::fresh_population()?;
    let coverage = cft::population_coverage(&tasks);
    let population_digest = cft::fresh_population_digest(&tasks);

    let mut arms: Vec<Json> = Vec::new();
    for arm in cft::Arm::all() {
        reset_peak();
        let started = Instant::now();
        let summary = cft::evaluate_arm(&tasks, arm);
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        let peak = peak_bytes();
        arms.push(add_fields(
            summary.to_json(),
            vec![
                ("elapsed_ms", Json::Num(elapsed_ms)),
                ("peak_heap_bytes", Json::UInt(peak)),
            ],
        ));
    }

    let production = cft::evaluate_production_fixtures(root, fixture_dir, emit_bin, emit_x86_bin)?;

    let report = Json::object([
        ("schema", Json::Str(cft::MEASUREMENT_SCHEMA.to_string())),
        ("task", Json::Str(cft::TASK.to_string())),
        ("protocol_digest", Json::Str(cft::protocol_digest())),
        ("prereg_verified", Json::Bool(true)),
        ("prereg_path", Json::Str(prereg.to_string_lossy().into_owned())),
        (
            "private_witnesses",
            Json::object([
                ("digest", Json::Str(witnesses.digest.clone())),
                (
                    "summary",
                    cft::ArmSummary::to_json(&witnesses.arm),
                ),
            ]),
        ),
        (
            "fresh_population",
            Json::object([
                ("digest", Json::Str(population_digest)),
                ("coverage", coverage),
            ]),
        ),
        (
            "matched_budget",
            Json::object([
                ("max_atoms", Json::UInt(cft::MATCHED_MAX_ATOMS)),
                ("max_rows", Json::UInt(cft::MATCHED_MAX_ROWS)),
                (
                    "max_coefficient_bits",
                    Json::UInt(cft::MATCHED_MAX_COEFFICIENT_BITS),
                ),
                (
                    "max_eliminations",
                    Json::UInt(cft::MATCHED_MAX_ELIMINATIONS),
                ),
                ("max_fill_in", Json::UInt(cft::MATCHED_MAX_FILL_IN)),
            ]),
        ),
        ("arms", Json::Arr(arms)),
        ("production_entrypoint", production),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str("no HOL Light kernel run; plan-only routing is not a kernel verdict".to_string()),
                Json::Str(cft::KERNEL_BLOCKER.to_string()),
                Json::Str("production child RSS is sampled at 1 ms from /proc/<pid>/status VmHWM; a null sample means the child exited before the first sample".to_string()),
                Json::Str("no external OpenTimestamps anchor is applied; preregistration is the committed local record verified against live digests".to_string()),
                Json::Str("no protected/sealed target was probed or spent".to_string()),
            ]),
        ),
    ]);
    if let Some(path) = out {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("create {}: {error}", parent.display()))?;
        }
        fs::write(path, format!("{}\n", json::encode_pretty(&report, 2)))
            .map_err(|error| format!("write {}: {error}", path.display()))?;
        println!("cross_family_transfer: wrote {}", path.display());
    } else {
        println!("{}", json::encode(&report));
    }
    Ok(report)
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() {
        eprintln!("{}", usage());
        return ExitCode::from(2);
    }
    let root = repo_root();
    let mut i = 0usize;
    let mut command: Option<String> = None;
    let mut value: Option<String> = None;
    let mut fixture_manifest: Option<String> = None;
    let mut fixture_dir: Option<String> = None;
    let mut prereg: Option<String> = None;
    let mut out: Option<String> = None;
    let mut emit_bin: Option<String> = None;
    let mut emit_x86_bin: Option<String> = None;
    let mut no_assemble = false;
    while i < argv.len() {
        match argv[i].as_str() {
            "--write-fixtures" | "--check-fixtures" | "--write-prereg" | "--check-prereg"
            | "--run" => {
                command = Some(argv[i].clone());
                if matches!(
                    argv[i].as_str(),
                    "--write-fixtures" | "--check-fixtures" | "--write-prereg" | "--check-prereg"
                ) {
                    if i + 1 >= argv.len() {
                        eprintln!("{}: {} requires a value", usage(), argv[i]);
                        return ExitCode::from(2);
                    }
                    value = Some(argv[i + 1].clone());
                    i += 2;
                } else {
                    i += 1;
                }
            }
            "--fixture-manifest" | "--fixture-dir" | "--prereg" | "--out" | "--emit-bin"
            | "--emit-x86-bin" => {
                if i + 1 >= argv.len() {
                    eprintln!("{}: {} requires a value", usage(), argv[i]);
                    return ExitCode::from(2);
                }
                let v = argv[i + 1].clone();
                match argv[i].as_str() {
                    "--fixture-manifest" => fixture_manifest = Some(v),
                    "--fixture-dir" => fixture_dir = Some(v),
                    "--prereg" => prereg = Some(v),
                    "--out" => out = Some(v),
                    "--emit-bin" => emit_bin = Some(v),
                    "--emit-x86-bin" => emit_x86_bin = Some(v),
                    _ => {}
                }
                i += 2;
            }
            "--no-assemble" => {
                no_assemble = true;
                i += 1;
            }
            "-h" | "--help" => {
                print!("{}", usage());
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!(
                    "cross_family_transfer: unknown argument {other}\n{}",
                    usage()
                );
                return ExitCode::from(2);
            }
        }
    }
    let Some(command) = command else {
        eprintln!("{}", usage());
        return ExitCode::from(2);
    };
    let default_fixture_dir = root.join("tests/fixtures/t11_118_20");
    let default_prereg = root.join("research/receipts/t11_118_20_preregistration.json");
    let result = match command.as_str() {
        "--write-fixtures" => {
            let dir = PathBuf::from(value.unwrap_or_default());
            cft::generate_production_fixtures(&root, &dir, !no_assemble)
                .map(|_| ())
                .map_err(|error| error)
        }
        "--check-fixtures" => {
            let dir = PathBuf::from(value.unwrap_or_default());
            check_fixtures(&dir)
        }
        "--write-prereg" => {
            let path = PathBuf::from(value.unwrap_or_default());
            let manifest = fixture_manifest
                .map(PathBuf::from)
                .unwrap_or_else(|| default_fixture_dir.join("manifest.json"));
            cft::write_preregistration(&root, Some(&manifest), &path)
                .map(|doc| {
                    println!(
                        "cross_family_transfer: wrote preregistration {} protocol_digest={}",
                        path.display(),
                        doc.get("freeze")
                            .and_then(|f| f.get_str("protocol_digest"))
                            .unwrap_or("?")
                    );
                })
                .map_err(|error| error)
        }
        "--check-prereg" => {
            let path = PathBuf::from(value.unwrap_or_default());
            let manifest = fixture_manifest
                .map(PathBuf::from)
                .unwrap_or_else(|| default_fixture_dir.join("manifest.json"));
            cft::verify_preregistration(&root, Some(&manifest), &path)
                .map(|_| println!("cross_family_transfer: preregistration OK"))
        }
        "--run" => {
            let prereg_path = prereg
                .map(PathBuf::from)
                .unwrap_or_else(|| default_prereg.clone());
            let fdir = fixture_dir
                .map(PathBuf::from)
                .unwrap_or_else(|| default_fixture_dir.clone());
            let emit = emit_bin.unwrap_or_else(|| {
                root.join("target/debug/emit")
                    .to_string_lossy()
                    .into_owned()
            });
            let emit_x86 = emit_x86_bin.unwrap_or_else(|| {
                root.join("target/debug/emit_x86")
                    .to_string_lossy()
                    .into_owned()
            });
            let out_path = out.map(PathBuf::from);
            run_measurement(
                &root,
                &prereg_path,
                &fdir,
                &emit,
                &emit_x86,
                out_path.as_deref(),
            )
            .map(|_| ())
        }
        _ => Err("unreachable command".to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cross_family_transfer: refused: {error}");
            ExitCode::from(1)
        }
    }
}
