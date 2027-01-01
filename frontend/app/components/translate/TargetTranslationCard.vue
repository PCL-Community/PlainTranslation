<template>
  <section class="pt-surface-section space-y-4">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex min-w-0 flex-wrap items-center gap-2">
        <h2 class="text-sm font-semibold text-highlighted">{{ t('translate.target.title') }}</h2>
        <UBadge color="primary" variant="outline" size="sm">{{ detail.targetLocale }}</UBadge>
      </div>
      <span class="text-xs text-muted">{{ t('translate.target.immutableHint') }}</span>
    </div>

    <section v-if="detail.unit.sourceStatus === 'active'" class="space-y-3">
      <template v-if="canAddSuggestion">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <label for="suggestion-editor" class="text-sm font-medium text-default">
            {{ detail.round ? t('translate.target.newSuggestion') : t('translate.target.firstSuggestion') }}
          </label>
          <span v-if="!detail.unit.preserveSpace" class="text-xs text-muted">
            {{ t('translate.target.preserveSpaceHint') }}
          </span>
        </div>

        <UTextarea
          id="suggestion-editor"
          ref="editorRef"
          v-model="suggestionText"
          :rows="4"
          :maxrows="12"
          autoresize
          class="w-full"
          :placeholder="t('translate.target.placeholder')"
          :aria-invalid="!!validationError || undefined"
          aria-describedby="suggestion-editor-help"
          @keydown="onEditorKeydown"
        />

        <div id="suggestion-editor-help" class="space-y-2">
          <p v-if="validationError" class="text-xs text-error">{{ validationError }}</p>
          <p v-if="submitError" class="flex items-start gap-1.5 text-xs text-error">
            <UIcon name="i-lucide-circle-alert" class="mt-0.5 size-3.5 shrink-0" />
            <span>{{ submitError }}</span>
          </p>
          <p v-if="submitNotice" class="flex items-start gap-1.5 text-xs text-success">
            <UIcon name="i-lucide-circle-check" class="mt-0.5 size-3.5 shrink-0" />
            <span>{{ submitNotice }}</span>
          </p>
          <p class="text-xs text-muted">
            {{ detail.round ? t('translate.target.helpRound') : roundCreationHint }}
          </p>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
          <div class="min-w-0 space-y-0.5 text-[11px] text-muted">
            <div class="flex flex-wrap items-center gap-x-2 gap-y-0.5">
              <span>{{ t('translate.target.charCount', { count: textLength }) }}</span>
              <span aria-hidden="true">·</span>
              <span>{{ t('translate.target.shortcutContinue') }}</span>
              <span aria-hidden="true">·</span>
              <span>{{ t('translate.target.shortcutStay') }}</span>
            </div>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <UButton
              :label="t('translate.target.submit')"
              icon="i-lucide-check"
              color="neutral"
              variant="subtle"
              :loading="submittingMode === 'stay'"
              :disabled="!canSubmit || submittingMode !== null"
              :title="t('translate.target.submitTitle')"
              @click="emit('submitSuggestion', 'stay')"
            />
            <UButton
              :label="t('translate.target.submitContinue')"
              icon="i-lucide-arrow-right"
              color="primary"
              :loading="submittingMode === 'continue'"
              :disabled="!canSubmit || submittingMode !== null"
              :title="t('translate.target.submitContinueTitle')"
              @click="emit('submitSuggestion', 'continue')"
            />
          </div>
        </div>
      </template>

      <UAlert
        v-else
        color="neutral"
        variant="subtle"
        icon="i-lucide-lock"
        :title="t('translate.target.cannotSubmitTitle')"
        :description="t('translate.target.cannotSubmitDescription')"
      />
    </section>

    <UAlert
      v-else
      color="warning"
      variant="subtle"
      icon="i-lucide-circle-slash"
      :title="t('translate.target.sourceMissingTitle')"
      :description="t('translate.target.sourceMissingDescription')"
    />

    <div class="grid gap-3 border-t border-default pt-4 sm:grid-cols-2">
      <section class="space-y-1.5">
        <h3 class="text-xs font-semibold uppercase tracking-wide text-muted">
          {{ t('translate.target.repoCurrent') }}
        </h3>
        <div v-if="detail.repo?.text" class="pt-code rounded-lg bg-elevated p-3 text-sm text-default">
          {{ detail.repo.text }}
        </div>
        <div v-else class="rounded-lg border border-dashed border-default p-3 text-sm text-muted">
          {{ detail.repo?.isFallback ? t('translate.target.repoFallback') : t('translate.target.repoEmpty') }}
        </div>
      </section>

      <section class="space-y-2">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="text-xs font-semibold uppercase tracking-wide text-muted">
            {{ t('translate.target.platformFinal') }}
          </h3>
          <div v-if="detail.final" class="flex flex-wrap items-center gap-1.5">
            <UBadge color="success" variant="subtle" size="sm">
              {{
                detail.final.method === 'vote'
                  ? t('translate.target.finalMethodVote')
                  : t('translate.target.finalMethodManual')
              }}
            </UBadge>
            <UBadge v-if="detail.final.stale" color="warning" variant="subtle" size="sm">
              {{ t('translate.target.finalStale') }}
            </UBadge>
            <UBadge v-if="detail.final.pushedAt" color="success" variant="subtle" size="sm">
              {{ t('translate.target.finalPushed') }}
            </UBadge>
            <UBadge v-else-if="!detail.final.stale" color="warning" variant="subtle" size="sm">
              {{ t('translate.target.finalPendingPush') }}
            </UBadge>
          </div>
        </div>

        <template v-if="detail.final">
          <div class="pt-code rounded-lg border border-default bg-default p-3 text-sm text-default">
            {{ detail.final.text }}
          </div>
          <div class="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted">
            <span>{{ t('translate.target.finalizedAt', { date: formatDate(detail.final.createdAt) }) }}</span>
            <span v-if="detail.final.pushedAt">
              · {{ t('translate.target.pushedAt', { date: formatDate(detail.final.pushedAt) }) }}
            </span>
            <UButton
              v-if="detail.capabilities.canReview"
              size="xs"
              color="error"
              variant="ghost"
              :label="t('translate.target.revokeFinal')"
              :disabled="actionBusy !== null"
              :loading="actionBusy === 'revoke-final'"
              @click="emit('requestRevokeFinal')"
            />
          </div>
        </template>
        <div v-else class="rounded-lg border border-dashed border-default p-3 text-sm text-muted">
          {{ t('translate.target.noFinal') }}
        </div>
      </section>
    </div>

    <TranslateRoundSuggestionsSection
      v-if="detail.round"
      :detail="detail"
      :action-busy="actionBusy"
      :round-voting-open="roundVotingOpen"
      @toggle-vote="forwardToggleVote"
      @withdraw-suggestion="forwardWithdrawSuggestion"
      @finalize-suggestion="forwardFinalizeSuggestion"
    />
  </section>
