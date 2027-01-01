<template>
  <section class="pt-surface-section">
    <div class="mb-2.5 flex flex-wrap items-center justify-between gap-2">
      <div class="flex items-center gap-2">
        <h2 class="text-sm font-semibold text-highlighted">{{ t('translate.reference.title') }}</h2>
        <UBadge v-if="referenceLocale" color="info" variant="outline" size="sm">{{ referenceLocale }}</UBadge>
      </div>
      <UBadge v-if="reference" color="neutral" variant="subtle" size="sm">
        {{ referenceSourceLabel(reference.source) }}
      </UBadge>
    </div>
    <div v-if="reference" class="pt-source-text text-default">{{ reference.text }}</div>
    <p v-else class="text-sm text-muted">{{ t('translate.reference.empty') }}</p>
  </section>
</template>

<script setup lang="ts">
import type { ReferenceInfo } from '~/types/api'
import { useI18n } from '~/i18n'

defineProps<{
  referenceLocale: string | null
  reference: ReferenceInfo | null
}>()

const { t } = useI18n()

function referenceSourceLabel(source: string): string {
  if (source === 'platformFinal') return t('translate.reference.sources.platformFinal')
  if (source === 'referenceFile') return t('translate.reference.sources.referenceFile')
  if (source === 'repository') return t('translate.reference.sources.repository')
  return source
}
</script>
