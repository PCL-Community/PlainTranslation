<template>
  <UModal
    :open="open"
    :title="title"
    :description="description"
    :dismissible="!loading"
    :close="!loading"
    @update:open="handleOpenChange"
  >
    <template #body>
      <div class="space-y-2.5">
        <div v-if="detail" class="rounded-lg border border-default bg-elevated px-3 py-2.5">
          <div class="mb-1 text-[11px] font-medium text-muted">{{ t('translate.confirm.relatedContent') }}</div>
          <div class="pt-code text-sm text-default">{{ detail }}</div>
        </div>
        <div v-if="secondaryDetail" class="rounded-lg border border-default bg-elevated px-3 py-2.5">
          <div class="mb-1 text-[11px] font-medium text-muted">{{ t('translate.confirm.compareContent') }}</div>
          <div class="pt-code text-sm text-default">{{ secondaryDetail }}</div>
        </div>
      </div>
    </template>

    <template #footer>
      <div class="flex w-full justify-end gap-2">
        <UButton
          :label="t('common.cancel')"
          color="neutral"
          variant="ghost"
          :disabled="loading"
          @click="emit('update:open', false)"
        />
        <UButton
          :label="confirmLabel"
          :color="confirmColor || 'primary'"
          :loading="loading"
          @click="emit('confirm')"
        />
      </div>
    </template>
  </UModal>
</template>

<script setup lang="ts">
import { useI18n } from '~/i18n'

const props = defineProps<{
  open: boolean
  title: string
  description: string
  detail?: string
  secondaryDetail?: string
  confirmLabel: string
  confirmColor?: 'primary' | 'error' | 'warning' | 'neutral' | 'success'
  loading: boolean
}>()

const emit = defineEmits<{
  'update:open': [open: boolean]
  confirm: []
}>()

const { t } = useI18n()

function handleOpenChange(value: boolean) {
  if (!value && props.loading) return
  emit('update:open', value)
}
</script>
