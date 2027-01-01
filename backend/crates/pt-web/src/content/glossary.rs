use std::collections::HashSet;

use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use pt_domain::locale::canonicalize_locale;
use pt_domain::new_id;
use pt_store::sqlx::postgres::PgRow;
use pt_store::sqlx::{PgPool, Row};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use super::validation::{normalize_plain, normalize_single_line};
use crate::access::{Freshness, ProjectCaps, require_project_caps};
use crate::auth::{AuthSession, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{
    AuditEntry, RequestContext, audit, check_idempotency, idempotency_key, ok_json, request_hash,
    store_idempotency, ts_string,
};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlossaryTranslationInput {
    locale: String,
    translation: String,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateGlossaryTermRequest {
    source_term: String,
    case_sensitive: Option<bool>,
    do_not_translate: Option<bool>,
    note: Option<String>,
    translations: Option<Vec<GlossaryTranslationInput>>,
}

#[derive(Serialize)]
struct GlossaryHash<'a> {
    project_id: Uuid,
    source_term: &'a str,
    case_sensitive: bool,
    do_not_translate: bool,
    note: &'a str,
    translations: &'a [(String, String, String)],
}

async fn allowed_glossary_locales(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<HashSet<String>, ApiError> {
    let rows = pt_store::sqlx::query(
        r#"
        SELECT pl.locale
        FROM project_locales pl
        JOIN projects p ON p.id = pl.project_id
        WHERE pl.project_id = $1 AND pl.locale <> p.source_locale
        "#,
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    let mut out = HashSet::with_capacity(rows.len());
    for row in rows {
        out.insert(Row::try_get::<String, _>(&row, "locale")?);
    }
    Ok(out)
}

fn validate_glossary_translations(
    inputs: &[GlossaryTranslationInput],
    allowed: &HashSet<String>,
) -> Result<Vec<(String, String, String)>, ApiError> {
    if inputs.len() > 64 {
        return Err(ApiError::unprocessable(
            "invalid_translations",
            "at most 64 glossary translations are allowed",
        ));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(inputs.len());
    for input in inputs {
        let locale = canonicalize_locale(&input.locale)
            .map_err(|_| ApiError::unprocessable("invalid_locale", "invalid locale tag"))?;
        if !allowed.contains(&locale) {
            return Err(ApiError::unprocessable(
                "unknown_locale",
                format!("locale {locale} is not a translatable language of this project"),
            ));
        }
        if !seen.insert(locale.clone()) {
            return Err(ApiError::unprocessable(
                "duplicate_locale",
                format!("locale {locale} appears more than once"),
            ));
        }
        let translation = normalize_single_line(&input.translation, "translation", 500)?;
        let note = match input.note.as_deref() {
            Some(v) => normalize_plain(v, "note", 2000, true)?,
            None => String::new(),
        };
        out.push((locale, translation, note));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

async fn glossary_translations_json(pool: &PgPool, term_id: Uuid) -> Result<Vec<Value>, ApiError> {
    let rows = pt_store::sqlx::query(
        "SELECT locale, translation, note FROM glossary_translations WHERE term_id = $1 ORDER BY locale ASC",
    )
    .bind(term_id)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(json!({
            "locale": Row::try_get::<String, _>(&row, "locale")?,
            "translation": Row::try_get::<String, _>(&row, "translation")?,
            "note": Row::try_get::<String, _>(&row, "note")?,
        }));
    }
    Ok(out)
}

fn glossary_row_json(row: &PgRow, translations: Vec<Value>) -> Result<Value, sqlx::Error> {
    let created_at: OffsetDateTime = Row::try_get(row, "created_at")?;
    let updated_at: OffsetDateTime = Row::try_get(row, "updated_at")?;
    Ok(json!({
        "id": Row::try_get::<Uuid, _>(row, "id")?,
        "projectId": Row::try_get::<Uuid, _>(row, "project_id")?,
        "sourceTerm": Row::try_get::<String, _>(row, "source_term")?,
        "caseSensitive": Row::try_get::<bool, _>(row, "case_sensitive")?,
        "doNotTranslate": Row::try_get::<bool, _>(row, "do_not_translate")?,
        "note": Row::try_get::<String, _>(row, "note")?,
        "createdAt": ts_string(created_at),
        "updatedAt": ts_string(updated_at),
        "translations": translations,
    }))
}

async fn fetch_glossary_term(pool: &PgPool, term_id: Uuid) -> Result<Value, ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT id, project_id, source_term, case_sensitive, do_not_translate, note,
               created_at, updated_at
        FROM glossary_terms
        WHERE id = $1
        "#,
    )
    .bind(term_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let translations = glossary_translations_json(pool, term_id).await?;
    Ok(glossary_row_json(&row, translations)?)
}

pub async fn list_glossary(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let (_caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Read).await?;
    let rows = pt_store::sqlx::query(
        r#"
        SELECT id, project_id, source_term, case_sensitive, do_not_translate, note,
               created_at, updated_at
        FROM glossary_terms
        WHERE project_id = $1
        ORDER BY lower(source_term) ASC, id ASC
        "#,
    )
    .bind(project_id)
    .fetch_all(&state.pool)
    .await?;
    let mut terms = Vec::with_capacity(rows.len());
    for row in rows {
        let id: Uuid = Row::try_get(&row, "id")?;
        let translations = glossary_translations_json(&state.pool, id).await?;
        terms.push(glossary_row_json(&row, translations)?);
    }
    Ok(ok_json(json!({"terms": terms})))
}

pub async fn create_glossary_term(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(project_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<CreateGlossaryTermRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Write).await?;
    if !caps.can_review {
        return Err(ApiError::forbidden("reviewer access required"));
    }
    let key = idempotency_key(&headers)?;
    let route = format!("POST /projects/{project_id}/glossary");

    let source_term = normalize_single_line(&req.source_term, "sourceTerm", 500)?;
    let case_sensitive = req.case_sensitive.unwrap_or(false);
    let do_not_translate = req.do_not_translate.unwrap_or(false);
    let note = match req.note.as_deref() {
        Some(v) => normalize_plain(v, "note", 4000, true)?,
        None => String::new(),
    };
    let allowed = allowed_glossary_locales(&state.pool, project_id).await?;
    let translations =
        validate_glossary_translations(req.translations.as_deref().unwrap_or(&[]), &allowed)?;
    let hash = request_hash(&GlossaryHash {
        project_id,
        source_term: &source_term,
        case_sensitive,
        do_not_translate,
        note: &note,
        translations: &translations,
    })?;

    let mut tx = state.pool.begin().await?;
    if let Some((_status, Some(term_id))) =
        check_idempotency(&mut tx, auth.user_id, &route, &key, &hash).await?
    {
        tx.commit().await?;
        let term = fetch_glossary_term(&state.pool, term_id).await?;
        return Ok((StatusCode::CREATED, Json(json!({"data": term}))));
    }
    let term_id = new_id();
    pt_store::sqlx::query(
        r#"
        INSERT INTO glossary_terms
            (id, project_id, source_term, case_sensitive, do_not_translate, note, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(term_id)
    .bind(project_id)
    .bind(&source_term)
    .bind(case_sensitive)
    .bind(do_not_translate)
    .bind(&note)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    for (locale, translation, tnote) in &translations {
        pt_store::sqlx::query(
            "INSERT INTO glossary_translations (term_id, locale, translation, note) VALUES ($1, $2, $3, $4)",
        )
        .bind(term_id)
        .bind(locale)
        .bind(translation)
        .bind(tnote)
        .execute(&mut *tx)
        .await?;
    }
    store_idempotency(&mut tx, auth.user_id, &route, &key, &hash, 201, Some(term_id)).await?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "glossary.create",
            target_type: "glossary_term",
            target_id: &term_id.to_string(),
            outcome: "ok",
            metadata: json!({"projectId": project_id}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    let term = fetch_glossary_term(&state.pool, term_id).await?;
    Ok((StatusCode::CREATED, Json(json!({"data": term}))))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateGlossaryTermRequest {
    source_term: Option<String>,
    case_sensitive: Option<bool>,
    do_not_translate: Option<bool>,
    note: Option<String>,
    translations: Option<Vec<GlossaryTranslationInput>>,
}

async fn term_context(
    pool: &PgPool,
    user_id: Uuid,
    term_id: Uuid,
    freshness: Freshness,
) -> Result<(Uuid, ProjectCaps), ApiError> {
    let row = pt_store::sqlx::query("SELECT project_id FROM glossary_terms WHERE id = $1")
        .bind(term_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let project_id: Uuid = Row::try_get(&row, "project_id")?;
    let (caps, _) = require_project_caps(pool, user_id, project_id, freshness).await?;
    Ok((project_id, caps))
}

pub async fn update_glossary_term(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(term_id): Path<Uuid>,
    Json(req): Json<UpdateGlossaryTermRequest>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (project_id, caps) =
        term_context(&state.pool, auth.user_id, term_id, Freshness::Write).await?;
    if !caps.can_review {
        return Err(ApiError::forbidden("reviewer access required"));
    }
    let current = pt_store::sqlx::query(
        r#"
        SELECT source_term, case_sensitive, do_not_translate, note
        FROM glossary_terms
        WHERE id = $1
        "#,
    )
    .bind(term_id)
    .fetch_one(&state.pool)
    .await?;
    let source_term = match req.source_term {
        Some(v) => normalize_single_line(&v, "sourceTerm", 500)?,
        None => Row::try_get(&current, "source_term")?,
    };
    let case_sensitive = req
        .case_sensitive
        .unwrap_or(Row::try_get(&current, "case_sensitive")?);
    let do_not_translate = req
        .do_not_translate
        .unwrap_or(Row::try_get(&current, "do_not_translate")?);
    let note = match req.note {
        Some(v) => normalize_plain(&v, "note", 4000, true)?,
        None => Row::try_get(&current, "note")?,
    };
    let validated_translations = match req.translations {
        Some(inputs) => {
            let allowed = allowed_glossary_locales(&state.pool, project_id).await?;
            Some(validate_glossary_translations(&inputs, &allowed)?)
        }
        None => None,
    };

    let mut tx = state.pool.begin().await?;
    pt_store::sqlx::query(
        r#"
        UPDATE glossary_terms
        SET source_term = $2, case_sensitive = $3, do_not_translate = $4,
            note = $5, updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(term_id)
    .bind(&source_term)
    .bind(case_sensitive)
    .bind(do_not_translate)
    .bind(&note)
    .execute(&mut *tx)
    .await?;
    if let Some(translations) = &validated_translations {
        pt_store::sqlx::query("DELETE FROM glossary_translations WHERE term_id = $1")
            .bind(term_id)
            .execute(&mut *tx)
            .await?;
        for (locale, translation, tnote) in translations {
            pt_store::sqlx::query(
                "INSERT INTO glossary_translations (term_id, locale, translation, note) VALUES ($1, $2, $3, $4)",
            )
            .bind(term_id)
            .bind(locale)
            .bind(translation)
            .bind(tnote)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "glossary.update",
            target_type: "glossary_term",
            target_id: &term_id.to_string(),
            outcome: "ok",
            metadata: json!({"projectId": project_id}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    let term = fetch_glossary_term(&state.pool, term_id).await?;
    Ok(ok_json(term))
}

pub async fn delete_glossary_term(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(term_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (project_id, caps) =
        term_context(&state.pool, auth.user_id, term_id, Freshness::Write).await?;
    if !caps.can_review {
        return Err(ApiError::forbidden("reviewer access required"));
    }
    pt_store::sqlx::query("DELETE FROM glossary_terms WHERE id = $1")
        .bind(term_id)
        .execute(&state.pool)
        .await?;
    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "glossary.delete",
            target_type: "glossary_term",
            target_id: &term_id.to_string(),
            outcome: "ok",
            metadata: json!({"projectId": project_id}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    Ok(ok_json(json!({"termId": term_id, "deleted": true})))
}
