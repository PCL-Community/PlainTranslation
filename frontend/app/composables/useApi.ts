import { t } from '~/i18n'
import { ApiClientError } from '~/utils/api-error'

let csrfToken: string | null = null
let csrfPromise: Promise<string> | null = null

export function resetCsrfToken() {
  csrfToken = null
  csrfPromise = null
}

async function ensureCsrfToken(): Promise<string> {
  if (csrfToken) return csrfToken
  if (!csrfPromise) {
    csrfPromise = $fetch<{ data: { csrfToken: string } }>('/api/v1/session', {
      credentials: 'include'
    })
      .then((res) => {
        csrfToken = res.data.csrfToken
        return csrfToken
      })
      .finally(() => {
        csrfPromise = null
      })
  }
  return csrfPromise
}

function newIdempotencyKey(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID()
  }
  return `idem-${Date.now()}-${Math.random().toString(36).slice(2)}`
}

function normalizeError(err: unknown): ApiClientError {
  const candidate = err as {
    data?: { error?: { code?: string; message?: string } }
    statusCode?: number
    status?: number
    statusMessage?: string
    message?: string
  }
  const apiError = candidate?.data?.error
  const status = candidate?.statusCode || candidate?.status
  return new ApiClientError(
    apiError?.message || (status ? t('errors.requestFailed') : t('errors.network')),
    apiError?.code,
    status
  )
}

export function useApi() {
  async function request<T>(
    method: string,
    path: string,
    body?: unknown,
    extraHeaders: Record<string, string> = {}
  ): Promise<T> {
    const headers: Record<string, string> = { ...extraHeaders }
    if (body !== undefined) headers['content-type'] = 'application/json'
    try {
      const response = await $fetch<{ data: T }>(path, {
        method: method as 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE',
        body: body as Record<string, unknown> | undefined,
        headers,
        credentials: 'include'
      })
      return response.data
    } catch (err) {
      throw normalizeError(err)
    }
  }

  async function get<T>(path: string): Promise<T> {
    return request<T>('GET', path)
  }

  async function mutate<T>(method: string, path: string, body: unknown = {}): Promise<T> {
    const token = await ensureCsrfToken()
    return request<T>(method, path, body, {
      'x-csrf-token': token,
      'idempotency-key': newIdempotencyKey()
    })
  }

  return {
    get,
    post: <T>(path: string, body: unknown = {}) => mutate<T>('POST', path, body),
    put: <T>(path: string, body: unknown = {}) => mutate<T>('PUT', path, body),
    patch: <T>(path: string, body: unknown = {}) => mutate<T>('PATCH', path, body),
    del: <T>(path: string, body: unknown = {}) => mutate<T>('DELETE', path, body),
    mutate
  }
}
