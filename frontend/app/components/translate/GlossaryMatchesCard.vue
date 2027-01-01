<template>
  <section v-if="glossary.length > 0" class="pt-surface-section">
    <div class="mb-2.5 flex items-center justify-between gap-2">
      <h2 class="text-sm font-semibold text-highlighted">{{ t('translate.glossary.title') }}</h2>
      <span class="text-xs text-muted">{{ t('common.itemCount', { count: glossary.length }) }}</span>
    </div>

    <div class="space-y-2.5">
      <div v-for="term in glossary" :key="term.id" class="space-y-1.5">
        <div class="flex flex-wrap items-center gap-1.5">
          <span class="text-sm font-medium text-highlighted">{{ term.sourceTerm }}</span>
          <UBadge v-if="term.doNotTranslate" color="warning" variant="subtle" size="sm">
            {{ t('translate.glossary.doNotTranslate') }}
          </UBadge>
          <UBadge v-if="term.caseSensitive" color="neutral" variant="subtle" size="sm">
            {{ t('translate.glossary.caseSensitive') }}
          </UBadge>
        </div>

        <template v-if="!term.doNotTranslate">
          <button
            v-if="targetTranslation(term)"
            type="button"
            class="group flex max-w-full items-center gap-1.5 rounded-md border border-default bg-elevated px-2.5 py-1.5 text-left text-sm text-default transition-colors hover:border-primary/50 hover:bg-primary/5"
            :title="t('translate.glossary.insertTitle', { text: targetTranslation(term) ?? '' })"
            @click="insertTerm(term)"
          >
            <UIcon
              name="i-lucide-plus"
              class="size-3.5 shrink-0 text-muted transition-colors group-hover:text-primary"
            />
            <span class="min-w-0 break-words font-medium">{{ targetTranslation(term) }}</span>
            <span class="ml-auto shrink-0 text-[11px] text-muted">{{ targetLocale }}</span>
          </button>
          <p v-else class="text-xs text-muted">
            {{ t('translate.glossary.noTranslation', { locale: targetLocale }) }}
          </p>

          <div
            v-if="otherTranslations(term).length > 0"
            class="flex flex-wrap gap-x-3 gap-y-1 pl-0.5 text-xs text-muted"
          >
            <span v-for="item in otherTranslations(term)" :key="item.locale">
              {{ t('translate.glossary.otherTranslation', { locale: item.locale, translation: item.translation }) }}
            </span>
          </div>
        </template>

        <p v-if="term.note" class="pt-prose text-xs text-muted">{{ term.note }}</p>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import type { GlossaryTranslation, MatchedGlossaryTerm } from '~/types/api'
import { useI18n } from '~/i18n'

const props = defineProps<{
  glossary: MatchedGlossaryTerm[]
  targetLocale: string
}>()

const emit = defineEmits<{
  insert: [text: string]
}>()

const { t } = useI18n()

function targetTranslation(term: MatchedGlossaryTerm): string | null {
  return term.translations.find((item) => item.locale === props.targetLocale)?.translation ?? null
}

function otherTranslations(term: MatchedGlossaryTerm): GlossaryTranslation[] {
  return term.translations.filter((item) => item.locale !== props.targetLocale)
}

function insertTerm(term: MatchedGlossaryTerm) {
  const text = targetTranslation(term)
  if (text) emit('insert', text)
}
</script>
