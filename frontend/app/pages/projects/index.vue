<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar title="项目">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #right>
          <UButton
            v-if="session?.platform.admin"
            icon="i-lucide-plus"
            label="新建项目"
            @click="openCreate"
          />
        </template>
      </UDashboardNavbar>
    </template>

    <template #body>
      <div class="space-y-4">
        <UAlert
          v-if="loadError"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          title="无法加载项目"
          :description="loadError"
        >
          <template #actions>
            <UButton label="重试" color="error" variant="subtle" @click="reload()" />
          </template>
        </UAlert>

        <div v-if="pending" class="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          <UCard v-for="n in 3" :key="n">
            <USkeleton class="h-5 w-40" />
            <USkeleton class="mt-3 h-4 w-full" />
            <USkeleton class="mt-2 h-4 w-2/3" />
          </UCard>
        </div>

        <UCard v-else-if="projects.length === 0">
          <div class="flex flex-col items-center gap-3 py-10 text-center">
            <UIcon name="i-lucide-folder-open" class="size-10 text-muted" />
            <div class="text-base font-medium text-default">还没有可访问的项目</div>
            <p class="max-w-md text-sm text-muted">
              平台管理员可以创建项目并添加部件；普通用户可以在项目中提交建议和投票。
            </p>
            <UButton
              v-if="session?.platform.admin"
              icon="i-lucide-plus"
              label="创建第一个项目"
              @click="openCreate"
            />
          </div>
        </UCard>

        <div v-else class="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          <UCard v-for="project in projects" :key="project.id" class="flex flex-col">
            <div class="space-y-3">
              <div class="flex items-start justify-between gap-3">
                <div class="min-w-0">
                  <NuxtLink
                    :to="`/projects/${project.id}`"
                    class="block truncate text-base font-semibold text-default no-underline hover:text-primary"
                  >
                    {{ project.name }}
                  </NuxtLink>
                  <div class="mt-1 flex flex-wrap gap-1.5">
                    <UBadge :color="project.visibility === 'restricted' ? 'warning' : 'info'" variant="subtle" size="sm">
                      {{ visibilityLabel(project.visibility) }}
                    </UBadge>
                    <UBadge color="neutral" variant="subtle" size="sm">
                      {{ finalizeModeLabel(project.finalizeMode) }}
                    </UBadge>
                  </div>
                </div>
                <UButton
                  :to="`/projects/${project.id}`"
                  icon="i-lucide-arrow-up-right"
                  color="neutral"
                  variant="ghost"
                  aria-label="打开项目"
                />
              </div>

              <p class="pt-prose line-clamp-2 min-h-10 text-sm text-muted">
                {{ project.description || '暂无项目描述' }}
              </p>

              <div class="space-y-2 text-xs">
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class="text-muted">源语言</span>
                  <UBadge color="neutral" variant="outline" size="sm">{{ project.sourceLocale }}</UBadge>
                  <span v-if="project.referenceLocale" class="ml-1 text-muted">参考</span>
                  <UBadge v-if="project.referenceLocale" color="neutral" variant="outline" size="sm">
                    {{ project.referenceLocale }}
                  </UBadge>
                </div>
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class="text-muted">目标语言</span>
                  <UBadge
                    v-for="locale in project.targetLocales"
                    :key="locale"
                    color="primary"
                    variant="subtle"
                    size="sm"
                  >
                    {{ locale }}
                  </UBadge>
                </div>
              </div>
            </div>

            <template #footer>
              <div class="flex items-center justify-between gap-2">
                <div class="flex flex-wrap gap-1">
                  <UBadge v-if="project.capabilities.canManage" color="primary" variant="subtle" size="sm">可管理</UBadge>
                  <UBadge v-else-if="project.capabilities.canReview" color="info" variant="subtle" size="sm">可评审</UBadge>
                </div>
                <UButton
                  :to="`/projects/${project.id}`"
                  label="进入项目"
                  trailing-icon="i-lucide-arrow-right"
                  size="sm"
                />
              </div>
            </template>
          </UCard>
        </div>
      </div>
    </template>
  </UDashboardPanel>

  <UModal v-model:open="createOpen" title="新建项目" description="项目绑定统一术语表、语言与定稿策略，部件各自绑定一个 Git 仓库。">
    <template #body>
      <div class="space-y-4">
        <UAlert
          v-if="formError"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :description="formError"
        />
        <UFormField label="项目名称" required>
          <UInput v-model="form.name" placeholder="例如 PlainTool" maxlength="120" class="w-full" />
        </UFormField>
        <UFormField label="描述">
          <UTextarea v-model="form.description" :rows="3" placeholder="项目用途、仓库范围等" maxlength="4000" class="w-full" />
        </UFormField>
        <div class="grid gap-4 sm:grid-cols-2">
          <UFormField label="可见性">
            <USelect v-model="form.visibility" :items="visibilityOptions" value-key="value" class="w-full" />
          </UFormField>
          <UFormField label="定稿方式">
            <USelect v-model="form.finalizeMode" :items="finalizeOptions" value-key="value" class="w-full" />
          </UFormField>
        </div>
        <div class="grid gap-4 sm:grid-cols-2">
          <UFormField label="源语言" required hint="BCP 47，例如 en-US">
            <UInput v-model="form.sourceLocale" placeholder="en-US" class="w-full" />
          </UFormField>
          <UFormField label="参考语言" hint="可选，必须不同于源语言">
            <UInput v-model="form.referenceLocale" placeholder="zh-CN" class="w-full" />
          </UFormField>
        </div>
        <UFormField label="目标语言" required hint="用逗号分隔，例如 zh-CN, ja-JP">
          <UInput v-model="form.targetLocalesInput" placeholder="zh-CN, ja-JP" class="w-full" />
        </UFormField>
        <div v-if="form.finalizeMode === 'vote'" class="grid gap-4 sm:grid-cols-3">
          <UFormField label="最低票数">
            <UInput v-model.number="form.voteMinVotes" type="number" min="1" max="1000" class="w-full" />
          </UFormField>
          <UFormField label="最低参与人数">
            <UInput v-model.number="form.voteMinParticipants" type="number" min="1" max="10000" class="w-full" />
          </UFormField>
          <UFormField label="投票时长（小时）">
            <UInput v-model.number="form.voteDurationHours" type="number" min="1" max="2160" class="w-full" />
          </UFormField>
        </div>
        <UFormField label="定时同步间隔（分钟）">
          <UInput v-model.number="form.syncIntervalMinutes" type="number" min="1" max="10080" class="w-full" />
        </UFormField>
      </div>
    </template>
    <template #footer>
      <div class="flex w-full justify-end gap-2">
        <UButton label="取消" color="neutral" variant="ghost" :disabled="saving" @click="createOpen = false" />
        <UButton label="创建项目" :loading="saving" @click="submitCreate" />
      </div>
    </template>
  </UModal>
