<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar :title="project?.name || t('project.titleFallback')">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #right>
          <UButton
            icon="i-lucide-refresh-cw"
            :label="t('common.refresh')"
            color="neutral"
            variant="ghost"
            :loading="pending"
            @click="reload()"
          />
          <UButton
            v-if="project?.capabilities.canManage"
            icon="i-lucide-settings"
            :label="t('project.settings')"
            color="neutral"
            variant="subtle"
            :to="`/projects/${projectId}/settings`"
          />
        </template>
      </UDashboardNavbar>
    </template>

    <template #body>
      <div v-if="loadError" class="space-y-4">
        <UAlert
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :title="t('project.loadErrorTitle')"
          :description="loadError"
        >
          <template #actions>
            <UButton :label="t('common.retry')" color="error" variant="subtle" @click="reload()" />
          </template>
        </UAlert>
        <UButton
          to="/projects"
          icon="i-lucide-arrow-left"
          :label="t('common.backToProjects')"
          color="neutral"
          variant="ghost"
        />
      </div>

      <div v-else-if="project" class="space-y-6">
        <UCard>
          <div class="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
            <div class="min-w-0 space-y-3">
              <div class="flex flex-wrap items-center gap-2">
                <UBadge :color="project.visibility === 'restricted' ? 'warning' : 'info'" variant="subtle">
                  {{ visibilityLabel(project.visibility) }}
                </UBadge>
                <UBadge color="neutral" variant="subtle">{{ finalizeModeLabel(project.finalizeMode) }}</UBadge>
                <UBadge v-if="project.capabilities.canManage" color="primary" variant="subtle">
                  {{ t('projects.canManage') }}
                </UBadge>
                <UBadge v-else-if="project.capabilities.canReview" color="info" variant="subtle">
                  {{ t('projects.canReview') }}
                </UBadge>
              </div>
              <p class="pt-prose max-w-3xl text-sm text-muted">
                {{ project.description || t('project.noDescription') }}
              </p>
              <div class="flex flex-wrap items-center gap-2 text-sm">
                <span class="text-muted">{{ t('project.sourceLocale') }}</span>
                <UBadge color="neutral" variant="outline">{{ project.sourceLocale }}</UBadge>
                <template v-if="project.referenceLocale">
                  <span class="ml-1 text-muted">{{ t('project.referenceLocale') }}</span>
                  <UBadge color="neutral" variant="outline">{{ project.referenceLocale }}</UBadge>
                </template>
                <span class="ml-1 text-muted">{{ t('project.targetLocales') }}</span>
                <UBadge
                  v-for="locale in project.targetLocales"
                  :key="locale"
                  color="primary"
                  variant="subtle"
                >
                  {{ locale }}
                </UBadge>
              </div>
              <div v-if="project.finalizeMode === 'vote'" class="text-xs text-muted">
                {{
                  t('project.voteThreshold', {
                    minVotes: project.voteMinVotes,
                    minParticipants: project.voteMinParticipants,
                    hours: project.voteDurationHours
                  })
                }}
              </div>
            </div>

            <div class="flex flex-wrap gap-2">
              <UButton
                :to="`/projects/${projectId}/glossary`"
                icon="i-lucide-book-marked"
                :label="t('project.glossary')"
                color="neutral"
                variant="subtle"
              />
              <UButton
                :to="`/projects/${projectId}/announcements`"
                icon="i-lucide-megaphone"
                :label="t('project.announcements')"
                color="neutral"
                variant="subtle"
              />
            </div>
          </div>
        </UCard>

        <section class="space-y-3">
          <div class="flex items-center justify-between gap-2">
            <div>
              <h2 class="text-base font-semibold text-default">{{ t('project.components.title') }}</h2>
              <p class="text-sm text-muted">{{ t('project.components.description') }}</p>
            </div>
            <UButton
              v-if="project.capabilities.canManage"
              icon="i-lucide-plus"
              :label="t('project.components.add')"
              @click="openComponentCreate"
            />
          </div>

          <UCard v-if="components.length === 0">
            <div class="flex flex-col items-center gap-3 py-8 text-center">
              <UIcon name="i-lucide-package-open" class="size-9 text-muted" />
              <div class="text-sm font-medium text-default">{{ t('project.components.emptyTitle') }}</div>
              <p class="max-w-md text-sm text-muted">
                {{ t('project.components.emptyDescription') }}
              </p>
              <UButton
                v-if="project.capabilities.canManage"
                icon="i-lucide-plus"
                :label="t('project.components.addFirst')"
                @click="openComponentCreate"
              />
            </div>
          </UCard>

          <div v-else class="grid gap-4 lg:grid-cols-2">
            <UCard v-for="component in components" :key="component.id">
              <div class="space-y-3">
                <div class="flex items-start justify-between gap-3">
                  <div class="min-w-0">
                    <NuxtLink
                      :to="`/projects/${projectId}/components/${component.id}`"
                      class="text-base font-semibold text-default no-underline hover:text-primary"
                    >
                      {{ component.name }}
                    </NuxtLink>
                    <div class="mt-1 flex flex-wrap gap-1.5">
                      <UBadge color="neutral" variant="subtle" size="sm">{{ component.gitScheme.toUpperCase() }}</UBadge>
                      <UBadge :color="component.syncEnabled ? 'success' : 'warning'" variant="subtle" size="sm">
                        {{ component.syncEnabled ? t('project.components.syncEnabled') : t('project.components.syncPaused') }}
                      </UBadge>
                      <UBadge :color="component.credential ? 'neutral' : 'warning'" variant="subtle" size="sm">
                        {{
                          component.credential
                            ? component.credential.type === 'sshKey'
                              ? t('project.components.credentialSsh')
                              : t('project.components.credentialHttps')
                            : t('project.components.credentialMissing')
                        }}
                      </UBadge>
                    </div>
                  </div>
                </div>
                <div class="space-y-1 text-xs text-muted">
                  <div class="pt-code break-all">{{ component.remoteUrl }}</div>
                  <div>{{ t('project.components.branch', { branch: component.branch }) }}</div>
                </div>
                <div class="flex flex-wrap gap-2">
                  <UButton
                    :to="`/projects/${projectId}/components/${component.id}`"
                    :label="t('project.components.detail')"
                    size="sm"
                    color="neutral"
                    variant="subtle"
                  />
                  <UButton
                    v-if="project.targetLocales.length > 0"
                    :to="`/projects/${projectId}/components/${component.id}/translate`"
                    :label="t('project.components.translate')"
                    icon="i-lucide-languages"
                    size="sm"
                  />
                </div>
              </div>
            </UCard>
          </div>
        </section>

        <section class="space-y-3">
          <div class="flex items-center justify-between gap-2">
            <div>
              <h2 class="text-base font-semibold text-default">{{ t('project.announcementsSection.title') }}</h2>
              <p class="text-sm text-muted">{{ t('project.announcementsSection.description') }}</p>
            </div>
            <UButton
              v-if="project.capabilities.canManage"
              icon="i-lucide-plus"
              :label="t('project.announcementsSection.publish')"
              color="neutral"
              variant="subtle"
              @click="openAnnouncementCreate"
            />
          </div>

          <UCard v-if="announcements.length === 0">
            <div class="py-6 text-center text-sm text-muted">{{ t('project.announcementsSection.empty') }}</div>
          </UCard>
          <UCard v-for="announcement in announcements" :key="announcement.id">
            <div class="space-y-2">
              <div class="flex flex-wrap items-start justify-between gap-2">
                <div class="flex flex-wrap items-center gap-2">
                  <UBadge v-if="announcement.pinned" color="warning" variant="subtle" size="sm">
                    {{ t('project.announcement.pinned') }}
                  </UBadge>
                  <UBadge color="neutral" variant="subtle" size="sm">{{ scopeLabel(announcement.scope) }}</UBadge>
                  <UBadge v-if="announcement.componentName" color="neutral" variant="outline" size="sm">
                    {{ announcement.componentName }}
                  </UBadge>
                </div>
                <div v-if="announcement.canManage" class="flex gap-1">
                  <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="xs"
                    :aria-label="t('project.announcement.edit')"
                    @click="openAnnouncementEdit(announcement)"
                  />
                  <UButton
                    icon="i-lucide-archive"
                    color="error"
                    variant="ghost"
                    size="xs"
                    :aria-label="t('project.announcement.archive')"
                    @click="archiveAnnouncement(announcement)"
                  />
                </div>
              </div>
              <h3 class="text-sm font-semibold text-default">{{ announcement.title }}</h3>
              <p class="pt-prose text-sm text-muted">{{ announcement.body }}</p>
              <div class="text-xs text-muted">
                {{ t('project.announcement.publishedAt', { date: formatDate(announcement.publishedAt) }) }}
                <span v-if="announcement.expiresAt">
                  · {{ t('project.announcement.expiresAt', { date: formatDate(announcement.expiresAt) }) }}
                </span>
              </div>
            </div>
          </UCard>
        </section>
      </div>
    </template>
  </UDashboardPanel>

  <UModal
    v-model:open="componentModalOpen"
    :title="t('project.componentModal.title')"
    :description="t('project.componentModal.description')"
  >
    <template #body>
      <div class="space-y-4">
        <UAlert
          v-if="componentFormError"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :description="componentFormError"
        />
        <UFormField :label="t('project.componentModal.name')" required>
          <UInput
            v-model="componentForm.name"
            :placeholder="t('project.componentModal.namePlaceholder')"
            maxlength="120"
            class="w-full"
          />
        </UFormField>
        <UFormField
          :label="t('project.componentModal.remoteUrl')"
          required
          :hint="t('project.componentModal.remoteUrlHint')"
        >
          <UInput
            v-model="componentForm.remoteUrl"
            :placeholder="t('project.componentModal.remoteUrlPlaceholder')"
            class="w-full"
          />
        </UFormField>
        <UFormField :label="t('project.componentModal.branch')" required>
          <UInput
            v-model="componentForm.branch"
            :placeholder="t('project.componentModal.branchPlaceholder')"
            maxlength="255"
            class="w-full"
          />
        </UFormField>
        <UCheckbox v-model="componentForm.syncEnabled" :label="t('project.componentModal.syncEnabled')" />
      </div>
    </template>
    <template #footer>
      <div class="flex w-full justify-end gap-2">
        <UButton
          :label="t('common.cancel')"
          color="neutral"
          variant="ghost"
          :disabled="componentSaving"
          @click="componentModalOpen = false"
        />
        <UButton
          :label="t('project.componentModal.create')"
          :loading="componentSaving"
          @click="submitComponentCreate"
        />
      </div>
    </template>
  </UModal>

  <AnnouncementFormModal
    v-model:open="annModalOpen"
    :announcement="editingAnnouncement"
    scope="project"
    :project-id="projectId"
    @saved="reload()"
  />
