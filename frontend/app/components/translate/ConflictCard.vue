<template>
  <UCard :class="conflict.resolvable ? 'border-error/50' : 'border-warning/50'">
    <div class="space-y-3">
      <div class="flex items-center gap-2">
        <UIcon name="i-lucide-triangle-alert" class="size-5 text-error" />
        <h2 class="text-sm font-semibold text-default">同步冲突</h2>
        <UBadge v-if="!conflict.resolvable" color="warning" variant="subtle" size="sm">等待同步器确认</UBadge>
      </div>
      <div class="grid gap-3 md:grid-cols-2">
        <div class="rounded-lg border border-default p-3">
          <div class="mb-1 text-xs font-medium text-muted">平台定稿</div>
          <div class="pt-code text-sm text-default">{{ finalText ?? '—' }}</div>
        </div>
        <div class="rounded-lg border border-default p-3">
          <div class="mb-1 text-xs font-medium text-muted">仓库当前内容</div>
          <div class="pt-code text-sm text-default">{{ conflict.observedText ?? '（文件或节点已不存在）' }}</div>
        </div>
      </div>
      <div v-if="conflict.resolvable && canReview" class="flex flex-wrap gap-2">
        <UButton label="接受仓库版本" color="neutral" variant="subtle" size="sm" :disabled="actionBusy !== null" @click="emit('resolve', 'acceptRepo')" />
        <UButton label="重新应用平台版本" color="warning" variant="subtle" size="sm" :disabled="actionBusy !== null" @click="emit('resolve', 'reapplyFinal')" />
      </div>
      <p v-else class="text-xs text-muted">
        该冲突需要评审者处理。若同步器尚未写入冲突记录，请先刷新或等待下一次同步完成。
      </p>
    </div>
  </UCard>
</template>

<script setup lang="ts">
import type { ConflictInfo } from '~/types/api'

defineProps<{
  conflict: ConflictInfo
  finalText?: string | null
  canReview: boolean
  actionBusy: string | null
}>()

const emit = defineEmits<{
  resolve: [resolution: 'acceptRepo' | 'reapplyFinal']
}>()
</script>
