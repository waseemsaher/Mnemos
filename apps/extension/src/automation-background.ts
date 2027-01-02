import { hostPattern } from './automation-types.js'
import { HostError, Native } from './native.js'
import type { Runtime } from './native.js'
import type { AutomationGrant, Scope, Snapshot } from './automation-types.js'

type Sender = {
  documentId?: string
  id?: string
  url?: string
  tab?: { id?: number; incognito?: boolean }
  frameId?: number
}
type API = {
  runtime: Runtime & {
    id: string
    getURL(path: string): string
    onMessage: {
      addListener(
        callback: (
          message: Record<string, unknown>,
          sender: Sender,
          reply: (value: unknown) => void
        ) => boolean
      ): void
    }
  }
  storage: {
    local: {
      get(key: string): Promise<Record<string, unknown>>
      set(value: Record<string, unknown>): Promise<void>
      setAccessLevel?: (options: { accessLevel: string }) => Promise<void>
    }
  }
  scripting: {
    registerContentScripts(scripts: unknown[]): Promise<void>
    unregisterContentScripts(options: { ids?: string[] }): Promise<void>
    getRegisteredContentScripts(): Promise<{ id: string }[]>
  }
  permissions: {
    contains(options: { origins: string[] }): Promise<boolean>
    onRemoved: { addListener(callback: () => void): void }
  }
  tabs: {
    onRemoved?: { addListener(callback: (id: number) => void): void }
    onUpdated?: {
      addListener(
        callback: (id: number, change: { status?: string }) => void
      ): void
    }
    query(options: Record<string, unknown>): Promise<{ id?: number }[]>
    sendMessage(tab: number, message: unknown): Promise<unknown>
  }
}
declare const chrome: API
let host: Native | undefined
const revisions = new Map<string, number | null>()
chrome.tabs.onRemoved?.addListener((id) => {
  for (const key of revisions.keys())
    if (key.startsWith('[' + id + ',')) revisions.delete(key)
})
chrome.tabs.onUpdated?.addListener((id, change) => {
  if (change.status === 'loading')
    for (const key of revisions.keys())
      if (key.startsWith('[' + id + ',')) revisions.delete(key)
})
let queued = 0
let tail: Promise<unknown> = Promise.resolve()
function serial<T>(work: () => Promise<T>): Promise<T> {
  if (queued >= 16) return Promise.reject(new Error('busy'))
  queued++
  const next = tail
    .catch(() => {})
    .then(work)
    .catch((error) => {
      if (error instanceof HostError && error.message === 'offline')
        host = undefined
      throw error
    })
  tail = next.finally(() => {
    queued--
  })
  void tail.catch(() => {})
  return next
}
function native(): Native {
  return (host ??= new Native(chrome.runtime, () => {
    host = undefined
  }))
}
async function grants(): Promise<AutomationGrant[]> {
  const stored = (await chrome.storage.local.get('automation')).automation
  return Array.isArray(stored) ? (stored as AutomationGrant[]) : []
}
const same = (a: Scope, b: Scope) =>
  a.origin === b.origin && a.account === b.account
async function register() {
  // Browser permissions and vault consent are separate gates.
  const scopes = new Set(
    (await grants())
      .filter((g) => g.enabled && g.mode !== 'manual')
      .map((g) => g.scope.origin)
  )
  const existing = await chrome.scripting.getRegisteredContentScripts()
  const ours = existing
    .filter((s) => s.id.startsWith('mnemos-auto-'))
    .map((s) => s.id)
  if (ours.length)
    await chrome.scripting.unregisterContentScripts({ ids: ours })
  let id = 0
  for (const origin of scopes) {
    if (
      !(await chrome.permissions.contains({ origins: [hostPattern(origin)] }))
    )
      continue
    await chrome.scripting.registerContentScripts([
      {
        id: 'mnemos-auto-' + id++,
        matches: [hostPattern(origin)],
        js: ['capture-bundle.js'],
        runAt: 'document_idle',
        allFrames: false,
        persistAcrossSessions: true
      }
    ])
  }
}
async function revokePages() {
  for (const tab of await chrome.tabs.query({}))
    if (tab.id)
      void chrome.tabs
        .sendMessage(tab.id, { type: 'auto:revoke' })
        .catch(() => {})
}
chrome.permissions.onRemoved.addListener(() => {
  void register()
  void revokePages()
})
void chrome.storage.local
  .setAccessLevel?.({ accessLevel: 'TRUSTED_CONTEXTS' })
  .catch(() => {})
