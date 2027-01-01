import type { RuleCondition } from '~/types/api'
import { locale, t } from '~/i18n'

export function summarizeCondition(condition: RuleCondition): string {
  switch (condition.type) {
    case 'account_age_days':
      return t('conditions.summaries.accountAgeDays', { days: condition.minDays ?? 0 })
    case 'email_domain':
      return condition.includeSubdomains
        ? t('conditions.summaries.emailDomainSubdomains', { domain: condition.domain ?? '' })
        : t('conditions.summaries.emailDomainExact', { domain: condition.domain ?? '' })
    case 'github_org':
      return t('conditions.summaries.githubOrg', { id: condition.orgId ?? '?' })
    case 'github_team':
      return t('conditions.summaries.githubTeam', { id: condition.teamId ?? '?' })
    default:
      return t('conditions.unknown')
  }
}

export function summarizeRuleConditions(conditions: RuleCondition[]): string[] {
  return conditions.map(summarizeCondition)
}

export function emptyCondition(type: RuleCondition['type']): RuleCondition {
  switch (type) {
    case 'account_age_days':
      return { type, minDays: 30 }
    case 'email_domain':
      return { type, domain: '', includeSubdomains: true }
    case 'github_org':
      return { type, orgId: 0 }
    case 'github_team':
      return { type, teamId: 0 }
  }
}

export function conditionTypeLabel(type: RuleCondition['type']): string {
  switch (type) {
    case 'account_age_days':
      return t('conditions.types.accountAgeDays')
    case 'email_domain':
      return t('conditions.types.emailDomain')
    case 'github_org':
      return t('conditions.types.githubOrg')
    case 'github_team':
      return t('conditions.types.githubTeam')
  }
}

export function roleLabel(role: string): string {
  switch (role) {
    case 'platform_admin':
      return t('roles.platformAdmin')
    case 'platform_reviewer':
      return t('roles.platformReviewer')
    case 'member':
      return t('roles.member')
    case 'reviewer':
      return t('roles.reviewer')
    case 'manager':
      return t('roles.manager')
    default:
      return role
  }
}

export function finalizeModeLabel(mode: string): string {
  return mode === 'vote' ? t('finalizeModes.vote') : t('finalizeModes.manual')
}

export function visibilityLabel(value: string): string {
  return value === 'restricted' ? t('visibility.restricted') : t('visibility.authenticated')
}

export function scopeLabel(scope: string): string {
  switch (scope) {
    case 'global':
      return t('scopes.global')
    case 'project':
      return t('scopes.project')
    case 'component':
      return t('scopes.component')
    default:
      return scope
  }
}

export function syncStatusLabel(status: string | null | undefined): string {
  switch (status) {
    case 'queued':
      return t('syncStatus.queued')
    case 'running':
      return t('syncStatus.running')
    case 'succeeded':
      return t('syncStatus.succeeded')
    case 'failed':
      return t('syncStatus.failed')
    case 'conflict':
      return t('syncStatus.conflict')
    default:
      return t('syncStatus.none')
  }
}

export function syncStatusColor(status: string | null | undefined): 'neutral' | 'info' | 'success' | 'error' | 'warning' {
  switch (status) {
    case 'queued':
      return 'info'
    case 'running':
      return 'info'
    case 'succeeded':
      return 'success'
    case 'failed':
      return 'error'
    case 'conflict':
      return 'warning'
    default:
      return 'neutral'
  }
}

export function unitStatusLabel(status: string): string {
  switch (status) {
    case 'untranslated':
      return t('status.untranslated')
    case 'open':
      return t('status.open')
    case 'repo_published':
      return t('status.repoPublished')
    case 'pending_push':
      return t('status.pendingPush')
    case 'in_sync':
      return t('status.inSync')
    case 'stale_source':
      return t('status.staleSource')
    case 'conflict':
      return t('status.conflict')
    case 'orphan':
      return t('status.orphan')
    default:
      return status
  }
}

export function unitStatusDotClass(status: string): string {
  switch (status) {
    case 'open':
      return 'bg-info'
    case 'repo_published':
      return 'bg-primary'
    case 'pending_push':
      return 'bg-warning'
    case 'in_sync':
      return 'bg-success'
    case 'stale_source':
      return 'bg-warning'
    case 'conflict':
      return 'bg-error'
    default:
      return 'bg-accented'
  }
}

export function unitStatusColor(status: string): 'neutral' | 'info' | 'primary' | 'success' | 'warning' | 'error' {
  switch (status) {
    case 'open':
      return 'info'
    case 'repo_published':
      return 'primary'
    case 'pending_push':
      return 'warning'
    case 'in_sync':
      return 'success'
    case 'stale_source':
      return 'warning'
    case 'conflict':
      return 'error'
    default:
      return 'neutral'
  }
}

const dateFormatters = new Map<string, Intl.DateTimeFormat>()

function dateFormatter(): Intl.DateTimeFormat {
  const key = locale.value
  let formatter = dateFormatters.get(key)
  if (!formatter) {
    formatter = new Intl.DateTimeFormat(key, {
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      hourCycle: 'h23'
    })
    dateFormatters.set(key, formatter)
  }
  return formatter
}

export function formatDate(value: string | null | undefined): string {
  if (!value) return '—'
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return value
  return dateFormatter().format(date)
}

export function shortSha(value: string | null | undefined): string {
  if (!value) return '—'
  return value.length > 10 ? value.slice(0, 10) : value
}

const languageNames = new Map<string, Intl.DisplayNames>()

export function localeName(value: string): string {
  try {
    const key = locale.value
    let names = languageNames.get(key)
    if (!names) {
      names = new Intl.DisplayNames([key], { type: 'language' })
      languageNames.set(key, names)
    }
    return names.of(value) ?? value
  } catch {
    return value
  }
}

export function parseLocaleList(input: string): string[] {
  return input
    .split(',')
    .map((v) => v.trim())
    .filter(Boolean)
}
