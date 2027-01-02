// Linux, Firefox 140+, Node 22+. Use Firefox's WebDriver BiDi support in a
// temporary profile with a randomly assigned loopback port and extension UUID.
import assert from 'node:assert/strict'
import { owner } from './owner.mjs'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { cpSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

assert.equal(process.platform, 'linux')
const home = mkdtempSync(join(tmpdir(), 'mnemos-gecko-'))
const env = {
  HOME: home, LANG: 'C.UTF-8', PATH: process.env.PATH,
  XDG_CONFIG_HOME: join(home, 'config'), XDG_DATA_HOME: join(home, 'data')
}
const ids = JSON.parse(readFileSync('identifiers.json', 'utf8'))
const profile = join(home, 'profile')
const bin = resolve(process.env.MNEMOS_BIN_DIR || '../../target/debug')
const passphrase = 'fictional-garden-rain'
const cli = owner(bin, env, passphrase)
let ff, socket
const limit = () => AbortSignal.timeout(15_000)
let nextId = 0

async function send(method, params) {
  const id = ++nextId
  const signal = limit()
  socket.send(JSON.stringify({ id, method, params }))
  while (true) {
    const [msg] = await once(socket, 'message', { signal })
    const result = JSON.parse(msg.data)
    if (result.id !== id) continue
    if (result.type === 'error') throw new Error(result.message)
    return result.result
  }
}

try {
  await cli('init')
  await cli('project', 'Orbit')
  await cli('project', 'Harbor')
  await cli('project', 'Hidden')
  await cli('permit','--client','browser','--project','2','--access','read')
  await cli('permit','--client','browser','--project','3','--access','deny')
  execFileSync(process.execPath, ['scripts/register.mjs', 'firefox', join(bin, 'mnemos-native')], { env, stdio: ['ignore','pipe','pipe'] })
  mkdirSync(profile)
  const prefs = {
    'datareporting.policy.dataSubmissionEnabled': false,
    'browser.aboutwelcome.enabled': false,
    'browser.startup.homepage_override.mstone': 'ignore',
    'browser.startup.page': 0,
    'browser.startup.firstrunSkipsHomePage': true,
    'browser.startup.homepage': 'about:blank',
    'browser.newtabpage.enabled': false,
    'browser.shell.checkDefaultBrowser': false,
    'network.proxy.type': 1,
    'network.proxy.http': '127.0.0.1',
    'network.proxy.http_port': 1,
    'network.proxy.ssl': '127.0.0.1',
    'network.proxy.ssl_port': 1
  }
  writeFileSync(join(profile, 'user.js'), Object.entries(prefs).map(([key, value]) =>
    'user_pref(' + JSON.stringify(key) + ', ' + JSON.stringify(value) + ');').join('\n'))
  ff = spawn(process.env.FIREFOX || 'firefox',
    ['-headless', '-no-remote', '-profile', profile, '--remote-debugging-port', '0', 'about:blank'], { env })
  const signal = limit()
  await once(ff, 'spawn', { signal })
  const endpoint = await new Promise((resolve, reject) => {
    let last = ''
    const read = chunk => {
      last = (last + chunk.toString()).slice(-4096)
      const url = last.match(/WebDriver BiDi listening on (ws:\/\/127\.0\.0\.1:\d+)\s/)?.[1]
      if (!url) return
      ff.stderr.off('data', read)
      resolve(url)
    }
    ff.stderr.on('data', read)
    ff.stderr.once('end', () => reject(new Error('Firefox exited before WebDriver BiDi started')))
    signal.addEventListener('abort', () => reject(new Error('WebDriver BiDi startup timed out')), { once: true })
  })
  socket = new WebSocket(endpoint + '/session')
  await once(socket, 'open', { signal })
  const session = await send('session.new', { capabilities: {} })
  // WebDriver cannot navigate directly to moz-extension URLs. Open the
  // popup with a test-only install handler and UI driver in a temporary copy.
  const folder = join(home, 'test-extension')
  cpSync(resolve('dist/firefox'), folder, { recursive: true })
  const manifestPath = join(folder, 'manifest.json')
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'))
  manifest.background = { scripts: [...manifest.background.scripts, 'launch-test.js'], type: 'module' }
  writeFileSync(manifestPath, JSON.stringify(manifest))
  writeFileSync(join(folder, 'launch-test.js'),
    "browser.runtime.onInstalled.addListener(() => browser.tabs.create({ url: browser.runtime.getURL('popup.html') }))")
  const page = join(folder, 'popup.html')
  writeFileSync(page, readFileSync(page, 'utf8').replace('</body>', '<script type="module" src="test.js"></script></body>'))
  cpSync('tests/firefox-driver.js', join(folder, 'test.js'))
  const extension = await send('webExtension.install', {
    extensionData: { type: 'path', path: folder }
  })
  assert.equal(extension.extension, ids.firefoxId)
  let outcome = ''
  const deadline = Date.now() + 20_000
  while (Date.now() < deadline && !outcome) {
    const tabs = (await send('browsingContext.getTree', {})).contexts
    const ui = tabs.find(tab => tab.url.startsWith('moz-extension://') && tab.url.includes('/popup.html#'))
    if (ui) outcome = new URL(ui.url).hash
    else await new Promise(resolve => setTimeout(resolve, 100))
  }
  assert.equal(outcome, '#passed')
  assert.equal((await cli('stats')).conversations, 1)
  console.log('Passed Firefox', session.capabilities.browserVersion, 'English and Arabic, recent projects, read-only access, native import, search, preview and lock.')
} finally {
  socket?.close()
  if (ff?.pid && ff.exitCode === null && ff.signalCode === null) {
    const exit = once(ff, 'exit')
    ff.kill()
    await exit
  }
  rmSync(home, { recursive: true, force: true })
}
