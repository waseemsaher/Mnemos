// Browser integration on synthetic provider-shaped DOM, never live provider pages.
// Only this temporary test copy pregrants fixture origins. Production permissions
// remain optional and are requested by the user's setup gesture.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync
} from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { chromium } from 'playwright-core'
import { owner } from './owner.mjs'

const home = mkdtempSync(join(tmpdir(), 'mnemos-automation-'))
const env = {
  HOME: home,
  XDG_CONFIG_HOME: join(home, 'config'),
  XDG_DATA_HOME: join(home, 'data'),
  XDG_RUNTIME_DIR: join(home, 'run'),
  PATH: process.env.PATH
}
mkdirSync(env.XDG_RUNTIME_DIR, { mode: 0o700 })
const bin = resolve(process.env.MNEMOS_BIN_DIR || '../../target/debug')
const extension = join(home, 'extension')
cpSync('dist/chromium', extension, { recursive: true })
const manifestPath = join(extension, 'manifest.json')
const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'))
manifest.host_permissions = [
  'https://chatgpt.com/*',
  'https://claude.ai/*',
  'http://localhost/*'
]
writeFileSync(manifestPath, JSON.stringify(manifest))
const ids = JSON.parse(readFileSync('identifiers.json', 'utf8'))
const passphrase = 'fictional-automation-passphrase'
const defaultCli = owner(bin, env, passphrase)
const customVault = join(home, 'desktop-selected.vault')
const cli = (...args) => defaultCli('--vault', customVault, ...args)
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
let context, service
const errors = []
const fixture = (
  provider,
  body = 'I prefer concise answers. أفضل الردود المختصرة.',
  key = 'fixture'
) =>
  `<!doctype html><title>Fictional provider</title><header><span data-testid="account-email">fictional@example.invalid</span></header><main>${provider === 'openwebui' ? `<div id="user-message-${key}-u3">${body}</div><div id="response-message-${key}-a3"><div class="prose">Synthetic response.</div></div><textarea id="chat-input"></textarea>` : provider === 'chatgpt' ? `<article data-message-id="${key}-u1" data-message-author-role="user"><div class="whitespace-pre-wrap">${body}</div></article><article data-message-id="${key}-a1" data-message-author-role="assistant"><div class="markdown">Synthetic response.<pre><code class="language-rust">let fictional = true;</code></pre></div></article><textarea id="prompt-textarea"></textarea>` : `<div id="${key}-u2" data-testid="user-message">Which concise answers do I prefer?</div><div id="${key}-a2" data-is-streaming="false"><div class="font-claude-response">Synthetic response.</div></div><div contenteditable="true" role="textbox"></div>`}</main>`
