import { createContext, useContext, useEffect, useState } from "react"
import { operate } from "./ipc"
import type {
  Computing,
  Modal,
  Page,
  Preferences,
  Project,
  Queries,
  Session,
  Stats,
  Translate,
} from "./model"

type SessionState = {
  session: Session
  page: Page
  projects: Project[]
  stats?: Stats
  revision: number
  t: Translate
  prefs: Preferences
  computing: Computing
  configure: (mode: Computing) => void
  copyAllowed: boolean
  allowCopy: (v: boolean) => void
  settings: (p: Preferences) => Promise<void>
  go: (p: Page) => void
  show: (m: Modal | null) => void
  refresh: () => void
  lock: () => void
  notify: (message: string, error?: boolean) => void
}

export const WorkspaceContext = createContext<SessionState | null>(null)

export function useWorkspace() {
  const value = useContext(WorkspaceContext)
  if (!value) throw new Error("Missing workspace")
  return value
}

type Result<T> = { key: string; data?: T; error?: unknown }

/** Resolve only the current request. Keep no cross-page cache of private data. */
export function useRead<Key extends keyof Queries>(
  id: number,
  revision: number,
  op: Key,
  input: Queries[Key][0],
  enabled = true,
) {
  const key = JSON.stringify([id, revision, op, input, enabled])
  const [result, setResult] = useState<Result<Queries[Key][1]>>({ key: "" })
  useEffect(() => {
    if (!enabled) return
    let active = true
    operate(id, op, input).then(
      (data) => {
        if (active) setResult({ key, data })
      },
      (error: unknown) => {
        if (active) setResult({ key, error })
      },
    )
    return () => {
      active = false
    }
    // key is the serialized form of every input, including vault and revision.
  }, [key])
  if (!enabled || result.key !== key) return { pending: enabled, data: undefined, error: undefined }
  return { pending: false, data: result.data, error: result.error }
}

export function useQuery<Key extends keyof Queries>(
  op: Key,
  input: Queries[Key][0],
  enabled = true,
) {
  const { session, revision } = useWorkspace()
  return useRead(session.id, revision, op, input, enabled)
}

export function useDebounce(value: string, delay = 180) {
  const [result, setResult] = useState(value)
  useEffect(() => {
    const timer = window.setTimeout(() => setResult(value), delay)
    return () => window.clearTimeout(timer)
  }, [value, delay])
  return result
}

export function translator(language: string): Translate {
  return (en, ar) => (language === "ar" ? ar : en)
}
