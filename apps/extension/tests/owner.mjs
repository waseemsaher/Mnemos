// Only for the synthetic homes created by the browser tests. Feed the
// passphrase through a pipe. No terminal, unlocked account or keyring needed.
import { execFile } from 'node:child_process'
import { join } from 'node:path'

export function owner(bin, env, passphrase) {
  if (!env.HOME || env.HOME === process.env.HOME || !env.XDG_DATA_HOME) {
    throw new Error('Expected an isolated test home')
  }
  return (...args) => new Promise((resolve, reject) => {
    const child = execFile(join(bin, 'mnemos'), ['--passphrase-stdin', ...args], {
      env, encoding: 'utf8', timeout: 20000
    }, (error, output) => {
      if (error) return reject(error)
      try { resolve(JSON.parse(output)) } catch (cause) { reject(cause) }
    })
    child.stdin.on('error', reject)
    child.stdin.end(passphrase + '\n')
  })
}
