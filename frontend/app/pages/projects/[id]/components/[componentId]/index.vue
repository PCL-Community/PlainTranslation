<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar :title="component?.name || '部件详情'">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #right>
          <UButton
            :to="`/projects/${projectId}`"
            icon="i-lucide-arrow-left"
            label="返回项目"
            color="neutral"
            variant="ghost"
          />
          <UButton
            v-if="component && project && project.targetLocales.length > 0"
            :to="`/projects/${projectId}/components/${componentId}/translate`"
            icon="i-lucide-languages"
            label="进入翻译"
          />
        </template>
      </UDashboardNavbar>
    </template>

    <template #body>
      <div class="space-y-6">
        <UAlert
          v-if="loadError"
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          title="无法加载部件"
          :description="loadError"
        >
          <template #actions>
            <UButton label="重试" color="error" variant="subtle" @click="reload()" />
          </template>
        </UAlert>

        <template v-if="component && project">
          <UCard>
            <div class="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
              <div class="min-w-0 space-y-2">
                <div class="flex flex-wrap items-center gap-2">
                  <UBadge color="neutral" variant="subtle">{{ component.gitScheme.toUpperCase() }}</UBadge>
                  <UBadge :color="component.syncEnabled ? 'success' : 'warning'" variant="subtle">
                    {{ component.syncEnabled ? '同步已启用' : '同步已暂停' }}
                  </UBadge>
                  <UBadge :color="component.credential ? 'neutral' : 'warning'" variant="subtle">
                    {{ component.credential ? (component.credential.type === 'sshKey' ? 'SSH 密钥' : 'HTTPS 凭据') : '未配置凭据' }}
                  </UBadge>
                  <UBadge v-if="component.resyncRequested" color="info" variant="subtle">已排队后续同步</UBadge>
                </div>
                <div class="pt-code text-sm text-default">{{ component.remoteUrl }}</div>
                <div class="text-sm text-muted">
                  分支：<span class="font-mono text-default">{{ component.branch }}</span>
                </div>
                <div class="text-xs text-muted">最近更新：{{ formatDate(component.updatedAt) }}</div>
              </div>
              <div v-if="component.capabilities.canManage" class="flex flex-wrap gap-2">
                <UButton
                  icon="i-lucide-play"
                  label="立即同步"
                  :loading="syncing"
                  :disabled="!component.syncEnabled"
                  @click="triggerSync"
                />
                <UButton
                  :icon="component.syncEnabled ? 'i-lucide-pause' : 'i-lucide-play-circle'"
                  :label="component.syncEnabled ? '暂停同步' : '恢复同步'"
                  color="neutral"
                  variant="subtle"
                  @click="toggleSync"
                />
              </div>
            </div>
          </UCard>

          <UCard v-if="component.capabilities.canManage">
            <template #header>
              <div>
                <h2 class="text-base font-semibold text-default">仓库凭据</h2>
                <p class="text-sm text-muted">
                  凭据会在服务端加密保存，保存后不会再次返回明文。导入公开仓库可先不配置凭据；写回译文需要对应方案的写权限凭据。
                </p>
              </div>
            </template>
            <div class="space-y-4">
              <UAlert v-if="credentialError" color="error" variant="subtle" icon="i-lucide-circle-alert" :description="credentialError" />
              <div v-if="component.credential" class="rounded-lg border border-default p-3 space-y-2">
                <div class="flex flex-wrap items-center gap-2 text-sm">
                  <UBadge color="primary" variant="subtle">{{ component.credential.type === 'sshKey' ? 'SSH 密钥' : 'HTTPS 凭据' }}</UBadge>
                  <span v-if="component.credential.username" class="text-muted">用户名：<span class="font-mono text-default">{{ component.credential.username }}</span></span>
                  <span class="text-muted">更新于 {{ formatDate(component.credential.updatedAt) }}</span>
                  <span v-if="component.credential.lastUsedAt" class="text-muted">最近使用 {{ formatDate(component.credential.lastUsedAt) }}</span>
                </div>
                <template v-if="component.credential.type === 'sshKey'">
                  <div class="text-xs text-muted">指纹：<span class="font-mono">{{ component.credential.sshFingerprint }}</span></div>
                  <pre class="pt-code max-h-32 overflow-auto rounded-md bg-elevated p-2 text-xs text-default">{{ component.credential.sshPublicKey }}</pre>
                  <UButton
                    icon="i-lucide-copy"
                    label="复制 SSH 公钥"
                    color="neutral"
                    variant="subtle"
                    size="xs"
                    @click="copyText(component.credential.sshPublicKey || '', 'SSH 公钥已复制')"
                  />
                  <p class="text-xs text-muted">
                    请把此公钥添加为仓库的写权限 Deploy Key（不要勾选写权限以外的权限），并在平台管理中固定该 SSH 主机的 known_hosts 主机密钥。
                  </p>
                </template>
              </div>

              <template v-if="component.gitScheme === 'https'">
                <div class="grid gap-3 md:grid-cols-[220px_1fr_auto] md:items-end">
                  <UFormField label="用户名">
                    <UInput v-model="httpsForm.username" placeholder="x-access-token" class="w-full" />
                  </UFormField>
                  <UFormField label="令牌 / 密码" hint="不会显示或存储明文">
                    <UInput v-model="httpsForm.token" type="password" placeholder="GitHub Fine-grained PAT 或 Git 密码" class="w-full" />
                  </UFormField>
                  <UButton
                    label="保存 HTTPS 凭据"
                    :loading="savingCredential"
                    @click="saveHttpsCredential"
                  />
                </div>
              </template>
              <template v-else>
                <div class="flex flex-wrap items-center gap-2">
                  <UButton
                    icon="i-lucide-key-round"
                    label="重新生成 Ed25519 SSH 密钥"
                    :loading="savingCredential"
                    @click="generateSshKey"
                  />
                  <span class="text-xs text-muted">重新生成后需要把新公钥添加到仓库并移除旧公钥。</span>
                </div>
              </template>
            </div>
          </UCard>

          <section class="space-y-3">
            <div class="flex items-center justify-between gap-2">
              <div>
                <h2 class="text-base font-semibold text-default">资源组与文件映射</h2>
                <p class="text-sm text-muted">每个资源组显式映射源语言、参考语言和各目标语言到仓库相对路径，不依赖命名猜测。</p>
              </div>
              <UButton
                v-if="component.capabilities.canManage"
                icon="i-lucide-plus"
                label="添加资源组"
                @click="openGroupCreate"
              />
            </div>
            <UCard v-if="resourceGroups.length === 0">
              <div class="py-6 text-center text-sm text-muted">
                还没有资源组。至少需要为资源组映射源语言文件路径；缺失的目标语言文件会在首次导出时由源文件生成。
              </div>
            </UCard>
            <div v-else class="grid gap-4 lg:grid-cols-2">
              <UCard v-for="group in resourceGroups" :key="group.id">
                <div class="space-y-2">
                  <div class="flex items-start justify-between gap-2">
                    <div class="font-semibold text-default">{{ group.name }}</div>
                    <UButton
                      v-if="component.capabilities.canManage"
                      icon="i-lucide-pencil"
                      color="neutral"
                      variant="ghost"
                      size="xs"
                      aria-label="编辑资源组"
                      @click="openGroupEdit(group)"
                    />
                  </div>
                  <div class="space-y-1">
                    <div v-for="file in group.files" :key="file.locale" class="flex flex-wrap items-center gap-1.5 text-xs">
                      <UBadge
                        :color="file.locale === project.sourceLocale ? 'primary' : (file.locale === project.referenceLocale ? 'info' : 'neutral')"
                        variant="subtle"
                        size="sm"
                      >
                        {{ file.locale }}
                      </UBadge>
                      <span class="pt-code text-muted">{{ file.repoPath }}</span>
                    </div>
                  </div>
                </div>
              </UCard>
            </div>
          </section>

          <section class="space-y-3">
            <h2 class="text-base font-semibold text-default">同步记录</h2>
            <UCard v-if="syncRuns.length === 0">
              <div class="py-6 text-center text-sm text-muted">还没有同步记录。点击“立即同步”或等待定时同步。</div>
            </UCard>
            <UCard v-else>
              <div class="divide-y divide-default">
                <div v-for="run in syncRuns" :key="run.id" class="space-y-2 py-3 first:pt-0 last:pb-0">
                  <div class="flex flex-wrap items-center gap-2">
                    <UBadge :color="syncStatusColor(run.status)" variant="subtle">{{ syncStatusLabel(run.status) }}</UBadge>
                    <UBadge color="neutral" variant="outline" size="sm">{{ triggerLabel(run.trigger) }}</UBadge>
                    <span class="text-xs text-muted">{{ formatDate(run.createdAt) }}</span>
                    <span v-if="run.phase" class="text-xs text-muted">阶段：{{ run.phase }}</span>
                  </div>
                  <div class="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted">
                    <span>扫描文件 {{ run.filesScanned }}</span>
                    <span>更新单元 {{ run.unitsUpdated }}</span>
                    <span>推送定稿 {{ run.finalsPushed }}</span>
                    <span v-if="run.pushedCommitSha">提交：<span class="font-mono text-default">{{ shortSha(run.pushedCommitSha) }}</span></span>
                  </div>
                  <p v-if="run.message" class="pt-prose text-sm text-muted">{{ run.message }}</p>
                  <p v-if="run.errorCode" class="text-xs text-muted">错误码：<span class="font-mono">{{ run.errorCode }}</span></p>
                </div>
              </div>
            </UCard>
          </section>

          <section class="space-y-3">
            <div>
              <h2 class="text-base font-semibold text-default">同步冲突</h2>
              <p class="text-sm text-muted">仓库中同一节点在平台定稿后被外部修改时，不会自动覆盖，需要评审者决定接受仓库版本或重新应用平台版本。</p>
            </div>
            <UCard v-if="conflicts.length === 0">
              <div class="py-6 text-center text-sm text-muted">当前没有未解决的冲突。</div>
            </UCard>
            <UCard v-for="conflict in conflicts" :key="conflict.id">
              <div class="space-y-3">
                <div class="flex flex-wrap items-center gap-2">
                  <UBadge color="error" variant="subtle">{{ unitStatusLabel('conflict') }}</UBadge>
                  <span class="font-mono text-sm font-medium text-default">{{ conflict.key }}</span>
                  <UBadge color="info" variant="outline" size="sm">{{ conflict.locale }}</UBadge>
                  <span class="text-xs text-muted">检测于 {{ formatDate(conflict.createdAt) }}</span>
                </div>
                <div class="grid gap-3 md:grid-cols-2">
                  <div class="rounded-lg border border-default p-3">
                    <div class="mb-1 text-xs font-medium text-muted">平台待推送译文</div>
                    <div class="pt-code text-sm text-default">{{ conflict.platformText }}</div>
                  </div>
                  <div class="rounded-lg border border-default p-3">
                    <div class="mb-1 text-xs font-medium text-muted">仓库当前内容</div>
                    <div class="pt-code text-sm text-default">{{ conflict.observedText ?? '（文件或节点已不存在）' }}</div>
                  </div>
                </div>
                <div class="flex flex-wrap items-center gap-2">
                  <UButton
                    v-if="component.capabilities.canReview"
                    label="接受仓库版本"
                    color="neutral"
                    variant="subtle"
                    size="sm"
                    @click="resolveConflict(conflict, 'acceptRepo')"
                  />
                  <UButton
                    v-if="component.capabilities.canReview"
                    label="重新应用平台版本"
                    color="warning"
                    variant="subtle"
                    size="sm"
                    @click="resolveConflict(conflict, 'reapplyFinal')"
                  />
                  <span v-if="conflict.commitSha" class="text-xs text-muted">远端提交 <span class="font-mono">{{ shortSha(conflict.commitSha) }}</span></span>
                </div>
              </div>
            </UCard>
          </section>

          <section class="space-y-3">
            <div class="flex items-center justify-between gap-2">
              <div>
                <h2 class="text-base font-semibold text-default">部件公告</h2>
                <p class="text-sm text-muted">只针对当前部件的公告，会显示在翻译工作台和项目公告页。</p>
              </div>
              <UButton
                v-if="component.capabilities.canManage"
                icon="i-lucide-plus"
                label="发布部件公告"
                color="neutral"
                variant="subtle"
                @click="openAnnouncementCreate"
              />
            </div>
            <UCard v-if="componentAnnouncements.length === 0">
              <div class="py-6 text-center text-sm text-muted">暂无部件公告。</div>
            </UCard>
            <UCard v-for="announcement in componentAnnouncements" :key="announcement.id">
              <div class="space-y-2">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div class="flex flex-wrap items-center gap-2">
                    <UBadge v-if="announcement.pinned" color="warning" variant="subtle" size="sm">置顶</UBadge>
                    <UBadge color="neutral" variant="subtle" size="sm">{{ scopeLabel(announcement.scope) }}</UBadge>
                    <h3 class="text-sm font-semibold text-default">{{ announcement.title }}</h3>
                  </div>
                  <div v-if="announcement.canManage" class="flex gap-1">
                    <UButton icon="i-lucide-pencil" color="neutral" variant="ghost" size="xs" aria-label="编辑公告" @click="openAnnouncementEdit(announcement)" />
                    <UButton icon="i-lucide-archive" color="error" variant="ghost" size="xs" aria-label="归档公告" @click="archiveAnnouncement(announcement)" />
                  </div>
                </div>
                <p class="pt-prose text-sm text-muted">{{ announcement.body }}</p>
                <div class="text-xs text-muted">发布于 {{ formatDate(announcement.publishedAt) }}</div>
              </div>
            </UCard>
          </section>
        </template>
      </div>
    </template>
  </UDashboardPanel>

  <UModal v-model:open="groupModalOpen" :title="editingGroup ? '编辑资源组' : '新增资源组'" description="显式映射一种语言到仓库内的一个 ResourceDictionary 文件路径。">
    <template #body>
      <div class="space-y-4">
        <UAlert v-if="groupError" color="error" variant="subtle" icon="i-lucide-circle-alert" :description="groupError" />
        <UFormField label="资源组名称" required>
          <UInput v-model="groupForm.name" placeholder="例如 Strings" maxlength="120" class="w-full" />
        </UFormField>
        <div class="space-y-3">
          <div class="flex items-center justify-between">
            <div class="text-sm font-medium text-default">语言与仓库文件路径</div>
            <UButton icon="i-lucide-plus" label="添加语言" color="neutral" variant="subtle" size="xs" @click="addFileRow" />
          </div>
          <div v-for="(row, index) in groupForm.files" :key="index" class="grid gap-2 rounded-lg border border-default p-3 md:grid-cols-[160px_1fr_auto] md:items-end">
            <UFormField label="语言">
              <USelect v-model="row.locale" :items="localeOptions" value-key="value" class="w-full" />
            </UFormField>
            <UFormField label="仓库相对路径" hint="不要以 / 开头，不要包含 ..">
              <UInput v-model="row.repoPath" placeholder="Resources/Strings.zh-CN.xaml" class="w-full" />
            </UFormField>
            <UButton icon="i-lucide-trash-2" color="error" variant="ghost" aria-label="删除语言映射" @click="removeFileRow(index)" />
          </div>
        </div>
      </div>
    </template>
    <template #footer>
      <div class="flex w-full justify-end gap-2">
        <UButton label="取消" color="neutral" variant="ghost" :disabled="savingGroup" @click="groupModalOpen = false" />
        <UButton :label="editingGroup ? '保存资源组' : '创建资源组'" :loading="savingGroup" @click="submitGroup" />
      </div>
    </template>
  </UModal>

  <AnnouncementFormModal
    v-model:open="annModalOpen"
    :announcement="editingAnnouncement"
    scope="component"
    :project-id="projectId"
    :component-id="componentId"
    @saved="reload()"
  />
