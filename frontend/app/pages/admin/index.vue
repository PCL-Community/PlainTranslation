<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar :title="t('admin.title')">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #right>
          <UButton
            v-if="isAdmin"
            icon="i-lucide-refresh-cw"
            :label="t('admin.refresh')"
            color="neutral"
            variant="ghost"
            :loading="loading"
            @click="refreshAll"
          />
        </template>
      </UDashboardNavbar>
      <UDashboardToolbar v-if="isAdmin">
        <template #left>
          <div class="flex flex-wrap gap-2">
            <UButton
              v-for="t in tabs"
              :key="t.value"
              :label="t.label"
              :icon="t.icon"
              :color="tab === t.value ? 'primary' : 'neutral'"
              :variant="tab === t.value ? 'solid' : 'ghost'"
              size="sm"
              @click="tab = t.value"
            />
          </div>
        </template>
      </UDashboardToolbar>
    </template>

    <template #body>
      <UAlert
        v-if="!isAdmin"
        color="warning"
        variant="subtle"
        icon="i-lucide-shield-alert"
        :title="t('admin.forbiddenTitle')"
        :description="t('admin.forbiddenDescription')"
      />

      <div v-else class="space-y-5">
        <UAlert v-if="pageError" color="error" variant="subtle" icon="i-lucide-circle-alert" :description="pageError" />

        <!-- Users -->
        <div v-if="tab === 'users'" class="space-y-4">
          <UCard>
            <div class="flex flex-wrap items-end gap-2">
              <UFormField :label="t('admin.users.search')" class="min-w-60 flex-1">
                <UInput
                  v-model="userSearch"
                  icon="i-lucide-search"
                  :placeholder="t('admin.users.searchPlaceholder')"
                  class="w-full"
                />
              </UFormField>
              <UButton :label="t('admin.users.searchButton')" :loading="userSearching" @click="searchUsers" />
              <UButton
                :label="t('admin.users.clear')"
                color="neutral"
                variant="ghost"
                @click="userSearch = ''; searchUsers()"
              />
            </div>
          </UCard>

          <UCard v-if="users.length === 0">
            <div class="py-6 text-center text-sm text-muted">{{ t('admin.users.empty') }}</div>
          </UCard>
          <div v-else class="grid gap-4 xl:grid-cols-2">
            <UCard v-for="user in users" :key="user.id">
              <div class="space-y-2">
                <div class="flex flex-wrap items-start justify-between gap-2">
                  <div>
                    <div class="text-sm font-semibold text-default">{{ user.displayName || user.githubLogin }}</div>
                    <div class="text-xs text-muted">@{{ user.githubLogin }} · GitHub ID {{ user.githubId }}</div>
                  </div>
                  <UBadge :color="user.factsStatus === 'ok' ? 'success' : 'warning'" variant="subtle" size="sm">
                    {{ t('admin.users.facts', { status: factsStatusLabel(user.factsStatus) }) }}
                  </UBadge>
                </div>
                <div class="flex flex-wrap items-center gap-2 text-xs text-muted">
                  <span>{{ t('admin.users.uuid', { id: user.id }) }}</span>
                  <UButton
                    icon="i-lucide-copy"
                    color="neutral"
                    variant="ghost"
                    size="xs"
                    :aria-label="t('admin.users.copyUuid')"
                    @click="copyText(user.id, t('admin.toast.uuidCopied'))"
                  />
                </div>
                <div class="grid gap-1 text-xs text-muted sm:grid-cols-2">
                  <div>{{ t('admin.users.githubRegistered', { date: formatDate(user.accountCreatedAt) }) }}</div>
                  <div>
                    {{
                      user.emailVerified
                        ? t('admin.users.emailDomain', { domain: user.primaryEmailDomain || '—' })
                        : t('admin.users.emailUnverified')
                    }}
                  </div>
                  <div>{{ t('admin.users.factsSynced', { date: formatDate(user.factsSyncedAt) }) }}</div>
                </div>
                <div class="flex flex-wrap gap-1.5">
                  <UBadge v-for="org in user.orgs" :key="org.orgId" color="info" variant="subtle" size="sm">
                    {{ t('admin.users.org', { login: org.login, id: org.orgId }) }}
                  </UBadge>
                  <UBadge v-for="team in user.teams" :key="team.teamId" color="primary" variant="subtle" size="sm">
                    {{ t('admin.users.team', { slug: team.slug, id: team.teamId }) }}
                  </UBadge>
                  <span v-if="user.orgs.length === 0 && user.teams.length === 0" class="text-xs text-muted">
                    {{ t('admin.users.noOrgs') }}
                  </span>
                </div>
              </div>
            </UCard>
          </div>
        </div>

        <!-- Rules -->
        <div v-if="tab === 'rules'" class="space-y-4">
          <UCard v-for="rule in rules" :key="rule.id">
            <div class="flex flex-wrap items-start justify-between gap-3">
              <div class="space-y-1.5">
                <div class="flex flex-wrap items-center gap-2">
                  <UBadge :color="rule.scope === 'platform' ? 'primary' : 'info'" variant="subtle">
                    {{ rule.scope === 'platform' ? t('admin.rules.scopePlatform') : t('admin.rules.scopeProject') }}
                  </UBadge>
                  <UBadge color="neutral" variant="outline">{{ roleLabel(rule.role) }}</UBadge>
                  <UBadge :color="rule.enabled ? 'success' : 'neutral'" variant="subtle">
                    {{ rule.enabled ? t('admin.rules.enabled') : t('admin.rules.disabled') }}
                  </UBadge>
                  <span class="text-xs text-muted">{{ t('admin.rules.version', { version: rule.version }) }}</span>
                  <span v-if="rule.projectId" class="text-xs text-muted">
                    {{ t('admin.rules.project', { id: rule.projectId }) }}
                  </span>
                </div>
                <ul class="list-inside list-disc space-y-0.5 text-sm text-muted">
                  <li v-for="(line, i) in summarizeRuleConditions(rule.conditions)" :key="i">{{ line }}</li>
                </ul>
              </div>
              <UButton
                :label="rule.enabled ? t('admin.rules.disable') : t('admin.rules.enable')"
                color="neutral"
                variant="subtle"
                size="xs"
                @click="toggleRule(rule)"
              />
            </div>
          </UCard>

          <UCard>
            <template #header>
              <div>
                <h2 class="text-base font-semibold text-default">{{ t('admin.rules.newTitle') }}</h2>
                <p class="text-sm text-muted">
                  {{ t('admin.rules.newDescription') }}
                </p>
              </div>
            </template>
            <div class="space-y-4">
              <div class="grid gap-4 md:grid-cols-3">
                <UFormField :label="t('admin.rules.scope')">
                  <USelect v-model="ruleScope" :items="ruleScopeOptions" value-key="value" class="w-full" />
                </UFormField>
                <UFormField v-if="ruleScope === 'project'" :label="t('admin.rules.projectUuid')" required>
                  <UInput
                    v-model="ruleProjectId"
                    :placeholder="t('admin.rules.projectUuidPlaceholder')"
                    class="w-full"
                  />
                </UFormField>
                <UFormField :label="t('admin.rules.role')">
                  <USelect v-model="ruleRole" :items="ruleRoleOptions" value-key="value" class="w-full" />
                </UFormField>
              </div>
              <ConditionBuilder v-model="ruleConditions" />
              <div class="flex justify-end">
                <UButton
                  icon="i-lucide-plus"
                  :label="t('admin.rules.create')"
                  :loading="savingRule"
                  @click="createRule"
                />
              </div>
            </div>
          </UCard>
        </div>

        <!-- Grants -->
        <div v-if="tab === 'grants'" class="space-y-4">
          <UCard v-if="grants.length === 0">
            <div class="py-6 text-center text-sm text-muted">{{ t('admin.grants.empty') }}</div>
          </UCard>
          <UCard v-for="grant in grants" :key="grant.id">
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div class="space-y-1">
                <div class="flex flex-wrap items-center gap-2">
                  <span class="text-sm font-semibold text-default">{{ grant.displayName || grant.githubLogin }}</span>
                  <span class="text-xs text-muted">@{{ grant.githubLogin }}</span>
                  <UBadge :color="grant.scope === 'platform' ? 'primary' : 'info'" variant="subtle">
                    {{ roleLabel(grant.role) }}
                  </UBadge>
                  <UBadge color="neutral" variant="outline" size="sm">
                    {{ grant.scope === 'platform' ? t('admin.grants.platformScope') : t('admin.grants.projectScope') }}
                  </UBadge>
                </div>
                <div class="text-xs text-muted">
                  {{ t('admin.grants.userUuid', { id: grant.userId }) }}
                  <span v-if="grant.projectName"> · {{ t('admin.grants.project', { name: grant.projectName }) }}</span>
                  <span v-if="grant.projectId"> {{ t('admin.grants.projectWithId', { id: grant.projectId }) }}</span>
                  · {{ t('admin.grants.grantedAt', { date: formatDate(grant.createdAt) }) }}
                </div>
              </div>
              <UButton
                :label="t('admin.grants.revoke')"
                color="error"
                variant="subtle"
                size="xs"
                @click="revokeGrant(grant)"
              />
            </div>
          </UCard>

          <UCard>
            <template #header>
              <div>
                <h2 class="text-base font-semibold text-default">{{ t('admin.grants.newTitle') }}</h2>
                <p class="text-sm text-muted">{{ t('admin.grants.newDescription') }}</p>
              </div>
            </template>
            <div class="space-y-4">
              <div class="grid gap-4 md:grid-cols-2">
                <UFormField
                  :label="t('admin.grants.userUuidLabel')"
                  required
                  :hint="t('admin.grants.userUuidHint')"
                >
                  <UInput
                    v-model="grantUserId"
                    :placeholder="t('admin.grants.userUuidPlaceholder')"
                    class="w-full"
                  />
                </UFormField>
                <UFormField :label="t('admin.grants.scope')">
                  <USelect v-model="grantScope" :items="grantScopeOptions" value-key="value" class="w-full" />
                </UFormField>
                <UFormField v-if="grantScope === 'project'" :label="t('admin.rules.projectUuid')" required>
                  <UInput
                    v-model="grantProjectId"
                    :placeholder="t('admin.rules.projectUuidPlaceholder')"
                    class="w-full"
                  />
                </UFormField>
                <UFormField :label="t('admin.grants.role')">
                  <USelect v-model="grantRole" :items="grantRoleOptions" value-key="value" class="w-full" />
                </UFormField>
              </div>
              <div class="flex justify-end">
                <UButton
                  icon="i-lucide-user-plus"
                  :label="t('admin.grants.create')"
                  :loading="savingGrant"
                  @click="createGrant"
                />
              </div>
            </div>
          </UCard>
        </div>

        <!-- Host keys -->
        <div v-if="tab === 'host-keys'" class="space-y-4">
          <UAlert
            color="info"
            variant="subtle"
            icon="i-lucide-shield-check"
            :title="t('admin.hostKeys.title')"
            :description="t('admin.hostKeys.description')"
          />
          <UCard v-if="hostKeys.length === 0">
            <div class="py-6 text-center text-sm text-muted">{{ t('admin.hostKeys.empty') }}</div>
          </UCard>
          <UCard v-for="key in hostKeys" :key="key.id">
            <div class="space-y-2">
              <div class="flex flex-wrap items-center gap-2">
                <UBadge color="primary" variant="subtle">{{ key.keyType }}</UBadge>
                <span class="font-mono text-sm text-default">{{ key.host }}:{{ key.port }}</span>
                <UBadge color="neutral" variant="outline" size="sm">{{ t('admin.hostKeys.confirmed') }}</UBadge>
              </div>
              <div class="text-xs text-muted">
                {{
                  t('admin.hostKeys.fingerprint', {
                    fingerprint: key.fingerprintSha256,
                    date: formatDate(key.confirmedAt)
                  })
                }}
              </div>
              <pre class="pt-code max-h-28 overflow-auto rounded-md bg-elevated p-2 text-xs text-default">{{ key.publicKey }}</pre>
            </div>
          </UCard>

          <UCard>
            <template #header>
              <h2 class="text-base font-semibold text-default">{{ t('admin.hostKeys.addTitle') }}</h2>
            </template>
            <div class="space-y-4">
              <div class="grid gap-4 md:grid-cols-3">
                <UFormField :label="t('admin.hostKeys.host')" required>
                  <UInput
                    v-model="hostKeyForm.host"
                    :placeholder="t('admin.hostKeys.hostPlaceholder')"
                    class="w-full"
                  />
                </UFormField>
                <UFormField :label="t('admin.hostKeys.port')" required>
                  <UInput v-model.number="hostKeyForm.port" type="number" min="1" max="65535" class="w-full" />
                </UFormField>
                <UFormField :label="t('admin.hostKeys.keyType')">
                  <USelect v-model="hostKeyForm.keyType" :items="hostKeyTypes" value-key="value" class="w-full" />
                </UFormField>
              </div>
              <UFormField
                :label="t('admin.hostKeys.fingerprintLabel')"
                required
                :hint="t('admin.hostKeys.fingerprintHint')"
              >
                <UInput
                  v-model="hostKeyForm.fingerprint"
                  :placeholder="t('admin.hostKeys.fingerprintPlaceholder')"
                  class="w-full"
                />
              </UFormField>
              <UFormField :label="t('admin.hostKeys.publicKey')" required>
                <UTextarea
                  v-model="hostKeyForm.publicKey"
                  :rows="3"
                  :placeholder="t('admin.hostKeys.publicKeyPlaceholder')"
                  class="w-full"
                />
              </UFormField>
              <div class="flex justify-end">
                <UButton
                  icon="i-lucide-shield-plus"
                  :label="t('admin.hostKeys.confirm')"
                  :loading="savingHostKey"
                  @click="addHostKey"
                />
              </div>
            </div>
          </UCard>
        </div>
      </div>
    </template>
  </UDashboardPanel>
