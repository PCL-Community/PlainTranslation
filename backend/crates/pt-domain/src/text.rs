use crate::git::ValidationError;

pub const MAX_SUGGESTION_CHARS: usize = 20_000;

pub fn normalize_logical_text(input: &str) -> String {
    if !input.contains('\r') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
    out
}

pub fn is_xml_compatible_char(c: char) -> bool {
    matches!(
        c as u32,
        0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF
    )
}

pub fn validate_translation_text(input: &str) -> Result<String, ValidationError> {
    let normalized = normalize_logical_text(input);
    if normalized.is_empty() {
        return Err(ValidationError::InvalidText("text must not be empty".into()));
    }
    if normalized.chars().count() > MAX_SUGGESTION_CHARS {
        return Err(ValidationError::InvalidText(format!(
            "text exceeds {MAX_SUGGESTION_CHARS} characters"
        )));
    }
    if normalized.chars().any(|c| !is_xml_compatible_char(c) || c == '\0') {
        return Err(ValidationError::InvalidText(
            "text contains characters that cannot be stored in XAML".into(),
        ));
    }
    Ok(normalized)
}

pub fn whitespace_safe_for_non_preserved_xaml(text: &str) -> bool {
    !text.starts_with(' ')
        && !text.ends_with(' ')
        && !text.contains('\n')
        && !text.contains('\t')
        && !text.contains("  ")
        && !text.chars().any(|c| c.is_whitespace() && c != ' ')
}

pub fn validate_xaml_translation_text(
    input: &str,
    preserve_space: bool,
) -> Result<String, ValidationError> {
    let normalized = validate_translation_text(input)?;
    if !preserve_space && !whitespace_safe_for_non_preserved_xaml(&normalized) {
        return Err(ValidationError::InvalidText(
            "whitespace is not preserved for this XAML node; only single spaces inside a single line are allowed"
                .into(),
        ));
    }
    Ok(normalized)
}

pub fn validate_announcement_text(input: &str, max_chars: usize) -> Result<String, ValidationError> {
    let normalized = normalize_logical_text(input);
    if normalized.trim().is_empty() {
        return Err(ValidationError::InvalidText("text must not be empty".into()));
    }
    if normalized.chars().count() > max_chars {
        return Err(ValidationError::InvalidText(format!(
            "text exceeds {max_chars} characters"
        )));
    }
    if normalized
        .chars()
        .any(|c| (c.is_control() && c != '\n' && c != '\t') || c == '\0')
    {
        return Err(ValidationError::InvalidText(
            "text contains disallowed control characters".into(),
        ));
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_line_endings() {
        assert_eq!(normalize_logical_text("a\r\nb\rc\n"), "a\nb\nc\n");
    }

    #[test]
    fn rejects_xml_incompatible_controls() {
        assert!(validate_translation_text("hello\u{0007}").is_err());
        assert!(validate_translation_text("hello\nworld").is_ok());
        assert!(validate_translation_text("").is_err());
    }
}
