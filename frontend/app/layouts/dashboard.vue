<template>
  <UDashboardGroup storage="local">
    <UDashboardSidebar collapsible :default-open="true">
      <template #header="{ collapsed }">
        <NuxtLink to="/projects" class="flex min-w-0 items-center gap-2 text-default no-underline">
          <UIcon name="i-lucide-languages" class="size-6 shrink-0 text-primary" />
          <div v-if="!collapsed" class="min-w-0">
            <div class="truncate text-sm font-semibold">{{ t('app.title') }}</div>
            <div class="truncate text-xs text-muted">{{ t('app.subtitle') }}</div>
          </div>
        </NuxtLink>
      </template>

      <template #default="{ collapsed }">
        <UNavigationMenu :items="navigation" orientation="vertical" :collapsed="collapsed" />
      </template>

      <template #footer="{ collapsed }">
        <div class="w-full space-y-2">
          <LocaleSwitcher :icon-only="collapsed" block />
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
            :label="collapsed ? undefined : t('nav.logout')"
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
import { useI18n } from '~/i18n'

const { session, logout } = useAuthSession()
const { t } = useI18n()

const displayName = computed(
  () => session.value?.user.displayName || session.value?.user.githubLogin || t('nav.notLoggedIn')
)

const initials = computed(() => {
  const source = displayName.value.trim()
  return source ? source.slice(0, 2).toUpperCase() : 'PT'
})

const navigation = computed<NavigationMenuItem[][]>(() => {
  const main: NavigationMenuItem[] = [
    { label: t('nav.projects'), icon: 'i-lucide-folder-kanban', to: '/projects' },
    { label: t('nav.announcements'), icon: 'i-lucide-megaphone', to: '/announcements' }
  ]
  if (session.value?.platform.admin) {
    main.push({ label: t('nav.admin'), icon: 'i-lucide-shield-check', to: '/admin' })
  }
  return [main]
})

async function handleLogout() {
  await logout()
}
</script>
