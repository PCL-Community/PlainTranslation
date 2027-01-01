import type { UnitWorkspace } from '~/types/api'
import { t } from '~/i18n'

export interface SubmitSuggestionResult {
  suggestionId: string
  roundId: string
}

export function useTranslateUnitActions() {
  const api = useApi()

  function submitSuggestion(unitId: string, targetLocale: string, text: string) {
    return api.post<SubmitSuggestionResult>(`/api/v1/units/${unitId}/suggestions`, {
      targetLocale,
      text
    })
  }

  function vote(roundId: string, suggestionId: string | null) {
    return api.put(`/api/v1/rounds/${roundId}/vote`, {
      suggestionId
    })
  }

  function withdrawSuggestion(suggestionId: string) {
    return api.post(`/api/v1/suggestions/${suggestionId}/withdraw`, {})
  }

  function finalizeSuggestion(roundId: string, suggestionId: string) {
    return api.post(`/api/v1/rounds/${roundId}/finalize`, { suggestionId })
  }

  function revokeFinal(finalizationId: string) {
    return api.post(`/api/v1/finalizations/${finalizationId}/revoke`, {
      reason: t('translate.round.revokeReason')
    })
  }

  function resolveConflict(conflictId: string, resolution: 'acceptRepo' | 'reapplyFinal') {
    return api.post(`/api/v1/conflicts/${conflictId}/resolve`, { resolution })
  }

  return {
    submitSuggestion,
    vote,
    withdrawSuggestion,
    finalizeSuggestion,
    revokeFinal,
    resolveConflict
  }
}

export type TranslateUnitActions = ReturnType<typeof useTranslateUnitActions>

export interface ConfirmRequest {
  kind: 'withdraw' | 'finalize' | 'revokeFinal' | 'resolveConflict'
  title: string
  description: string
  detail?: string
  secondaryDetail?: string
  confirmLabel: string
  confirmColor?: 'primary' | 'error' | 'warning' | 'neutral' | 'success'
  unitId: string
  targetLocale: string
  payload: Record<string, string>
}

export interface UnitMutationSnapshot {
  detail: UnitWorkspace
  unitId: string
  targetLocale: string
}
