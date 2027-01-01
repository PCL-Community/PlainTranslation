import type {
  ComponentsResponse,
  Project,
  SuggestionInfo,
  UnitCountsResponse,
  UnitListItem,
  UnitListResponse,
  UnitNeighborResponse,
  UnitWorkspace
} from '~/types/api'
import { t } from '~/i18n'
import { errorMessage } from '~/utils/api-error'
import { localeName } from '~/utils/conditions'
import {
  useTranslateUnitActions,
  type ConfirmRequest
} from '~/composables/useTranslateUnitActions'

interface TranslateInit {
  project: Project
  component: ComponentsResponse['components'][number]
  targetLocale: string
  statusFilter: string
  search: string
  units: UnitListResponse
  detail: UnitWorkspace | null
}

interface QueryScope {
  locale: string
  status: string
  search: string
}

type SubmitMode = 'stay' | 'continue'

const STATUS_VALUES = new Set([
  'all',
  'untranslated',
  'open',
  'repo_published',
  'pending_push',
  'in_sync',
  'stale_source',
  'conflict',
  'orphan'
])
const DRAFT_STORAGE_PREFIX = 'pt.translate.draft.v1:'

function normalizeQueryValue(value: unknown): string {
  return typeof value === 'string' ? value : ''
}

function queryValueMatches(value: string, expected: string | undefined): boolean {
  return value === (expected ?? '')
}

