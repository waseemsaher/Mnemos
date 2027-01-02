// Linux benchmark, synthetic test data only. Read only child PIDs supplied by
// the isolated Chromium instance and the native host this script launched.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { cpus, endianness, release, tmpdir, totalmem } from 'node:os'
import { join, resolve } from 'node:path'
import { setTimeout as quiet } from 'node:timers/promises'
import { chromium } from 'playwright-core'

assert.equal(process.platform, 'linux')
const pairs = Number(process.env.MNEMOS_PAIRS || 6)
assert.ok(Number.isInteger(pairs) && pairs >= 2 && pairs <= 30)
const extension = resolve('dist/chromium')
const ids = JSON.parse(readFileSync('identifiers.json', 'utf8'))
const origin = 'chrome-extension://' + ids.chromiumId + '/'
const bin = resolve(process.env.MNEMOS_BIN_DIR || '../../target/release')
const environment = home => ({
  HOME: home, LANG: 'C.UTF-8', PATH: process.env.PATH,
  XDG_CONFIG_HOME: join(home, 'config'), XDG_DATA_HOME: join(home, 'data')
})

function stats(sequence) {
  const xs = [...sequence].sort((a, b) => a - b)
  const percentile = p => Number(xs[Math.ceil(p * xs.length) - 1].toFixed(3))
  return { n: xs.length, min: xs[0], p50: percentile(.5), p95: percentile(.95), p99: percentile(.99), max: xs.at(-1) }
}

async function browserCase(enabled) {
  const home = mkdtempSync(join(tmpdir(), 'mnemos-browser-bench-'))
  let context
  try {
    const args = ['--disable-gpu', '--disable-background-networking', '--proxy-server=http://127.0.0.1:1', '--host-resolver-rules=MAP * ~NOTFOUND']
    if (enabled) args.push('--load-extension=' + extension, '--disable-extensions-except=' + extension)
    context = await chromium.launchPersistentContext(join(home, 'profile'), {
      env: environment(home), executablePath: process.env.CHROMIUM || chromium.executablePath(),
      headless: true, args, ignoreDefaultArgs: ['--disable-extensions']
    })
    const browser = context.browser()
    const page = context.pages()[0]
    const cdp = await browser.newBrowserCDPSession()
    await page.setContent('<textarea aria-label="test"></textarea>')
    await page.focus('textarea')
    await page.keyboard.type('Warm up.')
    await quiet(1000)
    // Proportional set size avoids counting shared pages at full size in every process.
    const info = (await cdp.send('SystemInfo.getProcessInfo')).processInfo
    const pssKiB = info.reduce((sum, proc) => {
      const data = readFileSync('/proc/' + proc.id + '/smaps_rollup', 'utf8')
      return sum + Number(data.match(/^Pss:\s+(\d+)/m)[1])
    }, 0)
    await page.evaluate(() => {
      const field = document.querySelector('textarea')
      const times = []
      let start
      field.addEventListener('keydown', () => { start = performance.now() })
      field.addEventListener('input', () => { times.push(performance.now() - start) })
      window.samples = times
    })
    await page.keyboard.type('synthetic text only '.repeat(10))
    const samples = await page.evaluate(() => window.samples)
    assert.equal(samples.length, 200)
    assert.equal(context.serviceWorkers().length, enabled ? 1 : 0)
    if (enabled) {
      // Only after capturing idle measurements, prove that this extension was loaded.
      await page.goto(origin + 'popup.html')
      assert.equal(await page.title(), 'Mnemos')
    }
    return { pssKiB, samples, browser: browser.version() }
  } finally {
    await context?.close()
    rmSync(home, { recursive: true, force: true })
  }
}

