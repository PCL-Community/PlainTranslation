<template>
  <header class="sticky top-0 z-10 border-b border-default bg-default px-4 py-3 lg:px-6">
    <div class="flex items-start gap-2">
      <UButton
        v-if="showBack"
        icon="i-lucide-arrow-left"
        color="neutral"
        variant="ghost"
        size="sm"
        class="-ml-2 shrink-0 lg:hidden"
        :aria-label="t('translate.header.backToList')"
        @click="emit('back')"
      />
      <div class="min-w-0 flex-1">
        <div class="flex flex-wrap items-center gap-x-2 gap-y-1.5">
          <h2 class="pt-code min-w-0 break-all text-sm font-semibold text-highlighted sm:text-base">
            {{ detail.unit.key }}
          </h2>
          <UBadge :color="unitStatusColor(detail.status)" variant="subtle" size="sm">
            {{ unitStatusLabel(detail.status) }}
          </UBadge>
          <UBadge color="neutral" variant="outline" size="sm">{{ detail.targetLocale }}</UBadge>
          <UBadge v-if="detail.unit.preserveSpace" color="neutral" variant="subtle" size="sm">
            {{ t('translate.header.preserveSpace') }}
          </UBadge>
        </div>

        <div class="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted">
          <span>{{ t('translate.header.sourceLocale', { locale: detail.sourceLocale }) }}</span>
          <span v-if="detail.referenceLocale">
            {{ t('translate.header.referenceLocale', { locale: detail.referenceLocale }) }}
          </span>
          <span>{{ t('translate.header.resourceGroup', { id: shortId(detail.unit.resourceGroupId) }) }}</span>
          <span v-if="detail.final?.pushedAt">
            {{ t('translate.header.lastPushed', { date: formatDate(detail.final.pushedAt) }) }}
          </span>
          <span v-if="detail.final?.pushedCommitSha">
            {{ t('translate.header.commit', { sha: shortSha(detail.final.pushedCommitSha) }) }}
          </span>
        </div>
      </div>
    </div>
  </header>
</template>

<script setup lang="ts">
import type { UnitWorkspace } from '~/types/api'
import { useI18n } from '~/i18n'
import { formatDate, shortSha, unitStatusColor, unitStatusLabel } from '~/utils/conditions'

defineProps<{
  detail: UnitWorkspace
  showBack?: boolean
}>()

const emit = defineEmits<{
  back: []
}>()

const { t } = useI18n()

function shortId(id: string): string {
  return id.slice(0, 8)
}
</script>
