//! Reusable command-line argument parser for Rust tools (T11.131.1).
//!
//! Supports boolean flags, value options (`--opt value` and `--opt=value`),
//! repeatable value options, positional arguments, `--` terminator, duplicate
//! refusal and typo suggestions. No external crates. **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionKind {
    Flag,
    Value,
    MultiValue,
    Positional,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionSpec {
    /// Long name without leading dashes, e.g. `format`.
    pub name: String,
    /// Optional short alias without dash, e.g. `f`.
    pub short: Option<char>,
    pub kind: OptionKind,
    pub required: bool,
    pub help: String,
}

impl OptionSpec {
    pub fn flag(name: &str, help: &str) -> Self {
        OptionSpec {
            name: name.to_string(),
            short: None,
            kind: OptionKind::Flag,
            required: false,
            help: help.to_string(),
        }
    }

    pub fn value(name: &str, help: &str) -> Self {
        OptionSpec {
            name: name.to_string(),
            short: None,
            kind: OptionKind::Value,
            required: false,
            help: help.to_string(),
        }
    }

    pub fn multi_value(name: &str, help: &str) -> Self {
        OptionSpec {
            name: name.to_string(),
            short: None,
            kind: OptionKind::MultiValue,
            required: false,
            help: help.to_string(),
        }
    }

    pub fn positional(name: &str, required: bool, help: &str) -> Self {
        OptionSpec {
            name: name.to_string(),
            short: None,
            kind: OptionKind::Positional,
            required,
            help: help.to_string(),
        }
    }

