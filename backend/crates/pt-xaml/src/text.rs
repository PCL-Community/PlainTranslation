use sha2::{Digest, Sha256};

use crate::model::*;

pub(crate) fn validate_new_text(normalized: &str) -> Result<(), XamlError> {
    if normalized.is_empty() || normalized.chars().count() > MAX_VALUE_CHARS {
        return Err(XamlError::InvalidReplacement(
            "translation text length is invalid".into(),
        ));
    }
    if normalized.chars().any(|c| !is_xml_char(c)) {
        return Err(XamlError::InvalidReplacement(
            "translation contains XML-incompatible characters".into(),
        ));
    }
    Ok(())
}

pub(crate) fn encode_xaml_text(text: &str) -> String {
    let literal = if text.starts_with('{') {
        format!("{{}}{text}")
    } else {
        text.to_string()
    };
    let mut out = String::with_capacity(literal.len() + 16);
    for c in literal.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

pub(crate) fn normalize_logical_text(input: &str) -> String {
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

pub(crate) fn whitespace_safe(text: &str) -> bool {
    !text.starts_with(' ')
        && !text.ends_with(' ')
        && !text.contains('\n')
        && !text.contains('\t')
        && !text.contains("  ")
        && !text.chars().any(|c| c.is_whitespace() && c != ' ')
}

pub(crate) fn is_xml_char(c: char) -> bool {
    matches!(
        c as u32,
        0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF
    )
}

pub(crate) fn hashes_match(expected: &str, actual: &str) -> bool {
    let expected = expected.trim().to_ascii_lowercase();
    expected == actual
}

pub(crate) fn hash_text(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}
