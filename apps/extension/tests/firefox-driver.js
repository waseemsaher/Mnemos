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
  stage = 'save'
  get('show-save').click()
  get('title').value = 'Storage choice'
  get('transcript').value = 'SQLite powers search for مدار.'
  get('sensitive').checked = false
  get('save').querySelector('button').click()
  await waitFor(() => get('notice').textContent.includes('Saved locally'))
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
  stage = 'lock'
  get('lock').click()
  if (get('preview').value) throw new Error('Draft retained')
  location.hash = 'passed'
} catch {
  location.hash = 'failed-' + stage
}
