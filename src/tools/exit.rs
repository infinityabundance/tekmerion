//! Stable tool error / exit-code model and JSON response envelope helpers
//! (T11.131.1). Mirrors the reference API's exit codes and error object shape:
//! `{code, message, detail, retryable}`. **Not on the verdict path.**

use std::collections::BTreeMap;

use crate::tools::json::Json;

pub const EXIT_OK: i32 = 0;
pub const EXIT_NOT_ESTABLISHED: i32 = 1;
pub const EXIT_INVALID_INPUT: i32 = 2;
pub const EXIT_NOT_FOUND: i32 = 3;
pub const EXIT_UNKNOWN_OPERATION: i32 = 4;
pub const EXIT_REFUSED: i32 = 5;
pub const EXIT_INCONCLUSIVE: i32 = 6;
pub const EXIT_INTERRUPTED: i32 = 7;
pub const EXIT_RESOURCE_EXHAUSTED: i32 = 8;
pub const EXIT_INTERNAL: i32 = 70;

pub const RESPONSE_SCHEMA: &str = "tekmerion.api-response/1";
pub const API_VERSION: &str = "1.2.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToolErrorCode {
    InvalidInput,
    NotFound,
    UnknownOperation,
    Refused,
    Unsupported,
    Inconclusive,
    Interrupted,
    ResourceExhausted,
    Internal,
}

impl ToolErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            ToolErrorCode::InvalidInput => "invalid-input",
            ToolErrorCode::NotFound => "not-found",
            ToolErrorCode::UnknownOperation => "unknown-operation",
            ToolErrorCode::Refused => "refused",
            ToolErrorCode::Unsupported => "unsupported",
            ToolErrorCode::Inconclusive => "inconclusive",
            ToolErrorCode::Interrupted => "interrupted",
            ToolErrorCode::ResourceExhausted => "resource-exhausted",
            ToolErrorCode::Internal => "internal",
        }
    }

    pub fn exit_code(self) -> i32 {
        match self {
            ToolErrorCode::InvalidInput => EXIT_INVALID_INPUT,
            ToolErrorCode::NotFound => EXIT_NOT_FOUND,
            ToolErrorCode::UnknownOperation => EXIT_UNKNOWN_OPERATION,
            ToolErrorCode::Refused | ToolErrorCode::Unsupported => EXIT_REFUSED,
            ToolErrorCode::Inconclusive => EXIT_INCONCLUSIVE,
            ToolErrorCode::Interrupted => EXIT_INTERRUPTED,
            ToolErrorCode::ResourceExhausted => EXIT_RESOURCE_EXHAUSTED,
            ToolErrorCode::Internal => EXIT_INTERNAL,
        }
    }

    pub fn parse(code: &str) -> Option<Self> {
        Some(match code {
            "invalid-input" => ToolErrorCode::InvalidInput,
            "not-found" => ToolErrorCode::NotFound,
            "unknown-operation" => ToolErrorCode::UnknownOperation,
            "refused" => ToolErrorCode::Refused,
            "unsupported" => ToolErrorCode::Unsupported,
            "inconclusive" => ToolErrorCode::Inconclusive,
            "interrupted" => ToolErrorCode::Interrupted,
            "resource-exhausted" => ToolErrorCode::ResourceExhausted,
            "internal" => ToolErrorCode::Internal,
            _ => return None,
        })
    }

    pub fn exit_code_for_name(code: &str) -> i32 {
        Self::parse(code).map_or(EXIT_INTERNAL, Self::exit_code)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolError {
    pub code: ToolErrorCode,
    pub message: String,
    pub detail: Option<Json>,
    pub retryable: bool,
    pub recovery: Option<String>,
}

impl ToolError {
    pub fn new(code: ToolErrorCode, message: impl Into<String>) -> Self {
        ToolError {
            code,
            message: message.into(),
            detail: None,
            retryable: false,
            recovery: None,
        }
    }

    pub fn with_detail(mut self, detail: Json) -> Self {
        self.detail = Some(detail);
        self
    }

    pub fn with_retryable(mut self, retryable: bool) -> Self {
        self.retryable = retryable;
        self
    }

    pub fn with_recovery(mut self, recovery: impl Into<String>) -> Self {
        self.recovery = Some(recovery.into());
        self
    }

    pub fn exit_code(&self) -> i32 {
        self.code.exit_code()
    }

    /// Error object matching the reference API (`code`, `message`, `detail`,
    /// `retryable`). `detail` is always present (`null` when absent).
    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("code".into(), Json::Str(self.code.as_str().to_string()));
        map.insert("message".into(), Json::Str(self.message.clone()));
        map.insert("detail".into(), self.detail.clone().unwrap_or(Json::Null));
        map.insert("retryable".into(), Json::Bool(self.retryable));
        Json::Obj(map)
    }
}

