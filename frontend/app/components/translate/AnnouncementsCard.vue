<template>
  <UCard>
    <template #header>
      <h2 class="text-sm font-semibold text-default">项目与部件公告</h2>
    </template>
    <div v-if="announcements.length === 0" class="text-sm text-muted">暂无相关公告。</div>
    <div v-else class="space-y-3">
      <div v-for="announcement in announcements" :key="announcement.id" class="space-y-1">
        <div class="flex flex-wrap items-center gap-1.5">
          <UBadge v-if="announcement.pinned" color="warning" variant="subtle" size="sm">置顶</UBadge>
          <UBadge color="neutral" variant="subtle" size="sm">{{ scopeLabel(announcement.scope) }}</UBadge>
          <span class="text-sm font-medium text-default">{{ announcement.title }}</span>
        </div>
        <p class="pt-prose text-sm text-muted">{{ announcement.body }}</p>
        <div class="text-xs text-muted">{{ formatDate(announcement.publishedAt) }}</div>
      </div>
    </div>
  </UCard>
</template>

<script setup lang="ts">
import type { Announcement } from '~/types/api'
import { formatDate, scopeLabel } from '~/utils/conditions'

defineProps<{
  announcements: Announcement[]
}>()
</script>
