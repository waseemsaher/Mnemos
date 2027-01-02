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
    executeScript(options: {
      target: { tabId: number }
      files: string[]
    }): Promise<unknown>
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
    query(
      options: Record<string, unknown>
    ): Promise<
      { id?: number; url?: string; incognito?: boolean; discarded?: boolean }[]
    >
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
async function vaultKey(): Promise<string> {
  const selected = (await chrome.storage.local.get('automationVault'))
    .automationVault
  return typeof selected === 'string' && selected
    ? 'automation:' + selected
    : 'automation'
}
async function grants(): Promise<AutomationGrant[]> {
  const key = await vaultKey()
  const stored = (await chrome.storage.local.get(key))[key]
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
    // Registration covers future navigations. Existing tabs need a one-time
    // injection. The isolated-world guard makes repeated registration safe.
    const tabs = await chrome.tabs.query({ url: hostPattern(origin) })
    for (const tab of tabs) {
      if (
        !tab.id ||
        tab.incognito ||
        tab.discarded ||
        !tab.url ||
        new URL(tab.url).origin !== origin
      )
        continue
      await chrome.scripting
        .executeScript({
          target: { tabId: tab.id },
          files: ['capture-bundle.js']
        })
        .catch(() => {})
    }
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
        const selected =
          typeof message.vault === 'string' ? message.vault.trim() : ''
        const hello = await native().request({ op: 'hello' })
        if (selected && !hello.capabilities?.includes('vault_selection'))
          throw Error('upgrade_required')
        const projects = await native().request({
          op: 'unlock',
          mode: 'review',
          passphrase: String(message.passphrase ?? ''),
          ...(selected ? { vault: selected } : {})
        })
        await chrome.storage.local.set({ automationVault: selected })
        revisions.clear()
        await register()
        await revokePages()
        return {
          ok: true,
          projects,
          grants: await grants(),
          service: await native().request({ op: 'hello' })
        }
      }
      case 'setup:resume': {
        const service = await native().request({ op: 'hello' })
        const vault = (await chrome.storage.local.get('automationVault'))
          .automationVault
        if (
          !service.service ||
          service.locked ||
          typeof vault !== 'string' ||
          service.vault !== (vault ? vault.split('/').pop() : 'memory.vault')
        )
          throw Error('locked')
        if (message.checkOnly === true) return { ok: true }
        const projects = await native().request({ op: 'recent_projects' })
        return { ok: true, service, projects, grants: await grants() }
      }
      case 'setup:status':
        return {
          ok: true,
          grants: await grants(),
          vault:
            (await chrome.storage.local.get('automationVault'))
              .automationVault ?? ''
        }
      case 'setup:lock':
        await native().request({ op: 'lock' })
        await revokePages()
        return { ok: true }
      case 'setup:profile': {
        if (
          message.shareAllAccounts !== true ||
          typeof message.origin !== 'string'
        )
          throw Error('denied')
        const origin = new URL(message.origin).origin
        if (
          origin !== message.origin ||
          !(await chrome.permissions.contains({
            origins: [hostPattern(origin)]
          }))
        )
          throw Error('denied')
        const key = 'sharedProfile:' + origin
        let account = (await chrome.storage.local.get(key))[key]
        if (typeof account !== 'string' || !/^[a-f0-9]{64}$/.test(account)) {
          account = Array.from(crypto.getRandomValues(new Uint8Array(32)))
            .map((x) => x.toString(16).padStart(2, '0'))
            .join('')
          await chrome.storage.local.set({ [key]: account })
        }
        return {
          ok: true,
          origin,
          account,
          label: 'ALL accounts in this browser profile / كل حسابات ملف المتصفح'
        }
      }
      case 'setup:configure': {
        const grant = message.grant as AutomationGrant
        // The encrypted core validates every field and source scope before any
        // browser-side settings are retained.
        const { identity, ...policy } = grant
        if (identity === 'shared_profile' && grant.enabled) {
          const registered = (
            await chrome.storage.local.get(
              'sharedProfile:' + grant.scope.origin
            )
          )['sharedProfile:' + grant.scope.origin]
          if (
            message.shareAllAccounts !== true ||
            registered !== grant.scope.account
          )
            throw Error('denied')
        }
        if (identity && !['account', 'shared_profile'].includes(identity))
          throw Error('denied')
        await native().request({ op: 'automation_configure', grant: policy })
        const choices = (await grants()).filter(
          (g) => !same(g.scope, grant.scope)
        )
        choices.push(grant)
        await chrome.storage.local.set({ [await vaultKey()]: choices })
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
  if (message.type === 'auto:identity') {
    if (
      !(await chrome.permissions.contains({ origins: [hostPattern(origin)] }))
    )
      throw Error('denied')
    const profiles = (await grants()).filter(
      (g) =>
        g.enabled &&
        g.mode !== 'manual' &&
        g.identity === 'shared_profile' &&
        g.scope.origin === origin
    )
    const profile = profiles.length === 1 ? profiles[0] : undefined
    if (!profile) return { ok: true }
    await native().request({
      op: 'automation',
      request: { op: 'status', scope: profile.scope }
    })
    return { ok: true, account: profile.scope.account }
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
  void serial(() => handle(message, sender)).then(reply, (error) => {
    const allowed = [
      'offline',
      'service_offline',
      'unlock',
      'locked',
      'upgrade_required',
      'too_large',
      'busy'
    ]
    const code =
      error instanceof Error && allowed.includes(error.message)
        ? error.message
        : 'locked_or_denied'
    reply({ ok: false, error: code })
  })
  return true
})
