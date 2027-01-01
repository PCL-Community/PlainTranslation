use axum::Json;
use axum::extract::{Extension, Path, Query, State};
use pt_store::sqlx::postgres::PgRow;
use pt_store::sqlx::Row;
use pt_store::voting::round_tallies;
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::access::Freshness;
use crate::auth::AuthSession;
use crate::error::ApiError;
use crate::helpers::{now, ok_json, ts_opt, ts_string};
use crate::state::AppState;
use crate::translation::common::{
    FinalRaw, canonical_target_locale, caps_json, compute_status, hex_bytes, load_unit_context,
};

use super::loaders::{load_repo_raw, repo_json};
use super::lookups::{matched_glossary_terms, workspace_announcements};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitDetailQuery {
    target_locale: String,
}

struct FinalRow {
    id: Uuid,
    round_id: Option<Uuid>,
    suggestion_id: Option<Uuid>,
    text: String,
    text_hash: Vec<u8>,
    base_source_hash: Vec<u8>,
    base_repo_text_hash: Option<Vec<u8>>,
    method: String,
    decision_snapshot: Value,
    decided_by: Option<Uuid>,
    created_at: OffsetDateTime,
    pushed_at: Option<OffsetDateTime>,
    pushed_commit_sha: Option<String>,
    override_of: Option<Uuid>,
}

impl FinalRow {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: Row::try_get(row, "id")?,
            round_id: Row::try_get(row, "round_id")?,
            suggestion_id: Row::try_get(row, "suggestion_id")?,
            text: Row::try_get(row, "text")?,
            text_hash: Row::try_get(row, "text_hash")?,
            base_source_hash: Row::try_get(row, "base_source_hash")?,
            base_repo_text_hash: Row::try_get(row, "base_repo_text_hash")?,
            method: Row::try_get(row, "method")?,
            decision_snapshot: {
                let json: pt_store::sqlx::types::Json<Value> =
                    Row::try_get(row, "decision_snapshot")?;
                json.0
            },
            decided_by: Row::try_get(row, "decided_by")?,
            created_at: Row::try_get(row, "created_at")?,
            pushed_at: Row::try_get(row, "pushed_at")?,
            pushed_commit_sha: Row::try_get(row, "pushed_commit_sha")?,
            override_of: Row::try_get(row, "override_of")?,
        })
    }
}

