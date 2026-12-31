// Pure text checks shared by the popup and the desktop renderer. These are
// warnings about the edited text, never proof that a draft is safe to share.
// Keep assignment patterns in sync with crates/core/src/retrieval.rs. Match
// field suffixes after environment prefixes and allow escaped closing quotes.
const assignment = /(?:^|[^a-z0-9])(?:password|passwd|passphrase|api[_ -]?key|private[_ -]?key|(?:(?:api|client)[_ -]?)?secret(?:[_ -]?(?:access[_ -]?)?key)?|(?:(?:access|refresh|auth|session|api|id|bearer|csrf|private)[_ -]?)?token|authorization|(?:set[_ -]?)?cookie|session[_ -]?id)(?:\\*["'\x60])?\s*[:=]/iu

function credentials(text: string): boolean {
  return assignment.test(text)
    || /-----BEGIN [^\r\n]{0,128}PRIVATE KEY-----|(?:^|[^a-z0-9])Bearer\s+\S{8,}/iu.test(text)
    || /(?:^|[^a-z0-9])(?:sk-|gh[pousr]_|github_pat_)[A-Za-z0-9_-]{12,}/iu.test(text)
}

export function draftRisk(text: string): 'bidi' | 'secrets' | 'address' | undefined {
  if (/[\u202a-\u202e\u2066-\u2069]/u.test(text)) return 'bidi'
  if (credentials(text)) return 'secrets'
  if (text.includes('\\u')) {
    // Inspect a copy only. Never rewrite the text the user will copy.
    text = text.replace(/\\u([0-9a-fA-F]{4})/gu, (_, hex: string) => String.fromCharCode(parseInt(hex, 16)))
    if (credentials(text)) return 'secrets'
  }
  if (text.includes('@') && /[\p{L}\p{N}._%+-]{1,64}@[\p{L}\p{N}.-]{1,253}\.[\p{L}]{2,63}/u.test(text)) {
    return 'address'
  }
  return undefined
}

export function removeDirectionControls(text: string): string {
  return text.replace(/[\u202a-\u202e\u2066-\u2069]/gu, '')
}
