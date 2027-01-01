<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar title="项目设置">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #right>
          <UButton
            :to="`/projects/${projectId}`"
            icon="i-lucide-arrow-left"
            label="返回项目"
            color="neutral"
            variant="ghost"
          />
        </template>
      </UDashboardNavbar>
    </template>

    <template #body>
      <div class="space-y-6">
        <UAlert
          v-if="loadError"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          title="无法加载项目设置"
          :description="loadError"
        >
          <template #actions>
            <UButton label="重试" color="error" variant="subtle" @click="reload()" />
          </template>
        </UAlert>

        <UAlert
          v-else-if="project && !project.capabilities.canManage"
          color="warning"
          variant="subtle"
          icon="i-lucide-lock"
          title="仅项目管理者可修改设置"
          description="你可以查看此页面，但保存设置、规则和授权会被服务器拒绝。"
        />

        <template v-if="project">
          <UCard>
            <template #header>
              <div>
                <h2 class="text-base font-semibold text-default">基本设置与定稿策略</h2>
                <p class="text-sm text-muted">项目语言、可见性、投票门槛和同步间隔。源语言创建后不可更改。</p>
              </div>
            </template>
            <div class="space-y-4">
              <UAlert v-if="settingsError" color="error" variant="subtle" icon="i-lucide-circle-alert" :description="settingsError" />
              <div class="grid gap-4 md:grid-cols-2">
                <UFormField label="项目名称" required>
                  <UInput v-model="settings.name" maxlength="120" class="w-full" />
                </UFormField>
                <UFormField label="可见性">
                  <USelect v-model="settings.visibility" :items="visibilityOptions" value-key="value" class="w-full" />
                </UFormField>
              </div>
              <UFormField label="描述">
                <UTextarea v-model="settings.description" :rows="3" maxlength="4000" class="w-full" />
              </UFormField>
              <div class="grid gap-4 md:grid-cols-3">
                <UFormField label="源语言" hint="不可修改">
                  <UInput :model-value="project.sourceLocale" disabled class="w-full" />
                </UFormField>
                <UFormField label="参考语言" hint="必须不同于源语言；留空表示不修改">
                  <UInput v-model="settings.referenceLocale" class="w-full" />
                </UFormField>
                <UFormField label="目标语言" hint="逗号分隔">
                  <UInput v-model="settings.targetLocalesInput" class="w-full" />
                </UFormField>
              </div>
              <div class="grid gap-4 md:grid-cols-4">
                <UFormField label="定稿方式">
                  <USelect v-model="settings.finalizeMode" :items="finalizeOptions" value-key="value" class="w-full" />
                </UFormField>
                <UFormField label="最低票数">
                  <UInput v-model.number="settings.voteMinVotes" type="number" min="1" max="1000" class="w-full" />
                </UFormField>
                <UFormField label="最低参与人数">
                  <UInput v-model.number="settings.voteMinParticipants" type="number" min="1" max="10000" class="w-full" />
                </UFormField>
                <UFormField label="投票时长（小时）">
                  <UInput v-model.number="settings.voteDurationHours" type="number" min="1" max="2160" class="w-full" />
                </UFormField>
              </div>
              <UFormField label="定时同步间隔（分钟）">
                <UInput v-model.number="settings.syncIntervalMinutes" type="number" min="1" max="10080" class="w-full max-w-xs" />
              </UFormField>
              <div class="flex justify-end">
                <UButton label="保存项目设置" :loading="savingSettings" :disabled="!project.capabilities.canManage" @click="saveSettings" />
              </div>
            </div>
          </UCard>

          <UCard>
            <template #header>
              <div>
                <h2 class="text-base font-semibold text-default">项目权限规则</h2>
                <p class="text-sm text-muted">
                  根据 GitHub 属性自动授予项目成员、评审或管理角色。多个条件之间为“并且”；手动授权不受规则撤销影响。
                </p>
              </div>
            </template>
            <div class="space-y-4">
              <div v-if="rules.length === 0" class="text-sm text-muted">还没有项目规则。</div>
              <div v-for="rule in rules" :key="rule.id" class="rounded-lg border border-default p-3">
                <div class="flex flex-wrap items-start justify-between gap-2">
                  <div class="space-y-1">
                    <div class="flex flex-wrap items-center gap-2">
                      <UBadge color="primary" variant="subtle">{{ roleLabel(rule.role) }}</UBadge>
                      <UBadge :color="rule.enabled ? 'success' : 'neutral'" variant="subtle">
                        {{ rule.enabled ? '已启用' : '已停用' }}
                      </UBadge>
                      <span class="text-xs text-muted">v{{ rule.version }}</span>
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
                    :disabled="!project.capabilities.canManage"
                    @click="toggleRule(rule)"
                  />
                </div>
              </div>

              <div class="rounded-lg border border-dashed border-default p-3 space-y-3">
                <div class="text-sm font-medium text-default">新增项目规则</div>
                <UFormField label="授予角色">
                  <USelect v-model="newRule.role" :items="projectRoleOptions" value-key="value" class="w-full max-w-xs" />
                </UFormField>
                <ConditionBuilder v-model="newRule.conditions" />
                <div class="flex justify-end">
                  <UButton
                    icon="i-lucide-plus"
                    label="创建规则"
                    :loading="savingRule"
                    :disabled="!project.capabilities.canManage"
                    @click="createRule"
                  />
                </div>
              </div>
            </div>
          </UCard>

          <UCard>
            <template #header>
              <div>
                <h2 class="text-base font-semibold text-default">项目人工授权</h2>
                <p class="text-sm text-muted">手动授予项目成员、评审者或管理者身份；项目规则不能授予平台管理员，也不能绕过平台级规则。</p>
              </div>
            </template>
            <div class="space-y-4">
              <div v-if="grants.length === 0" class="text-sm text-muted">还没有人工授权。</div>
              <div v-for="grant in grants" :key="grant.id" class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-default p-3">
                <div class="space-y-0.5">
                  <div class="flex flex-wrap items-center gap-2">
                    <span class="font-medium text-default">{{ grant.displayName || grant.githubLogin }}</span>
                    <span class="text-xs text-muted">@{{ grant.githubLogin }}</span>
                    <UBadge color="primary" variant="subtle" size="sm">{{ roleLabel(grant.role) }}</UBadge>
                  </div>
                  <div class="text-xs text-muted">用户 ID：<span class="font-mono">{{ grant.userId }}</span> · 授予于 {{ formatDate(grant.createdAt) }}</div>
                </div>
                <UButton
                  label="撤销"
                  color="error"
                  variant="subtle"
                  size="xs"
                  :disabled="!project.capabilities.canManage"
                  @click="revokeGrant(grant)"
                />
              </div>

              <div class="grid gap-3 rounded-lg border border-dashed border-default p-3 md:grid-cols-[1fr_200px_auto] md:items-end">
                <UFormField label="用户 ID（UUID）" hint="用户首次 GitHub 登录后会生成，可在平台管理页查看">
                  <UInput v-model="newGrant.userId" placeholder="00000000-0000-0000-0000-000000000000" class="w-full" />
                </UFormField>
                <UFormField label="项目角色">
                  <USelect v-model="newGrant.role" :items="projectRoleOptions" value-key="value" class="w-full" />
                </UFormField>
                <UButton
                  icon="i-lucide-user-plus"
                  label="授权"
                  :loading="savingGrant"
                  :disabled="!project.capabilities.canManage"
                  @click="createGrant"
                />
              </div>
            </div>
          </UCard>
        </template>
      </div>
    </template>
  </UDashboardPanel>
