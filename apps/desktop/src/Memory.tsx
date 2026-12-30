import { useState, type FormEvent } from "react"
import {
  ArrowLeft,
  Brain,
  Clock,
  History,
  MessageSquare,
  Pencil,
  Pin,
  Plus,
  Trash2,
} from "lucide-react"
import { date } from "./format"
import { explain, operate } from "./ipc"
import {
  memoryKinds,
  memoryStatuses,
  type Memory,
  type MemoryFields,
  type Modal,
  type Translate,
} from "./model"
import { useQuery, useWorkspace } from "./state"
import {
  Dialog,
  Empty,
  FormActions,
  Load,
  Pager,
  ProjectLabel,
  ProjectSelect,
  Sensitive,
  Title,
} from "./ui"

export function memoryNames(t: Translate) {
  return {
    identity: t("Identity", "الهوية"),
    project: t("Project", "المشروع"),
    episode: t("Event", "حدث"),
    working: t("Working note", "ملاحظة عمل"),
    file: t("File", "ملف"),
    decision: t("Decision", "قرار"),
    preference: t("Preference", "تفضيل"),
    relationship: t("Relationship", "علاقة"),
    stated: t("User statement", "تصريح من المستخدم"),
    decided: t("User decision", "قرار من المستخدم"),
    suggested: t("Assistant suggestion", "اقتراح المساعد"),
    confirmed: t("Confirmed fact", "حقيقة مؤكدة"),
    inferred: t("Inference", "استنتاج"),
    outdated: t("Outdated", "قديم"),
    question: t("Open question", "سؤال مفتوح"),
  }
}

function localInput(timestamp?: number | null) {
  if (timestamp == null) return ""
  const value = new Date(timestamp * 1000)
  if (Number.isNaN(+value)) return ""
  return new Date(+value - value.getTimezoneOffset() * 60000).toISOString().slice(0, 19)
}

function Fields({ item, compact = false }: { item: Memory; compact?: boolean }) {
  const { t, prefs } = useWorkspace()
  const labels = memoryNames(t)
  return (
    <span className="memory-fields">
      <span className="meta flex-wrap">
        {item.pinned && <Pin aria-label={t("Pinned", "مثبتة")} />}
        <span className="tag">{labels[item.kind]}</span>
        <span>{labels[item.status]}</span> ·{" "}
        <span>
          {item.confidence}% {t("confidence", "ثقة")}
        </span>
        {item.sensitive && <Sensitive />}
        <span className="grow" />
        <ProjectLabel id={item.project} />
      </span>
      <span dir="auto" className={compact ? "memory-text line-clamp-3" : "memory-text"}>
        {item.content}
      </span>
      {item.tags.length > 0 && (
        <span className="actions">
          {item.tags.map((tag, i) => (
            <bdi className="tag" key={i}>
              #{tag}
            </bdi>
          ))}
        </span>
      )}
      <span className="meta flex-wrap">
        <bdi>v{item.version}</bdi> · {date(item.updated, prefs.language, true)}
        {item.expires !== null && (
          <span className="meta">
            <Clock />
            {item.expires * 1000 <= Date.now()
              ? t("Expired", "منتهية")
              : t("Expires", "تنتهي")}{" "}
            {date(item.expires, prefs.language, true)}
          </span>
        )}
      </span>
    </span>
  )
}

