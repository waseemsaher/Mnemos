import { adapters } from './adapters.js'
import { bytes, estimate, previewWarning } from './limits.js'
import { HostError, Native, type ContextRequest, type Hit, type Mode, type Runtime } from './native.js'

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

for (const [key, adapter] of Object.entries(adapters)) {
  select('source').add(new Option(adapter.label, key))
}
const project = select('project')
const transcript = el<HTMLTextAreaElement>('transcript')
const preview = el<HTMLTextAreaElement>('preview')
const results = el('results')
const sources = el('sources')
const modes: Record<Mode, string> = {
  local: 'Save and search locally. Copying context is disabled.',
  review: 'Preview context for another app. You decide what to copy.',
  incognito: 'Read-only search. No saving or copying context.'
}
const errors: Record<string, string> = {
  unlock: 'Cannot unlock. Check your passphrase and default vault.',
  failed: 'The operation failed. Check the input and try again.',
  invalid: 'Check your input or run a fresh search.',
  denied: 'This session mode does not allow that action.',
  project: 'Project unavailable. Lock and reconnect to refresh.',
  too_large: 'Too many results. Narrow your search in the desktop app.'
}
let native: Native | undefined
let mode: Mode = 'local'
let selection: Hit | undefined
let warnTimer = 0
let lockTimer = 0
let currentPreview: { prompt: ContextRequest; original: string } | undefined

function notice(message = '', error = false) {
  el('notice').textContent = message
  el('notice').hidden = !message
  el('notice').classList.toggle('error', error)
}

function status(message: string, connected = false) {
  el('connection').textContent = message
  el('connection').classList.toggle('connected', connected)
}

function busy(disabled: boolean) {
  document.querySelectorAll('fieldset').forEach(field => { field.disabled = disabled })
}

function clearPreview() {
  currentPreview = undefined
  preview.value = ''
  el('target').textContent = ''
  el('estimate').textContent = ''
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

function clearProject() {
  for (const id of ['search', 'save', 'prepare']) form(id).reset()
  results.replaceChildren()
  clearPreview()
  clearSelection()
  notice()
}

function disconnect(message = '', error = false) {
  native?.close()
  native = undefined
  window.clearTimeout(warnTimer)
  window.clearTimeout(lockTimer)
  el('warning').hidden = true
  clearProject()
  form('unlock').reset()
  mode = 'local'
  el('mode-help').textContent = modes.local
  project.replaceChildren()
  el('workspace').hidden = true
  el('unlock').hidden = true
  el('lock').hidden = true
  el('reconnect').hidden = false
  status('Locked')
  notice(message, error)
  busy(true)
}

function armLock() {
  window.clearTimeout(warnTimer)
  window.clearTimeout(lockTimer)
  el('warning').hidden = true
  warnTimer = window.setTimeout(() => { el('warning').hidden = false }, 95_000)
  lockTimer = window.setTimeout(() => disconnect('Session locked for inactivity.'), 115_000)
}

function unavailable() {
  disconnect('Native host unavailable. Check installation and reconnect.', true)
  status('Disconnected')
}

// Keep one outstanding request and discard late responses on lock.
async function perform(task: (api: Native) => Promise<() => void>) {
  const api = native
  if (!api) return
  busy(true)
  button('extend').disabled = true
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
    if (code === 'too_large') return disconnect(errors[code], true)
    busy(false)
    notice(errors[code], true)
  } finally {
    button('extend').disabled = false
  }
}

function connect() {
  disconnect()
  el('reconnect').hidden = true
  status('Connecting')
  try {
    native = new Native(chrome.runtime, unavailable)
  } catch {
    unavailable()
    return
  }
  void perform(async api => {
    const result = await api.request({ op: 'hello' })
    if (result.protocol !== 2) throw new HostError('offline')
    return () => {
      status('Connected', true)
      el('unlock').hidden = false
      input('passphrase').focus()
    }
  })
}

