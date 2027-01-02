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
const scopeLabel = (g: AutomationGrant) =>
  g.identity === 'shared_profile'
    ? 'ALL accounts in this browser profile / كل حسابات ملف المتصفح'
    : g.scope.account.slice(0, 8)
let vaultPathEdited = false
field('vault-path').addEventListener('input', () => {
  vaultPathEdited = true
})
const status = (text: string) => {
  el('status').textContent = text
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
    (g) => g.enabled && g.project === Number(select('project').value)
  )) {
    const option = new Option(
      `${g.scope.origin} · ${scopeLabel(g)}`,
      JSON.stringify(g.scope)
    )
    select('sources').add(option)
  }
}
function render() {
  el('grants').replaceChildren()
  for (const g of configured) {
    const row = document.createElement('li')
    row.textContent = `${g.scope.origin} · ${scopeLabel(g)} · ${g.mode} · ${g.enabled ? 'enabled / مفعّل' : 'paused / متوقف'} `
    const revoke = document.createElement('button')
    revoke.type = 'button'
    revoke.textContent = 'Revoke / إلغاء'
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
    row.append(revoke)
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
    .then((reply) => {
      el('settings').hidden = false
      const health = reply.service as {
        service?: boolean
        successful_backups?: number
        failed_backups?: number
        vault?: string
      }
      el('active-vault').textContent =
        `Active vault / الخزنة الحالية: ${health.vault ?? 'default / افتراضية'}${vault ? ' · ' + vault : ''}`
      el('service-health').textContent = health.service
        ? `Background service connected / الخدمة الخلفية متصلة · ${health.successful_backups ?? 0} backups · ${health.failed_backups ?? 0} failures`
        : 'Direct browser session / جلسة متصفح مباشرة'
      select('project').replaceChildren()
      for (const project of reply.projects as { id: number; name: string }[])
        select('project').add(new Option(project.name, String(project.id)))
      configured = reply.grants as AutomationGrant[]
      render()
      status(
        (reply.projects as unknown[]).length
          ? 'Unlocked / مفتوح'
          : 'Vault opened. Create a project in this same vault using the desktop, then unlock here again. / افتُتحت الخزنة. أنشئ مشروعًا فيها بالتطبيق ثم افتح الجلسة هنا مجددًا.'
      )
    })
    .catch((e) => status(String(e)))
}
select('project').onchange = sources
field('share-profile').onchange = () => {
  current = undefined
  el('configure').hidden = true
}
el('inspect').onclick = () => {
  current = undefined
  el('configure').hidden = true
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
      current = { origin: identity.origin, account: identity.account }
      el('identity').textContent =
        `${origin} · ${identity.label ?? identity.account.slice(0, 8)}`
      el('configure').hidden = false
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
        (g) => JSON.stringify(g.scope) !== JSON.stringify(grant.scope)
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
      el('settings').hidden = true
      status('Locked / مقفل')
    })
    .catch((e) => status(String(e)))
}

void send({ type: 'setup:status' })
  .then((reply) => {
    if (!vaultPathEdited && typeof reply.vault === 'string')
      field('vault-path').value = reply.vault
  })
  .catch(() => {})
