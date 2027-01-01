<template>
  <UCard>
    <template #header>
      <h2 class="text-sm font-semibold text-default">定稿历史</h2>
    </template>
    <div class="divide-y divide-default">
      <div v-for="entry in history" :key="entry.id" class="py-3 first:pt-0 last:pb-0 space-y-1">
        <div class="flex flex-wrap items-center gap-1.5 text-xs">
          <UBadge :color="entry.active ? 'success' : 'neutral'" variant="subtle" size="sm">
            {{ entry.active ? '当前版本' : entry.revokedAt ? '已撤回' : '已被替代' }}
          </UBadge>
          <UBadge v-if="entry.stale" color="warning" variant="subtle" size="sm">原文已变更</UBadge>
          <UBadge color="neutral" variant="outline" size="sm">{{ entry.method === 'vote' ? '票数定稿' : '人工定稿' }}</UBadge>
          <span class="text-muted">{{ formatDate(entry.createdAt) }}</span>
          <span v-if="entry.pushedCommitSha" class="font-mono text-muted">{{ shortSha(entry.pushedCommitSha) }}</span>
        </div>
        <div class="pt-code text-sm text-muted">{{ entry.text }}</div>
        <div v-if="entry.revokeReason" class="text-xs text-muted">撤回原因：{{ entry.revokeReason }}</div>
      </div>
    </div>
  </UCard>
</template>

<script setup lang="ts">
import type { HistoryInfo } from '~/types/api'
import { formatDate, shortSha } from '~/utils/conditions'

defineProps<{
  history: HistoryInfo[]
}>()
</script>
