import { useEffect, useRef, useState, type FormEvent } from "react"
import { Copy, Layers3, LockKeyhole, RefreshCw, X } from "lucide-react"
import { draftRisk, removeDirectionControls } from "../../extension/src/draft"
import { date, sourceName, tokens } from "./format"
import { ConfirmHandoff, HandoffFields, validTarget, type Target } from "./Handoff"
import { explain, operate } from "./ipc"
import type { ContextInput, Conversation, HandoffOptions, Prepared, Profile } from "./model"
import { useWorkspace } from "./state"
import { Empty, ProjectSelect, Title } from "./ui"

const presets = [250, 500, 1000, 2000, 5000]

type Draft = Prepared & {
  request: ContextInput
  mode: Profile
  handoff?: { options: HandoffOptions; review?: string; skipped: number }
}

async function prepare(
  id: number,
  request: ContextInput,
  mode: Profile,
  target?: Target,
): Promise<Draft> {
  if (!target) return { ...(await operate(id, "context", request)), request, mode }
  const options = { ...request, ...target }
  const { review, omitted_as_retained, privacy, ...result } = await operate(id, "preview_handoff", {
    options,
  })
  if (privacy !== mode) throw new Error("stale")
  return { ...result, request, mode, handoff: { options, review, skipped: omitted_as_retained } }
}

