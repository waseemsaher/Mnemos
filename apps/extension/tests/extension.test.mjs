import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { bytes, estimate, previewWarning } from '../dist/chromium/limits.js'
import { removeDirectionControls } from '../dist/chromium/draft.js'
import { strings } from '../dist/chromium/i18n.js'
import { HOST, Native } from '../dist/chromium/native.js'

const ids = JSON.parse(readFileSync('identifiers.json', 'utf8'))

test('both MV3 artifacts keep website origins optional and expose only the declared automation worker', () => {
  assert.equal(HOST, ids.host)
  for (const target of ['chromium', 'firefox']) {
    const manifest = JSON.parse(readFileSync('dist/' + target + '/manifest.json', 'utf8'))
    assert.equal(manifest.manifest_version, 3)
    assert.equal(manifest.version, '0.3.0')
    if (target === 'chromium') assert.equal(manifest.version_name, '0.3.0-alpha.1')
    assert.deepEqual(manifest.permissions, ['nativeMessaging', 'storage', 'scripting'])
    assert.equal(manifest.options_ui.page, 'automation.html')
    assert.ok(manifest.optional_host_permissions.includes('https://chatgpt.com/*'))
    assert.ok(!manifest.optional_host_permissions.includes('<all_urls>'))
    assert.ok(manifest.background)
    assert.equal(manifest.incognito, 'not_allowed')
    assert.match(manifest.content_security_policy.extension_pages, /connect-src 'none'/)
    for (const key of ['web_accessible_resources', 'content_scripts', 'host_permissions', 'optional_permissions', 'externally_connectable']) {
      assert.ok(!(key in manifest))
    }
    if (target === 'firefox') assert.equal(manifest.browser_specific_settings.gecko.id, ids.firefoxId)
    else assert.equal(manifest.key, ids.chromiumPublicIdentity)
    for (const path of [manifest.action.default_popup, ...Object.values(manifest.icons)]) {
      assert.ok(existsSync('dist/' + target + '/' + path))
    }
  }
})

test('estimate by UTF-8 bytes and block unsafe draft edits', () => {
  assert.equal(bytes('مدار'), 8)
  assert.equal(estimate('مدار'), 3)
  assert.equal(estimate('abc'), 1)
  assert.equal(previewWarning('مدار', 3), '')
  assert.match(previewWarning('مدار', 2), /budget/)
  assert.match(previewWarning('notes\u202e', 25), /direction/)
  assert.match(previewWarning('Bearer fictional-example', 25), /credentials/)
  assert.match(previewWarning('password: [removed]', 25), /credentials/)
  assert.match(previewWarning('example@demo.invalid', 25), /email/)
  assert.match(previewWarning('مرحباً \u2066world\u2069', 25), /direction/)
  assert.equal(removeDirectionControls('مرحباً \u2066world\u2069'), 'مرحباً world')
  assert.equal(previewWarning('نظام SQLite يعمل محليًا', 25), '')
})

test('browser and desktop block the same synthetic assignments as the vault', async () => {
  const examples = JSON.parse(readFileSync('../../tests/fixtures/assignment-patterns.json', 'utf8'))
  for (const target of ['chromium', 'firefox']) {
    const { draftRisk } = await import('../dist/' + target + '/draft.js')
    for (const input of examples.restricted) assert.equal(draftRisk(input), 'secrets', input)
    for (const input of examples.ordinary) assert.equal(draftRisk(input), undefined, input)
    assert.equal(draftRisk('password' + '\\'.repeat(15000)), undefined)
    assert.equal(draftRisk('\\u0041'.repeat(2000) + ' APP_PASSWORD=[example]'), 'secrets')
  }
})

test('reject concurrent and stale messages after disconnect', async () => {
  let reply, disconnect
  let count = 0
  const port = {
    onMessage: { addListener: cb => { reply = cb } },
    onDisconnect: { addListener: cb => { disconnect = cb } },
    disconnect: () => {},
    postMessage: msg => assert.equal(msg.op, 'hello')
  }
  const api = new Native({ connectNative: () => port }, () => { count++ })
  const first = api.request({ op: 'hello' })
  await assert.rejects(api.request({ op: 'hello' }), /offline/)
  reply({ ok: true, data: { protocol: 2 } })
  assert.deepEqual(await first, { protocol: 2 })
  const second = api.request({ op: 'hello' })
  disconnect()
  reply({ ok: true, data: { protocol: 2 } })
  await assert.rejects(second, /offline/)
  await assert.rejects(api.request({ op: 'hello' }), /offline/)
  assert.equal(count, 1)
})

test('per-browser registration is restricted and never overwrites existing content', { skip: process.platform !== 'linux' }, () => {
  const home = mkdtempSync(join(tmpdir(), 'mnemos-registration-'))
  const env = { HOME: home, XDG_CONFIG_HOME: join(home, '.config') }
  const host = join(home, 'test-host')
  writeFileSync(host, '', { mode: 0o700 })
  const register = (browser, command = host) =>
    execFileSync(process.execPath, ['scripts/register.mjs', browser, command], { env, stdio: ['ignore', 'pipe', 'pipe'] })
  try {
    assert.throws(() => register('../other'))
    for (const [target, base] of [
      ['chromium', '.config/chromium/NativeMessagingHosts'],
      ['chrome', '.config/google-chrome/NativeMessagingHosts'],
      ['brave', '.config/BraveSoftware/Brave-Browser/NativeMessagingHosts'],
      ['edge', '.config/microsoft-edge/NativeMessagingHosts'],
      ['firefox', '.mozilla/native-messaging-hosts']
    ]) {
      register(target)
      const file = join(home, base, HOST + '.json')
      const manifest = JSON.parse(readFileSync(file, 'utf8'))
      assert.equal(statSync(file).mode & 0o777, 0o600)
      assert.equal(manifest.name, HOST)
      assert.equal(manifest.path, host)
      if (target === 'firefox') assert.deepEqual(manifest.allowed_extensions, [ids.firefoxId])
      else assert.deepEqual(manifest.allowed_origins, ['chrome-extension://' + ids.chromiumId + '/'])
      assert.throws(() => register(target))
      register(target, '--remove')
      assert.ok(!existsSync(file))
      writeFileSync(file, '{}')
      assert.throws(() => register(target, '--remove'))
      assert.equal(readFileSync(file, 'utf8'), '{}')
    }
  } finally {
    rmSync(home, { recursive: true, force: true })
  }
})

test('all popup labels and numeric substitutions have both language variants', () => {
  const html = readFileSync('dist/chromium/popup.html', 'utf8')
  const keys = [...html.matchAll(/data-(?:text|placeholder|aria)="(\w+)"/g)].map(m => m[1])
  assert.ok(keys.length > 40)
  for (const key of keys) assert.ok(Object.hasOwn(strings,key),key)
  for (const [key, [en,ar]] of Object.entries(strings)) {
    assert.match(en, /[a-zA-Z]/, key)
    assert.match(ar, /[ء-ي]/u, key)
    assert.deepEqual(ar.match(/\{\d+\}/g), en.match(/\{\d+\}/g), key)
  }
})
