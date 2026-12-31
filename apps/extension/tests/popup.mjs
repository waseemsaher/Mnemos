// Offline renderer and native host check. The browser's connectNative adapter
// is simulated. The popup assets, framing, process and vault are real.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { endianness, tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { firefox } from 'playwright-core'
import { owner } from './owner.mjs'

const ids = JSON.parse(readFileSync('identifiers.json', 'utf8'))
const bin = resolve(process.env.MNEMOS_BIN_DIR || '../../target/debug')
const builds = resolve(process.env.MNEMOS_EXTENSION_DIR || 'dist')
const origin = 'https://mnemos-popup.test'
const littleEndian = endianness() === 'LE'

function bridge(host) {
  const stream = host.stdout[Symbol.asyncIterator]()
  let pending = false
  return async message => {
    assert.equal(pending, false)
    pending = true
    const body = Buffer.from(JSON.stringify(message))
    const header = new DataView(new ArrayBuffer(4))
    header.setUint32(0, body.length, littleEndian)
    host.stdin.write(Buffer.concat([Buffer.from(header.buffer), body]))
    let frame = Buffer.alloc(0)
    while (true) {
      const { value, done } = await stream.next()
      assert.equal(done, false, 'Host closed before replying')
      frame = Buffer.concat([frame, value])
      if (frame.length < 4) continue
      const size = littleEndian ? frame.readUInt32LE() : frame.readUInt32BE()
      assert.ok(size > 0 && size <= 1024 * 1024)
      if (frame.length < size + 4) continue
      assert.equal(frame.length, size + 4)
      pending = false
      return JSON.parse(frame.toString('utf8', 4))
    }
  }
}

async function check(browser, target) {
  const home = mkdtempSync(join(tmpdir(), 'mnemos-test-popup-'))
  const env = {
    HOME: home, LANG: 'C.UTF-8', PATH: process.env.PATH,
    XDG_CONFIG_HOME: join(home, 'config'), XDG_DATA_HOME: join(home, 'data')
  }
  const cli = owner(bin, env, 'fictional-garden-rain')
  const page = await browser.newPage({ locale: 'en-US', serviceWorkers: 'block', viewport: { width: 388, height: 600 } })
  let host, closed
  try {
    await cli('init')
    for (const name of ['Orbit', 'Harbor', 'Hidden']) await cli('project', name)
    for (const [project, access] of [['2', 'read'], ['3', 'deny']]) {
      await cli('permit', '--client', 'browser', '--project', project, '--access', access)
    }
    const args = target === 'chromium'
      ? ['chrome-extension://' + ids.chromiumId + '/']
      : [join(home, ids.host + '.json'), ids.firefoxId]
    host = spawn(join(bin, 'mnemos-native'), args, { env, stdio: ['pipe', 'pipe', 'inherit'] })
    closed = once(host, 'close')
    await page.exposeFunction('deliverFrame', bridge(host))
    let disconnected = false
    await page.exposeFunction('closePort', () => { disconnected = true; host.stdin.end() })
    await page.addInitScript(expected => {
      window.chrome = { runtime: { connectNative(name) {
        if (name !== expected) throw new Error('Unexpected native host')
        let receive, fail
        return {
          onMessage: { addListener(cb) { receive = cb } },
          onDisconnect: { addListener(cb) { fail = cb } },
          postMessage(message) { window.deliverFrame(message).then(receive, fail) },
          disconnect() { void window.closePort() }
        }
      } } }
    }, ids.host)
    const blocked = []
    await page.route('**/*', route => {
      const url = new URL(route.request().url())
      if (url.origin === origin) {
        if (url.pathname === '/popup.html') {
          const html = readFileSync(join(builds, target, 'popup.html'), 'utf8')
          return route.fulfill({ contentType: 'text/html', body: html.replace('</body>',
            '<script type="module" src="/driver.js"></script></body>') })
        }
        if (url.pathname === '/driver.js') return route.fulfill({ path: 'tests/firefox-driver.js' })
        if (/^\/(popup\.css|[a-z0-9]+\.js|icon-\d+\.png)$/.test(url.pathname)) {
          return route.fulfill({ path: join(builds, target, url.pathname.slice(1)) })
        }
      }
      blocked.push(url.origin === origin ? url.pathname : url.origin)
      return route.abort()
    })
    page.on('pageerror', error => console.error('Popup script error', error.message))
    await page.goto(origin + '/popup.html')
    await page.waitForURL(/#(passed|failed-[a-z-]+)$/, { timeout: 20000 })
    assert.deepEqual(blocked, [])
    assert.equal(new URL(page.url()).hash, '#passed')
    assert.equal((await cli('stats')).conversations, 1)
    assert.equal(disconnected, true)
    assert.deepEqual(await closed, [0, null])
    console.log(target, 'popup passed in Firefox', browser.version(), 'with local stdio and simulated runtime')
  } finally {
    await page.close()
    if (host && host.exitCode === null && host.signalCode === null) host.kill()
    await closed
    rmSync(home, { recursive: true, force: true })
  }
}

const browser = await firefox.launch({ executablePath: process.env.FIREFOX, headless: true })
try {
  for (const target of ['chromium', 'firefox']) await check(browser, target)
} finally {
  await browser.close()
}
