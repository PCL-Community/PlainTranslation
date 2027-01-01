<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar :title="t('settings.title')">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #right>
          <UButton
            :to="`/projects/${projectId}`"
            icon="i-lucide-arrow-left"
            :label="t('common.backToProject')"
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
          :title="t('settings.loadErrorTitle')"
          :description="loadError"
        >
          <template #actions>
            <UButton :label="t('common.retry')" color="error" variant="subtle" @click="reload()" />
          </template>
        </UAlert>

        <UAlert
          v-else-if="project && !project.capabilities.canManage"
          color="warning"
          variant="subtle"
          icon="i-lucide-lock"
          :title="t('settings.readOnlyTitle')"
          :description="t('settings.readOnlyDescription')"
        />

        <template v-if="project">
          <UCard>
            <template #header>
              <div>
                <h2 class="text-base font-semibold text-default">{{ t('settings.basic.title') }}</h2>
                <p class="text-sm text-muted">{{ t('settings.basic.description') }}</p>
              </div>
            </template>
            <div class="space-y-4">
              <UAlert
                v-if="settingsError"
                color="error"
                variant="subtle"
                icon="i-lucide-circle-alert"
                :description="settingsError"
              />
              <div class="grid gap-4 md:grid-cols-2">
                <UFormField :label="t('settings.fields.name')" required>
                  <UInput v-model="settings.name" maxlength="120" class="w-full" />
                </UFormField>
                <UFormField :label="t('settings.fields.visibility')">
                  <USelect v-model="settings.visibility" :items="visibilityOptions" value-key="value" class="w-full" />
                </UFormField>
              </div>
              <UFormField :label="t('settings.fields.description')">
                <UTextarea v-model="settings.description" :rows="3" maxlength="4000" class="w-full" />
              </UFormField>
              <div class="grid gap-4 md:grid-cols-3">
                <UFormField :label="t('settings.fields.sourceLocale')" :hint="t('settings.fields.sourceLocaleHint')">
                  <UInput :model-value="project.sourceLocale" disabled class="w-full" />
                </UFormField>
                <UFormField
                  :label="t('settings.fields.referenceLocale')"
                  :hint="t('settings.fields.referenceLocaleHint')"
                >
                  <UInput v-model="settings.referenceLocale" class="w-full" />
                </UFormField>
                <UFormField :label="t('settings.fields.targetLocales')" :hint="t('settings.fields.targetLocalesHint')">
                  <UInput v-model="settings.targetLocalesInput" class="w-full" />
                </UFormField>
              </div>
              <div class="grid gap-4 md:grid-cols-4">
                <UFormField :label="t('settings.fields.finalizeMode')">
                  <USelect v-model="settings.finalizeMode" :items="finalizeOptions" value-key="value" class="w-full" />
                </UFormField>
                <UFormField :label="t('settings.fields.minVotes')">
                  <UInput v-model.number="settings.voteMinVotes" type="number" min="1" max="1000" class="w-full" />
                </UFormField>
                <UFormField :label="t('settings.fields.minParticipants')">
                  <UInput v-model.number="settings.voteMinParticipants" type="number" min="1" max="10000" class="w-full" />
                </UFormField>
                <UFormField :label="t('settings.fields.voteDuration')">
                  <UInput v-model.number="settings.voteDurationHours" type="number" min="1" max="2160" class="w-full" />
                </UFormField>
              </div>
              <UFormField :label="t('settings.fields.syncInterval')">
                <UInput v-model.number="settings.syncIntervalMinutes" type="number" min="1" max="10080" class="w-full max-w-xs" />
              </UFormField>
              <div class="flex justify-end">
                <UButton
                  :label="t('settings.save')"
                  :loading="savingSettings"
                  :disabled="!project.capabilities.canManage"
                  @click="saveSettings"
                />
              </div>
            </div>
          </UCard>

          <UCard>
            <template #header>
              <div>
                <h2 class="text-base font-semibold text-default">{{ t('settings.rules.title') }}</h2>
                <p class="text-sm text-muted">
                  {{ t('settings.rules.description') }}
                </p>
              </div>
            </template>
            <div class="space-y-4">
              <div v-if="rules.length === 0" class="text-sm text-muted">{{ t('settings.rules.empty') }}</div>
              <div v-for="rule in rules" :key="rule.id" class="rounded-lg border border-default p-3">
                <div class="flex flex-wrap items-start justify-between gap-2">
                  <div class="space-y-1">
                    <div class="flex flex-wrap items-center gap-2">
                      <UBadge color="primary" variant="subtle">{{ roleLabel(rule.role) }}</UBadge>
                      <UBadge :color="rule.enabled ? 'success' : 'neutral'" variant="subtle">
                        {{ rule.enabled ? t('settings.rules.enabled') : t('settings.rules.disabled') }}
                      </UBadge>
                      <span class="text-xs text-muted">v{{ rule.version }}</span>
                    </div>
                    <ul class="list-inside list-disc space-y-0.5 text-sm text-muted">
                      <li v-for="(line, i) in summarizeRuleConditions(rule.conditions)" :key="i">{{ line }}</li>
                    </ul>
                  </div>
                  <UButton
                    :label="rule.enabled ? t('settings.rules.disable') : t('settings.rules.enable')"
                    color="neutral"
                    variant="subtle"
                    size="xs"
                    :disabled="!project.capabilities.canManage"
                    @click="toggleRule(rule)"
                  />
                </div>
              </div>

              <div class="space-y-3 rounded-lg border border-dashed border-default p-3">
                <div class="text-sm font-medium text-default">{{ t('settings.rules.newTitle') }}</div>
                <UFormField :label="t('settings.rules.role')">
                  <USelect v-model="newRule.role" :items="projectRoleOptions" value-key="value" class="w-full max-w-xs" />
                </UFormField>
                <ConditionBuilder v-model="newRule.conditions" />
                <div class="flex justify-end">
                  <UButton
                    icon="i-lucide-plus"
                    :label="t('settings.rules.create')"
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
                <h2 class="text-base font-semibold text-default">{{ t('settings.grants.title') }}</h2>
                <p class="text-sm text-muted">{{ t('settings.grants.description') }}</p>
              </div>
            </template>
            <div class="space-y-4">
              <div v-if="grants.length === 0" class="text-sm text-muted">{{ t('settings.grants.empty') }}</div>
              <div v-for="grant in grants" :key="grant.id" class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-default p-3">
                <div class="space-y-0.5">
                  <div class="flex flex-wrap items-center gap-2">
                    <span class="font-medium text-default">{{ grant.displayName || grant.githubLogin }}</span>
                    <span class="text-xs text-muted">@{{ grant.githubLogin }}</span>
                    <UBadge color="primary" variant="subtle" size="sm">{{ roleLabel(grant.role) }}</UBadge>
                  </div>
                  <div class="text-xs text-muted">
                    {{ t('settings.grants.userId', { id: grant.userId }) }}
                    · {{ t('settings.grants.grantedAt', { date: formatDate(grant.createdAt) }) }}
                  </div>
                </div>
                <UButton
                  :label="t('settings.grants.revoke')"
                  color="error"
                  variant="subtle"
                  size="xs"
                  :disabled="!project.capabilities.canManage"
                  @click="revokeGrant(grant)"
                />
              </div>

              <div class="grid gap-3 rounded-lg border border-dashed border-default p-3 md:grid-cols-[1fr_200px_auto] md:items-end">
                <UFormField
                  :label="t('settings.grants.userIdLabel')"
                  :hint="t('settings.grants.userIdHint')"
                >
                  <UInput
                    v-model="newGrant.userId"
                    placeholder="00000000-0000-0000-0000-000000000000"
                    class="w-full"
                  />
                </UFormField>
                <UFormField :label="t('settings.grants.role')">
                  <USelect v-model="newGrant.role" :items="projectRoleOptions" value-key="value" class="w-full" />
                </UFormField>
                <UButton
                  icon="i-lucide-user-plus"
                  :label="t('settings.grants.grant')"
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
import { useI18n } from '~/i18n'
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
const { t } = useI18n()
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

