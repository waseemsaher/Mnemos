import { adapters } from './adapters.js'
import { label, language, translate, type Key } from './i18n.js'
import { bytes, estimate, previewWarning } from './limits.js'
import { HostError, Native, type ContextRequest, type Hit, type Mode, type Policy, type Project, type Runtime } from './native.js'

declare const chrome: { runtime: Runtime }
function el<T extends HTMLElement = HTMLElement>(id: string): T {
  const element = document.getElementById(id)
  if (!element) throw new Error('Missing popup control')
  return element as T
}
const input = (id: string) => el<HTMLInputElement>(id)
const select = (id: string) => el<HTMLSelectElement>(id)
const form = (id: string) => el<HTMLFormElement>(id)
const button = (id: string) => el<HTMLButtonElement>(id)
const project = select('project')
const transcript = el<HTMLTextAreaElement>('transcript')
const preview = el<HTMLTextAreaElement>('preview')
const results = el('results')
const sources = el('sources')
const recent = el('recent')
const modes: Record<Mode, Key> = { local: 'localHelp', review: 'reviewHelp', incognito: 'incognitoHelp' }
const errors: Record<string, Key> = {
  policy_changed: 'policyChanged', unlock: 'unlock', failed: 'failed', invalid: 'invalid', denied: 'denied', project: 'project',
  project_access: 'project_access', read_only: 'readOnly', imports_blocked: 'blockedImport',
  local_only: 'localOnly', too_large: 'too_large', version: 'version', locked: 'locked'
}
let native: Native | undefined
let mode: Mode = 'local'
let policy: Policy | undefined
let selection: Hit | undefined
let warnTimer = 0
let lockTimer = 0
let currentPreview: { prompt: ContextRequest; original: string; privacy: Policy['privacy'] } | undefined

for (const [key, adapter] of Object.entries(adapters)) {
  const option = new Option(adapter.label, key)
  if (key === 'other') label(option, 'other')
  select('source').add(option)
}

function clearText(id: string) {
  const node = el(id)
  delete node.dataset.text
  delete node.dataset.numbers
  node.textContent = ''
}

function notice(message?: Key, error = false) {
  if (message) label(el('notice'), message)
  else clearText('notice')
  el('notice').hidden = !message
  el('notice').classList.toggle('error', error)
}

function status(message: Key, connected = false) {
  label(el('connection'), message)
  el('connection').classList.toggle('connected', connected)
}

function busy(disabled: boolean) {
  document.querySelectorAll('fieldset').forEach(field => { field.disabled = disabled })
  button('extend').disabled = disabled
}

function clearPreview() {
  currentPreview = undefined
  preview.value = ''
  for (const id of ['target-name', 'estimate', 'references', 'preview-warning']) clearText(id)
  sources.replaceChildren()
  el('references').closest('details')!.open = false
  button('copy').disabled = true
  el('review').hidden = true
}

function clearSelection() {
  selection = undefined
  el('selection').hidden = true
  el('selected').textContent = ''
  input('focus-query').parentElement!.hidden = false
}

function hideRecent() {
  button('show-recent').setAttribute('aria-expanded', 'false')
  recent.hidden = true
  recent.replaceChildren()
}

function clearProject() {
  for (const id of ['search', 'save', 'prepare']) {
    form(id).reset()
    form(id).hidden = true
  }
  el('actions').hidden = true
  el('policy').hidden = true
  clearText('profile')
  clearText('access')
  policy = undefined
  results.replaceChildren()
  hideRecent()
  clearPreview()
  clearSelection()
  notice()
}

function disconnect(message?: Key, error = false) {
  native?.close()
  native = undefined
  window.clearTimeout(warnTimer)
  window.clearTimeout(lockTimer)
  el('warning').hidden = true
  clearProject()
  form('unlock').reset()
  mode = 'local'
  label(el('mode-help'), modes.local)
  project.replaceChildren()
  el('workspace').hidden = true
  el('unlock').hidden = true
  el('lock').hidden = true
  el('reconnect').hidden = false
  status('locked')
  notice(message, error)
  busy(true)
}

function armLock() {
  window.clearTimeout(warnTimer)
  window.clearTimeout(lockTimer)
  el('warning').hidden = true
  warnTimer = window.setTimeout(() => { el('warning').hidden = false }, 95_000)
  lockTimer = window.setTimeout(() => disconnect('idle'), 115_000)
}

function unavailable() {
  disconnect('offline', true)
  status('disconnected')
}

