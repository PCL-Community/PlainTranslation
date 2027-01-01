use pt_domain::text::validate_announcement_text;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::error::ApiError;

pub(super) fn normalize_single_line(
    input: &str,
    field: &str,
    max_chars: usize,
) -> Result<String, ApiError> {
    let trimmed = input.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > max_chars
        || trimmed.chars().any(|c| c.is_control() || c == '\n' || c == '\r')
    {
        return Err(ApiError::unprocessable(
            "invalid_text",
            format!("{field} must be 1-{max_chars} printable single-line characters"),
        ));
    }
    Ok(trimmed.to_string())
}

pub(super) fn normalize_plain(
    input: &str,
    field: &str,
    max_chars: usize,
    allow_empty: bool,
) -> Result<String, ApiError> {
    if allow_empty && input.trim().is_empty() {
        return Ok(String::new());
    }
    validate_announcement_text(input, max_chars)
        .map_err(|e| ApiError::unprocessable("invalid_text", format!("{field}: {e}")))
}

pub(super) fn parse_rfc3339_opt(
    value: Option<&str>,
    field: &str,
) -> Result<Option<OffsetDateTime>, ApiError> {
    let Some(raw) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    OffsetDateTime::parse(raw, &Rfc3339).map(Some).map_err(|_| {
        ApiError::unprocessable(
            "invalid_datetime",
            format!("{field} must be an RFC 3339 timestamp"),
        )
    })
}
