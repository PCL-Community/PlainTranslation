use axum::Json;
use axum::extract::{Extension, Path, State};
use pt_store::sqlx::Row;
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::access::{Freshness, require_project_caps};
use crate::auth::{AuthSession, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{now, ok_json, rate_limit_user};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PutVoteRequest {
    suggestion_id: Option<Uuid>,
}

pub async fn put_vote(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(round_id): Path<Uuid>,
    Json(req): Json<PutVoteRequest>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let context_row = pt_store::sqlx::query(
        r#"
        SELECT r.unit_id, r.locale, c.project_id
        FROM rounds r
        JOIN units u ON u.id = r.unit_id
        JOIN resource_groups rg ON rg.id = u.resource_group_id
        JOIN components c ON c.id = rg.component_id
        WHERE r.id = $1 AND c.archived_at IS NULL
        "#,
    )
    .bind(round_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let project_id: Uuid = Row::try_get(&context_row, "project_id")?;
    let (caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Write).await?;
    if !caps.can_suggest_vote {
        return Err(ApiError::forbidden("voting access denied"));
    }
    rate_limit_user(
        &state.pool,
        &state.cfg,
        "vote_change",
        auth.user_id,
        240,
        3600,
    )
    .await?;

    let mut tx = state.pool.begin().await?;
    let round = pt_store::sqlx::query(
        r#"
        SELECT r.state, r.mode, r.closes_at, r.unit_id, u.status AS unit_status,
               u.source_hash
        FROM rounds r
        JOIN units u ON u.id = r.unit_id
        WHERE r.id = $1
        FOR UPDATE OF r
        "#,
    )
    .bind(round_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let round_state: String = Row::try_get(&round, "state")?;
    let round_mode: String = Row::try_get(&round, "mode")?;
    let closes_at: Option<OffsetDateTime> = Row::try_get(&round, "closes_at")?;
    let unit_id: Uuid = Row::try_get(&round, "unit_id")?;
    let unit_status: String = Row::try_get(&round, "unit_status")?;
    let source_hash: Vec<u8> = Row::try_get(&round, "source_hash")?;
    if unit_status != "active" {
        return Err(ApiError::conflict(
            "unit_orphaned",
            "this translation unit is orphaned",
        ));
    }
    if round_state != "open"
        || (round_mode == "vote" && closes_at.map(|t| t <= now()).unwrap_or(false))
    {
        return Err(ApiError::conflict(
            "round_closed",
            "votes can no longer be changed in this round",
        ));
    }

    if let Some(suggestion_id) = req.suggestion_id {
        let suggestion = pt_store::sqlx::query(
            r#"
            SELECT author_id, withdrawn_at, invalidated_at, base_source_hash
            FROM suggestions
            WHERE id = $1 AND round_id = $2
            "#,
        )
        .bind(suggestion_id)
        .bind(round_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| {
            ApiError::unprocessable(
                "suggestion_unavailable",
                "suggestion does not belong to this round",
            )
        })?;
        let author_id: Uuid = Row::try_get(&suggestion, "author_id")?;
        let withdrawn_at: Option<OffsetDateTime> = Row::try_get(&suggestion, "withdrawn_at")?;
        let invalidated_at: Option<OffsetDateTime> = Row::try_get(&suggestion, "invalidated_at")?;
        let base_source_hash: Vec<u8> = Row::try_get(&suggestion, "base_source_hash")?;
        if withdrawn_at.is_some() || invalidated_at.is_some() {
            return Err(ApiError::unprocessable(
                "suggestion_unavailable",
                "suggestion is no longer available for voting",
            ));
        }
        if author_id == auth.user_id {
            return Err(ApiError::unprocessable(
                "self_vote_not_allowed",
                "you cannot vote for your own suggestion",
            ));
        }
        if base_source_hash != source_hash {
            return Err(ApiError::conflict(
                "stale_source",
                "this suggestion targets an older source text",
            ));
        }
        let previous_row = pt_store::sqlx::query(
            r#"
            SELECT suggestion_id
            FROM votes
            WHERE round_id = $1 AND voter_id = $2
            FOR UPDATE
            "#,
        )
        .bind(round_id)
        .bind(auth.user_id)
        .fetch_optional(&mut *tx)
        .await?;
        let previous: Option<Uuid> = match previous_row {
            Some(ref row) => Some(Row::try_get(row, "suggestion_id")?),
            None => None,
        };
        if previous == Some(suggestion_id) {
            tx.commit().await?;
            return Ok(ok_json(json!({
                "roundId": round_id,
                "myVoteSuggestionId": suggestion_id,
            })));
        }
        pt_store::sqlx::query(
            r#"
            INSERT INTO votes (round_id, voter_id, suggestion_id, cast_at)
            VALUES ($1, $2, $3, now())
            ON CONFLICT (round_id, voter_id) DO UPDATE
            SET suggestion_id = EXCLUDED.suggestion_id,
                cast_at = now(),
                invalidated_at = NULL,
                invalidated_by = NULL,
                invalidation_reason = NULL
            "#,
        )
        .bind(round_id)
        .bind(auth.user_id)
        .bind(suggestion_id)
        .execute(&mut *tx)
        .await?;
        let action = if previous.is_some() { "switch" } else { "cast" };
        pt_store::sqlx::query(
            r#"
            INSERT INTO vote_events (round_id, voter_id, suggestion_id, action, actor_id)
            VALUES ($1, $2, $3, $4, $2)
            "#,
        )
        .bind(round_id)
        .bind(auth.user_id)
        .bind(suggestion_id)
        .bind(action)
        .execute(&mut *tx)
        .await?;
    } else {
        let deleted = pt_store::sqlx::query(
            r#"
            DELETE FROM votes
            WHERE round_id = $1 AND voter_id = $2
            RETURNING suggestion_id
            "#,
        )
        .bind(round_id)
        .bind(auth.user_id)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(row) = deleted {
            let old_id: Uuid = Row::try_get(&row, "suggestion_id")?;
            pt_store::sqlx::query(
                r#"
                INSERT INTO vote_events (round_id, voter_id, suggestion_id, action, actor_id)
                VALUES ($1, $2, $3, 'retract', $2)
                "#,
            )
            .bind(round_id)
            .bind(auth.user_id)
            .bind(old_id)
            .execute(&mut *tx)
            .await?;
        }
    }
    let _ = unit_id;
    tx.commit().await?;
    Ok(ok_json(json!({
        "roundId": round_id,
        "myVoteSuggestionId": req.suggestion_id,
    })))
}
