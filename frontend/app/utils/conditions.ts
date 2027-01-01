import type { RuleCondition } from '~/types/api'

export function summarizeCondition(condition: RuleCondition): string {
  switch (condition.type) {
    case 'account_age_days':
      return `GitHub 账号注册满 ${condition.minDays ?? 0} 天`
    case 'email_domain':
      return `已验证主邮箱域名${condition.includeSubdomains ? '属于' : '等于'} ${condition.domain ?? ''}${condition.includeSubdomains ? ' 或其子域' : ''}`
    case 'github_org':
      return `属于 GitHub 组织（数字 ID ${condition.orgId ?? '?'}）`
    case 'github_team':
      return `属于 GitHub 团队（数字 ID ${condition.teamId ?? '?'}）`
    default:
      return '未知条件'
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
      return '账号注册天数'
    case 'email_domain':
      return '邮箱域名'
    case 'github_org':
      return 'GitHub 组织'
    case 'github_team':
      return 'GitHub 团队'
  }
}

export function roleLabel(role: string): string {
  switch (role) {
    case 'platform_admin':
      return '平台管理员'
    case 'platform_reviewer':
      return '平台评审者'
    case 'member':
      return '项目成员'
    case 'reviewer':
      return '项目评审者'
    case 'manager':
      return '项目管理者'
    default:
      return role
  }
}

export function finalizeModeLabel(mode: string): string {
  return mode === 'vote' ? '按票数自动定稿' : '人工评审定稿'
}

export function visibilityLabel(value: string): string {
  return value === 'restricted' ? '受限项目' : '登录用户可见'
}

export function scopeLabel(scope: string): string {
  switch (scope) {
    case 'global':
      return '全站公告'
    case 'project':
      return '项目公告'
    case 'component':
      return '部件公告'
    default:
      return scope
  }
}

export function syncStatusLabel(status: string | null | undefined): string {
  switch (status) {
    case 'queued':
      return '排队中'
    case 'running':
      return '同步中'
    case 'succeeded':
      return '成功'
    case 'failed':
      return '失败'
    case 'conflict':
      return '有冲突'
    default:
      return '未同步'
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
      return '未翻译'
    case 'open':
      return '征集中'
    case 'repo_published':
      return '仓库已有译文'
    case 'pending_push':
      return '待推送'
    case 'in_sync':
      return '已同步'
    case 'stale_source':
      return '原文已变更'
    case 'conflict':
      return '同步冲突'
    case 'orphan':
      return '已废弃'
    default:
      return status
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

export function formatDate(value: string | null | undefined): string {
  if (!value) return '—'
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return value
  return new Intl.DateTimeFormat('zh-CN', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit'
  }).format(date)
}

export function shortSha(value: string | null | undefined): string {
  if (!value) return '—'
  return value.length > 10 ? value.slice(0, 10) : value
}

export function localeName(locale: string): string {
  try {
    const names = new Intl.DisplayNames(['zh-CN'], { type: 'language' })
    return names.of(locale) ?? locale
  } catch {
    return locale
  }
}

export function parseLocaleList(input: string): string[] {
  return input
    .split(',')
    .map((v) => v.trim())
    .filter(Boolean)
}
