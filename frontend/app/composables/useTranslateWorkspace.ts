import type {
  ComponentsResponse,
  Project,
  UnitListItem,
  UnitListResponse,
  UnitWorkspace
} from '~/types/api'
import { errorMessage } from '~/utils/api-error'
import { localeName } from '~/utils/conditions'
import { useTranslateUnitActions } from '~/composables/useTranslateUnitActions'

interface TranslateInit {
  project: Project
  component: ComponentsResponse['components'][number]
  targetLocale: string
  units: UnitListResponse
  detail: UnitWorkspace | null
}

export async function useTranslateWorkspace() {
  const route = useRoute()
  const router = useRouter()
  const api = useApi()
  const toast = useToast()

  const projectId = computed(() => String(route.params.id))
  const componentId = computed(() => String(route.params.componentId))

  const statusOptions = [
    { label: '全部状态', value: 'all' },
    { label: '未翻译', value: 'untranslated' },
    { label: '征集中', value: 'open' },
    { label: '仓库已有译文', value: 'repo_published' },
    { label: '待推送', value: 'pending_push' },
    { label: '已同步', value: 'in_sync' },
    { label: '原文已变更', value: 'stale_source' },
    { label: '同步冲突', value: 'conflict' },
    { label: '已废弃', value: 'orphan' }
  ]

  const targetLocale = ref('')
  const statusFilter = ref('all')
  const searchInput = ref('')
  const searchDebounced = ref('')

  const items = ref<UnitListItem[]>([])
  const nextCursor = ref<string | null>(null)
  const listLoading = ref(false)
  const selectedUnitId = ref<string | null>(null)
  const detail = ref<UnitWorkspace | null>(null)
  const detailLoading = ref(false)
  const detailError = ref('')
  const suggestionText = ref('')
  const submittingSuggestion = ref(false)
  const actionBusy = ref<string | null>(null)

  const {
    submitSuggestion,
    toggleVote,
    withdrawSuggestion,
    finalizeSuggestion,
    revokeFinal,
    resolveConflict
  } = useTranslateUnitActions({
    detail,
    targetLocale,
    suggestionText,
    actionBusy,
    submittingSuggestion,
    refreshAfterMutation
  })

  const {
    data: initData,
    error: initErrorObj
  } = await useAsyncData(
    () => `translate-init-${componentId.value}`,
    async (): Promise<TranslateInit> => {
      const [project, componentsRes] = await Promise.all([
        api.get<Project>(`/api/v1/projects/${projectId.value}`),
        api.get<ComponentsResponse>(`/api/v1/projects/${projectId.value}/components`)
      ])
      const component = componentsRes.components.find((c) => c.id === componentId.value)
      if (!component) throw new Error('部件不存在或无权访问')
      if (project.targetLocales.length === 0) throw new Error('项目还没有配置目标语言')
      const requested = typeof route.query.locale === 'string' ? route.query.locale : ''
      const fallbackLocale = project.targetLocales[0]
      if (!fallbackLocale) throw new Error('项目还没有配置目标语言')
      const targetLocale: string = project.targetLocales.includes(requested) ? requested : fallbackLocale
      const units = await api.get<UnitListResponse>(
        `/api/v1/components/${componentId.value}/units?targetLocale=${encodeURIComponent(targetLocale)}&status=all`
      )
      let detail: UnitWorkspace | null = null
      const firstItem = units.items[0]
      if (firstItem) {
        try {
          detail = await api.get<UnitWorkspace>(
            `/api/v1/units/${firstItem.unitId}?targetLocale=${encodeURIComponent(targetLocale)}`
          )
        } catch {
          detail = null
        }
      }
      return { project, component, targetLocale, units, detail }
    }
  )

  targetLocale.value = initData.value?.targetLocale ?? ''
  items.value = initData.value?.units.items ?? []
  nextCursor.value = initData.value?.units.nextCursor ?? null
  selectedUnitId.value = initData.value?.detail?.unit.id ?? null
  detail.value = initData.value?.detail ?? null

  const initial = computed(() => initData.value ?? null)
  const headerLabel = computed(() =>
    initial.value ? `${initial.value.project.name} / ${initial.value.component.name}` : ''
  )
  const initError = computed(() => (initErrorObj.value ? errorMessage(initErrorObj.value) : ''))
  const localeOptions = computed(() =>
    (initial.value?.project.targetLocales ?? []).map((locale) => ({
      label: `${locale} · ${localeName(locale)}`,
      value: locale
    }))
  )

  const canAddSuggestion = computed(() => {
    const d = detail.value
    if (!d) return false
    if (!d.capabilities.canSuggestVote || d.unit.sourceStatus !== 'active') return false
    if (d.round) return d.round.canAddSuggestion
    return d.projectPolicy.canCreateRound
  })

  const roundVotingOpen = computed(() => {
    const round = detail.value?.round
    if (!round) return true
    if (round.state !== 'open') return false
    if (!round.closesAt) return true
    return new Date(round.closesAt).getTime() > Date.now()
  })

  const roundCreationHint = computed(() => {
    const d = detail.value
    if (!d) return ''
    if (d.projectPolicy.finalizeMode === 'vote') {
      return `提交后将开启 ${d.projectPolicy.voteDurationHours} 小时投票轮次（最高票至少 ${d.projectPolicy.voteMinVotes} 票、参与至少 ${d.projectPolicy.voteMinParticipants} 人）。`
    }
    return '提交后将开启人工评审轮次，评审者会从建议中选择最终译文。'
  })

  function queryString(reset: boolean): string {
    const params = new URLSearchParams()
    params.set('targetLocale', targetLocale.value)
    params.set('status', statusFilter.value)
    if (searchDebounced.value.trim()) params.set('search', searchDebounced.value.trim())
    if (!reset && nextCursor.value) params.set('cursor', nextCursor.value)
    return params.toString()
  }

  async function fetchUnits(reset: boolean) {
    if (import.meta.server) return
    listLoading.value = true
    try {
      if (reset) {
        items.value = []
        nextCursor.value = null
        selectedUnitId.value = null
        detail.value = null
        detailError.value = ''
      }
      const res = await api.get<UnitListResponse>(
        `/api/v1/components/${componentId.value}/units?${queryString(reset)}`
      )
      items.value = reset ? res.items : [...items.value, ...res.items]
      nextCursor.value = res.nextCursor
      const first = items.value[0]
      if (reset && first) {
        await selectUnit(first.unitId)
      }
    } catch (err) {
      toast.add({ title: '加载条目失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
    } finally {
      listLoading.value = false
    }
  }

  async function reloadFirstPage() {
    listLoading.value = true
    try {
      const res = await api.get<UnitListResponse>(
        `/api/v1/components/${componentId.value}/units?${queryString(true)}`
      )
      items.value = res.items
      nextCursor.value = res.nextCursor
      if (selectedUnitId.value) {
        await refreshDetail()
      } else {
        const first = items.value[0]
        if (first) await selectUnit(first.unitId)
      }
    } catch (err) {
      toast.add({ title: '刷新列表失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
    } finally {
      listLoading.value = false
    }
  }

  async function loadMore() {
    if (!nextCursor.value || listLoading.value) return
    await fetchUnits(false)
  }

  async function selectUnit(unitId: string) {
    selectedUnitId.value = unitId
    suggestionText.value = ''
    await refreshDetail()
  }

  async function refreshDetail() {
    const unitId = selectedUnitId.value
    if (!unitId) return
    detailLoading.value = true
    detailError.value = ''
    try {
      detail.value = await api.get<UnitWorkspace>(
        `/api/v1/units/${unitId}?targetLocale=${encodeURIComponent(targetLocale.value)}`
      )
    } catch (err) {
      detailError.value = errorMessage(err)
    } finally {
      detailLoading.value = false
    }
  }

  async function refreshAfterMutation() {
    await refreshDetail()
    await reloadFirstPage()
  }

  let searchTimer: ReturnType<typeof setTimeout> | undefined

  watch(targetLocale, async (value, oldValue) => {
    if (value === oldValue) return
    await router.replace({ query: { ...route.query, locale: value } })
    if (import.meta.client) await fetchUnits(true)
  })

  watch(statusFilter, () => {
    if (import.meta.client) fetchUnits(true)
  })

  watch(searchInput, (value) => {
    if (searchTimer) clearTimeout(searchTimer)
    searchTimer = setTimeout(() => {
      searchDebounced.value = value
      if (import.meta.client) fetchUnits(true)
    }, 350)
  })

  return {
    projectId,
    componentId,
    initData,
    initial,
    initError,
    headerLabel,
    localeOptions,
    targetLocale,
    statusFilter,
    searchInput,
    statusOptions,
    items,
    nextCursor,
    listLoading,
    selectedUnitId,
    detail,
    detailLoading,
    detailError,
    suggestionText,
    submittingSuggestion,
    actionBusy,
    canAddSuggestion,
    roundVotingOpen,
    roundCreationHint,
    reloadFirstPage,
    loadMore,
    selectUnit,
    refreshDetail,
    submitSuggestion,
    toggleVote,
    withdrawSuggestion,
    finalizeSuggestion,
    revokeFinal,
    resolveConflict
  }
}
