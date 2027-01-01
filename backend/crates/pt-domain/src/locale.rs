use crate::git::ValidationError;

const MAX_LOCALE_LEN: usize = 35;

pub fn canonicalize_locale(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_LOCALE_LEN || trimmed.starts_with('-') || trimmed.ends_with('-') {
        return Err(ValidationError::InvalidLocale);
    }
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.is_empty() || parts.len() > 8 {
        return Err(ValidationError::InvalidLocale);
    }
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || part.len() > 8 || !part.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(ValidationError::InvalidLocale);
        }
        if i == 0 {
            if part.len() < 2 || part.len() > 8 || !part.chars().all(|c| c.is_ascii_alphabetic()) {
                return Err(ValidationError::InvalidLocale);
            }
        }
    }

    let mut out = Vec::with_capacity(parts.len());
    for (i, part) in parts.iter().enumerate() {
        let normalized = if i == 0 {
            part.to_ascii_lowercase()
        } else if part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic()) {
            part.to_ascii_uppercase()
        } else if part.len() == 4 && part.chars().all(|c| c.is_ascii_alphabetic()) {
            let mut chars = part.chars();
            let first = chars.next().unwrap().to_ascii_uppercase();
            format!("{first}{}", chars.as_str().to_ascii_lowercase())
        } else if part.len() == 3 && part.chars().all(|c| c.is_ascii_digit()) {
            part.to_string()
        } else if part.len() >= 5 && part.chars().next().unwrap_or('0').is_ascii_digit() {
            // BCP 47 variant subtags start with a digit or are 5-8 alphanumerics.
            part.to_ascii_lowercase()
        } else if part.len() >= 5 {
            part.to_ascii_lowercase()
        } else {
            part.to_ascii_lowercase()
        };
        out.push(normalized);
    }
    Ok(out.join("-"))
}

pub fn is_valid_domain(domain: &str) -> bool {
    let lower = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    if lower.is_empty() || lower.len() > 253 || !lower.contains('.') {
        return false;
    }
    lower.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
}

pub fn normalize_domain(domain: &str) -> Option<String> {
    let lower = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    is_valid_domain(&lower).then_some(lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_bcp47_tags() {
        assert_eq!(canonicalize_locale("zh-cn").unwrap(), "zh-CN");
        assert_eq!(canonicalize_locale("EN-us").unwrap(), "en-US");
        assert_eq!(canonicalize_locale("zh-hans-cn").unwrap(), "zh-Hans-CN");
        assert!(canonicalize_locale("").is_err());
        assert!(canonicalize_locale("e").is_err());
        assert!(canonicalize_locale("en_US").is_err());
        assert!(canonicalize_locale("en-").is_err());
    }

    #[test]
    fn validates_email_domains() {
        assert!(is_valid_domain("example.com"));
        assert!(!is_valid_domain("localhost"));
        assert!(!is_valid_domain("evil_example.com"));
        assert!(!is_valid_domain("-example.com"));
    }
}
