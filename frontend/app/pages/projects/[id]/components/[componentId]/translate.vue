<template>
  <UDashboardPanel>
    <template #header>
      <UDashboardNavbar title="翻译工作台">
        <template #leading>
          <UDashboardSidebarCollapse />
        </template>
        <template #right>
          <UButton
            :to="`/projects/${projectId}/components/${componentId}`"
            icon="i-lucide-arrow-left"
            label="部件详情"
            color="neutral"
            variant="ghost"
          />
          <UButton
            :to="`/projects/${projectId}`"
            icon="i-lucide-folder-kanban"
            label="项目"
            color="neutral"
            variant="ghost"
          />
        </template>
      </UDashboardNavbar>

      <UDashboardToolbar v-if="initData">
        <template #left>
          <div class="flex flex-wrap items-center gap-2">
            <USelect
              v-model="targetLocale"
              :items="localeOptions"
              value-key="value"
              class="w-40"
              aria-label="目标语言"
            />
            <USelect
              v-model="statusFilter"
              :items="statusOptions"
              value-key="value"
              class="w-44"
              aria-label="条目状态"
            />
            <UInput
              v-model="searchInput"
              icon="i-lucide-search"
              placeholder="搜索 key 或原文"
              class="w-56"
              aria-label="搜索条目"
            />
          </div>
        </template>
        <template #right>
          <div v-if="headerLabel" class="hidden text-sm text-muted xl:block">
            {{ headerLabel }}
          </div>
        </template>
      </UDashboardToolbar>
    </template>

    <template #body>
      <UAlert
        v-if="initError"
        color="error"
        variant="subtle"
        icon="i-lucide-circle-alert"
        title="无法打开翻译工作台"
        :description="initError"
      >
        <template #actions>
          <UButton :to="`/projects/${projectId}`" label="返回项目" color="error" variant="subtle" />
        </template>
      </UAlert>

      <div v-else-if="initial" class="pt-workspace-grid">
        <TranslateUnitListPanel
          :items="items"
          :selected-unit-id="selectedUnitId"
          :list-loading="listLoading"
          :next-cursor="nextCursor"
          @select="selectUnit"
          @reload="reloadFirstPage"
          @load-more="loadMore"
        />

        <div class="min-w-0 space-y-4">
          <UCard v-if="!selectedUnitId">
            <div class="flex flex-col items-center gap-2 py-10 text-center">
              <UIcon name="i-lucide-mouse-pointer-click" class="size-8 text-muted" />
              <div class="text-sm font-medium text-default">从左侧选择一个条目开始翻译</div>
              <p class="text-sm text-muted">工作台会并排展示原文、参考语言和目标语言的建议与投票情况。</p>
            </div>
          </UCard>

          <UAlert
            v-else-if="detailError"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            title="无法加载条目"
            :description="detailError"
          >
            <template #actions>
              <UButton label="重试" color="error" variant="subtle" @click="refreshDetail()" />
            </template>
          </UAlert>

          <UCard v-else-if="detailLoading && !detail">
            <div class="space-y-3">
              <USkeleton class="h-5 w-52" />
              <USkeleton class="h-24 w-full" />
              <USkeleton class="h-24 w-full" />
            </div>
          </UCard>

          <template v-else-if="detail">
            <TranslateUnitDetailHeader :detail="detail" />

            <TranslateConflictCard
              v-if="detail.conflict"
              :conflict="detail.conflict"
              :final-text="detail.final?.text ?? null"
              :can-review="detail.capabilities.canReview"
              :action-busy="actionBusy"
              @resolve="resolveConflict"
            />

            <div class="grid gap-4 lg:grid-cols-2 2xl:grid-cols-3">
              <TranslateSourceTextCard
                :source-locale="detail.sourceLocale"
                :source-text="detail.unit.sourceText"
              />
              <TranslateReferenceTextCard
                :reference-locale="detail.referenceLocale"
                :reference="detail.reference"
              />
              <TranslateTargetTranslationCard
                v-model="suggestionText"
                :detail="detail"
                :action-busy="actionBusy"
                :submitting-suggestion="submittingSuggestion"
                :can-add-suggestion="canAddSuggestion"
                :round-voting-open="roundVotingOpen"
                :round-creation-hint="roundCreationHint"
                @revoke-final="revokeFinal"
                @submit-suggestion="submitSuggestion"
                @toggle-vote="toggleVote"
                @withdraw-suggestion="withdrawSuggestion"
                @finalize-suggestion="finalizeSuggestion"
              />
            </div>

            <div class="grid gap-4 lg:grid-cols-2">
              <TranslateGlossaryMatchesCard
                :glossary="detail.glossary"
                :target-locale="detail.targetLocale"
              />
              <TranslateAnnouncementsCard :announcements="detail.announcements" />
            </div>

            <TranslateFinalizationHistoryCard
              v-if="detail.history.length > 0"
              :history="detail.history"
            />
          </template>
        </div>
      </div>
    </template>
  </UDashboardPanel>
</template>

<script setup lang="ts">
import { useTranslateWorkspace } from '~/composables/useTranslateWorkspace'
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

const {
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
} = await useTranslateWorkspace()
</script>