export async function useTranslateWorkspace() {
  const route = useRoute()
  const router = useRouter()
  const api = useApi()
  const toast = useToast()

  const projectId = computed(() => String(route.params.id))
  const componentId = computed(() => String(route.params.componentId))

  const statusOptions = computed(() => [
    { label: t('status.all'), value: 'all' },
    { label: t('status.untranslated'), value: 'untranslated' },
    { label: t('status.open'), value: 'open' },
    { label: t('status.repoPublished'), value: 'repo_published' },
    { label: t('status.pendingPush'), value: 'pending_push' },
    { label: t('status.inSync'), value: 'in_sync' },
    { label: t('status.staleSource'), value: 'stale_source' },
    { label: t('status.conflict'), value: 'conflict' },
    { label: t('status.orphan'), value: 'orphan' }
  ])

  const { data: initData, error: initErrorObj } = await useAsyncData(
    `translate-init-${componentId.value}`,
    async (): Promise<TranslateInit> => {
      const [project, componentsRes] = await Promise.all([
        api.get<Project>(`/api/v1/projects/${projectId.value}`),
        api.get<ComponentsResponse>(`/api/v1/projects/${projectId.value}/components`)
      ])
      const component = componentsRes.components.find((c) => c.id === componentId.value)
      if (!component) throw new Error(t('translate.errors.componentNotFound'))
      if (project.targetLocales.length === 0) throw new Error(t('translate.errors.noTargetLocales'))

      const requested = normalizeQueryValue(route.query.locale)
      const fallbackLocale = project.targetLocales[0]
      if (!fallbackLocale) throw new Error(t('translate.errors.noTargetLocales'))
      const targetLocale = project.targetLocales.includes(requested) ? requested : fallbackLocale

      const requestedStatus = normalizeQueryValue(route.query.status)
      const statusFilter = STATUS_VALUES.has(requestedStatus) ? requestedStatus : 'all'
      const search = normalizeQueryValue(route.query.q).trim().slice(0, 200)

      const params = new URLSearchParams({
        targetLocale,
        status: statusFilter
      })
      if (search) params.set('search', search)
      const units = await api.get<UnitListResponse>(
        `/api/v1/components/${componentId.value}/units?${params.toString()}`
      )

      let detail: UnitWorkspace | null = null
      const requestedUnitId = normalizeQueryValue(route.query.unit)
      if (requestedUnitId) {
        try {
          const candidate = await api.get<UnitWorkspace>(
            `/api/v1/units/${requestedUnitId}?targetLocale=${encodeURIComponent(targetLocale)}`
          )
          if (candidate.unit.componentId === componentId.value && candidate.targetLocale === targetLocale) {
            detail = candidate
          }
        } catch {
          detail = null
        }
      }

      const firstItem = units.items[0]
      if (!detail && firstItem) {
        try {
          const candidate = await api.get<UnitWorkspace>(
            `/api/v1/units/${firstItem.unitId}?targetLocale=${encodeURIComponent(targetLocale)}`
          )
          if (candidate.unit.componentId === componentId.value && candidate.targetLocale === targetLocale) {
            detail = candidate
          }
        } catch {
          detail = null
        }
      }

      return {
        project,
        component,
        targetLocale,
        statusFilter,
        search,
        units,
        detail
      }
    }
  )

  const initial = computed(() => initData.value ?? null)
  const initError = computed(() => (initErrorObj.value ? errorMessage(initErrorObj.value) : ''))
  const headerLabel = computed(() =>
    initial.value ? `${initial.value.project.name} / ${initial.value.component.name}` : ''
  )
  const localeOptions = computed(() =>
    (initial.value?.project.targetLocales ?? []).map((locale) => ({
      label: `${locale} · ${localeName(locale)}`,
      value: locale
    }))
  )

  const targetLocale = ref(initData.value?.targetLocale ?? '')
  const statusFilter = ref(initData.value?.statusFilter ?? 'all')
  const searchInput = ref(initData.value?.search ?? '')
  const searchDebounced = ref(initData.value?.search ?? '')

  const items = ref<UnitListItem[]>([...(initData.value?.units.items ?? [])])
  const nextCursor = ref<string | null>(initData.value?.units.nextCursor ?? null)
  const listLoading = ref(false)
  const loadingMore = ref(false)
  const selectedUnitId = ref<string | null>(initData.value?.detail?.unit.id ?? null)
  const detail = ref<UnitWorkspace | null>(initData.value?.detail ?? null)
  const detailLoading = ref(false)
  const detailError = ref('')

  const actionBusy = ref<string | null>(null)
  const pendingSubmissions = reactive<Record<string, SubmitMode>>({})
  const submitError = ref('')
  const submitNotice = ref('')
  const navigating = ref<'prev' | 'next' | null>(null)
  const editorFocusSignal = ref(0)

  const filterOpen = ref(false)
  const counts = ref<Record<string, number> | null>(null)
  const countsLoading = ref(false)
  const countsError = ref('')
  const countsDirty = ref(true)
  let countsSeq = 0

  const pendingConfirm = ref<ConfirmRequest | null>(null)
  const confirming = ref(false)

  const actions = useTranslateUnitActions()

  let listSeq = 0
  let detailSeq = 0
  let searchTimer: ReturnType<typeof setTimeout> | undefined
  let destroyed = false

  // ---------------------------------------------------------------------------
  // Drafts: one local draft per unit + target locale. Switching units or locales
  // never discards typed text, and successful submission removes only its own draft.
  // ---------------------------------------------------------------------------

  const activeDraftKey = computed(() => {
    if (!selectedUnitId.value || !targetLocale.value) return ''
    return `${projectId.value}:${componentId.value}:${targetLocale.value}:${selectedUnitId.value}`
  })

  const draftValues = reactive<Record<string, string>>({})
  const loadedDraftKeys = new Set<string>()

  function draftStorageKey(key: string): string {
    return `${DRAFT_STORAGE_PREFIX}${key}`
  }

  function loadDraft(key: string) {
    if (!key || loadedDraftKeys.has(key) || !import.meta.client) return
    loadedDraftKeys.add(key)
    try {
      const stored = window.localStorage.getItem(draftStorageKey(key))
      if (stored) draftValues[key] = stored
    } catch {
      // Storage can be unavailable in private contexts; the draft still works in memory.
    }
  }

  function persistDraft(key: string, value: string) {
    if (!key || !import.meta.client) return
    try {
      if (value) {
        window.localStorage.setItem(draftStorageKey(key), value)
      } else {
        window.localStorage.removeItem(draftStorageKey(key))
      }
    } catch {
      // Ignore storage quota or privacy failures.
    }
  }

  watch(
    activeDraftKey,
    (key) => {
      submitError.value = ''
      submitNotice.value = ''
      loadDraft(key)
    },
    { immediate: true }
  )

  const suggestionText = computed<string>({
    get() {
      const key = activeDraftKey.value
      return key ? draftValues[key] ?? '' : ''
    },
    set(value) {
      const key = activeDraftKey.value
      if (!key) return
      if (value) {
        draftValues[key] = value
      } else {
        delete draftValues[key]
      }
      persistDraft(key, value)
      submitError.value = ''
      submitNotice.value = ''
    }
  })

  function clearDraftByKey(key: string) {
    if (!key) return
    loadedDraftKeys.add(key)
    delete draftValues[key]
    persistDraft(key, '')
  }

  // ---------------------------------------------------------------------------
  // Derived UI state
  // ---------------------------------------------------------------------------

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
      return t('translate.target.helpRoundVote', {
        hours: d.projectPolicy.voteDurationHours,
        minVotes: d.projectPolicy.voteMinVotes,
        minParticipants: d.projectPolicy.voteMinParticipants
      })
    }
    return t('translate.target.helpRoundManual')
  })

  function isXmlCompatibleCodePoint(codePoint: number): boolean {
    return (
      codePoint === 0x9 ||
      codePoint === 0xa ||
      codePoint === 0xd ||
      (codePoint >= 0x20 && codePoint <= 0xd7ff) ||
      (codePoint >= 0xe000 && codePoint <= 0xfffd) ||
      (codePoint >= 0x10000 && codePoint <= 0x10ffff)
    )
  }

  const suggestionValidationError = computed(() => {
    const text = suggestionText.value
    if (!text) return ''
    const normalized = text.replace(/\r\n?/g, '\n')
    const chars = [...normalized]
    if (chars.length > 20000) return t('translate.validation.tooLong')
    if (
      chars.some(
        (char) => !isXmlCompatibleCodePoint(char.codePointAt(0) ?? 0)
      )
    ) {
      return t('translate.validation.invalidChars')
    }

    const d = detail.value
    if (!d || d.unit.preserveSpace) return ''
    const hasOtherWhitespace = chars.some(
      (char) => /\s/u.test(char) && char !== ' '
    )
    const invalidWhitespace =
      normalized.startsWith(' ') ||
      normalized.endsWith(' ') ||
      normalized.includes('\n') ||
      normalized.includes('\t') ||
      normalized.includes('  ') ||
      hasOtherWhitespace
    if (invalidWhitespace) {
      return t('translate.validation.whitespace')
    }
    return ''
  })

  const canSubmitSuggestion = computed(
    () =>
      !!detail.value &&
      canAddSuggestion.value &&
      suggestionText.value.trim().length > 0 &&
      !suggestionValidationError.value
  )

  const submittingMode = computed<SubmitMode | null>(() => {
    const key = activeDraftKey.value
    return key ? pendingSubmissions[key] ?? null : null
  })
  const submittingAny = computed(() => Object.keys(pendingSubmissions).length > 0)

  const selectedOffFilter = computed(() => {
    const d = detail.value
    if (!d || statusFilter.value === 'all') return false
    return d.status !== statusFilter.value
  })

  const pinnedItem = computed<UnitListItem | null>(() => {
    const d = detail.value
    if (!d) return null
    if (items.value.some((item) => item.unitId === d.unit.id)) return null
    return {
      unitId: d.unit.id,
      groupId: d.unit.resourceGroupId,
      key: d.unit.key,
      sourceText: d.unit.sourceText,
      sourceHash: d.unit.sourceHash,
      status: d.status,
      referenceText: d.reference?.text ?? null,
      roundId: d.round?.id ?? null,
      roundState: d.round?.state ?? null,
      updatedAt: new Date().toISOString()
    }
  })

  const selectedNote = computed(() => {
    if (selectedOffFilter.value) return t('translate.list.offFilter')
    if (pinnedItem.value) return t('translate.list.current')
    return ''
  })

  const positionLabel = computed(() => {
    if (!selectedUnitId.value) return ''
    const index = items.value.findIndex((item) => item.unitId === selectedUnitId.value)
    if (index < 0) return t('translate.list.current')
    return `${index + 1} / ${items.value.length}${nextCursor.value ? '+' : ''}`
  })

  const hasActiveFilters = computed(
    () => statusFilter.value !== 'all' || searchDebounced.value.length > 0
  )

  const activeFilterLabel = computed(() => {
    const option = statusOptions.value.find((item) => item.value === statusFilter.value)
    return statusFilter.value === 'all' ? t('status.all') : option?.label ?? statusFilter.value
  })

  const countsReady = computed(() => (!countsDirty.value ? counts.value : null))

  const totalCount = computed(() => {
    if (!countsReady.value) return null
    return Object.values(countsReady.value).reduce((sum, value) => sum + value, 0)
  })

  // ---------------------------------------------------------------------------
  // URL state
  // ---------------------------------------------------------------------------

  function desiredQuery(): Record<string, string> {
    const query: Record<string, string> = {}
    if (targetLocale.value) query.locale = targetLocale.value
    if (statusFilter.value !== 'all') query.status = statusFilter.value
    if (searchDebounced.value) query.q = searchDebounced.value
    if (selectedUnitId.value) query.unit = selectedUnitId.value
    return query
  }

  function syncUrl() {
    if (!import.meta.client || !initData.value) return
    const desired = desiredQuery()
    const keys = ['locale', 'status', 'q', 'unit']
    const same = keys.every((key) =>
      queryValueMatches(normalizeQueryValue(route.query[key]), desired[key])
    )
    if (same) return
    void router.replace({ query: desired })
  }

  // ---------------------------------------------------------------------------
  // Fetching helpers
  // ---------------------------------------------------------------------------

  function buildListUrl(scope: QueryScope, cursor?: string | null): string {
    const params = new URLSearchParams({
      targetLocale: scope.locale,
      status: scope.status
    })
    if (scope.search) params.set('search', scope.search)
    if (cursor) params.set('cursor', cursor)
    return `/api/v1/components/${componentId.value}/units?${params.toString()}`
  }

  function fetchWorkspace(unitId: string, locale: string): Promise<UnitWorkspace> {
    return api.get<UnitWorkspace>(
      `/api/v1/units/${unitId}?targetLocale=${encodeURIComponent(locale)}`
    )
  }

  function currentScope(): QueryScope {
    return {
      locale: targetLocale.value,
      status: statusFilter.value,
      search: searchDebounced.value
    }
  }

  function scopeEquals(a: QueryScope, b: QueryScope): boolean {
    return a.locale === b.locale && a.status === b.status && a.search === b.search
  }

  function updateListItemFromDetail(fresh: UnitWorkspace) {
    if (fresh.targetLocale !== targetLocale.value) return
    const index = items.value.findIndex((item) => item.unitId === fresh.unit.id)
    if (index < 0) return
    if (statusFilter.value !== 'all' && fresh.status !== statusFilter.value) {
      items.value.splice(index, 1)
      return
    }
    const previous = items.value[index]
    if (!previous) return
    items.value.splice(index, 1, {
      ...previous,
      key: fresh.unit.key,
      sourceText: fresh.unit.sourceText,
      sourceHash: fresh.unit.sourceHash,
      status: fresh.status,
      roundId: fresh.round?.id ?? null,
      roundState: fresh.round?.state ?? null
    })
  }

  async function loadSelectedDetail(): Promise<UnitWorkspace | null> {
    const unitId = selectedUnitId.value
    if (!unitId) {
      detail.value = null
      detailLoading.value = false
      return null
    }
    const locale = targetLocale.value
    const seq = ++detailSeq
    detailLoading.value = true
    detailError.value = ''
    try {
      const fresh = await fetchWorkspace(unitId, locale)
      if (
        seq !== detailSeq ||
        selectedUnitId.value !== unitId ||
        targetLocale.value !== locale
      ) {
        return null
      }
      if (fresh.unit.componentId !== componentId.value) {
        throw new Error(t('translate.errors.unitNotInComponent'))
      }
      detail.value = fresh
      updateListItemFromDetail(fresh)
      return fresh
    } catch (err) {
      if (
        seq === detailSeq &&
        selectedUnitId.value === unitId &&
        targetLocale.value === locale
      ) {
        detail.value = null
        detailError.value = errorMessage(err)
      }
      return null
    } finally {
      if (seq === detailSeq) detailLoading.value = false
    }
  }

  async function refreshUnitSnapshot(
    unitId: string,
    locale: string
  ): Promise<UnitWorkspace> {
    const fresh = await fetchWorkspace(unitId, locale)
    if (fresh.unit.componentId !== componentId.value) {
      throw new Error(t('translate.errors.unitNotInComponent'))
    }
    if (selectedUnitId.value === unitId && targetLocale.value === locale) {
      // Invalidate any older detail request that might still resolve later.
      detailSeq++
      detailLoading.value = false
      detail.value = fresh
      detailError.value = ''
    }
    updateListItemFromDetail(fresh)
    invalidateCounts()
    return fresh
  }

  async function selectUnit(
    unitId: string,
    options: { syncUrl?: boolean } = {}
  ): Promise<boolean> {
    if (
      selectedUnitId.value === unitId &&
      detail.value?.unit.id === unitId &&
      detail.value.targetLocale === targetLocale.value
    ) {
      return true
    }
    selectedUnitId.value = unitId
    detail.value = null
    detailError.value = ''
    if (options.syncUrl !== false) syncUrl()
    const fresh = await loadSelectedDetail()
    return fresh !== null
  }

  function clearSelection() {
    detailSeq++
    selectedUnitId.value = null
    detail.value = null
    detailError.value = ''
    detailLoading.value = false
    syncUrl()
  }

  async function resetListQuery(options: { preserveSelected: boolean }) {
    const gen = ++listSeq
    const keepUnitId = options.preserveSelected ? selectedUnitId.value : null
    const scope = currentScope()

    items.value = []
    nextCursor.value = null
    loadingMore.value = false
    listLoading.value = true

    let detailPromise: Promise<UnitWorkspace | null> | null = null
    if (options.preserveSelected && keepUnitId) {
      detail.value = null
      detailError.value = ''
      detailLoading.value = true
      detailPromise = loadSelectedDetail()
    } else {
      detailSeq++
      selectedUnitId.value = null
      detail.value = null
      detailError.value = ''
      detailLoading.value = false
    }
    syncUrl()

    try {
      const res = await api.get<UnitListResponse>(buildListUrl(scope))
      if (gen !== listSeq || destroyed) return
      items.value = res.items
      nextCursor.value = res.nextCursor
    } catch (err) {
      if (gen === listSeq) {
        toast.add({
          title: t('translate.toast.loadListFailed'),
          description: errorMessage(err),
          color: 'error',
          icon: 'i-lucide-circle-alert'
        })
      }
    } finally {
      if (gen === listSeq) listLoading.value = false
    }

    if (gen !== listSeq || destroyed) return

    if (options.preserveSelected && keepUnitId) {
      await detailPromise
    } else if (!selectedUnitId.value) {
      const first = items.value[0]
      if (first) await selectUnit(first.unitId, { syncUrl: false })
    }
    syncUrl()
  }

  async function reloadFirstPage() {
    if (listLoading.value) return
    const gen = ++listSeq
    const scope = currentScope()
    listLoading.value = true
    try {
      const res = await api.get<UnitListResponse>(buildListUrl(scope))
      if (gen !== listSeq || destroyed) return
      items.value = res.items
      nextCursor.value = res.nextCursor
    } catch (err) {
      if (gen === listSeq) {
        toast.add({
          title: t('translate.toast.refreshListFailed'),
          description: errorMessage(err),
          color: 'error',
          icon: 'i-lucide-circle-alert'
        })
      }
      return
    } finally {
      if (gen === listSeq) listLoading.value = false
    }

    if (gen !== listSeq || destroyed) return
    invalidateCounts()
    if (selectedUnitId.value) {
      await loadSelectedDetail()
    } else {
      const first = items.value[0]
      if (first) await selectUnit(first.unitId)
    }
    syncUrl()
  }

  async function loadMore() {
    if (!nextCursor.value || loadingMore.value || listLoading.value) return
    const gen = listSeq
    const cursor = nextCursor.value
    const scope = currentScope()
    loadingMore.value = true
    try {
      const res = await api.get<UnitListResponse>(buildListUrl(scope, cursor))
      if (gen !== listSeq || destroyed) return
      const known = new Set(items.value.map((item) => item.unitId))
      const additions = res.items.filter((item) => !known.has(item.unitId))
      items.value = [...items.value, ...additions]
      nextCursor.value = res.nextCursor
    } catch (err) {
      if (gen === listSeq) {
        toast.add({
          title: t('translate.toast.loadMoreFailed'),
          description: errorMessage(err),
          color: 'error',
          icon: 'i-lucide-circle-alert'
        })
      }
    } finally {
      if (gen === listSeq) loadingMore.value = false
    }
  }

  async function refreshDetail() {
    if (!selectedUnitId.value) return
    await loadSelectedDetail()
  }

  function prefersInlineFocus(): boolean {
    return (
      typeof window !== 'undefined' &&
      window.matchMedia('(hover: hover) and (pointer: fine)').matches
    )
  }

  async function goAdjacent(
    direction: 'prev' | 'next',
    options: { scope?: QueryScope; focusEditor?: boolean; quietEdge?: boolean } = {}
  ): Promise<boolean> {
    if (!selectedUnitId.value || navigating.value) return false
    const scope = options.scope ?? currentScope()
    const currentId = selectedUnitId.value
    const d = detail.value
    navigating.value = direction

    try {
      const scopeIsCurrent = scopeEquals(scope, currentScope())
      const matchesScope =
        scopeIsCurrent &&
        d !== null &&
        d.unit.id === currentId &&
        (scope.status === 'all' || d.status === scope.status)
      const index = items.value.findIndex((item) => item.unitId === currentId)

      let targetId: string | null | undefined
      let knownEdge = false

      if (matchesScope && index >= 0) {
        if (direction === 'prev') {
          if (index > 0) {
            targetId = items.value[index - 1]?.unitId ?? null
          } else {
            knownEdge = true
          }
        } else if (index + 1 < items.value.length) {
          targetId = items.value[index + 1]?.unitId ?? null
        } else if (!nextCursor.value) {
          knownEdge = true
        }
      }

      // Only crossing a page boundary, opening a linked unit that is not in
      // the loaded list, or continuing after the unit left the filter asks
      // the server for one adjacent id. Normal adjacent moves use loaded data.
      if (!targetId && !knownEdge && scopeIsCurrent) {
        const params = new URLSearchParams({
          targetLocale: scope.locale,
          status: scope.status,
          direction
        })
        if (scope.search) params.set('search', scope.search)
        const res = await api.get<UnitNeighborResponse>(
          `/api/v1/components/${componentId.value}/units/${currentId}/neighbor?${params.toString()}`
        )
        targetId = res.unitId
      }

      if (!targetId) {
        if (
          scopeIsCurrent &&
          selectedUnitId.value === currentId &&
          !options.quietEdge
        ) {
          toast.add({
            title: direction === 'next' ? t('translate.toast.lastItem') : t('translate.toast.firstItem'),
            color: 'neutral',
            icon: 'i-lucide-info'
          })
        }
        return false
      }

      if (
        selectedUnitId.value !== currentId ||
        !scopeEquals(scope, currentScope())
      ) {
        return false
      }

      const moved = await selectUnit(targetId)
      if (moved) {
        const shouldFocus =
          options.focusEditor === true ||
          (options.focusEditor !== false && prefersInlineFocus())
        if (shouldFocus) editorFocusSignal.value++
      }
      return moved
    } catch (err) {
      if (scopeEquals(scope, currentScope())) {
        toast.add({
          title: direction === 'next' ? t('translate.toast.loadNextFailed') : t('translate.toast.loadPrevFailed'),
          description: errorMessage(err),
          color: 'error',
          icon: 'i-lucide-circle-alert'
        })
      }
      return false
    } finally {
      navigating.value = null
    }
  }

  function goNext(options: { focusEditor?: boolean } = {}) {
    return goAdjacent('next', options)
  }

  function goPrev(options: { focusEditor?: boolean } = {}) {
    return goAdjacent('prev', options)
  }

  // ---------------------------------------------------------------------------
  // Lazy counts for the filter menu
  // ---------------------------------------------------------------------------

  function resetCounts() {
    countsSeq++
    counts.value = null
    countsError.value = ''
    countsLoading.value = false
    countsDirty.value = true
    if (filterOpen.value) void loadCounts()
  }

  async function loadCounts() {
    const seq = ++countsSeq
    countsLoading.value = true
    countsError.value = ''
    const params = new URLSearchParams({ targetLocale: targetLocale.value })
    if (searchDebounced.value) params.set('search', searchDebounced.value)
    try {
      const res = await api.get<UnitCountsResponse>(
        `/api/v1/components/${componentId.value}/units/counts?${params.toString()}`
      )
      if (seq !== countsSeq) return
      counts.value = res.counts
      countsDirty.value = false
    } catch (err) {
      if (seq !== countsSeq) return
      countsError.value = errorMessage(err)
    } finally {
      if (seq === countsSeq) countsLoading.value = false
    }
  }

  function invalidateCounts() {
    countsDirty.value = true
    if (filterOpen.value) void loadCounts()
  }

  function setFilterOpen(open: boolean) {
    filterOpen.value = open
    if (open && (countsDirty.value || countsError.value || !counts.value)) {
      void loadCounts()
    }
  }

  function clearFilters() {
    searchInput.value = ''
    searchDebounced.value = ''
    statusFilter.value = 'all'
  }

  // ---------------------------------------------------------------------------
  // Mutations
  // ---------------------------------------------------------------------------

  async function submitSuggestion(mode: SubmitMode) {
    const d = detail.value
    const draftKey = activeDraftKey.value
    if (
      !d ||
      !draftKey ||
      pendingSubmissions[draftKey] ||
      !canSubmitSuggestion.value
    ) {
      return
    }

    const captured = {
      unitId: d.unit.id,
      key: d.unit.key,
      locale: targetLocale.value,
      draftKey,
      text: suggestionText.value,
      scope: currentScope()
    }

    pendingSubmissions[draftKey] = mode
    submitError.value = ''
    submitNotice.value = ''

    const isStillOnUnit = () =>
      selectedUnitId.value === captured.unitId &&
      targetLocale.value === captured.locale

    try {
      await actions.submitSuggestion(captured.unitId, captured.locale, captured.text)
    } catch (err) {
      if (isStillOnUnit()) {
        submitError.value = errorMessage(err)
      } else {
        toast.add({
          title: t('translate.toast.submitFailed', { key: captured.key }),
          description: errorMessage(err),
          color: 'error',
          icon: 'i-lucide-circle-alert'
        })
      }
      delete pendingSubmissions[draftKey]
      return
    }

    // Only clear the draft if the user has not typed newer text for it while
    // the request was in flight. The submitted text itself was accepted.
    if ((draftValues[draftKey] ?? '') === captured.text) {
      clearDraftByKey(draftKey)
    }

    try {
      let refreshed = true
      try {
        await refreshUnitSnapshot(captured.unitId, captured.locale)
      } catch (err) {
        refreshed = false
        toast.add({
          title: t('translate.toast.submittedRefreshFailed'),
          description: errorMessage(err),
          color: 'warning',
          icon: 'i-lucide-triangle-alert'
        })
      }

      if (!isStillOnUnit()) {
        toast.add({
          title: t('translate.toast.submitted'),
          description: t('translate.toast.submittedDescription', { key: captured.key }),
          color: 'success',
          icon: 'i-lucide-check'
        })
        return
      }

      if (mode === 'continue') {
        if (!scopeEquals(captured.scope, currentScope())) {
          toast.add({
            title: t('translate.toast.submitted'),
            description: t('translate.toast.filterChanged'),
            color: 'success',
            icon: 'i-lucide-check'
          })
          return
        }
        const moved = refreshed
          ? await goAdjacent('next', {
              scope: captured.scope,
              quietEdge: true
            })
          : false
        if (moved) {
          toast.add({
            title: t('translate.toast.submitted'),
            description: t('translate.toast.movedTo', {
              key: detail.value?.unit.key ?? t('translate.toast.nextFallback')
            }),
            color: 'success',
            icon: 'i-lucide-check'
          })
        } else if (isStillOnUnit()) {
          submitNotice.value = refreshed
            ? t('translate.notice.lastItem')
            : t('translate.notice.refreshFailed')
        }
      } else {
        submitNotice.value = t('translate.notice.submitted')
      }
    } finally {
      delete pendingSubmissions[draftKey]
    }
  }

  async function toggleVote(suggestionId: string, currentlyVoted: boolean) {
    const d = detail.value
    const round = d?.round
    if (!d || !round || actionBusy.value) return

    const previous = {
      myVoteSuggestionId: round.myVoteSuggestionId,
      participants: round.participants,
      votes: round.suggestions.map((suggestion) => ({
        id: suggestion.id,
        myVote: suggestion.myVote,
        voteCount: suggestion.voteCount
      }))
    }

    const hadVote = previous.myVoteSuggestionId !== null
    if (currentlyVoted) {
      round.participants = Math.max(0, round.participants - 1)
    } else if (!hadVote) {
      round.participants += 1
    }

    for (const suggestion of round.suggestions) {
      if (suggestion.id === suggestionId) {
        suggestion.myVote = !currentlyVoted
        suggestion.voteCount = Math.max(
          0,
          suggestion.voteCount + (currentlyVoted ? -1 : 1)
        )
      } else if (!currentlyVoted && suggestion.myVote) {
        suggestion.myVote = false
        suggestion.voteCount = Math.max(0, suggestion.voteCount - 1)
      }
    }
    round.myVoteSuggestionId = currentlyVoted ? null : suggestionId
    actionBusy.value = `vote-${suggestionId}`

    try {
      await actions.vote(round.id, currentlyVoted ? null : suggestionId)
      toast.add({
        title: currentlyVoted ? t('translate.toast.voteWithdrawn') : t('translate.toast.voted'),
        color: 'success',
        icon: 'i-lucide-check'
      })
    } catch (err) {
      round.myVoteSuggestionId = previous.myVoteSuggestionId
      round.participants = previous.participants
      for (const suggestion of round.suggestions) {
        const saved = previous.votes.find((item) => item.id === suggestion.id)
        if (saved) {
          suggestion.myVote = saved.myVote
          suggestion.voteCount = saved.voteCount
        }
      }
      toast.add({
        title: t('translate.toast.voteFailed'),
        description: errorMessage(err),
        color: 'error',
        icon: 'i-lucide-circle-alert'
      })
    } finally {
      actionBusy.value = null
    }
  }

  function requestWithdrawSuggestion(suggestion: SuggestionInfo) {
    const d = detail.value
    const round = d?.round
    if (!d || !round) return
    pendingConfirm.value = {
      kind: 'withdraw',
      title: t('translate.confirm.withdraw.title'),
      description: t('translate.confirm.withdraw.description'),
      detail: suggestion.text,
      confirmLabel: t('translate.confirm.withdraw.confirm'),
      confirmColor: 'warning',
      unitId: d.unit.id,
      targetLocale: targetLocale.value,
      payload: {
        roundId: round.id,
        suggestionId: suggestion.id
      }
    }
  }

  function requestFinalizeSuggestion(suggestion: SuggestionInfo) {
    const d = detail.value
    const round = d?.round
    if (!d || !round) return
    pendingConfirm.value = {
      kind: 'finalize',
      title: t('translate.confirm.finalize.title'),
      description: t('translate.confirm.finalize.description'),
      detail: suggestion.text,
      confirmLabel: t('translate.confirm.finalize.confirm'),
      confirmColor: 'primary',
      unitId: d.unit.id,
      targetLocale: targetLocale.value,
      payload: {
        roundId: round.id,
        suggestionId: suggestion.id
      }
    }
  }

  function requestRevokeFinal() {
    const d = detail.value
    if (!d?.final) return
    pendingConfirm.value = {
      kind: 'revokeFinal',
      title: t('translate.confirm.revokeFinal.title'),
      description: t('translate.confirm.revokeFinal.description'),
      detail: d.final.text,
      confirmLabel: t('translate.confirm.revokeFinal.confirm'),
      confirmColor: 'error',
      unitId: d.unit.id,
      targetLocale: targetLocale.value,
      payload: {
        finalizationId: d.final.id
      }
    }
  }

  function requestResolveConflict(resolution: 'acceptRepo' | 'reapplyFinal') {
    const d = detail.value
    const conflict = d?.conflict
    if (!d || !conflict?.id) return
    const acceptRepo = resolution === 'acceptRepo'
    pendingConfirm.value = {
      kind: 'resolveConflict',
      title: acceptRepo
        ? t('translate.confirm.resolveAccept.title')
        : t('translate.confirm.resolveReapply.title'),
      description: acceptRepo
        ? t('translate.confirm.resolveAccept.description')
        : t('translate.confirm.resolveReapply.description'),
      detail: acceptRepo
        ? conflict.observedText ?? t('translate.confirm.missingNode')
        : d.final?.text ?? t('translate.confirm.noFinalText'),
      confirmLabel: acceptRepo
        ? t('translate.confirm.resolveAccept.confirm')
        : t('translate.confirm.resolveReapply.confirm'),
      confirmColor: acceptRepo ? 'warning' : 'primary',
      unitId: d.unit.id,
      targetLocale: targetLocale.value,
      payload: {
        conflictId: conflict.id,
        resolution
      }
    }
  }

  function cancelConfirm() {
    if (confirming.value) return
    pendingConfirm.value = null
  }

  async function confirmPending() {
    const req = pendingConfirm.value
    if (!req || confirming.value) return

    confirming.value = true
    const busyKey =
      req.kind === 'withdraw'
        ? `withdraw-${req.payload.suggestionId}`
        : req.kind === 'finalize'
          ? `finalize-${req.payload.suggestionId}`
          : req.kind === 'revokeFinal'
            ? 'revoke-final'
            : 'resolve-conflict'
    actionBusy.value = busyKey

    let successTitle = ''
    let successDescription: string | undefined
    let failureTitle = ''

    try {
      switch (req.kind) {
        case 'withdraw':
          await actions.withdrawSuggestion(req.payload.suggestionId ?? '')
          successTitle = t('translate.toast.withdrawn')
          failureTitle = t('translate.toast.withdrawFailed')
          break
        case 'finalize':
          await actions.finalizeSuggestion(
            req.payload.roundId ?? '',
            req.payload.suggestionId ?? ''
          )
          successTitle = t('translate.toast.finalized')
          successDescription = t('translate.toast.finalizedDescription')
          failureTitle = t('translate.toast.finalizeFailed')
          break
        case 'revokeFinal':
          await actions.revokeFinal(req.payload.finalizationId ?? '')
          successTitle = t('translate.toast.finalRevoked')
          failureTitle = t('translate.toast.revokeFinalFailed')
          break
        case 'resolveConflict': {
          const resolution = req.payload.resolution === 'acceptRepo' ? 'acceptRepo' : 'reapplyFinal'
          await actions.resolveConflict(req.payload.conflictId ?? '', resolution)
          successTitle =
            resolution === 'acceptRepo'
              ? t('translate.toast.conflictAccepted')
              : t('translate.toast.conflictReapplied')
          failureTitle = t('translate.toast.conflictFailed')
          break
        }
      }
    } catch (err) {
      toast.add({
        title: failureTitle,
        description: errorMessage(err),
        color: 'error',
        icon: 'i-lucide-circle-alert'
      })
      actionBusy.value = null
      confirming.value = false
      return
    }

    pendingConfirm.value = null
    toast.add({
      title: successTitle,
      description: successDescription,
      color: 'success',
      icon: 'i-lucide-check'
    })

    try {
      await refreshUnitSnapshot(req.unitId, req.targetLocale)
    } catch (err) {
      toast.add({
        title: t('translate.toast.refreshAfterActionFailed'),
        description: errorMessage(err),
        color: 'warning',
        icon: 'i-lucide-triangle-alert'
      })
    } finally {
      actionBusy.value = null
      confirming.value = false
    }
  }

  // ---------------------------------------------------------------------------
  // Watchers
  // ---------------------------------------------------------------------------

  watch(targetLocale, async (value, oldValue) => {
    if (!value || value === oldValue || !initData.value) return
    syncUrl()
    resetCounts()
    await resetListQuery({ preserveSelected: true })
  })

  watch([statusFilter, searchDebounced], ([status, query], [oldStatus, oldQuery]) => {
    if (!initData.value) return
    if (status === oldStatus && query === oldQuery) return
    resetCounts()
    void resetListQuery({ preserveSelected: false })
  })

  watch(searchInput, (value) => {
    if (searchTimer) clearTimeout(searchTimer)
    searchTimer = setTimeout(() => {
      const normalized = value.trim().slice(0, 200)
      if (normalized !== searchDebounced.value) {
        searchDebounced.value = normalized
      }
    }, 300)
  })

  onMounted(() => {
    syncUrl()
  })

  onBeforeUnmount(() => {
    destroyed = true
    if (searchTimer) clearTimeout(searchTimer)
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
    searchDebounced,
    statusOptions,
    activeFilterLabel,
    items,
    nextCursor,
    listLoading,
    loadingMore,
    selectedUnitId,
    pinnedItem,
    selectedNote,
    selectedOffFilter,
    positionLabel,
    detail,
    detailLoading,
    detailError,
    suggestionText,
    suggestionValidationError,
    canSubmitSuggestion,
    canAddSuggestion,
    roundVotingOpen,
    roundCreationHint,
    actionBusy,
    submittingMode,
    submittingAny,
    submitError,
    submitNotice,
    navigating,
    editorFocusSignal,
    filterOpen,
    counts,
    countsReady,
    countsLoading,
    countsError,
    totalCount,
    hasActiveFilters,
    retryCounts: loadCounts,
    pendingConfirm,
    confirming,
    reloadFirstPage,
    loadMore,
    selectUnit,
    refreshDetail,
    goNext,
    goPrev,
    clearFilters,
    setFilterOpen,
    submitSuggestion,
    toggleVote,
    requestWithdrawSuggestion,
    requestFinalizeSuggestion,
    requestRevokeFinal,
    requestResolveConflict,
    confirmPending,
    cancelConfirm
  }
}
