<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar :title="component?.name || t('component.titleFallback')">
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
          <UButton
            v-if="component && project && project.targetLocales.length > 0"
            :to="`/projects/${projectId}/components/${componentId}/translate`"
            icon="i-lucide-languages"
            :label="t('component.translate')"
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
          :title="t('component.loadErrorTitle')"
          :description="loadError"
        >
          <template #actions>
            <UButton :label="t('common.retry')" color="error" variant="subtle" @click="reload()" />
          </template>
        </UAlert>

        <template v-if="component && project">
          <UCard>
            <div class="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
              <div class="min-w-0 space-y-2">
                <div class="flex flex-wrap items-center gap-2">
                  <UBadge color="neutral" variant="subtle">{{ component.gitScheme.toUpperCase() }}</UBadge>
                  <UBadge :color="component.syncEnabled ? 'success' : 'warning'" variant="subtle">
                    {{ component.syncEnabled ? t('component.syncEnabled') : t('component.syncPaused') }}
                  </UBadge>
                  <UBadge :color="component.credential ? 'neutral' : 'warning'" variant="subtle">
                    {{
                      component.credential
                        ? component.credential.type === 'sshKey'
                          ? t('component.credentialSsh')
                          : t('component.credentialHttps')
                        : t('component.credentialMissing')
                    }}
                  </UBadge>
                  <UBadge v-if="component.resyncRequested" color="info" variant="subtle">
                    {{ t('component.resyncQueued') }}
                  </UBadge>
                </div>
                <div class="pt-code text-sm text-default">{{ component.remoteUrl }}</div>
                <div class="text-sm text-muted">
                  {{ t('component.branch', { branch: component.branch }) }}
                </div>
                <div class="text-xs text-muted">
                  {{ t('component.updatedAt', { date: formatDate(component.updatedAt) }) }}
                </div>
              </div>
              <div v-if="component.capabilities.canManage" class="flex flex-wrap gap-2">
                <UButton
                  icon="i-lucide-play"
                  :label="t('component.syncNow')"
                  :loading="syncing"
                  :disabled="!component.syncEnabled"
                  @click="triggerSync"
                />
                <UButton
                  :icon="component.syncEnabled ? 'i-lucide-pause' : 'i-lucide-play-circle'"
                  :label="component.syncEnabled ? t('component.pauseSync') : t('component.resumeSync')"
                  color="neutral"
                  variant="subtle"
                  @click="toggleSync"
                />
              </div>
            </div>
          </UCard>

          <UCard v-if="component.capabilities.canManage">
            <template #header>
              <div>
                <h2 class="text-base font-semibold text-default">{{ t('component.credentials.title') }}</h2>
                <p class="text-sm text-muted">
                  {{ t('component.credentials.description') }}
                </p>
              </div>
            </template>
            <div class="space-y-4">
              <UAlert
                v-if="credentialError"
                color="error"
                variant="subtle"
                icon="i-lucide-circle-alert"
                :description="credentialError"
              />
              <div v-if="component.credential" class="space-y-2 rounded-lg border border-default p-3">
                <div class="flex flex-wrap items-center gap-2 text-sm">
                  <UBadge color="primary" variant="subtle">
                    {{
                      component.credential.type === 'sshKey'
                        ? t('component.credentialSsh')
                        : t('component.credentialHttps')
                    }}
                  </UBadge>
                  <span v-if="component.credential.username" class="text-muted">
                    {{ t('component.credentials.username', { username: component.credential.username }) }}
                  </span>
                  <span class="text-muted">
                    {{ t('component.credentials.updatedAt', { date: formatDate(component.credential.updatedAt) }) }}
                  </span>
                  <span v-if="component.credential.lastUsedAt" class="text-muted">
                    {{ t('component.credentials.lastUsedAt', { date: formatDate(component.credential.lastUsedAt) }) }}
                  </span>
                </div>
                <template v-if="component.credential.type === 'sshKey'">
                  <div class="text-xs text-muted">
                    {{ t('component.credentials.fingerprint', { fingerprint: component.credential.sshFingerprint ?? '—' }) }}
                  </div>
                  <pre class="pt-code max-h-32 overflow-auto rounded-md bg-elevated p-2 text-xs text-default">{{ component.credential.sshPublicKey }}</pre>
                  <UButton
                    icon="i-lucide-copy"
                    :label="t('component.credentials.copySsh')"
                    color="neutral"
                    variant="subtle"
                    size="xs"
                    @click="copyText(component.credential.sshPublicKey || '', t('component.toast.sshCopied'))"
                  />
                  <p class="text-xs text-muted">
                    {{ t('component.credentials.sshHint') }}
                  </p>
                </template>
              </div>

              <template v-if="component.gitScheme === 'https'">
                <div class="grid gap-3 md:grid-cols-[220px_1fr_auto] md:items-end">
                  <UFormField :label="t('component.credentials.usernameLabel')">
                    <UInput
                      v-model="httpsForm.username"
                      :placeholder="t('component.credentials.usernamePlaceholder')"
                      class="w-full"
                    />
                  </UFormField>
                  <UFormField :label="t('component.credentials.tokenLabel')" :hint="t('component.credentials.tokenHint')">
                    <UInput
                      v-model="httpsForm.token"
                      type="password"
                      :placeholder="t('component.credentials.tokenPlaceholder')"
                      class="w-full"
                    />
                  </UFormField>
                  <UButton
                    :label="t('component.credentials.saveHttps')"
                    :loading="savingCredential"
                    @click="saveHttpsCredential"
                  />
                </div>
              </template>
              <template v-else>
                <div class="flex flex-wrap items-center gap-2">
                  <UButton
                    icon="i-lucide-key-round"
                    :label="t('component.credentials.regenerateSsh')"
                    :loading="savingCredential"
                    @click="generateSshKey"
                  />
                  <span class="text-xs text-muted">{{ t('component.credentials.regenerateHint') }}</span>
                </div>
              </template>
            </div>
          </UCard>

          <section class="space-y-3">
            <div class="flex items-center justify-between gap-2">
              <div>
                <h2 class="text-base font-semibold text-default">{{ t('component.groups.title') }}</h2>
                <p class="text-sm text-muted">{{ t('component.groups.description') }}</p>
              </div>
              <UButton
                v-if="component.capabilities.canManage"
                icon="i-lucide-plus"
                :label="t('component.groups.add')"
                @click="openGroupCreate"
              />
            </div>
            <UCard v-if="resourceGroups.length === 0">
              <div class="py-6 text-center text-sm text-muted">
                {{ t('component.groups.empty') }}
              </div>
            </UCard>
            <div v-else class="grid gap-4 lg:grid-cols-2">
              <UCard v-for="group in resourceGroups" :key="group.id">
                <div class="space-y-2">
                  <div class="flex items-start justify-between gap-2">
                    <div class="font-semibold text-default">{{ group.name }}</div>
                    <UButton
                      v-if="component.capabilities.canManage"
                      icon="i-lucide-pencil"
                      color="neutral"
                      variant="ghost"
                      size="xs"
                      :aria-label="t('component.groups.edit')"
                      @click="openGroupEdit(group)"
                    />
                  </div>
                  <div class="space-y-1">
                    <div v-for="file in group.files" :key="file.locale" class="flex flex-wrap items-center gap-1.5 text-xs">
                      <UBadge
                        :color="file.locale === project.sourceLocale ? 'primary' : (file.locale === project.referenceLocale ? 'info' : 'neutral')"
                        variant="subtle"
                        size="sm"
                      >
                        {{ file.locale }}
                      </UBadge>
                      <span class="pt-code text-muted">{{ file.repoPath }}</span>
                    </div>
                  </div>
                </div>
              </UCard>
            </div>
          </section>

          <section class="space-y-3">
            <h2 class="text-base font-semibold text-default">{{ t('component.syncRuns.title') }}</h2>
            <UCard v-if="syncRuns.length === 0">
              <div class="py-6 text-center text-sm text-muted">{{ t('component.syncRuns.empty') }}</div>
            </UCard>
            <UCard v-else>
              <div class="divide-y divide-default">
                <div v-for="run in syncRuns" :key="run.id" class="space-y-2 py-3 first:pt-0 last:pb-0">
                  <div class="flex flex-wrap items-center gap-2">
                    <UBadge :color="syncStatusColor(run.status)" variant="subtle">{{ syncStatusLabel(run.status) }}</UBadge>
                    <UBadge color="neutral" variant="outline" size="sm">{{ triggerLabel(run.trigger) }}</UBadge>
                    <span class="text-xs text-muted">{{ formatDate(run.createdAt) }}</span>
                    <span v-if="run.phase" class="text-xs text-muted">
                      {{ t('component.syncRuns.phase', { phase: run.phase }) }}
                    </span>
                  </div>
                  <div class="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted">
                    <span>{{ t('component.syncRuns.filesScanned', { count: run.filesScanned }) }}</span>
                    <span>{{ t('component.syncRuns.unitsUpdated', { count: run.unitsUpdated }) }}</span>
                    <span>{{ t('component.syncRuns.finalsPushed', { count: run.finalsPushed }) }}</span>
                    <span v-if="run.pushedCommitSha">
                      {{ t('component.syncRuns.commit', { sha: shortSha(run.pushedCommitSha) }) }}
                    </span>
                  </div>
                  <p v-if="run.message" class="pt-prose text-sm text-muted">{{ run.message }}</p>
                  <p v-if="run.errorCode" class="text-xs text-muted">
                    {{ t('component.syncRuns.errorCode', { code: run.errorCode }) }}
                  </p>
                </div>
              </div>
            </UCard>
          </section>

          <section class="space-y-3">
            <div>
              <h2 class="text-base font-semibold text-default">{{ t('component.conflicts.title') }}</h2>
              <p class="text-sm text-muted">{{ t('component.conflicts.description') }}</p>
            </div>
            <UCard v-if="conflicts.length === 0">
              <div class="py-6 text-center text-sm text-muted">{{ t('component.conflicts.empty') }}</div>
            </UCard>
            <UCard v-for="conflict in conflicts" :key="conflict.id">
              <div class="space-y-3">
                <div class="flex flex-wrap items-center gap-2">
                  <UBadge color="error" variant="subtle">{{ unitStatusLabel('conflict') }}</UBadge>
                  <span class="font-mono text-sm font-medium text-default">{{ conflict.key }}</span>
                  <UBadge color="info" variant="outline" size="sm">{{ conflict.locale }}</UBadge>
                  <span class="text-xs text-muted">
                    {{ t('component.conflicts.detectedAt', { date: formatDate(conflict.createdAt) }) }}
                  </span>
                </div>
                <div class="grid gap-3 md:grid-cols-2">
                  <div class="rounded-lg border border-default p-3">
                    <div class="mb-1 text-xs font-medium text-muted">{{ t('component.conflicts.platformText') }}</div>
                    <div class="pt-code text-sm text-default">{{ conflict.platformText }}</div>
                  </div>
                  <div class="rounded-lg border border-default p-3">
                    <div class="mb-1 text-xs font-medium text-muted">{{ t('component.conflicts.repoText') }}</div>
                    <div class="pt-code text-sm text-default">
                      {{ conflict.observedText ?? t('component.conflicts.missingNode') }}
                    </div>
                  </div>
                </div>
                <div class="flex flex-wrap items-center gap-2">
                  <UButton
                    v-if="component.capabilities.canReview"
                    :label="t('component.conflicts.acceptRepo')"
                    color="neutral"
                    variant="subtle"
                    size="sm"
                    @click="resolveConflict(conflict, 'acceptRepo')"
                  />
                  <UButton
                    v-if="component.capabilities.canReview"
                    :label="t('component.conflicts.reapplyFinal')"
                    color="warning"
                    variant="subtle"
                    size="sm"
                    @click="resolveConflict(conflict, 'reapplyFinal')"
                  />
                  <span v-if="conflict.commitSha" class="text-xs text-muted">
                    {{ t('component.conflicts.remoteCommit', { sha: shortSha(conflict.commitSha) }) }}
                  </span>
                </div>
              </div>
            </UCard>
          </section>

          <section class="space-y-3">
            <div class="flex items-center justify-between gap-2">
              <div>
                <h2 class="text-base font-semibold text-default">{{ t('component.announcements.title') }}</h2>
                <p class="text-sm text-muted">{{ t('component.announcements.description') }}</p>
              </div>
              <UButton
                v-if="component.capabilities.canManage"
                icon="i-lucide-plus"
                :label="t('component.announcements.publish')"
                color="neutral"
                variant="subtle"
                @click="openAnnouncementCreate"
              />
            </div>
            <UCard v-if="componentAnnouncements.length === 0">
              <div class="py-6 text-center text-sm text-muted">{{ t('component.announcements.empty') }}</div>
            </UCard>
            <UCard v-for="announcement in componentAnnouncements" :key="announcement.id">
              <div class="space-y-2">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div class="flex flex-wrap items-center gap-2">
                    <UBadge v-if="announcement.pinned" color="warning" variant="subtle" size="sm">
                      {{ t('announcements.pinned') }}
                    </UBadge>
                    <UBadge color="neutral" variant="subtle" size="sm">{{ scopeLabel(announcement.scope) }}</UBadge>
                    <h3 class="text-sm font-semibold text-default">{{ announcement.title }}</h3>
                  </div>
                  <div v-if="announcement.canManage" class="flex gap-1">
                    <UButton
                      icon="i-lucide-pencil"
                      color="neutral"
                      variant="ghost"
                      size="xs"
                      :aria-label="t('announcements.edit')"
                      @click="openAnnouncementEdit(announcement)"
                    />
                    <UButton
                      icon="i-lucide-archive"
                      color="error"
                      variant="ghost"
                      size="xs"
                      :aria-label="t('announcements.archive')"
                      @click="archiveAnnouncement(announcement)"
                    />
                  </div>
                </div>
                <p class="pt-prose text-sm text-muted">{{ announcement.body }}</p>
                <div class="text-xs text-muted">
                  {{ t('announcements.publishedAt', { date: formatDate(announcement.publishedAt) }) }}
                </div>
              </div>
            </UCard>
          </section>
        </template>
      </div>
    </template>
  </UDashboardPanel>

  <UModal
    v-model:open="groupModalOpen"
    :title="editingGroup ? t('component.groupModal.editTitle') : t('component.groupModal.createTitle')"
    :description="t('component.groupModal.description')"
  >
    <template #body>
      <div class="space-y-4">
        <UAlert
          v-if="groupError"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :description="groupError"
        />
        <UFormField :label="t('component.groupModal.name')" required>
          <UInput
            v-model="groupForm.name"
            :placeholder="t('component.groupModal.namePlaceholder')"
            maxlength="120"
            class="w-full"
          />
        </UFormField>
        <div class="space-y-3">
          <div class="flex items-center justify-between">
            <div class="text-sm font-medium text-default">{{ t('component.groupModal.files') }}</div>
            <UButton
              icon="i-lucide-plus"
              :label="t('component.groupModal.addLanguage')"
              color="neutral"
              variant="subtle"
              size="xs"
              @click="addFileRow"
            />
          </div>
          <div v-for="(row, index) in groupForm.files" :key="index" class="grid gap-2 rounded-lg border border-default p-3 md:grid-cols-[160px_1fr_auto] md:items-end">
            <UFormField :label="t('component.groupModal.language')">
              <USelect v-model="row.locale" :items="localeOptions" value-key="value" class="w-full" />
            </UFormField>
            <UFormField :label="t('component.groupModal.repoPath')" :hint="t('component.groupModal.repoPathHint')">
              <UInput
                v-model="row.repoPath"
                :placeholder="t('component.groupModal.repoPathPlaceholder')"
                class="w-full"
              />
            </UFormField>
            <UButton
              icon="i-lucide-trash-2"
              color="error"
              variant="ghost"
              :aria-label="t('component.groupModal.removeLanguage')"
              @click="removeFileRow(index)"
            />
          </div>
        </div>
      </div>
    </template>
    <template #footer>
      <div class="flex w-full justify-end gap-2">
        <UButton
          :label="t('common.cancel')"
          color="neutral"
          variant="ghost"
          :disabled="savingGroup"
          @click="groupModalOpen = false"
        />
        <UButton
          :label="editingGroup ? t('component.groupModal.save') : t('component.groupModal.create')"
          :loading="savingGroup"
          @click="submitGroup"
        />
      </div>
    </template>
  </UModal>

  <AnnouncementFormModal
    v-model:open="annModalOpen"
    :announcement="editingAnnouncement"
    scope="component"
    :project-id="projectId"
    :component-id="componentId"
    @saved="reload()"
  />
