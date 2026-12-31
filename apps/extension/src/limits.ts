import { t } from './i18n.js'
import { draftRisk } from './draft.js'

export function bytes(text: string): number {
  return new TextEncoder().encode(text).byteLength
}

// This is the same conservative heuristic used by the local context builder.
export function estimate(text: string): number {
  return Math.ceil(bytes(text) / 3)
}

export function previewWarning(text: string, budget: number): string {
  if (estimate(text) > budget) return t('tooLong')
  const risk = draftRisk(text)
  return risk ? t(risk) : ''
}
