<template>
  <UApp :locale="uiLocale">
    <NuxtLayout>
      <NuxtPage />
    </NuxtLayout>
  </UApp>
</template>

<script setup lang="ts">
import { en, zh_cn } from '@nuxt/ui/locale'
import { useI18n } from '~/i18n'

const { locale } = useI18n()

const uiLocale = computed(() => (locale.value === 'zh-CN' ? zh_cn : en))

useHead({
  htmlAttrs: { lang: computed(() => locale.value) }
})
</script>
