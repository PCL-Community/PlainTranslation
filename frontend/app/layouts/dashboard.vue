<template>
  <UDashboardGroup storage="local">
    <UDashboardSidebar collapsible :default-open="true">
      <template #header="{ collapsed }">
        <NuxtLink to="/projects" class="flex min-w-0 items-center gap-2 text-default no-underline">
          <UIcon name="i-lucide-languages" class="size-6 shrink-0 text-primary" />
          <div v-if="!collapsed" class="min-w-0">
            <div class="truncate text-sm font-semibold">PlainTranslation</div>
            <div class="truncate text-xs text-muted">XAML 翻译协作平台</div>
          </div>
        </NuxtLink>
      </template>

      <template #default="{ collapsed }">
        <UNavigationMenu :items="navigation" orientation="vertical" :collapsed="collapsed" />
      </template>

      <template #footer="{ collapsed }">
        <div class="w-full space-y-2">
          <div v-if="!collapsed" class="flex items-center gap-2 rounded-lg border border-default p-2">
            <div class="flex size-8 shrink-0 items-center justify-center rounded-full bg-primary/10 text-xs font-semibold text-primary">
              {{ initials }}
            </div>
            <div class="min-w-0">
              <div class="truncate text-sm font-medium text-default">{{ displayName }}</div>
              <div class="truncate text-xs text-muted">@{{ session?.user.githubLogin }}</div>
            </div>
          </div>
          <UButton
            icon="i-lucide-log-out"
            :label="collapsed ? undefined : '退出登录'"
            color="neutral"
            variant="ghost"
            block
            @click="handleLogout"
          />
        </div>
      </template>
    </UDashboardSidebar>
    <slot />
  </UDashboardGroup>
</template>

<script setup lang="ts">
import type { NavigationMenuItem } from '@nuxt/ui'

const { session, logout } = useAuthSession()

const displayName = computed(
  () => session.value?.user.displayName || session.value?.user.githubLogin || '未登录'
)

const initials = computed(() => {
  const source = displayName.value.trim()
  return source ? source.slice(0, 2).toUpperCase() : 'PT'
})

const navigation = computed<NavigationMenuItem[][]>(() => {
  const main: NavigationMenuItem[] = [
    { label: '项目', icon: 'i-lucide-folder-kanban', to: '/projects' },
    { label: '公告', icon: 'i-lucide-megaphone', to: '/announcements' }
  ]
  if (session.value?.platform.admin) {
    main.push({ label: '平台管理', icon: 'i-lucide-shield-check', to: '/admin' })
  }
  return [main]
})

async function handleLogout() {
  await logout()
}
</script>
