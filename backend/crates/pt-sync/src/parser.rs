use std::time::{Duration, Instant};

use pt_domain::new_id;
use pt_store::sqlx::types::Json;
use pt_store::sqlx::{PgPool, Row};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

pub const MAX_XAML_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum ParserError {
    #[error("parser job failed: {0}")]
    Failed(String),
    #[error("parser job timed out")]
    Timeout,
    #[error("parser returned an invalid response: {0}")]
    InvalidResponse(String),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedUnitDto {
    pub key: String,
    pub text: String,
    pub text_hash: String,
    pub preserve_space: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct ExtractionDto {
    pub eol_crlf: bool,
    pub units: Vec<ExtractedUnitDto>,
    pub unsupported: Vec<Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplacementDto {
    pub key: String,
    pub expected_text_hash: String,
    pub new_text: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct RenderConflictDto {
    pub key: String,
    pub reason: String,
    pub current_text_hash: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderReportDto {
    pub applied: Vec<String>,
    pub conflicts: Vec<RenderConflictDto>,
}

async fn parser_call(
    pool: &PgPool,
    kind: &str,
    payload: Value,
    input: Vec<u8>,
) -> Result<(Value, Option<Vec<u8>>), ParserError> {
    if input.len() > MAX_XAML_BYTES {
        return Err(ParserError::InvalidResponse(
            "parser input exceeds 2 MiB".into(),
        ));
    }
    let job_id = new_id();
    pt_store::sqlx::query(
        r#"
        INSERT INTO parser_jobs (id, kind, payload, input, status)
        VALUES ($1, $2, $3, $4, 'queued')
        "#,
    )
    .bind(job_id)
    .bind(kind)
    .bind(Json(payload))
    .bind(&input)
    .execute(pool)
    .await?;

    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let row = pt_store::sqlx::query(
            "SELECT status, result, output, error FROM parser_jobs WHERE id = $1",
        )
        .bind(job_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| ParserError::Failed("parser job disappeared".into()))?;
        let status: String = Row::try_get(&row, "status")?;
        match status.as_str() {
            "done" => {
                let result: Option<Json<Value>> = Row::try_get(&row, "result")?;
                let output: Option<Vec<u8>> = Row::try_get(&row, "output")?;
                let _ = pt_store::sqlx::query("DELETE FROM parser_jobs WHERE id = $1")
                    .bind(job_id)
                    .execute(pool)
                    .await;
                let result = result
                    .map(|j| j.0)
                    .ok_or_else(|| ParserError::InvalidResponse("missing parser result".into()))?;
                return Ok((result, output));
            }
            "failed" => {
                let error: Option<Json<Value>> = Row::try_get(&row, "error")?;
                let _ = pt_store::sqlx::query("DELETE FROM parser_jobs WHERE id = $1")
                    .bind(job_id)
                    .execute(pool)
                    .await;
                let msg = error
                    .and_then(|e| {
                        let code = e.0.get("code").and_then(Value::as_str).unwrap_or("parser_error");
                        let message = e.0.get("message").and_then(Value::as_str).unwrap_or("unknown parser error");
                        Some(format!("{code}: {message}"))
                    })
                    .unwrap_or_else(|| "unknown parser error".into());
                return Err(ParserError::Failed(msg));
            }
            _ => {}
        }
        if Instant::now() >= deadline {
            return Err(ParserError::Timeout);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

pub async fn extract_xaml(pool: &PgPool, input: Vec<u8>) -> Result<ExtractionDto, ParserError> {
    let (result, _) = parser_call(pool, "extract", json!({}), input).await?;
    serde_json::from_value::<ExtractionDto>(result)
        .map_err(|e| ParserError::InvalidResponse(e.to_string()))
}

pub async fn render_xaml(
    pool: &PgPool,
    input: Vec<u8>,
    replacements: Vec<ReplacementDto>,
) -> Result<(RenderReportDto, Vec<u8>), ParserError> {
    let (result, output) = parser_call(
        pool,
        "render",
        json!({"replacements": replacements}),
        input,
    )
    .await?;
    let report = serde_json::from_value::<RenderReportDto>(result)
        .map_err(|e| ParserError::InvalidResponse(e.to_string()))?;
    let output =
        output.ok_or_else(|| ParserError::InvalidResponse("missing rendered file bytes".into()))?;
    Ok((report, output))
}
