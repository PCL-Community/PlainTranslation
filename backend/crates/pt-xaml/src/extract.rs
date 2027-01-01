use std::collections::HashSet;

use quick_xml::events::{BytesStart, Event};
use quick_xml::name::{Namespace, ResolveResult};
use quick_xml::reader::NsReader;
use quick_xml::XmlVersion;

use crate::model::*;
use crate::text::{hash_text, is_xml_char, whitespace_safe};

const WPF_NS: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
const AVALONIA_NS: &str = "https://github.com/avaloniaui";
const XAML_NS: &str = "http://schemas.microsoft.com/winfx/2006/xaml";

#[derive(Clone, Copy, PartialEq, Eq)]
enum FrameKind {
    Root,
    Candidate,
    Other,
}

struct Candidate {
    key: Option<String>,
    key_reason: Option<String>,
    content_start: usize,
    preserve: bool,
    text: String,
    complex: bool,
}

struct Frame {
    kind: FrameKind,
    preserve: bool,
    candidate: Option<Candidate>,
}

pub(crate) struct EditableSpan {
    pub(crate) unit: ExtractedUnit,
    pub(crate) content_start: usize,
    pub(crate) content_end: usize,
    pub(crate) preserve: bool,
    pub(crate) eol_crlf: bool,
}

pub(crate) struct DetailedExtraction {
    pub(crate) extraction: Extraction,
    pub(crate) spans: Vec<EditableSpan>,
    pub(crate) unsupported_keys: HashSet<String>,
}

#[derive(Default)]
struct AttrSummary {
    x_key: Option<KeyParse>,
    xml_space: Option<bool>,
}

enum KeyParse {
    Literal(String),
    Dynamic,
    Invalid(String),
}

pub fn extract(input: &[u8]) -> Result<Extraction, XamlError> {
    Ok(extract_detailed(input)?.extraction)
}