</template>

<script setup lang="ts">
import type {
  AnnouncementsResponse,
  Announcement,
  ComponentsResponse,
  ConflictListItem,
  ConflictsResponse,
  Project,
  ResourceGroup,
  ResourceGroupsResponse,
  SyncRun,
  SyncRunsResponse,
  SyncTriggerResponse
} from '~/types/api'
import { errorMessage } from '~/utils/api-error'
import {
  formatDate,
  scopeLabel,
  shortSha,
  syncStatusColor,
  syncStatusLabel
} from '~/utils/conditions'

definePageMeta({ layout: 'dashboard' })

const route = useRoute()
const api = useApi()
const toast = useToast()
const projectId = computed(() => String(route.params.id))
const componentId = computed(() => String(route.params.componentId))

async function loadAll() {
  const [project, componentsRes, groupsRes, runsRes, conflictsRes, announcementsRes] = await Promise.all([
    api.get<Project>(`/api/v1/projects/${projectId.value}`),
    api.get<ComponentsResponse>(`/api/v1/projects/${projectId.value}/components`),
    api.get<ResourceGroupsResponse>(`/api/v1/components/${componentId.value}/resource-groups`),
    api.get<SyncRunsResponse>(`/api/v1/components/${componentId.value}/sync-runs`),
    api.get<ConflictsResponse>(`/api/v1/components/${componentId.value}/conflicts`),
    api.get<AnnouncementsResponse>(`/api/v1/projects/${projectId.value}/announcements`)
  ])
  const component = componentsRes.components.find((c) => c.id === componentId.value)
  if (!component) throw new Error('部件不存在或无权访问')
  return {
    project,
    component,
    resourceGroups: groupsRes.resourceGroups,
    syncRuns: runsRes.syncRuns,
    conflicts: conflictsRes.conflicts,
    announcements: announcementsRes.announcements.filter(
      (a) => a.scope === 'component' && a.componentId === componentId.value
    )
  }
}

