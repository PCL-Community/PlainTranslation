<template>
  <UCard class="lg:col-span-2 2xl:col-span-1">
    <template #header>
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <h2 class="text-sm font-semibold text-default">目标语言与建议</h2>
          <UBadge color="primary" variant="outline" size="sm">{{ detail.targetLocale }}</UBadge>
        </div>
        <UBadge :color="unitStatusColor(detail.status)" variant="subtle" size="sm">{{ unitStatusLabel(detail.status) }}</UBadge>
      </div>
    </template>

    <div class="space-y-5">
      <section class="space-y-1.5">
        <h3 class="text-xs font-semibold uppercase tracking-wide text-muted">仓库当前译文</h3>
        <div v-if="detail.repo?.text" class="pt-code rounded-lg bg-elevated p-3 text-sm text-default">{{ detail.repo.text }}</div>
        <div v-else class="rounded-lg border border-dashed border-default p-3 text-sm text-muted">
          {{ detail.repo?.isFallback ? '仓库文件当前仅含源文回退内容，尚无正式译文。' : '仓库中尚无该 key 的正式译文。' }}
        </div>
      </section>

      <section v-if="detail.final" class="space-y-2">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="text-xs font-semibold uppercase tracking-wide text-muted">平台定稿</h3>
          <div class="flex flex-wrap items-center gap-1.5">
            <UBadge color="success" variant="subtle" size="sm">{{ detail.final.method === 'vote' ? '票数定稿' : '人工定稿' }}</UBadge>
            <UBadge v-if="detail.final.stale" color="warning" variant="subtle" size="sm">原文已变更</UBadge>
            <UBadge v-if="detail.final.pushedAt" color="success" variant="subtle" size="sm">已推送</UBadge>
            <UBadge v-else-if="!detail.final.stale" color="warning" variant="subtle" size="sm">待推送</UBadge>
          </div>
        </div>
        <div class="pt-code rounded-lg border border-default bg-default p-3 text-sm text-default">{{ detail.final.text }}</div>
        <div class="flex flex-wrap items-center gap-2 text-xs text-muted">
          <span>定稿于 {{ formatDate(detail.final.createdAt) }}</span>
          <span v-if="detail.final.pushedAt"> · 推送于 {{ formatDate(detail.final.pushedAt) }}</span>
          <UButton
            v-if="detail.capabilities.canReview"
            size="xs"
            color="error"
            variant="ghost"
            label="撤回定稿"
            :disabled="actionBusy !== null"
            @click="revokeFinal(detail.final.id)"
          />
        </div>
      </section>

      <TranslateRoundSuggestionsSection
        v-model="suggestionText"
        :detail="detail"
        :action-busy="actionBusy"
        :submitting-suggestion="submittingSuggestion"
        :can-add-suggestion="canAddSuggestion"
        :round-voting-open="roundVotingOpen"
        :round-creation-hint="roundCreationHint"
        @submit-suggestion="submitSuggestion"
        @toggle-vote="toggleVote"
        @withdraw-suggestion="withdrawSuggestion"
        @finalize-suggestion="finalizeSuggestion"
      />
    </div>
  </UCard>
</template>

<script setup lang="ts">
import type { UnitWorkspace } from '~/types/api'
import { formatDate, unitStatusColor, unitStatusLabel } from '~/utils/conditions'
import TranslateRoundSuggestionsSection from '~/components/translate/RoundSuggestionsSection.vue'

defineProps<{
  detail: UnitWorkspace
  actionBusy: string | null
  submittingSuggestion: boolean
  canAddSuggestion: boolean
  roundVotingOpen: boolean
  roundCreationHint: string
}>()

const suggestionText = defineModel<string>({ default: '' })

const emit = defineEmits<{
  revokeFinal: [finalizationId: string]
  submitSuggestion: []
  toggleVote: [suggestionId: string, currentlyVoted: boolean]
  withdrawSuggestion: [suggestionId: string]
  finalizeSuggestion: [suggestionId: string]
}>()

function revokeFinal(finalizationId: string) {
  emit('revokeFinal', finalizationId)
}

function submitSuggestion() {
  emit('submitSuggestion')
}

function toggleVote(suggestionId: string, currentlyVoted: boolean) {
  emit('toggleVote', suggestionId, currentlyVoted)
}

function withdrawSuggestion(suggestionId: string) {
  emit('withdrawSuggestion', suggestionId)
}

function finalizeSuggestion(suggestionId: string) {
  emit('finalizeSuggestion', suggestionId)
}
</script>
