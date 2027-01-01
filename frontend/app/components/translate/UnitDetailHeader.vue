<template>
  <UCard>
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div class="min-w-0 space-y-1">
        <div class="flex flex-wrap items-center gap-2">
          <span class="pt-code text-base font-semibold text-default">{{ detail.unit.key }}</span>
          <UBadge :color="unitStatusColor(detail.status)" variant="subtle">{{ unitStatusLabel(detail.status) }}</UBadge>
          <UBadge color="neutral" variant="outline" size="sm">{{ detail.targetLocale }}</UBadge>
          <UBadge v-if="detail.unit.preserveSpace" color="neutral" variant="subtle" size="sm">保留空白</UBadge>
        </div>
        <div class="text-xs text-muted">
          源语言 {{ detail.sourceLocale }}
          <span v-if="detail.referenceLocale"> · 参考语言 {{ detail.referenceLocale }}</span>
          · 文件组 <span class="font-mono">{{ shortId(detail.unit.resourceGroupId) }}</span>
        </div>
      </div>
      <div class="text-xs text-muted">
        <div v-if="detail.final?.pushedAt">最近推送：{{ formatDate(detail.final.pushedAt) }}</div>
        <div v-if="detail.final?.pushedCommitSha">提交 <span class="font-mono">{{ shortSha(detail.final.pushedCommitSha) }}</span></div>
      </div>
    </div>
  </UCard>
</template>

<script setup lang="ts">
import type { UnitWorkspace } from '~/types/api'
import { formatDate, shortSha, unitStatusColor, unitStatusLabel } from '~/utils/conditions'

defineProps<{
  detail: UnitWorkspace
}>()

function shortId(id: string): string {
  return id.slice(0, 8)
}
</script>
