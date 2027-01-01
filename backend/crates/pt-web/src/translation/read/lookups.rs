use pt_store::sqlx::{PgPool, Row};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::ApiError;
use crate::helpers::{ts_opt, ts_string};

pub(super) async fn matched_glossary_terms(
    pool: &PgPool,
    project_id: Uuid,
    source_text: &str,
) -> Result<Vec<Value>, ApiError> {
    let rows = pt_store::sqlx::query(
        r#"
        SELECT id, source_term, case_sensitive, do_not_translate, note
        FROM glossary_terms
        WHERE project_id = $1
        ORDER BY lower(source_term) ASC
        LIMIT 500
        "#,
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    let lowered_source = source_text.to_lowercase();
    let mut out = Vec::new();
    for row in rows {
        let source_term: String = Row::try_get(&row, "source_term")?;
        let case_sensitive: bool = Row::try_get(&row, "case_sensitive")?;
        let matched = if case_sensitive {
            source_text.contains(&source_term)
        } else {
            lowered_source.contains(&source_term.to_lowercase())
        };
        if !matched {
            continue;
        }
        let term_id: Uuid = Row::try_get(&row, "id")?;
        let translation_rows = pt_store::sqlx::query(
            "SELECT locale, translation, note FROM glossary_translations WHERE term_id = $1 ORDER BY locale ASC",
        )
        .bind(term_id)
        .fetch_all(pool)
        .await?;
        let translations: Vec<Value> = translation_rows
            .iter()
            .map(|t| {
                Ok(json!({
                    "locale": Row::try_get::<String, _>(t, "locale")?,
                    "translation": Row::try_get::<String, _>(t, "translation")?,
                    "note": Row::try_get::<String, _>(t, "note")?,
                }))
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?;
        let note: String = Row::try_get(&row, "note")?;
        out.push(json!({
            "id": term_id,
            "sourceTerm": source_term,
            "caseSensitive": case_sensitive,
            "doNotTranslate": Row::try_get::<bool, _>(&row, "do_not_translate")?,
            "note": note,
            "translations": translations,
        }));
        if out.len() >= 30 {
            break;
        }
    }
    Ok(out)
}

pub(super) async fn workspace_announcements(
    pool: &PgPool,
    project_id: Uuid,
    component_id: Uuid,
) -> Result<Vec<Value>, ApiError> {
    let rows = pt_store::sqlx::query(
        r#"
        SELECT id, scope, component_id, title, body, pinned, published_at, expires_at
        FROM announcements
        WHERE project_id = $1
          AND archived_at IS NULL
          AND published_at <= now()
          AND (expires_at IS NULL OR expires_at > now())
          AND (scope = 'project' OR (scope = 'component' AND component_id = $2))
        ORDER BY pinned DESC, published_at DESC
        LIMIT 10
        "#,
    )
    .bind(project_id)
    .bind(component_id)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let published_at: OffsetDateTime = Row::try_get(&row, "published_at")?;
        let expires_at: Option<OffsetDateTime> = Row::try_get(&row, "expires_at")?;
        out.push(json!({
            "id": Row::try_get::<Uuid, _>(&row, "id")?,
            "scope": Row::try_get::<String, _>(&row, "scope")?,
            "componentId": Row::try_get::<Option<Uuid>, _>(&row, "component_id")?,
            "title": Row::try_get::<String, _>(&row, "title")?,
            "body": Row::try_get::<String, _>(&row, "body")?,
            "pinned": Row::try_get::<bool, _>(&row, "pinned")?,
            "publishedAt": ts_string(published_at),
            "expiresAt": ts_opt(expires_at),
        }));
    }
    Ok(out)
}