const {
  data,
  error,
  refresh: reload
} = await useAsyncData(
  () => `component-detail-${componentId.value}`,
  loadAll,
  { watch: [componentId, projectId] }
)

const project = computed(() => data.value?.project ?? null)
const component = computed(() => data.value?.component ?? null)
const resourceGroups = computed<ResourceGroup[]>(() => data.value?.resourceGroups ?? [])
const syncRuns = computed<SyncRun[]>(() => data.value?.syncRuns ?? [])
const conflicts = computed<ConflictListItem[]>(() => data.value?.conflicts ?? [])
const componentAnnouncements = computed<Announcement[]>(() => data.value?.announcements ?? [])
const loadError = computed(() => (error.value ? errorMessage(error.value) : ''))

const localeOptions = computed(() => {
  const p = project.value
  if (!p) return []
  return p.locales.map((item) => ({
    label: `${item.locale}${item.locale === p.sourceLocale ? ' · 源语言' : ''}${item.locale === p.referenceLocale ? ' · 参考语言' : ''}${item.isTarget ? ' · 目标语言' : ''}`,
    value: item.locale
  }))
})

const syncing = ref(false)
const credentialError = ref('')
const savingCredential = ref(false)
const httpsForm = reactive({ username: 'x-access-token', token: '' })

