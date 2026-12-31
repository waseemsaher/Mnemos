import { invoke } from "@tauri-apps/api/core"
import type { Computing, Prepared, Profile } from "./model"

export type HardwareReport = {
  os: string
  architecture: string
  cpu_threads: number | null
  total_ram_bytes: number | null
  available_ram_bytes: number | null
  available_disk_bytes: number | null
  graphics:
    | {
        vendor: string | null
        model: string | null
        dedicated_bytes: number | null
        available_bytes: number | null
      }[]
    | null
  runtime_names_on_path: string[] | null
  recommendation: "lightweight" | "hybrid" | "local_generation"
}
type Task =
  | { kind: "summarize"; budget: number; focus?: string }
  | { kind: "ask"; budget: number; question: string; focus?: string }
  | { kind: "search"; query: string; semantic: boolean }
export type RequestInput = { project: number; model: string; task: Task }
export type Preview = {
  project: number
  mode: Computing
  profile: Profile
  approval: string
  wire: string
  sources: Prepared["sources"]
  post: { target: string; body: Record<string, unknown> }
}
type Match = {
  id: number
  conversation: number
  title: string
  source: string
  excerpt: string
  similarity?: number
}
export type Output =
  | { status: "local_ai"; generated: string; sources: Prepared["sources"] }
  | { status: "local_ai"; results: Match[]; ranking: "hybrid" | "semantic" }
  | { status: "fallback"; method: "extractive"; reason: string; context: Prepared }
  | { status: "fallback"; method: "recent" | "keyword"; reason: string; results: Match[] }
type Requests = {
  configure: [{ mode: Computing }, Computing]
  detect: [{ gpu: boolean; runtimes: boolean }, HardwareReport]
  preview: [{ input: RequestInput }, Preview]
  run: [
    {
      input: RequestInput
      review: Pick<Preview, "mode" | "approval" | "profile"> & { arabic: boolean }
    },
    Output | null,
  ]
}
export function local<Key extends keyof Requests>(
  id: number,
  op: Key,
  parameters: Requests[Key][0],
) {
  return invoke<Requests[Key][1]>("local", { id, request: { op, ...parameters } })
}
