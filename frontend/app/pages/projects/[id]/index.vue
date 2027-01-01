<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar :title="project?.name || '项目'">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #right>
          <UButton
            icon="i-lucide-refresh-cw"
            label="刷新"
            color="neutral"
            variant="ghost"
            :loading="pending"
            @click="reload()"
          />
          <UButton
            v-if="project?.capabilities.canManage"
            icon="i-lucide-settings"
            label="项目设置"
            color="neutral"
            variant="subtle"
            :to="`/projects/${projectId}/settings`"
          />
        </template>
      </UDashboardNavbar>
    </template>

    <template #body>
      <div v-if="loadError" class="space-y-4">
        <UAlert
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
        <UButton to="/projects" icon="i-lucide-arrow-left" label="返回项目列表" color="neutral" variant="ghost" />
      </div>

      <div v-else-if="project" class="space-y-6">
        <UCard>
          <div class="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
            <div class="min-w-0 space-y-3">
              <div class="flex flex-wrap items-center gap-2">
                <UBadge :color="project.visibility === 'restricted' ? 'warning' : 'info'" variant="subtle">
                  {{ visibilityLabel(project.visibility) }}
                </UBadge>
                <UBadge color="neutral" variant="subtle">{{ finalizeModeLabel(project.finalizeMode) }}</UBadge>
                <UBadge v-if="project.capabilities.canManage" color="primary" variant="subtle">可管理</UBadge>
                <UBadge v-else-if="project.capabilities.canReview" color="info" variant="subtle">可评审</UBadge>
              </div>
              <p class="pt-prose max-w-3xl text-sm text-muted">
                {{ project.description || '暂无项目描述' }}
              </p>
              <div class="flex flex-wrap items-center gap-2 text-sm">
                <span class="text-muted">源语言</span>
                <UBadge color="neutral" variant="outline">{{ project.sourceLocale }}</UBadge>
                <template v-if="project.referenceLocale">
                  <span class="ml-1 text-muted">参考语言</span>
                  <UBadge color="neutral" variant="outline">{{ project.referenceLocale }}</UBadge>
                </template>
                <span class="ml-1 text-muted">目标语言</span>
                <UBadge
                  v-for="locale in project.targetLocales"
                  :key="locale"
                  color="primary"
                  variant="subtle"
                >
                  {{ locale }}
                </UBadge>
              </div>
              <div v-if="project.finalizeMode === 'vote'" class="text-xs text-muted">
                投票定稿门槛：最高票至少 {{ project.voteMinVotes }} 票，至少 {{ project.voteMinParticipants }} 人参与，投票时长 {{ project.voteDurationHours }} 小时；平票或未达门槛转人工。
              </div>
            </div>

            <div class="flex flex-wrap gap-2">
              <UButton
                :to="`/projects/${projectId}/glossary`"
                icon="i-lucide-book-marked"
                label="术语表"
                color="neutral"
                variant="subtle"
              />
              <UButton
                :to="`/projects/${projectId}/announcements`"
                icon="i-lucide-megaphone"
                label="公告"
                color="neutral"
                variant="subtle"
              />
            </div>
          </div>
        </UCard>

        <section class="space-y-3">
          <div class="flex items-center justify-between gap-2">
            <div>
              <h2 class="text-base font-semibold text-default">部件</h2>
              <p class="text-sm text-muted">每个部件绑定一个 Git 仓库和分支，在部件内配置 ResourceDictionary 文件映射。</p>
            </div>
            <UButton
              v-if="project.capabilities.canManage"
              icon="i-lucide-plus"
              label="添加部件"
              @click="openComponentCreate"
            />
          </div>

          <UCard v-if="components.length === 0">
            <div class="flex flex-col items-center gap-3 py-8 text-center">
              <UIcon name="i-lucide-package-open" class="size-9 text-muted" />
              <div class="text-sm font-medium text-default">还没有部件</div>
              <p class="max-w-md text-sm text-muted">
                添加一个部件并绑定 Git 仓库后，配置资源组与文件映射即可首次同步源文。
              </p>
              <UButton
                v-if="project.capabilities.canManage"
                icon="i-lucide-plus"
                label="添加第一个部件"
                @click="openComponentCreate"
              />
            </div>
          </UCard>

          <div v-else class="grid gap-4 lg:grid-cols-2">
            <UCard v-for="component in components" :key="component.id">
              <div class="space-y-3">
                <div class="flex items-start justify-between gap-3">
                  <div class="min-w-0">
                    <NuxtLink
                      :to="`/projects/${projectId}/components/${component.id}`"
                      class="text-base font-semibold text-default no-underline hover:text-primary"
                    >
                      {{ component.name }}
                    </NuxtLink>
                    <div class="mt-1 flex flex-wrap gap-1.5">
                      <UBadge color="neutral" variant="subtle" size="sm">{{ component.gitScheme.toUpperCase() }}</UBadge>
                      <UBadge :color="component.syncEnabled ? 'success' : 'warning'" variant="subtle" size="sm">
                        {{ component.syncEnabled ? '同步已启用' : '同步已暂停' }}
                      </UBadge>
                      <UBadge :color="component.credential ? 'neutral' : 'warning'" variant="subtle" size="sm">
                        {{ component.credential ? (component.credential.type === 'sshKey' ? 'SSH 密钥' : 'HTTPS 凭据') : '未配置凭据' }}
                      </UBadge>
                    </div>
                  </div>
                </div>
                <div class="space-y-1 text-xs text-muted">
                  <div class="pt-code break-all">{{ component.remoteUrl }}</div>
                  <div>分支：<span class="font-mono text-default">{{ component.branch }}</span></div>
                </div>
                <div class="flex flex-wrap gap-2">
                  <UButton
                    :to="`/projects/${projectId}/components/${component.id}`"
                    label="部件详情"
                    size="sm"
                    color="neutral"
                    variant="subtle"
                  />
                  <UButton
                    v-if="project.targetLocales.length > 0"
                    :to="`/projects/${projectId}/components/${component.id}/translate`"
                    label="进入翻译"
                    icon="i-lucide-languages"
                    size="sm"
                  />
                </div>
              </div>
            </UCard>
          </div>
        </section>

        <section class="space-y-3">
          <div class="flex items-center justify-between gap-2">
            <div>
              <h2 class="text-base font-semibold text-default">项目与部件公告</h2>
              <p class="text-sm text-muted">公告正文按纯文本展示，只对有权访问该项目的用户可见。</p>
            </div>
            <UButton
              v-if="project.capabilities.canManage"
              icon="i-lucide-plus"
              label="发布公告"
              color="neutral"
              variant="subtle"
              @click="openAnnouncementCreate"
            />
          </div>

          <UCard v-if="announcements.length === 0">
            <div class="py-6 text-center text-sm text-muted">暂无项目或部件公告。</div>
          </UCard>
          <UCard v-for="announcement in announcements" :key="announcement.id">
            <div class="space-y-2">
              <div class="flex flex-wrap items-start justify-between gap-2">
                <div class="flex flex-wrap items-center gap-2">
                  <UBadge v-if="announcement.pinned" color="warning" variant="subtle" size="sm">置顶</UBadge>
                  <UBadge color="neutral" variant="subtle" size="sm">{{ scopeLabel(announcement.scope) }}</UBadge>
                  <UBadge v-if="announcement.componentName" color="neutral" variant="outline" size="sm">
                    {{ announcement.componentName }}
                  </UBadge>
                </div>
                <div v-if="announcement.canManage" class="flex gap-1">
                  <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="xs"
                    aria-label="编辑公告"
                    @click="openAnnouncementEdit(announcement)"
                  />
                  <UButton
                    icon="i-lucide-archive"
                    color="error"
                    variant="ghost"
                    size="xs"
                    aria-label="归档公告"
                    @click="archiveAnnouncement(announcement)"
                  />
                </div>
              </div>
              <h3 class="text-sm font-semibold text-default">{{ announcement.title }}</h3>
              <p class="pt-prose text-sm text-muted">{{ announcement.body }}</p>
              <div class="text-xs text-muted">
                发布于 {{ formatDate(announcement.publishedAt) }}
                <span v-if="announcement.expiresAt"> · 过期于 {{ formatDate(announcement.expiresAt) }}</span>
              </div>
            </div>
          </UCard>
        </section>
      </div>
    </template>
  </UDashboardPanel>

  <UModal v-model:open="componentModalOpen" title="添加部件" description="一个部件对应一个远程 Git 仓库和一个目标分支。">
    <template #body>
      <div class="space-y-4">
        <UAlert v-if="componentFormError" color="error" variant="subtle" icon="i-lucide-circle-alert" :description="componentFormError" />
        <UFormField label="部件名称" required>
          <UInput v-model="componentForm.name" placeholder="例如 App 主程序" maxlength="120" class="w-full" />
        </UFormField>
        <UFormField label="远程 Git 地址" required hint="https:// 或 ssh:// / git@host:path">
          <UInput v-model="componentForm.remoteUrl" placeholder="https://github.com/owner/repo.git" class="w-full" />
        </UFormField>
        <UFormField label="分支" required>
          <UInput v-model="componentForm.branch" placeholder="main" maxlength="255" class="w-full" />
        </UFormField>
        <UCheckbox v-model="componentForm.syncEnabled" label="启用同步" />
      </div>
    </template>
    <template #footer>
      <div class="flex w-full justify-end gap-2">
        <UButton label="取消" color="neutral" variant="ghost" :disabled="componentSaving" @click="componentModalOpen = false" />
        <UButton label="创建部件" :loading="componentSaving" @click="submitComponentCreate" />
      </div>
    </template>
  </UModal>

  <AnnouncementFormModal
    v-model:open="annModalOpen"
    :announcement="editingAnnouncement"
    scope="project"
    :project-id="projectId"
    @saved="reload()"
  />
