// SPDX-License-Identifier: MIT OR Apache-2.0
//! Shared validation pipeline for external input (G-SERDE-07).
//!
//! Canonical order: **parse → serde → validator → domain**.
//! No product telemetry (local `tracing` only).
#![forbid(unsafe_code)]

use crate::errors::{SshCliError, SshCliResult};
use validator::ValidationErrors;

/// Hard ceiling for `timeout_ms` (1 hour) — G-SERDE-11.
pub const MAX_TIMEOUT_MS: u64 = 3_600_000;

/// Hard ceiling for command/output char limits (0 = unlimited still allowed) — G-SERDE-11.
pub const MAX_CHAR_LIMIT: usize = 10_000_000;

/// Max length for a single host tag.
pub const MAX_TAG_LEN: usize = 64;

/// Max number of tags per host.
pub const MAX_TAGS: usize = 32;

/// Max length for VPS name / host / username string fields.
pub const MAX_FIELD_LEN: usize = 255;

/// Formats `ValidationErrors` into a single agent-readable message (no secrets).
#[must_use]
pub fn format_validation_errors(errs: &ValidationErrors) -> String {
    let mut parts = Vec::new();
    for (field, field_errs) in errs.field_errors() {
        for e in field_errs {
            let code = e.code.as_ref();
            let msg = e
                .message
                .as_ref()
                .map(|m| m.to_string())
                .unwrap_or_else(|| code.to_string());
            parts.push(format!("{field}: {msg}"));
        }
    }
    // Nested / schema errors
    for (field, nested) in errs.errors() {
        if let validator::ValidationErrorsKind::Struct(inner) = nested {
            parts.push(format!(
                "{field}: {}",
                format_validation_errors(inner.as_ref())
            ));
        } else if let validator::ValidationErrorsKind::List(map) = nested {
            for (i, inner) in map {
                parts.push(format!(
                    "{field}[{i}]: {}",
                    format_validation_errors(inner.as_ref())
                ));
            }
        }
    }
    if parts.is_empty() {
        "validation failed".into()
    } else {
        parts.join("; ")
    }
}

/// Maps validation failures to [`SshCliError::InvalidArgument`] and logs locally.
pub fn validation_to_error(errs: ValidationErrors) -> SshCliError {
    let msg = format_validation_errors(&errs);
    tracing::warn!(error_class = "validation", %msg, "input validation failed");
    SshCliError::InvalidArgument(msg)
}

/// Convenience: run `Validate` and map errors.
///
/// # Errors
/// Returns the error produced by [`validation_to_error`] when the value fails validation.
pub fn validate_or_err<T: validator::Validate>(value: &T) -> SshCliResult<()> {
    value.validate().map_err(validation_to_error)
}

/// Custom validator: non-empty after trim.
///
/// # Errors
/// Returns a [`validator::ValidationError`] with code `nonempty` when `s` is empty after
/// trimming.
pub fn validate_nonempty_trimmed(s: &str) -> Result<(), validator::ValidationError> {
    if s.trim().is_empty() {
        let mut e = validator::ValidationError::new("nonempty");
        e.message = Some(std::borrow::Cow::from("must not be empty"));
        return Err(e);
    }
    Ok(())
}

/// Custom validator: SSH port must be 1..=65535 (u16 already caps 65535).
///
/// # Errors
/// Returns a [`validator::ValidationError`] with code `port` when `port` is `0`.
///
/// # Examples
///
/// ```
/// use ssh_cli::validation::validate_port_nonzero;
///
/// assert!(validate_port_nonzero(22).is_ok());
/// assert!(validate_port_nonzero(0).is_err());
/// ```
pub fn validate_port_nonzero(port: u16) -> Result<(), validator::ValidationError> {
    if port == 0 {
        let mut e = validator::ValidationError::new("port");
        e.message = Some(std::borrow::Cow::from(
            "invalid SSH port: 0 (use 1..=65535)",
        ));
        return Err(e);
    }
    Ok(())
}

