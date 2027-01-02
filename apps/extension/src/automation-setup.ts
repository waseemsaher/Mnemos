import { hostPattern } from './automation-types.js'
import type { AutomationGrant, Scope } from './automation-types.js'

declare const chrome: {
  runtime: { sendMessage(value: unknown): Promise<Record<string, unknown>> }
  permissions: { request(value: { origins: string[] }): Promise<boolean> }
  tabs: {
    query(options: {
      url: string
    }): Promise<{ id?: number; url?: string; lastAccessed?: number }[]>
    sendMessage(
      id: number,
      message: unknown
    ): Promise<Scope & { label?: string }>
  }
  scripting: {
    executeScript(options: {
      target: { tabId: number }
      files: string[]
    }): Promise<unknown>
  }
}
const el = <T extends HTMLElement>(id: string) =>
  document.getElementById(id) as T
const field = (id: string) => el<HTMLInputElement>(id)
const select = (id: string) => el<HTMLSelectElement>(id)
let current: Scope | undefined
let configured: AutomationGrant[] = []
let arabic = (
  localStorage.getItem('setupLanguage') ?? navigator.language
).startsWith('ar')
function localized(text: string) {
  const parts = text.split(' / ')
  return parts[arabic ? 1 : 0] ?? text
}
function language() {
  document.documentElement.lang = arabic ? 'ar' : 'en'
  document.documentElement.dir = arabic ? 'rtl' : 'ltr'
  for (const node of document.querySelectorAll<HTMLElement>('[data-ar]')) {
    node.dataset.en ??= node.textContent ?? ''
    node.textContent = arabic ? node.dataset.ar! : node.dataset.en
  }
  field('vault-path').placeholder = localized(
    'Default vault / الخزنة الافتراضية'
  )
  el('language').textContent = arabic ? 'English' : 'العربية'
  for (const node of document.querySelectorAll<HTMLElement>('[data-copy]'))
    node.textContent = localized(node.dataset.copy!)
}
function copy(id: string, value: string) {
  el(id).dataset.copy = value
  el(id).textContent = localized(value)
}
const scopeLabel = (g: AutomationGrant) =>
  g.identity === 'shared_profile'
    ? localized('ALL accounts in this browser profile / كل حسابات ملف المتصفح')
    : g.scope.account.slice(0, 8)