async function triggerSync() {
  syncing.value = true
  try {
    const result = await api.post<SyncTriggerResponse>(`/api/v1/components/${componentId.value}/sync`, {})
    toast.add({
      title: result.coalesced ? '同步任务已合并排队' : '同步任务已排队',
      description: '同步器会在后台拉取并处理待推送定稿，稍后刷新查看结果。',
      color: 'success',
      icon: 'i-lucide-refresh-cw'
    })
    await reload()
  } catch (err) {
    toast.add({ title: '触发同步失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
  } finally {
    syncing.value = false
  }
}

async function toggleSync() {
  if (!component.value) return
  try {
    await api.patch(`/api/v1/components/${componentId.value}`, {
      syncEnabled: !component.value.syncEnabled
    })
    toast.add({ title: component.value.syncEnabled ? '同步已暂停' : '同步已恢复', color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    toast.add({ title: '更新同步开关失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
  }
}

async function saveHttpsCredential() {
  credentialError.value = ''
  if (!httpsForm.username.trim() || !httpsForm.token) {
    credentialError.value = '请填写用户名和令牌。'
    return
  }
  savingCredential.value = true
  try {
    await api.put(`/api/v1/components/${componentId.value}/credential`, {
      type: 'httpsToken',
      username: httpsForm.username.trim(),
      token: httpsForm.token
    })
    httpsForm.token = ''
    toast.add({ title: 'HTTPS 凭据已加密保存', color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    credentialError.value = errorMessage(err)
  } finally {
    savingCredential.value = false
  }
}

async function generateSshKey() {
  credentialError.value = ''
  savingCredential.value = true
  try {
    await api.put(`/api/v1/components/${componentId.value}/credential`, { type: 'sshKey' })
    toast.add({ title: 'SSH 密钥已生成', description: '请复制公钥并添加为仓库写权限 Deploy Key。', color: 'success', icon: 'i-lucide-key-round' })
    await reload()
  } catch (err) {
    credentialError.value = errorMessage(err)
  } finally {
    savingCredential.value = false
  }
}

async function copyText(text: string, title: string) {
  try {
    await navigator.clipboard.writeText(text)
    toast.add({ title, color: 'success', icon: 'i-lucide-copy' })
  } catch {
    toast.add({ title: '复制失败，请手动选择文本复制', color: 'warning', icon: 'i-lucide-triangle-alert' })
  }
}

type GroupFormFile = { locale: string; repoPath: string }
const groupModalOpen = ref(false)
const editingGroup = ref<ResourceGroup | null>(null)
const savingGroup = ref(false)
const groupError = ref('')
const groupForm = reactive<{ name: string; files: GroupFormFile[] }>({ name: '', files: [] })

function addFileRow() {
  const used = new Set(groupForm.files.map((f) => f.locale))
  const next = project.value?.locales.find((l) => !used.has(l.locale))?.locale || project.value?.sourceLocale || ''
  groupForm.files.push({ locale: next, repoPath: '' })
}

function removeFileRow(index: number) {
  groupForm.files.splice(index, 1)
}

function openGroupCreate() {
  editingGroup.value = null
  groupError.value = ''
  groupForm.name = ''
  groupForm.files = []
  addFileRow()
  groupModalOpen.value = true
}

function openGroupEdit(group: ResourceGroup) {
  editingGroup.value = group
  groupError.value = ''
  groupForm.name = group.name
  groupForm.files = group.files.map((f) => ({ locale: f.locale, repoPath: f.repoPath }))
  groupModalOpen.value = true
}

async function submitGroup() {
  groupError.value = ''
  if (!groupForm.name.trim() && !editingGroup.value) {
    groupError.value = '请输入资源组名称。'
    return
  }
  const files = groupForm.files
    .filter((f) => f.locale && f.repoPath.trim())
    .map((f) => ({ locale: f.locale, repoPath: f.repoPath.trim() }))
  if (files.length === 0) {
    groupError.value = '至少需要配置一条语言文件映射（必须包含源语言）。'
    return
  }
  savingGroup.value = true
  try {
    const payload: Record<string, unknown> = { files }
    if (groupForm.name.trim()) payload.name = groupForm.name.trim()
    if (editingGroup.value) {
      await api.patch(`/api/v1/resource-groups/${editingGroup.value.id}`, payload)
    } else {
      await api.post(`/api/v1/components/${componentId.value}/resource-groups`, payload)
    }
    groupModalOpen.value = false
    toast.add({ title: editingGroup.value ? '资源组已更新' : '资源组已创建', color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    groupError.value = errorMessage(err)
  } finally {
    savingGroup.value = false
  }
}

async function resolveConflict(conflict: ConflictListItem, resolution: 'acceptRepo' | 'reapplyFinal') {
  const label = resolution === 'acceptRepo' ? '接受仓库版本（撤销平台待推送定稿）' : '重新应用平台版本（基于当前仓库内容重新提交定稿）'
  if (typeof window !== 'undefined' && !window.confirm(`确认对 ${conflict.key}（${conflict.locale}）执行“${label}”？`)) return
  try {
    await api.post(`/api/v1/conflicts/${conflict.id}/resolve`, { resolution })
    toast.add({ title: resolution === 'acceptRepo' ? '已接受仓库版本' : '已重新应用平台版本，导出已排队', color: 'success', icon: 'i-lucide-check' })
    await reload()
  } catch (err) {
    toast.add({ title: '解决冲突失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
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

function triggerLabel(trigger: string): string {
  if (trigger === 'manual') return '手动'
  if (trigger === 'export') return '定稿导出'
  if (trigger === 'periodic') return '定时'
  return trigger
}
</script>