</template>

<script setup lang="ts">
import type {
  AnnouncementsResponse,
  Announcement,
  ComponentsResponse,
  ConflictListItem,
  ConflictsResponse,
  Project,
  ResourceGroup,
  ResourceGroupsResponse,
  SyncRun,
  SyncRunsResponse,
  SyncTriggerResponse
} from '~/types/api'
import { useI18n } from '~/i18n'
import { errorMessage } from '~/utils/api-error'
import {
  formatDate,
  scopeLabel,
  shortSha,
  syncStatusColor,
  syncStatusLabel
} from '~/utils/conditions'

definePageMeta({ layout: 'dashboard' })

const route = useRoute()
const api = useApi()
const toast = useToast()
const { t } = useI18n()
const projectId = computed(() => String(route.params.id))
const componentId = computed(() => String(route.params.componentId))

async function loadAll() {
  const [project, componentsRes, groupsRes, runsRes, conflictsRes, announcementsRes] = await Promise.all([
    api.get<Project>(`/api/v1/projects/${projectId.value}`),
    api.get<ComponentsResponse>(`/api/v1/projects/${projectId.value}/components`),
    api.get<ResourceGroupsResponse>(`/api/v1/components/${componentId.value}/resource-groups`),
    api.get<SyncRunsResponse>(`/api/v1/components/${componentId.value}/sync-runs`),
    api.get<ConflictsResponse>(`/api/v1/components/${componentId.value}/conflicts`),
    api.get<AnnouncementsResponse>(`/api/v1/projects/${projectId.value}/announcements`)
  ])
  const component = componentsRes.components.find((c) => c.id === componentId.value)
  if (!component) throw new Error(t('component.notFound'))
  return {
    project,
    component,
    resourceGroups: groupsRes.resourceGroups,
    syncRuns: runsRes.syncRuns,
    conflicts: conflictsRes.conflicts,
    announcements: announcementsRes.announcements.filter(
      (a) => a.scope === 'component' && a.componentId === componentId.value
    )
  }
}

