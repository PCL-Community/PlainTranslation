<template>
  <UDashboardPanel
    :ui="{
      root: 'h-svh min-h-0 overflow-hidden',
      body: 'flex-1 min-h-0 overflow-hidden p-0 sm:p-0 gap-0'
    }"
  >
    <template #header>
      <UDashboardNavbar :ui="{ root: 'px-3 sm:px-4 lg:px-6' }">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #title>
          <span class="truncate">{{ t('translate.page.title') }}</span>
          <span
            v-if="headerLabel"
            class="hidden min-w-0 truncate text-xs font-normal text-muted xl:inline"
          >
            {{ headerLabel }}
          </span>
        </template>
        <template #right>
          <UButton
            :to="componentPath"
            icon="i-lucide-arrow-left"
            color="neutral"
            variant="ghost"
            size="sm"
            :title="t('translate.page.backComponentTitle')"
          >
            <span class="hidden sm:inline">{{ t('translate.page.component') }}</span>
          </UButton>
          <UButton
            :to="projectPath"
            icon="i-lucide-folder-kanban"
            color="neutral"
            variant="ghost"
            size="sm"
            :title="t('translate.page.backProjectTitle')"
          >
            <span class="hidden md:inline">{{ t('translate.page.project') }}</span>
          </UButton>
        </template>
      </UDashboardNavbar>

      <UDashboardToolbar
        v-if="initial"
        :ui="{
          root: 'min-h-0 flex-wrap items-center justify-between gap-x-3 gap-y-2 overflow-visible px-3 py-2 sm:px-4 lg:px-6',
          left: 'flex min-w-0 flex-1 flex-wrap items-center gap-2',
          right: 'flex shrink-0 items-center gap-1'
        }"
      >
        <template #left>
          <USelect
            v-model="targetLocale"
            :items="localeOptions"
            value-key="value"
            size="sm"
            class="w-32 sm:w-44"
            :aria-label="t('translate.toolbar.targetLocale')"
          />
          <TranslateFilterMenu
            :model-value="statusFilter"
            :open="filterOpen"
            :options="statusOptions"
            :counts="countsReady"
            :total="totalCount"
            :loading="countsLoading"
            :error="countsError"
            @update:model-value="statusFilter = $event"
            @update:open="setFilterOpen"
            @retry="retryCounts"
          />
          <UInput
            v-model="searchInput"
            icon="i-lucide-search"
            size="sm"
            :placeholder="t('translate.toolbar.searchPlaceholder')"
            class="order-last w-full sm:order-none sm:w-48 lg:w-56"
            :aria-label="t('translate.toolbar.searchAria')"
          >
            <template #trailing>
              <UButton
                v-if="searchInput"
                icon="i-lucide-x"
                color="neutral"
                variant="ghost"
                size="xs"
                :aria-label="t('translate.toolbar.clearSearch')"
                class="pointer-events-auto"
                @click="searchInput = ''"
              />
            </template>
          </UInput>
          <UButton
            v-if="hasActiveFilters"
            icon="i-lucide-filter-x"
            :label="t('translate.toolbar.clearFilters')"
            color="neutral"
            variant="ghost"
            size="sm"
            class="hidden sm:inline-flex"
            @click="clearFilters"
          />
        </template>

        <template #right>
          <div class="flex items-center gap-0.5">
            <UButton
              icon="i-lucide-chevron-left"
              color="neutral"
              variant="ghost"
              size="sm"
              :aria-label="t('translate.toolbar.prev')"
              :title="t('translate.toolbar.prev')"
              :loading="navigating === 'prev'"
              :disabled="!selectedUnitId || detailLoading || navigating !== null"
              @click="handlePrev"
            />
            <span class="min-w-16 px-1 text-center text-xs tabular-nums text-muted">
              {{ positionLabel || '—' }}
            </span>
            <UButton
              icon="i-lucide-chevron-right"
              color="neutral"
              variant="ghost"
              size="sm"
              :aria-label="t('translate.toolbar.next')"
              :title="t('translate.toolbar.next')"
              :loading="navigating === 'next'"
              :disabled="!selectedUnitId || detailLoading || navigating !== null"
              @click="handleNext"
            />
          </div>
        </template>
      </UDashboardToolbar>
    </template>

    <template #body>
      <div v-if="initError" class="p-4 sm:p-6">
        <UAlert
          color="error"
          variant="subtle"
          icon="i-lucide-circle-alert"
          :title="t('translate.errors.initTitle')"
          :description="initError"
        >
          <template #actions>
            <UButton :to="projectPath" :label="t('common.backToProject')" color="error" variant="subtle" />
          </template>
        </UAlert>
      </div>

      <div v-else-if="initial" class="h-full min-h-0">
        <div class="pt-workbench">
          <aside
            class="pt-workbench-list"
            :class="mobilePane === 'detail' ? 'hidden lg:block' : 'block'"
          >
            <TranslateUnitListPanel
              :items="items"
              :pinned-item="pinnedItem"
              :selected-unit-id="selectedUnitId"
              :selected-note="selectedNote"
              :list-loading="listLoading"
              :loading-more="loadingMore"
              :next-cursor="nextCursor"
              @select="handleSelectUnit"
              @reload="reloadFirstPage"
              @load-more="loadMore"
            />
          </aside>

          <div
            class="pt-workbench-main flex min-h-0 min-w-0 flex-col overflow-hidden"
            :class="mobilePane === 'list' ? 'hidden lg:flex' : 'flex'"
          >
            <template v-if="visibleDetail">
              <TranslateUnitDetailHeader
                :detail="visibleDetail"
                show-back
                @back="mobilePane = 'list'"
              />

              <div class="pt-detail-scroll">
                <div class="pt-detail-content space-y-4">
                  <TranslateConflictCard
                    v-if="visibleDetail.conflict"
                    :conflict="visibleDetail.conflict"
                    :final-text="visibleDetail.final?.text ?? null"
                    :can-review="visibleDetail.capabilities.canReview"
                    :action-busy="actionBusy"
                    @resolve="requestResolveConflict"
                  />

                  <div class="pt-detail-grid">
                    <div class="min-w-0 space-y-4">
                      <div
                        :class="
                          visibleDetail.referenceLocale || visibleDetail.reference
                            ? 'grid gap-4 md:grid-cols-2'
                            : ''
                        "
                      >
                        <TranslateSourceTextCard
                          :source-locale="visibleDetail.sourceLocale"
                          :source-text="visibleDetail.unit.sourceText"
                          :preserve-space="visibleDetail.unit.preserveSpace"
                        />
                        <TranslateReferenceTextCard
                          v-if="visibleDetail.referenceLocale || visibleDetail.reference"
                          :reference-locale="visibleDetail.referenceLocale"
                          :reference="visibleDetail.reference"
                        />
                      </div>

                      <TranslateTargetTranslationCard
                        ref="targetCardRef"
                        v-model="suggestionText"
                        :detail="visibleDetail"
                        :submitting-mode="submittingMode"
                        :can-add-suggestion="canAddSuggestion"
                        :can-submit="canSubmitSuggestion"
                        :validation-error="suggestionValidationError"
                        :submit-error="submitError"
                        :submit-notice="submitNotice"
                        :action-busy="actionBusy"
                        :round-voting-open="roundVotingOpen"
                        :round-creation-hint="roundCreationHint"
                        :editor-focus-signal="editorFocusSignal"
                        @submit-suggestion="submitSuggestion"
                        @toggle-vote="toggleVote"
                        @request-withdraw-suggestion="requestWithdrawSuggestion"
                        @request-finalize-suggestion="requestFinalizeSuggestion"
                        @request-revoke-final="requestRevokeFinal"
                      />
                    </div>

                    <aside class="min-w-0 space-y-4">
                      <TranslateGlossaryMatchesCard
                        :glossary="visibleDetail.glossary"
                        :target-locale="visibleDetail.targetLocale"
                        @insert="insertGlossaryText"
                      />
                      <TranslateAnnouncementsCard :announcements="visibleDetail.announcements" />
                      <TranslateFinalizationHistoryCard
                        v-if="visibleDetail.history.length > 0"
                        :history="visibleDetail.history"
                      />
                    </aside>
                  </div>
                </div>
              </div>
            </template>

            <div v-else-if="detailError" class="pt-detail-scroll">
              <div class="pt-detail-content space-y-3">
                <UButton
                  icon="i-lucide-arrow-left"
                  :label="t('translate.errors.backToList')"
                  color="neutral"
                  variant="ghost"
                  size="sm"
                  class="lg:hidden"
                  @click="mobilePane = 'list'"
                />
                <UAlert
                  color="error"
                  variant="subtle"
                  icon="i-lucide-circle-alert"
                  :title="t('translate.errors.detailTitle')"
                  :description="detailError"
                >
                  <template #actions>
                    <UButton
                      :label="t('common.retry')"
                      color="error"
                      variant="subtle"
                      @click="refreshDetail()"
                    />
                  </template>
                </UAlert>
              </div>
            </div>

            <div v-else-if="selectedUnitId || detailLoading" class="pt-detail-scroll">
              <div class="pt-detail-content space-y-4">
                <UButton
                  icon="i-lucide-arrow-left"
                  :label="t('translate.errors.backToList')"
                  color="neutral"
                  variant="ghost"
                  size="sm"
                  class="lg:hidden"
                  @click="mobilePane = 'list'"
                />
                <div class="space-y-3 rounded-lg border border-default p-4">
                  <USkeleton class="h-5 w-52" />
                  <USkeleton class="h-20 w-full" />
                  <USkeleton class="h-20 w-full" />
                  <USkeleton class="h-36 w-full" />
                </div>
              </div>
            </div>

            <div v-else class="pt-detail-scroll">
              <div class="pt-detail-content">
                <div
                  class="flex flex-col items-center gap-2 rounded-lg border border-dashed border-default px-4 py-16 text-center"
                >
                  <UIcon name="i-lucide-mouse-pointer-click" class="size-8 text-muted" />
                  <div class="text-sm font-medium text-default">{{ t('translate.empty.title') }}</div>
                  <p class="max-w-md text-sm text-muted">
                    {{ t('translate.empty.description') }}
                  </p>
                </div>
              </div>
            </div>
          </div>
        </div>

        <TranslateConfirmDialog
          v-if="pendingConfirm"
          :open="true"
          :title="pendingConfirm.title"
          :description="pendingConfirm.description"
          :detail="pendingConfirm.detail"
          :secondary-detail="pendingConfirm.secondaryDetail"
          :confirm-label="pendingConfirm.confirmLabel"
          :confirm-color="pendingConfirm.confirmColor"
          :loading="confirming"
          @update:open="handleConfirmOpen"
          @confirm="confirmPending"
        />
      </div>
    </template>
  </UDashboardPanel>
