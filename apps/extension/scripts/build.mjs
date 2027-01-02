import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

process.chdir(fileURLToPath(new URL('..', import.meta.url)))
const pkg = JSON.parse(readFileSync('package.json', 'utf8'))
const ids = JSON.parse(readFileSync('identifiers.json', 'utf8'))
const hash = createHash('sha256').update(Buffer.from(ids.chromiumPublicIdentity, 'base64')).digest('hex')
const id = hash.slice(0, 32).replace(/./g, x => String.fromCharCode(97 + parseInt(x, 16)))
if (id !== ids.chromiumId) throw new Error('Chromium manifest ID mismatch')

const icons = Object.fromEntries([16, 32, 48, 128].map(size => [size, 'icon-' + size + '.png']))
const manifest = {
  manifest_version: 3,
  name: 'Mnemos',
  description: pkg.description,
  version: pkg.version.split('-')[0],
  icons,
  action: { default_popup: 'popup.html', default_title: 'Open Mnemos', default_icon: icons },
  permissions: ['nativeMessaging', 'storage', 'scripting'],
  optional_host_permissions: ['https://chatgpt.com/*', 'https://claude.ai/*', 'https://gemini.google.com/*', 'https://chat.deepseek.com/*', 'http://localhost/*', 'http://127.0.0.1/*'],
  options_ui: { page: 'automation.html', open_in_tab: true },
  incognito: 'not_allowed',
  content_security_policy: {
    extension_pages: "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; object-src 'none'; connect-src 'none'; base-uri 'none'; form-action 'none'"
  }
}

rmSync('dist', { recursive: true, force: true })
execFileSync(process.execPath, ['node_modules/typescript/bin/tsc', '-p', 'tsconfig.json'], { stdio: 'inherit' })
cpSync('static', 'dist/chromium', { recursive: true })
cpSync('dist/chromium', 'dist/firefox', { recursive: true })
for (const [target, metadata] of Object.entries({
  chromium: { background: { service_worker: 'automation-background.js', type: 'module' }, key: ids.chromiumPublicIdentity, version_name: pkg.version },
  firefox: { background: { scripts: ['automation-background.js'], type: 'module' }, browser_specific_settings: { gecko: {
    id: ids.firefoxId,
    strict_min_version: '140.0',
    data_collection_permissions: { required: ['none'] }
  } } }
})) {
  writeFileSync('dist/' + target + '/manifest.json', JSON.stringify({ ...manifest, ...metadata }, null, 2) + '\n')
}

// Content scripts are classic scripts in an isolated world. Bundle only these
// two dependency-free DOM modules. Imports are type-only or this local module.
for (const target of ['chromium','firefox']) {
  const path = 'dist/' + target + '/'
  const files = ['capture-dom.js','capture-content.js'].map(file => readFileSync(path+file,'utf8'))
  const bundle = files.join('\n').replace(/^import\s*\{[^}]*\}\s+from\s*['"]\.\/capture-dom\.js['"];?\s*$/gm,'').replace(/^export /gm,'')
  if (/^import /m.test(bundle)) throw Error('Unexpected content script dependency')
  writeFileSync(path+'capture-bundle.js','(() => {\n'+bundle+'\n})()\n')
}
