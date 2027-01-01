export interface SessionPayload {
  user: {
    id: string
    githubLogin: string
    displayName: string | null
  }
  platform: {
    admin: boolean
    reviewer: boolean
  }
  csrfToken?: string
}

export interface MetaPayload {
  authEnabled: boolean
  publicUrl: string
}

export interface ProjectCapabilities {
  canRead: boolean
  canSuggestVote: boolean
  canReview: boolean
  canManage: boolean
  projectRank: number
  platformAdmin: boolean
  platformReviewer: boolean
}

export interface ProjectLocale {
  locale: string
  isTarget: boolean
}

export interface Project {
  id: string
  name: string
  description: string
  visibility: 'authenticated' | 'restricted'
  sourceLocale: string
  referenceLocale: string | null
  targetLocales: string[]
  locales: ProjectLocale[]
  finalizeMode: 'manual' | 'vote'
  voteMinVotes: number
  voteMinParticipants: number
  voteDurationHours: number
  syncIntervalMinutes: number
  createdAt: string
  updatedAt: string
  capabilities: ProjectCapabilities
}

export interface ProjectsResponse {
  projects: Project[]
}

export interface ComponentCredential {
  type: 'httpsToken' | 'sshKey'
  username: string | null
  sshPublicKey: string | null
  sshFingerprint: string | null
  createdAt: string
  updatedAt: string
  lastUsedAt: string | null
}

export interface ComponentInfo {
  id: string
  projectId: string
  name: string
  remoteUrl: string
  gitScheme: 'https' | 'ssh'
  gitHost: string
  gitPort: number
  gitPath: string
  sshUser: string | null
  branch: string
  syncEnabled: boolean
  resyncRequested: boolean
  credential: ComponentCredential | null
  createdAt: string
  updatedAt: string
  capabilities: {
    canManage: boolean
    canReview: boolean
  }
}

export interface ComponentsResponse {
  components: ComponentInfo[]
}

export interface ResourceFile {
  locale: string
  repoPath: string
}

export interface ResourceGroup {
  id: string
  componentId: string
  name: string
  files: ResourceFile[]
}

export interface ResourceGroupsResponse {
  resourceGroups: ResourceGroup[]
}

export interface SyncRun {
  id: string
  trigger: 'manual' | 'export' | 'periodic'
  requestedBy: string | null
  status: 'queued' | 'running' | 'succeeded' | 'failed' | 'conflict'
  phase: string | null
  message: string | null
  filesScanned: number
  unitsUpdated: number
  finalsPushed: number
  baseCommitSha: string | null
  pushedCommitSha: string | null
  errorCode: string | null
  createdAt: string
  startedAt: string | null
  finishedAt: string | null
}

export interface SyncRunsResponse {
  syncRuns: SyncRun[]
}

export interface SyncTriggerResponse {
  runId: string
  coalesced: boolean
}

export interface ConflictInfo {
  id: string | null
  finalizationId: string
  expectedTextHash: string | null
  observedTextHash: string | null
  observedText: string | null
  commitSha: string | null
  createdAt: string
  resolvable: boolean
}

export interface ConflictListItem {
  id: string
  unitId: string
  key: string
  locale: string
  finalizationId: string
  platformText: string
  expectedTextHash: string | null
  observedText: string | null
  observedTextHash: string | null
  commitSha: string | null
  createdAt: string
}

export interface ConflictsResponse {
  conflicts: ConflictListItem[]
}

export interface GlossaryTranslation {
  locale: string
  translation: string
  note: string
}

export interface GlossaryTerm {
  id: string
  projectId: string
  sourceTerm: string
  caseSensitive: boolean
  doNotTranslate: boolean
  note: string
  createdAt: string
  updatedAt: string
  translations: GlossaryTranslation[]
}

export interface GlossaryResponse {
  terms: GlossaryTerm[]
}

export interface Announcement {
  id: string
  scope: 'global' | 'project' | 'component'
  projectId: string | null
  componentId: string | null
  projectName: string | null
  componentName: string | null
  title: string
  body: string
  pinned: boolean
  publishedAt: string
  expiresAt: string | null
  canManage: boolean
}

export interface AnnouncementsResponse {
  announcements: Announcement[]
}

export interface UnitListItem {
  unitId: string
  groupId: string
  key: string
  sourceText: string
  sourceHash: string
  status: string
  referenceText: string | null
  roundId: string | null
  roundState: string | null
  updatedAt: string
}

export interface UnitListResponse {
  items: UnitListItem[]
  nextCursor: string | null
  targetLocale: string
  sourceLocale: string
  referenceLocale: string | null
  capabilities: WorkspaceCapabilities
}

export interface UnitCountsResponse {
  counts: Record<string, number>
}

export interface UnitNeighborResponse {
  unitId: string | null
}