</template>

<script setup lang="ts">
import type { UnitWorkspace } from '~/types/api'
import { useI18n } from '~/i18n'
import { useTranslateWorkspace } from '~/composables/useTranslateWorkspace'
import TranslateFilterMenu from '~/components/translate/FilterMenu.vue'
import TranslateConfirmDialog from '~/components/translate/ConfirmDialog.vue'
import TranslateUnitListPanel from '~/components/translate/UnitListPanel.vue'
import TranslateUnitDetailHeader from '~/components/translate/UnitDetailHeader.vue'
import TranslateConflictCard from '~/components/translate/ConflictCard.vue'
import TranslateSourceTextCard from '~/components/translate/SourceTextCard.vue'
import TranslateReferenceTextCard from '~/components/translate/ReferenceTextCard.vue'
import TranslateTargetTranslationCard from '~/components/translate/TargetTranslationCard.vue'
import TranslateGlossaryMatchesCard from '~/components/translate/GlossaryMatchesCard.vue'
import TranslateAnnouncementsCard from '~/components/translate/AnnouncementsCard.vue'
import TranslateFinalizationHistoryCard from '~/components/translate/FinalizationHistoryCard.vue'

definePageMeta({ layout: 'dashboard' })

const route = useRoute()
const { t } = useI18n()

