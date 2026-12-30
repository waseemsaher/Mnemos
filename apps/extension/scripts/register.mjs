// Explicit, per-browser registration. Never touch a system-wide manifest.
import { accessSync, constants, lstatSync, mkdirSync, readFileSync, realpathSync, statSync, unlinkSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { isAbsolute, join } from 'node:path'

const ids = JSON.parse(readFileSync(new URL('../identifiers.json', import.meta.url), 'utf8'))
const [browser, command, option] = process.argv.slice(2)
const profiles = {
  chromium: ['chromium', 'Chromium'],
  chrome: ['google-chrome', 'Google/Chrome'],
  brave: ['BraveSoftware/Brave-Browser', 'Google/Chrome'],
  edge: ['microsoft-edge', 'Microsoft Edge'],
  firefox: [null, 'Mozilla']
}
if (!Object.hasOwn(profiles, browser) || !command || (option && option !== '--print') ||
    (command === '--remove' && option) || process.argv.length > 5) {
  console.error('Usage: node scripts/register.mjs chromium|chrome|brave|edge|firefox <host-binary> [--print] OR <browser> --remove')
  process.exit(2)
}

function directory() {
  const [linux, mac] = profiles[browser]
  if (process.platform === 'darwin') {
    return join(homedir(), 'Library/Application Support', mac, 'NativeMessagingHosts')
  }
  if (process.platform !== 'linux') throw new Error('See docs/extension for manual registration with --print')
  if (browser === 'firefox') return join(homedir(), '.mozilla/native-messaging-hosts')
  const config = process.env.XDG_CONFIG_HOME || join(homedir(), '.config')
  if (!isAbsolute(config)) throw new Error('XDG_CONFIG_HOME must be absolute')
  return join(config, linux, 'NativeMessagingHosts')
}

function manifest(path) {
  return JSON.stringify({
    name: ids.host,
    description: 'Mnemos local vault',
    path,
    type: 'stdio',
    ...(browser === 'firefox'
      ? { allowed_extensions: [ids.firefoxId] }
      : { allowed_origins: ['chrome-extension://' + ids.chromiumId + '/'] })
  }, null, 2) + '\n'
}

if (command === '--remove') {
  const file = join(directory(), ids.host + '.json')
  const stat = lstatSync(file)
  if (!stat.isFile() || stat.size > 64 * 1024) throw new Error('Unrecognized manifest')
  const current = readFileSync(file, 'utf8')
  if (manifest(JSON.parse(current).path) !== current) throw new Error('Refusing to remove a modified manifest')
  unlinkSync(file)
  console.log('Removed', file)
} else {
  const binary = realpathSync(command)
  const stat = statSync(binary)
  if (!stat.isFile()) throw new Error('Expected host executable')
  if (process.platform !== 'win32' && ((stat.mode & 0o022) || ![0, process.getuid()].includes(stat.uid))) {
    throw new Error('Use a trusted, owner-controlled host binary')
  }
  accessSync(binary, constants.X_OK)
  if (option === '--print') {
    process.stdout.write(manifest(binary))
  } else {
    const dir = directory()
    const file = join(dir, ids.host + '.json')
    mkdirSync(dir, { recursive: true, mode: 0o700 })
    writeFileSync(file, manifest(binary), { flag: 'wx', mode: 0o600 })
    console.log('Registered', file)
  }
}
