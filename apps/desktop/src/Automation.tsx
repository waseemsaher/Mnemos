import { useEffect, useState } from "react"
import { Radio } from "lucide-react"
import { operate, explain } from "./ipc"
import type { AutomationReport } from "./model"
import { useWorkspace } from "./state"
import { date } from "./format"

export function Automation() {
  const { session, prefs, t, notify } = useWorkspace()
  const [report, setReport] = useState<AutomationReport>()
  const [busy, setBusy] = useState(false)
  const refresh = () =>
    operate(session.id, "automation_status", {})
      .then(setReport)
      .catch((reason) => notify(explain(reason, t), true))
  useEffect(() => {
    const onFocus = () => void refresh()
    onFocus()
    if (session.incognito) return
    window.addEventListener("focus", onFocus)
    return () => window.removeEventListener("focus", onFocus)
  }, [session.id, session.incognito, prefs.language])
  async function pause(id: number) {
    setBusy(true)
    try {
      await operate(session.id, "pause_automation", { id })
      await refresh()
    } catch (reason) {
      notify(explain(reason, t), true)
    } finally {
      setBusy(false)
    }
  }
  return (
    <section className="panel options-panel">
      <h2>
        <Radio />
        {t("Automatic memory", "الذاكرة التلقائية")}
      </h2>
      <p className="muted">
        {t(
          "Connect websites and accounts through Automatic memory in the browser extension. Capture and sharing have separate consent. The optional background service starts locked.",
          "اربط المواقع والحسابات من الذاكرة التلقائية في إضافة المتصفح. للحفظ والمشاركة موافقتان منفصلتان. تبدأ الخدمة الخلفية الاختيارية مقفلة.",
        )}
      </p>
      <button type="button" onClick={() => void refresh()} disabled={busy}>
        {t("Refresh status", "تحديث الحالة")}
      </button>
      {report?.grants.length === 0 && (
        <p>{t("No accounts configured in this vault.", "لا توجد حسابات مهيأة في هذه الخزنة.")}</p>
      )}
      {report?.grants.map((grant) => (
        <div className="option-row" key={grant.id}>
          <div className="min-w-0 grow">
            <h3 dir="ltr">
              {grant.origin} · {grant.account.slice(0, 8)}
            </h3>
            <p className="muted">
              {t("Project", "المشروع")} #{grant.project} ·{" "}
              {grant.enabled ? grant.mode : t("Paused", "متوقف")}
            </p>
            <p>
              {grant.conversations}{" "}
              {t(grant.conversations === 1 ? "conversation" : "conversations", "محادثات")} ·{" "}
              {grant.memories}{" "}
              {t(
                grant.memories === 1 ? "extracted memory" : "extracted memories",
                "ذكريات مستخلصة",
              )}
            </p>
            {grant.updated && <p className="muted">{date(grant.updated, prefs.language)}</p>}
          </div>
          {grant.enabled && (
            <button type="button" disabled={busy} onClick={() => void pause(grant.id)}>
              {t("Pause account", "إيقاف الحساب")}
            </button>
          )}
        </div>
      ))}
      <p className="muted">
        {t(
          "Edit or delete extracted statements in Memory. A stated claim is not a confirmed fact. Browser account detection and provider layouts remain experimental.",
          "عدّل الإفادات المستخلصة أو احذفها من الذاكرة. الإفادة ليست حقيقة مؤكدة. تحديد الحساب وتخطيطات المواقع ما زالا تجريبيين.",
        )}
      </p>
    </section>
  )
}