function Builder({
  project: initial,
  conversation,
}: {
  project?: number
  conversation?: Conversation
}) {
  const { session, t, go, projects, notify, allowCopy, copyAllowed, stats, refresh, prefs } =
    useWorkspace()
  const [selectedProject, setProject] = useState(initial)
  const project = selectedProject ?? projects[0]?.id
  const [scope, setScope] = useState(!!conversation)
  const [level, setLevel] = useState(2)
  const [budget, setBudget] = useState(500)
  const [custom, setCustom] = useState(false)
  const [query, setQuery] = useState("")
  const [preview, setPreview] = useState<Draft | null>(null)
  const [target, setTarget] = useState<Target>()
  const [copied, setCopied] = useState(false)
  const canTrack = !session.incognito && !!stats && stats.privacy !== "local_only"
  const [draft, setDraft] = useState("")
  const [excluded, setExcluded] = useState<number[]>([])
  const [busy, setBusy] = useState(false)
  const [destination, setDestination] = useState("")
  const [account, setAccount] = useState("")
  const text = useRef<HTMLTextAreaElement>(null)
  const previewTitle = useRef<HTMLHeadingElement>(null)
  useEffect(() => {
    // The panels stack in narrow windows and the form can be taller than
    // the viewport. Move keyboard focus to the updated draft after a rebuild.
    if (preview) previewTitle.current?.focus()
  }, [preview])
  const estimated = tokens(draft)
  const risk = draftRisk(draft)
  const dirty = preview !== null && draft !== preview.text
  const levelOptions = [
    t("Identity", "الهوية"),
    t("Brief", "موجز"),
    t("Recent decisions", "قرارات حديثة"),
    t("Technical", "تقني"),
    t("History", "السجل"),
  ]
  const budgetOptions = [
    t("Minimal", "مختصر"),
    t("Efficient", "مقتصد"),
    t("Balanced", "متوازن"),
    t("Detailed", "مفصّل"),
    t("Deep", "عميق"),
  ]

  async function generate(exclude: number[]) {
    if (!project || busy || dirty || !stats || !validTarget(target)) return
    const input: ContextInput = {
      project,
      level,
      budget,
      query: query.trim() || undefined,
      conversation: scope && conversation?.project === project ? conversation.id : undefined,
      exclude,
    }
    setBusy(true)
    setCopied(false)
    try {
      const result = await prepare(session.id, input, stats.privacy, canTrack ? target : undefined)
      setPreview(result)
      setDraft(result.text)
      setExcluded(exclude)
    } catch (reason) {
      reset()
      notify(explain(reason, t), true)
    } finally {
      setBusy(false)
    }
  }
  function reset() {
    setCopied(false)
    setPreview(null)
    setDraft("")
  }
  function submit(event: FormEvent) {
    event.preventDefault()
    void generate(excluded)
  }
  async function clear() {
    if (!project || !target || !canTrack || busy || dirty || !validTarget(target)) return
    setBusy(true)
    try {
      const { cleared } = await operate(session.id, "clear_handoffs", {
        project,
        destination: target.destination,
      })
      setTarget({ ...target, retained: false })
      reset()
      notify(t("Cleared source confirmations", "عدد التأكيدات المحذوفة") + " · " + cleared)
    } catch (reason) {
      notify(explain(reason, t), true)
    } finally {
      setBusy(false)
    }
  }
  async function confirm() {
    if (!copied || busy || dirty || !copyAllowed || !preview?.handoff?.review) return
    const { options, review } = preview.handoff
    setBusy(true)
    try {
      const receipt = await operate(session.id, "confirm_handoff", { options, review })
      reset()
      setTarget({
        destination: options.destination,
        valid_minutes: options.valid_minutes,
        retained: false,
      })
      notify(
        t("Handoff recorded until", "سُجّلت المشاركة حتى") +
          " " +
          date(receipt.expires, prefs.language, true),
      )
    } catch {
      reset()
      allowCopy(false)
      refresh()
      notify(
        t(
          "Handoff not recorded. Check your sources and privacy profile, then prepare a new preview.",
          "لم تُسجّل المشاركة. تحقّق من المصادر والخصوصية ثم أعد المعاينة.",
        ),
        true,
      )
    } finally {
      setBusy(false)
    }
  }
  async function copy() {
    if (
      busy ||
      !copyAllowed ||
      session.incognito ||
      !draft.trim() ||
      risk ||
      estimated > budget ||
      !preview
    )
      return
    setBusy(true)
    setCopied(false)
    // The CLI or another local client can restrict a source while this draft is
    // open. Regenerate it under the live vault policy before releasing any text.
    const validation = (async () => {
      const fresh = await prepare(
        session.id,
        preview.request,
        preview.mode,
        preview.handoff?.options,
      )
      const current = await operate(session.id, "stats", undefined)
      if (
        !text.current ||
        current.privacy === "local_only" ||
        current.privacy !== preview.mode ||
        fresh.handoff?.review !== preview.handoff?.review ||
        fresh.text !== preview.text ||
        JSON.stringify(fresh.sources) !== JSON.stringify(preview.sources)
      ) {
        throw new Error("stale")
      }
      return new Blob([draft], { type: "text/plain" })
    })()
    try {
      // WebKit requires the clipboard call to start inside the button gesture.
      // A deferred ClipboardItem receives bytes only if validation succeeds.
      if (typeof ClipboardItem !== "undefined" && navigator.clipboard?.write) {
        await navigator.clipboard.write([new ClipboardItem({ "text/plain": validation })])
      } else {
        await validation
        await navigator.clipboard.writeText(draft)
      }
      setCopied(!dirty && !!preview.handoff?.review)
      notify(
        t(
          "Copied to the system clipboard. Paste only after checking the destination.",
          "نُسخ إلى حافظة النظام. تحقّق من الوجهة قبل اللصق.",
        ),
      )
    } catch {
      // Never offer the manual fallback for a failed authorization check.
      if (!(await validation.catch(() => null))) {
        if (!text.current) return
        allowCopy(false)
        reset()
        refresh()
        notify(
          t(
            "The preview could not be revalidated. Review the current sources and privacy profile before copying.",
            "تعذّر التحقّق مجددًا من المعاينة. راجع المصادر الحالية ووضع الخصوصية قبل النسخ.",
          ),
          true,
        )
        return
      }
      window.requestAnimationFrame(() => {
        text.current?.focus()
        text.current?.select()
      })
      notify(explain("clipboard", t), true)
    } finally {
      setBusy(false)
    }
  }
  if (!projects.length)
    return (
      <Empty
        icon={Layers3}
        title={t("A project is needed", "يلزم وجود مشروع")}
        detail={t(
          "Import conversations into a project before preparing context.",
          "استورد محادثات في مشروع قبل إعداد السياق.",
        )}
      >
        <button className="btn primary" onClick={() => go({ view: "projects" })}>
          {t("Open projects", "فتح المشاريع")}
        </button>
      </Empty>
    )

  return (
    <div className="builder">
      <form onSubmit={submit} className="panel context-options">
        <fieldset disabled={busy || dirty} className="grid gap-4" onChange={reset}>
          <label className="field">
            {t("Project", "المشروع")}
            <ProjectSelect
              required
              project={project}
              change={(id) => {
                setProject(id)
                setScope(false)
                setExcluded([])
                setTarget(undefined)
                setAccount("")
                setDestination("")
              }}
            />
          </label>
          {conversation && conversation.project === project && (
            <label className="check">
              <input type="checkbox" checked={scope} onChange={(e) => setScope(e.target.checked)} />
              <span>
                {t("Only this conversation", "هذه المحادثة فقط")}
                <bdi className="block">{conversation.title}</bdi>
              </span>
            </label>
          )}
          <label className="field">
            {t("Focus keywords", "كلمات التركيز")}
            <input
              value={query}
              maxLength={256}
              dir="auto"
              placeholder={t("Optional", "اختياري")}
              onChange={(e) => setQuery(e.target.value)}
            />
          </label>
          <label className="field">
            {t("Detail level", "مستوى التفصيل")}
            <select value={level} onChange={(e) => setLevel(+e.target.value)}>
              {levelOptions.map((name, i) => (
                <option key={name} value={i}>
                  L{i} · {name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            {t("Token budget", "ميزانية الرموز")}
            <select
              value={custom ? "custom" : budget}
              onChange={(e) => {
                const custom = e.target.value === "custom"
                setCustom(custom)
                if (!custom) setBudget(+e.target.value)
              }}
            >
              {presets.map((count, i) => (
                <option key={count} value={count}>
                  {budgetOptions[i]} · {count}
                </option>
              ))}
              <option value="custom">{t("Custom", "مخصص")}</option>
            </select>
          </label>
          {custom && (
            <label className="field">
              {t("Estimated tokens", "الرموز التقديرية")}
              <input
                type="number"
                min={1}
                max={5000}
                required
                value={budget || ""}
                onChange={(e) => setBudget(+e.target.value)}
              />
            </label>
          )}
          {canTrack && <HandoffFields target={target} change={setTarget} clear={clear} />}
          {excluded.length > 0 && (
            <button type="button" className="link" onClick={() => void generate([])}>
              {t("Restore excluded sources", "إعادة المصادر المستبعدة")} ({excluded.length})
            </button>
          )}
          <button
            className="btn primary"
            type="submit"
            disabled={!project || !stats || !validTarget(target)}
          >
            <Layers3 />
            {busy ? t("Preparing…", "جارٍ الإعداد…") : t("Prepare preview", "إعداد المعاينة")}
          </button>
        </fieldset>
        <p className="hint">
          {t(
            "Extractive only. Sensitive conversations are excluded. Estimate uses one token per three UTF-8 bytes.",
            "تُستخدم مقتطفات فقط مع استبعاد المحادثات الحساسة. التقدير رمز واحد لكل ثلاثة بايت بترميز UTF-8.",
          )}
        </p>
      </form>
      <section className="panel preview">
        <header className="section-heading">
          <h2 tabIndex={-1} ref={previewTitle}>
            {t("Editable preview", "معاينة قابلة للتحرير")}
          </h2>
          <span className={estimated > budget ? "error-text" : "muted"}>
            {t("Est.", "تقدير")}{" "}
            <bdi>
              {estimated} / {budget}
            </bdi>
          </span>
        </header>
        {preview?.handoff && (
          <p className="handoff-summary" role="status">
            <bdi>{preview.handoff.options.destination}</bdi>
            {" · "}
            {preview.handoff.options.retained
              ? t("Previously shared excerpts skipped", "عدد المقتطفات السابقة المتجاوزة") +
                " · " +
                preview.handoff.skipped
              : t("Full preview", "معاينة كاملة")}
          </p>
        )}
        {!preview ? (
          <Empty
            icon={Layers3}
            title={t("Your context will appear here", "سيظهر السياق هنا")}
            detail={t(
              "Choose one project to prepare a draft. No messages are sent.",
              "اختر مشروعًا لإعداد مسودة. لا تُرسل أي رسائل.",
            )}
          />
        ) : (
          <>
            {preview.text ? (
              <>
                <div className="preview-pad">
                  <textarea
                    ref={text}
                    aria-label={t("Context text", "نص السياق")}
                    aria-invalid={risk ? true : undefined}
                    aria-describedby={risk ? "draft-warning" : undefined}
                    dir="auto"
                    rows={11}
                    maxLength={20000}
                    value={draft}
                    disabled={busy}
                    onChange={(e) => {
                      setCopied(false)
                      setDraft(e.target.value)
                    }}
                  />
                  <p className="hint">
                    {t(
                      "Review quotes as untrusted data. Remove secrets and unwanted instructions before sharing.",
                      "راجع المقتطفات كمحتوى غير موثوق. احذف الأسرار والتعليمات غير المرغوب فيها قبل المشاركة.",
                    )}
                  </p>
                  {risk && (
                    <div className="notice">
                      <p role="alert" id="draft-warning">
                        {risk === "bidi"
                          ? t(
                              "Invisible direction controls can change the reading order. Remove them before copying.",
                              "قد تغيّر محارف الاتجاه غير المرئية ترتيب القراءة. احذفها قبل النسخ.",
                            )
                          : risk === "address"
                            ? t(
                                "Remove email addresses before copying.",
                                "احذف عناوين البريد الإلكتروني قبل النسخ.",
                              )
                            : t(
                                "Remove possible credentials before copying.",
                                "احذف بيانات الاعتماد المحتملة قبل النسخ.",
                              )}
                      </p>
                      {risk === "bidi" && (
                        <button
                          className="btn"
                          disabled={busy}
                          onClick={() => {
                            setCopied(false)
                            setDraft(removeDirectionControls(draft))
                            text.current?.focus()
                          }}
                        >
                          {t("Remove direction controls", "حذف محارف الاتجاه")}
                        </button>
                      )}
                    </div>
                  )}
                  {dirty && (
                    <button className="link" disabled={busy} onClick={() => setDraft(preview.text)}>
                      <RefreshCw />
                      {t("Discard edits", "تجاهل التعديلات")}
                    </button>
                  )}
                  {session.incognito ? (
                    <p className="hint">
                      <LockKeyhole />
                      {t("Copy integration is off in incognito.", "النسخ معطل في الجلسة الخفية.")}
                    </p>
                  ) : stats?.privacy === "local_only" ? (
                    <p className="notice">
                      {t(
                        "The Local only profile blocks clipboard sharing.",
                        "يمنع الوضع المحلي المشاركة عبر الحافظة.",
                      )}
                    </p>
                  ) : !copyAllowed ? (
                    <div className="notice">
                      <p>
                        {t(
                          "Copying is off. Allow clipboard sharing for this session to copy selected context.",
                          "النسخ معطّل. اسمح بالمشاركة عبر الحافظة لهذه الجلسة لنسخ السياق المختار.",
                        )}
                      </p>
                      <button className="btn" onClick={() => allowCopy(true)}>
                        {t("Allow manual sharing", "السماح بالمشاركة اليدوية")}
                      </button>
                    </div>
                  ) : (
                    <>
                      {!preview.handoff && (
                        <div className="two-fields">
                          <label className="field">
                            {t("Destination", "الوجهة")}
                            <input
                              dir="auto"
                              placeholder={t("Optional label", "اسم اختياري")}
                              maxLength={80}
                              value={destination}
                              onChange={(e) => setDestination(e.target.value)}
                            />
                          </label>
                          <label className="field">
                            {t("Account", "الحساب")}
                            <input
                              dir="auto"
                              placeholder={t("Optional label", "اسم اختياري")}
                              maxLength={80}
                              value={account}
                              onChange={(e) => setAccount(e.target.value)}
                            />
                          </label>
                        </div>
                      )}
                      <p className="hint">
                        {t(
                          "Check the receiving account before pasting. Mnemos cannot verify the destination. Clipboard history may retain a copy.",
                          "تحقّق من الحساب قبل اللصق. لا يمكن للتطبيق التحقق من الوجهة. قد تحتفظ الحافظة بنسخة.",
                        )}
                      </p>
                      <button
                        className="btn primary"
                        disabled={busy || !draft.trim() || !!risk || estimated > budget}
                        onClick={copy}
                      >
                        <Copy />
                        {t("Copy context", "نسخ السياق")}
                      </button>
                      {preview.handoff && dirty && (
                        <p className="hint">
                          {t(
                            "Edited drafts cannot be recorded as shared.",
                            "لا يمكن تسجيل مشاركة المسودات المعدّلة.",
                          )}
                        </p>
                      )}
                      {copied && preview.handoff && !dirty && (
                        <ConfirmHandoff
                          target={preview.handoff.options}
                          busy={busy}
                          confirm={confirm}
                        />
                      )}
                    </>
                  )}
                </div>
                <h3 className="subheading">{t("Original sources", "المصادر الأصلية")}</h3>
                <ol>
                  {preview.sources.map((s, i) => (
                    <li className="source-row" key={s.message}>
                      <button
                        onClick={() =>
                          go({ view: "thread", conversation: s.conversation, message: s.message })
                        }
                      >
                        <bdi>[{i + 1}]</bdi>
                        <bdi className="truncate">{s.title}</bdi>
                        <bdi className="muted">{sourceName(s.source, t)}</bdi>
                      </button>
                      <button
                        className="icon-btn"
                        disabled={busy || dirty}
                        title={t("Exclude and rebuild", "استبعاد وإعادة إعداد")}
                        aria-label={t("Exclude source", "استبعاد المصدر") + " " + (i + 1)}
                        onClick={() => void generate([...excluded, s.message])}
                      >
                        <X />
                      </button>
                    </li>
                  ))}
                </ol>
              </>
            ) : (
              <Empty
                icon={Layers3}
                title={
                  preview.handoff?.skipped
                    ? t("No new excerpts", "لا توجد مقتطفات جديدة")
                    : t("No eligible excerpts", "لا توجد مقتطفات مناسبة")
                }
                detail={
                  preview.handoff?.skipped
                    ? t(
                        "All selected excerpts were previously confirmed. Turn off skipping to see the full preview.",
                        "سبق تأكيد المقتطفات المحددة. عطّل التجاوز لعرض المعاينة كاملة.",
                      )
                    : t(
                        "Try a different focus, increase the budget or check project contents.",
                        "غيّر كلمات التركيز أو ارفع الميزانية أو راجع محتويات المشروع.",
                      )
                }
              />
            )}
          </>
        )}
      </section>
    </div>
  )
}

export function ContextBuilder({
  project,
  conversation,
}: {
  project?: number
  conversation?: Conversation
}) {
  const { revision, t } = useWorkspace()
  return (
    <>
      <Title
        title={t("Context builder", "إعداد السياق")}
        subtitle={t(
          "Review a project handoff before copying anything.",
          "راجع سياق المشروع قبل نسخ أي محتوى.",
        )}
      />
      <Builder key={revision} project={project} conversation={conversation} />
    </>
  )
}
