<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar :title="t('glossary.title')">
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
            v-if="project?.capabilities.canReview"
            icon="i-lucide-plus"
            :label="t('glossary.add')"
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
          :title="t('glossary.loadErrorTitle')"
          :description="loadError"
        >
          <template #actions>
            <UButton :label="t('common.retry')" color="error" variant="subtle" @click="reload()" />
          </template>
        </UAlert>

        <UCard v-if="project">
          <p class="text-sm text-muted">
            {{ t('glossary.intro') }}
          </p>
        </UCard>

        <UTable
          v-if="project"
          :data="terms"
          :columns="columns"
          :loading="pending"
          class="rounded-lg border border-default"
        >
          <template #term-cell="{ row }">
            <div class="space-y-1">
              <div class="font-medium text-default">{{ row.original.sourceTerm }}</div>
              <div class="flex flex-wrap gap-1">
                <UBadge v-if="row.original.caseSensitive" color="neutral" variant="subtle" size="sm">
                  {{ t('glossary.caseSensitive') }}
                </UBadge>
                <UBadge v-if="row.original.doNotTranslate" color="warning" variant="subtle" size="sm">
                  {{ t('glossary.doNotTranslate') }}
                </UBadge>
              </div>
            </div>
          </template>
          <template #translations-cell="{ row }">
            <div v-if="row.original.translations.length === 0" class="text-sm text-muted">
              {{ t('glossary.noTranslations') }}
            </div>
            <div v-else class="flex flex-wrap gap-1.5">
              <UBadge
                v-for="t in row.original.translations"
                :key="t.locale"
                color="primary"
                variant="subtle"
                size="sm"
              >
                {{ t.locale }}：{{ t.translation }}
              </UBadge>
            </div>
          </template>
          <template #note-cell="{ row }">
            <span class="pt-prose text-sm text-muted">{{ row.original.note || '—' }}</span>
          </template>
          <template v-if="project.capabilities.canReview" #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
              <UButton
                icon="i-lucide-pencil"
                color="neutral"
                variant="ghost"
                size="xs"
                :aria-label="t('glossary.edit')"
                @click="openEdit(row.original)"
              />
              <UButton
                icon="i-lucide-trash-2"
                color="error"
                variant="ghost"
                size="xs"
                :aria-label="t('glossary.delete')"
                @click="removeTerm(row.original)"
              />
            </div>
          </template>
          <template #empty>
            <div class="py-8 text-center text-sm text-muted">
              {{ t('glossary.empty') }}
            </div>
          </template>
        </UTable>
      </div>
    </template>
  </UDashboardPanel>

  <UModal
    v-model:open="modalOpen"
    :title="editing ? t('glossary.modal.editTitle') : t('glossary.modal.createTitle')"
    :description="t('glossary.modal.description')"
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
        <UFormField :label="t('glossary.modal.sourceTerm')" required>
          <UInput
            v-model="form.sourceTerm"
            :placeholder="t('glossary.modal.sourceTermPlaceholder')"
            maxlength="500"
            class="w-full"
          />
        </UFormField>
        <div class="flex flex-wrap gap-4">
          <UCheckbox v-model="form.caseSensitive" :label="t('glossary.modal.caseSensitive')" />
          <UCheckbox v-model="form.doNotTranslate" :label="t('glossary.modal.doNotTranslate')" />
        </div>
        <UFormField :label="t('glossary.modal.note')">
          <UTextarea
            v-model="form.note"
            :rows="2"
            :placeholder="t('glossary.modal.notePlaceholder')"
            maxlength="4000"
            class="w-full"
          />
        </UFormField>
        <div class="space-y-3">
          <div class="text-sm font-medium text-default">{{ t('glossary.modal.translations') }}</div>
          <UFormField v-for="locale in editableLocales" :key="locale" :label="locale">
            <UInput
              v-model="form.translations[locale]"
              :placeholder="t('glossary.modal.translationPlaceholder', { locale })"
              maxlength="500"
              class="w-full"
            />
          </UFormField>
        </div>
      </div>
    </template>
    <template #footer>
      <div class="flex w-full justify-end gap-2">
        <UButton
          :label="t('common.cancel')"
          color="neutral"
          variant="ghost"
          :disabled="saving"
          @click="modalOpen = false"
        />
        <UButton
          :label="editing ? t('glossary.modal.save') : t('glossary.modal.create')"
          :loading="saving"
          @click="submit"
        />
      </div>
    </template>
  </UModal>