export interface WorkspaceCapabilities {
  canSuggestVote: boolean
  canReview: boolean
  canManage: boolean
  platformAdmin: boolean
  platformReviewer: boolean
}

export interface SuggestionInfo {
  id: string
  text: string
  author: {
    id: string
    githubLogin: string
    displayName: string | null
  }
  createdAt: string
  withdrawnAt: string | null
  invalidatedAt: string | null
  voteCount: number
  myVote: boolean
  canVote: boolean
  isMine: boolean
  canWithdraw: boolean
}

export interface RoundInfo {
  id: string
  mode: 'manual' | 'vote'
  state: 'open' | 'manual_review' | 'finalized' | 'cancelled'
  openedAt: string
  closesAt: string | null
  closedAt: string | null
  minVotes: number
  minParticipants: number
  participants: number
  myVoteSuggestionId: string | null
  canAddSuggestion: boolean
  canFinalize: boolean
  suggestions: SuggestionInfo[]
}

export interface FinalInfo {
  id: string
  roundId: string | null
  suggestionId: string | null
  text: string
  textHash: string
  baseSourceHash: string
  baseRepoTextHash: string | null
  method: 'manual' | 'vote'
  decisionSnapshot: Record<string, unknown>
  decidedBy: string | null
  createdAt: string
  pushedAt: string | null
  pushedCommitSha: string | null
  overrideOf: string | null
  stale: boolean
}

export interface RepoInfo {
  text: string | null
  hash: string | null
  isFallback: boolean
  commitSha: string | null
  observedAt: string | null
}

export interface ReferenceInfo {
  locale: string
  text: string
  source: string
}

export interface HistoryInfo {
  id: string
  text: string
  method: string
  createdAt: string
  pushedAt: string | null
  pushedCommitSha: string | null
  supersededAt: string | null
  revokedAt: string | null
  revokeReason: string | null
  active: boolean
  stale: boolean
}

export interface MatchedGlossaryTerm {
  id: string
  sourceTerm: string
  caseSensitive: boolean
  doNotTranslate: boolean
  note: string
  translations: GlossaryTranslation[]
}

export interface WorkspacePolicy {
  finalizeMode: 'manual' | 'vote'
  voteMinVotes: number
  voteMinParticipants: number
  voteDurationHours: number
  canCreateRound: boolean
  closesAt: string | null
  roundOpen: boolean
}

export interface UnitWorkspace {
  unit: {
    id: string
    resourceGroupId: string
    componentId: string
    projectId: string
    key: string
    sourceText: string
    sourceHash: string
    sourceStatus: string
    preserveSpace: boolean
  }
  targetLocale: string
  sourceLocale: string
  referenceLocale: string | null
  reference: ReferenceInfo | null
  repo: RepoInfo | null
  final: FinalInfo | null
  status: string
  capabilities: WorkspaceCapabilities
  round: RoundInfo | null
  conflict: ConflictInfo | null
  history: HistoryInfo[]
  glossary: MatchedGlossaryTerm[]
  announcements: Announcement[]
  projectPolicy: WorkspacePolicy
}

export interface UnitListQuery {
  targetLocale: string
  status?: string
  search?: string
  cursor?: string
}

export interface RuleCondition {
  type: 'account_age_days' | 'email_domain' | 'github_org' | 'github_team'
  minDays?: number
  domain?: string
  includeSubdomains?: boolean
  orgId?: number
  teamId?: number
}

export interface PermissionRule {
  id: string
  scope: 'platform' | 'project'
  projectId: string | null
  role: string
  conditions: RuleCondition[]
  enabled: boolean
  version: number
  createdAt: string
  updatedAt: string
}

export interface RulesResponse {
  rules: PermissionRule[]
}

export interface GrantInfo {
  id: string
  userId: string
  githubLogin: string
  displayName: string | null
  scope: 'platform' | 'project'
  projectId: string | null
  projectName: string | null
  role: string
  grantedBy: string | null
  createdAt: string
}

export interface GrantsResponse {
  grants: GrantInfo[]
}

export interface AdminUser {
  id: string
  githubId: number
  githubLogin: string
  displayName: string | null
  accountCreatedAt: string
  primaryEmailDomain: string | null
  emailVerified: boolean
  factsStatus: string
  factsSyncedAt: string | null
  orgs: { orgId: number; login: string }[]
  teams: { orgId: number; teamId: number; slug: string }[]
}

export interface AdminUsersResponse {
  users: AdminUser[]
}

export interface HostKey {
  id: string
  host: string
  port: number
  keyType: string
  publicKey: string
  fingerprintSha256: string
  confirmedBy: string | null
  confirmedAt: string
}

export interface HostKeysResponse {
  hostKeys: HostKey[]
}
