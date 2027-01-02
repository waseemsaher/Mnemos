import type { Page } from "@playwright/test"
import { test, expect, createVault, createProject, importText, phrase } from "./fixture"

async function setup(app: Page) {
  await createVault(app)
  await createProject(app, "Navigation")
  await importText(app, "Map tiles", "Keep route data offline.")
}
function click(app: Page, name: string) {
  return app.getByRole("button", { name, exact: true }).click()
}

test("grant duration, scoped exclusions and persisted local-only profile", async ({ app }) => {
  await app.clock.install()
  await setup(app)
  await click(app, "Privacy")
  const mode = app.getByLabel("Privacy profile")
  const integration = app.getByRole("combobox", { name: "Integration", exact: true })
  const permission = app.getByLabel("New permission")
  const current = app.getByTestId("access")
  await expect(mode).toHaveValue("standard")
  await expect(current).toHaveText("Read and import")
  await permission.selectOption("ask")
  await click(app, "Save permission")
  await expect(current).toHaveText("Ask first")
  await click(app, "Exclude from retrieval")
  await expect(app.getByText("Retrieval exclusions · 1")).toBeVisible()
  await app.getByLabel("Exclude by").selectOption("item")
  await app.getByRole("combobox", { name: "Record", exact: true }).selectOption({ index: 1 })
  await click(app, "Exclude from retrieval")
  await expect(app.getByText("Retrieval exclusions · 2")).toBeVisible()
  await click(app, "Remove exclusion")
  await expect(app.getByText("Retrieval exclusions · 1")).toBeVisible()
  await integration.selectOption("local-ai")
  await expect(current).toHaveText("Read only")
  await expect(permission.locator('[value="write"]')).toHaveCount(0)
  await expect(app.getByText("Retrieval exclusions · 0")).toBeVisible()
  await integration.selectOption("mcp")
  const suffix = app.getByLabel("MCP client name")
  await suffix.fill("invalid+client")
  await expect(suffix).toHaveAttribute("aria-invalid", "true")
  await expect(permission).toHaveCount(0)
  await suffix.fill("workbench")
  await expect(current).toHaveText("Deny")
  await permission.selectOption("write")
  await expect(app.getByLabel("Keep this permission")).toHaveCount(0)
  await app.getByLabel("Duration in minutes").fill("1")
  await click(app, "Save permission")
  await expect(current).toHaveText("Read and propose")
  await app.clock.fastForward(65_000)
  await expect(current).toHaveText("Deny")
  await expect(app.getByText("Expired", { exact: true })).toBeVisible()
  await mode.selectOption("local_only")
  await click(app, "Apply profile")
  await expect(app.getByLabel("Desktop clipboard")).toBeDisabled()
  await expect(app.getByText("Local only blocks all MCP requests", { exact: false })).toBeVisible()
  await click(app, "Lock")
  await app.getByLabel("Passphrase", { exact: true }).fill(phrase)
  await click(app, "Unlock vault")
  await click(app, "Privacy")
  await expect(mode).toHaveValue("local_only")
  await expect(current).toHaveText("Ask first")
  await expect(app.getByText("Retrieval exclusions · 1")).toBeVisible()
  await click(app, "Context builder")
  await click(app, "Prepare preview")
  await expect(app.getByText("The Local only profile blocks clipboard sharing.")).toBeVisible()
  await expect(app.getByRole("button", { name: "Allow manual sharing" })).toHaveCount(0)
  await expect(app.getByLabel("Continue an existing chat")).toHaveCount(0)
})

// Test capture stays in this page. Do not read or change an OS clipboard.
async function startBuilder(app: Page) {
  await setup(app)
  await app.evaluate(() => {
    const copies: string[] = []
    Object.assign(window, { copies })
    Object.defineProperty(navigator, "clipboard", {
      value: {
        async write(items: ClipboardItem[]) {
          const content = await items[0]!.getType("text/plain")
          copies.push(await content.text())
        },
        async writeText(value: string) {
          copies.push(value)
        },
      },
    })
  })
  await click(app, "Context builder")
}
async function preview(app: Page) {
  await startBuilder(app)
  await click(app, "Prepare preview")
  await click(app, "Allow manual sharing")
  await app.getByLabel("Context text").fill("Previous draft, edited offline.")
}
async function mutate(app: Page, request: Record<string, unknown>) {
  await app.evaluate(async (change) => {
    const local = window as unknown as {
      testSession: number
      __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<unknown> }
    }
    await local.__TAURI_INTERNALS__.invoke("operate", { id: local.testSession, request: change })
  }, request)
}
function copies(app: Page) {
  return app.evaluate(() => (window as unknown as { copies: string[] }).copies)
}

async function tracked(app: Page) {
  await startBuilder(app)
  await app.getByLabel("Continue an existing chat").check()
  const alias = app.getByLabel("Chat alias")
  await alias.fill("private@example.invalid")
  await expect(app.getByRole("button", { name: "Prepare preview" })).toBeDisabled()
  await alias.fill("atlas-04")
  await app.getByLabel("Keep confirmations for").selectOption("15")
  await click(app, "Prepare preview")
  await expect(app.getByText("Full preview", { exact: false })).toBeVisible()
  await click(app, "Allow manual sharing")
}