</template>

<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui'
import type { GlossaryResponse, GlossaryTerm, Project } from '~/types/api'
import { useI18n } from '~/i18n'
import { errorMessage } from '~/utils/api-error'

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
  () => `project-glossary-${projectId.value}`,
  async () => {
    const [project, glossary] = await Promise.all([
      api.get<Project>(`/api/v1/projects/${projectId.value}`),
      api.get<GlossaryResponse>(`/api/v1/projects/${projectId.value}/glossary`)
    ])
    return { project, terms: glossary.terms }
  },
  { watch: [projectId] }
)

const project = computed(() => data.value?.project ?? null)
const terms = computed<GlossaryTerm[]>(() => data.value?.terms ?? [])
const loadError = computed(() => (error.value ? errorMessage(error.value) : ''))

const editableLocales = computed(() => {
  const p = project.value
  if (!p) return []
  return p.locales.map((l) => l.locale).filter((locale) => locale !== p.sourceLocale)
})

const columns = computed<TableColumn<GlossaryTerm>[]>(() => {
  const base: TableColumn<GlossaryTerm>[] = [
    { id: 'term', header: t('glossary.columns.sourceTerm') },
    { id: 'translations', header: t('glossary.columns.translations') },
    { id: 'note', header: t('glossary.columns.note') }
  ]
  if (project.value?.capabilities.canReview) {
    base.push({ id: 'actions', header: '' })
  }
  return base
})

const modalOpen = ref(false)
const saving = ref(false)
const formError = ref('')
const editing = ref<GlossaryTerm | null>(null)
const form = reactive<{
  sourceTerm: string
  caseSensitive: boolean
  doNotTranslate: boolean
  note: string
  translations: Record<string, string>
}>({
  sourceTerm: '',
  caseSensitive: false,
  doNotTranslate: false,
  note: '',
  translations: {}
})

function resetTranslations() {
  const map: Record<string, string> = {}
  for (const locale of editableLocales.value) map[locale] = ''
  form.translations = map
}

function openCreate() {
  editing.value = null
  formError.value = ''
  form.sourceTerm = ''
  form.caseSensitive = false
  form.doNotTranslate = false
  form.note = ''
  resetTranslations()
  modalOpen.value = true
}

function openEdit(term: GlossaryTerm) {
  editing.value = term
  formError.value = ''
  form.sourceTerm = term.sourceTerm
  form.caseSensitive = term.caseSensitive
  form.doNotTranslate = term.doNotTranslate
  form.note = term.note
  resetTranslations()
  for (const t of term.translations) {
    if (t.locale in form.translations) form.translations[t.locale] = t.translation
  }
  modalOpen.value = true
}

async function submit() {
  formError.value = ''
  if (!form.sourceTerm.trim()) {
    formError.value = t('glossary.validation.sourceTerm')
    return
  }
  const translations = editableLocales.value
    .map((locale) => ({
      locale,
      translation: (form.translations[locale] ?? '').trim()
    }))
    .filter((t) => t.translation.length > 0)

  saving.value = true
  try {
    const payload = {
      sourceTerm: form.sourceTerm,
      caseSensitive: form.caseSensitive,
      doNotTranslate: form.doNotTranslate,
      note: form.note,
      translations
    }
    if (editing.value) {
      await api.patch(`/api/v1/glossary/${editing.value.id}`, payload)
    } else {
      await api.post(`/api/v1/projects/${projectId.value}/glossary`, payload)
    }
    modalOpen.value = false
    toast.add({
      title: editing.value ? t('glossary.toast.updated') : t('glossary.toast.created'),
      color: 'success',
      icon: 'i-lucide-check'
    })
    await reload()
  } catch (err) {
    formError.value = errorMessage(err)
  } finally {
    saving.value = false
  }
}

async function removeTerm(term: GlossaryTerm) {
  if (
    typeof window !== 'undefined' &&
    !window.confirm(t('glossary.deleteConfirm', { term: term.sourceTerm }))
  ) {
    return
  }
  try {
    await api.del(`/api/v1/glossary/${term.id}`, {})
    toast.add({ title: t('glossary.toast.deleted'), color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    toast.add({
      title: t('glossary.toast.deleteFailed'),
      description: errorMessage(err),
      color: 'error',
      icon: 'i-lucide-circle-alert'
    })
  }
}
</script>
