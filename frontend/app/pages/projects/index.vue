<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar :title="t('projects.title')">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #right>
          <UButton
            v-if="session?.platform.admin"
            icon="i-lucide-plus"
            :label="t('projects.new')"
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
          :title="t('projects.loadErrorTitle')"
          :description="loadError"
        >
          <template #actions>
            <UButton :label="t('common.retry')" color="error" variant="subtle" @click="reload()" />
          </template>
        </UAlert>

        <div v-if="pending" class="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          <UCard v-for="n in 3" :key="n">
            <USkeleton class="h-5 w-40" />
            <USkeleton class="mt-3 h-4 w-full" />
            <USkeleton class="mt-2 h-4 w-2/3" />
          </UCard>
        </div>

        <UCard v-else-if="projects.length === 0">
          <div class="flex flex-col items-center gap-3 py-10 text-center">
            <UIcon name="i-lucide-folder-open" class="size-10 text-muted" />
            <div class="text-base font-medium text-default">{{ t('projects.emptyTitle') }}</div>
            <p class="max-w-md text-sm text-muted">
              {{ t('projects.emptyDescription') }}
            </p>
            <UButton
              v-if="session?.platform.admin"
              icon="i-lucide-plus"
              :label="t('projects.createFirst')"
              @click="openCreate"
            />
          </div>
        </UCard>

        <div v-else class="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          <UCard v-for="project in projects" :key="project.id" class="flex flex-col">
            <div class="space-y-3">
              <div class="flex items-start justify-between gap-3">
                <div class="min-w-0">
                  <NuxtLink
                    :to="`/projects/${project.id}`"
                    class="block truncate text-base font-semibold text-default no-underline hover:text-primary"
                  >
                    {{ project.name }}
                  </NuxtLink>
                  <div class="mt-1 flex flex-wrap gap-1.5">
                    <UBadge :color="project.visibility === 'restricted' ? 'warning' : 'info'" variant="subtle" size="sm">
                      {{ visibilityLabel(project.visibility) }}
                    </UBadge>
                    <UBadge color="neutral" variant="subtle" size="sm">
                      {{ finalizeModeLabel(project.finalizeMode) }}
                    </UBadge>
                  </div>
                </div>
                <UButton
                  :to="`/projects/${project.id}`"
                  icon="i-lucide-arrow-up-right"
                  color="neutral"
                  variant="ghost"
                  :aria-label="t('projects.openAria')"
                />
              </div>

              <p class="pt-prose line-clamp-2 min-h-10 text-sm text-muted">
                {{ project.description || t('projects.noDescription') }}
              </p>

              <div class="space-y-2 text-xs">
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class="text-muted">{{ t('projects.sourceLocale') }}</span>
                  <UBadge color="neutral" variant="outline" size="sm">{{ project.sourceLocale }}</UBadge>
                  <span v-if="project.referenceLocale" class="ml-1 text-muted">{{ t('projects.referenceLocale') }}</span>
                  <UBadge v-if="project.referenceLocale" color="neutral" variant="outline" size="sm">
                    {{ project.referenceLocale }}
                  </UBadge>
                </div>
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class="text-muted">{{ t('projects.targetLocales') }}</span>
                  <UBadge
                    v-for="locale in project.targetLocales"
                    :key="locale"
                    color="primary"
                    variant="subtle"
                    size="sm"
                  >
                    {{ locale }}
                  </UBadge>
                </div>
              </div>
            </div>

            <template #footer>
              <div class="flex items-center justify-between gap-2">
                <div class="flex flex-wrap gap-1">
                  <UBadge v-if="project.capabilities.canManage" color="primary" variant="subtle" size="sm">
                    {{ t('projects.canManage') }}
                  </UBadge>
                  <UBadge v-else-if="project.capabilities.canReview" color="info" variant="subtle" size="sm">
                    {{ t('projects.canReview') }}
                  </UBadge>
                </div>
                <UButton
                  :to="`/projects/${project.id}`"
                  :label="t('projects.enter')"
                  trailing-icon="i-lucide-arrow-right"
                  size="sm"
                />
              </div>
            </template>
          </UCard>
        </div>
      </div>
    </template>
  </UDashboardPanel>

  <UModal
    v-model:open="createOpen"
    :title="t('projects.modal.title')"
    :description="t('projects.modal.description')"
  >
    <template #body>
      <div class="space-y-4">
        <UAlert
          v-if="formError"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :description="formError"
        />
        <UFormField :label="t('projects.modal.name')" required>
          <UInput
            v-model="form.name"
            :placeholder="t('projects.modal.namePlaceholder')"
            maxlength="120"
            class="w-full"
          />
        </UFormField>
        <UFormField :label="t('projects.modal.descriptionLabel')">
          <UTextarea
            v-model="form.description"
            :rows="3"
            :placeholder="t('projects.modal.descriptionPlaceholder')"
            maxlength="4000"
            class="w-full"
          />
        </UFormField>
        <div class="grid gap-4 sm:grid-cols-2">
          <UFormField :label="t('projects.modal.visibility')">
            <USelect v-model="form.visibility" :items="visibilityOptions" value-key="value" class="w-full" />
          </UFormField>
          <UFormField :label="t('projects.modal.finalizeMode')">
            <USelect v-model="form.finalizeMode" :items="finalizeOptions" value-key="value" class="w-full" />
          </UFormField>
        </div>
        <div class="grid gap-4 sm:grid-cols-2">
          <UFormField :label="t('projects.modal.sourceLocale')" required :hint="t('projects.modal.sourceLocaleHint')">
            <UInput v-model="form.sourceLocale" placeholder="en-US" class="w-full" />
          </UFormField>
          <UFormField :label="t('projects.modal.referenceLocale')" :hint="t('projects.modal.referenceLocaleHint')">
            <UInput v-model="form.referenceLocale" placeholder="zh-CN" class="w-full" />
          </UFormField>
        </div>
        <UFormField :label="t('projects.modal.targetLocales')" required :hint="t('projects.modal.targetLocalesHint')">
          <UInput v-model="form.targetLocalesInput" placeholder="zh-CN, ja-JP" class="w-full" />
        </UFormField>
        <div v-if="form.finalizeMode === 'vote'" class="grid gap-4 sm:grid-cols-3">
          <UFormField :label="t('projects.modal.minVotes')">
            <UInput v-model.number="form.voteMinVotes" type="number" min="1" max="1000" class="w-full" />
          </UFormField>
          <UFormField :label="t('projects.modal.minParticipants')">
            <UInput v-model.number="form.voteMinParticipants" type="number" min="1" max="10000" class="w-full" />
          </UFormField>
          <UFormField :label="t('projects.modal.voteDuration')">
            <UInput v-model.number="form.voteDurationHours" type="number" min="1" max="2160" class="w-full" />
          </UFormField>
        </div>
        <UFormField :label="t('projects.modal.syncInterval')">
          <UInput v-model.number="form.syncIntervalMinutes" type="number" min="1" max="10080" class="w-full" />
        </UFormField>
      </div>
    </template>
    <template #footer>
      <div class="flex w-full justify-end gap-2">
        <UButton
          :label="t('common.cancel')"
          color="neutral"
          variant="ghost"
          :disabled="saving"
          @click="createOpen = false"
        />
        <UButton :label="t('projects.modal.create')" :loading="saving" @click="submitCreate" />
      </div>
    </template>
  </UModal>
