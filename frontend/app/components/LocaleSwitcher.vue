<template>
  <UDropdownMenu :items="items" :content="{ align: 'end' }">
    <UButton
      icon="i-lucide-languages"
      :label="iconOnly ? undefined : currentLabel"
      color="neutral"
      variant="ghost"
      size="sm"
      :block="block"
      :aria-label="t('common.switchLanguage')"
      :title="t('common.switchLanguage')"
    />
  </UDropdownMenu>
</template>

<script setup lang="ts">
import { useI18n } from '~/i18n'

defineProps<{
  iconOnly?: boolean
  block?: boolean
}>()

const { locale, localeOptions, setLocale, t } = useI18n()

const currentLabel = computed(
  () => localeOptions.value.find((option) => option.value === locale.value)?.label ?? locale.value
)

const items = computed(() =>
  localeOptions.value.map((option) => ({
    label: option.label,
    icon: option.value === locale.value ? 'i-lucide-check' : undefined,
    onSelect: () => setLocale(option.value)
  }))
)
</script>