const {
  data,
  error,
  refresh: reload
} = await useAsyncData(
  () => `component-detail-${componentId.value}`,
  loadAll,
  { watch: [componentId, projectId] }
)

const project = computed(() => data.value?.project ?? null)
const component = computed(() => data.value?.component ?? null)
const resourceGroups = computed<ResourceGroup[]>(() => data.value?.resourceGroups ?? [])
const syncRuns = computed<SyncRun[]>(() => data.value?.syncRuns ?? [])
const conflicts = computed<ConflictListItem[]>(() => data.value?.conflicts ?? [])
const componentAnnouncements = computed<Announcement[]>(() => data.value?.announcements ?? [])
const loadError = computed(() => (error.value ? errorMessage(error.value) : ''))

const localeOptions = computed(() => {
  const p = project.value
  if (!p) return []
  return p.locales.map((item) => ({
    label: `${item.locale}${item.locale === p.sourceLocale ? ` · ${t('component.localeOptions.source')}` : ''}${item.locale === p.referenceLocale ? ` · ${t('component.localeOptions.reference')}` : ''}${item.isTarget ? ` · ${t('component.localeOptions.target')}` : ''}`,
    value: item.locale
  }))
})

const syncing = ref(false)
const credentialError = ref('')
const savingCredential = ref(false)
const httpsForm = reactive({ username: 'x-access-token', token: '' })

