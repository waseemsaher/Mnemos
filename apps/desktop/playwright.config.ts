import { existsSync } from "node:fs"
import { defineConfig } from "@playwright/test"

const chromium =
  process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH ??
  (existsSync("/usr/bin/chromium") ? "/usr/bin/chromium" : undefined)
const firefox = process.env.PLAYWRIGHT_FIREFOX_EXECUTABLE_PATH

export default defineConfig({
  testDir: "./tests",
  workers: 1,
  timeout: 60_000,
  use: {
    browserName: firefox ? "firefox" : "chromium",
    actionTimeout: 8000,
    launchOptions: { executablePath: firefox || chromium },
    baseURL: "https://mnemos.test",
    viewport: { width: 1240, height: 820 },
    reducedMotion: "reduce",
    serviceWorkers: "block",
  },
})
