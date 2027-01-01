<template>
  <section v-if="visibleAnnouncements.length > 0" class="pt-surface-section">
    <div class="mb-2 flex items-center justify-between gap-2">
      <h2 class="text-sm font-semibold text-highlighted">{{ t('translate.announcements.title') }}</h2>
      <span class="text-xs text-muted">{{ t('common.itemCount', { count: visibleAnnouncements.length }) }}</span>
    </div>
    <div class="space-y-2.5">
      <div
        v-for="announcement in visibleAnnouncements"
        :key="announcement.id"
        class="rounded-lg border border-default bg-elevated/50 px-3 py-2.5"
      >
        <div class="flex items-start justify-between gap-2">
          <div class="flex min-w-0 flex-wrap items-center gap-1.5">
            <UBadge v-if="announcement.pinned" color="warning" variant="subtle" size="sm">
              {{ t('translate.announcements.pinned') }}
            </UBadge>
            <UBadge color="neutral" variant="subtle" size="sm">{{ scopeLabel(announcement.scope) }}</UBadge>
            <span class="text-sm font-medium text-default">{{ announcement.title }}</span>
          </div>
          <UButton
            icon="i-lucide-x"
            color="neutral"
            variant="ghost"
            size="xs"
            :aria-label="t('translate.announcements.dismiss', { title: announcement.title })"
            @click="dismiss(announcement.id)"
          />
        </div>
        <p class="pt-prose mt-1.5 text-sm text-muted">{{ announcement.body }}</p>
        <div class="mt-1.5 text-xs text-muted">{{ formatDate(announcement.publishedAt) }}</div>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import type { Announcement } from '~/types/api'
import { useI18n } from '~/i18n'
import { formatDate, scopeLabel } from '~/utils/conditions'

const props = defineProps<{
  announcements: Announcement[]
}>()

const { t } = useI18n()

const dismissed = ref<Set<string>>(new Set())

const visibleAnnouncements = computed(() =>
  props.announcements.filter((announcement) => !dismissed.value.has(announcement.id))
)

function dismiss(id: string) {
  const next = new Set(dismissed.value)
  next.add(id)
  dismissed.value = next
}
</script>