// Keep one outstanding request and discard late responses on lock.
async function perform(task: (api: Native) => Promise<() => void>) {
  const api = native
  if (!api) return
  busy(true)
  notice()
  try {
    const update = await task(api)
    if (api === native) {
      busy(false)
      armLock()
      update()
    }
  } catch (error) {
    if (api !== native) return
    const code = error instanceof HostError ? error.message : ''
    if (!Object.hasOwn(errors, code)) return unavailable()
    if (['policy_changed', 'project_access', 'project', 'locked', 'too_large', 'version', 'read_only', 'imports_blocked', 'local_only'].includes(code)) {
      return disconnect(errors[code], true)
    }
    busy(false)
    if (currentPreview) show('prepare')
    notice(errors[code], true)
  }
}

function connect() {
  disconnect()
  el('reconnect').hidden = true
  status('connecting')
  try {
    native = new Native(chrome.runtime, unavailable)
  } catch {
    unavailable()
    return
  }
  void perform(async api => {
    const result = await api.request({ op: 'hello' })
    if (result.protocol !== 2) throw new HostError('version')
    return () => {
      status('connected', true)
      el('unlock').hidden = false
      input('passphrase').focus()
    }
  })
}

type Section = 'search' | 'save' | 'prepare' | 'review'
function show(section: Section) {
  notice()
  hideRecent()
  if (section !== 'review') clearPreview()
  if (section === 'search' || section === 'save') clearSelection()
  if (section !== 'search') results.replaceChildren()
  for (const id of ['search', 'save', 'prepare', 'review']) {
    el(id).hidden = section !== id
    if (id !== 'review') button('show-' + id).setAttribute('aria-pressed',
      String(section === id || (section === 'review' && id === 'prepare')))
  }
  const focus = { search: 'query', save: 'title', prepare: selection ? 'destination' : 'focus-query', review: 'preview' }
  el(focus[section]).focus()
}

function unlocked(choices: Project[]) {
  if (!choices.length) return disconnect('noProjects')
  status(mode, true)
  el('unlock').hidden = true
  el('workspace').hidden = false
  el('lock').hidden = false
  for (const choice of choices) {
    const option = new Option(choice.name, String(choice.id))
    option.dir = 'auto'
    project.add(option)
  }
  if (choices.length > 1) {
    const prompt = new Option('', '', true, true)
    label(prompt, 'choose')
    prompt.disabled = true
    project.add(prompt, 0)
    project.selectedIndex = 0
  }
  selectProject()
}

async function getPolicy(api: Native): Promise<Policy> {
  const id = Number(project.value)
  try {
    const current = await api.request({ op: 'project_info', project: id })
    if (current.id !== id || current.id !== Number(project.value)) throw new HostError('project')
    return current
  } catch (error) {
    if (error instanceof HostError && error.message === 'invalid') throw new HostError('version')
    throw error
  }
}

// A manual session extension must not keep a revoked project open.
async function checkSelection(api: Native) {
  if (!policy) return
  const next = await getPolicy(api)
  if (policy.can_context && next.privacy === 'local_only') throw new HostError('local_only')
  if (next.privacy !== policy.privacy || next.access !== policy.access || next.can_import !== policy.can_import) {
    throw new HostError('policy_changed')
  }
}

function applyPolicy(next: Policy) {
  policy = next
  const save = mode !== 'incognito' && next.can_import
  const share = mode === 'review' && next.can_context
  el('actions').hidden = false
  button('show-save').hidden = !save
  button('show-prepare').hidden = !share
  input('sensitive').disabled = next.privacy === 'private_cloud'
  if (input('sensitive').disabled) input('sensitive').checked = true
  el('profile').hidden = next.privacy === 'standard'
  if (next.privacy === 'local_only') label(el('profile'), 'localOnly')
  if (next.privacy === 'private_cloud') label(el('profile'), save ? 'privateCloud' : 'privateCloudRead')
  el('access').hidden = save || mode === 'incognito'
  if (!el('access').hidden) label(el('access'), next.access === 'read' ? 'readOnly' : 'blockedImport')
  el('policy').hidden = el('profile').hidden && el('access').hidden
}

function selectProject() {
  clearProject()
  if (!project.value) return project.focus()
  void perform(async api => {
    const next = await getPolicy(api)
    return () => {
      applyPolicy(next)
      show('search')
    }
  })
}