let vaultPathEdited = false
field('vault-path').addEventListener('input', () => {
  vaultPathEdited = true
})
const status = (text: string) => {
  el('status').classList.toggle(
    'error',
    text.startsWith('Error') || text.startsWith('Invalid')
  )
  copy('status', text.replace(/^Error: /, ''))
  if (text) el('status').scrollIntoView({ block: 'nearest' })
}
async function send(value: unknown) {
  const response = await chrome.runtime.sendMessage(value)
  if (response.ok !== true) {
    const messages: Record<string, string> = {
      offline:
        'Native bridge unavailable. Check browser registration. / جسر المتصفح غير متاح؛ تحقق من التسجيل.',
      service_offline:
        'Background service is not running. Start mnemos-service. / شغّل الخدمة الخلفية mnemos-service.',
      upgrade_required:
        'Restart the background service with the repaired build to select a custom vault. / أعد تشغيل الخدمة بالإصدار المصحح لاختيار خزنة مخصصة.',
      unlock:
        'Could not unlock the selected file. Check its absolute path and passphrase. No vault was created. / تحقق من المسار الكامل وعبارة المرور؛ لم تُنشأ خزنة جديدة.',
      locked:
        'Vault is locked. Unlock the background session above. / الخزنة مقفلة؛ افتح الجلسة أعلاه.'
    }
    throw Error(
      messages[String(response.error)] ??
        'Operation blocked by permissions or consent. / منعت الصلاحيات أو الموافقة العملية.'
    )
  }
  return response
}
function sources() {
  select('sources').replaceChildren()
  for (const g of configured.filter(
    (g) =>
      g.enabled &&
      (g.scope.origin !== current?.origin ||
        g.scope.account !== current?.account) &&
      g.project === Number(select('project').value)
  )) {
    const option = new Option(
      `${g.scope.origin} · ${scopeLabel(g)}`,
      JSON.stringify(g.scope)
    )
    select('sources').add(option)
  }
  el('extra').hidden = !select('sources').options.length
}
function render() {
  el('grants').replaceChildren()
  el('empty').hidden = configured.length > 0
  for (const g of configured) {
    const row = document.createElement('li')
    row.textContent = `${g.scope.origin} · ${scopeLabel(g)} · ${select('mode').querySelector('option[value="' + g.mode + '"]')?.textContent} · ${localized(g.enabled ? 'enabled / مفعّل' : 'paused / متوقف')} `
    const revoke = document.createElement('button')
    revoke.type = 'button'
    revoke.textContent = localized('Revoke / إلغاء')
    revoke.onclick = () => {
      void send({
        type: 'setup:configure',
        grant: { ...g, enabled: false, sources: [] }
      })
        .then(() => {
          g.enabled = false
          render()
          status('Revoked / تم الإلغاء')
        })
        .catch((e) => status(String(e)))
    }
    if (g.enabled) row.append(revoke)
    el('grants').append(row)
  }
  sources()
}
el<HTMLFormElement>('unlock-form').onsubmit = (event) => {
  event.preventDefault()
  const vault = field('vault-path').value.trim()
  const passphrase = field('secret').value
  field('secret').value = ''
  void send({ type: 'setup:unlock', passphrase, vault })
    .then(showSession)
    .catch((e) => status(String(e)))
}
function showSession(reply: Record<string, unknown>) {
  el('settings').hidden = el('session').hidden = el('accounts').hidden = false
  field('secret').value = ''
  el('unlock-form').hidden = el('resume').hidden = el('switch').hidden = true
  current = undefined
  el('configure').hidden = true
  field('share-profile').checked = false
  const health = reply.service as {
    service?: boolean
    vault?: string
    successful_backups?: number
    failed_backups?: number
  }
  el('active-vault').textContent = health.vault ?? 'memory.vault'
  const counts =
    health.successful_backups || health.failed_backups
      ? ' · ' +
        health.successful_backups +
        ' ✓ · ' +
        health.failed_backups +
        ' ×'
      : ''
  copy(
    'service-health',
    health.service
      ? 'Service connected' + counts + ' / الخدمة متصلة' + counts
      : 'Browser session / جلسة المتصفح'
  )
  select('project').replaceChildren()
  for (const project of reply.projects as { id: number; name: string }[])
    select('project').add(new Option(project.name, String(project.id)))
  configured = reply.grants as AutomationGrant[]
  render()
  status(
    (reply.projects as unknown[]).length
      ? ''
      : 'Vault opened. Create a project in this same vault using the desktop, then unlock here again. / افتُتحت الخزنة. أنشئ مشروعًا فيها بالتطبيق ثم افتح الجلسة هنا مجددًا.'
  )
}
select('project').onchange = sources
let inspection = 0
function invalidate() {
  inspection++
  current = undefined
  el('configure').hidden = true
  status('')
}
field('share-profile').onchange = invalidate
select('origin').onchange = () => {
  field('share-profile').checked = false
  el('local-port').hidden = !select('origin').value.startsWith('http:')
  invalidate()
}
field('port').oninput = invalidate
function hint() {
  copy(
    'mode-hint',
    select('mode').value === 'automatic'
      ? 'Attaches relevant memory after you pause typing. You can remove it before sending. / تُرفق الذاكرة تلقائيًا عند توقف الكتابة ويمكنك حذفها قبل الإرسال.'
      : select('mode').value === 'manual'
        ? 'Use the popup to save or search manually. / استخدم نافذة الإضافة للحفظ والبحث يدويًا.'
        : 'Preview suggested memories before attaching them. / راجع الذكريات المقترحة قبل إرفاقها.'
  )
}
select('mode').onchange = hint
el('inspect').onclick = () => {
  current = undefined
  el('configure').hidden = true
  const attempt = ++inspection
  let origin = select('origin').value
  if (origin.startsWith('http:')) {
    const port = Number(field('port').value)
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      status('Invalid port / منفذ غير صالح')
      return
    }
    const url = new URL(origin)
    url.port = String(port)
    origin = url.origin
  }
  // Invoke the optional permission request directly from this user gesture.
  void chrome.permissions
    .request({ origins: [hostPattern(origin)] })
    .then(async (allowed) => {
      if (!allowed) throw Error('Website permission denied / لم يُسمح بالموقع')
      const tab = (await chrome.tabs.query({ url: hostPattern(origin) }))
        .sort((a, b) => (b.lastAccessed ?? 0) - (a.lastAccessed ?? 0))
        .find((t) => t.url && new URL(t.url).origin === origin)
      if (!tab?.id) throw Error('Open this website first / افتح الموقع أولًا')
      await chrome.scripting.executeScript({
        target: { tabId: tab.id },
        files: ['capture-bundle.js']
      })
      const identity = field('share-profile').checked
        ? ((await send({
            type: 'setup:profile',
            origin,
            shareAllAccounts: true
          })) as unknown as Scope & { label?: string })
        : await chrome.tabs.sendMessage(tab.id, { type: 'auto:inspect' })
      if (!identity.account || identity.origin !== origin)
        throw Error(
          'This page does not expose a unique account email. Keep accounts separate and pause, or explicitly choose the shared-account option above. / لا تعرض الصفحة بريدًا فريدًا. أبقِ الحسابات منفصلة أو اختر مشاركة الحسابات صراحةً.'
        )
      if (attempt !== inspection) return
      current = { origin: identity.origin, account: identity.account }
      el<HTMLFormElement>('configure').reset()
      sources()
      hint()
      status('')
      const name = identity.label ?? identity.account.slice(0, 8)
      copy(
        'identity',
        name
          .split(' / ')
          .map((label) => origin + ' · ' + label)
          .join(' / ')
      )
      el('configure').hidden = false
      el('configure').scrollIntoView({ block: 'nearest' })
    })
    .catch((e) => status(String(e)))
}
el<HTMLFormElement>('configure').onsubmit = (event) => {
  event.preventDefault()
  if (!current) return
  const grant: AutomationGrant = {
    scope: current,
    identity: field('share-profile').checked ? 'shared_profile' : 'account',
    project: Number(select('project').value),
    mode: select('mode').value as AutomationGrant['mode'],
    include_manual: field('manual-source').checked,
    capture: field('capture').checked,
    extract: field('extract').checked,
    enabled: true,
    sources: [...select('sources').selectedOptions].map(
      (o) => JSON.parse(o.value) as Scope
    )
  }
  if (field('self').checked) grant.sources.push(current)
  void send({
    type: 'setup:configure',
    grant,
    shareAllAccounts: field('share-profile').checked
  })
    .then(() => {
      configured = configured.filter(
        (g) =>
          g.scope.origin !== grant.scope.origin ||
          g.scope.account !== grant.scope.account
      )
      configured.push(grant)
      render()
      status('Saved. Return to the website. / تم الحفظ. عد إلى الموقع.')
    })
    .catch((e) => status(String(e)))
}
el('lock').onclick = () => {
  void send({ type: 'setup:lock' })
    .then(() => {
      invalidate()
      el('settings').hidden =
        el('session').hidden =
        el('accounts').hidden =
          true
      el('unlock-form').hidden = false
      el('active-vault').textContent = ''
      configured = []
      render()
      status('Locked / مقفل')
    })
    .catch((e) => status(String(e)))
}

