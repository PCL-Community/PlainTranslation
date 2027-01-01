<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar title="平台管理">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #right>
          <UButton
            v-if="isAdmin"
            icon="i-lucide-refresh-cw"
            label="刷新数据"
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
        title="仅平台管理员可访问"
        description="平台管理页用于查看 GitHub 属性、维护平台规则、人工授权和固定 SSH 主机密钥。"
      />

      <div v-else class="space-y-5">
        <UAlert v-if="pageError" color="error" variant="subtle" icon="i-lucide-circle-alert" :description="pageError" />

        <!-- Users -->
        <div v-if="tab === 'users'" class="space-y-4">
          <UCard>
            <div class="flex flex-wrap items-end gap-2">
              <UFormField label="搜索用户" class="min-w-60 flex-1">
                <UInput v-model="userSearch" icon="i-lucide-search" placeholder="GitHub 登录名或显示名" class="w-full" />
              </UFormField>
              <UButton label="搜索" :loading="userSearching" @click="searchUsers" />
              <UButton label="清空" color="neutral" variant="ghost" @click="userSearch = ''; searchUsers()" />
            </div>
          </UCard>

          <UCard v-if="users.length === 0">
            <div class="py-6 text-center text-sm text-muted">没有找到已登录用户。</div>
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
                    属性：{{ user.factsStatus }}
                  </UBadge>
                </div>
                <div class="flex flex-wrap items-center gap-2 text-xs text-muted">
                  <span>平台用户 UUID：<span class="font-mono text-default">{{ user.id }}</span></span>
                  <UButton
                    icon="i-lucide-copy"
                    color="neutral"
                    variant="ghost"
                    size="xs"
                    aria-label="复制用户 UUID"
                    @click="copyText(user.id, '用户 UUID 已复制')"
                  />
                </div>
                <div class="grid gap-1 text-xs text-muted sm:grid-cols-2">
                  <div>GitHub 注册：{{ formatDate(user.accountCreatedAt) }}</div>
                  <div>已验证主邮箱域名：{{ user.emailVerified ? (user.primaryEmailDomain || '未知') : '未验证' }}</div>
                  <div>属性同步：{{ formatDate(user.factsSyncedAt) }}</div>
                </div>
                <div class="flex flex-wrap gap-1.5">
                  <UBadge v-for="org in user.orgs" :key="org.orgId" color="info" variant="subtle" size="sm">
                    组织 {{ org.login }}（{{ org.orgId }}）
                  </UBadge>
                  <UBadge v-for="team in user.teams" :key="team.teamId" color="primary" variant="subtle" size="sm">
                    团队 {{ team.slug }}（{{ team.teamId }}）
                  </UBadge>
                  <span v-if="user.orgs.length === 0 && user.teams.length === 0" class="text-xs text-muted">无可见组织/团队</span>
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
                    {{ rule.scope === 'platform' ? '平台规则' : '项目规则' }}
                  </UBadge>
                  <UBadge color="neutral" variant="outline">{{ roleLabel(rule.role) }}</UBadge>
                  <UBadge :color="rule.enabled ? 'success' : 'neutral'" variant="subtle">
                    {{ rule.enabled ? '已启用' : '已停用' }}
                  </UBadge>
                  <span class="text-xs text-muted">v{{ rule.version }}</span>
                  <span v-if="rule.projectId" class="text-xs text-muted">项目 <span class="font-mono">{{ rule.projectId }}</span></span>
                </div>
                <ul class="list-inside list-disc space-y-0.5 text-sm text-muted">
                  <li v-for="(line, i) in summarizeRuleConditions(rule.conditions)" :key="i">{{ line }}</li>
                </ul>
              </div>
              <UButton
                :label="rule.enabled ? '停用' : '启用'"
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
                <h2 class="text-base font-semibold text-default">新增规则</h2>
                <p class="text-sm text-muted">
                  规则按 GitHub 账号年龄、已验证邮箱域名、组织/团队数字 ID 匹配，多个条件之间为“并且”。规则不能授予平台管理员。
                </p>
              </div>
            </template>
            <div class="space-y-4">
              <div class="grid gap-4 md:grid-cols-3">
                <UFormField label="规则范围">
                  <USelect v-model="ruleScope" :items="ruleScopeOptions" value-key="value" class="w-full" />
                </UFormField>
                <UFormField v-if="ruleScope === 'project'" label="项目 UUID" required>
                  <UInput v-model="ruleProjectId" placeholder="项目 UUID" class="w-full" />
                </UFormField>
                <UFormField label="授予角色">
                  <USelect v-model="ruleRole" :items="ruleRoleOptions" value-key="value" class="w-full" />
                </UFormField>
              </div>
              <ConditionBuilder v-model="ruleConditions" />
              <div class="flex justify-end">
                <UButton icon="i-lucide-plus" label="创建规则" :loading="savingRule" @click="createRule" />
              </div>
            </div>
          </UCard>
        </div>

        <!-- Grants -->
        <div v-if="tab === 'grants'" class="space-y-4">
          <UCard v-if="grants.length === 0">
            <div class="py-6 text-center text-sm text-muted">当前没有有效的人工授权。</div>
          </UCard>
          <UCard v-for="grant in grants" :key="grant.id">
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div class="space-y-1">
                <div class="flex flex-wrap items-center gap-2">
                  <span class="text-sm font-semibold text-default">{{ grant.displayName || grant.githubLogin }}</span>
                  <span class="text-xs text-muted">@{{ grant.githubLogin }}</span>
                  <UBadge :color="grant.scope === 'platform' ? 'primary' : 'info'" variant="subtle">{{ roleLabel(grant.role) }}</UBadge>
                  <UBadge color="neutral" variant="outline" size="sm">{{ grant.scope === 'platform' ? '平台范围' : '项目范围' }}</UBadge>
                </div>
                <div class="text-xs text-muted">
                  用户 UUID <span class="font-mono">{{ grant.userId }}</span>
                  <span v-if="grant.projectName"> · 项目 {{ grant.projectName }}</span>
                  <span v-if="grant.projectId">（<span class="font-mono">{{ grant.projectId }}</span>）</span>
                  · 授予于 {{ formatDate(grant.createdAt) }}
                </div>
              </div>
              <UButton label="撤销" color="error" variant="subtle" size="xs" @click="revokeGrant(grant)" />
            </div>
          </UCard>

          <UCard>
            <template #header>
              <div>
                <h2 class="text-base font-semibold text-default">新增人工授权</h2>
                <p class="text-sm text-muted">人工授权不受 GitHub 属性变化影响，只能由授权人撤销。平台管理员只能通过人工授权产生。</p>
              </div>
            </template>
            <div class="space-y-4">
              <div class="grid gap-4 md:grid-cols-2">
                <UFormField label="用户 UUID" required hint="在上方用户列表复制">
                  <UInput v-model="grantUserId" placeholder="用户 UUID" class="w-full" />
                </UFormField>
                <UFormField label="授权范围">
                  <USelect v-model="grantScope" :items="grantScopeOptions" value-key="value" class="w-full" />
                </UFormField>
                <UFormField v-if="grantScope === 'project'" label="项目 UUID" required>
                  <UInput v-model="grantProjectId" placeholder="项目 UUID" class="w-full" />
                </UFormField>
                <UFormField label="授予角色">
                  <USelect v-model="grantRole" :items="grantRoleOptions" value-key="value" class="w-full" />
                </UFormField>
              </div>
              <div class="flex justify-end">
                <UButton icon="i-lucide-user-plus" label="创建人工授权" :loading="savingGrant" @click="createGrant" />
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
            title="SSH 主机密钥固定"
            description="同步器只信任预置的 GitHub 官方主机密钥和这里确认过的自建主机密钥。添加前请通过服务商发布的可信渠道核对 SHA256 指纹，再粘贴对应的 known_hosts 公钥行。"
          />
          <UCard v-if="hostKeys.length === 0">
            <div class="py-6 text-center text-sm text-muted">还没有额外固定的自建 SSH 主机密钥。</div>
          </UCard>
          <UCard v-for="key in hostKeys" :key="key.id">
            <div class="space-y-2">
              <div class="flex flex-wrap items-center gap-2">
                <UBadge color="primary" variant="subtle">{{ key.keyType }}</UBadge>
                <span class="font-mono text-sm text-default">{{ key.host }}:{{ key.port }}</span>
                <UBadge color="neutral" variant="outline" size="sm">已确认</UBadge>
              </div>
              <div class="text-xs text-muted">指纹：<span class="font-mono">{{ key.fingerprintSha256 }}</span> · 确认于 {{ formatDate(key.confirmedAt) }}</div>
              <pre class="pt-code max-h-28 overflow-auto rounded-md bg-elevated p-2 text-xs text-default">{{ key.publicKey }}</pre>
            </div>
          </UCard>

          <UCard>
            <template #header>
              <h2 class="text-base font-semibold text-default">添加已核验的 SSH 主机密钥</h2>
            </template>
            <div class="space-y-4">
              <div class="grid gap-4 md:grid-cols-3">
                <UFormField label="主机名" required>
                  <UInput v-model="hostKeyForm.host" placeholder="git.example.com" class="w-full" />
                </UFormField>
                <UFormField label="端口" required>
                  <UInput v-model.number="hostKeyForm.port" type="number" min="1" max="65535" class="w-full" />
                </UFormField>
                <UFormField label="密钥类型">
                  <USelect v-model="hostKeyForm.keyType" :items="hostKeyTypes" value-key="value" class="w-full" />
                </UFormField>
              </div>
              <UFormField label="SHA256 指纹" required hint="格式 SHA256:<base64>，来自服务商文档或人工核对">
                <UInput v-model="hostKeyForm.fingerprint" placeholder="SHA256:..." class="w-full" />
              </UFormField>
              <UFormField label="known_hosts 公钥 blob（base64）" required>
                <UTextarea v-model="hostKeyForm.publicKey" :rows="3" placeholder="AAAAC3NzaC1lZDI1NTE5AAAA..." class="w-full" />
              </UFormField>
              <div class="flex justify-end">
                <UButton icon="i-lucide-shield-plus" label="确认并固定" :loading="savingHostKey" @click="addHostKey" />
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
const isAdmin = computed(() => Boolean(session.value?.platform.admin))

