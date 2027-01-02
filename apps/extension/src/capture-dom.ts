import type { CapturedMessage, Snapshot } from './automation-types.js'

export type SiteAdapter = {
  id: string
  origin: string
  message: string
  role: (element: Element) => 'user' | 'assistant' | undefined
  body: string
  streaming: string
  composer: string
  account: string
  conversation: RegExp
}
export const siteAdapters: SiteAdapter[] = [
  {
    id: 'chatgpt',
    origin: 'https://chatgpt.com',
    message:
      '[data-message-author-role], [data-turn-key] [data-user-message-bubble], [data-turn-key] [data-chatgpt-assistant-response][data-final-response]',
    role: (e) => {
      if (e.matches('[data-user-message-bubble]')) return 'user'
      if (e.matches('[data-chatgpt-assistant-response][data-final-response]'))
        return 'assistant'
      const role = e.getAttribute('data-message-author-role')
      return role === 'user' || role === 'assistant' ? role : undefined
    },
    body: '.markdown, .whitespace-pre-wrap',
    streaming: '[data-testid="stop-button"], [data-is-streaming="true"]',
    composer:
      '#prompt-textarea, [data-composer-markdown][contenteditable=true]',
    account:
      '[data-testid="accounts-profile-button"], button[aria-label="Open profile menu"], [data-testid="account-email"]',
    conversation: /^\/(?:g\/[^/]+\/)?c\/([^/]+)/
  },
  {
    id: 'claude',
    origin: 'https://claude.ai',
    message: '[data-testid="user-message"], [data-is-streaming]',
    role: (e) =>
      e.matches('[data-testid="user-message"]') ? 'user' : 'assistant',
    body: '.font-claude-response, .prose',
    streaming: '[data-is-streaming="true"], button[aria-label="Stop response"]',
    composer: '[contenteditable="true"][role="textbox"]',
    account: '[data-testid="account-menu"], [data-testid="account-email"]',
    conversation: /^\/chat\/([^/]+)/
  },
  {
    id: 'gemini',
    origin: 'https://gemini.google.com',
    message: 'user-query, model-response',
    role: (e) =>
      e.tagName.toLowerCase() === 'user-query' ? 'user' : 'assistant',
    body: '.query-text, .markdown',
    streaming: '[aria-label="Stop response"], [aria-label="إيقاف الرد"]',
    composer: '.ql-editor[contenteditable="true"]',
    account: 'a[aria-label*="Google Account"], a[aria-label*="حساب Google"]',
    conversation: /^\/app\/([^/]+)/
  },
  {
    id: 'deepseek',
    origin: 'https://chat.deepseek.com',
    message: '[data-message-role]',
    role: (e) => {
      const role = e.getAttribute('data-message-role')
      return role === 'user' || role === 'assistant' ? role : undefined
    },
    body: '.ds-markdown',
    streaming: '[data-is-streaming="true"], button[aria-label="Stop"]',
    composer: 'textarea',
    account: '[data-testid="account-email"]',
    conversation: /^\/a\/chat\/s\/([^/]+)/
  },
  {
    id: 'openwebui',
    origin: 'local',
    message: '[id^="user-message-"], [id^="response-message-"]',
    role: (e) => (e.id.startsWith('user-message-') ? 'user' : 'assistant'),
    body: '.markdown, .prose',
    streaming:
      'button[aria-label="Stop generating"], [data-is-streaming="true"]',
    composer: '#chat-input',
    account: '[data-testid="account-email"], [data-testid="user-menu"]',
    conversation: /^\/c\/([^/]+)/
  }
]
export function adapterFor(url: URL): SiteAdapter | undefined {
  return siteAdapters.find(
    (a) =>
      a.origin === url.origin ||
      (a.origin === 'local' &&
        url.protocol === 'http:' &&
        ['localhost', '127.0.0.1'].includes(url.hostname))
  )
}
export function visible(element: Element): boolean {
  const style = getComputedStyle(element)
  return (
    !element.closest('[hidden], [aria-hidden="true"], [inert]') &&
    style.display !== 'none' &&
    style.visibility !== 'hidden' &&
    element.getClientRects().length > 0
  )
}
export function accountIdentity(adapter: SiteAdapter): string | undefined {
  // Email must be present in a visible account-specific UI, not a conversation.
  // Absence or ambiguity pauses collection rather than reusing the last account.
  const emails = new Set<string>()
  for (const node of document.querySelectorAll(adapter.account)) {
    if (!visible(node) || node.closest(adapter.message)) continue
    const text = [
      node instanceof HTMLElement ? node.innerText : node.textContent,
      node.getAttribute('aria-label'),
      node.getAttribute('title')
    ].join(' ')
    for (const email of text.match(
      /[A-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[A-Z0-9.-]+\.[A-Z]{2,}/gi
    ) ?? [])
      emails.add(email.toLowerCase())
  }
  return emails.size === 1 ? [...emails][0] : undefined
}
export async function hashAccount(identity: string): Promise<string> {
  return [
    ...new Uint8Array(
      await crypto.subtle.digest('SHA-256', new TextEncoder().encode(identity))
    )
  ]
    .map((x) => x.toString(16).padStart(2, '0'))
    .join('')
}
function markdown(node: Node): string {
  if (node.nodeType === Node.TEXT_NODE) return node.textContent ?? ''
  if (
    !(node instanceof Element) ||
    !visible(node) ||
    node.matches(
      'script,style,button,svg,[hidden],[aria-hidden="true"],input,textarea'
    )
  )
    return ''
  if (node.matches('pre')) {
    const code = node.querySelector('code') ?? node
    const language = code.className.match(/language-([\w+-]+)/)?.[1] ?? ''
    return `\n\n\`\`\`${language}\n${code.innerText}\n\`\`\`\n\n`
  }
  if (node.matches('br')) return '\n'
  const body = [...node.childNodes].map(markdown).join('')
  return node.matches('p,div,li,h1,h2,h3,blockquote') ? `${body}\n` : body
}
export function stripAttachedContext(text: string): string {
  const at = text.lastIndexOf('\n\n<mnemos-memory>\n')
  return at >= 0 && text.endsWith('\n</mnemos-memory>')
    ? text.slice(0, at)
    : text
}
// Explicitly marked private chats never participate in capture or context.
// Unknown provider-specific private modes still require the user's pause control.
export function privateConversation(url = new URL(location.href)): boolean {
  if (
    ['temporary-chat', 'temporary', 'incognito'].some((key) =>
      ['true', '1'].includes(url.searchParams.get(key) ?? '')
    )
  )
    return true
  return [
    ...document.querySelectorAll(
      '[data-testid="temporary-chat-banner"], [data-private-chat="true"]'
    )
  ].some(visible)
}

// New ChatGPT layouts group both speakers under a single turn key.
export function messageKey(adapter: SiteAdapter, node: Element): string {
  if (
    adapter.id === 'chatgpt' &&
    node.matches('[data-user-message-bubble],[data-final-response]')
  ) {
    const key = node.closest('[data-turn-key]')?.getAttribute('data-turn-key')
    return key ? key + ':' + adapter.role(node) : ''
  }
  return node.getAttribute('data-message-id') ?? node.id
}

export function snapshot(adapter: SiteAdapter, url: URL): Snapshot | undefined {
  if (privateConversation(url)) return undefined
  const remote = adapter.conversation.exec(url.pathname)?.[1]
  if (
    !remote ||
    remote.length > 256 ||
    [...document.querySelectorAll(adapter.streaming)].some(visible)
  )
    return undefined
  const messages: CapturedMessage[] = []
  const seen = new Set<string>()
  let totalBytes = 0
  for (const element of document.querySelectorAll(adapter.message)) {
    if (!visible(element) || element.querySelector(adapter.message)) continue
    const role = adapter.role(element)
    if (!role) continue
    if (adapter.id === 'chatgpt') {
      const state = element
        .closest('[data-talvt-turn-state]')
        ?.getAttribute('data-talvt-turn-state')
      if (state && state !== 'complete') return undefined
    }
    const id = messageKey(adapter, element)
    // Position-based identifiers would corrupt edited and branched histories.
    if (!id || id.length > 256 || seen.has(id)) return undefined
    seen.add(id)
    const body =
      adapter.id === 'chatgpt' &&
      element.matches('[data-user-message-bubble],[data-final-response]')
        ? (element.querySelector('[data-response-body]') ?? element)
        : (element.querySelector(adapter.body) ?? element)
    const content = stripAttachedContext(markdown(body).trim())
    if (!content) continue
    const byteLength = new TextEncoder().encode(content).length
    if (byteLength > 128 * 1024) return undefined
    totalBytes += byteLength
    if (totalBytes > 8 * 1024 * 1024) return undefined
    const time = element.querySelector('time[datetime]')
    const datetime =
      time && visible(time) ? time.getAttribute('datetime') : null
    const parsed = datetime ? Date.parse(datetime) : NaN
    messages.push({
      id,
      role,
      content,
      timestamp: Number.isFinite(parsed) ? Math.floor(parsed / 1000) : null
    })
    if (messages.length > 10_000) return undefined
  }
  if (!messages.length) return undefined
  // Stable visible branch IDs are optional. Different regenerated message IDs
  // are retained as incremental observations when no branch identity is exposed.
  const branch =
    document
      .querySelector('[data-branch-id]')
      ?.getAttribute('data-branch-id') ?? 'visible'
  return {
    remote,
    branch,
    title: utf8Clip(document.title, 160) || adapter.id,
    messages
  }
}

export function composerFor(
  adapter: SiteAdapter
): HTMLTextAreaElement | HTMLElement | null {
  return (
    [
      ...document.querySelectorAll<HTMLTextAreaElement | HTMLElement>(
        adapter.composer
      )
    ].find(
      (node) =>
        visible(node) &&
        (node instanceof HTMLTextAreaElement || node.isContentEditable)
    ) ?? null
  )
}

export function utf8Clip(text: string, limit: number, tail = false): string {
  const chars = Array.from(text)
  if (tail) chars.reverse()
  const result: string[] = []
  const encoder = new TextEncoder()
  let bytes = 0
  for (const char of chars) {
    bytes += encoder.encode(char).length
    if (bytes > limit) break
    result.push(char)
  }
  if (tail) result.reverse()
  return result.join('')
}
