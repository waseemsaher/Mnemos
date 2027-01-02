export type Scope = { origin: string; account: string }
export type AutomationGrant = {
  scope: Scope
  identity?: 'account' | 'shared_profile'
  project: number
  mode: 'manual' | 'review' | 'automatic'
  include_manual?: boolean
  capture: boolean
  extract: boolean
  enabled: boolean
  sources: Scope[]
}
export type CapturedMessage = {
  id: string
  role: 'user' | 'assistant'
  content: string
  timestamp: number | null
}
export type Snapshot = {
  remote: string
  branch: string
  title: string
  messages: CapturedMessage[]
}
export type MemoryContext = {
  text: string
  estimated_tokens: number
  sources: {
    title: string
    source: string
    conversation: number
    message: number
  }[]
}

// Firefox host match patterns do not support a port. The bootstrap asks the
// worker about the exact origin before reading any page/account content.
export function hostPattern(origin: string): string {
  const url = new URL(origin)
  return `${url.protocol}//${url.hostname}/*`
}