</template>

<script setup lang="ts">
import type { Project, ProjectsResponse } from '~/types/api'
import { errorMessage } from '~/utils/api-error'
import { finalizeModeLabel, visibilityLabel } from '~/utils/conditions'

definePageMeta({ layout: 'dashboard' })

const api = useApi()
const session = useAuthSession().session
const toast = useToast()

const {
  data: projectsData,
  pending,
  error,
  refresh: reload
} = await useAsyncData('projects-list', () => api.get<ProjectsResponse>('/api/v1/projects'))

const projects = computed<Project[]>(() => projectsData.value?.projects ?? [])
const loadError = computed(() => (error.value ? errorMessage(error.value) : ''))

const visibilityOptions = [
  { label: '所有登录用户可见', value: 'authenticated' },
  { label: '受限项目（规则或授权）', value: 'restricted' }
]
const finalizeOptions = [
  { label: '人工评审定稿', value: 'manual' },
  { label: '按票数自动定稿', value: 'vote' }
]

const createOpen = ref(false)
const saving = ref(false)
const formError = ref('')
const form = reactive({
  name: '',
  description: '',
  visibility: 'authenticated',
  sourceLocale: 'en-US',
  referenceLocale: 'zh-CN',
  targetLocalesInput: 'zh-CN, ja-JP',
  finalizeMode: 'manual',
  voteMinVotes: 2,
  voteMinParticipants: 2,
  voteDurationHours: 168,
  syncIntervalMinutes: 15
})

function openCreate() {
  formError.value = ''
  createOpen.value = true
}

async function submitCreate() {
  formError.value = ''
  if (!form.name.trim()) {
    formError.value = '请输入项目名称。'
    return
  }
  const targetLocales = parseLocaleList(form.targetLocalesInput)
  if (targetLocales.length === 0) {
    formError.value = '请至少填写一个目标语言。'
    return
  }
  saving.value = true
  try {
    const payload = {
      name: form.name,
      description: form.description,
      visibility: form.visibility,
      sourceLocale: form.sourceLocale,
      referenceLocale: form.referenceLocale.trim() || undefined,
      targetLocales,
      finalizeMode: form.finalizeMode,
      voteMinVotes: Number(form.voteMinVotes),
      voteMinParticipants: Number(form.voteMinParticipants),
      voteDurationHours: Number(form.voteDurationHours),
      syncIntervalMinutes: Number(form.syncIntervalMinutes)
    }
    const project = await api.post<Project>('/api/v1/projects', payload)
    createOpen.value = false
    toast.add({ title: '项目已创建', color: 'success', icon: 'i-lucide-check' })
    await reload()
    await navigateTo(`/projects/${project.id}`)
  } catch (err) {
    formError.value = errorMessage(err)
  } finally {
    saving.value = false
  }
}
</script>
