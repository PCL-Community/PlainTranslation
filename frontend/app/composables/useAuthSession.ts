import type { SessionPayload } from '~/types/api'
import { resetCsrfToken } from '~/composables/useApi'

export function useAuthSession() {
  const session = useState<SessionPayload | null>('pt-session', () => null)
  const loaded = useState<boolean>('pt-session-loaded', () => false)
  const api = useApi()

  async function load(force = false): Promise<SessionPayload | null> {
    if (!force && loaded.value) return session.value
    try {
      session.value = await api.get<SessionPayload>('/api/v1/session/context')
    } catch {
      session.value = null
    }
    loaded.value = true
    return session.value
  }

  async function refresh(): Promise<SessionPayload | null> {
    loaded.value = false
    return load(true)
  }

  async function logout() {
    try {
      await api.post('/auth/logout', {})
    } catch {
      // The local UI should still clear its session state after a logout attempt.
    }
    resetCsrfToken()
    session.value = null
    loaded.value = false
    await navigateTo('/login')
  }

  return { session, loaded, load, refresh, logout }
}