/// Validates host tags (length + cardinality).
///
/// # Errors
/// Returns a [`validator::ValidationError`] with code `tags_count` when there are more than
/// `MAX_TAGS` tags, or `tag` when a trimmed tag is empty or longer than `MAX_TAG_LEN`.
pub fn validate_tags(tags: &[String]) -> Result<(), validator::ValidationError> {
    if tags.len() > MAX_TAGS {
        let mut e = validator::ValidationError::new("tags_count");
        e.message = Some(std::borrow::Cow::from(format!(
            "at most {MAX_TAGS} tags allowed"
        )));
        return Err(e);
    }
    for t in tags {
        let t = t.trim();
        if t.is_empty() || t.len() > MAX_TAG_LEN {
            let mut e = validator::ValidationError::new("tag");
            e.message = Some(std::borrow::Cow::from(format!(
                "each tag must be 1..={MAX_TAG_LEN} chars"
            )));
            return Err(e);
        }
        if t.chars().any(|c| c.is_control() || c == '/' || c == '\\') {
            let mut e = validator::ValidationError::new("tag_charset");
            e.message = Some(std::borrow::Cow::from(
                "tag must not contain control chars or path separators",
            ));
            return Err(e);
        }
    }
    Ok(())
}

/// Where a parser stopped, as 1-based line and column.
fn position_label((line, column): (usize, usize)) -> String {
    format!(" at line {line}, column {column}")
}

/// 1-based line and column, in characters, of byte `offset` of `text`.
fn line_and_column(text: &str, offset: usize) -> (usize, usize) {
    let before = &text.as_bytes()[..offset.min(text.len())];
    let line = before.iter().filter(|b| **b == b'\n').count() + 1;
    let column = before
        .rsplit(|b| *b == b'\n')
        .next()
        .map_or(0, |start| String::from_utf8_lossy(start).chars().count())
        + 1;
    (line, column)
}

/// Reason of a parse failure without anything read from the file.
///
/// serde quotes the value it refused, and that value may be a password in the wrong
/// field. What was expected is text of this program, so only that part is kept.
fn content_free_reason(message: &str) -> String {
    if ["invalid type: ", "invalid value: ", "invalid length "]
        .iter()
        .any(|prefix| message.starts_with(prefix))
    {
        return match message.rsplit_once(", expected ") {
            Some((_, expected)) => format!("wrong type or value, expected {expected}"),
            None => "wrong type or value".to_string(),
        };
    }
    // Both quote a word of the file. The field path already says which one.
    if message.starts_with("unknown field ") || message.starts_with("unexpected keys ") {
        return "unknown field".to_string();
    }
    if message.starts_with("unknown variant ") {
        return "value is not one of the accepted ones".to_string();
    }
    // The parsers and `DomainError` use fixed texts from here on.
    message.trim_end().to_string()
}

/// Deserialize TOML with path-aware errors (G-SERDE-08).
///
/// The message carries the position, the field and the reason, and never a piece of the
/// file: the line that fails may be the one that holds a password.
///
/// # Errors
/// Returns `SshCliError::Config` when the text is not valid TOML or a field does not match
/// `T`; the message names the offending path.
pub fn from_toml_str<'de, T: serde::Deserialize<'de>>(s: &'de str) -> SshCliResult<T> {
    // A3: `toml` 1.x replaced the infallible `Deserializer::new` with `parse`, which
    // surfaces lexer-level failures before any field is visited. Those have no serde
    // path to report, so they are mapped without one rather than blamed on a field.
    let de = toml::Deserializer::parse(s).map_err(|e| {
        tracing::warn!(error_class = "parse", "TOML parse failed before field walk");
        SshCliError::Config(toml_failure(s, &e, None))
    })?;
    serde_path_to_error::deserialize(de).map_err(|e| {
        // Not a warning: the first reading of a sealed registry fails here on purpose,
        // before its key is looked up.
        tracing::debug!(
            error_class = "parse",
            path = %e.path(),
            "TOML deserialize failed"
        );
        let field = e.path().to_string();
        SshCliError::Config(toml_failure(s, e.inner(), Some(&field)))
    })
}