</template>

<script setup lang="ts">
import type {
  AdminUsersResponse,
  AdminUser,
  GrantsResponse,
  GrantInfo,
  HostKeysResponse,
  HostKey,
  PermissionRule,
  RuleCondition,
  RulesResponse
} from '~/types/api'
import { useI18n } from '~/i18n'
import { errorMessage } from '~/utils/api-error'
import {
  formatDate,
  roleLabel,
  summarizeRuleConditions
} from '~/utils/conditions'

definePageMeta({ layout: 'dashboard' })

const api = useApi()
const toast = useToast()
const session = useAuthSession().session
const { t } = useI18n()
const isAdmin = computed(() => Boolean(session.value?.platform.admin))

const tabs = computed(() => [
  { label: t('admin.tabs.users'), value: 'users', icon: 'i-lucide-users' },
  { label: t('admin.tabs.rules'), value: 'rules', icon: 'i-lucide-list-checks' },
  { label: t('admin.tabs.grants'), value: 'grants', icon: 'i-lucide-user-check' },
  { label: t('admin.tabs.hostKeys'), value: 'host-keys', icon: 'i-lucide-key-square' }
])
const tab = ref('users')

function factsStatusLabel(status: string): string {
  if (status === 'missing' || status === 'ok' || status === 'partial' || status === 'error') {
    return t(`admin.users.factsStatus.${status}`)
  }
  return status
}

