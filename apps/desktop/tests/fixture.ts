import { execFileSync, spawn } from "node:child_process"
import { createInterface } from "node:readline"
import { test as base, expect, type Page } from "@playwright/test"

// Obtain the test executable from Cargo instead of guessing hashed target paths.
function buildBridge(localAI: boolean) {
  const features = localAI ? ["--features", "local-ai"] : []
  const build = execFileSync(
    "cargo",
    ["test", "--locked", "--no-run", "--message-format=json", ...features],
    {
      cwd: "src-tauri",
      encoding: "utf8",
      maxBuffer: 32 * 1024 * 1024,
      stdio: ["ignore", "pipe", "inherit"],
    },
  )
  const binary = build
    .trim()
    .split("\n")
    .map(
      (line) =>
        JSON.parse(line) as {
          reason: string
          profile?: { test: boolean }
          executable?: string
        },
    )
    .find((item) => item.reason === "compiler-artifact" && item.executable && item.profile?.test)
  if (!binary?.executable) throw Error("Test executable unavailable")
  return binary.executable
}

type Response = { Ok: unknown } | { Err: string }

export const test = base.extend<{ app: Page }, { localAI: boolean; executable: string }>({
  localAI: [false, { scope: "worker", option: true }],
  executable: [
    async ({ localAI }, use) => {
      await use(buildBridge(localAI))
    },
    { scope: "worker", timeout: 900_000 },
  ],
  app: async ({ page, executable }, use) => {
    const process = spawn(executable, ["browser_bridge", "--ignored", "--nocapture"], {
      stdio: ["pipe", "pipe", "inherit"],
    })
    const pending: ((reply: Response) => void)[] = []
    const lines = createInterface({ input: process.stdout })
    lines.on("line", (line) => {
      const marker = "MNEMOS_TEST "
      if (line.startsWith(marker))
        pending.shift()?.(JSON.parse(line.slice(marker.length)) as Response)
    })
    const finished = new Promise<number | null>((resolve) =>
      process.once("close", (code) => {
        for (const cb of pending) cb({ Err: "unavailable" })
        resolve(code)
      }),
    )
    await page.exposeFunction(
      "testHost",
      (cmd: string, args: Record<string, unknown>) =>
        new Promise<Response>((resolve) => {
          pending.push(resolve)
          process.stdin.write(JSON.stringify({ cmd, args }) + "\n")
        }),
    )
    await page.addInitScript(() => {
      const bridge = window as unknown as {
        testHost: (cmd: string, args: object) => Promise<Response>
      }
      Object.assign(window, {
        __TAURI_INTERNALS__: {
          async invoke(cmd: string, args: object = {}) {
            // File dialogs and event listeners are isolated. Feature tests also replace hardware and runtime calls in Rust.
            if (cmd.startsWith("plugin:event|")) return 1
            const reply = await bridge.testHost(cmd, args)
            if ("Err" in reply) throw reply.Err
            // Let tests model owner edits from a second client during a preview.
            if (cmd === "unlock")
              Object.assign(window, { testSession: (reply.Ok as { id: number }).id })
            return reply.Ok
          },
          transformCallback: () => 1,
          unregisterCallback: () => {},
        },
        __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} },
      })
    })
    const unexpected: string[] = []
    page.on("pageerror", (error) => unexpected.push(error.message))
    // Resolve only the bundled application. No port, dev server, arbitrary file
    // lookup or outbound requests are needed to exercise the native bridge.
    await page.context().route("**/*", (route) => {
      const url = new URL(route.request().url())
      if (url.origin === "https://mnemos.test" && route.request().method() === "GET") {
        if (url.pathname === "/") return route.fulfill({ path: "dist/index.html" })
        if (/^\/assets\/[a-zA-Z0-9_-]+\.(js|css|woff2)$/.test(url.pathname))
          return route.fulfill({ path: "dist" + url.pathname })
      }
      unexpected.push("Unexpected request outside the desktop bundle")
      return route.abort()
    })
    try {
      await page.goto("/")
      await use(page)
      expect(unexpected).toEqual([])
    } finally {
      process.stdin.end()
      expect(await finished).toBe(0)
    }
  },
})

export { expect }

export const phrase = "synthetic testing phrase"
export async function createVault(page: Page) {
  await page.getByLabel("Passphrase", { exact: true }).fill(phrase)
  await page.getByLabel("Confirm passphrase").fill(phrase)
  await page.getByRole("button", { name: "Create vault" }).click()
  await expect(page.getByRole("heading", { name: "Overview" })).toBeVisible()
}

export async function createProject(page: Page, name: string, aliases = "") {
  await page.keyboard.press("Control+n")
  const dialog = page.getByRole("dialog")
  await dialog.getByLabel("Project name").fill(name)
  await dialog.getByLabel("Search aliases").fill(aliases)
  await dialog.getByRole("button", { name: "Create project" }).click()
  await expect(page.getByRole("heading", { name, exact: true })).toBeVisible()
}

export async function importText(page: Page, title: string, text: string, privateItem = false) {
  await page.keyboard.press("Control+i")
  const dialog = page.getByRole("dialog")
  await dialog.getByLabel("Title").fill(title)
  await dialog.getByLabel("Conversation", { exact: true }).fill(text)
  if (privateItem) await dialog.getByLabel(/Mark sensitive/).check()
  await dialog.getByRole("button", { name: "Import", exact: true }).click()
  await expect(dialog).not.toBeVisible()
  await expect(page.getByRole("main").getByText(title, { exact: true })).toBeVisible()
}
