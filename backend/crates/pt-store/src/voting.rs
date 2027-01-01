use std::collections::HashMap;

use pt_domain::voting::CandidateTally;
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct RoundTallies {
    pub candidates: Vec<CandidateTally>,
    pub by_suggestion: HashMap<Uuid, i64>,
    pub participants: i64,
}

pub async fn round_tallies(
    conn: &mut PgConnection,
    round_id: Uuid,
) -> Result<RoundTallies, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT s.id,
               COUNT(v.voter_id) FILTER (
                   WHERE v.invalidated_at IS NULL AND v.voter_id <> s.author_id
               )::bigint AS votes
        FROM suggestions s
        LEFT JOIN votes v ON v.round_id = s.round_id AND v.suggestion_id = s.id
        WHERE s.round_id = $1
          AND s.withdrawn_at IS NULL
          AND s.invalidated_at IS NULL
        GROUP BY s.id, s.author_id
        ORDER BY s.id ASC
        "#,
    )
    .bind(round_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut candidates = Vec::with_capacity(rows.len());
    let mut by_suggestion = HashMap::with_capacity(rows.len());
    for row in rows {
        let id: Uuid = Row::try_get(&row, "id")?;
        let votes: i64 = Row::try_get(&row, "votes")?;
        candidates.push(CandidateTally {
            suggestion_id: id,
            votes,
        });
        by_suggestion.insert(id, votes);
    }

    let participants_row = sqlx::query(
        r#"
        SELECT COUNT(DISTINCT v.voter_id)::bigint AS participants
        FROM votes v
        JOIN suggestions s ON s.id = v.suggestion_id AND s.round_id = v.round_id
        WHERE v.round_id = $1
          AND v.invalidated_at IS NULL
          AND s.withdrawn_at IS NULL
          AND s.invalidated_at IS NULL
          AND v.voter_id <> s.author_id
        "#,
    )
    .bind(round_id)
    .fetch_one(&mut *conn)
    .await?;
    let participants: i64 = Row::try_get(&participants_row, "participants")?;

    Ok(RoundTallies {
        candidates,
        by_suggestion,
        participants,
    })
}

#[derive(Debug, thiserror::Error)]
pub enum FinalizeError {
    #[error("suggestion is not available for finalization")]
    SuggestionUnavailable,
    #[error("round is not open for finalization")]
    RoundNotActive,
    #[error("the source text changed; this suggestion is stale")]
    StaleSource,
    #[error("the translation unit is orphaned")]
    UnitOrphan,
    #[error("translation unit was not found")]
    UnitNotFound,
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Clone)]
pub struct FinalizeParams {
    pub round_id: Uuid,
    pub suggestion_id: Uuid,
    pub component_id: Uuid,
    pub method: String,
    pub decided_by: Option<Uuid>,
    pub decision_snapshot: Value,
    pub trigger_user: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub struct FinalizeResult {
    pub finalization_id: Uuid,
    pub unit_id: Uuid,
    pub locale: String,
    pub superseded_finalization_id: Option<Uuid>,
    pub export_run_id: Option<Uuid>,
}

pub struct NewFinalization<'a> {
    pub id: Uuid,
    pub unit_id: Uuid,
    pub locale: &'a str,
    pub round_id: Option<Uuid>,
    pub suggestion_id: Option<Uuid>,
    pub text: &'a str,
    pub text_hash: &'a [u8],
    pub base_source_hash: &'a [u8],
    pub base_repo_text_hash: Option<&'a [u8]>,
    pub method: &'a str,
    pub decision_snapshot: Value,
    pub decided_by: Option<Uuid>,
    pub override_of: Option<Uuid>,
}

