//! RFC 4180-style CSV reader/writer shared by Rust tooling (T11.131.1).
//!
//! Supports quoted fields, doubled quotes, embedded commas and newlines, CRLF
//! input and deterministic output. **Not on the verdict path.**

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvOptions {
    pub delimiter: char,
    pub quote: char,
}

impl Default for CsvOptions {
    fn default() -> Self {
        CsvOptions {
            delimiter: ',',
            quote: '"',
        }
    }
}

/// Parse CSV text into records. Empty input yields zero records. A trailing
/// newline does not create an extra empty record.
pub fn parse(text: &str) -> Result<Vec<Vec<String>>, String> {
    parse_with(text, &CsvOptions::default())
}

pub fn parse_with(text: &str, options: &CsvOptions) -> Result<Vec<Vec<String>>, String> {
    if options.delimiter == options.quote {
        return Err("CSV delimiter and quote must differ".to_string());
    }
    let chars: Vec<char> = text.chars().collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut field_started = false;
    let mut quoted_field = false;
    let mut i = 0usize;
    let mut record_touched = false;
    while i < chars.len() {
        let ch = chars[i];
        if in_quotes {
            if ch == options.quote {
                if i + 1 < chars.len() && chars[i + 1] == options.quote {
                    field.push(options.quote);
                    i += 2;
                    continue;
                }
                in_quotes = false;
                i += 1;
                continue;
            }
            field.push(ch);
            i += 1;
            continue;
        }
        if ch == options.quote && !field_started {
            in_quotes = true;
            quoted_field = true;
            field_started = true;
            record_touched = true;
            i += 1;
            continue;
        }
        if ch == options.delimiter {
            row.push(std::mem::take(&mut field));
            field_started = false;
            quoted_field = false;
            record_touched = true;
            i += 1;
            continue;
        }
        if ch == '\r' || ch == '\n' {
            if ch == '\r' && i + 1 < chars.len() && chars[i + 1] == '\n' {
                i += 2;
            } else {
                i += 1;
            }
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
            field_started = false;
            quoted_field = false;
            record_touched = false;
            continue;
        }
        if quoted_field && ch != options.delimiter {
            return Err(format!(
                "CSV text after closing quote at record {} field {}",
                rows.len(),
                row.len()
            ));
        }
        field.push(ch);
        field_started = true;
        record_touched = true;
        i += 1;
    }
    if in_quotes {
        return Err("unterminated quoted CSV field".to_string());
    }
    if record_touched || field_started || !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

/// Parse with the first record as a header into row maps, refusing duplicate
/// header names and rows whose width differs from the header.
pub fn parse_dicts(text: &str) -> Result<Vec<BTreeMap<String, String>>, String> {
    let rows = parse(text)?;
    let Some((header, body)) = rows.split_first() else {
        return Ok(Vec::new());
    };
    let mut seen = std::collections::BTreeSet::new();
    for column in header {
        if !seen.insert(column.clone()) {
            return Err(format!("duplicate CSV header {column:?}"));
        }
    }
    let mut out = Vec::with_capacity(body.len());
    for (index, row) in body.iter().enumerate() {
        if row.len() != header.len() {
            return Err(format!(
                "CSV row {} has {} fields, header has {}",
                index + 2,
                row.len(),
                header.len()
            ));
        }
        let mut map = BTreeMap::new();
        for (key, value) in header.iter().zip(row.iter()) {
            map.insert(key.clone(), value.clone());
        }
        out.push(map);
    }
    Ok(out)
}

/// Serialise records with LF line endings (matching Python `csv.writer` with
/// `lineterminator="\n"`). Fields are quoted only when required.
pub fn write_records(rows: &[Vec<String>]) -> String {
    let mut out = String::new();
    for row in rows {
        for (index, field) in row.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&escape_field(field));
        }
        out.push('\n');
    }
    out
}

pub fn escape_field(field: &str) -> String {
    let needs_quotes = field
        .chars()
        .any(|ch| matches!(ch, ',' | '"' | '\n' | '\r'));
    if !needs_quotes {
        return field.to_string();
    }
    let mut out = String::with_capacity(field.len() + 2);
    out.push('"');
    for ch in field.chars() {
        if ch == '"' {
            out.push('"');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quotes_embedded_newlines_and_crlf() {
        let rows = parse("a,b\r\n\"x, y\",\"he said \"\"hi\"\"\"\n\"line1\nline2\",z\n").unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], vec!["a", "b"]);
        assert_eq!(rows[1], vec!["x, y", "he said \"hi\""]);
        assert_eq!(rows[2], vec!["line1\nline2", "z"]);
    }

    #[test]
    fn empty_input_and_trailing_delimiter() {
        assert!(parse("").unwrap().is_empty());
        assert_eq!(parse("a,b,\n").unwrap(), vec![vec!["a", "b", ""]]);
    }

    #[test]
    fn refuses_unterminated_quotes_and_text_after_quote() {
        assert!(parse("\"unterminated").is_err());
        assert!(parse("\"a\"x,b").is_err());
    }

    #[test]
    fn writes_deterministic_quoted_output_and_round_trips() {
        let rows = vec![
            vec!["task".to_string(), "notes".to_string()],
            vec![
                "x86.op".to_string(),
                "he said \"hi\", then left\nnext".to_string(),
            ],
        ];
        let text = write_records(&rows);
        assert_eq!(
            text,
            "task,notes\nx86.op,\"he said \"\"hi\"\", then left\nnext\"\n"
        );
        assert_eq!(parse(&text).unwrap(), rows);
    }

    #[test]
    fn dicts_validate_header_and_width() {
        let dicts = parse_dicts("task,arch\na,x86\n").unwrap();
        assert_eq!(dicts.len(), 1);
        assert_eq!(dicts[0].get("arch").map(String::as_str), Some("x86"));
        assert!(parse_dicts("task,task\na,b\n").is_err());
        assert!(parse_dicts("task,arch\na\n").is_err());
    }
}
