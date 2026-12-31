import AxeBuilder from "@axe-core/playwright"
import type { Page } from "@playwright/test"
import { test, expect, createVault, createProject, importText, phrase } from "./fixture"

// Cargo's test binary substitutes both provider calls and hardware detection.
// No model, network listener, driver discovery or user's clipboard is involved.
test.use({ localAI: true })

async function click(app: Page, name: string) {
  await app.getByRole("button", { name, exact: true }).click()
}

async function prepare(app: Page, mode: "hybrid" | "full") {
  await createVault(app)
  await createProject(app, "Atlas")
  await importText(app, "Elevation", "Use a local reference for elevation.")
  await importText(app, "Private", "Sensitive workshop unrelated to elevation.", true)
  await click(app, "Local AI")
  await app.getByLabel("Computing mode").selectOption(mode)
  await app.getByLabel("Installed model").fill("demo:local")
}

async function review(app: Page) {
  const confirm = app.getByRole("button", { name: "Continue to confirmation…" })
  await expect(confirm).toBeDisabled()
  await app.getByLabel("I reviewed the destination").check()
  await confirm.click()
}

test("hardware is opt-in, modes are temporary and incognito has no provider tools", async ({
  app,
}) => {
  await createVault(app)
  await click(app, "Local AI")
  const mode = app.getByLabel("Computing mode")
  await expect(mode).toHaveValue("lightweight")
  await expect(app.getByText("Ollama request")).toHaveCount(0)
  await expect(app.getByText(/Suggested mode/)).toHaveCount(0)
  await click(app, "Check hardware")
  await expect(app.getByText("Suggested mode · Lightweight")).toBeVisible()
  await expect(app.getByText("Runtime names on PATH")).toHaveCount(0)
  await app.getByLabel("Include GPU").check()
  await app.getByLabel("Look for local runtimes").check()
  await click(app, "Check hardware")
  await expect(app.getByText("No device reported")).toBeVisible()
  await expect(app.getByText("None found")).toBeVisible()
  await mode.selectOption("hybrid")
  await click(app, "Overview")
  await click(app, "Local AI")
  await expect(mode).toHaveValue("hybrid")
  await click(app, "Lock")
  await app.getByLabel("Passphrase", { exact: true }).fill(phrase)
  await click(app, "Unlock vault")
  await click(app, "Local AI")
  await expect(mode).toHaveValue("lightweight")
  await click(app, "Lock")
  await click(app, "Start an incognito session")
  await expect(app.getByRole("button", { name: "End session", exact: true })).toBeVisible()
  await expect(app.getByRole("button", { name: "Local AI", exact: true })).toHaveCount(0)
})

test("review only eligible sources, simulate cancellation, and quote a generated answer as plain text", async ({
  app,
}) => {
  await prepare(app, "full")
  await app.getByRole("combobox", { name: "Task" }).selectOption("ask")
  await app.getByLabel("Question").fill("How do we handle elevation?")
  await app.getByLabel("Installed model").fill("demo:decline")
  await click(app, "Preview request")
  await expect(app.getByLabel("Model input")).toContainText("How do we handle elevation?")
  await click(app, "Show JSON request")
  const payload = app.getByLabel("Complete JSON request")
  await expect(payload).toContainText("local reference for elevation")
  await expect(payload).toContainText("How do we handle elevation?")
  await expect(payload).not.toContainText("Sensitive workshop")
  await expect(app.getByText("POST http://127.0.0.1:11434/api/generate")).toBeVisible()
  await expect(app.getByText(/Review code/)).toBeVisible()
  await review(app)
  await expect(app.locator(".toast[role=status]")).toContainText("Cancelled")
  await app.getByLabel("Installed model").fill("demo:local")
  await click(app, "Preview request")
  await review(app)
  await expect(app.locator("blockquote")).toContainText("<b>untrusted</b>")
  await expect(app.locator("blockquote b")).toHaveCount(0)
  await click(app, "Overview")
  await app.keyboard.press("/")
  await app.getByLabel("Search vault").fill("untrusted")
  await expect(app.getByText("No matches")).toBeVisible()
})

test("hybrid and semantic reranking stay scoped and provider failure falls back to keywords", async ({
  app,
}) => {
  await prepare(app, "hybrid")
  const task = app.getByRole("combobox", { name: "Task" })
  await expect(task.locator("option[value=ask]")).toHaveCount(0)
  await app.getByLabel("Search terms").fill("elevation")
  await click(app, "Preview request")
  await expect(app.getByText("POST http://127.0.0.1:11434/api/embed")).toBeVisible()
  await expect(app.getByLabel("Model input")).toContainText("reference for elevation")
  await click(app, "Show JSON request")
  await expect(app.getByLabel("Complete JSON request")).not.toContainText("Sensitive workshop")
  const scan = await new AxeBuilder({ page: app })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
    .analyze()
  expect(
    scan.violations.map((issue) => [issue.id, issue.nodes.map((node) => node.target)]),
  ).toEqual([])
  await review(app)
  await expect(app.getByText("Ranked matches")).toBeVisible()
  await expect(app.locator(".ai-matches")).toContainText("reference for elevation")
  await click(app, "Back to inputs")
  await task.selectOption("semantic")
  await app.getByLabel("Installed model").fill("demo:offline")
  await click(app, "Preview request")
  await review(app)
  await expect(app.getByText("Keyword matches")).toBeVisible()
  await expect(app.locator(".ai-matches")).not.toContainText("Sensitive workshop")
})

test("invalid model, changed profile and revoked local access prevent use of old requests", async ({
  app,
}) => {
  await prepare(app, "full")
  await app.getByLabel("Installed model").fill("https://invalid.example")
  await click(app, "Preview request")
  await expect(app.getByRole("alert")).toContainText("name:tag")
  await app.getByLabel("Installed model").fill("demo:local")
  await click(app, "Preview request")
  await expect(app.getByLabel("Model input")).toBeVisible()
  await app.evaluate(async () => {
    const host = window as unknown as {
      testSession: number
      __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<unknown> }
    }
    await host.__TAURI_INTERNALS__.invoke("operate", {
      id: host.testSession,
      request: { op: "privacy", mode: "local_only" },
    })
  })
  await review(app)
  await expect(app.getByRole("alert")).toContainText("Approval no longer matches")
  await click(app, "Project permissions")
  await app.getByRole("combobox", { name: "Integration" }).selectOption("local-ai")
  await click(app, "Save permission")
  await expect(app.getByTestId("access")).toHaveText("Deny")
  await click(app, "Local AI")
  await app.getByLabel("Installed model").fill("demo:local")
  await click(app, "Preview request")
  await expect(app.getByRole("alert")).toContainText("Check project access")
  await expect(app.getByLabel("Complete JSON request")).toHaveCount(0)
})
