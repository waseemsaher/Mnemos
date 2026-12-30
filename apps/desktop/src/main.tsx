import { useCallback, useEffect, useState } from "react"
import { createRoot } from "react-dom/client"
import { listen } from "@tauri-apps/api/event"
import { Fingerprint, LoaderCircle } from "lucide-react"
import { activity, bootstrap, explain, lock, savePreferences } from "./ipc"
import { defaults, type Preferences, type Session } from "./model"
import { translator } from "./state"
import { LockScreen } from "./LockScreen"
import { Workspace } from "./Workspace"
import "./styles.css"

function App() {
  const [status, setStatus] = useState<"boot" | "ready" | "failure">("boot")
  const [exists, setExists] = useState(false)
  const [prefs, setPreferences] = useState<Preferences>(defaults)
  const [session, setSession] = useState<Session | null>(null)
  const [expired, setExpired] = useState(false)
  const t = translator(prefs.language)

  const start = useCallback(async () => {
    setStatus("boot")
    try {
      const info = await bootstrap()
      setExists(info.default_exists)
      setPreferences(info.preferences)
      setStatus("ready")
    } catch {
      setStatus("failure")
    }
  }, [])

  useEffect(() => {
    void start()
  }, [start])
  useEffect(() => {
    document.documentElement.lang = prefs.language
    document.documentElement.dir = prefs.language === "ar" ? "rtl" : "ltr"
    document.documentElement.dataset.theme = prefs.theme
  }, [prefs.language, prefs.theme])

  const close = useCallback(
    async (id: number, expired = false) => {
      setSession(null)
      setExpired(expired)
      setStatus("boot")
      try {
        await lock(id)
        await start()
      } catch {
        setStatus("failure")
      }
    },
    [start],
  )

  useEffect(() => {
    if (!session) return
    const id = session.id
    let active = true
    const listener = listen<number>("vault-locked", (event) => {
      if (active && event.payload === id) void close(id, true)
    }).catch(() => {
      // A webview that cannot receive native expiry events must not stay open.
      if (active) void close(id, true)
    })
    let last = 0
    const touch = () => {
      const now = Date.now()
      if (now - last < 3000) return
      last = now
      void activity(id, prefs.minutes).catch(() => {
        if (active) void close(id, true)
      })
    }
    touch()
    const events = ["keydown", "pointerdown", "wheel", "input"]
    for (const event of events) window.addEventListener(event, touch, { passive: true })
    return () => {
      active = false
      void listener.then((unlisten) => unlisten?.())
      for (const event of events) window.removeEventListener(event, touch)
    }
  }, [session, prefs.minutes, close])

  if (status === "failure")
    return (
      <main className="centered gap-4">
        <Fingerprint size={32} />
        <p role="alert">{explain("unavailable", t)}</p>
        <button className="btn primary" onClick={start}>
          {t("Try again", "حاول مرة أخرى")}
        </button>
      </main>
    )
  if (status === "boot")
    return (
      <main className="centered">
        <LoaderCircle className="spin" aria-label={t("Loading", "جارٍ التحميل")} />
      </main>
    )

  if (session === null)
    return (
      <LockScreen
        exists={exists}
        expired={expired}
        prefs={prefs}
        change={setPreferences}
        opened={setSession}
      />
    )

  async function change(next: Preferences) {
    if (!session) return
    if (!session.incognito) await savePreferences(session.id, next)
    setPreferences(next)
  }

  return (
    <Workspace
      key={session.id}
      session={session}
      prefs={prefs}
      change={change}
      lock={() => void close(session.id)}
    />
  )
}

createRoot(document.getElementById("root")!).render(<App />)