</template>

<script setup lang="ts">
import type {
  AnnouncementsResponse,
  Announcement,
  ComponentInfo,
  ComponentsResponse,
  Project
} from '~/types/api'
import { useI18n } from '~/i18n'
import { errorMessage } from '~/utils/api-error'
import { finalizeModeLabel, scopeLabel, visibilityLabel } from '~/utils/conditions'

definePageMeta({ layout: 'dashboard' })

const route = useRoute()
const api = useApi()
const toast = useToast()
const { t } = useI18n()
const projectId = computed(() => String(route.params.id))

const {
  data,
  pending,
  error,
  refresh: reload
} = await useAsyncData(
  () => `project-overview-${projectId.value}`,
  async () => {
    const [project, componentsRes, announcementsRes] = await Promise.all([
      api.get<Project>(`/api/v1/projects/${projectId.value}`),
      api.get<ComponentsResponse>(`/api/v1/projects/${projectId.value}/components`),
      api.get<AnnouncementsResponse>(`/api/v1/projects/${projectId.value}/announcements`)
    ])
    return {
      project,
      components: componentsRes.components,
      announcements: announcementsRes.announcements
    }
  },
  { watch: [projectId] }
)

const project = computed(() => data.value?.project ?? null)
const components = computed<ComponentInfo[]>(() => data.value?.components ?? [])
const announcements = computed<Announcement[]>(() => data.value?.announcements ?? [])
const loadError = computed(() => (error.value ? errorMessage(error.value) : ''))

