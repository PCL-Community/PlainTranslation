use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

use crate::git::ValidationError;
use crate::locale::normalize_domain;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum RuleCondition {
    AccountAgeDays { min_days: u32 },
    EmailDomain { domain: String, include_subdomains: bool },
    GithubOrg { org_id: i64 },
    GithubTeam { team_id: i64 },
}

#[derive(Debug, Clone)]
pub struct RuleFacts {
    pub account_created_at: OffsetDateTime,
    pub primary_email_domain: Option<String>,
    pub email_verified: bool,
    pub org_ids: HashSet<i64>,
    pub team_ids: HashSet<i64>,
    pub facts_status: String,
    pub facts_synced_at: Option<OffsetDateTime>,
}

pub const RULE_MAX_AGE_READ: Duration = Duration::hours(24);
pub const RULE_MAX_AGE_WRITE: Duration = Duration::minutes(15);

pub fn normalize_rule_conditions(
    conditions: Vec<RuleCondition>,
) -> Result<Vec<RuleCondition>, ValidationError> {
    if conditions.is_empty() || conditions.len() > 16 {
        return Err(ValidationError::InvalidRule(
            "a rule needs between 1 and 16 conditions".into(),
        ));
    }
    let mut out = Vec::with_capacity(conditions.len());
    for condition in conditions {
        match condition {
            RuleCondition::AccountAgeDays { min_days } => {
                if !(1..=36_500).contains(&min_days) {
                    return Err(ValidationError::InvalidRule(
                        "minDays must be between 1 and 36500".into(),
                    ));
                }
                out.push(RuleCondition::AccountAgeDays { min_days });
            }
            RuleCondition::EmailDomain {
                domain,
                include_subdomains,
            } => {
                let normalized = normalize_domain(&domain).ok_or_else(|| {
                    ValidationError::InvalidRule("invalid email domain".into())
                })?;
                out.push(RuleCondition::EmailDomain {
                    domain: normalized,
                    include_subdomains,
                });
            }
            RuleCondition::GithubOrg { org_id } => {
                if org_id <= 0 {
                    return Err(ValidationError::InvalidRule(
                        "orgId must be a positive GitHub numeric ID".into(),
                    ));
                }
                out.push(RuleCondition::GithubOrg { org_id });
            }
            RuleCondition::GithubTeam { team_id } => {
                if team_id <= 0 {
                    return Err(ValidationError::InvalidRule(
                        "teamId must be a positive GitHub numeric ID".into(),
                    ));
                }
                out.push(RuleCondition::GithubTeam { team_id });
            }
        }
    }
    Ok(out)
}

pub fn parse_rule_conditions(value: &serde_json::Value) -> Result<Vec<RuleCondition>, ValidationError> {
    let raw: Vec<RuleCondition> = serde_json::from_value(value.clone())
        .map_err(|e| ValidationError::InvalidRule(format!("invalid condition shape: {e}")))?;
    normalize_rule_conditions(raw)
}

pub fn rule_matches(
    conditions: &[RuleCondition],
    facts: &RuleFacts,
    now: OffsetDateTime,
    max_age: Duration,
) -> bool {
    if facts.facts_status != "ok" {
        return false;
    }
    let Some(synced_at) = facts.facts_synced_at else {
        return false;
    };
    let age = now - synced_at;
    if age.is_negative() || age > max_age {
        return false;
    }
    conditions.iter().all(|condition| match condition {
        RuleCondition::AccountAgeDays { min_days } => {
            let account_age = now - facts.account_created_at;
            !account_age.is_negative() && account_age.whole_days() >= i64::from(*min_days)
        }
        RuleCondition::EmailDomain {
            domain,
            include_subdomains,
        } => {
            if !facts.email_verified {
                return false;
            }
            let Some(actual) = facts.primary_email_domain.as_deref() else {
                return false;
            };
            let actual = actual.to_ascii_lowercase();
            if *include_subdomains {
                actual == *domain || actual.ends_with(&format!(".{domain}"))
            } else {
                actual == *domain
            }
        }
        RuleCondition::GithubOrg { org_id } => facts.org_ids.contains(org_id),
        RuleCondition::GithubTeam { team_id } => facts.team_ids.contains(team_id),
    })
}

pub fn rule_assignment_allowed(scope: &str, role: &str) -> bool {
    matches!(
        (scope, role),
        ("platform", "platform_reviewer")
            | ("project", "member" | "reviewer" | "manager")
    )
}

pub fn project_role_rank(role: &str) -> u8 {
    match role {
        "manager" => 3,
        "reviewer" => 2,
        "member" => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> RuleFacts {
        let now = OffsetDateTime::UNIX_EPOCH + Duration::days(20_000);
        RuleFacts {
            account_created_at: now - Duration::days(400),
            primary_email_domain: Some("mail.example.com".into()),
            email_verified: true,
            org_ids: HashSet::from([42]),
            team_ids: HashSet::from([7]),
            facts_status: "ok".into(),
            facts_synced_at: Some(now - Duration::hours(1)),
        }
    }

    fn conditions() -> Vec<RuleCondition> {
        normalize_rule_conditions(vec![
            RuleCondition::AccountAgeDays { min_days: 180 },
            RuleCondition::EmailDomain {
                domain: "example.com".into(),
                include_subdomains: true,
            },
            RuleCondition::GithubOrg { org_id: 42 },
            RuleCondition::GithubTeam { team_id: 7 },
        ])
        .unwrap()
    }

    #[test]
    fn matches_all_conditions_only_when_fresh() {
        let now = OffsetDateTime::UNIX_EPOCH + Duration::days(20_000);
        let f = facts();
        assert!(rule_matches(&conditions(), &f, now, RULE_MAX_AGE_READ));

        let mut stale = f.clone();
        stale.facts_synced_at = Some(now - Duration::hours(25));
        assert!(!rule_matches(&conditions(), &stale, now, RULE_MAX_AGE_READ));

        let mut partial = f.clone();
        partial.facts_status = "partial".into();
        assert!(!rule_matches(&conditions(), &partial, now, RULE_MAX_AGE_READ));
    }

    #[test]
    fn email_domain_respects_label_boundary() {
        let now = OffsetDateTime::UNIX_EPOCH + Duration::days(20_000);
        let mut f = facts();
        assert!(rule_matches(&conditions(), &f, now, RULE_MAX_AGE_READ));
        f.primary_email_domain = Some("notexample.com".into());
        assert!(!rule_matches(&conditions(), &f, now, RULE_MAX_AGE_READ));
        f.primary_email_domain = Some("mail.example.com".into());
        f.email_verified = false;
        assert!(!rule_matches(&conditions(), &f, now, RULE_MAX_AGE_READ));
    }
}