const {
  projectId,
  componentId,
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
  loadingMore,
  selectedUnitId,
  pinnedItem,
  selectedNote,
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
  submitError,
  submitNotice,
  navigating,
  editorFocusSignal,
  filterOpen,
  countsReady,
  countsLoading,
  countsError,
  totalCount,
  hasActiveFilters,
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
  retryCounts,
  submitSuggestion,
  toggleVote,
  requestWithdrawSuggestion,
  requestFinalizeSuggestion,
  requestRevokeFinal,
  requestResolveConflict,
  confirmPending,
  cancelConfirm
} = await useTranslateWorkspace()

const projectPath = computed(() => `/projects/${projectId.value}`)
const componentPath = computed(
  () => `/projects/${projectId.value}/components/${componentId.value}`
)

const mobilePane = ref<'list' | 'detail'>(route.query.unit ? 'detail' : 'list')
const targetCardRef = ref<{
  insertText: (text: string) => void
  focusEditor: () => Promise<void>
} | null>(null)

const visibleDetail = computed<UnitWorkspace | null>(() => {
  const candidate = detail.value
  if (!candidate) return null
  if (selectedUnitId.value !== candidate.unit.id) return null
  if (targetLocale.value !== candidate.targetLocale) return null
  if (componentId.value !== candidate.unit.componentId) return null
  return candidate
})

watch([selectedUnitId, listLoading], ([unitId, loading]) => {
  if (!unitId && !loading) mobilePane.value = 'list'
})

function prefersInlineFocus(): boolean {
  return (
    typeof window !== 'undefined' &&
    window.matchMedia('(hover: hover) and (pointer: fine)').matches
  )
}

async function handleSelectUnit(unitId: string) {
  mobilePane.value = 'detail'
  const moved = await selectUnit(unitId)
  if (moved && prefersInlineFocus()) {
    editorFocusSignal.value++
  }
}

watch(
  editorFocusSignal,
  () => {
    void nextTick(() => targetCardRef.value?.focusEditor())
  },
  { flush: 'post' }
)

async function handleNext() {
  const moved = await goNext()
  if (moved) mobilePane.value = 'detail'
}

async function handlePrev() {
  const moved = await goPrev()
  if (moved) mobilePane.value = 'detail'
}

function insertGlossaryText(text: string) {
  targetCardRef.value?.insertText(text)
}

function handleConfirmOpen(open: boolean) {
  if (!open) cancelConfirm()
}
</script>