</template>

<script setup lang="ts">
import type {
  AnnouncementsResponse,
  Announcement,
  ComponentInfo,
  ComponentsResponse,
  Project
} from '~/types/api'
import { errorMessage } from '~/utils/api-error'
import { finalizeModeLabel, scopeLabel, visibilityLabel } from '~/utils/conditions'

definePageMeta({ layout: 'dashboard' })

const route = useRoute()
const api = useApi()
const toast = useToast()
const projectId = computed(() => String(route.params.id))

const {
  data,
  pending,
  error,
  refresh: reload
} = await useAsyncData(
  () => `project-overview-${projectId.value}`,
  async () => {
    const [project, componentsRes, announcementsRes] = await Promise.all([
      api.get<Project>(`/api/v1/projects/${projectId.value}`),
      api.get<ComponentsResponse>(`/api/v1/projects/${projectId.value}/components`),
      api.get<AnnouncementsResponse>(`/api/v1/projects/${projectId.value}/announcements`)
    ])
    return {
      project,
      components: componentsRes.components,
      announcements: announcementsRes.announcements
    }
  },
  { watch: [projectId] }
)

const project = computed(() => data.value?.project ?? null)
const components = computed<ComponentInfo[]>(() => data.value?.components ?? [])
const announcements = computed<Announcement[]>(() => data.value?.announcements ?? [])
const loadError = computed(() => (error.value ? errorMessage(error.value) : ''))