const tabs = [
  { label: '用户', value: 'users', icon: 'i-lucide-users' },
  { label: '权限规则', value: 'rules', icon: 'i-lucide-list-checks' },
  { label: '人工授权', value: 'grants', icon: 'i-lucide-user-check' },
  { label: 'SSH 主机密钥', value: 'host-keys', icon: 'i-lucide-key-square' }
]
const tab = ref('users')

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
    toast.add({ title: '刷新管理数据失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
  } finally {
    loading.value = false
  }
}

async function copyText(text: string, title: string) {
  try {
    await navigator.clipboard.writeText(text)
    toast.add({ title, color: 'success', icon: 'i-lucide-copy' })
  } catch {
    toast.add({ title: '复制失败', color: 'warning', icon: 'i-lucide-triangle-alert' })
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
    toast.add({ title: '搜索用户失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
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

const ruleScopeOptions = [
  { label: '平台规则（对所有可访问项目生效）', value: 'platform' },
  { label: '项目规则（仅对一个项目生效）', value: 'project' }
]

const ruleRoleOptions = computed(() => {
  if (ruleScope.value === 'platform') {
    return [{ label: '平台评审者（全局评审权限）', value: 'platform_reviewer' }]
  }
  return [
    { label: '项目成员（可访问受限项目）', value: 'member' },
    { label: '项目评审者（可评审、定稿）', value: 'reviewer' },
    { label: '项目管理者（可管理部件与同步）', value: 'manager' }
  ]
})

watch(ruleScope, (value) => {
  ruleRole.value = value === 'platform' ? 'platform_reviewer' : 'member'
})

async function createRule() {
  if (ruleConditions.value.length === 0) {
    toast.add({ title: '至少添加一个规则条件', color: 'warning', icon: 'i-lucide-triangle-alert' })
    return
  }
  if (ruleScope.value === 'project' && !ruleProjectId.value.trim()) {
    toast.add({ title: '请填写项目 UUID', color: 'warning', icon: 'i-lucide-triangle-alert' })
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
    toast.add({ title: '规则已创建', color: 'success', icon: 'i-lucide-check' })
    await refreshAll()
  } catch (err) {
    toast.add({ title: '创建规则失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
  } finally {
    savingRule.value = false
  }
}

async function toggleRule(rule: PermissionRule) {
  try {
    await api.patch(`/api/v1/rules/${rule.id}`, { enabled: !rule.enabled })
    toast.add({ title: rule.enabled ? '规则已停用' : '规则已启用', color: 'success', icon: 'i-lucide-check' })
    await refreshAll()
  } catch (err) {
    toast.add({ title: '更新规则失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
  }
}

// Grants
const grantUserId = ref('')
const grantScope = ref<'platform' | 'project'>('platform')
const grantProjectId = ref('')
const grantRole = ref('platform_reviewer')
const savingGrant = ref(false)

const grantScopeOptions = [
  { label: '平台范围', value: 'platform' },
  { label: '项目范围', value: 'project' }
]

const grantRoleOptions = computed(() => {
  if (grantScope.value === 'platform') {
    return [
      { label: '平台管理员（人工授予，谨慎使用）', value: 'platform_admin' },
      { label: '平台评审者（所有可访问项目）', value: 'platform_reviewer' }
    ]
  }
  return [
    { label: '项目成员', value: 'member' },
    { label: '项目评审者', value: 'reviewer' },
    { label: '项目管理者', value: 'manager' }
  ]
})

watch(grantScope, (value) => {
  grantRole.value = value === 'platform' ? 'platform_reviewer' : 'member'
})

async function createGrant() {
  if (!grantUserId.value.trim()) {
    toast.add({ title: '请填写用户 UUID', color: 'warning', icon: 'i-lucide-triangle-alert' })
    return
  }
  if (grantScope.value === 'project' && !grantProjectId.value.trim()) {
    toast.add({ title: '请填写项目 UUID', color: 'warning', icon: 'i-lucide-triangle-alert' })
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
    toast.add({ title: '人工授权已创建', color: 'success', icon: 'i-lucide-check' })
    await refreshAll()
  } catch (err) {
    toast.add({ title: '创建授权失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
  } finally {
    savingGrant.value = false
  }
}

async function revokeGrant(grant: GrantInfo) {
  if (typeof window !== 'undefined' && !window.confirm(`确认撤销 @${grant.githubLogin} 的“${roleLabel(grant.role)}”授权？`)) return
  try {
    await api.post(`/api/v1/grants/${grant.id}/revoke`, {})
    toast.add({ title: '授权已撤销', color: 'success', icon: 'i-lucide-check' })
    await refreshAll()
  } catch (err) {
    toast.add({ title: '撤销授权失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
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
    toast.add({ title: '请填写主机名、公钥和指纹', color: 'warning', icon: 'i-lucide-triangle-alert' })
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
    toast.add({ title: 'SSH 主机密钥已固定', color: 'success', icon: 'i-lucide-check' })
    await refreshAll()
  } catch (err) {
    toast.add({ title: '添加主机密钥失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
  } finally {
    savingHostKey.value = false
  }
}
</script>
