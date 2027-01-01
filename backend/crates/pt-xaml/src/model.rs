use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_DEPTH: usize = 256;
pub const MAX_UNITS: usize = 50_000;
pub const MAX_KEY_CHARS: usize = 1024;
pub const MAX_VALUE_CHARS: usize = 20_000;

#[derive(Debug, Error)]
pub enum XamlError {
    #[error("XAML file exceeds the {MAX_FILE_BYTES} byte limit")]
    TooLarge,
    #[error("XAML file is not valid UTF-8")]
    InvalidUtf8,
    #[error("only UTF-8 XAML files are supported")]
    UnsupportedEncoding,
    #[error("XML 1.0 is required")]
    UnsupportedXmlVersion,
    #[error("DOCTYPE and entity declarations are not allowed")]
    DoctypeNotAllowed,
    #[error("malformed XML: {0}")]
    Malformed(String),
    #[error("unsupported root element: {0}")]
    UnsupportedRoot(String),
    #[error("duplicate x:Key `{0}`")]
    DuplicateKey(String),
    #[error("XAML nesting exceeds the depth limit")]
    TooDeep,
    #[error("XAML resource count exceeds the limit")]
    TooManyResources,
    #[error("unknown entity reference `&{0};`")]
    UnknownEntity(String),
    #[error("invalid replacement request: {0}")]
    InvalidReplacement(String),
    #[error("render invariant failed: {0}")]
    Invariant(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedUnit {
    pub key: String,
    pub text: String,
    pub text_hash: String,
    pub preserve_space: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UnsupportedResource {
    pub key: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Extraction {
    pub eol_crlf: bool,
    pub units: Vec<ExtractedUnit>,
    pub unsupported: Vec<UnsupportedResource>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Replacement {
    pub key: String,
    pub expected_text_hash: String,
    pub new_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RenderConflict {
    pub key: String,
    pub reason: String,
    pub current_text_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RenderReport {
    pub applied: Vec<String>,
    pub conflicts: Vec<RenderConflict>,
}

pub struct RenderOutput {
    pub rendered: Vec<u8>,
    pub report: RenderReport,
}
