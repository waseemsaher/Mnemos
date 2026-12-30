import { useRef, useState, type FormEvent } from "react"
import {
  ArrowRight,
  ArchiveRestore,
  EyeOff,
  FolderOpen,
  Languages,
  LockKeyhole,
  Moon,
  Plus,
  ShieldCheck,
  Sun,
  X,
} from "lucide-react"
import Mark from "./Mark.svg"
import { choose, explain, unlock } from "./ipc"
import type { Choice, Pending, Preferences, Session } from "./model"
import { translator } from "./state"

type Props = {
  exists: boolean
  expired: boolean
  prefs: Preferences
  change: (p: Preferences) => void
  opened: (s: Session) => void
}

export function LockScreen({ exists, expired, prefs, change, opened }: Props) {
  const [selection, setSelection] = useState<(Pending & { kind: Choice }) | null>(null)
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState<unknown>(null)
  const input = useRef<HTMLInputElement>(null)
  const confirm = useRef<HTMLInputElement>(null)
  const t = translator(prefs.language)
  const kind = selection?.kind ?? (exists ? "open_default" : "new_default")
  const creating = kind === "new" || kind === "new_default"
  const restoring = kind === "restore"
  const isDark =
    prefs.theme === "dark" ||
    (prefs.theme === "system" && matchMedia("(prefers-color-scheme: dark)").matches)

  function clear() {
    if (input.current) input.current.value = ""
    if (confirm.current) confirm.current.value = ""
  }

  async function select(kind: Choice) {
    setBusy(true)
    setFailure(null)
    clear()
    try {
      const pending = await choose(kind)
      if (!pending) return
      if (kind === "incognito") {
        opened(await unlock(pending.id, "", prefs.minutes))
      } else {
        setSelection({ ...pending, kind })
      }
    } catch (reason) {
      setFailure(reason)
    } finally {
      setBusy(false)
      window.requestAnimationFrame(() => input.current?.focus())
    }
  }

  async function submit(event: FormEvent) {
    event.preventDefault()
    if (busy) return
    const phrase = input.current?.value ?? ""
    const bytes = new TextEncoder().encode(phrase).length
    if (bytes < 12 || bytes > 1024) return setFailure("length")
    if (creating && confirm.current?.value !== phrase) return setFailure("mismatch")
    clear()
    setBusy(true)
    setFailure(null)
    try {
      const chosen = selection ?? (await choose(kind))
      if (chosen) opened(await unlock(chosen.id, phrase, prefs.minutes))
    } catch (reason) {
      setFailure(reason)
      window.requestAnimationFrame(() => input.current?.focus())
    } finally {
      setBusy(false)
    }
  }

  return (
    <main className="welcome">
      <header className="welcome-bar">
        <div className="brand">
          <img alt="" src={Mark} width="30" height="30" />
          Mnemos
        </div>
        <div className="flex items-center gap-2">
          <button
            className="btn quiet"
            onClick={() => change({ ...prefs, language: prefs.language === "ar" ? "en" : "ar" })}
          >
            <Languages /> {prefs.language === "ar" ? "English" : "العربية"}
          </button>
          <button
            className="icon-btn"
            aria-label={t("Switch theme", "تبديل المظهر")}
            onClick={() => change({ ...prefs, theme: isDark ? "light" : "dark" })}
          >
            {isDark ? <Sun /> : <Moon />}
          </button>
        </div>
      </header>
      <div className="welcome-center">
        <section className="unlock-card">
          <div className="flex items-center justify-between">
            <div className="seal">
              <LockKeyhole />
            </div>
            <div className="status-pill">
              <span className="status-dot" />
              {t("On this device", "على هذا الجهاز")}
            </div>
          </div>
          <h1>
            {creating
              ? t("Create your vault", "أنشئ خزنتك")
              : restoring
                ? t("Restore a backup", "استعادة نسخة احتياطية")
                : t("Unlock your vault", "افتح خزنتك")}
          </h1>
          <p className="muted">
            {selection ? (
              <span className="flex items-center gap-2">
                <bdi className="truncate">{selection.name}</bdi>
                <button
                  className="icon-btn small"
                  aria-label={t("Use default vault", "استخدم الخزنة الافتراضية")}
                  disabled={busy}
                  onClick={() => {
                    clear()
                    setSelection(null)
                    setFailure(null)
                  }}
                >
                  <X />
                </button>
              </span>
            ) : creating ? (
              t(
                "Keep conversations, files and decisions together in one encrypted workspace.",
                "احتفظ بالمحادثات والملفات والقرارات في مساحة عمل مشفّرة واحدة.",
              )
            ) : (
              t(
                "Enter your passphrase to open your local library.",
                "أدخل عبارة المرور لفتح مكتبتك المحلية.",
              )
            )}
          </p>
          {restoring && (
            <p className="hint">
              {t(
                "Use the original vault passphrase. Your backup stays unchanged.",
                "استخدم عبارة مرور الخزنة الأصلية. تظل النسخة الاحتياطية دون تغيير.",
              )}
            </p>
          )}
          {expired && (
            <p role="status" className="hint">
              {t("Your session ended after inactivity.", "انتهت الجلسة بسبب عدم النشاط.")}
            </p>
          )}
          <form onSubmit={submit}>
            <fieldset disabled={busy} className="grid gap-3">
              <label className="field">
                {t("Passphrase", "عبارة المرور")}
                <input
                  ref={input}
                  type="password"
                  required
                  autoComplete="off"
                  dir="auto"
                  autoFocus
                  maxLength={1024}
                  placeholder={creating ? t("At least 12 bytes", "12 بايت على الأقل") : undefined}
                />
              </label>
              {creating && (
                <>
                  <label className="field">
                    {t("Confirm passphrase", "تأكيد عبارة المرور")}
                    <input
                      ref={confirm}
                      type="password"
                      required
                      autoComplete="off"
                      dir="auto"
                      maxLength={1024}
                    />
                  </label>
                  <p className="hint">
                    {t(
                      "Save this passphrase somewhere safe. Mnemos cannot recover it.",
                      "احفظ عبارة المرور بمكان آمن. لا يمكن للتطبيق استرجاعها.",
                    )}
                  </p>
                </>
              )}
              {failure !== null && (
                <p role="alert" className="error">
                  {explain(failure, t)}
                </p>
              )}
              <button type="submit" className="btn primary large">
                {busy
                  ? t("Please wait…", "انتظر…")
                  : creating
                    ? t("Create vault", "إنشاء الخزنة")
                    : restoring
                      ? t("Restore and unlock", "استعادة وفتح")
                      : t("Unlock vault", "فتح الخزنة")}
                <ArrowRight className="direction" />
              </button>
            </fieldset>
          </form>
          <fieldset disabled={busy} className="other-vaults">
            <button className="btn quiet" onClick={() => void select("open")}>
              <FolderOpen />
              {t("Open vault", "فتح خزنة")}
            </button>
            <button className="btn quiet" onClick={() => void select("new")}>
              <Plus />
              {t("New vault", "خزنة جديدة")}
            </button>
            <button className="btn quiet" onClick={() => void select("restore")}>
              <ArchiveRestore />
              {t("Restore", "استعادة")}
            </button>
          </fieldset>
        </section>
        <button className="btn quiet" disabled={busy} onClick={() => void select("incognito")}>
          <EyeOff />
          {t("Start an incognito session", "بدء جلسة خفية")}
        </button>
      </div>
      <footer>
        <ShieldCheck />
        {t(
          "No account, cloud or AI model required",
          "لا حاجة إلى حساب أو سحابة أو نموذج ذكاء اصطناعي",
        )}
      </footer>
    </main>
  )
}
