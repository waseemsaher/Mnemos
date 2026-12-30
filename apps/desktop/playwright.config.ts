import { existsSync } from "node:fs"
import { defineConfig } from "@playwright/test"

const chromium =
  process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH ??
  (existsSync("/usr/bin/chromium") ? "/usr/bin/chromium" : undefined)

export default defineConfig({
  testDir: "./tests",
  workers: 1,
  timeout: 60_000,
  use: {
    browserName: "chromium",
    actionTimeout: 8000,
    launchOptions: { executablePath: chromium },
    baseURL: "http://127.0.0.1:1429",
    viewport: { width: 1240, height: 820 },
    reducedMotion: "reduce",
    serviceWorkers: "block",
  },
  webServer: {
    command:
      "npm run build && npx --no-install vite preview --host 127.0.0.1 --port 1429 --strictPort",
    url: "http://127.0.0.1:1429",
    timeout: 120_000,
  },
})
