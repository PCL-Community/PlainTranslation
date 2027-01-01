use std::collections::HashSet;

use pt_domain::rules::{
    RuleCondition, RuleFacts, RULE_MAX_AGE_READ, RULE_MAX_AGE_WRITE, parse_rule_conditions,
    project_role_rank, rule_matches,
};
use pt_store::sqlx::PgPool;
use pt_store::sqlx::types::Json;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::error::ApiError;
use crate::helpers::now;

#[derive(Clone, Copy, Debug)]
pub enum Freshness {
    Read,
    Write,
}

impl Freshness {
    pub fn max_age(self) -> Duration {
        match self {
            Freshness::Read => RULE_MAX_AGE_READ,
            Freshness::Write => RULE_MAX_AGE_WRITE,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ManualGrant {
    pub scope: String,
    pub project_id: Option<Uuid>,
    pub role: String,
}

#[derive(Clone, Debug)]
pub struct RuleRecord {
    pub id: Uuid,
    pub scope: String,
    pub project_id: Option<Uuid>,
    pub role: String,
    pub conditions: Vec<RuleCondition>,
}

#[derive(Clone)]
pub struct AccessSnapshot {
    pub user_id: Uuid,
    pub github_id: i64,
    pub github_login: String,
    pub display_name: Option<String>,
    pub facts: RuleFacts,
    pub manual_grants: Vec<ManualGrant>,
    pub rules: Vec<RuleRecord>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PlatformCaps {
    pub admin: bool,
    pub reviewer: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ProjectCaps {
    pub can_read: bool,
    pub can_suggest_vote: bool,
    pub can_review: bool,
    pub can_manage: bool,
    pub project_rank: u8,
    pub platform_admin: bool,
    pub platform_reviewer: bool,
}

impl AccessSnapshot {
    pub fn platform_caps(&self, freshness: Freshness) -> PlatformCaps {
        let mut caps = PlatformCaps::default();
        for grant in &self.manual_grants {
            if grant.scope == "platform" && grant.role == "platform_admin" {
                caps.admin = true;
            }
            if grant.scope == "platform" && grant.role == "platform_reviewer" {
                caps.reviewer = true;
            }
        }
        let now = now();
        let max_age = freshness.max_age();
        if !caps.reviewer {
            if let Some(rule) = self.rules.iter().find(|rule| {
                rule.scope == "platform"
                    && rule.role == "platform_reviewer"
                    && rule_matches(&rule.conditions, &self.facts, now, max_age)
            }) {
                let _ = rule;
                caps.reviewer = true;
            }
        }
        caps
    }

    pub fn project_caps(
        &self,
        project_id: Uuid,
        visibility: &str,
        freshness: Freshness,
    ) -> ProjectCaps {
        let platform = self.platform_caps(freshness);
        let mut rank = 0u8;
        let mut has_project_grant = false;
        for grant in &self.manual_grants {
            if grant.scope == "project" && grant.project_id == Some(project_id) {
                let r = project_role_rank(&grant.role);
                if r > 0 {
                    has_project_grant = true;
                    rank = rank.max(r);
                }
            }
        }
        let now = now();
        let max_age = freshness.max_age();
        for rule in &self.rules {
            if rule.scope == "project" && rule.project_id == Some(project_id) {
                if rule_matches(&rule.conditions, &self.facts, now, max_age) {
                    let r = project_role_rank(&rule.role);
                    if r > 0 {
                        has_project_grant = true;
                        rank = rank.max(r);
                    }
                }
            }
        }
        let can_access_restricted = platform.admin || has_project_grant;
        let can_read = platform.admin || visibility == "authenticated" || can_access_restricted;
        ProjectCaps {
            can_read,
            can_suggest_vote: can_read,
            can_review: can_read && (platform.admin || platform.reviewer || rank >= 2),
            can_manage: platform.admin || (can_read && rank >= 3),
            project_rank: rank,
            platform_admin: platform.admin,
            platform_reviewer: platform.reviewer,
        }
    }
}

pub async fn load_snapshot(pool: &PgPool, user_id: Uuid) -> Result<AccessSnapshot, ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT github_id, github_login, display_name, account_created_at,
               primary_email_domain, email_verified, facts_status, facts_synced_at
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::unauthenticated)?;

    let github_id: i64 = pt_store::Row::try_get(&row, "github_id")?;
    let github_login: String = pt_store::Row::try_get(&row, "github_login")?;
    let display_name: Option<String> = pt_store::Row::try_get(&row, "display_name")?;
    let account_created_at: OffsetDateTime = pt_store::Row::try_get(&row, "account_created_at")?;
    let primary_email_domain: Option<String> =
        pt_store::Row::try_get(&row, "primary_email_domain")?;
    let email_verified: bool = pt_store::Row::try_get(&row, "email_verified")?;
    let facts_status: String = pt_store::Row::try_get(&row, "facts_status")?;
    let facts_synced_at: Option<OffsetDateTime> =
        pt_store::Row::try_get(&row, "facts_synced_at")?;

    let org_rows = pt_store::sqlx::query("SELECT org_id FROM github_org_memberships WHERE user_id = $1")
        .bind(user_id)
        .fetch_all(pool)
        .await?;
    let org_ids: HashSet<i64> = org_rows
        .iter()
        .filter_map(|r| pt_store::Row::try_get::<i64, _>(r, "org_id").ok())
        .collect();
    let team_rows = pt_store::sqlx::query("SELECT team_id FROM github_team_memberships WHERE user_id = $1")
        .bind(user_id)
        .fetch_all(pool)
        .await?;
    let team_ids: HashSet<i64> = team_rows
        .iter()
        .filter_map(|r| pt_store::Row::try_get::<i64, _>(r, "team_id").ok())
        .collect();

    let facts = RuleFacts {
        account_created_at,
        primary_email_domain,
        email_verified,
        org_ids,
        team_ids,
        facts_status,
        facts_synced_at,
    };

    let grant_rows = pt_store::sqlx::query(
        r#"
        SELECT scope, project_id, role
        FROM manual_role_grants
        WHERE user_id = $1 AND revoked_at IS NULL
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    let mut manual_grants = Vec::with_capacity(grant_rows.len());
    for row in grant_rows {
        manual_grants.push(ManualGrant {
            scope: pt_store::Row::try_get(&row, "scope")?,
            project_id: pt_store::Row::try_get(&row, "project_id")?,
            role: pt_store::Row::try_get(&row, "role")?,
        });
    }

    let rule_rows = pt_store::sqlx::query(
        r#"
        SELECT id, scope, project_id, role, conditions
        FROM permission_rules
        WHERE enabled = true
        "#,
    )
    .fetch_all(pool)
    .await?;
    let mut rules = Vec::new();
    for row in rule_rows {
        let id: Uuid = pt_store::Row::try_get(&row, "id")?;
        let conditions_json: Json<serde_json::Value> = pt_store::Row::try_get(&row, "conditions")?;
        match parse_rule_conditions(&conditions_json.0) {
            Ok(conditions) => rules.push(RuleRecord {
                id,
                scope: pt_store::Row::try_get(&row, "scope")?,
                project_id: pt_store::Row::try_get(&row, "project_id")?,
                role: pt_store::Row::try_get(&row, "role")?,
                conditions,
            }),
            Err(err) => {
                tracing::warn!(rule = %id, error = %err, "ignoring invalid permission rule");
            }
        }
    }

    Ok(AccessSnapshot {
        user_id,
        github_id,
        github_login,
        display_name,
        facts,
        manual_grants,
        rules,
    })
}

pub async fn require_project_caps(
    pool: &PgPool,
    user_id: Uuid,
    project_id: Uuid,
    freshness: Freshness,
) -> Result<(ProjectCaps, AccessSnapshot), ApiError> {
    let row = pt_store::sqlx::query("SELECT visibility FROM projects WHERE id = $1 AND archived_at IS NULL")
        .bind(project_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let visibility: String = pt_store::Row::try_get(&row, "visibility")?;
    let snapshot = load_snapshot(pool, user_id).await?;
    let caps = snapshot.project_caps(project_id, &visibility, freshness);
    if !caps.can_read {
        return Err(ApiError::not_found());
    }
    Ok((caps, snapshot))
}

pub fn ensure_platform_admin(snapshot: &AccessSnapshot, freshness: Freshness) -> Result<(), ApiError> {
    if snapshot.platform_caps(freshness).admin {
        Ok(())
    } else {
        Err(ApiError::forbidden("platform administrator access required"))
    }
}