pub(crate) fn extract_detailed(input: &[u8]) -> Result<DetailedExtraction, XamlError> {
    if input.len() > MAX_FILE_BYTES {
        return Err(XamlError::TooLarge);
    }
    let (bom_len, body) = strip_utf8_bom(input)?;
    if body.is_empty() {
        return Err(XamlError::Malformed("empty document".into()));
    }
    std::str::from_utf8(body).map_err(|_| XamlError::InvalidUtf8)?;
    let eol_crlf = detect_crlf(body);
    let mut reader = NsReader::from_reader(body);
    {
        let cfg = reader.config_mut();
        cfg.allow_dangling_amp = false;
        cfg.allow_unmatched_ends = false;
        cfg.check_comments = true;
        cfg.check_end_names = true;
        cfg.expand_empty_elements = false;
    }

    let mut stack: Vec<Frame> = Vec::new();
    let mut root_seen = false;
    let mut root_closed = false;
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut editable: Vec<(ExtractedUnit, usize, usize, bool)> = Vec::new();
    let mut unsupported: Vec<UnsupportedResource> = Vec::new();
    let mut unsupported_keys: HashSet<String> = HashSet::new();

    loop {
        let before = reader.buffer_position() as usize;
        let (event, ns) = {
            let (resolved, event) = reader
                .read_resolved_event()
                .map_err(|e| XamlError::Malformed(e.to_string()))?;
            let ns = resolve_ns(resolved)?;
            (event, ns)
        };
        let after = reader.buffer_position() as usize;

        match event {
            Event::Decl(decl) => {
                if root_seen {
                    return Err(XamlError::Malformed("XML declaration after root element".into()));
                }
                let version = decl
                    .version()
                    .map_err(|e| XamlError::Malformed(e.to_string()))?;
                if version.as_ref() != "1.0" {
                    return Err(XamlError::UnsupportedXmlVersion);
                }
                if let Some(enc) = decl.encoding() {
                    let enc = enc.map_err(|e| XamlError::Malformed(e.to_string()))?;
                    if !enc.eq_ignore_ascii_case("utf-8") && !enc.eq_ignore_ascii_case("utf8") {
                        return Err(XamlError::UnsupportedEncoding);
                    }
                }
            }
            Event::DocType(_) => return Err(XamlError::DoctypeNotAllowed),
            Event::Start(start) => {
                if stack.is_empty() && root_seen {
                    return Err(XamlError::Malformed("multiple root elements".into()));
                }
                if stack.len() >= MAX_DEPTH {
                    return Err(XamlError::TooDeep);
                }
                if active_candidate(&mut stack).is_some() {
                    if let Some(cand) = active_candidate(&mut stack) {
                        cand.complex = true;
                    }
                }
                let local = start.local_name().into_inner().to_string();
                let parent_preserve = stack.last().map(|f| f.preserve).unwrap_or(false);
                let attrs = parse_attrs(&reader, &start)?;
                let preserve = attrs.xml_space.unwrap_or(parent_preserve);
                let depth = stack.len();

                if depth == 0 {
                    validate_root(ns.as_deref(), &local)?;
                    root_seen = true;
                    stack.push(Frame {
                        kind: FrameKind::Root,
                        preserve,
                        candidate: None,
                    });
                } else if depth == 1 {
                    let is_string = ns
                        .as_deref()
                        .map(|uri| is_string_type(uri, &local))
                        .unwrap_or(false);
                    track_key(&attrs, &mut seen_keys, is_string)?;
                    if is_string {
                        let (key, key_reason) = match attrs.x_key {
                            Some(KeyParse::Literal(k)) => (Some(k), None),
                            Some(KeyParse::Dynamic) => {
                                (None, Some("dynamic x:Key values are not supported".to_string()))
                            }
                            Some(KeyParse::Invalid(r)) => (None, Some(r)),
                            None => (None, Some("missing x:Key".to_string())),
                        };
                        stack.push(Frame {
                            kind: FrameKind::Candidate,
                            preserve,
                            candidate: Some(Candidate {
                                key,
                                key_reason,
                                content_start: after,
                                preserve,
                                text: String::new(),
                                complex: false,
                            }),
                        });
                    } else {
                        stack.push(Frame {
                            kind: FrameKind::Other,
                            preserve,
                            candidate: None,
                        });
                    }
                } else {
                    stack.push(Frame {
                        kind: FrameKind::Other,
                        preserve,
                        candidate: None,
                    });
                }
            }
            Event::Empty(start) => {
                if stack.is_empty() && root_seen {
                    return Err(XamlError::Malformed("multiple root elements".into()));
                }
                if active_candidate(&mut stack).is_some() {
                    if let Some(cand) = active_candidate(&mut stack) {
                        cand.complex = true;
                    }
                }
                let local = start.local_name().into_inner().to_string();
                let parent_preserve = stack.last().map(|f| f.preserve).unwrap_or(false);
                let attrs = parse_attrs(&reader, &start)?;
                let depth = stack.len();
                let is_string = ns
                    .as_deref()
                    .map(|uri| is_string_type(uri, &local))
                    .unwrap_or(false);

                if depth == 0 {
                    validate_root(ns.as_deref(), &local)?;
                    root_seen = true;
                    root_closed = true;
                } else if depth == 1 {
                    track_key(&attrs, &mut seen_keys, is_string)?;
                    if is_string {
                        let (key, reason) = match attrs.x_key {
                            Some(KeyParse::Literal(k)) => {
                                unsupported_keys.insert(k.clone());
                                (Some(k), "empty string resource".to_string())
                            }
                            Some(KeyParse::Dynamic) => {
                                (None, "dynamic x:Key values are not supported".to_string())
                            }
                            Some(KeyParse::Invalid(r)) => (None, r),
                            None => (None, "missing x:Key".to_string()),
                        };
                        if let Some(k) = &key {
                            unsupported_keys.insert(k.clone());
                        }
                        unsupported.push(UnsupportedResource { key, reason });
                    }
                }
                let _ = parent_preserve;
            }
            Event::Text(text) => {
                let content = text.xml_content(XmlVersion::Explicit1_0);
                if stack.is_empty() {
                    if !content.trim().is_empty() {
                        return Err(XamlError::Malformed("text outside root element".into()));
                    }
                } else if let Some(cand) = active_candidate(&mut stack) {
                    cand.text.push_str(&content);
                }
            }
            Event::CData(cdata) => {
                let content = cdata.xml_content(XmlVersion::Explicit1_0);
                if let Some(cand) = active_candidate(&mut stack) {
                    cand.text.push_str(&content);
                }
            }
            Event::GeneralRef(reference) => {
                let char_ref = reference
                    .resolve_char_ref()
                    .map_err(|e| XamlError::Malformed(e.to_string()))?;
                if let Some(cand) = active_candidate(&mut stack) {
                    if let Some(ch) = char_ref {
                        cand.text.push(ch);
                    } else {
                        let name = reference.xml10_content();
                        let Some(resolved) = quick_xml::escape::resolve_predefined_entity(&name) else {
                            return Err(XamlError::UnknownEntity(name.to_string()));
                        };
                        cand.text.push_str(resolved);
                    }
                }
            }
            Event::Comment(_) | Event::PI(_) => {
                if let Some(cand) = active_candidate(&mut stack) {
                    cand.complex = true;
                }
            }
            Event::End(_) => {
                if stack.is_empty() {
                    return Err(XamlError::Malformed("unexpected closing tag".into()));
                }
                let frame = stack.pop().expect("checked non-empty");
                match frame.kind {
                    FrameKind::Candidate => {
                        let cand = frame.candidate.expect("candidate frame has state");
                        finalize_candidate(
                            cand,
                            before,
                            bom_len,
                            eol_crlf,
                            &mut editable,
                            &mut unsupported,
                            &mut unsupported_keys,
                        );
                    }
                    FrameKind::Root => {
                        root_closed = true;
                    }
                    FrameKind::Other => {}
                }
            }
            Event::Eof => break,
        }

        if editable.len() + unsupported.len() > MAX_UNITS {
            return Err(XamlError::TooManyResources);
        }
    }

    if !stack.is_empty() {
        return Err(XamlError::Malformed("unclosed element at end of file".into()));
    }
    if !root_seen || !root_closed {
        return Err(XamlError::Malformed("missing ResourceDictionary root".into()));
    }

    let mut units = Vec::with_capacity(editable.len());
    let mut spans = Vec::with_capacity(editable.len());
    for (unit, start, end, preserve) in editable {
        units.push(unit.clone());
        spans.push(EditableSpan {
            unit,
            content_start: start,
            content_end: end,
            preserve,
            eol_crlf,
        });
    }

    Ok(DetailedExtraction {
        extraction: Extraction {
            eol_crlf,
            units,
            unsupported,
        },
        spans,
        unsupported_keys,
    })
}

