// Linux integration test. Only a new, temporary home and browser profile are used.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { chromium } from 'playwright-core'

assert.equal(process.platform, 'linux')
const home = mkdtempSync(join(tmpdir(), 'mnemos-web-'))
const env = {
  HOME: home, LANG: 'C.UTF-8', PATH: process.env.PATH,
  XDG_CONFIG_HOME: join(home, 'config'), XDG_DATA_HOME: join(home, 'data')
}
const ids = JSON.parse(readFileSync('identifiers.json', 'utf8'))
const extension = resolve('dist/chromium')
const profile = join(env.XDG_CONFIG_HOME, 'chromium')
const bin = resolve(process.env.MNEMOS_BIN_DIR || '../../target/debug')
const passphrase = 'fictional-garden-rain'
const cli = (...args) => JSON.parse(execFileSync(join(bin, 'mnemos'), ['--passphrase-stdin', ...args], {
  env, input: passphrase + '\n', encoding: 'utf8'
}))
const requests = []
const errors = []
let context

try {
  cli('init')
  cli('project', 'Orbit')
  cli('project', 'Harbor')
  execFileSync(process.execPath, ['scripts/register.mjs', 'chromium', join(bin, 'mnemos-native')], { env })
  context = await chromium.launchPersistentContext(profile, {
    headless: true, env, viewport: { width: 388, height: 600 },
    executablePath: process.env.CHROMIUM || chromium.executablePath(),
    args: ['--disable-extensions-except=' + extension, '--load-extension=' + extension, '--disable-gpu']
  })
  context.setDefaultTimeout(10_000)
  await context.route(/^https?:/, route => {
    requests.push(route.request().url())
    return route.abort()
  })

  const page = context.pages()[0]
  page.on('pageerror', error => errors.push(error.message))
  const image = async name => {
    if (process.env.MNEMOS_SCREENSHOTS) {
      await page.locator('body').screenshot({ path: join(process.env.MNEMOS_SCREENSHOTS, name + '.png') })
    }
  }
  const notice = text => page.locator('#notice').filter({ hasText: text }).waitFor()
  const unlock = async mode => {
    await page.locator('#connection').filter({ hasText: 'Connected' }).waitFor()
    await page.fill('#passphrase', passphrase)
    await page.selectOption('#mode', mode)
    await page.click('#unlock button')
    await page.waitForSelector('#workspace')
    assert.equal(await page.inputValue('#passphrase'), '')
    assert.equal(await page.inputValue('#project'), '')
    await page.selectOption('#project', '1')
  }
  const save = async (title, content, sensitive) => {
    await page.click('#show-save')
    await page.fill('#title', title)
    await page.fill('#transcript', content)
    assert.equal(await page.isChecked('#sensitive'), true)
    if (!sensitive) await page.uncheck('#sensitive')
    await page.click('#save button')
    await notice('Saved locally')
    assert.equal(await page.inputValue('#transcript'), '')
  }
  const find = async () => {
    await page.click('#show-search')
    await page.fill('#query', 'مدار')
    await page.click('#search button[type="submit"]')
  }

  await page.goto('chrome-extension://' + ids.chromiumId + '/popup.html')
  await page.locator('#connection').filter({ hasText: 'Connected' }).waitFor()
  await image('unlock')
  await page.fill('#passphrase', 'fictional-wrong-phrase')
  await page.click('#unlock button')
  await notice('Cannot unlock')
  assert.equal(await page.inputValue('#passphrase'), '')
  await unlock('review')
  await save('Storage decision', 'SQLite powers offline full-text search for مدار.', false)
  await save('Launch notes', 'Use <strong>quoted text</strong> in the launch notes.', false)
  await save('Sensitive note', 'مدار confidential draft.', true)
  assert.equal(cli('stats').conversations, 3)
  await find()
  await page.waitForSelector('#results li')
  assert.equal(await page.locator('#results li').count(), 1)
  assert.match(await page.innerText('#results'), /ChatGPT \(manual\)/)
  await image('search')
  await page.click('#results button')
  await page.fill('#destination', 'Writing assistant · Personal')
  await page.click('#prepare button[type="submit"]')
  await page.waitForSelector('#preview')
  assert.match(await page.inputValue('#preview'), /SQLite/)
  assert.doesNotMatch(await page.inputValue('#preview'), /confidential/)
  await page.emulateMedia({ colorScheme: 'dark' })
  await image('review')
  const draft = 'Approved offline database choice.'
  await page.fill('#preview', draft)
  await page.click('#copy')
  await notice('Copied.')
  // Paste with a real user shortcut in this isolated headless profile only.
  await page.fill('#preview', '')
  await page.press('#preview', 'Control+v')
  assert.equal(await page.inputValue('#preview'), draft)
  await page.click('#back')
  await page.click('#clear-selection')
  await page.click('#prepare button[type="submit"]')
  await page.waitForSelector('#preview')
  assert.match(await page.inputValue('#preview'), /<strong>quoted text<\/strong>/)
  assert.equal(await page.locator('#review strong').count(), 0)
  await page.click('#references')
  assert.equal(await page.locator('#sources li').count(), 2)
  await page.click('#sources li:first-child button')
  await page.locator('#references').filter({ hasText: '(1)' }).waitFor()
  assert.doesNotMatch(await page.inputValue('#preview'), /quoted text|confidential/)
  await page.fill('#preview', 'a'.repeat(1550))
  assert.equal(await page.isDisabled('#copy'), true)
  await page.fill('#preview', draft)
  // Revoke permission in an independent client before attempting to copy.
  cli('sensitivity', '1', 'true')
  await page.click('#copy')
  await notice('Sources changed')
  await page.selectOption('#project', '2')
  assert.equal(await page.inputValue('#destination'), '')
  assert.equal(await page.inputValue('#preview'), '')
  await find()
  await notice('No shareable results')
  await page.click('#lock')
  assert.equal(await page.inputValue('#query'), '')
  await page.click('#reconnect')
  await unlock('incognito')
  assert.equal(await page.isVisible('#show-save'), false)
  assert.equal(await page.isVisible('#show-prepare'), false)
  await page.click('#lock')
  await page.click('#reconnect')
  await unlock('local')
  assert.equal(await page.isVisible('#show-prepare'), false)
  assert.equal(await page.isVisible('#show-save'), true)
  await page.reload()
  await page.locator('#connection').filter({ hasText: 'Connected' }).waitFor()
  assert.equal(await page.isVisible('#workspace'), false)
  assert.equal(await page.inputValue('#passphrase'), '')
  assert.equal(await page.evaluate(() => localStorage.length + sessionStorage.length), 0)
  assert.equal(context.serviceWorkers().length, 0)
  assert.deepEqual(errors, [])
  assert.deepEqual(requests, [])
  console.log('Passed Chromium', context.browser().version(), 'with native host, encrypted CLI vault and isolated clipboard.')
} finally {
  await context?.close()
  rmSync(home, { recursive: true, force: true })
}