export function Memories({ project: initial }: { project?: number }) {
  const { t, show, go } = useWorkspace()
  const [project, setProject] = useState(initial)
  const [offset, setOffset] = useState(0)
  const records = useQuery("memories", { project, offset, limit: 21 })
  const items = records.data?.slice(0, 20)
  return (
    <>
      <Title
        title={t("Memories", "الذكريات")}
        subtitle={t(
          "Keep decisions, preferences and open questions distinct.",
          "افصل بين القرارات والتفضيلات والأسئلة المفتوحة.",
        )}
      >
        <button className="btn primary" onClick={() => show({ kind: "memory", project })}>
          <Plus />
          {t("New memory", "ذكرى جديدة")}
        </button>
      </Title>
      <div className="actions mb-5">
        <ProjectSelect
          all
          project={project}
          change={(id) => {
            setProject(id)
            setOffset(0)
          }}
        />
        <span className="muted">{t("Pinned first", "المثبتة أولًا")}</span>
      </div>
      <Load {...records} />
      {items &&
        (items.length > 0 ? (
          <ul className="panel hits">
            {items.map((item) => (
              <li key={item.id}>
                <button onClick={() => go({ view: "memory", id: item.id })}>
                  <Fields item={item} compact />
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <Empty
            icon={Brain}
            title={t("No memories here yet", "لا توجد ذكريات هنا بعد")}
            detail={t(
              "Add a note or open a conversation and choose Save memory to link the source.",
              "أضف ملاحظة أو افتح محادثة واختر حفظ ذكرى لربط المصدر.",
            )}
          />
        ))}
      {items && (
        <Pager
          offset={offset}
          count={items.length}
          previous={20}
          next={(records.data?.length ?? 0) > 20}
          set={setOffset}
        />
      )}
    </>
  )
}

export function MemoryDetail({ id }: { id: number }) {
  const { t, prefs, show, go } = useWorkspace()
  const [expanded, setExpanded] = useState(false)
  const selected = useQuery("memory", { id })
  const history = useQuery("memory_history", { id }, expanded)
  const item = selected.data
  if (!item) return <Load {...selected} />
  const origin = item.source_conversation
  return (
    <>
      <button className="link back" onClick={() => go({ view: "memories", project: item.project })}>
        <ArrowLeft className="direction" />
        {t("Memories", "الذكريات")}
      </button>
      <Title
        title={memoryNames(t)[item.kind]}
        subtitle={t("Created ", "تاريخ الإنشاء ") + date(item.created, prefs.language, true)}
      >
        <button
          className="btn danger-text"
          onClick={() => show({ kind: "forget_memory", memory: item })}
        >
          <Trash2 />
          {t("Forget", "نسيان")}
        </button>
        <button className="btn primary" onClick={() => show({ kind: "memory", edit: item })}>
          <Pencil />
          {t("Edit memory", "تعديل الذكرى")}
        </button>
      </Title>
      <section className="panel memory-detail">
        <Fields item={item} />
        {origin && (
          <button className="link" onClick={() => go({ view: "thread", conversation: origin })}>
            <MessageSquare />
            {t("Source conversation", "المحادثة الأصلية")} #{origin}
          </button>
        )}
        {item.sensitive && (
          <p className="hint">{t("Excluded from prepared context.", "مستبعدة من السياق المُعدّ.")}</p>
        )}
      </section>
      <button className="btn my-5" aria-expanded={expanded} onClick={() => setExpanded((x) => !x)}>
        <History />
        {t("Version history", "سجل الإصدارات")}
      </button>
      {expanded && (
        <>
          <Load {...history} />
          {history.data && (
            <p className="hint mb-4">
              {history.data.length
                ? t(
                    "Up to 20 earlier versions. Restoring one requires a fresh review.",
                    "حتى 20 إصدارًا سابقًا. تتطلب الاستعادة مراجعة جديدة.",
                  )
                : t("No earlier versions.", "لا توجد إصدارات سابقة.")}
            </p>
          )}
          {history.data?.map((earlier) => (
            <article key={earlier.version} className="panel memory-detail mb-4">
              <Fields item={earlier} />
              <button
                className="link"
                onClick={() => show({ kind: "memory", edit: item, history: earlier })}
              >
                {t("Review for restoration", "مراجعة للاستعادة")}
              </button>
            </article>
          ))}
        </>
      )}
    </>
  )
}

export function MemoryDialog({ modal }: { modal: Extract<Modal, { kind: "memory" }> }) {
  const { session, t, show, go, projects, refresh, notify } = useWorkspace()
  const { edit, history, source } = modal
  const initial = history ?? edit
  const [project, setProject] = useState(
    initial?.project ?? source?.project ?? modal.project ?? projects[0]?.id,
  )
  const [kind, setKind] = useState<Memory["kind"]>(initial?.kind ?? "working")
  const [status, setStatus] = useState<Memory["status"]>(
    initial?.status ?? (source ? "suggested" : "stated"),
  )
  const [content, setContent] = useState(initial?.content ?? "")
  const [confidence, setConfidence] = useState(String(initial?.confidence ?? 50))
  const [expiry, setExpiry] = useState(localInput(initial?.expires))
  const [tags, setTags] = useState(initial?.tags.join("\n") ?? "")
  const [pinned, setPinned] = useState(initial?.pinned ?? false)
  const [sensitive, setSensitive] = useState(history ? true : (initial?.sensitive ?? true))
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const labels = memoryNames(t)
  const parsedTags = Array.from(
    new Set(
      tags
        .split("\n")
        .map((tag) => tag.trim())
        .filter(Boolean),
    ),
  )
  const size = (value: string) => new TextEncoder().encode(value).length
  async function submit(event: FormEvent) {
    event.preventDefault()
    if (busy || !project || !content.trim()) return
    if (parsedTags.length > 24 || parsedTags.some((tag) => size(tag) > 64)) {
      return setError(
        t(
          "Use up to 24 tags of 64 UTF-8 bytes each.",
          "استخدم حتى 24 وسمًا بحجم 64 بايت UTF-8 لكل وسم.",
        ),
      )
    }
    if (size(content) > 32768)
      return setError(t("Keep the entry under 32 KiB.", "اجعل حجم النص أقل من 32 كيبي بايت."))
    setBusy(true)
    setError(null)
    const fields: MemoryFields = {
      kind,
      status,
      content,
      confidence: Number(confidence),
      tags: parsedTags,
      pinned,
      sensitive,
      expires: expiry ? Math.floor(+new Date(expiry) / 1000) : null,
    }
    try {
      const result = edit
        ? await operate(session.id, "revise", { ...fields, id: edit.id, version: edit.version })
        : await operate(session.id, "remember", {
            ...fields,
            project,
            source_conversation: source?.id,
          })
      refresh()
      go({ view: "memory", id: result.id })
      notify(t("Memory saved.", "حُفظت الذكرى."))
    } catch {
      setError(
        edit
          ? t(
              "Couldn’t revise. This record may have changed. Reopen it and check for duplicates.",
              "تعذّر التعديل. ربما تغيّر السجل. أعد فتحه وتحقق من التكرارات.",
            )
          : t(
              "Couldn’t save. Check for an existing entry with the same content and source.",
              "تعذّر الحفظ. تحقق من وجود سجل بنفس المحتوى والمصدر.",
            ),
      )
    } finally {
      setBusy(false)
    }
  }
  return (
    <Dialog
      title={edit ? t("Edit memory", "تعديل الذكرى") : t("New memory", "ذكرى جديدة")}
      wide
      busy={busy}
    >
      {!projects.length ? (
        <Empty icon={Brain} title={t("Create a project first", "أنشئ مشروعًا أولًا")}>
          <button className="btn" onClick={() => show({ kind: "project" })}>
            {t("Create project", "إنشاء مشروع")}
          </button>
        </Empty>
      ) : (
        <form onSubmit={submit}>
          <fieldset disabled={busy} className="dialog-body">
            {edit || source ? (
              <div className="actions">
                {project && <ProjectLabel id={project} />}
                {source && (
                  <span className="muted">
                    <bdi>{source.title}</bdi>
                  </span>
                )}
                {history && (
                  <span className="tag">
                    {t("Restoring", "استعادة")} v{history.version}
                  </span>
                )}
              </div>
            ) : (
              <label className="field">
                {t("Project", "المشروع")}
                <ProjectSelect required project={project} change={setProject} />
              </label>
            )}
            <div className="two-fields">
              <label className="field">
                {t("Category", "الفئة")}
                <select value={kind} onChange={(e) => setKind(e.target.value as Memory["kind"])}>
                  {memoryKinds.map((k) => (
                    <option value={k} key={k}>
                      {labels[k]}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                {t("Status", "الحالة")}
                <select
                  value={status}
                  onChange={(e) => setStatus(e.target.value as Memory["status"])}
                >
                  {memoryStatuses.map((s) => (
                    <option value={s} key={s}>
                      {labels[s]}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            <label className="field">
              {t("Memory text", "نص الذكرى")}
              <textarea
                required
                data-focus
                dir="auto"
                rows={4}
                maxLength={32768}
                value={content}
                onChange={(e) => setContent(e.target.value)}
              />
            </label>
            <div className="two-fields">
              <label className="field">
                {t("Confidence (%)", "الثقة (%)")}
                <input
                  required
                  type="number"
                  value={confidence}
                  min={0}
                  max={100}
                  onChange={(e) => setConfidence(e.target.value)}
                />
              </label>
              <label className="field">
                {t("Expires at (local time)", "تنتهي في (توقيت محلي)")}
                <input
                  type="datetime-local"
                  step="1"
                  value={expiry}
                  onChange={(e) => setExpiry(e.target.value)}
                />
              </label>
            </div>
            <label className="field">
              {t("Tags", "الوسوم")}
              <textarea
                dir="auto"
                rows={2}
                placeholder={t("One tag per line", "وسم واحد في كل سطر")}
                value={tags}
                onChange={(e) => setTags(e.target.value)}
              />
            </label>
            <div className="actions">
              <label className="check">
                <input
                  type="checkbox"
                  checked={pinned}
                  onChange={(e) => setPinned(e.target.checked)}
                />
                {t("Pinned", "مثبتة")}
              </label>
              <label className="check">
                <input
                  type="checkbox"
                  disabled={source?.sensitive}
                  checked={sensitive}
                  onChange={(e) => setSensitive(e.target.checked)}
                />
                {t("Sensitive", "حسّاسة")}
              </label>
            </div>
            <p className="hint">
              {t(
                "Sensitive entries stay out of context. A private source or detected secret may keep an entry sensitive.",
                "تُستبعد الذكريات الحساسة من السياق. قد يُبقي المصدر الخاص أو اكتشاف سرّ الذكرى حساسة.",
              )}
            </p>
            {error && (
              <p className="error" role="alert">
                {error}
              </p>
            )}
          </fieldset>
          <FormActions
            busy={busy}
            disabled={!content.trim() || !project}
            label={edit ? t("Save revision", "حفظ التعديل") : t("Save memory", "حفظ الذكرى")}
          />
        </form>
      )}
    </Dialog>
  )
}

export function ForgetMemory({ memory }: { memory: Memory }) {
  const { session, t, go, refresh, notify } = useWorkspace()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  async function submit(event: FormEvent) {
    event.preventDefault()
    if (busy) return
    setBusy(true)
    try {
      await operate(session.id, "forget", { conversation: memory.id })
      refresh()
      go({ view: "memories", project: memory.project })
      notify(t("Memory and previous versions removed.", "أُزيلت الذكرى والإصدارات السابقة."))
    } catch (reason) {
      setError(explain(reason, t))
    } finally {
      setBusy(false)
    }
  }
  return (
    <Dialog title={t("Forget memory", "نسيان الذكرى")} busy={busy}>
      <form onSubmit={submit}>
        <div className="dialog-body">
          <p className="error">
            {t(
              "Remove this memory, index and version history? Source conversations, existing backups and external copies will remain.",
              "إزالة الذكرى وفهرسها وسجل إصداراتها؟ ستبقى المحادثات الأصلية والنسخ الاحتياطية والخارجية.",
            )}
          </p>
          <Fields item={memory} compact />
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
        </div>
        <FormActions danger busy={busy} label={t("Forget memory", "نسيان الذكرى")} />
      </form>
    </Dialog>
  )
}