async function loadAll() {
  const [users, rules, grants, hostKeys] = await Promise.all([
    api.get<AdminUsersResponse>('/api/v1/admin/users'),
    api.get<RulesResponse>('/api/v1/admin/rules'),
    api.get<GrantsResponse>('/api/v1/admin/grants'),
    api.get<HostKeysResponse>('/api/v1/admin/host-keys')
  ])
  return {
    users: users.users,
    rules: rules.rules,
    grants: grants.grants,
    hostKeys: hostKeys.hostKeys
  }
}

const { data: initialData, error: initialError } = await useAsyncData('admin-initial', async () => {
  if (!isAdmin.value) {
    return { users: [] as AdminUser[], rules: [] as PermissionRule[], grants: [] as GrantInfo[], hostKeys: [] as HostKey[] }
  }
  return await loadAll()
})

const users = ref<AdminUser[]>(initialData.value?.users ?? [])
const rules = ref<PermissionRule[]>(initialData.value?.rules ?? [])
const grants = ref<GrantInfo[]>(initialData.value?.grants ?? [])
const hostKeys = ref<HostKey[]>(initialData.value?.hostKeys ?? [])
const loading = ref(false)
const pageError = computed(() => (initialError.value ? errorMessage(initialError.value) : ''))

async function refreshAll() {
  if (!isAdmin.value) return
  loading.value = true
  try {
    const result = await loadAll()
    users.value = result.users
    rules.value = result.rules
    grants.value = result.grants
    hostKeys.value = result.hostKeys
  } catch (err) {
    toast.add({
      title: t('admin.toast.refreshFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  } finally {
    loading.value = false
  }
}

async function copyText(text: string, title: string) {
  try {
    await navigator.clipboard.writeText(text)
    toast.add({ title, color: 'success', icon: 'i-lucide-copy' })
  } catch {
    toast.add({ title: t('common.copyFailed'), color: 'warning', icon: 'i-lucide-triangle-alert' })
  }
}

// Users
const userSearch = ref('')
const userSearching = ref(false)

async function searchUsers() {
  userSearching.value = true
  try {
    const query = userSearch.value.trim() ? `?search=${encodeURIComponent(userSearch.value.trim())}` : ''
    const res = await api.get<AdminUsersResponse>(`/api/v1/admin/users${query}`)
    users.value = res.users
  } catch (err) {
    toast.add({
      title: t('admin.toast.searchFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  } finally {
    userSearching.value = false
  }
}

// Rules
const ruleScope = ref<'platform' | 'project'>('platform')
const ruleProjectId = ref('')
const ruleRole = ref('platform_reviewer')
const ruleConditions = ref<RuleCondition[]>([])
const savingRule = ref(false)

const ruleScopeOptions = computed(() => [
  { label: t('admin.rules.scopeOptions.platform'), value: 'platform' },
  { label: t('admin.rules.scopeOptions.project'), value: 'project' }
])

const ruleRoleOptions = computed(() => {
  if (ruleScope.value === 'platform') {
    return [{ label: t('admin.rules.roleOptions.platformReviewer'), value: 'platform_reviewer' }]
  }
  return [
    { label: t('admin.rules.roleOptions.member'), value: 'member' },
    { label: t('admin.rules.roleOptions.reviewer'), value: 'reviewer' },
    { label: t('admin.rules.roleOptions.manager'), value: 'manager' }
  ]
})

watch(ruleScope, (value) => {
  ruleRole.value = value === 'platform' ? 'platform_reviewer' : 'member'
})

async function createRule() {
  if (ruleConditions.value.length === 0) {
    toast.add({ title: t('admin.toast.ruleConditionRequired'), color: 'warning', icon: 'i-lucide-triangle-alert' })
    return
  }
  if (ruleScope.value === 'project' && !ruleProjectId.value.trim()) {
    toast.add({ title: t('admin.toast.projectUuidRequired'), color: 'warning', icon: 'i-lucide-triangle-alert' })
    return
  }
  savingRule.value = true
  try {
    const payload: Record<string, unknown> = {
      scope: ruleScope.value,
      role: ruleRole.value,
      conditions: ruleConditions.value
    }
    if (ruleScope.value === 'project') payload.projectId = ruleProjectId.value.trim()
    await api.post('/api/v1/admin/rules', payload)
    ruleConditions.value = []
    ruleProjectId.value = ''
    toast.add({ title: t('admin.toast.ruleCreated'), color: 'success', icon: 'i-lucide-check' })
    await refreshAll()
  } catch (err) {
    toast.add({
      title: t('admin.toast.ruleCreateFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  } finally {
    savingRule.value = false
  }
}

async function toggleRule(rule: PermissionRule) {
  try {
    await api.patch(`/api/v1/rules/${rule.id}`, { enabled: !rule.enabled })
    toast.add({
      title: rule.enabled ? t('admin.toast.ruleDisabled') : t('admin.toast.ruleEnabled'),
      color: 'success',
      icon: 'i-lucide-check'
    })
    await refreshAll()
  } catch (err) {
    toast.add({
      title: t('admin.toast.ruleUpdateFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  }
}

// Grants
const grantUserId = ref('')
const grantScope = ref<'platform' | 'project'>('platform')
const grantProjectId = ref('')
const grantRole = ref('platform_reviewer')
const savingGrant = ref(false)

const grantScopeOptions = computed(() => [
  { label: t('admin.grants.scopeOptions.platform'), value: 'platform' },
  { label: t('admin.grants.scopeOptions.project'), value: 'project' }
])

const grantRoleOptions = computed(() => {
  if (grantScope.value === 'platform') {
    return [
      { label: t('admin.grants.roleOptions.platformAdmin'), value: 'platform_admin' },
      { label: t('admin.grants.roleOptions.platformReviewer'), value: 'platform_reviewer' }
    ]
  }
  return [
    { label: t('admin.grants.roleOptions.member'), value: 'member' },
    { label: t('admin.grants.roleOptions.reviewer'), value: 'reviewer' },
    { label: t('admin.grants.roleOptions.manager'), value: 'manager' }
  ]
})

watch(grantScope, (value) => {
  grantRole.value = value === 'platform' ? 'platform_reviewer' : 'member'
})

async function createGrant() {
  if (!grantUserId.value.trim()) {
    toast.add({ title: t('admin.toast.userUuidRequired'), color: 'warning', icon: 'i-lucide-triangle-alert' })
    return
  }
  if (grantScope.value === 'project' && !grantProjectId.value.trim()) {
    toast.add({ title: t('admin.toast.projectUuidRequired'), color: 'warning', icon: 'i-lucide-triangle-alert' })
    return
  }
  savingGrant.value = true
  try {
    const payload: Record<string, unknown> = {
      userId: grantUserId.value.trim(),
      scope: grantScope.value,
      role: grantRole.value
    }
    if (grantScope.value === 'project') payload.projectId = grantProjectId.value.trim()
    await api.post('/api/v1/admin/grants', payload)
    grantUserId.value = ''
    toast.add({ title: t('admin.toast.grantCreated'), color: 'success', icon: 'i-lucide-check' })
    await refreshAll()
  } catch (err) {
    toast.add({
      title: t('admin.toast.grantCreateFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  } finally {
    savingGrant.value = false
  }
}

async function revokeGrant(grant: GrantInfo) {
  if (
    typeof window !== 'undefined' &&
    !window.confirm(
      t('admin.revokeConfirm', { login: grant.githubLogin, role: roleLabel(grant.role) })
    )
  ) {
    return
  }
  try {
    await api.post(`/api/v1/grants/${grant.id}/revoke`, {})
    toast.add({ title: t('admin.toast.grantRevoked'), color: 'success', icon: 'i-lucide-check' })
    await refreshAll()
  } catch (err) {
    toast.add({
      title: t('admin.toast.grantRevokeFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  }
}

// Host keys
const hostKeyTypes = [
  { label: 'ssh-ed25519', value: 'ssh-ed25519' },
  { label: 'ecdsa-sha2-nistp256', value: 'ecdsa-sha2-nistp256' },
  { label: 'ecdsa-sha2-nistp384', value: 'ecdsa-sha2-nistp384' },
  { label: 'ecdsa-sha2-nistp521', value: 'ecdsa-sha2-nistp521' },
  { label: 'ssh-rsa', value: 'ssh-rsa' }
]
const hostKeyForm = reactive({
  host: '',
  port: 22,
  keyType: 'ssh-ed25519',
  publicKey: '',
  fingerprint: ''
})
const savingHostKey = ref(false)

async function addHostKey() {
  if (!hostKeyForm.host.trim() || !hostKeyForm.publicKey.trim() || !hostKeyForm.fingerprint.trim()) {
    toast.add({ title: t('admin.toast.hostKeyRequired'), color: 'warning', icon: 'i-lucide-triangle-alert' })
    return
  }
  savingHostKey.value = true
  try {
    await api.post('/api/v1/admin/host-keys', {
      host: hostKeyForm.host.trim(),
      port: Number(hostKeyForm.port),
      keyType: hostKeyForm.keyType,
      publicKey: hostKeyForm.publicKey.trim(),
      fingerprintSha256: hostKeyForm.fingerprint.trim()
    })
    hostKeyForm.host = ''
    hostKeyForm.port = 22
    hostKeyForm.publicKey = ''
    hostKeyForm.fingerprint = ''
    toast.add({ title: t('admin.toast.hostKeyAdded'), color: 'success', icon: 'i-lucide-check' })
    await refreshAll()
  } catch (err) {
    toast.add({
      title: t('admin.toast.hostKeyFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  } finally {
    savingHostKey.value = false
  }
}
</script>
