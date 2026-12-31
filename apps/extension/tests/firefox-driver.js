// Test-only companion in the temporary copy of the extension. None of this
// script, its synthetic input or the test launch handler ships in dist.
const get = id => document.getElementById(id)
const waitFor = condition => new Promise((resolve, reject) => {
  const check = () => {
    if (!condition()) return
    observer.disconnect()
    clearTimeout(timer)
    resolve()
  }
  const observer = new MutationObserver(check)
  observer.observe(document.body, { childList: true, attributes: true, subtree: true })
  const timer = setTimeout(() => {
    observer.disconnect()
    reject(new Error('Timeout'))
  }, 5_000)
  check()
})

let stage = 'connection'
try {
  await waitFor(() => get('connection').textContent === 'Connected')
  stage = 'unlock'
  get('mode').value = 'review'
  get('passphrase').value = 'fictional-garden-rain'
  get('unlock').querySelector('button').click()
  await waitFor(() => !get('workspace').hidden)
  stage = 'arabic'
  get('language').click()
  if (document.documentElement.dir !== 'rtl' || document.documentElement.lang !== 'ar') throw new Error('RTL')
  if (get('project').options.length !== 3 || get('project').textContent.includes('Hidden')) throw new Error('Denied project')
  stage = 'recent'
  get('show-recent').click()
  await waitFor(() => !get('recent').hidden)
  const projects = get('recent').querySelectorAll('button')
  if (projects.length !== 2 || projects[0].textContent !== 'Harbor') throw new Error('Suggestions')
  projects[0].click()
  await waitFor(() => !get('search').hidden)
  if (!get('show-save').hidden || !get('access').textContent.includes('للقراءة فقط')) throw new Error('Grant')
  stage = 'project'
  get('project').value = '1'
  get('project').dispatchEvent(new Event('change'))
  await waitFor(() => !get('search').hidden && !get('show-save').hidden)
  stage = 'save'
  get('show-save').click()
  get('title').value = 'Storage choice'
  get('transcript').value = 'SQLite powers search for مدار.'
  get('sensitive').checked = false
  get('save').querySelector('button').click()
  await waitFor(() => get('notice').textContent.includes('حُفظ محليًا'))
  stage = 'search'
  get('show-search').click()
  get('query').value = 'مَدار'
  get('search').querySelector('button').click()
  await waitFor(() => get('results').querySelector('button'))
  stage = 'preview'
  get('results').querySelector('button').click()
  get('destination').value = 'Writing assistant'
  get('prepare').querySelector('button[type=submit]').click()
  await waitFor(() => !get('review').hidden && get('preview').value.includes('SQLite'))
  stage = 'english'
  const draft=get('preview').value
  if (get('copy').textContent !== 'نسخ النص المعتمَد') throw new Error('Copy label')
  get('language').click()
  if (document.documentElement.dir !== 'ltr' || get('copy').textContent !== 'Copy approved text') throw new Error('English')
  if (get('preview').value !== draft) throw new Error('Changed draft')
  stage = 'edited-privacy'
  for (const value of ['contact@demo.invalid', 'password: [removed]', 'مدار \u202eSQLite']) {
    get('preview').value = value
    get('preview').dispatchEvent(new Event('input'))
    if (!get('copy').disabled || get('preview-warning').hidden) throw new Error('Private draft')
  }
  get('preview').value = draft
  get('preview').dispatchEvent(new Event('input'))
  if (get('copy').disabled) throw new Error('Valid draft')
  if (localStorage.length || sessionStorage.length) throw new Error('Storage')
  stage = 'lock'
  get('lock').click()
  if (get('preview').value) throw new Error('Draft retained')
  location.hash = 'passed'
} catch {
  location.hash = 'failed-' + stage
}
