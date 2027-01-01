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
  if (err instanceof ApiClientError) return err.message
  if (err instanceof Error) return err.message
  return '请求失败，请稍后重试'
}

export function errorCode(err: unknown): string | undefined {
  return err instanceof ApiClientError ? err.code : undefined
}