</template>

<script setup lang="ts">
import type {
  GrantsResponse,
  GrantInfo,
  PermissionRule,
  Project,
  ProjectCapabilities,
  RuleCondition,
  RulesResponse
} from '~/types/api'
import { errorMessage } from '~/utils/api-error'
import {
  parseLocaleList,
  roleLabel,
  summarizeRuleConditions
} from '~/utils/conditions'

definePageMeta({ layout: 'dashboard' })

const route = useRoute()
const api = useApi()
const toast = useToast()
const projectId = computed(() => String(route.params.id))

async function loadAll() {
  const [project, rulesRes, grantsRes] = await Promise.all([
    api.get<Project & { capabilities: ProjectCapabilities }>(`/api/v1/projects/${projectId.value}`),
    api.get<RulesResponse>(`/api/v1/projects/${projectId.value}/rules`).catch(() => ({ rules: [] as PermissionRule[] })),
    api.get<GrantsResponse>(`/api/v1/projects/${projectId.value}/grants`).catch(() => ({ grants: [] as GrantInfo[] }))
  ])
  return { project, rules: rulesRes.rules, grants: grantsRes.grants }
}

const {
  data,
  error,
  refresh: reload
} = await useAsyncData(() => `project-settings-${projectId.value}`, loadAll, { watch: [projectId] })

const project = computed(() => data.value?.project ?? null)
const rules = computed(() => data.value?.rules ?? [])
const grants = computed(() => data.value?.grants ?? [])
const loadError = computed(() => (error.value ? errorMessage(error.value) : ''))