    pub fn with_short(mut self, short: char) -> Self {
        self.short = Some(short);
        self
    }

    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgErrorKind {
    UnknownOption,
    MissingValue,
    Duplicate,
    MissingRequired,
    UnexpectedPositional,
    TooManyPositionals,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArgError {
    pub kind: ArgErrorKind,
    pub message: String,
    pub suggestion: Option<String>,
}

impl ArgError {
    pub fn render(&self) -> String {
        match &self.suggestion {
            Some(suggestion) => format!("{} (did you mean `{suggestion}`?)", self.message),
            None => self.message.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedArgs {
    pub flags: BTreeSet<String>,
    pub values: BTreeMap<String, Vec<String>>,
    pub positionals: Vec<String>,
    pub help: bool,
}

impl ParsedArgs {
    pub fn flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.values
            .get(name)
            .and_then(|values| values.last())
            .map(String::as_str)
    }

    pub fn values(&self, name: &str) -> &[String] {
        self.values.get(name).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn positional(&self, index: usize) -> Option<&str> {
        self.positionals.get(index).map(String::as_str)
    }
}

#[derive(Debug, Clone)]
pub struct ArgParser {
    pub program: String,
    pub summary: String,
    specs: Vec<OptionSpec>,
}

impl ArgParser {
    pub fn new(program: &str, summary: &str) -> Self {
        ArgParser {
            program: program.to_string(),
            summary: summary.to_string(),
            specs: Vec::new(),
        }
    }

    pub fn with(mut self, spec: OptionSpec) -> Self {
        self.specs.push(spec);
        self
    }

    pub fn usage(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("usage: {}", self.program));
        if !self.summary.is_empty() {
            out.push_str(&format!(" — {}", self.summary));
        }
        out.push('\n');
        for spec in &self.specs {
            match spec.kind {
                OptionKind::Positional => {
                    let label = if spec.required {
                        format!("<{}>", spec.name)
                    } else {
                        format!("[{}]", spec.name)
                    };
                    out.push_str(&format!("  {label}: {}\n", spec.help));
                }
                OptionKind::Flag => {
                    let short = spec.short.map(|c| format!("-{c}, ")).unwrap_or_default();
                    out.push_str(&format!("  {short}--{}: {}\n", spec.name, spec.help));
                }
                OptionKind::Value | OptionKind::MultiValue => {
                    let short = spec.short.map(|c| format!("-{c}, ")).unwrap_or_default();
                    let repeat = if spec.kind == OptionKind::MultiValue {
                        "…"
                    } else {
                        ""
                    };
                    out.push_str(&format!(
                        "  {short}--{} <value>{repeat}: {}\n",
                        spec.name, spec.help
                    ));
                }
            }
        }
        out
    }

    pub fn parse<I, S>(&self, args: I) -> Result<ParsedArgs, ArgError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let args: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
        let mut parsed = ParsedArgs::default();
        let positional_specs: Vec<&OptionSpec> = self
            .specs
            .iter()
            .filter(|spec| spec.kind == OptionKind::Positional)
            .collect();
        let long_names: Vec<String> = self
            .specs
            .iter()
            .filter(|spec| spec.kind != OptionKind::Positional)
            .map(|spec| format!("--{}", spec.name))
            .collect();

        let mut i = 0usize;
        let mut options_ended = false;
        while i < args.len() {
            let token = &args[i];
            if !options_ended && token == "--" {
                options_ended = true;
                i += 1;
                continue;
            }
            if !options_ended && (token == "-h" || token == "--help") {
                parsed.help = true;
                i += 1;
                continue;
            }
            if !options_ended && token.starts_with("--") && token.len() > 2 {
                let body = &token[2..];
                let (name, inline_value) = match body.split_once('=') {
                    Some((name, value)) => (name, Some(value.to_string())),
                    None => (body, None),
                };
                let Some(spec) = self
                    .specs
                    .iter()
                    .find(|spec| spec.kind != OptionKind::Positional && spec.name == name)
                else {
                    let suggestion = closest(&format!("--{name}"), &long_names);
                    return Err(ArgError {
                        kind: ArgErrorKind::UnknownOption,
                        message: format!("unknown option `--{name}`"),
                        suggestion,
                    });
                };
                match spec.kind {
                    OptionKind::Flag => {
                        if inline_value.is_some() {
                            return Err(ArgError {
                                kind: ArgErrorKind::UnexpectedPositional,
                                message: format!("flag `--{name}` does not take a value"),
                                suggestion: None,
                            });
                        }
                        if !parsed.flags.insert(spec.name.clone()) && spec.required {
                            return Err(ArgError {
                                kind: ArgErrorKind::Duplicate,
                                message: format!("flag `--{name}` given more than once"),
                                suggestion: None,
                            });
                        }
                    }
                    OptionKind::Value | OptionKind::MultiValue => {
                        let value = match inline_value {
                            Some(value) => value,
                            None => {
                                i += 1;
                                let Some(value) = args.get(i) else {
                                    return Err(ArgError {
                                        kind: ArgErrorKind::MissingValue,
                                        message: format!("option `--{name}` needs a value"),
                                        suggestion: None,
                                    });
                                };
                                value.clone()
                            }
                        };
                        let entry = parsed.values.entry(spec.name.clone()).or_default();
                        if spec.kind == OptionKind::Value && !entry.is_empty() {
                            return Err(ArgError {
                                kind: ArgErrorKind::Duplicate,
                                message: format!("option `--{name}` given more than once"),
                                suggestion: None,
                            });
                        }
                        entry.push(value);
                    }
                    OptionKind::Positional => unreachable!(),
                }
                i += 1;
                continue;
            }
            if !options_ended && token.starts_with('-') && token.len() == 2 {
                let short = token.chars().nth(1).unwrap();
                if short == 'h' {
                    parsed.help = true;
                    i += 1;
                    continue;
                }
                let Some(spec) = self
                    .specs
                    .iter()
                    .find(|spec| spec.kind != OptionKind::Positional && spec.short == Some(short))
                else {
                    let suggestion = closest(&format!("-{short}"), &long_names);
                    return Err(ArgError {
                        kind: ArgErrorKind::UnknownOption,
                        message: format!("unknown option `-{short}`"),
                        suggestion,
                    });
                };
                match spec.kind {
                    OptionKind::Flag => {
                        parsed.flags.insert(spec.name.clone());
                    }
                    OptionKind::Value | OptionKind::MultiValue => {
                        i += 1;
                        let Some(value) = args.get(i) else {
                            return Err(ArgError {
                                kind: ArgErrorKind::MissingValue,
                                message: format!("option `-{short}` needs a value"),
                                suggestion: None,
                            });
                        };
                        let entry = parsed.values.entry(spec.name.clone()).or_default();
                        if spec.kind == OptionKind::Value && !entry.is_empty() {
                            return Err(ArgError {
                                kind: ArgErrorKind::Duplicate,
                                message: format!("option `-{short}` given more than once"),
                                suggestion: None,
                            });
                        }
                        entry.push(value.clone());
                    }
                    OptionKind::Positional => unreachable!(),
                }
                i += 1;
                continue;
            }
            parsed.positionals.push(token.clone());
            i += 1;
        }

        if parsed.help {
            return Ok(parsed);
        }
        if parsed.positionals.len() > positional_specs.len() {
            return Err(ArgError {
                kind: ArgErrorKind::TooManyPositionals,
                message: format!(
                    "expected at most {} positional argument(s), got {}",
                    positional_specs.len(),
                    parsed.positionals.len()
                ),
                suggestion: None,
            });
        }
        for (index, spec) in positional_specs.iter().enumerate() {
            if spec.required && parsed.positionals.get(index).is_none() {
                return Err(ArgError {
                    kind: ArgErrorKind::MissingRequired,
                    message: format!("missing required positional argument <{}>", spec.name),
                    suggestion: None,
                });
            }
        }
        for spec in &self.specs {
            match spec.kind {
                OptionKind::Flag => {
                    if spec.required && !parsed.flags.contains(&spec.name) {
                        return Err(ArgError {
                            kind: ArgErrorKind::MissingRequired,
                            message: format!("missing required flag `--{}`", spec.name),
                            suggestion: None,
                        });
                    }
                }
                OptionKind::Value | OptionKind::MultiValue => {
                    if spec.required && !parsed.values.contains_key(&spec.name) {
                        return Err(ArgError {
                            kind: ArgErrorKind::MissingRequired,
                            message: format!("missing required option `--{}`", spec.name),
                            suggestion: None,
                        });
                    }
                }
                OptionKind::Positional => {}
            }
        }
        Ok(parsed)
    }
}

/// Levenshtein edit distance over Unicode scalar values.
pub fn levenshtein(left: &str, right: &str) -> usize {
    let a: Vec<char> = left.chars().collect();
    let b: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            current[j + 1] = (previous[j + 1] + 1)
                .min(current[j] + 1)
                .min(previous[j] + cost);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// Closest candidate within a small edit-distance budget. Ties break
/// lexicographically so suggestions are deterministic.
pub fn closest(target: &str, candidates: &[String]) -> Option<String> {
    let budget = if target.len() <= 2 { 1 } else { 2 };
    candidates
        .iter()
        .map(|candidate| (levenshtein(target, candidate), candidate.clone()))
        .filter(|(distance, _)| *distance <= budget)
        .min()
        .map(|(_, candidate)| candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parser() -> ArgParser {
        ArgParser::new("demo", "test parser")
            .with(OptionSpec::flag("verbose", "chatty").with_short('v'))
            .with(OptionSpec::value("format", "output format").with_short('f'))
            .with(OptionSpec::multi_value("include", "include path"))
            .with(OptionSpec::positional("input", true, "input file"))
    }

    #[test]
    fn parses_flags_values_equals_and_positionals() {
        let parsed = parser()
            .parse([
                "--verbose",
                "--format",
                "json",
                "--include=a",
                "--include",
                "b",
                "in.txt",
            ])
            .unwrap();
        assert!(parsed.flag("verbose"));
        assert_eq!(parsed.value("format"), Some("json"));
        assert_eq!(parsed.values("include"), &["a", "b"]);
        assert_eq!(parsed.positional(0), Some("in.txt"));
        assert!(!parsed.flag("missing"));
    }

    #[test]
    fn short_aliases_and_double_dash_terminator() {
        let parsed = parser()
            .parse(["-v", "-f", "human", "--", "--not-an-option"])
            .unwrap();
        assert!(parsed.flag("verbose"));
        assert_eq!(parsed.value("format"), Some("human"));
        assert_eq!(parsed.positional(0), Some("--not-an-option"));
    }

    #[test]
    fn unknown_option_suggests_nearest_known() {
        let error = parser().parse(["--formt", "json", "in"]).unwrap_err();
        assert_eq!(error.kind, ArgErrorKind::UnknownOption);
        assert_eq!(error.suggestion.as_deref(), Some("--format"));
        assert!(error.render().contains("did you mean `--format`"));
    }

    #[test]
    fn refuses_missing_values_duplicates_and_missing_required() {
        assert_eq!(
            parser().parse(["--format"]).unwrap_err().kind,
            ArgErrorKind::MissingValue
        );
        assert_eq!(
            parser()
                .parse(["--format", "json", "--format", "human", "in"])
                .unwrap_err()
                .kind,
            ArgErrorKind::Duplicate
        );
        assert_eq!(
            parser().parse(std::iter::empty::<&str>()).unwrap_err().kind,
            ArgErrorKind::MissingRequired
        );
        assert_eq!(
            parser().parse(["a", "b"]).unwrap_err().kind,
            ArgErrorKind::TooManyPositionals
        );
    }

    #[test]
    fn help_short_circuits_validation_and_usage_lists_options() {
        let parsed = parser().parse(["--help"]).unwrap();
        assert!(parsed.help);
        let usage = parser().usage();
        assert!(usage.contains("usage: demo"));
        assert!(usage.contains("--format <value>"));
        assert!(usage.contains("<input>"));
    }

    #[test]
    fn levenshtein_and_closest_are_deterministic() {
        assert_eq!(levenshtein("format", "formt"), 1);
        assert_eq!(levenshtein("abc", "xyz"), 3);
        let candidates = vec!["--alpha".to_string(), "--beta".to_string()];
        assert_eq!(closest("--bt", &candidates).as_deref(), Some("--beta"));
        assert_eq!(closest("--zzzzzzzz", &candidates), None);
    }
}
