<template>
  <section
    class="pt-surface-section space-y-3"
    :class="conflict.resolvable ? 'border-error/50' : 'border-warning/50'"
  >
    <div class="flex flex-wrap items-center gap-2">
      <UIcon name="i-lucide-triangle-alert" class="size-5 text-error" />
      <h2 class="text-sm font-semibold text-highlighted">{{ t('translate.conflict.title') }}</h2>
      <UBadge v-if="!conflict.resolvable" color="warning" variant="subtle" size="sm">
        {{ t('translate.conflict.waiting') }}
      </UBadge>
    </div>
    <div class="grid gap-3 md:grid-cols-2">
      <div class="rounded-lg border border-default p-3">
        <div class="mb-1 text-xs font-medium text-muted">{{ t('translate.conflict.platformFinal') }}</div>
        <div class="pt-code text-sm text-default">{{ finalText ?? '—' }}</div>
      </div>
      <div class="rounded-lg border border-default p-3">
        <div class="mb-1 text-xs font-medium text-muted">{{ t('translate.conflict.repoCurrent') }}</div>
        <div class="pt-code text-sm text-default">
          {{ conflict.observedText ?? t('translate.conflict.missingNode') }}
        </div>
      </div>
    </div>
    <div v-if="conflict.resolvable && canReview" class="flex flex-wrap gap-2">
      <UButton
        :label="t('translate.conflict.acceptRepo')"
        color="neutral"
        variant="subtle"
        size="sm"
        :disabled="actionBusy !== null"
        :loading="actionBusy === 'resolve-conflict'"
        @click="emit('resolve', 'acceptRepo')"
      />
      <UButton
        :label="t('translate.conflict.reapplyFinal')"
        color="warning"
        variant="subtle"
        size="sm"
        :disabled="actionBusy !== null"
        :loading="actionBusy === 'resolve-conflict'"
        @click="emit('resolve', 'reapplyFinal')"
      />
    </div>
    <p v-else class="text-xs text-muted">
      {{ t('translate.conflict.reviewerOnly') }}
    </p>
  </section>
</template>

<script setup lang="ts">
import type { ConflictInfo } from '~/types/api'
import { useI18n } from '~/i18n'

defineProps<{
  conflict: ConflictInfo
  finalText?: string | null
  canReview: boolean
  actionBusy: string | null
}>()

const emit = defineEmits<{
  resolve: [resolution: 'acceptRepo' | 'reapplyFinal']
}>()

const { t } = useI18n()
</script>