const componentModalOpen = ref(false)
const componentSaving = ref(false)
const componentFormError = ref('')
const componentForm = reactive({
  name: '',
  remoteUrl: '',
  branch: 'main',
  syncEnabled: true
})

function openComponentCreate() {
  componentFormError.value = ''
  componentForm.name = ''
  componentForm.remoteUrl = ''
  componentForm.branch = 'main'
  componentForm.syncEnabled = true
  componentModalOpen.value = true
}

async function submitComponentCreate() {
  componentFormError.value = ''
  if (!componentForm.name.trim() || !componentForm.remoteUrl.trim() || !componentForm.branch.trim()) {
    componentFormError.value = t('project.componentModal.validation')
    return
  }
  componentSaving.value = true
  try {
    const component = await api.post<ComponentInfo>(`/api/v1/projects/${projectId.value}/components`, {
      name: componentForm.name,
      remoteUrl: componentForm.remoteUrl,
      branch: componentForm.branch,
      syncEnabled: componentForm.syncEnabled
    })
    componentModalOpen.value = false
    toast.add({ title: t('project.componentModal.created'), color: 'success', icon: 'i-lucide-check' })
    await navigateTo(`/projects/${projectId.value}/components/${component.id}`)
  } catch (err) {
    componentFormError.value = errorMessage(err)
  } finally {
    componentSaving.value = false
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
    !window.confirm(t('project.announcement.archiveConfirm', { title: announcement.title }))
  ) {
    return
  }
  try {
    await api.del(`/api/v1/announcements/${announcement.id}`, {})
    toast.add({ title: t('project.announcement.archived'), color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    toast.add({
      title: t('project.announcement.archiveFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  }
}
</script>
