import { computed, ref } from 'vue'
import { enUS } from './messages/en-US'
import { zhCN } from './messages/zh-CN'

export type AppLocale = 'zh-CN' | 'en-US'

const STORAGE_KEY = 'pt.locale'

const messages: Record<AppLocale, unknown> = {
  'zh-CN': zhCN,
  'en-US': enUS
}

function detectLocale(): AppLocale {
  if (typeof window === 'undefined') return 'zh-CN'
  try {
    const stored = window.localStorage.getItem(STORAGE_KEY)
    if (stored === 'zh-CN' || stored === 'en-US') return stored
  } catch {
    // Storage can be unavailable in private contexts; fall back to the browser language.
  }
  const language = window.navigator.language?.toLowerCase() ?? ''
  return language.startsWith('zh') ? 'zh-CN' : 'en-US'
}

export const locale = ref<AppLocale>(detectLocale())

function resolveMessage(tree: unknown, key: string): string | undefined {
  let current: unknown = tree
  for (const part of key.split('.')) {
    if (
      current !== null &&
      typeof current === 'object' &&
      Object.prototype.hasOwnProperty.call(current, part)
    ) {
      current = (current as Record<string, unknown>)[part]
    } else {
      return undefined
    }
  }
  return typeof current === 'string' ? current : undefined
}

export function te(key: string): boolean {
  return (
    resolveMessage(messages[locale.value], key) !== undefined ||
    resolveMessage(messages['zh-CN'], key) !== undefined
  )
}

export function t(key: string, params?: Record<string, string | number>): string {
  const template =
    resolveMessage(messages[locale.value], key) ??
    resolveMessage(messages['zh-CN'], key) ??
    key
  if (!params) return template
  return template.replace(/\{(\w+)\}/g, (match, name: string) => {
    const value = params[name]
    return value === undefined ? match : String(value)
  })
}

export function setLocale(next: AppLocale) {
  locale.value = next
  if (typeof window !== 'undefined') {
    try {
      window.localStorage.setItem(STORAGE_KEY, next)
    } catch {
      // Ignore storage quota or privacy failures.
    }
    document.documentElement.lang = next
  }
}

if (typeof window !== 'undefined') {
  document.documentElement.lang = locale.value
}

export const localeOptions = computed<{ label: string; value: AppLocale }[]>(() => [
  { label: '简体中文', value: 'zh-CN' },
  { label: 'English', value: 'en-US' }
])

export function useI18n() {
  return { locale, localeOptions, t, te, setLocale }
}
