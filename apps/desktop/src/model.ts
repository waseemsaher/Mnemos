/** Wire types for docs/API.md and the restricted native host. */
export type Preferences = {
  language: "en" | "ar"
  theme: "dark" | "light" | "system"
  minutes: number
  interaction: "passive" | "assisted"
  search_key: "k" | "j" | "f"
}

export const defaults: Preferences = {
  language: "en",
  theme: "system",
  minutes: 10,
  interaction: "assisted",
  search_key: "k",
}

export type Choice = "new_default" | "open_default" | "new" | "open" | "restore" | "incognito"
export type Pending = { id: number; name: string }
export type Session = Pending & { incognito: boolean; local_ai: boolean }
export type Computing = "lightweight" | "hybrid" | "full"
export type Start = { default_exists: boolean; preferences: Preferences }
export type Profile = "standard" | "local_only" | "private_cloud"
export type Access = "deny" | "ask" | "read" | "write"
export type Grant = {
  client: string
  project: number
  access: Access
  expires: number | null
}
export type Exception = {
  client: string
  project: number
  conversation: number | null
  kind: string | null
}
export type PrivacyReport = {
  mode: Profile
  confirmed_handoffs: number
  confirmed_tokens: number
  sensitive: number
  memories: number
  permissions: Grant[]
  exclusions: Exception[]
}
export type Stats = {
  privacy: Profile
  projects: number
  conversations: number
  messages: number
  files: number
  bytes: number
  last_backup: number | null
}
export type Project = {
  id: number
  name: string
  aliases: string[]
  conversations: number
  files: number
  updated: number
}
export type Conversation = {
  id: number
  project: number
  title: string
  source: string
  updated: number
  messages: number
  sensitive: boolean
  file_id: number | null
  memory: boolean
}
export const memoryKinds = [
  "identity",
  "project",
  "episode",
  "working",
  "file",
  "decision",
  "preference",
  "relationship",
] as const
export const memoryStatuses = [
  "stated",
  "decided",
  "suggested",
  "confirmed",
  "inferred",
  "outdated",
  "question",
] as const
export type MemoryFields = {
  kind: (typeof memoryKinds)[number]
  status: (typeof memoryStatuses)[number]
  content: string
  pinned: boolean
  sensitive: boolean
  confidence: number
  expires: number | null
  tags: string[]
}
export type Memory = MemoryFields & {
  id: number
  project: number
  created: number
  updated: number
  version: number
  source_conversation: number | null
}
export type Message = { id: number; role: string; content: string; timestamp: number | null }
export type Hit = {
  id: number
  conversation: number
  project: number
  title: string
  source: string
  role: string
  excerpt: string
  timestamp: number | null
  sensitive: boolean
}
export type Prepared = {
  text: string
  estimated_tokens: number
  sources: { conversation: number; message: number; title: string; source: string }[]
}
export type ContextInput = {
  project: number
  budget: number
  level: number
  query?: string
  conversation?: number
  exclude: number[]
}
export type HandoffOptions = ContextInput & {
  destination: string
  retained: boolean
  valid_minutes: number
}
export type VaultFile = {
  id: number
  project: number
  name: string
  sha256: string
  size: number
  protected: boolean
  sensitive: boolean
  version: number
  stored_at: number | null
  conversation: number | null
  indexed: boolean
}
export type Format =
  "txt" | "md" | "transcript" | "json" | "jsonl" | "chatgpt" | "claude" | "legacy" | "file"
export type Imported = { imported: number; duplicates: number; files: number }
type PageRequest = { limit: number; offset: number }
type Scope = { project?: number }
export type Filters = Scope & { source?: string; since?: number }

