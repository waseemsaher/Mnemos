import { useRef, useState, type FormEvent } from "react"
import { Copy, Layers3, LockKeyhole, RefreshCw, X } from "lucide-react"
import { sourceName, tokens } from "./format"
import { explain, operate } from "./ipc"
import type { Conversation, Prepared, Queries } from "./model"
import { useWorkspace } from "./state"
import { Empty, ProjectSelect, Title } from "./ui"

const presets = [250, 500, 1000, 2000, 5000]

type Request = Queries["context"][0]

function Builder({
  project: initial,
  conversation,
}: {
  project?: number
  conversation?: Conversation
}) {
  const { session, t, go, projects, notify, allowCopy, copyAllowed } = useWorkspace()
  const [project, setProject] = useState(initial ?? projects[0]?.id)
  const [scope, setScope] = useState(!!conversation)
  const [level, setLevel] = useState(2)
  const [budget, setBudget] = useState(500)
  const [custom, setCustom] = useState(false)
  const [query, setQuery] = useState("")
  const [preview, setPreview] = useState<Prepared | null>(null)
  const [draft, setDraft] = useState("")
  const [excluded, setExcluded] = useState<number[]>([])
  const [busy, setBusy] = useState(false)
  const [destination, setDestination] = useState("")
  const [account, setAccount] = useState("")
  const text = useRef<HTMLTextAreaElement>(null)
  const estimated = tokens(draft)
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
    if (!project || busy) return
    const input: Request = {
      project,
      level,
      budget,
      query: query.trim() || undefined,
      conversation: scope && conversation?.project === project ? conversation.id : undefined,
      exclude,
    }
    setBusy(true)
    try {
      const result = await operate(session.id, "context", input)
      setPreview(result)
      setDraft(result.text)
      setExcluded(exclude)
    } catch (reason) {
      notify(explain(reason, t), true)
    } finally {
      setBusy(false)
    }
  }
  function reset() {
    setPreview(null)
    setDraft("")
    setExcluded([])
  }
  function submit(event: FormEvent) {
    event.preventDefault()
    void generate([])
  }
  async function copy() {
    if (!copyAllowed || session.incognito || !draft.trim() || estimated > budget) return
    try {
      await navigator.clipboard.writeText(draft)
      notify(
        t(
          "Copied to the system clipboard. Paste only after checking the destination.",
          "نُسخ إلى حافظة النظام. تحقّق من الوجهة قبل اللصق.",
        ),
      )
    } catch {
      text.current?.focus()
      text.current?.select()
      notify(explain("clipboard", t), true)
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
        <fieldset disabled={busy} className="grid gap-4" onChange={reset}>
          <label className="field">
            {t("Project", "المشروع")}
            <ProjectSelect
              required
              project={project}
              change={(id) => {
                setProject(id)
                setScope(false)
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
          <button className="btn primary" type="submit" disabled={!project}>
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
          <h2>{t("Editable preview", "معاينة قابلة للتحرير")}</h2>
          <span className={estimated > budget ? "error-text" : "muted"}>
            {t("Est.", "تقدير")}{" "}
            <bdi>
              {estimated} / {budget}
            </bdi>
          </span>
        </header>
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
                    dir="auto"
                    rows={11}
                    maxLength={20000}
                    value={draft}
                    disabled={busy}
                    onChange={(e) => setDraft(e.target.value)}
                  />
                  <p className="hint">
                    {t(
                      "Review quotes as untrusted data. Remove secrets and unwanted instructions before sharing.",
                      "راجع المقتطفات كمحتوى غير موثوق. احذف الأسرار والتعليمات غير المرغوب فيها قبل المشاركة.",
                    )}
                  </p>
                  {dirty && (
                    <button className="link" onClick={() => setDraft(preview.text)}>
                      <RefreshCw />
                      {t("Discard edits", "تجاهل التعديلات")}
                    </button>
                  )}
                  {session.incognito ? (
                    <p className="hint">
                      <LockKeyhole />
                      {t("Copy integration is off in incognito.", "النسخ معطل في الجلسة الخفية.")}
                    </p>
                  ) : !copyAllowed ? (
                    <div className="notice">
                      <p>
                        {t(
                          "Local only. Allow clipboard sharing for this session to copy selected context.",
                          "محلي فقط. اسمح بالمشاركة عبر الحافظة لهذه الجلسة لنسخ السياق المختار.",
                        )}
                      </p>
                      <button className="btn" onClick={() => allowCopy(true)}>
                        {t("Allow manual sharing", "السماح بالمشاركة اليدوية")}
                      </button>
                    </div>
                  ) : (
                    <>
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
                      <p className="hint">
                        {t(
                          "These labels are reminders. Mnemos only copies the preview and cannot check the receiving account. Clipboard history may retain a copy.",
                          "الأسماء للتذكير فقط. ينسخ التطبيق المعاينة فقط ولا يمكنه التحقق من الحساب المستلِم. قد تحتفظ الحافظة بنسخة.",
                        )}
                      </p>
                      <button
                        className="btn primary"
                        disabled={busy || !draft.trim() || estimated > budget}
                        onClick={copy}
                      >
                        <Copy />
                        {t("Copy context", "نسخ السياق")}
                      </button>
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
                title={t("No eligible excerpts", "لا توجد مقتطفات مناسبة")}
                detail={t(
                  "Try a different focus, increase the budget or check project contents.",
                  "غيّر كلمات التركيز أو ارفع الميزانية أو راجع محتويات المشروع.",
                )}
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