</template>

<script setup lang="ts">
import type { Project, ProjectsResponse } from '~/types/api'
import { useI18n } from '~/i18n'
import { errorMessage } from '~/utils/api-error'
import { finalizeModeLabel, visibilityLabel } from '~/utils/conditions'

definePageMeta({ layout: 'dashboard' })

const api = useApi()
const session = useAuthSession().session
const toast = useToast()
const { t } = useI18n()

const {
  data: projectsData,
  pending,
  error,
  refresh: reload
} = await useAsyncData('projects-list', () => api.get<ProjectsResponse>('/api/v1/projects'))

const projects = computed<Project[]>(() => projectsData.value?.projects ?? [])
const loadError = computed(() => (error.value ? errorMessage(error.value) : ''))

const visibilityOptions = computed(() => [
  { label: t('projects.options.visibility.authenticated'), value: 'authenticated' },
  { label: t('projects.options.visibility.restricted'), value: 'restricted' }
])
const finalizeOptions = computed(() => [
  { label: t('projects.options.finalize.manual'), value: 'manual' },
  { label: t('projects.options.finalize.vote'), value: 'vote' }
])

const createOpen = ref(false)
const saving = ref(false)
const formError = ref('')
const form = reactive({
  name: '',
  description: '',
  visibility: 'authenticated',
  sourceLocale: 'en-US',
  referenceLocale: 'zh-CN',
  targetLocalesInput: 'zh-CN, ja-JP',
  finalizeMode: 'manual',
  voteMinVotes: 2,
  voteMinParticipants: 2,
  voteDurationHours: 168,
  syncIntervalMinutes: 15
})

function openCreate() {
  formError.value = ''
  createOpen.value = true
}

async function submitCreate() {
  formError.value = ''
  if (!form.name.trim()) {
    formError.value = t('projects.validation.name')
    return
  }
  const targetLocales = parseLocaleList(form.targetLocalesInput)
  if (targetLocales.length === 0) {
    formError.value = t('projects.validation.targetLocales')
    return
  }
  saving.value = true
  try {
    const payload = {
      name: form.name,
      description: form.description,
      visibility: form.visibility,
      sourceLocale: form.sourceLocale,
      referenceLocale: form.referenceLocale.trim() || undefined,
      targetLocales,
      finalizeMode: form.finalizeMode,
      voteMinVotes: Number(form.voteMinVotes),
      voteMinParticipants: Number(form.voteMinParticipants),
      voteDurationHours: Number(form.voteDurationHours),
      syncIntervalMinutes: Number(form.syncIntervalMinutes)
    }
    const project = await api.post<Project>('/api/v1/projects', payload)
    createOpen.value = false
    toast.add({ title: t('projects.toast.created'), color: 'success', icon: 'i-lucide-check' })
    await reload()
    await navigateTo(`/projects/${project.id}`)
  } catch (err) {
    formError.value = errorMessage(err)
  } finally {
    saving.value = false
  }
}
</script>
