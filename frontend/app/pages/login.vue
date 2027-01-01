<template>
  <div class="relative flex min-h-dvh items-center justify-center bg-elevated/40 px-4 py-10">
    <div class="absolute right-4 top-4">
      <LocaleSwitcher />
    </div>
    <div class="w-full max-w-md space-y-4">
      <div class="space-y-2 text-center">
        <div class="mx-auto flex size-14 items-center justify-center rounded-2xl bg-primary/10">
          <UIcon name="i-lucide-languages" class="size-8 text-primary" />
        </div>
        <h1 class="text-2xl font-semibold text-default">{{ t('app.title') }}</h1>
        <p class="text-sm text-muted">{{ t('login.subtitle') }}</p>
      </div>

      <UCard>
        <div class="space-y-4">
          <UAlert
            v-if="errorCode"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            :title="t('login.errorTitle')"
            :description="errorText"
          />
          <UAlert
            v-if="meta && !meta.authEnabled"
            color="warning"
            variant="subtle"
            icon="i-lucide-triangle-alert"
            :title="t('login.notConfiguredTitle')"
            :description="t('login.notConfiguredDescription')"
          />

          <UButton
            to="/auth/github/start?return_to=%2Fprojects"
            external
            block
            size="lg"
            color="neutral"
            icon="i-simple-icons-github"
            :label="t('login.githubButton')"
            :disabled="!meta?.authEnabled"
          />
          <p class="text-xs leading-relaxed text-muted">
            {{ t('login.hint') }}
          </p>
        </div>
      </UCard>

      <p class="text-center text-xs text-muted">
        {{ t('login.footer') }}
      </p>
    </div>
  </div>
</template>

<script setup lang="ts">
import type { MetaPayload } from '~/types/api'
import { useI18n } from '~/i18n'

definePageMeta({ layout: 'default' })

const route = useRoute()
const api = useApi()
const { t, te } = useI18n()

const { data: meta } = await useAsyncData('public-meta', async () => {
  try {
    return await api.get<MetaPayload>('/api/v1/meta')
  } catch {
    return null
  }
})

const errorCode = computed(() => (typeof route.query.error === 'string' ? route.query.error : ''))

const errorText = computed(() => {
  const code = errorCode.value
  if (code && te(`login.errors.${code}`)) return t(`login.errors.${code}`)
  return t('login.errors.default')
})
</script>
