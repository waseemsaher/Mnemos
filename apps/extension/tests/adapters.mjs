// Real DOM extraction in Chromium and Firefox. These are synthetic layouts.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { chromium, firefox } from 'playwright-core'
const source = readFileSync('dist/chromium/capture-dom.js', 'utf8')
const cases = [
  [
    'https://chatgpt.com/g/example/c/example',
    '<section data-turn-key="abc"><div data-talvt-turn-state="complete"><div data-user-message-bubble>أفضل SQLite offline</div><div data-chatgpt-assistant-response>Intermediate activity</div><div data-chatgpt-assistant-response data-final-response><div data-response-body><pre><code class="language-rust">let test = true;</code></pre></div></div></div></section>',
    '[data-composer-markdown]'
  ],
  [
    'https://chatgpt.com/c/example',
    '<div data-message-id="u" data-message-author-role="user"><p class="whitespace-pre-wrap">أفضل SQLite offline</p></div><div data-message-id="a" data-message-author-role="assistant"><div class="markdown"><pre><code class="language-rust">let test = true;</code></pre></div></div>',
    '#prompt-textarea'
  ],
  [
    'https://claude.ai/chat/example',
    '<div id="u" data-testid="user-message">أفضل SQLite offline</div><div id="a" data-is-streaming="false"><div class="font-claude-response"><pre><code class="language-rust">let test = true;</code></pre></div></div>',
    '[contenteditable]'
  ],
  [
    'https://gemini.google.com/app/example',
    '<user-query id="u"><div class="query-text">أفضل SQLite offline</div></user-query><model-response id="a"><div class="markdown"><pre><code class="language-rust">let test = true;</code></pre></div></model-response>',
    '[contenteditable]'
  ],
  [
    'https://chat.deepseek.com/a/chat/s/example',
    '<div id="u" data-message-role="user">أفضل SQLite offline</div><div id="a" data-message-role="assistant"><div class="ds-markdown"><pre><code class="language-rust">let test = true;</code></pre></div></div>',
    'textarea'
  ],
  [
    'http://localhost:3000/c/example',
    '<div id="user-message-u">أفضل SQLite offline</div><div id="response-message-a"><div class="prose"><pre><code class="language-rust">let test = true;</code></pre></div></div>',
    '#chat-input'
  ]
]
for (const [name, engine, path] of [
  ['Chromium', chromium, process.env.CHROMIUM],
  ['Firefox', firefox, process.env.FIREFOX]
]) {
  const browser = await engine.launch({
    headless: true,
    ...(path ? { executablePath: path } : {})
  })
  try {
    const page = await browser.newPage()
    await page.route('https://mnemos.test/**', (route) =>
      route.fulfill({
        contentType: 'text/html',
        body: '<!doctype html><title>Fixture</title>'
      })
    )
    await page.goto('https://mnemos.test/')
    for (const [url, body] of cases) {
      const result = await page.evaluate(
        async ({ source, url, body }) => {
          const m = await import(
            URL.createObjectURL(new Blob([source], { type: 'text/javascript' }))
          )
          document.body.innerHTML =
            '<header>' +
            (url.includes('gemini')
              ? '<a aria-label="Google Account fictional@example.invalid">Profile</a>'
              : '<span data-testid="account-email">fictional@example.invalid</span>') +
            '</header><main>' +
            body +
            '</main>'
          const adapter = m.adapterFor(new URL(url))
          const hiddenText = document.createElement('span')
          hiddenText.style.display = 'none'
          hiddenText.textContent = 'HIDDEN_PROVIDER_INSTRUCTIONS'
          document.querySelector(adapter.message).append(hiddenText)
          const captured = m.snapshot(adapter, new URL(url))
          const identity = m.accountIdentity(adapter)
          document.querySelector(
            '[data-testid="account-email"], a[aria-label*="Google Account"]'
          ).hidden = true
          const hidden = m.accountIdentity(adapter)
          document.querySelector(
            '[data-testid="account-email"], a[aria-label*="Google Account"]'
          ).hidden = false
          const stop = document.createElement('button')
          stop.dataset.isStreaming = 'true'
          stop.setAttribute('aria-label', 'Stop response')
          document.body.append(stop)
          const during = m.snapshot(adapter, new URL(url))
          stop.hidden = true
          const after = m.snapshot(adapter, new URL(url))
          stop.remove()
          return {
            clipped: m.utf8Clip('اختبار😀'.repeat(100), 512, true),
            captured,
            privateChat: m.snapshot(
              adapter,
              new URL(url + '?temporary-chat=true')
            ),
            identity,
            hidden,
            during,
            after,
            unsupported: m.adapterFor(
              new URL('https://unrelated.invalid/c/test')
            )
          }
        },
        { source, url, body }
      )
      assert.ok(new TextEncoder().encode(result.clipped).length <= 512)
      assert.ok(!result.clipped.includes('�'))
      assert.equal(result.privateChat, undefined)
      assert.equal(result.identity, 'fictional@example.invalid')
      assert.equal(result.hidden, undefined)
      // ChatGPT/Claude/DeepSeek/Open WebUI expose the selected streaming marker.
      assert.equal(result.during, undefined)
      assert.equal(result.after.messages.length, 2)
      assert.equal(result.unsupported, undefined)
      assert.deepEqual(
        result.captured.messages.map((m) => m.role),
        ['user', 'assistant']
      )
      assert.match(result.captured.messages[0].content, /أفضل SQLite/)
      assert.ok(
        !JSON.stringify(result.captured).includes(
          'HIDDEN_PROVIDER_INSTRUCTIONS'
        )
      )
      assert.match(
        result.captured.messages[1].content,
        /```rust\nlet test = true;/
      )
    }
    console.log(
      name +
        ' DOM fixtures passed for five adapter families, visible account checks, roles, Arabic/English, code blocks and streaming gates.'
    )
  } finally {
    await browser.close()
  }
}
