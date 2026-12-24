// SPDX-License-Identifier: MIT OR Apache-2.0
//! RFC 3339 timestamps as a UTC newtype (G-DOM-03).
//!
//! Wire format remains a canonical RFC 3339 string (TOML/JSON agent contract).
//! Construction always uses the UTC clock, never the local one. The date crate behind
//! it stays private, so replacing it does not change the public API.
#![forbid(unsafe_code)]

use super::error::DomainError;
use ::time::format_description::well_known::Rfc3339;
use ::time::{OffsetDateTime, UtcOffset};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// Instant stored as UTC, serialized as RFC 3339.
///
/// Used for `VpsRecord.added_at`, ACME `created_at`, and any audit timestamp.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rfc3339Utc(OffsetDateTime);

/// Alias: VPS registry inclusion time.
pub type AddedAt = Rfc3339Utc;

/// Alias: ACME / audit creation time.
pub type CreatedAt = Rfc3339Utc;

impl Rfc3339Utc {
    /// Current UTC instant.
    #[must_use]
    pub fn now() -> Self {
        Self(OffsetDateTime::now_utc())
    }

    /// Parses an external RFC 3339 string into UTC.
    ///
    /// The date and the time may be separated by `T`, `t` or one space. A leap second
    /// (`:60`) is read as second 59, and fraction digits after the ninth are dropped.
    ///
    /// # Errors
    /// Returns a [`DomainError`] when the input is empty, longer than 64 bytes, not a valid
    /// RFC 3339 timestamp, or past the year 9999 in UTC.
    ///
    /// # Examples
    ///
    /// ```
    /// use ssh_cli::domain::Rfc3339Utc;
    ///
    /// assert!(Rfc3339Utc::try_new("2026-01-01T00:00:00Z").is_ok());
    /// assert!(Rfc3339Utc::try_new("yesterday").is_err());
    /// ```
    pub fn try_new(raw: impl AsRef<str>) -> Result<Self, DomainError> {
        let s = raw.as_ref().trim();
        if s.is_empty() {
            return Err(DomainError::new("rfc3339", "timestamp must not be empty"));
        }
        if s.len() > 64 {
            return Err(DomainError::new("rfc3339", "timestamp too long (max 64)"));
        }
        let invalid = || DomainError::new("rfc3339", "not a valid RFC 3339 timestamp");
        // Every field before the fraction has a fixed width: `YYYY-MM-DDTHH:MM:` then `SS`.
        let (Some(head), Some(second), Some(tail)) = (s.get(..17), s.get(17..19), s.get(19..))
        else {
            return Err(invalid());
        };
        // The parser takes any byte as the separator.
        if !matches!(head.as_bytes().get(10), Some(b'T' | b't' | b' ')) {
            return Err(invalid());
        }
        // The parser takes a leap second only at the end of a month, and only the ASCII
        // minus sign. Registries already on disk may hold the wider forms.
        let second = if second == "60" { "59" } else { second };
        let text = format!("{head}{second}{}", tail.replace('\u{2212}', "-"));
        OffsetDateTime::parse(&text, &Rfc3339)
            .map_err(|e| DomainError::new("rfc3339", e.to_string()))?
            .checked_to_offset(UtcOffset::UTC)
            .map(Self)
            .ok_or_else(invalid)
    }

    /// Canonical RFC 3339 string.
    #[must_use]
    pub fn to_rfc3339(&self) -> String {
        self.to_string()
    }
}

/// Always `+00:00`, never `Z`, with a fraction of 0, 3, 6 or 9 digits: the exact text
/// that every registry already on disk carries.
impl fmt::Display for Rfc3339Utc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at = self.0;
        let year = at.year();
        // The sign counts in the width, and the digits must still be four.
        let year_width = if year < 0 { 5 } else { 4 };
        write!(
            f,
            "{year:0year_width$}-{:02}-{:02}T{:02}:{:02}:{:02}",
            u8::from(at.month()),
            at.day(),
            at.hour(),
            at.minute(),
            at.second()
        )?;
        match at.nanosecond() {
            0 => {}
            n if n % 1_000_000 == 0 => write!(f, ".{:03}", n / 1_000_000)?,
            n if n % 1_000 == 0 => write!(f, ".{:06}", n / 1_000)?,
            n => write!(f, ".{n:09}")?,
        }
        f.write_str("+00:00")
    }
}

impl Serialize for Rfc3339Utc {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Rfc3339Utc {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::try_new(s).map_err(serde::de::Error::custom)
    }
}

impl TryFrom<String> for Rfc3339Utc {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::try_new(value)
    }
}

impl std::str::FromStr for Rfc3339Utc {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::try_new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rfc3339_and_normalizes_to_utc() {
        let t = Rfc3339Utc::try_new("2014-11-28T21:00:09+09:00").unwrap();
        assert_eq!(t.to_rfc3339(), "2014-11-28T12:00:09+00:00");
    }

    #[test]
    fn rejects_garbage() {
        assert!(Rfc3339Utc::try_new("not-a-date").is_err());
        assert!(Rfc3339Utc::try_new("").is_err());
        assert!(Rfc3339Utc::try_new("x".repeat(65)).is_err());
    }

    #[test]
    fn now_is_utc() {
        let n = Rfc3339Utc::now();
        assert!(n.to_rfc3339().contains('T') || n.to_rfc3339().contains('+'));
    }

    #[test]
    fn serde_roundtrip() {
        let t = Rfc3339Utc::try_new("2024-01-02T03:04:05Z").unwrap();
        let j = serde_json::to_string(&t).unwrap();
        assert_eq!(j, "\"2024-01-02T03:04:05+00:00\"");
        let back: Rfc3339Utc = serde_json::from_str(&j).unwrap();
        assert_eq!(back, t);
    }
}
