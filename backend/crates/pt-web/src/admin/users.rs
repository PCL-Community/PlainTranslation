use axum::Json;
use axum::extract::{Extension, Query, State};
use pt_store::sqlx::Row;
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::access::{Freshness, ensure_platform_admin, load_snapshot};
use crate::auth::AuthSession;
use crate::error::ApiError;
use crate::helpers::{ok_json, ts_opt, ts_string};
use crate::state::AppState;
use crate::translation::common::like_pattern;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSearchQuery {
    search: Option<String>,
}

pub async fn admin_list_users(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Query(query): Query<UserSearchQuery>,
) -> Result<Json<Value>, ApiError> {
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    ensure_platform_admin(&snapshot, Freshness::Read)?;
    let search = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    if let Some(s) = search {
        if s.chars().count() > 100 {
            return Err(ApiError::bad_request("search query is too long"));
        }
    }
    let pattern = search.map(like_pattern);
    let rows = pt_store::sqlx::query(
        r#"
        SELECT id, github_id, github_login, display_name, account_created_at,
               primary_email_domain, email_verified, facts_status, facts_synced_at
        FROM users
        WHERE ($1::text IS NULL OR github_login ILIKE $1 ESCAPE '\' OR display_name ILIKE $1 ESCAPE '\')
        ORDER BY github_login ASC
        LIMIT 200
        "#,
    )
    .bind(&pattern)
    .fetch_all(&state.pool)
    .await?;

    let mut users = Vec::with_capacity(rows.len());
    for row in rows {
        let user_id: Uuid = Row::try_get(&row, "id")?;
        let org_rows = pt_store::sqlx::query(
            "SELECT org_id, org_login FROM github_org_memberships WHERE user_id = $1 ORDER BY org_login ASC",
        )
        .bind(user_id)
        .fetch_all(&state.pool)
        .await?;
        let team_rows = pt_store::sqlx::query(
            "SELECT org_id, team_id, team_slug FROM github_team_memberships WHERE user_id = $1 ORDER BY team_slug ASC",
        )
        .bind(user_id)
        .fetch_all(&state.pool)
        .await?;
        let orgs: Vec<Value> = org_rows
            .iter()
            .map(|o| {
                Ok(json!({
                    "orgId": Row::try_get::<i64, _>(o, "org_id")?,
                    "login": Row::try_get::<String, _>(o, "org_login")?,
                }))
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?;
        let teams: Vec<Value> = team_rows
            .iter()
            .map(|t| {
                Ok(json!({
                    "orgId": Row::try_get::<i64, _>(t, "org_id")?,
                    "teamId": Row::try_get::<i64, _>(t, "team_id")?,
                    "slug": Row::try_get::<String, _>(t, "team_slug")?,
                }))
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?;
        let account_created_at: OffsetDateTime = Row::try_get(&row, "account_created_at")?;
        let facts_synced_at: Option<OffsetDateTime> = Row::try_get(&row, "facts_synced_at")?;
        users.push(json!({
            "id": user_id,
            "githubId": Row::try_get::<i64, _>(&row, "github_id")?,
            "githubLogin": Row::try_get::<String, _>(&row, "github_login")?,
            "displayName": Row::try_get::<Option<String>, _>(&row, "display_name")?,
            "accountCreatedAt": ts_string(account_created_at),
            "primaryEmailDomain": Row::try_get::<Option<String>, _>(&row, "primary_email_domain")?,
            "emailVerified": Row::try_get::<bool, _>(&row, "email_verified")?,
            "factsStatus": Row::try_get::<String, _>(&row, "facts_status")?,
            "factsSyncedAt": ts_opt(facts_synced_at),
            "orgs": orgs,
            "teams": teams,
        }));
    }
    Ok(ok_json(json!({"users": users})))
}
