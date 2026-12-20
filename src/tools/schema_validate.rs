//! Minimal JSON Schema (2020-12 subset) validator for the CLI observability
//! schemas. Not on the verdict path.
//!
//! Supports the keywords the Tekmerion schemas use: `type` (string or array),
//! `required`, `properties`, `additionalProperties` (bool or schema), `enum`,
//! `const`, `items`, `minItems`, `maxItems`, `minLength`, `maxLength`,
//! `minimum`, `maximum`. Unknown keywords are ignored (the schemas also carry
//! `$id`, `$schema`, `title`, `description`).

use crate::tools::json::{self, Json};

/// Validate `value` against `schema`. Returns every violation found.
pub fn validate(schema: &Json, value: &Json) -> Vec<String> {
    let mut errors = Vec::new();
    validate_at(schema, value, "$", &mut errors);
    errors
}

/// Validate a document against a schema file.
pub fn validate_file(schema_path: &std::path::Path, document: &Json) -> Result<(), Vec<String>> {
    let bytes = std::fs::read(schema_path).map_err(|error| {
        vec![format!(
            "cannot read schema {}: {error}",
            schema_path.display()
        )]
    })?;
    let schema = json::parse(&bytes)
        .map_err(|error| vec![format!("invalid schema {}: {error}", schema_path.display())])?;
    let errors = validate(&schema, document);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn validate_at(schema: &Json, value: &Json, path: &str, errors: &mut Vec<String>) {
    if let Some(allowed) = schema.get("type") {
        let ok = match allowed {
            Json::Str(name) => type_matches(name, value),
            Json::Arr(names) => names
                .iter()
                .filter_map(Json::as_str)
                .any(|name| type_matches(name, value)),
            _ => true,
        };
        if !ok {
            errors.push(format!(
                "{path}: expected type {}, got {}",
                json::encode(allowed),
                type_name(value)
            ));
            return;
        }
    }

    if let Some(expected) = schema.get("const") {
        if !equal(expected, value) {
            errors.push(format!(
                "{path}: expected const {}, got {}",
                json::encode(expected),
                json::encode(value)
            ));
        }
    }

    if let Some(Json::Arr(values)) = schema.get("enum") {
        if !values.iter().any(|candidate| equal(candidate, value)) {
            errors.push(format!(
                "{path}: value {} is not in the allowed enum",
                json::encode(value)
            ));
        }
    }

    match value {
        Json::Str(text) => {
            let length = text.chars().count();
            if let Some(Json::Num(minimum)) = schema.get("minLength") {
                if (length as f64) < *minimum {
                    errors.push(format!(
                        "{path}: string length {length} is below minLength {minimum}"
                    ));
                }
            }
            if let Some(Json::Num(maximum)) = schema.get("maxLength") {
                if (length as f64) > *maximum {
                    errors.push(format!(
                        "{path}: string length {length} exceeds maxLength {maximum}"
                    ));
                }
            }
        }
        Json::Num(_) | Json::Int(_) | Json::UInt(_) => {
            let number = value.as_f64().unwrap_or(0.0);
            if let Some(minimum) = schema.get("minimum").and_then(Json::as_f64) {
                if number < minimum {
                    errors.push(format!("{path}: {number} is below minimum {minimum}"));
                }
            }
            if let Some(maximum) = schema.get("maximum").and_then(Json::as_f64) {
                if number > maximum {
                    errors.push(format!("{path}: {number} exceeds maximum {maximum}"));
                }
            }
        }
        Json::Arr(items) => {
            if let Some(Json::Num(minimum)) = schema.get("minItems") {
                if (items.len() as f64) < *minimum {
                    errors.push(format!(
                        "{path}: array length {} is below minItems {minimum}",
                        items.len()
                    ));
                }
            }
            if let Some(Json::Num(maximum)) = schema.get("maxItems") {
                if (items.len() as f64) > *maximum {
                    errors.push(format!(
                        "{path}: array length {} exceeds maxItems {maximum}",
                        items.len()
                    ));
                }
            }
            if let Some(item_schema) = schema.get("items") {
                for (index, item) in items.iter().enumerate() {
                    validate_at(item_schema, item, &format!("{path}[{index}]"), errors);
                }
            }
        }
        _ => {}
    }

    if let Json::Obj(members) = value {
        if let Some(Json::Arr(required)) = schema.get("required") {
            for name in required.iter().filter_map(Json::as_str) {
                if !members.contains_key(name) {
                    errors.push(format!("{path}: missing required property {name:?}"));
                }
            }
        }
        if let Some(Json::Obj(properties)) = schema.get("properties") {
            for (name, property_schema) in properties {
                if let Some(member) = members.get(name) {
                    validate_at(property_schema, member, &format!("{path}.{name}"), errors);
                }
            }
        }
        if let Some(additional) = schema.get("additionalProperties") {
            let properties = schema.get("properties").and_then(Json::as_obj);
            for (name, member) in members {
                let declared = properties.is_some_and(|map| map.contains_key(name));
                if declared {
                    continue;
                }
                match additional {
                    Json::Bool(false) => {
                        errors.push(format!(
                            "{path}: additional property {name:?} is not allowed"
                        ));
                    }
                    Json::Bool(true) => {}
                    other => validate_at(other, member, &format!("{path}.{name}"), errors),
                }
            }
        }
    }
}

fn type_matches(name: &str, value: &Json) -> bool {
    match name {
        "object" => matches!(value, Json::Obj(_)),
        "array" => matches!(value, Json::Arr(_)),
        "string" => matches!(value, Json::Str(_)),
        "number" => matches!(value, Json::Num(_) | Json::Int(_) | Json::UInt(_)),
        "integer" => match value {
            Json::Int(_) | Json::UInt(_) => true,
            Json::Num(number) => number.is_finite() && number.fract() == 0.0,
            _ => false,
        },
        "boolean" => matches!(value, Json::Bool(_)),
        "null" => matches!(value, Json::Null),
        _ => true,
    }
}

fn type_name(value: &Json) -> &'static str {
    value.type_name()
}

fn equal(left: &Json, right: &Json) -> bool {
    match (left, right) {
        (Json::Num(a), Json::Num(b)) => a == b,
        (Json::Int(a), Json::Int(b)) => a == b,
        (Json::UInt(a), Json::UInt(b)) => a == b,
        _ => {
            if let (Some(a), Some(b)) = (left.as_i64(), right.as_i64()) {
                a == b
            } else if let (Some(a), Some(b)) = (left.as_u64(), right.as_u64()) {
                a == b
            } else {
                left == right
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::validate;
    use crate::tools::json::parse;

    #[test]
    fn validates_types_required_and_enums() {
        let schema = parse(
            br#"{
              "$schema":"https://json-schema.org/draft/2020-12/schema",
              "type":"object",
              "required":["a","b"],
              "properties":{
                "a":{"type":"string","minLength":1},
                "b":{"type":"integer"},
                "c":{"enum":["x","y"]}
              },
              "additionalProperties": false
            }"#,
        )
        .expect("schema");
        assert!(validate(&schema, &parse(br#"{"a":"z","b":2,"c":"x"}"#).unwrap()).is_empty());
        let errors = validate(
            &schema,
            &parse(br#"{"a":"","b":1.5,"c":"nope","d":1}"#).unwrap(),
        );
        assert_eq!(errors.len(), 4, "{errors:?}");
    }
}
