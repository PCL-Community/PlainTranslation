<template>
  <section class="space-y-3 border-t border-default pt-4">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex min-w-0 flex-wrap items-center gap-1.5">
        <h3 class="text-sm font-semibold text-highlighted">{{ t('translate.round.title') }}</h3>
        <UBadge :color="round.mode === 'vote' ? 'info' : 'neutral'" variant="subtle" size="sm">
          {{ round.mode === 'vote' ? t('translate.round.modeVote') : t('translate.round.modeManual') }}
        </UBadge>
        <UBadge :color="round.state === 'open' ? 'success' : 'warning'" variant="subtle" size="sm">
          {{ roundStateLabel(round.state) }}
        </UBadge>
      </div>
      <div class="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted">
        <span v-if="round.mode === 'vote' && round.closesAt">
          {{ t('translate.round.closesAt', { date: formatDate(round.closesAt) }) }}
        </span>
        <span>{{ t('translate.round.minVotes', { count: round.minVotes }) }}</span>
        <span>
          {{ t('translate.round.minParticipants', { count: round.minParticipants, current: round.participants }) }}
        </span>
      </div>
    </div>

    <UAlert
      v-if="round.state === 'manual_review'"
      color="warning"
      variant="subtle"
      icon="i-lucide-gavel"
      :title="t('translate.round.manualReviewTitle')"
      :description="t('translate.round.manualReviewDescription')"
    />
    <UAlert
      v-else-if="!roundVotingOpen"
      color="warning"
      variant="subtle"
      icon="i-lucide-clock"
      :title="t('translate.round.votingClosedTitle')"
      :description="t('translate.round.votingClosedDescription')"
    />

    <p v-if="round.suggestions.length === 0" class="text-sm text-muted">
      {{ t('translate.round.empty') }}
    </p>

    <div
      v-for="suggestion in round.suggestions"
      :key="suggestion.id"
      class="space-y-2.5 rounded-lg border border-default p-3 transition-colors"
      :class="suggestion.myVote ? 'border-primary/40 bg-primary/5' : ''"
    >
      <div class="flex flex-wrap items-start justify-between gap-2">
        <div class="flex flex-wrap items-center gap-1.5 text-xs">
          <span class="font-medium text-default">
            {{ suggestion.author.displayName || suggestion.author.githubLogin }}
          </span>
          <span class="text-muted">@{{ suggestion.author.githubLogin }}</span>
          <UBadge v-if="suggestion.myVote" color="primary" variant="subtle" size="sm">
            {{ t('translate.round.myVote') }}
          </UBadge>
          <UBadge v-if="suggestion.isMine" color="info" variant="subtle" size="sm">
            {{ t('translate.round.mySuggestion') }}
          </UBadge>
          <UBadge v-if="suggestion.withdrawnAt" color="neutral" variant="subtle" size="sm">
            {{ t('translate.round.withdrawn') }}
          </UBadge>
          <UBadge v-if="suggestion.invalidatedAt" color="error" variant="subtle" size="sm">
            {{ t('translate.round.invalidated') }}
          </UBadge>
        </div>
        <UBadge color="primary" variant="subtle" size="sm">
          {{ t('translate.round.voteCount', { count: suggestion.voteCount }) }}
        </UBadge>
      </div>

      <div class="pt-code text-sm text-default">{{ suggestion.text }}</div>

      <div class="flex flex-wrap items-center gap-1.5">
        <UButton
          v-if="!suggestion.isMine && (suggestion.canVote || suggestion.myVote)"
          :label="suggestion.myVote ? t('translate.round.withdrawVote') : t('translate.round.vote')"
          :icon="suggestion.myVote ? 'i-lucide-x' : 'i-lucide-thumbs-up'"
          :color="suggestion.myVote ? 'neutral' : 'primary'"
          :variant="suggestion.myVote ? 'subtle' : 'solid'"
          size="xs"
          :disabled="!suggestion.canVote || actionBusy !== null"
          :loading="actionBusy === `vote-${suggestion.id}`"
          @click="emit('toggleVote', suggestion.id, suggestion.myVote)"
        />
        <UButton
          v-if="suggestion.canWithdraw"
          :label="t('translate.round.withdrawSuggestion')"
          icon="i-lucide-undo-2"
          color="neutral"
          variant="ghost"
          size="xs"
          :disabled="actionBusy !== null"
          :loading="actionBusy === `withdraw-${suggestion.id}`"
          @click="emit('withdrawSuggestion', suggestion)"
        />
        <UButton
          v-if="round.canFinalize && !suggestion.withdrawnAt && !suggestion.invalidatedAt"
          :label="t('translate.round.finalizeSuggestion')"
          icon="i-lucide-badge-check"
          color="success"
          variant="subtle"
          size="xs"
          :disabled="actionBusy !== null"
          :loading="actionBusy === `finalize-${suggestion.id}`"
          @click="emit('finalizeSuggestion', suggestion)"
        />
        <span class="ml-auto text-[11px] text-muted">{{ formatDate(suggestion.createdAt) }}</span>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import type { SuggestionInfo, UnitWorkspace } from '~/types/api'
import { useI18n } from '~/i18n'
import { formatDate } from '~/utils/conditions'

const props = defineProps<{
  detail: UnitWorkspace
  actionBusy: string | null
  roundVotingOpen: boolean
}>()

const round = computed(() => props.detail.round!)

const emit = defineEmits<{
  toggleVote: [suggestionId: string, currentlyVoted: boolean]
  withdrawSuggestion: [suggestion: SuggestionInfo]
  finalizeSuggestion: [suggestion: SuggestionInfo]
}>()

const { t } = useI18n()

function roundStateLabel(state: string): string {
  if (state === 'open') return t('translate.round.stateOpen')
  if (state === 'manual_review') return t('translate.round.stateManualReview')
  return state
}
</script>
