<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar :title="t('projectAnnouncements.title')">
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
            v-if="project?.capabilities.canManage"
            icon="i-lucide-plus"
            :label="t('projectAnnouncements.publish')"
            @click="openCreate"
          />
        </template>
      </UDashboardNavbar>
    </template>

    <template #body>
      <div class="space-y-4">
        <UAlert
          v-if="loadError"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :title="t('projectAnnouncements.loadErrorTitle')"
          :description="loadError"
        >
          <template #actions>
            <UButton :label="t('common.retry')" color="error" variant="subtle" @click="reload()" />
          </template>
        </UAlert>

        <UCard v-if="announcements.length === 0 && !pending">
          <div class="py-8 text-center text-sm text-muted">{{ t('projectAnnouncements.empty') }}</div>
        </UCard>

        <UCard v-for="announcement in announcements" :key="announcement.id">
          <div class="space-y-2">
            <div class="flex flex-wrap items-start justify-between gap-2">
              <div class="flex flex-wrap items-center gap-2">
                <UBadge v-if="announcement.pinned" color="warning" variant="subtle" size="sm">
                  {{ t('announcements.pinned') }}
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
                  :aria-label="t('announcements.edit')"
                  @click="openEdit(announcement)"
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
            <h2 class="text-base font-semibold text-default">{{ announcement.title }}</h2>
            <p class="pt-prose text-sm text-muted">{{ announcement.body }}</p>
            <div class="text-xs text-muted">
              {{ t('announcements.publishedAt', { date: formatDate(announcement.publishedAt) }) }}
              <span v-if="announcement.expiresAt">
                · {{ t('announcements.expiresAt', { date: formatDate(announcement.expiresAt) }) }}
              </span>
            </div>
          </div>
        </UCard>
      </div>
    </template>
  </UDashboardPanel>

  <AnnouncementFormModal
    v-model:open="modalOpen"
    :announcement="editing"
    scope="project"
    :project-id="projectId"
    @saved="reload()"
  />
</template>

<script setup lang="ts">
import type { Announcement, AnnouncementsResponse, Project } from '~/types/api'
import { useI18n } from '~/i18n'
import { errorMessage } from '~/utils/api-error'
import { scopeLabel } from '~/utils/conditions'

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
  () => `project-announcements-${projectId.value}`,
  async () => {
    const [project, announcementsRes] = await Promise.all([
      api.get<Project>(`/api/v1/projects/${projectId.value}`),
      api.get<AnnouncementsResponse>(`/api/v1/projects/${projectId.value}/announcements`)
    ])
    return { project, announcements: announcementsRes.announcements }
  },
  { watch: [projectId] }
)

const project = computed(() => data.value?.project ?? null)
const announcements = computed<Announcement[]>(() => data.value?.announcements ?? [])
const loadError = computed(() => (error.value ? errorMessage(error.value) : ''))

const modalOpen = ref(false)
const editing = ref<Announcement | null>(null)

function openCreate() {
  editing.value = null
  modalOpen.value = true
}

function openEdit(announcement: Announcement) {
  editing.value = announcement
  modalOpen.value = true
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
</script>