language()
el('language').onclick = () => {
  arabic = !arabic
  localStorage.setItem('setupLanguage', arabic ? 'ar' : 'en')
  const chosen = new Set(
    [...select('sources').selectedOptions].map((o) => o.value)
  )
  language()
  render()
  for (const opt of select('sources').options)
    opt.selected = chosen.has(opt.value)
}
field('vault-path').addEventListener('input', () => {
  el('resume').hidden = true
})
function showUnlock() {
  el('resume').hidden = el('switch').hidden = true
  el('unlock-form').hidden = false
}
el('switch').onclick = showUnlock
el('resume').onclick = () => {
  void send({ type: 'setup:resume' })
    .then(showSession)
    .catch((e) => {
      showUnlock()
      status(String(e))
    })
}
void send({ type: 'setup:status' })
  .then((reply) => {
    if (!vaultPathEdited && typeof reply.vault === 'string')
      field('vault-path').value = reply.vault
    if (!vaultPathEdited)
      void send({ type: 'setup:resume', checkOnly: true })
        .then(() => {
          if (
            !vaultPathEdited &&
            el('settings').hidden &&
            !field('secret').value
          ) {
            el('resume').hidden = el('switch').hidden = false
            el('unlock-form').hidden = true
          }
        })
        .catch(() => {})
  })
  .catch(() => {})