</template>

<script setup lang="ts">
import type { SuggestionInfo, UnitWorkspace } from '~/types/api'
import { useI18n } from '~/i18n'
import { formatDate } from '~/utils/conditions'
import TranslateRoundSuggestionsSection from '~/components/translate/RoundSuggestionsSection.vue'

type SubmitMode = 'stay' | 'continue'

interface EditorExposed {
  textareaRef?: HTMLTextAreaElement | { value?: HTMLTextAreaElement }
}

const props = defineProps<{
  detail: UnitWorkspace
  submittingMode: SubmitMode | null
  canAddSuggestion: boolean
  canSubmit: boolean
  validationError: string
  submitError: string
  submitNotice: string
  actionBusy: string | null
  roundVotingOpen: boolean
  roundCreationHint: string
  editorFocusSignal: number
}>()

const emit = defineEmits<{
  submitSuggestion: [mode: SubmitMode]
  toggleVote: [suggestionId: string, currentlyVoted: boolean]
  requestWithdrawSuggestion: [suggestion: SuggestionInfo]
  requestFinalizeSuggestion: [suggestion: SuggestionInfo]
  requestRevokeFinal: []
}>()

const { t } = useI18n()

function forwardToggleVote(suggestionId: string, currentlyVoted: boolean) {
  emit('toggleVote', suggestionId, currentlyVoted)
}

function forwardWithdrawSuggestion(suggestion: SuggestionInfo) {
  emit('requestWithdrawSuggestion', suggestion)
}

function forwardFinalizeSuggestion(suggestion: SuggestionInfo) {
  emit('requestFinalizeSuggestion', suggestion)
}

const suggestionText = defineModel<string>({ default: '' })

const editorRef = ref<EditorExposed | null>(null)

const textLength = computed(
  () => [...suggestionText.value.replace(/\r\n?/g, '\n')].length
)

function getEditorElement(): HTMLTextAreaElement | null {
  const exposed = editorRef.value?.textareaRef
  if (exposed instanceof HTMLTextAreaElement) return exposed
  if (exposed && typeof exposed === 'object' && 'value' in exposed) {
    return exposed.value ?? null
  }
  if (typeof document !== 'undefined') {
    return document.getElementById('suggestion-editor') as HTMLTextAreaElement | null
  }
  return null
}

async function focusEditor() {
  await nextTick()
  const editor = getEditorElement()
  if (!editor) return
  const wasFocused = document.activeElement === editor
  editor.focus()
  if (!wasFocused) {
    const end = editor.value.length
    editor.setSelectionRange(end, end)
  }
}

function onEditorKeydown(event: KeyboardEvent) {
  if (!(event.ctrlKey || event.metaKey) || event.key !== 'Enter') return
  if (event.isComposing || event.repeat) return
  event.preventDefault()
  if (!props.canSubmit || props.submittingMode !== null) return
  emit('submitSuggestion', event.shiftKey ? 'stay' : 'continue')
}

function insertText(text: string) {
  if (!props.canAddSuggestion) return
  const element = getEditorElement()
  const current = suggestionText.value
  const start = element?.selectionStart ?? current.length
  const end = element?.selectionEnd ?? current.length
  const next = current.slice(0, start) + text + current.slice(end)
  suggestionText.value = next
  const caret = start + text.length
  void nextTick(() => {
    const editor = getEditorElement()
    if (!editor) return
    editor.focus()
    editor.setSelectionRange(caret, caret)
  })
}

watch(
  () => props.editorFocusSignal,
  () => {
    void focusEditor()
  }
)

defineExpose({ insertText, focusEditor })
</script>
