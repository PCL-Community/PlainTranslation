<template>
  <div class="flex min-h-dvh items-center justify-center bg-elevated/40 px-4 py-10">
    <div class="w-full max-w-md space-y-4">
      <div class="text-center space-y-2">
        <div class="mx-auto flex size-14 items-center justify-center rounded-2xl bg-primary/10">
          <UIcon name="i-lucide-languages" class="size-8 text-primary" />
        </div>
        <h1 class="text-2xl font-semibold text-default">PlainTranslation</h1>
        <p class="text-sm text-muted">WPF / Avalonia ResourceDictionary 翻译协作平台</p>
      </div>

      <UCard>
        <div class="space-y-4">
          <UAlert
            v-if="errorCode"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            title="登录未完成"
            :description="errorText"
          />
          <UAlert
            v-if="meta && !meta.authEnabled"
            color="warning"
            variant="subtle"
            icon="i-lucide-triangle-alert"
            title="GitHub 登录尚未配置"
            description="请联系平台管理员配置 GitHub OAuth App。"
          />

          <UButton
            to="/auth/github/start?return_to=%2Fprojects"
            external
            block
            size="lg"
            color="neutral"
            icon="i-simple-icons-github"
            label="使用 GitHub 登录"
            :disabled="!meta?.authEnabled"
          />
          <p class="text-xs leading-relaxed text-muted">
            仅支持通过 GitHub 登录。登录后默认可以阅读项目、提交译文建议并参与投票；评审和管理权限由项目规则或管理员授予。
          </p>
        </div>
      </UCard>

      <p class="text-center text-xs text-muted">
        提交的批准译文会由同步器直接提交到部件配置的 Git 分支。
      </p>
    </div>
  </div>
</template>

<script setup lang="ts">
import type { MetaPayload } from '~/types/api'

definePageMeta({ layout: 'default' })

const route = useRoute()
const api = useApi()

const { data: meta } = await useAsyncData('public-meta', async () => {
  try {
    return await api.get<MetaPayload>('/api/v1/meta')
  } catch {
    return null
  }
})

const errorCode = computed(() => (typeof route.query.error === 'string' ? route.query.error : ''))

const errorMessages: Record<string, string> = {
  github_not_configured: 'GitHub OAuth 尚未配置。',
  oauth_denied: 'GitHub 授权被取消。',
  oauth_failed: 'GitHub OAuth 请求无效，请重试。',
  oauth_exchange_failed: 'GitHub 授权码交换失败，请重新登录。',
  identity_failed: '无法读取 GitHub 身份信息，请重试。',
  state_failed: '登录状态校验失败或已过期，请重新发起登录。'
}

const errorText = computed(
  () => errorMessages[errorCode.value] ?? '登录过程中出现问题，请重新登录。'
)
</script>