type Section = 'search' | 'save' | 'prepare' | 'review'
function show(section: Section) {
  notice()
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

function unlocked(choices: { id: number; name: string }[]) {
  if (!choices.length) return disconnect('Create a project in your default vault first.')
  status(select('mode').selectedOptions[0]!.text, true)
  el('unlock').hidden = true
  el('workspace').hidden = false
  el('lock').hidden = false
  button('show-save').hidden = mode === 'incognito'
  button('show-prepare').hidden = mode !== 'review'
  for (const choice of choices) {
    project.add(new Option(choice.name, String(choice.id)))
  }
  if (choices.length > 1) {
    const prompt = new Option('Choose a project…', '', true, true)
    prompt.disabled = true
    project.add(prompt, 0)
    project.selectedIndex = 0
  }
  selectProject()
}

function selectProject() {
  clearProject()
  show('search')
  el('actions').hidden = !project.value
  if (!project.value) {
    form('search').hidden = true
    project.focus()
  }
}

function submit(id: string, handler: () => void) {
  form(id).addEventListener('submit', event => {
    event.preventDefault()
    handler()
  })
}

select('mode').onchange = () => {
  mode = select('mode').value as Mode
  el('mode-help').textContent = modes[mode]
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

function renderHit(hit: Hit) {
  const row = document.createElement('li')
  const title = document.createElement('h2')
  const body = document.createElement('p')
  title.dir = body.dir = 'auto'
  title.textContent = hit.title
  body.textContent = hit.excerpt
  const meta = document.createElement('small')
  meta.textContent = hit.source + (hit.timestamp === null ? '' : ' · ' + new Date(hit.timestamp * 1000).toLocaleDateString())
  row.append(title, meta, body)
  if (mode === 'review') {
    const prepare = document.createElement('button')
    prepare.type = 'button'
    prepare.className = 'quiet'
    prepare.textContent = 'Continue conversation'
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
  const query = input('query').value.trim()
  if (!query || bytes(query) > 512) return notice('Use a keyword up to 512 bytes.', true)
  void perform(async api => {
    const hits = await api.request({ op: 'search', project: Number(project.value), query })
    return () => {
      if (!hits.length) notice('No shareable results in this project.')
      hits.forEach(renderHit)
    }
  })
})

// A browser's maxlength may truncate a large paste without telling the user.
// Refuse an oversized replacement as a whole and preserve the current draft.
transcript.onpaste = event => {
  const incoming = event.clipboardData?.getData('text/plain')
  if (!incoming) return
  const value = transcript.value.slice(0, transcript.selectionStart) + incoming +
    transcript.value.slice(transcript.selectionEnd)
  if (value.length > 131072 || bytes(value) > 131072) {
    event.preventDefault()
    notice('Paste exceeds 128 KiB. Import the file in Mnemos instead.', true)
  }
}

submit('save', () => {
  if (!project.value || mode === 'incognito') return
  const title = input('title').value.trim()
  const source = select('source').value
  if (source !== 'chatgpt' && source !== 'other') return notice('Choose a source.', true)
  const data = transcript.value
  const sensitive = input('sensitive').checked
  if (!title || bytes(title) > 200) return notice('Use a title up to 200 bytes.', true)
  if (!data.trim() || bytes(data) > 131072) return notice('Paste up to 128 KiB of text.', true)
  void perform(async api => {
    const result = await api.request({ op: 'import', project: Number(project.value), title, source, data, sensitive })
    return () => {
      if (!result.accepted) return notice('Save failed. Check access and retry.', true)
      clearProject()
      notice('Saved locally. Identical imports are stored once.' +
        (sensitive ? ' Hidden from extension search and context.' : ' Detected sensitive text stays private.'))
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
  el('estimate').textContent = '~' + estimate(text) + ' / ' + budget + ' tokens'
  el('estimate').classList.toggle('over', estimate(text) > budget)
  el('preview-warning').textContent = warning
  el('preview-warning').hidden = !warning
  button('copy').disabled = !!warning || !text.trim() || !currentPreview || mode !== 'review'
}

submit('prepare', () => {
  if (mode !== 'review' || !project.value) return
  const destination = input('destination').value.trim()
  if (!destination) return notice('Add an app and account reminder.', true)
  const prompt = contextRequest()
  if (prompt.query && bytes(prompt.query) > 512) return notice('Use up to 512 bytes of keywords.', true)
  requestPreview(prompt, destination)
})

function requestPreview(prompt: ContextRequest, destination: string) {
  void perform(async api => {
    const context = await api.request(prompt)
    return () => {
      if (!context.text.trim()) {
        show('prepare')
        return notice('No shareable context found. Try different keywords.')
      }
      clearPreview()
      currentPreview = { prompt, original: JSON.stringify(context) }
      preview.value = context.text
      el('target').textContent = 'For ' + destination
      el('references').textContent = 'Sources (' + context.sources.length + ')'
      context.sources.forEach((source, index) => {
        const item = document.createElement('li')
        item.dir = 'auto'
        item.textContent = '[' + (index + 1) + '] ' + source.title + ' · ' + source.source +
          ' · conversation ' + source.conversation + ', message ' + source.message
        const remove = document.createElement('button')
        remove.type = 'button'
        remove.className = 'quiet'
        remove.textContent = 'Remove [' + (index + 1) + '] and rebuild'
        remove.onclick = () => {
          if (preview.value !== context.text) {
            notice('Draft edited. Remove unwanted lines directly in your draft.', true)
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
  // Recheck sources before approval in case another client changed permissions.
  void perform(async api => {
    const fresh = await api.request(snapshot.prompt)
    return () => {
      if (JSON.stringify(fresh) !== snapshot.original) {
        show('prepare')
        return notice('Sources changed. Review a new preview.', true)
      }
      void navigator.clipboard.writeText(content).then(() => {
        if (native === api) notice('Copied. Check the destination account before pasting.')
      }).catch(() => {
        if (native !== api) return
        preview.select()
        notice('Clipboard access blocked. Copy the selected text manually.', true)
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
    await api.request({ op: 'hello' })
    return () => {}
  })
}
window.addEventListener('pagehide', () => disconnect())
connect()
