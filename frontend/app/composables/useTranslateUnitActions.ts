import type { Ref } from 'vue'
import type { UnitWorkspace } from '~/types/api'
import { errorMessage } from '~/utils/api-error'

export interface TranslateUnitActionsOptions {
  detail: Ref<UnitWorkspace | null>
  targetLocale: Ref<string>
  suggestionText: Ref<string>
  actionBusy: Ref<string | null>
  submittingSuggestion: Ref<boolean>
  refreshAfterMutation: () => Promise<void>
}

export function useTranslateUnitActions(options: TranslateUnitActionsOptions) {
  const api = useApi()
  const toast = useToast()

  const {
    detail,
    targetLocale,
    suggestionText,
    actionBusy,
    submittingSuggestion,
    refreshAfterMutation
  } = options

  async function submitSuggestion() {
    const d = detail.value
    if (!d) return
    if (!suggestionText.value.trim()) {
      toast.add({ title: '译文建议不能为空', color: 'warning', icon: 'i-lucide-triangle-alert' })
      return
    }
    submittingSuggestion.value = true
    try {
      await api.post(`/api/v1/units/${d.unit.id}/suggestions`, {
        targetLocale: targetLocale.value,
        text: suggestionText.value
      })
      suggestionText.value = ''
      toast.add({ title: '建议已提交', color: 'success', icon: 'i-lucide-check' })
      await refreshAfterMutation()
    } catch (err) {
      toast.add({ title: '提交建议失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
    } finally {
      submittingSuggestion.value = false
    }
  }

  async function toggleVote(suggestionId: string, currentlyVoted: boolean) {
    const round = detail.value?.round
    if (!round) return
    const key = `vote-${suggestionId}`
    actionBusy.value = key
    try {
      await api.put(`/api/v1/rounds/${round.id}/vote`, {
        suggestionId: currentlyVoted ? null : suggestionId
      })
      toast.add({ title: currentlyVoted ? '已撤回投票' : '投票成功', color: 'success', icon: 'i-lucide-check' })
      await refreshAfterMutation()
    } catch (err) {
      toast.add({ title: '投票失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
    } finally {
      actionBusy.value = null
    }
  }

  async function withdrawSuggestion(suggestionId: string) {
    if (typeof window !== 'undefined' && !window.confirm('确认撤回这条建议？撤回后该建议不再参与投票统计。')) return
    actionBusy.value = `withdraw-${suggestionId}`
    try {
      await api.post(`/api/v1/suggestions/${suggestionId}/withdraw`, {})
      toast.add({ title: '建议已撤回', color: 'success', icon: 'i-lucide-check' })
      await refreshAfterMutation()
    } catch (err) {
      toast.add({ title: '撤回建议失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
    } finally {
      actionBusy.value = null
    }
  }

  async function finalizeSuggestion(suggestionId: string) {
    const round = detail.value?.round
    if (!round) return
    if (typeof window !== 'undefined' && !window.confirm('确认采纳这条建议作为最终译文？该操作会替代当前定稿并排队推送到仓库。')) return
    actionBusy.value = `finalize-${suggestionId}`
    try {
      await api.post(`/api/v1/rounds/${round.id}/finalize`, { suggestionId })
      toast.add({ title: '已定稿', description: '导出任务已排队，同步器会在后台推送到配置分支。', color: 'success', icon: 'i-lucide-badge-check' })
      await refreshAfterMutation()
    } catch (err) {
      toast.add({ title: '定稿失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
    } finally {
      actionBusy.value = null
    }
  }

  async function revokeFinal(finalizationId: string) {
    if (typeof window !== 'undefined' && !window.confirm('确认撤回当前定稿？已推送到仓库的内容不会被自动回滚。')) return
    actionBusy.value = 'revoke-final'
    try {
      await api.post(`/api/v1/finalizations/${finalizationId}/revoke`, { reason: '评审者在工作台撤回定稿' })
      toast.add({ title: '定稿已撤回', color: 'success', icon: 'i-lucide-check' })
      await refreshAfterMutation()
    } catch (err) {
      toast.add({ title: '撤回定稿失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
    } finally {
      actionBusy.value = null
    }
  }

  async function resolveConflict(resolution: 'acceptRepo' | 'reapplyFinal') {
    const conflict = detail.value?.conflict
    if (!conflict?.id) return
    const label = resolution === 'acceptRepo' ? '接受仓库版本' : '重新应用平台版本'
    if (typeof window !== 'undefined' && !window.confirm(`确认${label}？`)) return
    actionBusy.value = 'resolve-conflict'
    try {
      await api.post(`/api/v1/conflicts/${conflict.id}/resolve`, { resolution })
      toast.add({
        title: resolution === 'acceptRepo' ? '已接受仓库版本' : '已重新应用平台版本',
        color: 'success',
        icon: 'i-lucide-check'
      })
      await refreshAfterMutation()
    } catch (err) {
      toast.add({ title: '解决冲突失败', description: errorMessage(err), color: 'error', icon: 'i-lucide-circle-alert' })
    } finally {
      actionBusy.value = null
    }
  }

  return {
    submitSuggestion,
    toggleVote,
    withdrawSuggestion,
    finalizeSuggestion,
    revokeFinal,
    resolveConflict
  }
}
