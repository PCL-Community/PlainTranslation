<template>
  <section class="pt-surface-section">
    <div class="mb-2.5 flex items-center justify-between gap-2">
      <h2 class="text-sm font-semibold text-highlighted">{{ t('translate.history.title') }}</h2>
      <span class="text-xs text-muted">{{ t('common.itemCount', { count: history.length }) }}</span>
    </div>
    <div class="divide-y divide-default">
      <div v-for="entry in history" :key="entry.id" class="space-y-1 py-3 first:pt-0 last:pb-0">
        <div class="flex flex-wrap items-center gap-1.5 text-xs">
          <UBadge :color="entry.active ? 'success' : 'neutral'" variant="subtle" size="sm">
            {{
              entry.active
                ? t('translate.history.current')
                : entry.revokedAt
                  ? t('translate.history.revoked')
                  : t('translate.history.superseded')
            }}
          </UBadge>
          <UBadge v-if="entry.stale" color="warning" variant="subtle" size="sm">
            {{ t('translate.history.stale') }}
          </UBadge>
          <UBadge color="neutral" variant="outline" size="sm">
            {{ entry.method === 'vote' ? t('translate.history.methodVote') : t('translate.history.methodManual') }}
          </UBadge>
          <span class="text-muted">{{ formatDate(entry.createdAt) }}</span>
          <span v-if="entry.pushedCommitSha" class="font-mono text-muted">
            {{ shortSha(entry.pushedCommitSha) }}
          </span>
        </div>
        <div class="pt-code text-sm text-muted">{{ entry.text }}</div>
        <div v-if="entry.revokeReason" class="text-xs text-muted">
          {{ t('translate.history.revokeReason', { reason: entry.revokeReason }) }}
        </div>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import type { HistoryInfo } from '~/types/api'
import { useI18n } from '~/i18n'
import { formatDate, shortSha } from '~/utils/conditions'

defineProps<{
  history: HistoryInfo[]
}>()

const { t } = useI18n()
</script>