button('show-recent').onclick = () => {
  if (!recent.hidden) return hideRecent()
  void perform(async api => {
    await checkSelection(api)
    const suggestions = await api.request({ op: 'recent_projects' })
    return () => {
      if (!suggestions.length) return notice('noneRecent')
      for (const item of suggestions) {
        const row = document.createElement('li')
        const choose = document.createElement('button')
        choose.type = 'button'
        choose.dir = 'auto'
        choose.textContent = item.name
        choose.title = item.name
        choose.onclick = () => {
          if (project.value === String(item.id)) {
            hideRecent()
            project.focus()
          } else {
            project.value = String(item.id)
            selectProject()
          }
        }
        row.append(choose)
        recent.append(row)
      }
      recent.hidden = false
      button('show-recent').setAttribute('aria-expanded', 'true')
      recent.querySelector('button')?.focus()
    }
  })
}

function submit(id: string, handler: () => void) {
  form(id).addEventListener('submit', event => {
    event.preventDefault()
    handler()
  })
}

select('mode').onchange = () => {
  mode = select('mode').value as Mode
  label(el('mode-help'), modes[mode])
}

submit('unlock', () => {
  const passphrase = input('passphrase').value
  input('passphrase').value = ''
  mode = select('mode').value as Mode
  void perform(async api => {
    const choices = await api.request({ op: 'unlock', mode, passphrase })
    return () => unlocked(choices)
  })
})

function isolated(text: string) {
  const node = document.createElement('bdi')
  node.textContent = text
  return node
}

function renderHit(hit: Hit) {
  const row = document.createElement('li')
  const title = document.createElement('h2')
  const body = document.createElement('p')
  title.dir = body.dir = 'auto'
  title.textContent = hit.title
  body.textContent = hit.excerpt
  const meta = document.createElement('small')
  meta.append(isolated(hit.source))
  if (hit.timestamp !== null) {
    const date = new Date(hit.timestamp * 1000)
    if (!Number.isNaN(+date)) {
      const time = document.createElement('time')
      time.dateTime = date.toISOString()
      time.textContent = date.toLocaleDateString(language)
      meta.append(' · ', time)
    }
  }
  row.append(title, meta, body)
  if (policy?.can_context && mode === 'review') {
    const prepare = document.createElement('button')
    prepare.type = 'button'
    prepare.className = 'quiet'
    label(prepare, 'continueThread')
    prepare.onclick = () => {
      selection = hit
      el('selection').hidden = false
      el('selected').textContent = hit.title
      input('focus-query').parentElement!.hidden = true
      show('prepare')
    }
    row.append(prepare)
  }
  results.append(row)
}

submit('search', () => {
  results.replaceChildren()
  hideRecent()
  const query = input('query').value.trim()
  if (!query || bytes(query) > 512) return notice('queryLength', true)
  void perform(async api => {
    const next = await getPolicy(api)
    const hits = await api.request({ op: 'search', project: next.id, query })
    return () => {
      applyPolicy(next)
      if (!hits.length) notice('noHits')
      hits.forEach(renderHit)
    }
  })
})

// Refuse oversized replacement as a whole rather than silently truncating a paste.
transcript.onpaste = event => {
  const incoming = event.clipboardData?.getData('text/plain')
  if (!incoming) return
  const value = transcript.value.slice(0, transcript.selectionStart) + incoming +
    transcript.value.slice(transcript.selectionEnd)
  if (value.length > 131072 || bytes(value) > 131072) {
    event.preventDefault()
    notice('oversize', true)
  }
}

submit('save', () => {
  if (!project.value || mode === 'incognito' || !policy?.can_import) return
  const title = input('title').value.trim()
  const source = select('source').value
  if (source !== 'chatgpt' && source !== 'other') return notice('chooseSource', true)
  const data = transcript.value
  const sensitive = input('sensitive').checked
  if (!title || bytes(title) > 200) return notice('titleLength', true)
  if (!data.trim() || bytes(data) > 131072) return notice('pasteLength', true)
  void perform(async api => {
    const next = await getPolicy(api)
    if (!next.can_import) throw new HostError(next.access === 'read' ? 'read_only' : 'imports_blocked')
    const protect = sensitive || next.privacy === 'private_cloud'
    const result = await api.request({ op: 'import', project: next.id, title, source, data, sensitive: protect })
    return () => {
      if (!result.accepted) return notice('failed', true)
      clearProject()
      applyPolicy(next)
      show('save')
      notice(protect ? 'savedPrivate' : 'saved')
    }
  })
})

function contextRequest(): ContextRequest {
  const query = input('focus-query').value.trim()
  return {
    op: 'context' as const,
    project: Number(project.value),
    budget: Number(select('budget').value),
    level: Number(select('level').value),
    ...(selection ? { conversation: selection.conversation } : query ? { query } : {})
  }
}