const visibilityOptions = computed(() => [
  { label: t('projects.options.visibility.authenticated'), value: 'authenticated' },
  { label: t('projects.options.visibility.restricted'), value: 'restricted' }
])
const finalizeOptions = computed(() => [
  { label: t('projects.options.finalize.manual'), value: 'manual' },
  { label: t('projects.options.finalize.vote'), value: 'vote' }
])
const projectRoleOptions = computed(() => [
  { label: t('settings.rules.roleOptions.member'), value: 'member' },
  { label: t('settings.rules.roleOptions.reviewer'), value: 'reviewer' },
  { label: t('settings.rules.roleOptions.manager'), value: 'manager' }
])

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
    settingsError.value = t('settings.validation.nameAndTargets')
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
    toast.add({ title: t('settings.toast.saved'), color: 'success', icon: 'i-lucide-check' })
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
    toast.add({ title: t('settings.toast.ruleConditionRequired'), color: 'warning', icon: 'i-lucide-triangle-alert' })
    return
  }
  savingRule.value = true
  try {
    await api.post(`/api/v1/projects/${projectId.value}/rules`, {
      role: newRule.role,
      conditions: newRule.conditions
    })
    newRule.conditions = []
    toast.add({ title: t('settings.toast.ruleCreated'), color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    toast.add({
      title: t('settings.toast.ruleCreateFailed'),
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
      title: rule.enabled ? t('settings.toast.ruleDisabled') : t('settings.toast.ruleEnabled'),
      color: 'success',
      icon: 'i-lucide-check'
    })
    await reload()
  } catch (err) {
    toast.add({
      title: t('settings.toast.ruleUpdateFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  }
}

const newGrant = reactive({ userId: '', role: 'member' })
const savingGrant = ref(false)

async function createGrant() {
  if (!newGrant.userId.trim()) {
    toast.add({ title: t('settings.toast.userIdRequired'), color: 'warning', icon: 'i-lucide-triangle-alert' })
    return
  }
  savingGrant.value = true
  try {
    await api.post(`/api/v1/projects/${projectId.value}/grants`, {
      userId: newGrant.userId.trim(),
      role: newGrant.role
    })
    newGrant.userId = ''
    toast.add({ title: t('settings.toast.grantCreated'), color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    toast.add({
      title: t('settings.toast.grantFailed'),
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
      t('settings.revokeConfirm', { login: grant.githubLogin, role: roleLabel(grant.role) })
    )
  ) {
    return
  }
  try {
    await api.post(`/api/v1/grants/${grant.id}/revoke`, {})
    toast.add({ title: t('settings.toast.grantRevoked'), color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    toast.add({
      title: t('settings.toast.grantRevokeFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  }
}
</script>
