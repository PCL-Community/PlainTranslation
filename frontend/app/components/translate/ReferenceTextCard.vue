<template>
  <UCard>
    <template #header>
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <h2 class="text-sm font-semibold text-default">参考语言</h2>
          <UBadge v-if="referenceLocale" color="info" variant="outline" size="sm">{{ referenceLocale }}</UBadge>
        </div>
        <UBadge v-if="reference" color="neutral" variant="subtle" size="sm">
          {{ referenceSourceLabel(reference.source) }}
        </UBadge>
      </div>
    </template>
    <div v-if="reference" class="pt-code text-sm text-default">{{ reference.text }}</div>
    <div v-else class="rounded-lg border border-dashed border-default p-3 text-sm text-muted">
      该项目或资源组暂无可用的参考语言译文。
    </div>
  </UCard>
</template>

<script setup lang="ts">
import type { ReferenceInfo } from '~/types/api'

defineProps<{
  referenceLocale: string | null
  reference: ReferenceInfo | null
}>()

function referenceSourceLabel(source: string): string {
  if (source === 'platformFinal') return '平台定稿'
  if (source === 'referenceFile') return '仓库参考文件'
  if (source === 'repository') return '仓库译文'
  return source
}
</script>