/// Build the reference API response envelope. `trust_boundary` is included as
/// `null` when absent so the envelope shape stays stable.
pub fn make_envelope(
    operation: &str,
    ok: bool,
    status: &str,
    result: Option<Json>,
    error: Option<&ToolError>,
    trust_boundary: Option<Json>,
) -> Json {
    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str(RESPONSE_SCHEMA.to_string()));
    map.insert("api_version".into(), Json::Str(API_VERSION.to_string()));
    map.insert("operation".into(), Json::Str(operation.to_string()));
    map.insert("ok".into(), Json::Bool(ok));
    map.insert("status".into(), Json::Str(status.to_string()));
    map.insert("result".into(), result.unwrap_or(Json::Null));
    map.insert(
        "error".into(),
        error.map(ToolError::to_json).unwrap_or(Json::Null),
    );
    map.insert(
        "trust_boundary".into(),
        trust_boundary.unwrap_or(Json::Null),
    );
    Json::Obj(map)
}

pub fn error_envelope(operation: &str, error: &ToolError) -> Json {
    make_envelope(operation, false, "error", None, Some(error), None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::json::{encode, parse_exact};

    #[test]
    fn exit_codes_match_the_reference_api() {
        assert_eq!(EXIT_OK, 0);
        assert_eq!(ToolErrorCode::InvalidInput.exit_code(), 2);
        assert_eq!(ToolErrorCode::NotFound.exit_code(), 3);
        assert_eq!(ToolErrorCode::UnknownOperation.exit_code(), 4);
        assert_eq!(ToolErrorCode::Refused.exit_code(), 5);
        assert_eq!(ToolErrorCode::Internal.exit_code(), 70);
        assert_eq!(ToolErrorCode::exit_code_for_name("bogus"), 70);
        assert_eq!(
            ToolErrorCode::parse("not-found"),
            Some(ToolErrorCode::NotFound)
        );
    }

    #[test]
    fn error_object_and_envelope_are_canonical_json() {
        let error = ToolError::new(ToolErrorCode::Refused, "path escaped")
            .with_detail(Json::object([(
                "reason",
                Json::Str("outside-repository".into()),
            )]))
            .with_retryable(false)
            .with_recovery("use a repository-relative path");
        assert_eq!(error.exit_code(), 5);
        let obj = error.to_json();
        assert_eq!(obj.get_str("code"), Some("refused"));
        assert_eq!(obj.get_bool("retryable"), Some(false));
        assert!(!obj.get_bool("retryable").unwrap());
        let envelope = error_envelope("claim.assess", &error);
        assert_eq!(envelope.get_str("schema"), Some(RESPONSE_SCHEMA));
        assert_eq!(envelope.get_bool("ok"), Some(false));
        assert_eq!(envelope.get_str("status"), Some("error"));
        assert_eq!(
            envelope.get("error").unwrap().get_str("code"),
            Some("refused")
        );
        let encoded = encode(&envelope);
        let reparsed = parse_exact(encoded.as_bytes()).unwrap();
        assert_eq!(reparsed, envelope);
        assert!(encoded.starts_with("{\"api_version\":\"1.2.0\",\"error\":{\"code\":\"refused\""));
    }

    #[test]
    fn success_envelope_keeps_result_and_null_error() {
        let envelope = make_envelope(
            "capabilities",
            true,
            "ok",
            Some(Json::object([("count", Json::Int(3))])),
            None,
            Some(Json::object([("read_only", Json::Bool(true))])),
        );
        assert_eq!(envelope.get_bool("ok"), Some(true));
        assert!(envelope.get("error").unwrap().is_null());
        assert_eq!(envelope.get("result").unwrap().get_i64("count"), Some(3));
        assert_eq!(
            envelope
                .get("trust_boundary")
                .unwrap()
                .get_bool("read_only"),
            Some(true)
        );
    }
}
