//! XCII.111 / T11.19.2 / T11.20.2 / T11.20.5 — independent verdict adjudicator.
//!
//! A thin command-line wrapper around [`tekmerion::tools::verdict::adjudicate_with_answer_digest`].
//! It exists so `tools/sealed_capture.sh` can make admission a *separate* step
//! from the kernel run: a zero kernel exit is not an admission, only a
//! `CheckedVerdict` is.
//!
//! The wrapper does **not** reimplement adjudication. It parses the arguments,
//! reads the transcript and the emitted answer bytes, builds the expected
//! binding, and calls the library. The structured `===VERDICT===` line is parsed
//! by the library itself (one parser, no drift). Acceptance requires the mask
//! `[1, 2, 3]`, `hyp = 0` and `frees = 0`, all of which the library already
//! enforces; the wrapper re-checks them so a future change in the library cannot
//! silently widen what this binary admits.
//!
//! # Residual trust boundary (T11.20.5)
//!
//! The verdict producer and the candidate share one OCaml process, and this
//! adjudicator validates a *reported* verdict, not an independently replayed
//! proof object. It is not independent logical authority. The kernel validates
//! the proof evidence and the dependency mask; the statement and the binary
//! identity are reported by the producer in the candidate's process. See
//! [`tekmerion::tools::verdict`] for the full classification.
//!
//! # Mandatory arguments (T11.20.2)
//!
//! `--exit-code` is **mandatory**: an omitted argument must not look like a zero
//! exit. `--answer-digest` is the digest recorded at the point the answer was
//! fed to the kernel; when present it is the acceptance identity and the answer
//! file must hash to it, so a file swapped after the kernel ran is refused.
//!
//! Usage:
//!
//! ```text
//! adjudicate --theorem <name> \
//!   --conclusion-sha256 <hex> --object-sha256 <hex> \
//!   --answer <file> --transcript <file> --exit-code <n> \
//!   [--answer-digest <hex>] [--source <task>]
//! ```
//!
//! Exit status: `0` on an admitted `CheckedVerdict`, `1` on a refusal, `2` on a
//! usage or I/O error. On success it prints the `CheckedVerdict`; on refusal it
//! prints the exact `Rejection`.

use std::fs;
use std::io::Read;
use std::process::ExitCode;

use tekmerion::tools::verdict::{
    adjudicate_with_answer_digest, ExpectedTheorem, FOUNDATIONAL_AXIOM_MASK,
};

const USAGE: &str = "\
usage: adjudicate --theorem <name> \\
       --conclusion-sha256 <hex> --object-sha256 <hex> \\
       --answer <file> --transcript <file> --exit-code <n> \\
       [--answer-digest <hex>] [--source <task>]

--exit-code is mandatory; an omitted exit code is a usage error, never a zero
exit. --answer-digest, when given, is the digest recorded when the answer was
fed to the kernel; the answer file must hash to it.

Exit 0 only when the transcript yields a CheckedVerdict with axiom_mask [1,2,3],
hyp = 0 and frees = 0. A zero kernel exit is not sufficient.";

struct Config {
    theorem: String,
    conclusion_sha256: String,
    object_sha256: String,
    answer: String,
    transcript: String,
    answer_digest: Option<String>,
    exit_code: i32,
    source: Option<String>,
}

fn parse(args: &[String]) -> Result<Config, String> {
    let mut theorem = None;
    let mut conclusion = None;
    let mut object = None;
    let mut answer = None;
    let mut transcript = None;
    let mut answer_digest = None;
    let mut exit_code = None;
    let mut source = None;
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        let mut take = |name: &str| -> Result<String, String> {
            index += 1;
            args.get(index)
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match flag {
            "-h" | "--help" => return Err("help".to_string()),
            "--theorem" => theorem = Some(take("--theorem")?),
            "--conclusion-sha256" => conclusion = Some(take("--conclusion-sha256")?),
            "--object-sha256" => object = Some(take("--object-sha256")?),
            "--answer" => answer = Some(take("--answer")?),
            "--transcript" => transcript = Some(take("--transcript")?),
            "--answer-digest" => answer_digest = Some(take("--answer-digest")?),
            "--source" => source = Some(take("--source")?),
            "--exit-code" => {
                let raw = take("--exit-code")?;
                exit_code = Some(
                    raw.parse()
                        .map_err(|_| format!("--exit-code {raw:?} is not an integer"))?,
                );
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
        index += 1;
    }
    let required = |value: Option<String>, name: &str| -> Result<String, String> {
        value.ok_or_else(|| format!("--{name} is required"))
    };
    // T11.20.2: `--exit-code` is mandatory.  An omitted argument must not look
    // like a zero kernel exit.
    let exit_code = exit_code.ok_or_else(|| "--exit-code is required".to_string())?;
    Ok(Config {
        theorem: required(theorem, "theorem")?,
        conclusion_sha256: required(conclusion, "conclusion-sha256")?,
        object_sha256: required(object, "object-sha256")?,
        answer: required(answer, "answer")?,
        transcript: required(transcript, "transcript")?,
        answer_digest,
        exit_code,
        source,
    })
}

fn read_bytes(path: &str) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("cannot read {path}: {error}"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let config = match parse(&args) {
        Ok(config) => config,
        Err(message) => {
            if message == "help" {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            eprintln!("adjudicate: {message}");
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    // A transcript of `-` reads stdin (convenient for pipelines).
    let transcript = if config.transcript == "-" {
        let mut buffer = String::new();
        if let Err(error) = std::io::stdin().read_to_string(&mut buffer) {
            eprintln!("adjudicate: cannot read stdin: {error}");
            return ExitCode::from(2);
        }
        buffer
    } else {
        match fs::read_to_string(&config.transcript) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("adjudicate: cannot read {}: {error}", config.transcript);
                return ExitCode::from(2);
            }
        }
    };
    let answer = match read_bytes(&config.answer) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("adjudicate: {error}");
            return ExitCode::from(2);
        }
    };

    let mut expected = ExpectedTheorem::new(
        config.theorem.clone(),
        config.conclusion_sha256.clone(),
        config.object_sha256.clone(),
    );
    if let Some(source) = &config.source {
        expected = expected.with_source(source.clone());
    }

    match adjudicate_with_answer_digest(
        Some(config.exit_code),
        config.exit_code == 0,
        &transcript,
        &expected,
        &answer,
        config.answer_digest.as_deref(),
    ) {
        Ok(verdict) => {
            // Defense in depth: the library already enforces these. If it ever
            // stops doing so, this binary must not widen acceptance.
            if verdict.axiom_mask() != FOUNDATIONAL_AXIOM_MASK
                || verdict.hypothesis_count() != 0
                || verdict.free_variable_count() != 0
            {
                eprintln!(
                    "Rejection: CheckedVerdict violated the admission gate \
                     (mask={:?}, hyp={}, frees={})",
                    verdict.axiom_mask(),
                    verdict.hypothesis_count(),
                    verdict.free_variable_count()
                );
                return ExitCode::from(1);
            }
            println!(
                "CheckedVerdict theorem={} conclusion_sha256={} answer_sha256={} \
                 object_sha256={} hyp={} frees={} mask={:?} source={}",
                verdict.theorem(),
                verdict.conclusion_sha256(),
                verdict.answer_sha256(),
                verdict.object_sha256(),
                verdict.hypothesis_count(),
                verdict.free_variable_count(),
                verdict.axiom_mask(),
                verdict.source().unwrap_or("-")
            );
            ExitCode::SUCCESS
        }
        Err(rejection) => {
            eprintln!("Rejection: {rejection:?}");
            ExitCode::from(1)
        }
    }
}