test("a handoff requires a separate confirmation and fresh retention for a single chat", async ({
  app,
}) => {
  await tracked(app)
  const label = app.getByLabel("Chat alias")
  const retain = app.getByLabel("This chat still has")
  const text = app.getByLabel("Context text")
  const original = await text.inputValue()
  const confirm = app.getByLabel("I pasted the unchanged text")
  await expect(confirm).toHaveCount(0)
  await text.fill("Reviewed edit.")
  await click(app, "Copy context")
  await expect(app.getByText("Edited drafts cannot be recorded as shared.")).toBeVisible()
  await expect(confirm).toHaveCount(0)
  await click(app, "Discard edits")
  await click(app, "Copy context")
  await expect(app.getByRole("button", { name: "Record handoff" })).toBeDisabled()
  expect(await copies(app)).toEqual(["Reviewed edit.", original])
  await retain.check()
  await click(app, "Prepare preview")
  await expect(text).toHaveValue(original)
  await click(app, "Copy context")
  await confirm.check()
  await click(app, "Record handoff")
  await expect(app.getByText(/Handoff recorded until/)).toBeVisible()
  await expect(retain).not.toBeChecked()
  await click(app, "Prepare preview")
  await expect(text).toHaveValue(original)
  await retain.check()
  await click(app, "Prepare preview")
  await expect(app.getByText("No new excerpts", { exact: true })).toBeVisible()
  await label.fill("atlas-05")
  await expect(retain).not.toBeChecked()
  await retain.check()
  await click(app, "Prepare preview")
  await expect(text).toHaveValue(original)
  await label.fill("atlas-04")
  await click(app, "Clear confirmations")
  await expect(app.getByText(/Cleared source confirmations · 1/)).toBeVisible()
  await retain.check()
  await click(app, "Prepare preview")
  await expect(text).toHaveValue(original)
  await click(app, "Privacy")
  await expect(app.getByText(/1 draft ·/)).toBeVisible()
})

test("a change after copying prevents a stale handoff receipt", async ({ app }) => {
  await tracked(app)
  await click(app, "Copy context")
  await app.getByLabel("I pasted the unchanged text").check()
  await mutate(app, { op: "sensitivity", conversation: 1, sensitive: true })
  await click(app, "Record handoff")
  await expect(app.getByText(/Handoff not recorded/)).toBeVisible()
  await expect(app.getByLabel("Context text")).toHaveCount(0)
  await click(app, "Privacy")
  await expect(app.getByText(/0 drafts · 0 est. tokens/)).toBeVisible()
})

test("clipboard copies only the reviewed text within budget, then rejects newly sensitive sources", async ({
  app,
}) => {
  await preview(app)
  const text = app.getByLabel("Context text")
  await expect(app.getByLabel("Token budget")).toBeDisabled()
  await text.fill("z".repeat(1600))
  await expect(app.getByRole("button", { name: "Copy context" })).toBeDisabled()
  await text.fill("My reviewed excerpt")
  await click(app, "Copy context")
  await expect(app.locator(".toast[role=status]")).toContainText("Copied to the system clipboard")
  expect(await copies(app)).toEqual(["My reviewed excerpt"])
  await mutate(app, { op: "sensitivity", conversation: 1, sensitive: true })
  await click(app, "Copy context")
  await expect(app.getByText(/preview could not be revalidated/)).toBeVisible()
  await expect(text).toHaveCount(0)
  expect(await copies(app)).toEqual(["My reviewed excerpt"])
})

test("draft edits cannot introduce credentials, addresses or hidden direction controls into a copy", async ({
  app,
}) => {
  await preview(app)
  const text = app.getByLabel("Context text")
  const copy = app.getByRole("button", { name: "Copy context" })
  for (const [sample, warning] of [
    ["password: [example]", /credentials/],
    ['{"access_token":"[example]"}', /credentials/],
    ["OPENAI_API_KEY=[example]", /credentials/],
    ['{\\"clientSecret\\":\\"[example]\\"}', /credentials/],
    ['{"\\u0070assword":"[example]"}', /credentials/],
    ["contact@demo.invalid", /email addresses/],
    ["مدار \u202eSQLite\u202c", /reading order/],
  ] as const) {
    await text.fill(sample)
    await expect(text).toHaveAccessibleDescription(warning)
    await expect(copy).toBeDisabled()
  }
  expect(await copies(app)).toEqual([])
  await click(app, "Remove direction controls")
  await expect(text).toHaveValue("مدار SQLite")
  await expect(text).toBeFocused()
  await click(app, "Copy context")
  await expect(app.locator(".toast[role=status]")).toContainText("Copied to the system clipboard")
  expect(await copies(app)).toEqual(["مدار SQLite"])
})

test("profile changes invalidate the open draft without exposing its contents", async ({ app }) => {
  await preview(app)
  await mutate(app, { op: "privacy", mode: "local_only" })
  await click(app, "Copy context")
  await expect(app.getByText(/preview could not be revalidated/)).toBeVisible()
  expect(await copies(app)).toEqual([])
  await click(app, "Prepare preview")
  await expect(app.getByText("The Local only profile blocks clipboard sharing.")).toBeVisible()
})

test("returning to the library reloads changes made by another client", async ({ app }) => {
  await createVault(app)
  await createProject(app, "Original")
  await mutate(app, { op: "project", name: "External update", aliases: [] })
  const project = app.locator(".rail-projects").getByText("External update")
  await expect(project).toHaveCount(0)
  await app.evaluate(() => window.dispatchEvent(new Event("focus")))
  await expect(project).toBeVisible()
})
