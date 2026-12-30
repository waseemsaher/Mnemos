export function bytes(text: string): number {
  return new TextEncoder().encode(text).byteLength
}

// This is the same conservative heuristic used by the local context builder.
export function estimate(text: string): number {
  return Math.ceil(bytes(text) / 3)
}

export function previewWarning(text: string, budget: number): string {
  if (estimate(text) > budget) return 'Shorten this draft to fit your budget.'
  if (/[\u202a-\u202e\u2066-\u2069]/u.test(text)) {
    return 'Remove invisible direction controls before copying.'
  }
  if (/-----BEGIN [^\n]*PRIVATE KEY-----|\bBearer\s+\S{8,}/iu.test(text)) {
    return 'Remove possible credentials before copying.'
  }
  return ''
}
