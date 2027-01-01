<template>
  <section class="space-y-3">
    <template v-if="detail.round">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 class="text-xs font-semibold uppercase tracking-wide text-muted">当前轮次</h3>
          <div class="mt-1 flex flex-wrap items-center gap-1.5 text-xs text-muted">
            <UBadge :color="detail.round.mode === 'vote' ? 'info' : 'neutral'" variant="subtle" size="sm">
              {{ detail.round.mode === 'vote' ? '投票定稿' : '人工定稿' }}
            </UBadge>
            <UBadge :color="detail.round.state === 'open' ? 'success' : 'warning'" variant="subtle" size="sm">
              {{ roundStateLabel(detail.round.state) }}
            </UBadge>
            <span v-if="detail.round.mode === 'vote'">截止 {{ formatDate(detail.round.closesAt) }}</span>
            <span>最高票至少 {{ detail.round.minVotes }} 票 · 参与至少 {{ detail.round.minParticipants }} 人（当前 {{ detail.round.participants }}）</span>
          </div>
        </div>
      </div>

      <UAlert
        v-if="detail.round.state === 'manual_review'"
        color="warning"
        variant="subtle"
        icon="i-lucide-gavel"
        title="轮次已截止，等待评审处理"
        description="平票或未达到票数门槛，评审者可直接采纳一条建议定稿。"
      />
      <UAlert
        v-else-if="!roundVotingOpen"
        color="warning"
        variant="subtle"
        icon="i-lucide-clock"
        title="投票时间已到"
        description="等待同步器结算该轮次；若长时间未处理，请稍后刷新。"
      />

      <div v-if="detail.round.suggestions.length === 0" class="text-sm text-muted">这个轮次还没有建议。</div>
      <div v-for="suggestion in detail.round.suggestions" :key="suggestion.id" class="space-y-2 rounded-lg border border-default p-3">
        <div class="flex flex-wrap items-start justify-between gap-2">
          <div class="flex flex-wrap items-center gap-1.5 text-xs">
            <span class="font-medium text-default">{{ suggestion.author.displayName || suggestion.author.githubLogin }}</span>
            <span class="text-muted">@{{ suggestion.author.githubLogin }}</span>
            <UBadge v-if="suggestion.myVote" color="primary" variant="subtle" size="sm">已投</UBadge>
            <UBadge v-if="suggestion.isMine" color="info" variant="subtle" size="sm">我的建议</UBadge>
            <UBadge v-if="suggestion.withdrawnAt" color="neutral" variant="subtle" size="sm">已撤回</UBadge>
            <UBadge v-if="suggestion.invalidatedAt" color="error" variant="subtle" size="sm">已作废</UBadge>
          </div>
          <UBadge color="primary" variant="subtle">{{ suggestion.voteCount }} 票</UBadge>
        </div>
        <div class="pt-code text-sm text-default">{{ suggestion.text }}</div>
        <div class="flex flex-wrap items-center gap-2">
          <UButton
            v-if="!suggestion.isMine && (suggestion.canVote || suggestion.myVote)"
            :label="suggestion.myVote ? '撤回投票' : '投票'"
            :icon="suggestion.myVote ? 'i-lucide-x' : 'i-lucide-thumbs-up'"
            :color="suggestion.myVote ? 'neutral' : 'primary'"
            :variant="suggestion.myVote ? 'subtle' : 'solid'"
            size="xs"
            :disabled="!suggestion.canVote || actionBusy !== null"
            :loading="actionBusy === `vote-${suggestion.id}`"
            @click="toggleVote(suggestion.id, suggestion.myVote)"
          />
          <UButton
            v-if="suggestion.canWithdraw"
            label="撤回建议"
            icon="i-lucide-undo-2"
            color="neutral"
            variant="ghost"
            size="xs"
            :disabled="actionBusy !== null"
            @click="withdrawSuggestion(suggestion.id)"
          />
          <UButton
            v-if="detail.round.canFinalize && !suggestion.withdrawnAt && !suggestion.invalidatedAt"
            label="采纳并定稿"
            icon="i-lucide-badge-check"
            color="success"
            variant="subtle"
            size="xs"
            :disabled="actionBusy !== null"
            :loading="actionBusy === `finalize-${suggestion.id}`"
            @click="finalizeSuggestion(suggestion.id)"
          />
          <span class="ml-auto text-xs text-muted">{{ formatDate(suggestion.createdAt) }}</span>
        </div>
      </div>
    </template>

    <template v-if="detail.unit.sourceStatus === 'active'">
      <div v-if="canAddSuggestion" class="space-y-2 rounded-lg border border-dashed border-default p-3">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <label class="text-sm font-medium text-default" for="suggestion-editor">
            {{ detail.round ? '提交新的译文建议' : '提交第一条建议' }}
          </label>
          <span v-if="!detail.unit.preserveSpace" class="text-xs text-muted">该节点未启用 xml:space="preserve"，只能使用单行和单个内部空格</span>
        </div>
        <UTextarea
          id="suggestion-editor"
          v-model="suggestionText"
          :rows="4"
          class="w-full"
          placeholder="输入纯文本译文，不要包含 XAML 标签或标记扩展"
          maxlength="20000"
        />
        <div class="flex flex-wrap items-center justify-between gap-2">
          <span class="text-xs text-muted">
            {{ detail.round ? '建议提交后不可修改，可撤回后重新提交。' : roundCreationHint }}
          </span>
          <UButton
            icon="i-lucide-send"
            label="提交建议"
            :loading="submittingSuggestion"
            :disabled="!suggestionText.trim() || actionBusy !== null"
            @click="submitSuggestion"
          />
        </div>
      </div>
      <UAlert
        v-else-if="!detail.round"
        color="neutral"
        variant="subtle"
        icon="i-lucide-lock"
        title="当前不能提交建议"
        description="你没有该项目的建议权限，或项目未开启该目标语言。"
      />
    </template>
    <UAlert
      v-else
      color="warning"
      variant="subtle"
      icon="i-lucide-circle-slash"
      title="源文已不存在"
      description="该条目在源文件中已被删除或重命名，只能查看历史，不能继续建议或定稿。"
    />
  </section>
</template>

<script setup lang="ts">
import type { UnitWorkspace } from '~/types/api'
import { formatDate } from '~/utils/conditions'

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
  submitSuggestion: []
  toggleVote: [suggestionId: string, currentlyVoted: boolean]
  withdrawSuggestion: [suggestionId: string]
  finalizeSuggestion: [suggestionId: string]
}>()

function roundStateLabel(state: string): string {
  if (state === 'open') return '进行中'
  if (state === 'manual_review') return '人工复核'
  return state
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