fn strip_utf8_bom(input: &[u8]) -> Result<(usize, &[u8]), XamlError> {
    if input.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Ok((3, &input[3..]));
    }
    if input.starts_with(&[0xFF, 0xFE]) || input.starts_with(&[0xFE, 0xFF]) {
        return Err(XamlError::UnsupportedEncoding);
    }
    Ok((0, input))
}

fn detect_crlf(body: &[u8]) -> bool {
    let mut crlf = 0usize;
    let mut lf = 0usize;
    for (i, b) in body.iter().enumerate() {
        if *b == b'\n' {
            if i > 0 && body[i - 1] == b'\r' {
                crlf += 1;
            } else {
                lf += 1;
            }
        }
    }
    crlf > lf
}

fn resolve_ns(resolved: ResolveResult<'_>) -> Result<Option<String>, XamlError> {
    match resolved {
        ResolveResult::Bound(Namespace(uri)) => Ok(Some(uri.to_string())),
        ResolveResult::Unbound => Ok(None),
        ResolveResult::Unknown(prefix) => Err(XamlError::Malformed(format!(
            "undeclared namespace prefix `{prefix}`"
        ))),
    }
}

fn validate_root(ns: Option<&str>, local: &str) -> Result<(), XamlError> {
    if local != "ResourceDictionary" {
        return Err(XamlError::UnsupportedRoot(local.to_string()));
    }
    match ns {
        Some(WPF_NS) | Some(AVALONIA_NS) => Ok(()),
        Some(other) => Err(XamlError::UnsupportedRoot(format!(
            "{local} in namespace {other}"
        ))),
        None => Err(XamlError::UnsupportedRoot(local.to_string())),
    }
}

fn is_string_type(ns: &str, local: &str) -> bool {
    if local != "String" {
        return false;
    }
    let ns = ns.trim();
    ns == XAML_NS || ns == "clr-namespace:System" || ns.starts_with("clr-namespace:System;")
}

