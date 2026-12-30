import { useEffect, useId, useRef, type ReactNode } from "react"
import {
  ChevronLeft,
  ChevronRight,
  Folder,
  LoaderCircle,
  ShieldAlert,
  X,
  type LucideIcon,
} from "lucide-react"
import { projectTone } from "./format"
import { explain } from "./ipc"
import { useWorkspace } from "./state"

export function Title({
  title,
  subtitle,
  children,
}: {
  title: ReactNode
  subtitle?: ReactNode
  children?: ReactNode
}) {
  return (
    <div className="page-heading">
      <div className="min-w-0">
        <h1>{title}</h1>
        {subtitle && <p className="muted">{subtitle}</p>}
      </div>
      {children && <div className="actions">{children}</div>}
    </div>
  )
}

export function Empty({
  icon: Icon,
  title,
  detail,
  children,
}: {
  icon: LucideIcon
  title: string
  detail?: string
  children?: ReactNode
}) {
  return (
    <div className="empty">
      <div className="tile violet">
        <Icon />
      </div>
      <h2>{title}</h2>
      {detail && <p className="muted">{detail}</p>}
      {children && <div className="actions">{children}</div>}
    </div>
  )
}

export function Load({ pending, error }: { pending: boolean; error?: unknown }) {
  const { t, refresh } = useWorkspace()
  if (error)
    return (
      <div className="error flex flex-wrap items-center justify-between" role="alert">
        {explain(error, t)}
        <button type="button" className="btn" onClick={refresh}>
          {t("Retry", "إعادة المحاولة")}
        </button>
      </div>
    )
  return pending ? (
    <div className="loading" role="status">
      <LoaderCircle className="spin" />
      {t("Loading…", "جارٍ التحميل…")}
    </div>
  ) : null
}

export function ProjectLabel({ id }: { id: number }) {
  const { projects, t } = useWorkspace()
  const name = projects.find((p) => p.id === id)?.name ?? t("Project", "مشروع")
  return (
    <span className="project-label" title={name}>
      <Folder className={projectTone(id)} />
      <bdi className="truncate">{name}</bdi>
    </span>
  )
}

export function ProjectSelect({
  project,
  change,
  all = false,
  required = false,
}: {
  project?: number
  change: (id?: number) => void
  all?: boolean
  required?: boolean
}) {
  const { projects, t } = useWorkspace()
  return (
    <select
      required={required}
      value={project ?? ""}
      aria-label={t("Project", "المشروع")}
      onChange={(event) => change(+event.target.value || undefined)}
    >
      {all && <option value="">{t("All projects", "كل المشاريع")}</option>}
      {!all && !project && (
        <option disabled value="">
          {t("Select a project", "اختر مشروعًا")}
        </option>
      )}
      {projects.map((p) => (
        <option key={p.id} value={p.id} dir="auto">
          {p.name}
        </option>
      ))}
    </select>
  )
}

export function Sensitive() {
  const { t } = useWorkspace()
  const label = t("Sensitive · excluded from context", "حسّاس · مستبعد من السياق")
  return (
    <span title={label} className="sensitive">
      <ShieldAlert aria-label={label} />
    </span>
  )
}

export function Pager({
  offset,
  count,
  next,
  previous,
  set,
}: {
  offset: number
  count: number
  next: boolean
  previous: number
  set: (offset: number) => void
}) {
  const { t } = useWorkspace()
  if (!next && !offset) return null
  return (
    <nav className="pager" aria-label={t("Pagination", "التنقل بين الصفحات")}>
      <span className="muted">
        {count > 0 ? (
          <bdi>
            {offset + 1}–{offset + count}
          </bdi>
        ) : (
          t("End of list", "نهاية القائمة")
        )}
      </span>
      <button
        className="btn"
        type="button"
        disabled={offset === 0}
        onClick={() => set(Math.max(0, offset - previous))}
      >
        <ChevronLeft className="direction" />
        {t("Previous", "السابق")}
      </button>
      <button className="btn" type="button" disabled={!next} onClick={() => set(offset + count)}>
        {t("Next", "التالي")}
        <ChevronRight className="direction" />
      </button>
    </nav>
  )
}

export function Dialog({
  title,
  children,
  busy = false,
  wide = false,
}: {
  title: string
  children: ReactNode
  busy?: boolean
  wide?: boolean
}) {
  const { t, show } = useWorkspace()
  const element = useRef<HTMLDialogElement>(null)
  const label = useId()
  useEffect(() => {
    const dialog = element.current!
    dialog.showModal()
    dialog.querySelector<HTMLElement>("[data-focus]")?.focus()
    return () => dialog.close()
  }, [])
  return (
    <dialog
      ref={element}
      className={wide ? "wide" : ""}
      aria-labelledby={label}
      onCancel={(e) => {
        e.preventDefault()
        if (!busy) show(null)
      }}
    >
      <div className="dialog-head">
        <h2 id={label}>{title}</h2>
        <button
          className="icon-btn"
          disabled={busy}
          aria-label={t("Close", "إغلاق")}
          type="button"
          onClick={() => show(null)}
        >
          <X />
        </button>
      </div>
      {children}
    </dialog>
  )
}

export function FormActions({
  busy,
  label,
  danger = false,
  disabled = false,
}: {
  busy: boolean
  label: string
  danger?: boolean
  disabled?: boolean
}) {
  const { t, show } = useWorkspace()
  return (
    <footer className="dialog-actions">
      <button className="btn" type="button" disabled={busy} onClick={() => show(null)}>
        {t("Cancel", "إلغاء")}
      </button>
      <button
        className={danger ? "btn danger" : "btn primary"}
        disabled={busy || disabled}
        type="submit"
      >
        {busy && <LoaderCircle className="spin" />}
        {label}
      </button>
    </footer>
  )
}
