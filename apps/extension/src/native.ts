import type { AutomationGrant } from './automation-types.js'
import type { Source } from './adapters.js'

// Only the popup holds this port. No service worker, browser storage or page script.
export const HOST = 'io.github.waseemsaher.mnemos'
export type Mode = 'local' | 'review' | 'incognito'
export type Project = { id: number; name: string }
export type Policy = {
  id: number
  access: 'read' | 'write'
  privacy: 'standard' | 'private_cloud' | 'local_only'
  can_import: boolean
  can_context: boolean
}
export type ContextRequest = {
  op: 'context'
  project: number
  level: number
  budget: number
  query?: string
  conversation?: number
  exclude?: number[]
}
type Request =
  | { op: 'hello' }
  | { op: 'lock' }
  | { op: 'automation_configure'; grant: AutomationGrant }
  | { op: 'automation'; request: Record<string, unknown> }
  | { op: 'unlock'; mode: Mode; passphrase: string; vault?: string }
  | { op: 'recent_projects' }
  | { op: 'project_info'; project: number }
  | { op: 'search'; project: number; query: string }
  | {
      op: 'import'
      project: number
      title: string
      source: Source
      data: string
      sensitive: boolean
    }
  | ContextRequest

export type Hit = {
  title: string
  excerpt: string
  source: string
  conversation: number
  timestamp: number | null
}

interface Results {
  hello: {
    protocol: number
    vault?: string | null
    capabilities?: string[]
    service?: boolean
    locked?: boolean
    uptime_seconds?: number
    successful_backups?: number
    failed_backups?: number
  }
  lock: { locked: boolean }
  automation_configure: { id: number; enabled: boolean }
  automation: Record<string, unknown>
  unlock: Project[]
  recent_projects: Project[]
  project_info: Policy
  search: Hit[]
  import: { accepted: boolean }
  context: {
    text: string
    estimated_tokens: number
    sources: {
      title: string
      source: string
      conversation: number
      message: number
    }[]
  }
}

type Envelope = { ok: true; data: unknown } | { ok: false; error: string }
interface Port {
  onMessage: { addListener(cb: (response: Envelope) => void): void }
  onDisconnect: { addListener(cb: () => void): void }
  postMessage(message: Request): void
  disconnect(): void
}
export interface Runtime {
  connectNative(host: string): Port
  lastError?: { message: string }
}

export class HostError extends Error {}
export class Native {
  private port: Port
  private pending: ((response: Envelope) => void) | undefined
  private closed = false

  constructor(runtime: Runtime, onDisconnect: () => void) {
    this.port = runtime.connectNative(HOST)
    this.port.onMessage.addListener((response) => this.pending?.(response))
    this.port.onDisconnect.addListener(() => {
      // Chromium requires lastError to be read. Do not log browser paths or details.
      void runtime.lastError
      if (this.closed) return
      this.closed = true
      this.pending?.({ ok: false, error: 'offline' })
      onDisconnect()
    })
  }

  // Each port permits just one outstanding operation. Disconnect on timeout,
  // so a delayed reply cannot be mistaken for a response to a new request.
  request<T extends Request>(message: T): Promise<Results[T['op']]> {
    return new Promise((resolve, reject) => {
      if (this.closed || this.pending) return reject(new HostError('offline'))
      const timeout = setTimeout(() => this.close(), 15_000)
      this.pending = (response) => {
        clearTimeout(timeout)
        this.pending = undefined
        if (response?.ok === true) resolve(response.data as Results[T['op']])
        else reject(new HostError(response?.error ?? 'failed'))
      }
      try {
        this.port.postMessage(message)
      } catch {
        this.close()
      }
    })
  }

  close() {
    if (this.closed) return
    this.closed = true
    this.pending?.({ ok: false, error: 'offline' })
    this.port.disconnect()
  }
}