fn parse_attrs(
    reader: &NsReader<&[u8]>,
    start: &BytesStart<'_>,
) -> Result<AttrSummary, XamlError> {
    let mut summary = AttrSummary::default();
    let mut key_seen = false;
    for attr in start.attributes() {
        let attr = attr.map_err(|e| XamlError::Malformed(e.to_string()))?;
        let raw_key = attr.key.into_inner();
        if raw_key == "xmlns" || raw_key.starts_with("xmlns:") {
            continue;
        }
        let normalized = attr
            .normalized_value(XmlVersion::Explicit1_0)
            .map_err(|e| XamlError::Malformed(e.to_string()))?;
        if raw_key == "xml:space" {
            summary.xml_space = Some(match normalized.as_ref() {
                "preserve" => true,
                "default" => false,
                other => {
                    return Err(XamlError::Malformed(format!(
                        "invalid xml:space value `{other}`"
                    )));
                }
            });
            continue;
        }

        let (resolved, local) = reader.resolver().resolve_attribute(attr.key);
        if let ResolveResult::Unknown(prefix) = resolved {
            return Err(XamlError::Malformed(format!(
                "undeclared attribute prefix `{prefix}`"
            )));
        }
        let is_x_key = matches!(
            resolved,
            ResolveResult::Bound(Namespace(uri)) if uri == XAML_NS
        ) && local.into_inner() == "Key";
        if is_x_key {
            if key_seen {
                return Err(XamlError::Malformed("multiple x:Key attributes".into()));
            }
            key_seen = true;
            let value = normalized.into_owned();
            if value.starts_with('{') && !value.starts_with("{}") {
                summary.x_key = Some(KeyParse::Dynamic);
            } else {
                let value = value.strip_prefix("{}").unwrap_or(&value).to_string();
                if value.is_empty()
                    || value.chars().count() > MAX_KEY_CHARS
                    || value.chars().any(|c| c.is_control())
                {
                    summary.x_key = Some(KeyParse::Invalid(
                        "x:Key must be 1-1024 printable characters".into(),
                    ));
                } else {
                    summary.x_key = Some(KeyParse::Literal(value));
                }
            }
        }
    }
    Ok(summary)
}

fn track_key(
    attrs: &AttrSummary,
    seen_keys: &mut HashSet<String>,
    is_string: bool,
) -> Result<(), XamlError> {
    if let Some(KeyParse::Literal(key)) = &attrs.x_key {
        if !seen_keys.insert(key.clone()) {
            return Err(XamlError::DuplicateKey(key.clone()));
        }
    }
    let _ = is_string;
    Ok(())
}

fn active_candidate(stack: &mut [Frame]) -> Option<&mut Candidate> {
    if stack.len() < 2 {
        return None;
    }
    let frame = stack.get_mut(1)?;
    if frame.kind != FrameKind::Candidate {
        return None;
    }
    frame.candidate.as_mut()
}

fn finalize_candidate(
    cand: Candidate,
    content_end: usize,
    bom_len: usize,
    eol_crlf: bool,
    editable: &mut Vec<(ExtractedUnit, usize, usize, bool)>,
    unsupported: &mut Vec<UnsupportedResource>,
    unsupported_keys: &mut HashSet<String>,
) {
    if content_end < cand.content_start {
        unsupported.push(UnsupportedResource {
            key: cand.key,
            reason: "invalid content span".into(),
        });
        return;
    }
    let Some(key) = cand.key else {
        unsupported.push(UnsupportedResource {
            key: None,
            reason: cand
                .key_reason
                .unwrap_or_else(|| "missing x:Key".to_string()),
        });
        return;
    };
    if cand.complex {
        unsupported_keys.insert(key.clone());
        unsupported.push(UnsupportedResource {
            key: Some(key),
            reason: "string content contains nested markup, comments, or instructions".into(),
        });
        return;
    }

    let raw_logical = cand.text;
    let logical = if raw_logical.starts_with("{}") {
        raw_logical[2..].to_string()
    } else if raw_logical.starts_with('{') {
        unsupported_keys.insert(key.clone());
        unsupported.push(UnsupportedResource {
            key: Some(key),
            reason: "markup extension values are not translatable".into(),
        });
        return;
    } else {
        raw_logical
    };

    if logical.is_empty() {
        unsupported_keys.insert(key.clone());
        unsupported.push(UnsupportedResource {
            key: Some(key),
            reason: "empty string resource".into(),
        });
        return;
    }
    if logical.chars().count() > MAX_VALUE_CHARS {
        unsupported_keys.insert(key.clone());
        unsupported.push(UnsupportedResource {
            key: Some(key),
            reason: format!("string resource exceeds {MAX_VALUE_CHARS} characters"),
        });
        return;
    }
    if !cand.preserve && !whitespace_safe(&logical) {
        unsupported_keys.insert(key.clone());
        unsupported.push(UnsupportedResource {
            key: Some(key),
            reason: "whitespace is not preserved; add xml:space=\"preserve\" to edit this resource"
                .into(),
        });
        return;
    }
    if logical.chars().any(|c| !is_xml_char(c)) {
        unsupported_keys.insert(key.clone());
        unsupported.push(UnsupportedResource {
            key: Some(key),
            reason: "string contains XML-incompatible characters".into(),
        });
        return;
    }

    let unit = ExtractedUnit {
        key,
        text_hash: hash_text(&logical),
        text: logical,
        preserve_space: cand.preserve,
    };
    let start = cand.content_start + bom_len;
    let end = content_end + bom_len;
    let _ = eol_crlf;
    editable.push((unit, start, end, cand.preserve));
}