const componentModalOpen = ref(false)
const componentSaving = ref(false)
const componentFormError = ref('')
const componentForm = reactive({
  name: '',
  remoteUrl: '',
  branch: 'main',
  syncEnabled: true
})

function openComponentCreate() {
  componentFormError.value = ''
  componentForm.name = ''
  componentForm.remoteUrl = ''
  componentForm.branch = 'main'
  componentForm.syncEnabled = true
  componentModalOpen.value = true
}

async function submitComponentCreate() {
  componentFormError.value = ''
  if (!componentForm.name.trim() || !componentForm.remoteUrl.trim() || !componentForm.branch.trim()) {
    componentFormError.value = '请填写部件名称、远程 Git 地址和分支。'
    return
  }
  componentSaving.value = true
  try {
    const component = await api.post<ComponentInfo>(`/api/v1/projects/${projectId.value}/components`, {
      name: componentForm.name,
      remoteUrl: componentForm.remoteUrl,
      branch: componentForm.branch,
      syncEnabled: componentForm.syncEnabled
    })
    componentModalOpen.value = false
    toast.add({ title: '部件已创建', color: 'success', icon: 'i-lucide-check' })
    await navigateTo(`/projects/${projectId.value}/components/${component.id}`)
  } catch (err) {
    componentFormError.value = errorMessage(err)
  } finally {
    componentSaving.value = false
  }
}

const annModalOpen = ref(false)
const editingAnnouncement = ref<Announcement | null>(null)

function openAnnouncementCreate() {
  editingAnnouncement.value = null
  annModalOpen.value = true
}

function openAnnouncementEdit(announcement: Announcement) {
  editingAnnouncement.value = announcement
  annModalOpen.value = true
}

async function archiveAnnouncement(announcement: Announcement) {
  if (typeof window !== 'undefined' && !window.confirm(`确认归档公告“${announcement.title}”？`)) return
  try {
    await api.del(`/api/v1/announcements/${announcement.id}`, {})
    toast.add({ title: '公告已归档', color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    toast.add({ title: '归档失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
  }
}
</script>