async function triggerSync() {
  syncing.value = true
  try {
    const result = await api.post<SyncTriggerResponse>(`/api/v1/components/${componentId.value}/sync`, {})
    toast.add({
      title: result.coalesced ? t('component.toast.syncCoalesced') : t('component.toast.syncQueued'),
      description: t('component.toast.syncQueuedDescription'),
      color: 'success',
      icon: 'i-lucide-refresh-cw'
    })
    await reload()
  } catch (err) {
    toast.add({
      title: t('component.toast.syncFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  } finally {
    syncing.value = false
  }
}

async function toggleSync() {
  if (!component.value) return
  try {
    await api.patch(`/api/v1/components/${componentId.value}`, {
      syncEnabled: !component.value.syncEnabled
    })
    toast.add({
      title: component.value.syncEnabled ? t('component.toast.syncPaused') : t('component.toast.syncResumed'),
      color: 'success',
      icon: 'i-lucide-check'
    })
    await reload()
  } catch (err) {
    toast.add({
      title: t('component.toast.syncToggleFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  }
}

async function saveHttpsCredential() {
  credentialError.value = ''
  if (!httpsForm.username.trim() || !httpsForm.token) {
    credentialError.value = t('component.validation.credentials')
    return
  }
  savingCredential.value = true
  try {
    await api.put(`/api/v1/components/${componentId.value}/credential`, {
      type: 'httpsToken',
      username: httpsForm.username.trim(),
      token: httpsForm.token
    })
    httpsForm.token = ''
    toast.add({ title: t('component.toast.credentialSaved'), color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    credentialError.value = errorMessage(err)
  } finally {
    savingCredential.value = false
  }
}

async function generateSshKey() {
  credentialError.value = ''
  savingCredential.value = true
  try {
    await api.put(`/api/v1/components/${componentId.value}/credential`, { type: 'sshKey' })
    toast.add({
      title: t('component.toast.sshGenerated'),
      description: t('component.toast.sshGeneratedDescription'),
      color: 'success',
      icon: 'i-lucide-key-round'
    })
    await reload()
  } catch (err) {
    credentialError.value = errorMessage(err)
  } finally {
    savingCredential.value = false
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

type GroupFormFile = { locale: string; repoPath: string }
const groupModalOpen = ref(false)
const editingGroup = ref<ResourceGroup | null>(null)
const savingGroup = ref(false)
const groupError = ref('')
const groupForm = reactive<{ name: string; files: GroupFormFile[] }>({ name: '', files: [] })

function addFileRow() {
  const used = new Set(groupForm.files.map((f) => f.locale))
  const next = project.value?.locales.find((l) => !used.has(l.locale))?.locale || project.value?.sourceLocale || ''
  groupForm.files.push({ locale: next, repoPath: '' })
}

function removeFileRow(index: number) {
  groupForm.files.splice(index, 1)
}

function openGroupCreate() {
  editingGroup.value = null
  groupError.value = ''
  groupForm.name = ''
  groupForm.files = []
  addFileRow()
  groupModalOpen.value = true
}

function openGroupEdit(group: ResourceGroup) {
  editingGroup.value = group
  groupError.value = ''
  groupForm.name = group.name
  groupForm.files = group.files.map((f) => ({ locale: f.locale, repoPath: f.repoPath }))
  groupModalOpen.value = true
}

async function submitGroup() {
  groupError.value = ''
  if (!groupForm.name.trim() && !editingGroup.value) {
    groupError.value = t('component.validation.groupName')
    return
  }
  const files = groupForm.files
    .filter((f) => f.locale && f.repoPath.trim())
    .map((f) => ({ locale: f.locale, repoPath: f.repoPath.trim() }))
  if (files.length === 0) {
    groupError.value = t('component.validation.groupFiles')
    return
  }
  savingGroup.value = true
  try {
    const payload: Record<string, unknown> = { files }
    if (groupForm.name.trim()) payload.name = groupForm.name.trim()
    if (editingGroup.value) {
      await api.patch(`/api/v1/resource-groups/${editingGroup.value.id}`, payload)
    } else {
      await api.post(`/api/v1/components/${componentId.value}/resource-groups`, payload)
    }
    groupModalOpen.value = false
    toast.add({
      title: editingGroup.value ? t('component.toast.groupUpdated') : t('component.toast.groupCreated'),
      color: 'success',
      icon: 'i-lucide-check'
    })
    await reload()
  } catch (err) {
    groupError.value = errorMessage(err)
  } finally {
    savingGroup.value = false
  }
}

async function resolveConflict(conflict: ConflictListItem, resolution: 'acceptRepo' | 'reapplyFinal') {
  const action =
    resolution === 'acceptRepo'
      ? t('component.conflictActions.acceptRepo')
      : t('component.conflictActions.reapplyFinal')
  if (
    typeof window !== 'undefined' &&
    !window.confirm(
      t('component.conflictConfirm', {
        key: conflict.key,
        locale: conflict.locale,
        action
      })
    )
  ) {
    return
  }
  try {
    await api.post(`/api/v1/conflicts/${conflict.id}/resolve`, { resolution })
    toast.add({
      title:
        resolution === 'acceptRepo'
          ? t('component.toast.conflictAccepted')
          : t('component.toast.conflictReapplied'),
      color: 'success',
      icon: 'i-lucide-check'
    })
    await reload()
  } catch (err) {
    toast.add({
      title: t('component.toast.conflictFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  }
}

const annModalOpen = ref(false)
const editingAnnouncement = ref<Announcement | null>(null)

function openAnnouncementCreate() {
  editingAnnouncement.value = null
  annModalOpen.value = true
}

function openAnnouncementEdit(announcement: Announcement) {
  editingAnnouncement.value = announcement
  annModalOpen.value = true
}

async function archiveAnnouncement(announcement: Announcement) {
  if (
    typeof window !== 'undefined' &&
    !window.confirm(t('announcements.archiveConfirm', { title: announcement.title }))
  ) {
    return
  }
  try {
    await api.del(`/api/v1/announcements/${announcement.id}`, {})
    toast.add({ title: t('announcements.archived'), color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    toast.add({
      title: t('announcements.archiveFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  }
}

function triggerLabel(trigger: string): string {
  if (trigger === 'manual') return t('component.triggers.manual')
  if (trigger === 'export') return t('component.triggers.export')
  if (trigger === 'periodic') return t('component.triggers.periodic')
  return trigger
}
</script>
