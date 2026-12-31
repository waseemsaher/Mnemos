// Pure text checks shared by the popup and the desktop renderer. These are
// warnings about the edited text, never proof that a draft is safe to share.
export function draftRisk(text: string): 'bidi' | 'secrets' | 'address' | undefined {
  if (/[\u202a-\u202e\u2066-\u2069]/u.test(text)) return 'bidi'
  if (/-----BEGIN [^\n]*PRIVATE KEY-----|\bBearer\s+\S{8,}/iu.test(text)
    || /\b(?:password|passphrase|api[_-]?key|secret|access[_-]?token)\s*[:=]/iu.test(text)
    || /\b(?:sk-|gh[pousr]_|github_pat_)[A-Za-z0-9_-]{12,}/iu.test(text)) {
    return 'secrets'
  }
  if (text.includes('@') && /[\p{L}\p{N}._%+-]{1,64}@[\p{L}\p{N}.-]{1,253}\.[\p{L}]{2,63}/u.test(text)) {
    return 'address'
  }
  return undefined
}

export function removeDirectionControls(text: string): string {
  return text.replace(/[\u202a-\u202e\u2066-\u2069]/gu, '')
}
