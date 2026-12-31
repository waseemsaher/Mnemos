import { useState } from "react"
import { CheckCheck, History } from "lucide-react"
import type { HandoffOptions } from "./model"
import { useWorkspace } from "./state"

export type Target = Pick<HandoffOptions, "destination" | "retained" | "valid_minutes">
const alias = /^[a-zA-Z0-9_.-]{1,64}$/

export function HandoffFields({
  target,
  change,
  clear,
}: {
  target?: Target
  change: (next?: Target) => void
  clear: () => void
}) {
  const { t } = useWorkspace()
  const valid = !!target && alias.test(target.destination)
  return (
    <div className="handoff-fields">
      <label className="check">
        <input
          type="checkbox"
          checked={!!target}
          onChange={(event) =>
            change(
              event.target.checked
                ? { destination: "", retained: false, valid_minutes: 60 }
                : undefined,
            )
          }
        />
        {t("Continue an existing chat", "متابعة محادثة سابقة")}
      </label>
      {target && (
        <>
          <label className="field">
            {t("Chat alias", "الاسم المستعار للمحادثة")}
            <input
              required
              dir="ltr"
              autoComplete="off"
              maxLength={64}
              placeholder="atlas-04"
              aria-invalid={!!target.destination && !valid}
              aria-describedby="alias-help"
              value={target.destination}
              onChange={(event) =>
                change({ ...target, destination: event.target.value, retained: false })
              }
            />
          </label>
          <p id="alias-help" className={target.destination && !valid ? "error-text" : "hint"}>
            {t(
              "Choose a different alias for each chat and account. Use Latin letters, numbers, dots, hyphens or underscores. Avoid personal details.",
              "اختر اسمًا مختلفًا لكل محادثة وحساب. استخدم الحروف اللاتينية والأرقام والنقاط والشرطات والشرطات السفلية دون بيانات شخصية.",
            )}
          </p>
          <label className="field">
            {t("Keep confirmations for", "مدة الاحتفاظ بالتأكيدات")}
            <select
              value={target.valid_minutes}
              onChange={(event) => change({ ...target, valid_minutes: +event.target.value })}
            >
              <option value={15}>{t("15 minutes", "15 دقيقة")}</option>
              <option value={60}>{t("1 hour", "ساعة واحدة")}</option>
              <option value={360}>{t("6 hours", "6 ساعات")}</option>
              <option value={1440}>{t("24 hours", "24 ساعة")}</option>
            </select>
          </label>
          <label className="check">
            <input
              type="checkbox"
              disabled={!valid}
              checked={target.retained}
              onChange={(event) => change({ ...target, retained: event.target.checked })}
            />
            {t(
              "This chat still has the earlier excerpts. Skip those I confirmed.",
              "لا تزال المقتطفات السابقة في المحادثة. تجاوز ما أكدت مشاركته.",
            )}
          </label>
          <button type="button" className="link" disabled={!valid} onClick={clear}>
            <History />
            {t("Clear confirmations", "مسح التأكيدات")}
          </button>
        </>
      )}
    </div>
  )
}

export function ConfirmHandoff({
  target,
  busy,
  confirm,
}: {
  target: Target
  busy: boolean
  confirm: () => void
}) {
  const { t } = useWorkspace()
  const [pasted, setPasted] = useState(false)
  return (
    <div className="notice handoff-fields">
      <label className="check">
        <input
          type="checkbox"
          disabled={busy}
          checked={pasted}
          onChange={(event) => setPasted(event.target.checked)}
        />
        <span>
          {t("I pasted the unchanged text in", "لصقت النص دون تعديل في")}{" "}
          <bdi>{target.destination}</bdi>
        </span>
      </label>
      <p className="hint">
        {t(
          "Mnemos saves fingerprints in this vault so you can skip repeated excerpts. It cannot check what the other chat retains.",
          "يحفظ التطبيق بصمات في هذه الخزنة لتتمكن من تجاوز المقتطفات المتكررة. لا يمكنه التحقق مما تحتفظ به المحادثة الأخرى.",
        )}
      </p>
      <button type="button" className="btn" disabled={!pasted || busy} onClick={confirm}>
        <CheckCheck />
        {t("Record handoff", "تسجيل المشاركة")}
      </button>
    </div>
  )
}

export function validTarget(target?: Target) {
  return !target || alias.test(target.destination)
}
