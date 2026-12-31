import { t } from './i18n.js'

export function bytes(text: string): number {
  return new TextEncoder().encode(text).byteLength
}

// This is the same conservative heuristic used by the local context builder.
export function estimate(text: string): number {
  return Math.ceil(bytes(text) / 3)
}

export function previewWarning(text: string, budget: number): string {
  if (estimate(text) > budget) return t('tooLong')
  if (/[\u202a-\u202e\u2066-\u2069]/u.test(text)) {
    return t('bidi')
  }
  if (/-----BEGIN [^\n]*PRIVATE KEY-----|\bBearer\s+\S{8,}/iu.test(text)
    || /\b(?:password|passphrase|api[_-]?key|secret|access[_-]?token)\s*[:=]/iu.test(text)
    || /\b(?:sk-|gh[pousr]_|github_pat_)[A-Za-z0-9_-]{12,}/iu.test(text)) {
    return t('secrets')
  }
  return ''
}
