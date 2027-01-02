import { Suspense, lazy, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react"
import {
  Archive,
  Brain,
  CheckCircle2,
  ChevronsRight,
  CircleAlert,
  Command,
  Cpu,
  EyeOff,
  Files,
  FolderKanban,
  House,
  Layers3,
  LockKeyhole,
  MessagesSquare,
  PanelLeft,
  Plus,
  Search,
  Settings2,
  ShieldCheck,
  X,
  type LucideIcon,
} from "lucide-react"
import Mark from "./Mark.svg"
import { WorkspaceContext, translator, useRead } from "./state"
import type { Computing, Modal, Page, Preferences, Profile, Session } from "./model"
import { Load, ProjectLabel } from "./ui"
import { Dialogs } from "./Dialogs"
import { Overview, Projects } from "./Overview"
import { SearchView, Conversations, Thread, FilesView } from "./Library"
import { Memories, MemoryDetail } from "./Memory"
import { ContextBuilder } from "./Context"
import { Backups, Settings } from "./Settings"
import { Privacy, profileName } from "./Privacy"

const LocalAI = lazy(() => import("./LocalAI"))

type Props = {
  session: Session
  prefs: Preferences
  change: (p: Preferences) => Promise<void>
  lock: () => void
}
type Route = [Page, LucideIcon, string]

function Content({ page }: { page: Page }) {
  switch (page.view) {
    case "overview":
      return <Overview />
    case "memories":
      return <Memories project={page.project} />
    case "memory":
      return <MemoryDetail id={page.id} />
    case "projects":
      return <Projects project={page.project} />
    case "search":
      return <SearchView key={page.query} project={page.project} initial={page.query} />
    case "conversations":
      return <Conversations project={page.project} />
    case "files":
      return <FilesView project={page.project} />
    case "thread":
      return (
        <Thread key={page.conversation} conversation={page.conversation} message={page.message} />
      )
    case "context":
      return (
        <ContextBuilder
          key={page.project + "/" + page.conversation?.id}
          project={page.project}
          conversation={page.conversation}
        />
      )
    case "local_ai":
      return (
        <Suspense fallback={<Load pending={true} error={undefined} />}>
          <LocalAI />
        </Suspense>
      )
    case "backups":
      return <Backups />
    case "privacy":
      return <Privacy />
    case "settings":
      return <Settings />
  }
}

export function Workspace({ session, prefs, change, lock }: Props) {
  const { id, incognito } = session
  const t = translator(prefs.language)
  const [computing, configure] = useState<Computing>("lightweight")
  const [page, setPage] = useState<Page>({ view: "overview" })
  const [revision, setRevision] = useState(0)
  const [collapsed, setCollapsed] = useState(false)
  const [modal, show] = useState<Modal | null>(null)
  const [toast, setToast] = useState<{ message: string; error: boolean } | null>(null)
  const [clipboardMode, setClipboardMode] = useState<Profile>()
  const main = useRef<HTMLElement>(null)
  const projects = useRead(id, revision, "projects", undefined)
  const stats = useRead(id, revision, "stats", undefined)
  const mode = stats.data?.privacy
  const copyAllowed = !incognito && !!mode && mode !== "local_only" && clipboardMode === mode
  const allowCopy = useCallback(
    (enabled: boolean) =>
      setClipboardMode(enabled && !incognito && mode !== "local_only" ? mode : undefined),
    [incognito, mode],
  )
  useEffect(() => {
    if (mode && clipboardMode && mode !== clipboardMode) setClipboardMode(undefined)
  }, [mode, clipboardMode])
  const refresh = useCallback(() => setRevision((r) => r + 1), [])
  // The browser service writes to the same vault while this window is in the background.
  useEffect(() => {
    if (
      incognito ||
      modal ||
      !["overview", "projects", "conversations", "memories", "thread"].includes(page.view)
    )
      return
    window.addEventListener("focus", refresh)
    return () => window.removeEventListener("focus", refresh)
  }, [incognito, modal, page.view, refresh])

  const notify = useCallback((message: string, error = false) => setToast({ message, error }), [])
  const go = useCallback((next: Page) => {
    show(null)
    setToast(null)
    setPage(next)
  }, [])

  useEffect(() => {
    if (!main.current) return
    main.current.scrollTop = 0
    if (page.view === "search") {
      main.current.querySelector<HTMLInputElement>("#library-search")?.focus()
    } else {
      main.current.focus()
    }
  }, [page])

  useEffect(() => {
    if (!toast) return
    const timer = window.setTimeout(() => setToast(null), toast.error ? 9000 : 4500)
    return () => window.clearTimeout(timer)
  }, [toast])

  // Switch listeners synchronously when a modal closes. The next keystroke
  // should operate on the newly visible workspace, even before paint.
  useLayoutEffect(() => {
    function shortcuts(event: KeyboardEvent) {
      if (event.isComposing || event.altKey) return
      const modifier = event.ctrlKey || event.metaKey
      const key = event.key.toLowerCase()
      if (modifier && key === "l") {
        event.preventDefault()
        lock()
        return
      }
      if (modal) return
      if (modifier) {
        if (key === prefs.search_key) show({ kind: "palette" })
        else if (key === "n") show({ kind: "project" })
        else if (key === "i") show({ kind: "import" })
        else if (key === ",") go({ view: "settings" })
        else return
        event.preventDefault()
      } else if (
        key === "/" &&
        !(
          event.target instanceof HTMLInputElement ||
          event.target instanceof HTMLTextAreaElement ||
          event.target instanceof HTMLSelectElement
        )
      ) {
        event.preventDefault()
        go({ view: "search" })
        window.requestAnimationFrame(() =>
          document.querySelector<HTMLInputElement>("#library-search")?.focus(),
        )
      }
    }
    window.addEventListener("keydown", shortcuts)
    return () => window.removeEventListener("keydown", shortcuts)
  }, [prefs.search_key, modal, go, lock])

  const top: Route[] = [
    [{ view: "overview" }, House, t("Overview", "نظرة عامة")],
    [{ view: "search" }, Search, t("Search", "البحث")],
    [{ view: "conversations" }, MessagesSquare, t("Conversations", "المحادثات")],
    [{ view: "projects" }, FolderKanban, t("Projects", "المشاريع")],
    [{ view: "memories" }, Brain, t("Memories", "الذكريات")],
    [{ view: "files" }, Files, t("Files", "الملفات")],
    [{ view: "context" }, Layers3, t("Context builder", "إعداد السياق")],
  ]
  if (session.local_ai) top.push([{ view: "local_ai" }, Cpu, t("Local AI", "الذكاء المحلي")])
  const bottom: Route[] = [
    [{ view: "backups" }, Archive, t("Backups", "النسخ الاحتياطية")],
    [{ view: "privacy" }, ShieldCheck, t("Privacy", "الخصوصية")],
    [{ view: "settings" }, Settings2, t("Settings", "الإعدادات")],
  ]
  const selected =
    page.view === "thread" ? "conversations" : page.view === "memory" ? "memories" : page.view
  const selectedName = [...top, ...bottom].find(([p]) => p.view === selected)?.[2]
  const key = (navigator.platform.includes("Mac") ? "⌘" : "Ctrl ") + prefs.search_key.toUpperCase()

  function link([target, Icon, label]: Route) {
    const active = target.view === selected
    return (
      <button
        key={target.view}
        className="nav-item"
        title={label}
        aria-label={label}
        aria-current={active ? "page" : undefined}
        onClick={() => go(target)}
      >
        <Icon />
        <span>{label}</span>
      </button>
    )
  }
  return (
    <WorkspaceContext.Provider
      value={{
        session,
        page,
        projects: projects.data ?? [],
        stats: stats.data,
        revision,
        t,
        prefs,
        settings: change,
        go,
        show,
        refresh,
        lock,
        notify,
        computing,
        configure,
        copyAllowed,
        allowCopy,
      }}
    >
      <div className={collapsed ? "shell collapsed" : "shell"}>
        <aside className="rail">
          <div className="rail-head">
            <button
              className="brand"
              aria-label={t("Mnemos home", "صفحة Mnemos الرئيسية")}
              onClick={() => go({ view: "overview" })}
            >
              <img src={Mark} width="30" height="30" alt="" />
              <span>Mnemos</span>
            </button>
            <button
              className="icon-btn collapse-button"
              aria-label={t("Collapse sidebar", "طي الشريط الجانبي")}
              onClick={() => setCollapsed(true)}
            >
              <PanelLeft />
            </button>
            <button
              className="icon-btn expand-button"
              aria-label={t("Expand sidebar", "توسيع الشريط الجانبي")}
              onClick={() => setCollapsed(false)}
            >
              <ChevronsRight className="direction" />
            </button>
          </div>
          <button
            className="command"
            title={t("Quick actions", "إجراءات سريعة") + " " + key}
            onClick={() => show({ kind: "palette" })}
          >
            <Command />
            <span>{t("Quick actions", "إجراءات سريعة")}</span> <kbd dir="ltr">{key}</kbd>
          </button>
          <nav className="primary-nav" aria-label={t("Workspace", "مساحة العمل")}>
            {top.map(link)}
          </nav>
          <div className="rail-projects">
            <div className="flex items-center justify-between">
              <h2 className="eyebrow">{t("Recent projects", "مشاريع حديثة")}</h2>
              <button
                className="icon-btn small"
                aria-label={t("Add project", "إضافة مشروع")}
                onClick={() => show({ kind: "project" })}
              >
                <Plus />
              </button>
            </div>
            {(projects.data ?? []).slice(0, 5).map((p) => (
              <button key={p.id} onClick={() => go({ view: "projects", project: p.id })}>
                <ProjectLabel id={p.id} />
              </button>
            ))}
          </div>
          <nav className="secondary-nav" aria-label={t("Vault controls", "التحكم بالخزنة")}>
            {bottom.map(link)}
          </nav>
        </aside>
        <section className="workspace">
          <header className="topbar">
            <div className="vault-title">
              {incognito ? <EyeOff /> : <LockKeyhole />}
              <bdi className="truncate">
                {incognito
                  ? t("Incognito", "تصفّح خفي")
                  : session.name || t("Personal vault", "الخزنة الشخصية")}
              </bdi>
              <span className="crumb">/</span>
              <span>{selectedName}</span>
            </div>
            <div className="flex items-center gap-3">
              <button className="status-pill" onClick={() => go({ view: "privacy" })}>
                <span className="status-dot" />
                {incognito
                  ? t("Temporary", "مؤقت")
                  : mode
                    ? profileName(mode, t)
                    : t("Checking…", "جارٍ التحقّق…")}
              </button>
              <button className="btn compact" onClick={lock} title="Ctrl L">
                <LockKeyhole />
                {incognito ? t("End session", "إنهاء الجلسة") : t("Lock", "قفل")}
              </button>
            </div>
          </header>
          <main tabIndex={-1} ref={main} className="main">
            <div className="content">
              {incognito && (
                <p className="hint temporary">
                  <EyeOff />
                  {t(
                    "Temporary session. Contents disappear on lock or close.",
                    "جلسة مؤقتة. يختفي المحتوى عند القفل أو الإغلاق.",
                  )}
                </p>
              )}
              <Load pending={false} error={projects.error || stats.error} />
              <Content page={page} />
            </div>
          </main>
        </section>
      </div>
      {modal && <Dialogs modal={modal} />}
      {toast && (
        <div
          className={toast.error ? "toast negative" : "toast"}
          role={toast.error ? "alert" : "status"}
        >
          {toast.error ? <CircleAlert /> : <CheckCircle2 />}
          <span>{toast.message}</span>
          <button
            className="icon-btn small"
            aria-label={t("Dismiss", "تجاهل")}
            onClick={() => setToast(null)}
          >
            <X />
          </button>
        </div>
      )}
    </WorkspaceContext.Provider>
  )
}
