use std::collections::{HashMap, HashSet};

use crate::extract::{EditableSpan, extract_detailed};
use crate::model::*;
use crate::text::*;

pub fn render(input: &[u8], replacements: &[Replacement]) -> Result<RenderOutput, XamlError> {
    let detailed = extract_detailed(input)?;
    let by_key: HashMap<&str, &EditableSpan> = detailed
        .spans
        .iter()
        .map(|s| (s.unit.key.as_str(), s))
        .collect();

    let mut seen = HashSet::new();
    let mut applied = Vec::new();
    let mut conflicts = Vec::new();
    let mut edits: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    let mut expected_after: HashMap<String, String> = HashMap::new();

    for replacement in replacements {
        if !seen.insert(replacement.key.as_str()) {
            return Err(XamlError::InvalidReplacement(format!(
                "duplicate replacement for `{}`",
                replacement.key
            )));
        }
        let normalized = normalize_logical_text(&replacement.new_text);
        validate_new_text(&normalized)?;
        let new_hash = hash_text(&normalized);
        if let Some(span) = by_key.get(replacement.key.as_str()) {
            if !hashes_match(&replacement.expected_text_hash, &span.unit.text_hash) {
                conflicts.push(RenderConflict {
                    key: replacement.key.clone(),
                    reason: "text_changed".into(),
                    current_text_hash: Some(span.unit.text_hash.clone()),
                });
                continue;
            }
            if !span.preserve && !whitespace_safe(&normalized) {
                conflicts.push(RenderConflict {
                    key: replacement.key.clone(),
                    reason: "whitespace_not_preserved".into(),
                    current_text_hash: Some(span.unit.text_hash.clone()),
                });
                continue;
            }
            let encode_text = if span.eol_crlf {
                normalized.replace('\n', "\r\n")
            } else {
                normalized.clone()
            };
            let encoded = encode_xaml_text(&encode_text);
            edits.push((span.content_start, span.content_end, encoded.into_bytes()));
            expected_after.insert(replacement.key.clone(), new_hash);
            applied.push(replacement.key.clone());
        } else if detailed.unsupported_keys.contains(&replacement.key) {
            conflicts.push(RenderConflict {
                key: replacement.key.clone(),
                reason: "unsupported_node".into(),
                current_text_hash: None,
            });
        } else {
            conflicts.push(RenderConflict {
                key: replacement.key.clone(),
                reason: "key_missing".into(),
                current_text_hash: None,
            });
        }
    }

    edits.sort_by(|a, b| b.0.cmp(&a.0));
    let mut rendered = input.to_vec();
    for (start, end, bytes) in edits {
        if end > rendered.len() || start > end {
            return Err(XamlError::Invariant("replacement span out of bounds".into()));
        }
        rendered.splice(start..end, bytes);
    }
    if rendered.len() > MAX_FILE_BYTES {
        return Err(XamlError::TooLarge);
    }

    let checked = extract_detailed(&rendered)?;
    if checked.extraction.units.len() != detailed.extraction.units.len() {
        return Err(XamlError::Invariant(
            "resource count changed after render".into(),
        ));
    }
    let original_by_key: HashMap<&str, &EditableSpan> = detailed
        .spans
        .iter()
        .map(|s| (s.unit.key.as_str(), s))
        .collect();
    for span in &checked.spans {
        let Some(original) = original_by_key.get(span.unit.key.as_str()) else {
            return Err(XamlError::Invariant(
                "new key appeared after render".into(),
            ));
        };
        if let Some(expected_hash) = expected_after.get(&span.unit.key) {
            if &span.unit.text_hash != expected_hash {
                return Err(XamlError::Invariant(format!(
                    "rendered text mismatch for `{}`",
                    span.unit.key
                )));
            }
        } else if span.unit.text_hash != original.unit.text_hash {
            return Err(XamlError::Invariant(format!(
                "unmodified text changed for `{}`",
                span.unit.key
            )));
        }
    }
    if checked.unsupported_keys != detailed.unsupported_keys {
        return Err(XamlError::Invariant(
            "unsupported resource set changed after render".into(),
        ));
    }

    Ok(RenderOutput {
        rendered,
        report: RenderReport {
            applied,
            conflicts,
        },
    })
}
