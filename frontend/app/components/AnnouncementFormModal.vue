<template>
  <UModal
    v-model:open="open"
    :title="isEditing ? t('announcementModal.editTitle') : t('announcementModal.createTitle')"
    :description="description"
  >
    <template #body>
      <div class="space-y-4">
        <UAlert
          v-if="errorText"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :description="errorText"
        />
        <UFormField :label="t('announcementModal.title')" required>
          <UInput
            v-model="form.title"
            :placeholder="t('announcementModal.titlePlaceholder')"
            maxlength="200"
            class="w-full"
          />
        </UFormField>
        <UFormField :label="t('announcementModal.body')" required>
          <UTextarea
            v-model="form.body"
            :rows="7"
            :placeholder="t('announcementModal.bodyPlaceholder')"
            maxlength="20000"
            class="w-full"
          />
        </UFormField>
        <UFormField v-if="!isEditing" :label="t('announcementModal.publishAt')">
          <UInput v-model="form.publishAt" type="datetime-local" class="w-full" />
        </UFormField>
        <UFormField v-if="!isEditing" :label="t('announcementModal.expiresAt')">
          <UInput v-model="form.expiresAt" type="datetime-local" class="w-full" />
        </UFormField>
        <UCheckbox v-model="form.pinned" :label="t('announcementModal.pinned')" />
      </div>
    </template>
    <template #footer>
      <div class="flex w-full justify-end gap-2">
        <UButton
          :label="t('common.cancel')"
          color="neutral"
          variant="ghost"
          :disabled="saving"
          @click="open = false"
        />
        <UButton
          :label="isEditing ? t('announcementModal.save') : t('announcementModal.publish')"
          :loading="saving"
          @click="submit"
        />
      </div>
    </template>
  </UModal>
</template>

<script setup lang="ts">
import type { Announcement } from '~/types/api'
import { useI18n } from '~/i18n'
import { errorMessage } from '~/utils/api-error'
import { scopeLabel } from '~/utils/conditions'

const open = defineModel<boolean>('open', { default: false })

const props = defineProps<{
  announcement?: Announcement | null
  scope?: 'global' | 'project' | 'component'
  projectId?: string | null
  componentId?: string | null
}>()

const emit = defineEmits<{
  saved: []
}>()

const api = useApi()
const toast = useToast()
const { t } = useI18n()
const saving = ref(false)
const errorText = ref('')

const isEditing = computed(() => Boolean(props.announcement?.id))
const effectiveScope = computed(() => props.announcement?.scope ?? props.scope ?? 'global')
const description = computed(() =>
  isEditing.value
    ? t('announcementModal.editDescription')
    : t('announcementModal.createDescription', { scope: scopeLabel(effectiveScope.value) })
)

const form = reactive({
  title: '',
  body: '',
  pinned: false,
  publishAt: '',
  expiresAt: ''
})

function toLocalInput(value: string | null | undefined): string {
  if (!value) return ''
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return ''
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`
}

function toIsoOrUndefined(value: string): string | undefined {
  if (!value) return undefined
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return undefined
  return date.toISOString()
}

function resetForm() {
  errorText.value = ''
  form.title = props.announcement?.title ?? ''
  form.body = props.announcement?.body ?? ''
  form.pinned = props.announcement?.pinned ?? false
  form.publishAt = ''
  form.expiresAt = ''
}

watch(
  () => props.announcement,
  () => resetForm(),
  { immediate: true }
)
watch(open, (value) => {
  if (value) resetForm()
})

async function submit() {
  errorText.value = ''
  if (!form.title.trim() || !form.body.trim()) {
    errorText.value = t('announcementModal.validation')
    return
  }
  saving.value = true
  try {
    if (isEditing.value && props.announcement) {
      await api.patch(`/api/v1/announcements/${props.announcement.id}`, {
        title: form.title,
        body: form.body,
        pinned: form.pinned
      })
    } else {
      const payload: Record<string, unknown> = {
        title: form.title,
        body: form.body,
        pinned: form.pinned
      }
      const publishAt = toIsoOrUndefined(form.publishAt)
      const expiresAt = toIsoOrUndefined(form.expiresAt)
      if (publishAt) payload.publishAt = publishAt
      if (expiresAt) payload.expiresAt = expiresAt
      if (effectiveScope.value === 'global') {
        await api.post('/api/v1/announcements', payload)
      } else if (effectiveScope.value === 'project') {
        if (!props.projectId) throw new Error(t('announcementModal.missingProject'))
        await api.post(`/api/v1/projects/${props.projectId}/announcements`, payload)
      } else {
        if (!props.componentId) throw new Error(t('announcementModal.missingComponent'))
        await api.post(`/api/v1/components/${props.componentId}/announcements`, payload)
      }
    }
    toast.add({
      title: isEditing.value ? t('announcementModal.toast.updated') : t('announcementModal.toast.created'),
      color: 'success',
      icon: 'i-lucide-check'
    })
    open.value = false
    emit('saved')
  } catch (err) {
    errorText.value = errorMessage(err)
  } finally {
    saving.value = false
  }
}
</script>