function measure() {
  const text = preview.value
  const budget = Number(select('budget').value)
  const warning = previewWarning(text, budget)
  label(el('estimate'), 'estimate', estimate(text), budget)
  el('estimate').classList.toggle('over', estimate(text) > budget)
  el('preview-warning').textContent = warning
  el('preview-warning').hidden = !warning
  button('copy').disabled = !!warning || !text.trim() || !currentPreview || mode !== 'review' || !policy?.can_context
}

submit('prepare', () => {
  if (mode !== 'review' || !project.value || !policy?.can_context) return
  const destination = input('destination').value.trim()
  if (!destination) return notice('needDestination', true)
  const prompt = contextRequest()
  if (prompt.query && bytes(prompt.query) > 512) return notice('queryLength', true)
  requestPreview(prompt, destination)
})

function requestPreview(prompt: ContextRequest, destination: string) {
  void perform(async api => {
    const next = await getPolicy(api)
    if (!next.can_context) throw new HostError('local_only')
    const context = await api.request(prompt)
    return () => {
      applyPolicy(next)
      if (!context.text.trim()) {
        show('prepare')
        return notice('empty')
      }
      clearPreview()
      currentPreview = { prompt, original: JSON.stringify(context), privacy: next.privacy }
      preview.value = context.text
      el('target-name').textContent = destination
      label(el('references'), 'sources', context.sources.length)
      context.sources.forEach((source, index) => {
        const item = document.createElement('li')
        const reference = document.createElement('span')
        label(reference, 'reference', source.conversation, source.message)
        item.append('[' + (index + 1) + '] ', isolated(source.title), ' · ', isolated(source.source), ' · ', reference)
        const remove = document.createElement('button')
        remove.type = 'button'
        remove.className = 'quiet'
        label(remove, 'remove', index + 1)
        remove.onclick = () => {
          if (preview.value !== context.text) {
            notice('draftEdited', true)
            return
          }
          requestPreview({ ...prompt, exclude: [...(prompt.exclude ?? []), source.message] }, destination)
        }
        item.append(document.createElement('br'), remove)
        sources.append(item)
      })
      measure()
      show('review')
    }
  })
}

button('copy').onclick = () => {
  const snapshot = currentPreview
  if (mode !== 'review' || !snapshot || button('copy').disabled) return
  const content = preview.value
  if (!content.trim() || previewWarning(content, snapshot.prompt.budget)) return
  // Recheck the profile and exact sources in case another client changed permissions.
  void perform(async api => {
    const next = await getPolicy(api)
    if (!next.can_context) throw new HostError('local_only')
    const fresh = await api.request(snapshot.prompt)
    return () => {
      applyPolicy(next)
      if (next.privacy !== snapshot.privacy || JSON.stringify(fresh) !== snapshot.original) {
        show('prepare')
        return notice('changed', true)
      }
      if (!navigator.clipboard?.writeText) {
        preview.select()
        return notice('clipboard', true)
      }
      void navigator.clipboard.writeText(content).then(() => {
        if (native === api) notice('copied')
      }).catch(() => {
        if (native !== api) return
        preview.select()
        notice('clipboard', true)
      })
    }
  })
}

project.onchange = selectProject
preview.oninput = measure
button('show-search').onclick = () => show('search')
button('show-save').onclick = () => show('save')
button('show-prepare').onclick = () => show('prepare')
button('clear-selection').onclick = clearSelection
button('back').onclick = () => show('prepare')
button('lock').onclick = () => disconnect()
button('reconnect').onclick = connect
button('extend').onclick = () => {
  void perform(async api => {
    if (policy) await checkSelection(api)
    else await api.request({ op: 'hello' })
    const snapshot = currentPreview
    const fresh = snapshot ? await api.request(snapshot.prompt) : undefined
    return () => {
      hideRecent()
      if (snapshot && JSON.stringify(fresh) !== snapshot.original) {
        show('prepare')
        notice('changed', true)
      }
    }
  })
}
button('language').onclick = () => {
  translate(language === 'en' ? 'ar' : 'en')
  if (currentPreview) measure()
  results.querySelectorAll('time').forEach(time => {
    time.textContent = new Date(time.dateTime).toLocaleDateString(language)
  })
}
translate(navigator.language.split('-')[0] === 'ar' ? 'ar' : 'en')
window.addEventListener('pagehide', () => disconnect())
connect()
