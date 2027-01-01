<template>
  <section class="pt-surface-section">
    <div class="mb-2.5 flex flex-wrap items-center justify-between gap-2">
      <h2 class="text-sm font-semibold text-highlighted">{{ t('translate.source.title') }}</h2>
      <div class="flex flex-wrap items-center gap-1.5">
        <UBadge v-if="preserveSpace" color="neutral" variant="subtle" size="sm">
          {{ t('translate.header.preserveSpace') }}
        </UBadge>
        <UBadge color="neutral" variant="outline" size="sm">{{ sourceLocale }}</UBadge>
      </div>
    </div>
    <div class="pt-source-text text-default">{{ sourceText }}</div>
  </section>
</template>

<script setup lang="ts">
import { useI18n } from '~/i18n'

defineProps<{
  sourceLocale: string
  sourceText: string
  preserveSpace?: boolean
}>()

const { t } = useI18n()
</script>