pub async fn get_unit_workspace(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(unit_id): Path<Uuid>,
    Query(query): Query<UnitDetailQuery>,
) -> Result<Json<Value>, ApiError> {
    let target_locale = canonical_target_locale(&query.target_locale).await?;
    let (ctx, caps) =
        load_unit_context(&state.pool, auth.user_id, unit_id, &target_locale, Freshness::Read)
            .await?;

    let mut reference_value: Option<Value> = None;
    if let Some(reference_locale) = &ctx.reference_locale {
        let mut text: Option<String> = None;
        let mut source_kind = "referenceFile";
        if ctx.reference_is_target {
            let final_row = pt_store::sqlx::query(
                r#"
                SELECT text FROM finalizations
                WHERE unit_id = $1 AND locale = $2
                  AND superseded_at IS NULL AND revoked_at IS NULL
                ORDER BY created_at DESC LIMIT 1
                "#,
            )
            .bind(unit_id)
            .bind(reference_locale)
            .fetch_optional(&state.pool)
            .await?;
            if let Some(row) = final_row {
                text = Some(Row::try_get(&row, "text")?);
                source_kind = "platformFinal";
            }
        }
        if text.is_none() {
            let ref_row = pt_store::sqlx::query(
                "SELECT text FROM unit_reference_texts WHERE unit_id = $1 AND locale = $2",
            )
            .bind(unit_id)
            .bind(reference_locale)
            .fetch_optional(&state.pool)
            .await?;
            if let Some(row) = ref_row {
                text = Some(Row::try_get(&row, "text")?);
            }
        }
        if text.is_none() && ctx.reference_is_target {
            let repo = load_repo_raw(&state.pool, unit_id, reference_locale).await?;
            if let Some(repo) = repo.filter(|r| !r.is_fallback) {
                text = Some(repo.text);
                source_kind = "repository";
            }
        }
        if let Some(text) = text {
            reference_value = Some(json!({
                "locale": reference_locale,
                "text": text,
                "source": source_kind,
            }));
        }
    }

    let repo_raw = load_repo_raw(&state.pool, unit_id, &target_locale).await?;

    let final_row = pt_store::sqlx::query(
        r#"
        SELECT id, round_id, suggestion_id, text, text_hash, base_source_hash,
               base_repo_text_hash, method, decision_snapshot, decided_by, created_at,
               pushed_at, pushed_commit_sha, override_of
        FROM finalizations
        WHERE unit_id = $1 AND locale = $2
          AND superseded_at IS NULL AND revoked_at IS NULL
        ORDER BY created_at DESC
        LIMIT 1
        "#,
    )
    .bind(unit_id)
    .bind(&target_locale)
    .fetch_optional(&state.pool)
    .await?;
    let final_row = match final_row {
        Some(row) => Some(FinalRow::from_row(&row)?),
        None => None,
    };
    let final_raw = final_row.as_ref().map(|f| FinalRaw {
        text_hash: f.text_hash.clone(),
        base_source_hash: f.base_source_hash.clone(),
        base_repo_text_hash: f.base_repo_text_hash.clone(),
    });

    let conflict_row = pt_store::sqlx::query(
        r#"
        SELECT id, finalization_id, expected_text_hash, observed_text_hash,
               observed_text, commit_sha, created_at
        FROM sync_conflicts
        WHERE unit_id = $1 AND locale = $2 AND resolved_at IS NULL
        LIMIT 1
        "#,
    )
    .bind(unit_id)
    .bind(&target_locale)
    .fetch_optional(&state.pool)
    .await?;
    let conflict_row_id: Option<Uuid> = match &conflict_row {
        Some(row) => Some(Row::try_get(row, "id")?),
        None => None,
    };

    let round_row = pt_store::sqlx::query(
        r#"
        SELECT id, mode, state, opened_at, closes_at, min_votes, min_participants, closed_at
        FROM rounds
        WHERE unit_id = $1 AND locale = $2 AND state IN ('open', 'manual_review')
        ORDER BY opened_at DESC
        LIMIT 1
        "#,
    )
    .bind(unit_id)
    .bind(&target_locale)
    .fetch_optional(&state.pool)
    .await?;
    let round_active = round_row.is_some();

    let status = compute_status(
        &ctx.unit_status,
        &ctx.source_hash,
        repo_raw.as_ref(),
        final_raw.as_ref(),
        conflict_row_id.is_some(),
        round_active,
    );

    let final_stale = final_row
        .as_ref()
        .map(|f| f.base_source_hash != ctx.source_hash)
        .unwrap_or(false);
    let final_value = match &final_row {
        Some(f) => json!({
            "id": f.id,
            "roundId": f.round_id,
            "suggestionId": f.suggestion_id,
            "text": f.text,
            "textHash": hex_bytes(&f.text_hash),
            "baseSourceHash": hex_bytes(&f.base_source_hash),
            "baseRepoTextHash": f.base_repo_text_hash.as_ref().map(|h| hex_bytes(h)),
            "method": f.method,
            "decisionSnapshot": f.decision_snapshot,
            "decidedBy": f.decided_by,
            "createdAt": ts_string(f.created_at),
            "pushedAt": ts_opt(f.pushed_at),
            "pushedCommitSha": f.pushed_commit_sha,
            "overrideOf": f.override_of,
            "stale": final_stale,
        }),
        None => Value::Null,
    };

    let conflict_value = if let Some(row) = &conflict_row {
        let expected: Option<Vec<u8>> = Row::try_get(row, "expected_text_hash")?;
        let observed_hash: Option<Vec<u8>> = Row::try_get(row, "observed_text_hash")?;
        let observed_text: Option<String> = Row::try_get(row, "observed_text")?;
        let commit_sha: Option<String> = Row::try_get(row, "commit_sha")?;
        let created_at: OffsetDateTime = Row::try_get(row, "created_at")?;
        json!({
            "id": Row::try_get::<Uuid, _>(row, "id")?,
            "finalizationId": Row::try_get::<Uuid, _>(row, "finalization_id")?,
            "expectedTextHash": expected.as_ref().map(|h| hex_bytes(h)),
            "observedTextHash": observed_hash.as_ref().map(|h| hex_bytes(h)),
            "observedText": observed_text,
            "commitSha": commit_sha,
            "createdAt": ts_string(created_at),
            "resolvable": true,
        })
    } else if status == "conflict" {
        if let (Some(f), Some(repo)) = (&final_row, &repo_raw) {
            json!({
                "id": null,
                "finalizationId": f.id,
                "expectedTextHash": f.base_repo_text_hash.as_ref().map(|h| hex_bytes(h)),
                "observedTextHash": hex_bytes(&repo.hash),
                "observedText": if repo.is_fallback { Value::Null } else { json!(repo.text) },
                "commitSha": repo.commit_sha,
                "createdAt": ts_string(now()),
                "resolvable": false,
            })
        } else {
            Value::Null
        }
    } else {
        Value::Null
    };

    let round_value = if let Some(row) = &round_row {
        let round_id: Uuid = Row::try_get(row, "id")?;
        let mode: String = Row::try_get(row, "mode")?;
        let round_state: String = Row::try_get(row, "state")?;
        let opened_at: OffsetDateTime = Row::try_get(row, "opened_at")?;
        let closes_at: Option<OffsetDateTime> = Row::try_get(row, "closes_at")?;
        let min_votes: i32 = Row::try_get(row, "min_votes")?;
        let min_participants: i32 = Row::try_get(row, "min_participants")?;
        let closed_at: Option<OffsetDateTime> = Row::try_get(row, "closed_at")?;

        let mut conn = state.pool.acquire().await?;
        let tallies = round_tallies(&mut conn, round_id).await?;
        drop(conn);

        let suggestion_rows = pt_store::sqlx::query(
            r#"
            SELECT s.id, s.author_id, s.text, s.created_at, s.withdrawn_at, s.invalidated_at,
                   u.github_login, u.display_name
            FROM suggestions s
            JOIN users u ON u.id = s.author_id
            WHERE s.round_id = $1
            ORDER BY s.created_at ASC
            "#,
        )
        .bind(round_id)
        .fetch_all(&state.pool)
        .await?;
        let my_vote_row = pt_store::sqlx::query(
            "SELECT suggestion_id FROM votes WHERE round_id = $1 AND voter_id = $2 AND invalidated_at IS NULL",
        )
        .bind(round_id)
        .bind(auth.user_id)
        .fetch_optional(&state.pool)
        .await?;
        let my_vote: Option<Uuid> = match my_vote_row {
            Some(ref row) => Some(Row::try_get(row, "suggestion_id")?),
            None => None,
        };
        let closes_passed = closes_at.map(|ts| ts <= now()).unwrap_or(false);
        let round_open = round_state == "open" && !closes_passed;

        let mut suggestions = Vec::with_capacity(suggestion_rows.len());
        for srow in suggestion_rows {
            let suggestion_id: Uuid = Row::try_get(&srow, "id")?;
            let author_id: Uuid = Row::try_get(&srow, "author_id")?;
            let text: String = Row::try_get(&srow, "text")?;
            let created_at: OffsetDateTime = Row::try_get(&srow, "created_at")?;
            let withdrawn_at: Option<OffsetDateTime> = Row::try_get(&srow, "withdrawn_at")?;
            let invalidated_at: Option<OffsetDateTime> = Row::try_get(&srow, "invalidated_at")?;
            let author_login: String = Row::try_get(&srow, "github_login")?;
            let author_name: Option<String> = Row::try_get(&srow, "display_name")?;
            let available = withdrawn_at.is_none() && invalidated_at.is_none();
            let vote_count = tallies.by_suggestion.get(&suggestion_id).copied().unwrap_or(0);
            let can_vote = caps.can_suggest_vote
                && round_open
                && available
                && author_id != auth.user_id
                && ctx.unit_status == "active";
            suggestions.push(json!({
                "id": suggestion_id,
                "text": text,
                "author": {
                    "id": author_id,
                    "githubLogin": author_login,
                    "displayName": author_name,
                },
                "createdAt": ts_string(created_at),
                "withdrawnAt": ts_opt(withdrawn_at),
                "invalidatedAt": ts_opt(invalidated_at),
                "voteCount": vote_count,
                "myVote": my_vote == Some(suggestion_id),
                "canVote": can_vote,
                "isMine": author_id == auth.user_id,
                "canWithdraw": author_id == auth.user_id
                    && available
                    && round_state == "open"
                    && !closes_passed
                    && ctx.unit_status == "active",
            }));
        }
        suggestions.sort_by(|a, b| {
            let av = a["voteCount"].as_i64().unwrap_or(0);
            let bv = b["voteCount"].as_i64().unwrap_or(0);
            bv.cmp(&av)
                .then_with(|| a["createdAt"].as_str().cmp(&b["createdAt"].as_str()))
        });

        Some(json!({
            "id": round_id,
            "mode": mode,
            "state": round_state,
            "openedAt": ts_string(opened_at),
            "closesAt": ts_opt(closes_at),
            "closedAt": ts_opt(closed_at),
            "minVotes": min_votes,
            "minParticipants": min_participants,
            "participants": tallies.participants,
            "myVoteSuggestionId": my_vote,
            "canAddSuggestion": caps.can_suggest_vote
                && ctx.unit_status == "active"
                && round_open,
            "canFinalize": caps.can_review
                && ctx.unit_status == "active"
                && (round_state == "open" || round_state == "manual_review"),
            "suggestions": suggestions,
        }))
    } else {
        None
    };

    let history_rows = pt_store::sqlx::query(
        r#"
        SELECT id, text, method, created_at, pushed_at, pushed_commit_sha,
               superseded_at, revoked_at, revoke_reason, base_source_hash
        FROM finalizations
        WHERE unit_id = $1 AND locale = $2
        ORDER BY created_at DESC
        LIMIT 20
        "#,
    )
    .bind(unit_id)
    .bind(&target_locale)
    .fetch_all(&state.pool)
    .await?;
    let mut history = Vec::with_capacity(history_rows.len());
    for row in history_rows {
        let active = Row::try_get::<Option<OffsetDateTime>, _>(&row, "superseded_at")?.is_none()
            && Row::try_get::<Option<OffsetDateTime>, _>(&row, "revoked_at")?.is_none();
        let base_source_hash: Vec<u8> = Row::try_get(&row, "base_source_hash")?;
        history.push(json!({
            "id": Row::try_get::<Uuid, _>(&row, "id")?,
            "text": Row::try_get::<String, _>(&row, "text")?,
            "method": Row::try_get::<String, _>(&row, "method")?,
            "createdAt": ts_string(Row::try_get::<OffsetDateTime, _>(&row, "created_at")?),
            "pushedAt": ts_opt(Row::try_get::<Option<OffsetDateTime>, _>(&row, "pushed_at")?),
            "pushedCommitSha": Row::try_get::<Option<String>, _>(&row, "pushed_commit_sha")?,
            "supersededAt": ts_opt(Row::try_get::<Option<OffsetDateTime>, _>(&row, "superseded_at")?),
            "revokedAt": ts_opt(Row::try_get::<Option<OffsetDateTime>, _>(&row, "revoked_at")?),
            "revokeReason": Row::try_get::<Option<String>, _>(&row, "revoke_reason")?,
            "active": active,
            "stale": base_source_hash != ctx.source_hash,
        }));
    }

    let matched_glossary = matched_glossary_terms(&state.pool, ctx.project_id, &ctx.source_text).await?;
    let announcements = workspace_announcements(
        &state.pool,
        ctx.project_id,
        ctx.component_id,
    )
    .await?;

    let can_create_round = ctx.unit_status == "active"
        && caps.can_suggest_vote
        && round_value.is_none();

    Ok(ok_json(json!({
        "unit": {
            "id": ctx.unit_id,
            "resourceGroupId": ctx.resource_group_id,
            "componentId": ctx.component_id,
            "projectId": ctx.project_id,
            "key": ctx.key,
            "sourceText": ctx.source_text,
            "sourceHash": hex_bytes(&ctx.source_hash),
            "sourceStatus": ctx.unit_status,
            "preserveSpace": ctx.preserve_space,
        },
        "targetLocale": target_locale,
        "sourceLocale": ctx.source_locale,
        "referenceLocale": ctx.reference_locale,
        "reference": reference_value,
        "repo": repo_json(repo_raw.as_ref()),
        "final": final_value,
        "status": status,
        "capabilities": caps_json(caps),
        "round": round_value,
        "conflict": conflict_value,
        "history": history,
        "glossary": matched_glossary,
        "announcements": announcements,
        "projectPolicy": {
            "finalizeMode": ctx.finalize_mode,
            "voteMinVotes": ctx.vote_min_votes,
            "voteMinParticipants": ctx.vote_min_participants,
            "voteDurationHours": ctx.vote_duration_hours,
            "canCreateRound": can_create_round,
            "closesAt": round_value.as_ref().and_then(|r| r.get("closesAt")).cloned().unwrap_or(Value::Null),
            "roundOpen": round_value.as_ref().map(|r| {
                let state = r["state"].as_str().unwrap_or("");
                let closes = r["closesAt"].as_str().and_then(|v| OffsetDateTime::parse(v, &time::format_description::well_known::Rfc3339).ok());
                state == "open" && closes.map(|c| c > now()).unwrap_or(true)
            }).unwrap_or(true),
        },
    })))
}