const visibilityOptions = [
  { label: '所有登录用户可见', value: 'authenticated' },
  { label: '受限项目（规则或授权）', value: 'restricted' }
]
const finalizeOptions = [
  { label: '人工评审定稿', value: 'manual' },
  { label: '按票数自动定稿', value: 'vote' }
]
const projectRoleOptions = [
  { label: '项目成员（可访问受限项目）', value: 'member' },
  { label: '项目评审者（可定稿、管理术语）', value: 'reviewer' },
  { label: '项目管理者（可管理部件、同步、规则）', value: 'manager' }
]

const settings = reactive({
  name: '',
  description: '',
  visibility: 'authenticated',
  referenceLocale: '',
  targetLocalesInput: '',
  finalizeMode: 'manual',
  voteMinVotes: 2,
  voteMinParticipants: 2,
  voteDurationHours: 168,
  syncIntervalMinutes: 15
})
const settingsError = ref('')
const savingSettings = ref(false)

function syncSettingsFromProject(p: Project | null) {
  if (!p) return
  settings.name = p.name
  settings.description = p.description
  settings.visibility = p.visibility
  settings.referenceLocale = p.referenceLocale ?? ''
  settings.targetLocalesInput = p.targetLocales.join(', ')
  settings.finalizeMode = p.finalizeMode
  settings.voteMinVotes = p.voteMinVotes
  settings.voteMinParticipants = p.voteMinParticipants
  settings.voteDurationHours = p.voteDurationHours
  settings.syncIntervalMinutes = p.syncIntervalMinutes
}
watch(project, syncSettingsFromProject, { immediate: true })

async function saveSettings() {
  settingsError.value = ''
  const targets = parseLocaleList(settings.targetLocalesInput)
  if (!settings.name.trim() || targets.length === 0) {
    settingsError.value = '项目名称和目标语言不能为空。'
    return
  }
  savingSettings.value = true
  try {
    const payload: Record<string, unknown> = {
      name: settings.name,
      description: settings.description,
      visibility: settings.visibility,
      targetLocales: targets,
      finalizeMode: settings.finalizeMode,
      voteMinVotes: Number(settings.voteMinVotes),
      voteMinParticipants: Number(settings.voteMinParticipants),
      voteDurationHours: Number(settings.voteDurationHours),
      syncIntervalMinutes: Number(settings.syncIntervalMinutes)
    }
    if (settings.referenceLocale.trim()) payload.referenceLocale = settings.referenceLocale.trim()
    await api.patch(`/api/v1/projects/${projectId.value}`, payload)
    toast.add({ title: '项目设置已保存', color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    settingsError.value = errorMessage(err)
  } finally {
    savingSettings.value = false
  }
}

const newRule = reactive<{ role: string; conditions: RuleCondition[] }>({
  role: 'reviewer',
  conditions: []
})
const savingRule = ref(false)

async function createRule() {
  if (newRule.conditions.length === 0) {
    toast.add({ title: '至少添加一个规则条件', color: 'warning', icon: 'i-lucide-triangle-alert' })
    return
  }
  savingRule.value = true
  try {
    await api.post(`/api/v1/projects/${projectId.value}/rules`, {
      role: newRule.role,
      conditions: newRule.conditions
    })
    newRule.conditions = []
    toast.add({ title: '项目规则已创建', color: 'success', icon: 'i-lucide-check' })
    await reload()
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
    await reload()
  } catch (err) {
    toast.add({ title: '更新规则失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
  }
}

const newGrant = reactive({ userId: '', role: 'member' })
const savingGrant = ref(false)

async function createGrant() {
  if (!newGrant.userId.trim()) {
    toast.add({ title: '请输入用户 UUID', color: 'warning', icon: 'i-lucide-triangle-alert' })
    return
  }
  savingGrant.value = true
  try {
    await api.post(`/api/v1/projects/${projectId.value}/grants`, {
      userId: newGrant.userId.trim(),
      role: newGrant.role
    })
    newGrant.userId = ''
    toast.add({ title: '人工授权已创建', color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    toast.add({ title: '授权失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
  } finally {
    savingGrant.value = false
  }
}

async function revokeGrant(grant: GrantInfo) {
  if (typeof window !== 'undefined' && !window.confirm(`确认撤销 @${grant.githubLogin} 的“${roleLabel(grant.role)}”授权？`)) return
  try {
    await api.post(`/api/v1/grants/${grant.id}/revoke`, {})
    toast.add({ title: '授权已撤销', color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    toast.add({ title: '撤销失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
  }
}
</script>