fn toml_failure(text: &str, error: &toml::de::Error, field: Option<&str>) -> String {
    let position = error
        .span()
        .map(|span| line_and_column(text, span.start))
        .map(position_label)
        .unwrap_or_default();
    failure_text("TOML", &position, field, error.message())
}

fn failure_text(language: &str, position: &str, field: Option<&str>, message: &str) -> String {
    let reason = content_free_reason(message);
    match field {
        Some(field) => {
            let field = crate::output::sanitize::escape_untrusted(field);
            format!("{language}{position}, field `{field}`: {reason}")
        }
        None => format!("{language}{position}: {reason}"),
    }
}

/// Deserialize JSON with path-aware errors (G-SERDE-08).
///
/// Like [`from_toml_str`], the message never carries a piece of the file.
///
/// # Errors
/// Returns `SshCliError::InvalidArgument` naming the JSON path of the offending field.
pub fn from_json_str<'de, T: serde::Deserialize<'de>>(s: &'de str) -> SshCliResult<T> {
    let mut de = serde_json::Deserializer::from_str(s);
    serde_path_to_error::deserialize(&mut de).map_err(|e| {
        tracing::warn!(
            error_class = "parse",
            path = %e.path(),
            "JSON deserialize failed"
        );
        let inner = e.inner();
        let text = inner.to_string();
        // The crate appends the position to the text, and this message has its own.
        let (message, position) = match (inner.line(), text.rfind(" at line ")) {
            (line, Some(end)) if line > 0 => (&text[..end], position_label((line, inner.column()))),
            _ => (text.as_str(), String::new()),
        };
        let field = e.path().to_string();
        SshCliError::InvalidArgument(failure_text("JSON", &position, Some(&field), message))
    })
}

/// JSON deserialize that **warns** on unknown fields (Must-Ignore + G-SERDE-14).
///
/// # Errors
/// Returns an error when the text is not valid JSON or a field does not match `T`.
pub fn from_json_str_warn_unused<'de, T: serde::Deserialize<'de>>(s: &'de str) -> SshCliResult<T> {
    let mut unused = Vec::new();
    let mut de = serde_json::Deserializer::from_str(s);
    let value: T = serde_ignored::deserialize(&mut de, |path| {
        unused.push(path.to_string());
    })
    .map_err(|e| {
        // Fall back to path_to_error for better location when structure fails hard.
        let _ = e;
        // Re-parse with path_to_error for the real error message.
        from_json_str::<T>(s).err().unwrap_or_else(|| {
            SshCliError::Json(serde_json::Error::io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "JSON deserialize failed",
            )))
        })
    })?;
    for path in unused {
        tracing::warn!(
            error_class = "validation",
            %path,
            "ignored unknown JSON import field (Must-Ignore)"
        );
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use validator::Validate;

    #[derive(Debug, Validate)]
    struct Sample {
        #[validate(custom(function = "validate_nonempty_trimmed"))]
        name: String,
        #[validate(custom(function = "validate_port_nonzero"))]
        port: u16,
    }

    #[test]
    fn nonempty_and_port() {
        assert!(Sample {
            name: "x".into(),
            port: 22
        }
        .validate()
        .is_ok());
        assert!(Sample {
            name: "  ".into(),
            port: 22
        }
        .validate()
        .is_err());
        assert!(Sample {
            name: "x".into(),
            port: 0
        }
        .validate()
        .is_err());
    }

    #[test]
    fn tags_limits() {
        assert!(validate_tags(&["prod".into()]).is_ok());
        assert!(validate_tags(&["".into()]).is_err());
        assert!(validate_tags(&["a/b".into()]).is_err());
        let many: Vec<_> = (0..MAX_TAGS + 1).map(|i| format!("t{i}")).collect();
        assert!(validate_tags(&many).is_err());
    }
}
