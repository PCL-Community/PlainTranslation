import { t, te } from '~/i18n'

export class ApiClientError extends Error {
  code?: string
  status?: number

  constructor(message: string, code?: string, status?: number) {
    super(message)
    this.name = 'ApiClientError'
    this.code = code
    this.status = status
  }
}

export function errorMessage(err: unknown): string {
  if (err instanceof ApiClientError) {
    if (err.code && te(`errors.codes.${err.code}`)) {
      return t(`errors.codes.${err.code}`)
    }
    if (err.status && te(`errors.status.${err.status}`)) {
      return t(`errors.status.${err.status}`)
    }
    return err.message || t('errors.requestFailed')
  }
  if (err instanceof Error) return err.message || t('errors.requestFailed')
  return t('errors.requestFailed')
}

export function errorCode(err: unknown): string | undefined {
  return err instanceof ApiClientError ? err.code : undefined
}
