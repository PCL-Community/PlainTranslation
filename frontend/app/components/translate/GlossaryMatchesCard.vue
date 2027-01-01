<template>
  <UCard>
    <template #header>
      <h2 class="text-sm font-semibold text-default">命中的术语</h2>
    </template>
    <div v-if="glossary.length === 0" class="text-sm text-muted">原文中没有命中项目术语表条目。</div>
    <div v-else class="space-y-2">
      <div v-for="term in glossary" :key="term.id" class="rounded-lg border border-default p-3 space-y-1">
        <div class="flex flex-wrap items-center gap-1.5">
          <span class="text-sm font-medium text-default">{{ term.sourceTerm }}</span>
          <UBadge v-if="term.doNotTranslate" color="warning" variant="subtle" size="sm">不翻译</UBadge>
          <UBadge v-if="term.caseSensitive" color="neutral" variant="subtle" size="sm">区分大小写</UBadge>
        </div>
        <div class="flex flex-wrap gap-1.5">
          <UBadge
            v-for="t in term.translations"
            :key="t.locale"
            :color="t.locale === targetLocale ? 'primary' : 'neutral'"
            variant="subtle"
            size="sm"
          >
            {{ t.locale }}：{{ t.translation }}
          </UBadge>
        </div>
        <p v-if="term.note" class="pt-prose text-xs text-muted">{{ term.note }}</p>
      </div>
    </div>
  </UCard>
</template>

<script setup lang="ts">
import type { MatchedGlossaryTerm } from '~/types/api'

defineProps<{
  glossary: MatchedGlossaryTerm[]
  targetLocale: string
}>()
</script>
