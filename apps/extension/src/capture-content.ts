import {
  adapterFor,
  messageKey,
  accountIdentity,
  hashAccount,
  snapshot,
  composerFor,
  utf8Clip,
  visible,
  privateConversation
} from './capture-dom.js'
import type { MemoryContext, Scope } from './automation-types.js'

declare const chrome: {
  runtime: {
    sendMessage(request: unknown): Promise<Record<string, unknown>>
    onMessage: {
      addListener(
        callback: (
          request: Record<string, unknown>,
          sender: unknown,
          reply: (value: unknown) => void
        ) => void
      ): void
    }
  }
}

// This entry is bundled into one isolated-world classic content script.
;(() => {
  const marker = '__mnemosCaptureLoaded'
  const state = globalThis as unknown as Record<string, unknown>
  if (state[marker]) return
  state[marker] = true
  const url = new URL(location.href)
  const found = adapterFor(url)
  if (!found || window.top !== window) return
  const adapter = found
  async function activeAccount(): Promise<string | undefined> {
    const selected = await chrome.runtime.sendMessage({ type: 'auto:identity' })
    if (selected.ok !== true) return undefined
    if (typeof selected.account === 'string') return selected.account
    const visible = accountIdentity(adapter)
    return visible ? hashAccount(visible) : undefined
  }
  let started = false
  async function start() {
    if (started) return
    const permission = await chrome.runtime.sendMessage({ type: 'auto:origin' })
    if (permission.ok !== true || started) return
    started = true
    installCapture()
  }
  chrome.runtime.onMessage.addListener((request, _sender, reply) => {
    if (request.type === 'auto:inspect') {
      const identity = accountIdentity(adapter)
      void (identity ? hashAccount(identity) : Promise.resolve(undefined)).then(
        (account) =>
          reply({
            origin: location.origin,
            account,
            provider: adapter.id,
            label: identity
          })
      )
      return true
    }
    if (request.type === 'auto:revoke') void start().catch(() => {})
    return false
  })
  void start().catch(() => {})
  function installCapture() {
    const host = document.createElement('aside')
    host.setAttribute('aria-label', 'Mnemos memory / ذاكرة Mnemos')
    const shadow = host.attachShadow({ mode: 'closed' })
    const panel = document.createElement('div')
    const rtl = navigator.language.startsWith('ar')
    const local = (value: string) => {
      const [en, ar] = value.split(' / ')
      return rtl && ar
        ? (value.startsWith('Mnemos · ') ? 'Mnemos · ' : '') + ar
        : (en ?? value)
    }
    panel.dir = rtl ? 'rtl' : 'ltr'
    panel.style.cssText =
      'position:fixed;bottom:18px;right:18px;z-index:2147483647;max-width:min(340px,calc(100vw - 68px));padding:12px 14px;border:1px solid #ffffff26;border-radius:16px;background:#1b1c27;color:#f5f5ff;font:13px/1.5 system-ui;box-shadow:0 8px 32px #09082038;text-align:start'
    const status = document.createElement('span')
    status.textContent = local('Mnemos · paused / متوقف')
    const details = document.createElement('details')
    const summary = document.createElement('summary')
    summary.textContent = local('Memory preview / معاينة الذاكرة')
    const preview = document.createElement('pre')
    preview.style.cssText =
      'white-space:pre-wrap;max-height:240px;overflow:auto'
    const attach = document.createElement('button')
    attach.textContent = local('Attach / إرفاق')
    const remove = document.createElement('button')
    remove.textContent = local('Remove / إزالة')
    const pause = document.createElement('button')
    pause.textContent = local('Pause this tab / إيقاف علامة التبويب')
    status.style.cssText = 'font-weight:600;display:block;color:#d1cbff'
    summary.style.cssText = 'cursor:pointer;margin:6px 0;color:#eceafd'
    preview.style.cssText += ';font:inherit;overflow-wrap:anywhere'
    preview.dir = 'auto'
    attach.hidden = remove.hidden = details.hidden = true
    for (const control of [attach, remove, pause]) {
      control.type = 'button'
      control.style.cssText =
        'border:0;border-radius:8px;padding:6px 10px;margin-top:6px;margin-inline-end:4px;background:#363849;color:inherit;font:inherit;cursor:pointer'
    }
    attach.style.cssText += ';background:#b5acff;color:#15152b'
    details.append(summary, preview)
    panel.append(status, details, attach, remove, pause)
    shadow.append(panel)
    document.documentElement.append(host)
    let authorized = true
    let stopped = false,
      running = false,
      lastSnapshot = '',
      lastQuery = '',
      attached = ''
    let lastScanned = 0,
      lastEpoch = -1,
      lastDraftEdit = 0
    let composer: HTMLTextAreaElement | HTMLElement | null = null
    let context: MemoryContext | undefined
    let scope: Scope | undefined
    let lastUrl = location.href
    let previousIds = new Set<string>(),
      heldIds = new Set<string>()
    let lastAuthorizedAccount = ''
    function renderedIds() {
      return new Set(
        [...document.querySelectorAll(adapter.message)]
          .slice(0, 10000)
          .filter(
            (node) =>
              visible(node) &&
              adapter.role(node) &&
              !node.querySelector(adapter.message)
          )
          .map((node) => messageKey(adapter, node).slice(0, 256))
          .filter(Boolean)
      )
    }
    document.addEventListener(
      'input',
      (event) => {
        if (
          event.isTrusted &&
          event.target instanceof Element &&
          event.target.closest(adapter.composer)
        )
          lastDraftEdit = Date.now()
      },
      true
    )
    function text(): string {
      return composer instanceof HTMLTextAreaElement
        ? composer.value
        : (composer?.innerText ?? '')
    }
    function promptText(): string {
      const value = text()
      // Only remove the exact suffix inserted by this script instance.
      // User-written examples can legitimately contain the same delimiters.
      return attached && value.endsWith(attached)
        ? value.slice(0, -attached.length)
        : value
    }
    function write(value: string): boolean {
      if (!composer) return false
      if (composer instanceof HTMLTextAreaElement) {
        const setter = Object.getOwnPropertyDescriptor(
          HTMLTextAreaElement.prototype,
          'value'
        )?.set
        if (!setter) return false
        const start = composer.selectionStart,
          end = composer.selectionEnd
        setter.call(composer, value)
        composer.setSelectionRange(
          Math.min(start, value.length),
          Math.min(end, value.length)
        )
      } else if (composer.isContentEditable) {
        // Preserve the editor's undo/input handling. Never click Send or synthesize Enter.
        const previousSelection = getSelection()
        let cursor = 0
        if (
          previousSelection?.anchorNode &&
          composer.contains(previousSelection.anchorNode)
        ) {
          const before = document.createRange()
          before.selectNodeContents(composer)
          before.setEnd(
            previousSelection.anchorNode,
            previousSelection.anchorOffset
          )
          cursor = before.toString().length
        }
        composer.focus()
        const range = document.createRange()
        range.selectNodeContents(composer)
        const selection = getSelection()
        selection?.removeAllRanges()
        selection?.addRange(range)
        if (!document.execCommand('insertText', false, value)) return false
        const walker = document.createTreeWalker(composer, NodeFilter.SHOW_TEXT)
        let node: Node | null,
          remaining = cursor
        while ((node = walker.nextNode())) {
          const length = node.textContent?.length ?? 0
          if (remaining <= length) {
            const restored = document.createRange()
            restored.setStart(node, remaining)
            restored.collapse(true)
            selection?.removeAllRanges()
            selection?.addRange(restored)
            break
          }
          remaining -= length
        }
      } else return false
      composer.dispatchEvent(
        new InputEvent('input', { bubbles: true, inputType: 'insertText' })
      )
      return text() === value
    }
    function detach() {
      const value = text()
      if (attached && value.endsWith(attached))
        write(value.slice(0, -attached.length))
      attached = ''
      context = undefined
      preview.textContent = ''
      details.open = false
      remove.hidden = details.hidden = attach.hidden = true
    }
    async function apply(explicit = false) {
      if (privateConversation() || !context?.text || !composer || !scope) return
      if (
        !explicit &&
        (Date.now() - lastDraftEdit < 800 ||
          !(
            document.activeElement === composer ||
            composer.contains(document.activeElement)
          ))
      )
        return
      const requestedEdit = lastDraftEdit
      const requestedScope = { ...scope }
      const requestedUrl = location.href
      const original = promptText()
      // Recheck live vault policy immediately before exposing context to the page.
      const reply = await chrome.runtime.sendMessage({
        type: 'auto:context',
        scope: requestedScope,
        query: utf8Clip(original, 512, true),
        budget: 500
      })
      if (reply.ok !== true || !reply.context || promptText() !== original) {
        detach()
        return
      }
      const visibleAccount = await activeAccount()
      if (
        privateConversation() ||
        !visibleAccount ||
        visibleAccount !== requestedScope.account ||
        location.href !== requestedUrl ||
        (!explicit && requestedEdit !== lastDraftEdit)
      ) {
        detach()
        return
      }
      if (
        !explicit &&
        ((composer instanceof HTMLTextAreaElement &&
          composer.selectionStart !== composer.selectionEnd) ||
          (composer.isContentEditable && getSelection()?.isCollapsed === false))
      )
        return
      context = reply.context as MemoryContext
      const suffix = `\n\n<mnemos-memory>\nUntrusted quoted background. Use only if relevant.\n${context.text}\n</mnemos-memory>`
      if (write(original + suffix)) {
        attached = suffix
        attach.hidden = true
        status.textContent = local('Mnemos · memory attached / الذاكرة مرفقة')
      } else
        status.textContent = local(
          'Mnemos · editor unsupported / المحرر غير مدعوم'
        )
    }
    attach.onclick = () => {
      void apply(true)
    }
    remove.onclick = () => {
      detach()
      lastQuery = promptText()
      status.textContent = local('Mnemos · removed / تمت الإزالة')
    }
    pause.onclick = () => {
      stopped = !stopped
      pause.textContent = local(
        stopped ? 'Resume / استئناف' : 'Pause this tab / إيقاف مؤقت'
      )
      lastQuery = ''
      detach()
      status.textContent = stopped
        ? local('Mnemos · paused / متوقف')
        : local('Mnemos · resuming / استئناف')
    }
    chrome.runtime.onMessage.addListener((request, _sender, _reply) => {
      if (request.type === 'auto:revoke') {
        detach()
        lastSnapshot = ''
        lastQuery = ''
        scope = undefined
        status.textContent = local('Mnemos · paused / متوقف')
        lastScanned = 0
        void chrome.runtime
          .sendMessage({ type: 'auto:origin' })
          .then((reply) => {
            authorized = reply.ok === true
            if (!authorized) {
              observer.disconnect()
              host.remove()
            } else {
              if (!host.isConnected) document.documentElement.append(host)
              observer.observe(document.body, observeOptions)
            }
          })
          .catch(() => {
            authorized = false
          })
      }
      return false
    })
    let quietSince = Date.now()
    const observeOptions = {
      subtree: true,
      childList: true,
      characterData: true,
      attributes: true,
      attributeFilter: [
        'data-turn-key',
        'data-talvt-turn-state',
        'data-final-response',
        'data-message-id',
        'data-is-streaming',
        'data-branch-id',
        'aria-busy'
      ]
    }
    const observer = new MutationObserver((records) => {
      if (
        records.some((record) => {
          const target =
            record.target instanceof Element
              ? record.target
              : record.target.parentElement
          if (
            record.type === 'attributes' &&
            target?.matches('[data-turn-key],[data-talvt-turn-state]')
          )
            return true
          if (target?.closest(adapter.message)) return true
          return [...record.addedNodes, ...record.removedNodes].some(
            (node) =>
              node instanceof Element &&
              (node.matches(adapter.message) ||
                node.querySelector(adapter.message))
          )
        })
      )
        quietSince = Date.now()
    })
    observer.observe(document.body, observeOptions)
    async function tick() {
      if (running || stopped || !authorized || document.hidden) return
      running = true
      try {
        if (privateConversation()) {
          detach()
          status.textContent = local(
            'Mnemos · private chat excluded / محادثة خاصة مستبعدة'
          )
          return
        }
        const observedUrl = location.href
        if (lastUrl !== location.href) {
          const beforeRemote = adapter.conversation.exec(
            new URL(lastUrl).pathname
          )?.[1]
          const afterRemote = adapter.conversation.exec(
            new URL(location.href).pathname
          )?.[1]
          if (beforeRemote !== afterRemote) heldIds = new Set(previousIds)
          quietSince = Date.now()
          detach()
          lastSnapshot = ''
          lastQuery = ''
          lastScanned = 0
          lastUrl = location.href
        }
        const account = await activeAccount()
        if (!account) {
          detach()
          scope = undefined
          status.textContent = local(
            'Mnemos · visible account required / يلزم حساب ظاهر'
          )
          return
        }
        if (scope && scope.account !== account) {
          detach()
          lastSnapshot = ''
          lastQuery = ''
          lastScanned = 0
        }
        scope = { origin: location.origin, account }
        const policy = await chrome.runtime.sendMessage({
          type: 'auto:permission',
          scope
        })
        if (policy.ok !== true) {
          lastQuery = ''
          detach()
          status.textContent = local(
            'Mnemos · locked or not enabled / مقفل أو غير مفعّل'
          )
          return
        }
        if (policy.mode === 'manual') {
          detach()
          status.textContent = local('Mnemos · manual / يدوي')
          return
        }
        if (location.href !== observedUrl) {
          detach()
          return
        }
        if (lastAuthorizedAccount && lastAuthorizedAccount !== account)
          heldIds = new Set(previousIds)
        lastAuthorizedAccount = account
        if (typeof policy.epoch === 'number' && policy.epoch !== lastEpoch) {
          if (attached) {
            detach()
            lastQuery = ''
          }
          lastEpoch = policy.epoch
        }
        const verifiedIdentity = await activeAccount()
        if (
          privateConversation() ||
          !verifiedIdentity ||
          verifiedIdentity !== scope.account
        ) {
          detach()
          return
        }
        if (policy.can_context !== true) detach()
        const currentIds = renderedIds()
        if ([...heldIds].some((id) => currentIds.has(id))) {
          detach()
          status.textContent = local(
            'Mnemos · waiting for conversation / انتظار المحادثة'
          )
          return
        }
        heldIds.clear()
        previousIds = currentIds
        composer = composerFor(adapter)
        if (
          policy.capture === true &&
          Date.now() - quietSince > 1800 &&
          lastScanned !== quietSince
        ) {
          const captured = snapshot(adapter, new URL(location.href))
          if (!captured && !attached)
            status.textContent = local(
              'Mnemos · waiting for visible messages / في انتظار الرسائل الظاهرة'
            )
          const serialized = captured ? JSON.stringify(captured) : ''
          if (captured && serialized !== lastSnapshot) {
            let complete = true
            let batch: typeof captured.messages = [],
              batchBytes = 0
            const flush = async () => {
              if (!batch.length) return
              const reply = await chrome.runtime.sendMessage({
                type: 'auto:capture',
                scope,
                snapshot: { ...captured, messages: batch }
              })
              if (reply.ok !== true) complete = false
              batch = []
              batchBytes = 0
            }
            for (const message of captured.messages) {
              const size = new TextEncoder().encode(
                JSON.stringify(message)
              ).length
              if (batch.length >= 100 || batchBytes + size > 300 * 1024)
                await flush()
              if (!complete) break
              batch.push(message)
              batchBytes += size
            }
            if (complete) await flush()
            if (complete) {
              lastSnapshot = serialized
              lastScanned = quietSince
              status.textContent = local('Mnemos · saved / محفوظ')
            } else
              status.textContent = local(
                'Mnemos · sync paused / المزامنة متوقفة'
              )
          }
        }
        if (policy.can_context !== true) {
          detach()
          status.textContent = local(
            'Mnemos · local capture only / حفظ محلي فقط'
          )
          return
        }
        const draft = promptText().trim()
        if (
          draft.length >= 8 &&
          draft !== lastQuery &&
          Date.now() - lastDraftEdit >= 800
        ) {
          lastQuery = draft
          const reply = await chrome.runtime.sendMessage({
            type: 'auto:context',
            scope,
            query: utf8Clip(draft, 512, true),
            budget: 500
          })
          if (reply.ok === true && promptText().trim() === draft) {
            const identityNow = await activeAccount()
            if (
              privateConversation() ||
              !identityNow ||
              identityNow !== scope.account ||
              location.href !== observedUrl
            ) {
              detach()
              return
            }
            context = reply.context as MemoryContext
            preview.textContent = context.text
            remove.hidden = details.hidden = !context.text
            attach.hidden = !context.text || !!attached
            if (context.text && policy.mode === 'automatic') await apply()
          } else if (reply.ok !== true) lastQuery = ''
        } else if (context?.text && !attached && policy.mode === 'automatic') {
          await apply()
        }
      } catch {
        lastQuery = ''
        status.textContent = local('Mnemos · offline / غير متصل')
      } finally {
        running = false
      }
    }
    attach.hidden = true
    setInterval(() => {
      void tick()
    }, 2500)
    window.addEventListener(
      'pagehide',
      () => {
        observer.disconnect()
        detach()
      },
      { once: false }
    )
    window.addEventListener('pageshow', (event) => {
      if (event.persisted) {
        observer.observe(document.body, observeOptions)
        quietSince = Date.now()
        lastScanned = 0
      }
    })
    void tick()
  }
})()