void register().catch(() => {})

async function handle(
  message: Record<string, unknown>,
  sender: Sender
): Promise<unknown> {
  if (sender.id !== chrome.runtime.id || typeof message.type !== 'string')
    throw Error('denied')
  const control = sender.url === chrome.runtime.getURL('automation.html')
  if (control) {
    switch (message.type) {
      case 'setup:unlock': {
        const projects = await native().request({
          op: 'unlock',
          mode: 'review',
          passphrase: String(message.passphrase ?? '')
        })
        return {
          ok: true,
          projects,
          grants: await grants(),
          service: await native().request({ op: 'hello' })
        }
      }
      case 'setup:status':
        return { ok: true, grants: await grants() }
      case 'setup:lock':
        await native().request({ op: 'lock' })
        await revokePages()
        return { ok: true }
      case 'setup:configure': {
        const grant = message.grant as AutomationGrant
        // The encrypted core validates every field and source scope before any
        // browser-side settings are retained.
        await native().request({ op: 'automation_configure', grant })
        const choices = (await grants()).filter(
          (g) => !same(g.scope, grant.scope)
        )
        choices.push(grant)
        await chrome.storage.local.set({ automation: choices })
        await register()
        await revokePages()
        return { ok: true }
      }
    }
  }
  if (
    control ||
    sender.frameId !== 0 ||
    !sender.tab?.id ||
    sender.tab.incognito ||
    !sender.url
  )
    throw Error('denied')
  const origin = new URL(sender.url).origin
  if (message.type === 'auto:origin') {
    const enabled = (await grants()).some(
      (g) => g.enabled && g.mode !== 'manual' && g.scope.origin === origin
    )
    return {
      ok:
        enabled &&
        (await chrome.permissions.contains({ origins: [hostPattern(origin)] }))
    }
  }
  const scope = message.scope as Scope
  if (!scope || scope.origin !== origin || typeof scope.account !== 'string')
    throw Error('denied')
  const grant = (await grants()).find((g) => g.enabled && same(g.scope, scope))
  if (
    !grant ||
    !(await chrome.permissions.contains({ origins: [hostPattern(origin)] }))
  )
    throw Error('denied')
  const policy = await native().request({
    op: 'automation',
    request: { op: 'status', scope }
  })
  if (message.type === 'auto:permission')
    return {
      ok: true,
      mode: policy.mode,
      capture: policy.capture,
      can_context: policy.can_context,
      epoch: policy.epoch
    }
  if (message.type === 'auto:capture') {
    const captured = message.snapshot as Snapshot
    const key = JSON.stringify([
      sender.tab.id,
      sender.documentId ?? sender.url,
      scope,
      captured.remote,
      captured.branch
    ])
    if (!revisions.has(key)) {
      const cursor = await native().request({
        op: 'automation',
        request: {
          op: 'cursor',
          scope,
          remote: captured.remote,
          branch: captured.branch
        }
      })
      if (revisions.size >= 256) throw Error('too_many_tabs')
      revisions.set(
        key,
        typeof cursor.revision === 'number' ? cursor.revision : null
      )
    }
    const result = await native().request({
      op: 'automation',
      request: {
        op: 'capture',
        scope,
        remote: captured.remote,
        branch: captured.branch,
        title: captured.title,
        messages: captured.messages,
        expected_revision: revisions.get(key)
      }
    })
    revisions.set(key, Number(result.revision))
    return { ok: true, revision: result.revision }
  }
  if (message.type === 'auto:context') {
    const context = await native().request({
      op: 'automation',
      request: {
        op: 'context',
        scope,
        query: message.query,
        budget: message.budget
      }
    })
    return { ok: true, context }
  }
  throw Error('denied')
}
chrome.runtime.onMessage.addListener((message, sender, reply) => {
  // No unbounded asynchronous queue of plaintext transcripts.
  if (JSON.stringify(message).length > 512 * 1024) {
    reply({ ok: false, error: 'too_large' })
    return false
  }
  void serial(() => handle(message, sender)).then(reply, () =>
    reply({ ok: false, error: 'locked_or_denied' })
  )
  return true
})