async function hostCase() {
  const home = mkdtempSync(join(tmpdir(), 'mnemos-native-bench-'))
  const env = environment(home)
  const passphrase = 'fictional-orange-moon'
  const cli = (...args) => execFileSync(join(bin, 'mnemos'), ['--passphrase-stdin', ...args], {
    env, input: passphrase + '\n'
  })
  let child
  async function read(n) {
    let bytes
    while ((bytes = child.stdout.read(n)) === null) {
      await once(child.stdout, 'readable', { signal: AbortSignal.timeout(5000) })
    }
    return bytes
  }
  async function request(payload) {
    const data = Buffer.from(JSON.stringify(payload))
    const size = Buffer.alloc(4)
    size['writeUInt32' + endianness()](data.length)
    child.stdin.write(Buffer.concat([size, data]))
    const length = (await read(4))['readUInt32' + endianness()]()
    assert.ok(length < 1024 * 1024)
    const result = JSON.parse(await read(length))
    assert.equal(result.ok, true)
    return result.data
  }
  try {
    cli('init')
    cli('project', 'Orbit')
    const t0 = performance.now()
    child = spawn(join(bin, 'mnemos-native'), [origin], { env })
    await request({ op: 'hello' })
    const startupMs = performance.now() - t0
    await request({ op: 'unlock', mode: 'review', passphrase })
    await request({
      op: 'import', title: 'Storage decision', project: 1, source: 'chatgpt',
      data: 'SQLite powers offline full-text search for مدار.', sensitive: false
    })
    const search = []
    const context = []
    const recent = []
    for (let i = 0; i < 100; i++) {
      const start = performance.now()
      const projects = await request({op:'recent_projects'})
      const ready = performance.now()
      const read = await request({op:'project_info',project:1})
      const hits = await request({ op: 'search', query: 'مدار', project: 1 })
      const mid = performance.now()
      const share = await request({op:'project_info',project:1})
      const preview = await request({ op: 'context', project: 1, budget: 500, level: 2 })
      context.push(performance.now() - mid)
      search.push(mid - ready)
      recent.push(ready - start)
      assert.equal(projects.length,1)
      assert.equal(read.id,1)
      assert.equal(share.can_context,true)
      assert.equal(hits.length, 1)
      assert.match(preview.text, /SQLite/)
    }
    const proc = file => readFileSync('/proc/' + child.pid + '/' + file, 'utf8')
    const ticks = () => proc('stat').split(' ').slice(13, 15).map(Number).reduce((a, b) => a + b)
    const hz = Number(execFileSync('getconf', ['CLK_TCK'], { encoding: 'utf8' }))
    const startTicks = ticks()
    const idleStart = performance.now()
    await quiet(5000)
    const elapsedMs = performance.now() - idleStart
    const cpuTicks = ticks() - startTicks
    const status = proc('status')
    return {
      startupMs, recentMs: stats(recent), searchMs: stats(search), contextMs: stats(context),
      idleRssKiB: Number(status.match(/^VmRSS:\s+(\d+)/m)[1]),
      peakRssKiB: Number(status.match(/^VmHWM:\s+(\d+)/m)[1]),
      cpuTicks, ticksPerSecond: hz, elapsedMs, idleOneCorePercent: 100_000 * cpuTicks / hz / elapsedMs
    }
  } finally {
    if (child?.exitCode === null) {
      const exit = once(child, 'exit')
      child.stdin.end()
      await exit
    }
    rmSync(home, { recursive: true, force: true })
  }
}

const baseline = [], enabled = []
for (let i = 0; i < pairs; i++) {
  for (const installed of i % 2 === 0 ? [false, true] : [true, false]) {
    const result = await browserCase(installed)
    ;(installed ? enabled : baseline).push(result)
  }
}
const deltas = enabled.map((run, i) => run.pssKiB - baseline[i].pssKiB)
console.log(JSON.stringify({
  environment: {
    cpu: cpus()[0].model, ramMiB: Math.round(totalmem() / 1024 / 1024),
    kernel: release(), node: process.version, browser: enabled[0].browser
  },
  pairs,
  idleBrowserPssKiB: {
    baseline: baseline.map(run => run.pssKiB),
    enabled: enabled.map(run => run.pssKiB),
    pairedDifference: deltas,
    meanDifference: deltas.reduce((x, y) => x + y) / pairs
  },
  keydownToInputMs: {
    baseline: stats(baseline.flatMap(run => run.samples)),
    enabled: stats(enabled.flatMap(run => run.samples))
  },
  nativeHost: await hostCase()
}, null, 2))