/// Replaces an active finalization in the order required by the immediate
/// `superseded_by` foreign key: deactivate old, insert new, then link old.
pub async fn replace_active_finalization(
    conn: &mut PgConnection,
    old_id: Option<Uuid>,
    new_finalization: NewFinalization<'_>,
) -> Result<(), sqlx::Error> {
    if let Some(old_id) = old_id {
        sqlx::query(
            r#"
            UPDATE finalizations
            SET superseded_at = now(), superseded_by = NULL
            WHERE id = $1
            "#,
        )
        .bind(old_id)
        .execute(&mut *conn)
        .await?;
    }

    sqlx::query(
        r#"
        INSERT INTO finalizations
            (id, unit_id, locale, round_id, suggestion_id, text, text_hash,
             base_source_hash, base_repo_text_hash, method, decision_snapshot,
             decided_by, override_of)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
        "#,
    )
    .bind(new_finalization.id)
    .bind(new_finalization.unit_id)
    .bind(new_finalization.locale)
    .bind(new_finalization.round_id)
    .bind(new_finalization.suggestion_id)
    .bind(new_finalization.text)
    .bind(new_finalization.text_hash)
    .bind(new_finalization.base_source_hash)
    .bind(new_finalization.base_repo_text_hash)
    .bind(new_finalization.method)
    .bind(Json(new_finalization.decision_snapshot))
    .bind(new_finalization.decided_by)
    .bind(new_finalization.override_of)
    .execute(&mut *conn)
    .await?;

    if let Some(old_id) = old_id {
        sqlx::query(
            r#"
            UPDATE finalizations
            SET superseded_by = $2
            WHERE id = $1
            "#,
        )
        .bind(old_id)
        .bind(new_finalization.id)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub async fn finalize_suggestion(
    conn: &mut PgConnection,
    params: FinalizeParams,
) -> Result<FinalizeResult, FinalizeError> {
    let anchor = sqlx::query(
        r#"
        SELECT r.unit_id
        FROM suggestions s
        JOIN rounds r ON r.id = s.round_id
        WHERE s.id = $1
          AND s.round_id = $2
          AND s.withdrawn_at IS NULL
          AND s.invalidated_at IS NULL
        "#,
    )
    .bind(&params.suggestion_id)
    .bind(&params.round_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(FinalizeError::SuggestionUnavailable)?;
    let unit_id: Uuid = Row::try_get(&anchor, "unit_id")?;

    // Lock order is unit -> round everywhere to avoid deadlocks with suggestion creation.
    let unit_row = sqlx::query(
        r#"
        SELECT status, source_hash
        FROM units
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(unit_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(FinalizeError::UnitNotFound)?;
    let unit_status: String = Row::try_get(&unit_row, "status")?;
    let current_source_hash: Vec<u8> = Row::try_get(&unit_row, "source_hash")?;
    if unit_status != "active" {
        return Err(FinalizeError::UnitOrphan);
    }

    let row = sqlx::query(
        r#"
        SELECT s.text,
               s.text_hash,
               s.base_source_hash,
               r.locale,
               r.mode,
               r.state,
               r.min_votes,
               r.min_participants,
               r.closes_at
        FROM suggestions s
        JOIN rounds r ON r.id = s.round_id
        WHERE s.id = $1
          AND s.round_id = $2
          AND s.withdrawn_at IS NULL
          AND s.invalidated_at IS NULL
        FOR UPDATE OF r
        "#,
    )
    .bind(&params.suggestion_id)
    .bind(&params.round_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(FinalizeError::SuggestionUnavailable)?;

    let text: String = Row::try_get(&row, "text")?;
    let text_hash: Vec<u8> = Row::try_get(&row, "text_hash")?;
    let suggestion_base_source_hash: Vec<u8> = Row::try_get(&row, "base_source_hash")?;
    let locale: String = Row::try_get(&row, "locale")?;
    let state: String = Row::try_get(&row, "state")?;
    if state != "open" && state != "manual_review" {
        return Err(FinalizeError::RoundNotActive);
    }
    if current_source_hash != suggestion_base_source_hash {
        return Err(FinalizeError::StaleSource);
    }

    let baseline_row = sqlx::query(
        "SELECT text_hash FROM repo_baselines WHERE unit_id = $1 AND locale = $2",
    )
    .bind(unit_id)
    .bind(&locale)
    .fetch_optional(&mut *conn)
    .await?;
    let base_repo_text_hash: Option<Vec<u8>> = match baseline_row {
        Some(ref row) => Some(Row::try_get(row, "text_hash")?),
        None => None,
    };

    let old_row = sqlx::query(
        r#"
        SELECT id
        FROM finalizations
        WHERE unit_id = $1 AND locale = $2
          AND superseded_at IS NULL AND revoked_at IS NULL
        LIMIT 1
        FOR UPDATE
        "#,
    )
    .bind(unit_id)
    .bind(&locale)
    .fetch_optional(&mut *conn)
    .await?;
    let superseded_id: Option<Uuid> = match old_row {
        Some(ref row) => Some(Row::try_get(row, "id")?),
        None => None,
    };

    let finalization_id = pt_domain::new_id();
    replace_active_finalization(
        conn,
        superseded_id,
        NewFinalization {
            id: finalization_id,
            unit_id,
            locale: &locale,
            round_id: Some(params.round_id),
            suggestion_id: Some(params.suggestion_id),
            text: &text,
            text_hash: &text_hash,
            base_source_hash: &current_source_hash,
            base_repo_text_hash: base_repo_text_hash.as_deref(),
            method: &params.method,
            decision_snapshot: params.decision_snapshot,
            decided_by: params.decided_by,
            override_of: superseded_id,
        },
    )
    .await?;

    sqlx::query(
        r#"
        UPDATE rounds
        SET state = 'finalized', closed_at = now(), updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(params.round_id)
    .execute(&mut *conn)
    .await?;

    sqlx::query(
        r#"
        UPDATE sync_conflicts
        SET resolved_at = now(), resolved_by = $3, resolution = 'reapply_final'
        WHERE unit_id = $1 AND locale = $2 AND resolved_at IS NULL
        "#,
    )
    .bind(unit_id)
    .bind(&locale)
    .bind(params.decided_by)
    .execute(&mut *conn)
    .await?;

    let export_run_id = match crate::sync_queue::enqueue_sync_run(
        conn,
        params.component_id,
        "export",
        params.trigger_user.or(params.decided_by),
    )
    .await
    {
        Ok(crate::sync_queue::EnqueueOutcome::Created(run_id)) => Some(run_id),
        Ok(crate::sync_queue::EnqueueOutcome::ExistingActive { .. }) => None,
        Err(crate::sync_queue::EnqueueError::Disabled) => None,
        Err(crate::sync_queue::EnqueueError::NotFound) => None,
        Err(crate::sync_queue::EnqueueError::Database(err)) => {
            return Err(FinalizeError::Database(err));
        }
    };

    Ok(FinalizeResult {
        finalization_id,
        unit_id,
        locale,
        superseded_finalization_id: superseded_id,
        export_run_id,
    })
}