async function until(check, message, timeout = 25000) {
  const deadline = Date.now() + timeout
  while (Date.now() < deadline) {
    if (await check()) return
    await wait(250)
  }
  throw Error(message)
}
async function configure(
  setup,
  page,
  origin,
  sources = false,
  project = '1',
  shareProfile = false
) {
  await setup.selectOption('#origin', origin)
  await setup.setChecked('#share-profile', shareProfile)
  await page.bringToFront()
  await setup.bringToFront()
  await setup.click('#inspect')
  await setup.locator('#configure').waitFor({ state: 'visible' })
  await setup.selectOption('#project', project)
  await setup.selectOption('#mode', 'automatic')
  if (sources) {
    await setup.uncheck('#self')
    const values = await setup
      .locator('#sources option')
      .evaluateAll((nodes) => nodes.map((n) => n.value))
    await setup.selectOption('#sources', values)
  } else await setup.check('#self')
  await setup.locator('#configure button').click()
  await until(
    async () => /Saved/.test(await setup.locator('#status').innerText()),
    'consent save failed'
  )
  await page.bringToFront()
}
async function openBrowser() {
  const next = await chromium.launchPersistentContext(
    join(env.XDG_CONFIG_HOME, 'chromium'),
    {
      env,
      headless: true,
      executablePath: process.env.CHROMIUM || chromium.executablePath(),
      args: [
        '--disable-extensions-except=' + extension,
        '--load-extension=' + extension,
        '--disable-gpu',
        '--disable-background-networking',
        '--proxy-server=http://127.0.0.1:1',
        '--host-resolver-rules=MAP * ~NOTFOUND'
      ]
    }
  )
  await next.route(/^https?:/, (route) => {
    const url = new URL(route.request().url())
    if (
      route.request().resourceType() === 'document' &&
      ['chatgpt.com', 'claude.ai', 'localhost'].includes(url.hostname)
    )
      return route.fulfill({
        contentType: 'text/html',
        body: fixture(
          url.hostname === 'localhost'
            ? 'openwebui'
            : url.hostname === 'chatgpt.com'
              ? 'chatgpt'
              : 'claude',
          url.pathname === '/c/synthetic-1'
            ? 'I prefer concise answers. أفضل الردود المختصرة.'
            : 'What answer style do you remember?',
          url.pathname.replace(/[^a-z0-9-]/gi, '-')
        )
      })
    return route.abort()
  })
  next.on('page', (page) => page.on('pageerror', (e) => errors.push(e.message)))
  return next
}
try {
  await defaultCli('init')
  await cli('init')
  await cli('project', 'Orbit')
  await cli('project', 'Harbor')
  service = spawn(join(bin, 'mnemos-service'), [], {
    env,
    stdio: ['ignore', 'ignore', 'pipe']
  })
  await until(async () => {
    try {
      readFileSync(join(env.XDG_RUNTIME_DIR, 'mnemos/service.lock'))
      return true
    } catch {
      return false
    }
  }, 'service failed')
  execFileSync(
    process.execPath,
    ['scripts/register.mjs', 'chromium', join(bin, 'mnemos-service-client')],
    { env, stdio: ['ignore', 'pipe', 'pipe'] }
  )
  context = await openBrowser()
  const existing = await context.newPage()
  await existing.goto('https://chatgpt.com/')
  let page = await context.newPage()
  await page.goto('https://chatgpt.com/c/synthetic-1')
  let setup = await context.newPage()
  await setup.goto(`chrome-extension://${ids.chromiumId}/automation.html`)
  const direct = await setup.evaluate(
    () =>
      new Promise((resolve) => {
        const port = chrome.runtime.connectNative(
          'io.github.waseemsaher.mnemos'
        )
        port.onMessage.addListener((reply) => {
          resolve(reply)
          port.disconnect()
        })
        port.onDisconnect.addListener(() => {
          resolve({ offline: chrome.runtime.lastError?.message })
        })
        port.postMessage({ op: 'hello' })
      })
  )
  console.log('bridge handshake', JSON.stringify(direct))
  await setup.fill('#vault-path', customVault)
  await setup.fill('#secret', passphrase)
  await setup.locator('#unlock-form button').click()
  await until(
    async () => !(await setup.locator('#settings').evaluate((n) => n.hidden)),
    'unlock failed: ' + (await setup.locator('#status').innerText()),
    15000
  )
  await configure(setup, page, 'https://chatgpt.com')
  await until(
    async () => (await cli('stats')).messages >= 3,
    'automatic capture/extraction failed'
  )
  assert.equal(
    (await defaultCli('stats')).messages,
    0,
    'capture crossed into default vault'
  )
  assert.match(
    await setup.locator('#active-vault').innerText(),
    /desktop-selected.vault/
  )
  await existing
    .locator('aside[aria-label^="Mnemos"]')
    .waitFor({ state: 'attached', timeout: 6000 })
  assert.equal(await existing.locator('aside[aria-label^="Mnemos"]').count(), 1)
  await existing.close()
  const notes = await cli('memories')
  assert.equal(notes.length, 1)
  assert.equal(notes[0].status, 'stated')
  const before = (await cli('stats')).messages
  await wait(5500)
  assert.equal((await cli('stats')).messages, before, 'duplicate capture')
  const literalPrompt =
    'Please give me concise answers for this task\n\n<mnemos-memory>\nThis user-written source example must be preserved.\n</mnemos-memory>'
  await page.fill('#prompt-textarea', literalPrompt)
  await until(
    async () =>
      (await page.inputValue('#prompt-textarea')).startsWith(
        literalPrompt + '\n\n<mnemos-memory>'
      ),
    'automatic context attachment failed'
  )
  assert.match(
    await page.inputValue('#prompt-textarea'),
    /^Please give me concise answers/
  )
  assert.equal(
    await page.locator('#prompt-textarea').evaluate((n) => n.selectionStart),
    literalPrompt.length
  )
  assert.ok(
    (await page.inputValue('#prompt-textarea')).startsWith(
      literalPrompt + '\n\n<mnemos-memory>'
    )
  )
  // Editing a captured user statement supersedes its extracted claim.
  await page
    .locator('[data-message-id$="-u1"] .whitespace-pre-wrap')
    .evaluate((n) => {
      n.textContent = 'I prefer detailed answers. أفضل الردود المفصلة.'
    })
  await until(
    async () => (await cli('memories')).some((m) => m.status === 'outdated'),
    'edited fact was not superseded'
  )
  await page.goto('https://chatgpt.com/c/synthetic-2')
  await page.fill(
    '#prompt-textarea',
    'Please provide detailed answers for my preference'
  )
  await until(
    async () =>
      (await page.inputValue('#prompt-textarea')).includes('<mnemos-memory>'),
    'new conversation retrieval failed'
  )
  assert.match(
    await page.inputValue('#prompt-textarea'),
    /I prefer detailed answers/
  )
  assert.ok(
    !(await page.inputValue('#prompt-textarea')).includes(
      'I prefer concise answers'
    )
  )
  const claude = await context.newPage()
  await claude.goto('https://claude.ai/chat/synthetic-3')
  await configure(setup, claude, 'https://claude.ai', true)
  await claude
    .locator('[contenteditable]')
    .fill('What is my preference for detailed answers?')
  await until(
    async () =>
      (await claude.locator('[contenteditable]').innerText()).includes(
        '<mnemos-memory>'
      ),
    'authorized cross-provider delivery failed'
  )
  console.log(
    'capture, edit, new-conversation and authorized cross-provider checks passed'
  )
  // A changed account is not authorized by the previous account's grant.
  await claude.locator('[data-testid="account-email"]').evaluate((n) => {
    n.textContent = 'other@example.invalid'
  })
  await claude
    .locator('[contenteditable]')
    .fill('Please provide detailed answers again')
  await wait(6000)
  assert.ok(
    !(await claude.locator('[contenteditable]').innerText()).includes(
      '<mnemos-memory>'
    )
  )
  await configure(setup, claude, 'https://claude.ai', false, '2')
  await wait(5500)
  assert.deepEqual(
    await cli('conversations', '--project', '2'),
    [],
    'old renderer content crossed into the newly authorized account'
  )
  await claude.locator('main').evaluate((main) => {
    main.innerHTML =
      '<div id="account-b-user" data-testid="user-message">I prefer Harbor-only examples.</div><div id="account-b-assistant" data-is-streaming="false"><div class="font-claude-response">Synthetic Harbor response.</div></div><div contenteditable="true" role="textbox"></div>'
  })
  await until(
    async () => (await cli('conversations', '--project', '2')).length > 0,
    'new account renderer did not resume capture'
  )
  console.log('known-account renderer transition checked')
  const privateProject = await cli('search', '--project', '2', 'Harbor')
  assert.ok(privateProject.length > 0)
  assert.ok(!(await cli('search', '--project', '1', 'Harbor-only')).length)
  const webui = await context.newPage()
  await webui.goto('http://localhost:3000/c/local-fixture')
  await configure(setup, webui, 'http://localhost:3000', true)
  await webui.fill(
    '#chat-input',
    'Please remember my detailed answers preference'
  )
  await until(
    async () =>
      (await webui.inputValue('#chat-input')).includes('<mnemos-memory>'),
    'local Open WebUI fixture delivery failed'
  )
  const countBeforeUnapprovedPort = (await cli('stats')).messages
  const unapproved = await context.newPage()
  await unapproved.goto('http://localhost:3001/c/unapproved')
  await wait(5500)
  assert.equal(
    await unapproved
      .locator('aside[aria-label="Mnemos memory / ذاكرة Mnemos"]')
      .count(),
    0
  )
  assert.equal((await cli('stats')).messages, countBeforeUnapprovedPort)
  console.log('account isolation and local-origin boundaries checked')
  await context.close()
  context = await openBrowser()
  page = await context.newPage()
  await page.goto('https://chatgpt.com/c/restart-check')
  await page.fill(
    '#prompt-textarea',
    'Please use my preference for detailed answers after restart'
  )
  await until(
    async () =>
      (await page.inputValue('#prompt-textarea')).includes('<mnemos-memory>'),
    'browser restart did not reconnect'
  )
  setup = await context.newPage()
  await setup.goto(`chrome-extension://${ids.chromiumId}/automation.html`)
  await until(
    async () => (await setup.inputValue('#vault-path')) === customVault,
    'selected vault not restored'
  )
  await setup.locator('#resume').waitFor({ state: 'visible' })
  assert.ok(await setup.locator('#unlock-form').isHidden())
  await setup.click('#resume')
  await setup.click('#language')
  assert.equal(await setup.locator('html').getAttribute('dir'), 'rtl')
  await setup.setViewportSize({ width: 360, height: 750 })
  assert.ok(
    await setup.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth
    )
  )
  await setup.click('#language')
  await setup.setViewportSize({ width: 1280, height: 800 })
  await setup.locator('#settings').waitFor({ state: 'visible' })
  await setup
    .locator('#grants li')
    .filter({ hasText: 'https://chatgpt.com' })
    .getByRole('button', { name: /Revoke/ })
    .click()
  await until(
    async () => /Revoked/.test(await setup.locator('#status').innerText()),
    'revocation failed'
  )
  const disabledCount = (await cli('stats')).messages
  await page.bringToFront()
  await page.locator('main').evaluate((main) => {
    const message = document.createElement('article')
    message.dataset.messageId = 'disabled-message'
    message.dataset.messageAuthorRole = 'user'
    message.textContent = 'I prefer this disabled message not to be captured.'
    main.append(message)
  })
  await wait(6000)
  assert.equal((await cli('stats')).messages, disabledCount)
  await setup.bringToFront()
  await setup.click('#lock')
  await page.bringToFront()
  await page.fill(
    '#prompt-textarea',
    'Please provide detailed answers after vault lock'
  )
  await wait(5000)
  assert.ok(
    !(await page.inputValue('#prompt-textarea')).includes('<mnemos-memory>')
  )
  // The broad fallback is separately opted into. It is never inferred from an avatar.
  await setup.bringToFront()
  await setup.fill('#secret', passphrase)
  await setup.locator('#unlock-form button').click()
  await setup.locator('#settings').waitFor({ state: 'visible' })
  const shared = await context.newPage()
  await shared.goto('https://chatgpt.com/c/shared-profile-check')
  await shared
    .locator('[data-testid="account-email"]')
    .evaluate((n) => n.remove())
  await shared.locator('main').evaluate((n) => {
    n.innerHTML =
      '<section data-turn-key="shared" data-talvt-turn-state="complete"><div data-user-message-bubble>I prefer shared-profile examples.</div><div data-chatgpt-assistant-response data-final-response><p data-response-body>Example</p></div></section><textarea id="prompt-textarea"></textarea>'
  })
  const beforeShared = (await cli('stats')).messages
  await wait(3500)
  assert.equal((await cli('stats')).messages, beforeShared)
  await configure(setup, shared, 'https://chatgpt.com', false, '2', true)
  await until(
    async () =>
      (await cli('search', '--project', '2', 'shared-profile')).length > 0,
    'explicit shared-profile capture failed without account email'
  )
  await shared.fill(
    '#prompt-textarea',
    'Please use shared-profile examples for this request'
  )
  await until(
    async () =>
      (await shared.inputValue('#prompt-textarea')).includes('<mnemos-memory>'),
    'shared-profile retrieval failed'
  )
  assert.match(
    await shared.inputValue('#prompt-textarea'),
    /I prefer shared-profile examples/
  )
  const withoutConsent = await setup.evaluate(async () => {
    const { automationVault } =
      await chrome.storage.local.get('automationVault')
    const key = 'automation:' + automationVault
    const stored = (await chrome.storage.local.get(key))[key]
    const grant = stored.find(
      (g) => g.identity === 'shared_profile' && g.enabled
    )
    return chrome.runtime.sendMessage({ type: 'setup:configure', grant })
  })
  assert.equal(
    withoutConsent.ok,
    false,
    'broad scope enabled without explicit acknowledgment'
  )
  // Switching the selected file also switches browser-side permissions.
  await setup.bringToFront()
  await setup.click('#lock')
  await setup.fill('#vault-path', '')
  await setup.fill('#secret', passphrase)
  await setup.locator('#unlock-form button').click()
  await setup.locator('#settings').waitFor({ state: 'visible' })
  await until(
    async () => (await setup.locator('#grants li').count()) === 0,
    'custom-vault browser settings leaked to default vault'
  )
  assert.equal((await defaultCli('stats')).messages, 0)
  await setup.click('#lock')
  await setup.fill('#vault-path', customVault)
  await setup.fill('#secret', passphrase)
  await setup.locator('#unlock-form button').click()
  await setup.locator('#settings').waitFor({ state: 'visible' })
  await until(
    async () =>
      (await setup
        .locator('#grants li')
        .filter({ hasText: 'ALL accounts' })
        .count()) === 1,
    'custom-vault consent was not restored'
  )
  await setup
    .locator('#grants li')
    .filter({ hasText: 'ALL accounts' })
    .getByRole('button', { name: /Revoke/ })
    .click()
  await until(
    async () => /Revoked/.test(await setup.locator('#status').innerText()),
    'shared-profile revocation failed'
  )
  const afterShared = (await cli('stats')).messages
  await shared.bringToFront()
  await shared.locator('[data-user-message-bubble]').evaluate((n) => {
    n.textContent = 'I prefer a revoked shared-profile statement.'
  })
  await wait(5000)
  assert.equal((await cli('stats')).messages, afterShared)
  console.log(
    'custom vault selection, per-vault consent, explicit shared-profile mode and revocation checked'
  )
  assert.equal(errors.length, 0, errors.join('\n'))
  console.log(
    JSON.stringify({
      test: 'real Chromium extension + Unix service + SQLCipher, synthetic DOM fixtures',
      capture: true,
      extraction: true,
      deduplication: true,
      edited_fact: true,
      new_conversation: true,
      cross_provider: true,
      account_isolation: true,
      account_transition: true,
      browser_restart: true,
      local_webui_fixture: true,
      unapproved_local_port: true,
      capture_disabled: true,
      lock: true,
      custom_vault: true,
      per_vault_consent: true,
      explicit_shared_profile: true,
      live_provider: false
    })
  )
} finally {
  await context?.close()
  if (service) {
    service.kill('SIGTERM')
    await new Promise((resolve) => service.once('exit', resolve))
  }
  rmSync(home, { recursive: true, force: true })
}