// Each allowed operation has one input and one response type.
export type AutomationReport = {
  audit_events: number
  grants: {
    id: number
    origin: string
    account: string
    project: number
    mode: string
    capture: boolean
    enabled: boolean
    conversations: number
    memories: number
    updated: number | null
  }[]
}
export type Queries = {
  automation_status: [Record<string, never>, AutomationReport]

  privacy: [{ mode?: Profile }, PrivacyReport]
  projects: [undefined, Project[]]
  memories: [PageRequest & Scope, Memory[]]
  memory: [{ id: number }, Memory]
  memory_history: [{ id: number }, Memory[]]
  stats: [undefined, Stats]
  conversation: [{ conversation: number }, Conversation]
  message_position: [{ conversation: number; message: number }, { offset: number }]
  conversations: [PageRequest & Filters, Conversation[]]
  messages: [PageRequest & { conversation: number }, Message[]]
  search: [PageRequest & Filters & { query: string }, Hit[]]
  context: [ContextInput, Prepared]
  preview_handoff: [
    { options: HandoffOptions },
    Prepared & { review?: string; omitted_as_retained: number; privacy: Profile },
  ]
  files: [PageRequest & Scope, VaultFile[]]
  verify: [undefined, { ok: true }]
}
export type Operations = Queries & {
  pause_automation: [{ id: number }, { paused: boolean }]
  confirm_handoff: [
    { options: HandoffOptions; review: string },
    { confirmed: true; sources: number; estimated_tokens: number; expires: number },
  ]
  clear_handoffs: [{ project: number; destination: string }, { cleared: number }]
  permit: [{ project: number; client: string; access: Access; minutes?: number }, Grant]
  exclude: [
    { project: number; client: string; kind?: string; conversation?: number; blocked: boolean },
    { blocked: boolean },
  ]
  remember: [
    MemoryFields & { project: number; source_conversation?: number },
    { id: number; version: number },
  ]
  revise: [MemoryFields & { id: number; version: number }, { id: number; version: number }]
  project: [{ name: string; aliases: string[] }, { id: number }]
  import: [
    {
      project: number
      title: string
      data: string
      format: Format
      source?: string
      sensitive: boolean
    },
    Imported,
  ]
  move: [{ conversation: number; project: number }, { id: number }]
  sensitivity: [{ conversation: number; sensitive: boolean }, { id: number }]
  forget: [{ conversation: number }, { id: number }]
  file_sensitivity: [{ file: number; sensitive: boolean }, { id: number; sensitive: boolean }]
  forget_file: [{ file: number }, { id: number }]
}
export type PackageKind = "full" | "lightweight" | "context"
export type Inventory = {
  ok: true
  kind: PackageKind
  incremental: boolean
  reused: number
  projects: number
  conversations: number
  memories: number
  files: number
  omitted: number
}
export type MergeReport = Imported & {
  projects: number
  memories: number
  deferred_memories: number
  matched: number
  omitted: number
  conflicts: number
}
export type Transfers = {
  portable: [Scope & { kind: PackageKind }, { bytes: number }]
  incremental: [Scope, { bytes: number }]
  verify_portable: [undefined, Inventory]
  verify_incremental: [undefined, Inventory]
  import_portable: [undefined, MergeReport]
  import_incremental: [undefined, MergeReport]
  reconstruct: [undefined, MergeReport]
  split_portable: [{ part_mib: number }, { bytes: number; parts: number; sha256: string }]
  join_portable: [undefined, { bytes: number }]
  import_file: [{ project: number; format: Format; sensitive: boolean }, Imported]
  backup: [undefined, { bytes: number }]
  export: [Scope, { bytes: number }]
  extract: [{ file: number }, { bytes: number }]
}

export type Page =
  | { view: "overview" | "privacy" | "settings" | "backups" | "local_ai" }
  | { view: "projects" | "conversations" | "files"; project?: number }
  | { view: "memories"; project?: number }
  | { view: "memory"; id: number }
  | { view: "search"; query?: string; project?: number }
  | { view: "thread"; conversation: number; message?: number }
  | { view: "context"; project?: number; conversation?: Conversation }

export type Modal =
  | { kind: "palette" }
  | { kind: "packages"; project?: number }
  | { kind: "memory"; edit?: Memory; history?: Memory; source?: Conversation; project?: number }
  | { kind: "forget_memory"; memory: Memory }
  | { kind: "project"; edit?: Project }
  | { kind: "import"; project?: number; file?: boolean }
  | { kind: "move"; conversation: Conversation }
  | { kind: "forget"; conversation: Conversation }
  | { kind: "file"; file: VaultFile }
  | { kind: "export"; project?: number }
  | { kind: "privacy"; conversation: Conversation }

export type Translate = (en: string, ar: string) => string
