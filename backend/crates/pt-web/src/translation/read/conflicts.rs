use axum::Json;
use axum::extract::{Extension, Path, State};
use pt_store::sqlx::Row;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::auth::AuthSession;
use crate::error::ApiError;
use crate::helpers::{ok_json, ts_string};
use crate::state::AppState;
use crate::translation::common::{component_project_read, hex_bytes};

pub async fn list_conflicts(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(component_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let (_project_id, _caps) =
        component_project_read(&state.pool, auth.user_id, component_id).await?;
    let rows = pt_store::sqlx::query(
        r#"
        SELECT sc.id, sc.unit_id, u.key, sc.locale, sc.finalization_id,
               f.text AS platform_text, sc.expected_text_hash, sc.observed_text,
               sc.observed_text_hash, sc.commit_sha, sc.created_at
        FROM sync_conflicts sc
        JOIN units u ON u.id = sc.unit_id
        JOIN finalizations f ON f.id = sc.finalization_id
        JOIN resource_groups rg ON rg.id = u.resource_group_id
        WHERE rg.component_id = $1 AND sc.resolved_at IS NULL
        ORDER BY sc.created_at DESC
        "#,
    )
    .bind(component_id)
    .fetch_all(&state.pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let expected: Option<Vec<u8>> = Row::try_get(&row, "expected_text_hash")?;
        let observed_hash: Option<Vec<u8>> = Row::try_get(&row, "observed_text_hash")?;
        out.push(json!({
            "id": Row::try_get::<Uuid, _>(&row, "id")?,
            "unitId": Row::try_get::<Uuid, _>(&row, "unit_id")?,
            "key": Row::try_get::<String, _>(&row, "key")?,
            "locale": Row::try_get::<String, _>(&row, "locale")?,
            "finalizationId": Row::try_get::<Uuid, _>(&row, "finalization_id")?,
            "platformText": Row::try_get::<String, _>(&row, "platform_text")?,
            "expectedTextHash": expected.as_ref().map(|h| hex_bytes(h)),
            "observedText": Row::try_get::<Option<String>, _>(&row, "observed_text")?,
            "observedTextHash": observed_hash.as_ref().map(|h| hex_bytes(h)),
            "commitSha": Row::try_get::<Option<String>, _>(&row, "commit_sha")?,
            "createdAt": ts_string(Row::try_get::<OffsetDateTime, _>(&row, "created_at")?),
        }));
    }
    Ok(ok_json(json!({"conflicts": out})))
}
