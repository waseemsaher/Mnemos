import { defineConfig } from "vite"
import react from "@vitejs/plugin-react"
import tailwindcss from "@tailwindcss/vite"

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: { port: 1420, host: "127.0.0.1", strictPort: true },
  build: { target: ["es2022", "safari16.4"] },
})
