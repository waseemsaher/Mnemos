import { useEffect, useState, type FormEvent } from "react"
import {
  Archive,
  ArrowRight,
  Brain,
  Cpu,
  Check,
  Database,
  FilePlus2,
  Folder,
  FolderOpen,
  Import,
  Layers3,
  LockKeyhole,
  Plus,
  Search,
  Settings2,
  ShieldCheck,
  Trash2,
  type LucideIcon,
} from "lucide-react"
import { bytes, date } from "./format"
import { explain, operate, transfer } from "./ipc"
import { MemoryDialog, ForgetMemory } from "./Memory"
import { Packages } from "./Packages"
import { FileStatus } from "./Library"
import type { Format, Modal, Project, VaultFile } from "./model"
import { useWorkspace } from "./state"
import { Dialog, Empty, FormActions, ProjectLabel, ProjectSelect } from "./ui"

function useTask() {
  const { t } = useWorkspace()
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState<string | null>(null)
  const execute = async (action: () => Promise<void>) => {
    if (busy) return
    setBusy(true)
    setFailure(null)
    try {
      await action()
    } catch (reason) {
      setFailure(explain(reason, t))
    } finally {
      setBusy(false)
    }
  }
  const submit = (action: () => Promise<void>) => (e: FormEvent) => {
    e.preventDefault()
    void execute(action)
  }
  return {
    busy,
    execute,
    submit,
    error: failure && (
      <p role="alert" className="error">
        {failure}
      </p>
    ),
  }
}

function ProjectDialog({ edit }: { edit?: Project }) {
  const { projects, session, t, go, refresh, notify } = useWorkspace()
  const [name, setName] = useState(edit?.name ?? "")
  const [aliases, setAliases] = useState(edit?.aliases.join("\n") ?? "")
  const { busy, submit, error } = useTask()
  const save = submit(async () => {
    if (!edit && projects.some((p) => p.name === name.trim())) throw "duplicate"
    const result = await operate(session.id, "project", {
      name: name.trim(),
      aliases: Array.from(
        new Set(
          aliases
            .split("\n")
            .map((a) => a.trim())
            .filter(Boolean),
        ),
      ),
    })
    refresh()
    go({ view: "projects", project: result.id })
    notify(
      edit
        ? t("Aliases updated.", "حُدّثت الأسماء البديلة.")
        : t("Project created.", "أُنشئ المشروع."),
    )
  })
  return (
    <Dialog
      title={
        edit ? t("Edit project aliases", "تعديل الأسماء البديلة") : t("New project", "مشروع جديد")
      }
      busy={busy}
    >
      <form onSubmit={save}>
        <fieldset className="dialog-body" disabled={busy}>
          <label className="field">
            {t("Project name", "اسم المشروع")}
            <input
              data-focus={!edit || undefined}
              readOnly={!!edit}
              dir="auto"
              required
              maxLength={256}
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </label>
          <label className="field">
            {t("Search aliases", "أسماء البحث البديلة")}
            <textarea
              data-focus={!!edit || undefined}
              rows={3}
              dir="auto"
              maxLength={8224}
              value={aliases}
              onChange={(e) => setAliases(e.target.value)}
              placeholder={t("One alternate name per line", "اسم بديل واحد في كل سطر")}
            />
          </label>
          <p className="hint">
            {t(
              "Optional. Add up to 32 alternate names in any language, one per line.",
              "اختياري. أضف حتى 32 اسمًا بديلًا بأي لغة، اسم واحد في كل سطر.",
            )}
          </p>
          {error}
        </fieldset>
        <FormActions
          busy={busy}
          disabled={!name.trim()}
          label={edit ? t("Save changes", "حفظ التغييرات") : t("Create project", "إنشاء مشروع")}
        />
      </form>
    </Dialog>
  )
}

type Mode = "paste" | "load" | "file"

function ImportDialog({ project: initial, file }: { project?: number; file?: boolean }) {
  const { projects, session, t, show, go, refresh, notify } = useWorkspace()
  const [mode, setMode] = useState<Mode>(file ? "file" : "paste")
  const [project, setProject] = useState(initial ?? projects[0]?.id)
  const [title, setTitle] = useState("")
  const [source, setSource] = useState("")
  const [data, setData] = useState("")
  const [format, setFormat] = useState<Format>("txt")
  const [sensitive, setSensitive] = useState(false)
  const { busy, submit, error } = useTask()
  const transcript = mode !== "file" && format === "transcript"
  const text = format === "txt" || format === "md" || transcript
  const modes: [Mode, string][] = [
    ["paste", t("Paste text", "لصق نص")],
    ["load", t("Import file", "استيراد محادثات")],
    ["file", t("Store file", "حفظ ملف")],
  ]
  const save = submit(async () => {
    if (!project) return
    const result =
      mode === "paste"
        ? await operate(session.id, "import", {
            project,
            title: title.trim() || "Transcript",
            format,
            data,
            source: source.trim() || undefined,
            sensitive: sensitive || transcript,
          })
        : await transfer(session.id, "import_file", {
            project,
            format: mode === "file" ? "file" : format,
            sensitive: sensitive || transcript,
          })
    if (!result) return
    refresh()
    go({ view: mode === "file" ? "files" : "conversations", project })
    notify(
      t(
        `Imported ${result.imported} ${result.imported === 1 ? "conversation" : "conversations"} and ${result.files} ${result.files === 1 ? "file" : "files"}. Skipped ${result.duplicates} ${result.duplicates === 1 ? "duplicate" : "duplicates"}.`,
        `استُوردت ${result.imported} محادثة و${result.files} ملف. تُخطّيَ ${result.duplicates} مكررًا.`,
      ),
    )
  })

  return (
    <Dialog title={t("Import into this vault", "الاستيراد إلى الخزنة")} busy={busy} wide>
      {!projects.length ? (
        <Empty
          icon={Folder}
          title={t("Create a project first", "أنشئ مشروعًا أولًا")}
          detail={t(
            "Keep imported material together in a project. Then use Import to add content.",
            "نظّم المواد المستوردة في مشروع. ثم استخدم زر استيراد لإضافة محتوى.",
          )}
        >
          <button className="btn primary" onClick={() => show({ kind: "project" })}>
            <Plus />
            {t("Create project", "إنشاء مشروع")}
          </button>
        </Empty>
      ) : (
        <form onSubmit={save}>
          <fieldset disabled={busy} className="dialog-body">
            {session.incognito && (
              <p className="notice">
                {t(
                  "Incognito allows 64 MiB of database pages and up to 8 MiB per text import or attachment. ZIP imports are unavailable.",
                  "تسمح الجلسة الخفية بصفحات قاعدة بيانات حتى 64 ميبي بايت و8 ميبي بايت لكل نص أو مرفق. لا يمكن استيراد ZIP.",
                )}
              </p>
            )}
            <div className="segments">
              {modes.map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  aria-pressed={mode === id}
                  onClick={() => {
                    if (id !== "load" && format === "legacy") setFormat("txt")
                    setMode(id)
                  }}
                >
                  {label}
                </button>
              ))}
            </div>
            <div className="two-fields">
              <label className="field">
                {t("Project", "المشروع")}
                <ProjectSelect project={project} required change={setProject} />
              </label>
              {mode !== "file" && (
                <label className="field">
                  {t("Format", "التنسيق")}
                  <select
                    data-focus
                    value={format}
                    onChange={(e) => setFormat(e.target.value as Format)}
                  >
                    <option value="txt">{t("Plain text", "نص عادي")}</option>
                    <option value="md">Markdown</option>
                    <option value="transcript">{t("Timestamped chat", "محادثة مؤرّخة")}</option>
                    <option value="json">JSON</option>
                    <option value="jsonl">JSONL</option>
                    <option value="chatgpt">ChatGPT JSON</option>
                    <option value="claude">Claude JSON</option>
                    {mode === "load" && !session.incognito && (
                      <option value="legacy">{t("Migration ZIP", "ملف ترحيل ZIP")}</option>
                    )}
                  </select>
                </label>
              )}
            </div>
            {transcript && (
              <div className="notice">
                <p>
                  {t(
                    "Include the UTC offset and speaker lines as shown below. Header notes are skipped. This chat stays sensitive until you review it.",
                    "أدرج فرق التوقيت وأسطر المتحدثين كما في المثال. تُتخطّى ملاحظات المقدمة، وتُحفظ المحادثة كمحتوى حساس حتى تراجعها.",
                  )}
                  <br />
                  <code dir="ltr">(UTC+02:00)</code>
                  <br />
                  <code dir="ltr">──── 2024-01-01 02:00:00 · You ────</code>
                </p>
              </div>
            )}
            {mode === "paste" ? (
              <>
                {text && (
                  <div className="two-fields">
                    <label className="field">
                      {t("Title", "العنوان")}
                      <input
                        dir="auto"
                        required
                        value={title}
                        maxLength={512}
                        onChange={(e) => setTitle(e.target.value)}
                      />
                    </label>
                    <label className="field">
                      {t("Source label", "اسم المصدر")}
                      <input
                        dir="auto"
                        value={source}
                        maxLength={128}
                        placeholder={t("Optional", "اختياري")}
                        onChange={(e) => setSource(e.target.value)}
                      />
                    </label>
                  </div>
                )}
                <label className="field">
                  {t("Conversation", "المحادثة")}
                  <textarea
                    dir="auto"
                    rows={6}
                    required
                    maxLength={4 * 1024 * 1024}
                    value={data}
                    onChange={(e) => setData(e.target.value)}
                    placeholder={
                      format === "md"
                        ? t(
                            "Use ## User and ## Assistant headings",
                            "استخدم العناوين ## User و ## Assistant",
                          )
                        : t("Paste authorized content here", "الصق هنا المحتوى المصرّح به")
                    }
                  />
                </label>
              </>
            ) : (
              <div className="notice">
                <FolderOpen />
                <p>
                  {mode === "file"
                    ? t(
                        "Choose a file up to 128 MiB. Supported small text files are indexed. Other formats are stored as attachments.",
                        "اختر ملفًا حتى 128 ميبي بايت. تُفهرس الملفات النصية الصغيرة المدعومة وتُحفظ الصيغ الأخرى كمرفقات.",
                      )
                    : t(
                        "Select the matching format before choosing a local export. Only the selected file is read.",
                        "حدد التنسيق المطابق قبل اختيار الملف المُصدّر محليًا. يُقرأ الملف المحدد فقط.",
                      )}
                </p>
              </div>
            )}
            <label className="check">
              <input
                type="checkbox"
                checked={sensitive || transcript}
                disabled={transcript}
                onChange={(e) => setSensitive(e.target.checked)}
              />
              <span>
                {t(
                  "Mark sensitive and exclude from context",
                  "تحديد كمحتوى حساس واستبعاده من السياق",
                )}
              </span>
            </label>
            {error}
          </fieldset>
          <FormActions
            busy={busy}
            disabled={!project || (mode === "paste" && (!data.trim() || (text && !title.trim())))}
            label={mode === "paste" ? t("Import", "استيراد") : t("Choose file…", "اختر ملفًا…")}
          />
        </form>
      )}
    </Dialog>
  )
}

function FileDialog({ file }: { file: VaultFile }) {
  const { session, refresh, notify, show, t, prefs, go } = useWorkspace()
  const [action, setAction] = useState<"extract" | "forget" | "privacy" | null>(null)
  const classify = file.sensitive
    ? t("Remove sensitivity", "إزالة الحساسية")
    : t("Mark sensitive", "تحديد كحسّاس")
  const { busy, submit, error } = useTask()
  const save = submit(async () => {
    if (action === "forget") {
      await operate(session.id, "forget_file", { file: file.id })
      refresh()
      notify(t("File and its index removed from this vault.", "أُزيل الملف وفهرسه من هذه الخزنة."))
    } else if (action === "privacy") {
      await operate(session.id, "file_sensitivity", { file: file.id, sensitive: !file.sensitive })
      refresh()
      notify(t("File sensitivity updated", "حُدِّث تصنيف الملف"))
    } else if (action === "extract") {
      const output = await transfer(session.id, "extract", { file: file.id })
      if (!output) return
      notify(t("Saved outside the vault.", "حُفظ خارج الخزنة.") + " · " + bytes(output.bytes))
    }
    show(null)
  })
  return (
    <Dialog title={t("File details", "تفاصيل الملف")} busy={busy}>
      <form onSubmit={save}>
        <div className="dialog-body">
          <strong>
            <bdi>{file.name}</bdi>
          </strong>
          <div className="actions">
            <FileStatus file={file} />
            <bdi>{bytes(file.size)}</bdi>
            <ProjectLabel id={file.project} />
          </div>
          <div className="actions">
            <span className="tag">
              {t("Version", "الإصدار")} {file.version}
            </span>
            {file.stored_at !== null && (
              <bdi className="muted">{date(file.stored_at, prefs.language, true)}</bdi>
            )}
            {!!file.conversation && !action && (
              <button
                type="button"
                className="link"
                onClick={() => go({ view: "thread", conversation: file.conversation! })}
              >
                {t("View indexed text", "عرض النص المفهرس")}
              </button>
            )}
          </div>
          <div className="actions">
            <span className="muted">
              {file.sensitive
                ? t("Sensitive file", "ملف حسّاس")
                : t("No sensitivity flag", "غير مصنف كحسّاس")}
            </span>
            {!file.protected && !action && (
              <button type="button" className="btn compact" onClick={() => setAction("privacy")}>
                <ShieldCheck />
                {classify}
              </button>
            )}
          </div>
          <p className="hint">SHA-256</p>
          <code className="hash" dir="ltr">
            {file.sha256}
          </code>
          {action === "privacy" && (
            <p className="notice">
              {file.sensitive
                ? t(
                    "Allow indexed text in context and permitted integrations. Linked notes keep their restrictions. If a privacy check blocks this file, import a redacted copy.",
                    "اسمح بإدراج النص المفهرس في السياق والتكاملات المصرّح بها. تبقى قيود الملاحظات المرتبطة. إذا منع فحص الخصوصية مشاركة الملف، فاستورد نسخة بعد حذف المعلومات الحساسة.",
                  )
                : t(
                    "Exclude indexed text and linked notes from prepared context. This does not affect backups or earlier copies.",
                    "استبعاد النص المفهرس والملاحظات المرتبطة من السياق. لا يؤثر ذلك على النسخ الاحتياطية أو السابقة.",
                  )}
            </p>
          )}
          {action === "forget" && (
            <p className="error">
              {t(
                "Remove this file, its index and all linked memories and revisions? Backups, other references and external copies remain.",
                "إزالة الملف وفهرسه وكل الذكريات والإصدارات المرتبطة؟ ستبقى النسخ الاحتياطية والمراجع الأخرى والنسخ الخارجية.",
              )}
            </p>
          )}
          {action === "extract" && (
            <p className="notice">
              {t(
                "The original bytes will leave the encrypted vault. Choose a new, safe filename. Treat unknown files as untrusted.",
                "ستخرج البيانات الأصلية من الخزنة المشفرة. اختر اسم ملف جديدًا وآمنًا. تعامل مع الملفات المجهولة بحذر.",
              )}
            </p>
          )}
          {error}
        </div>
        {action ? (
          <FormActions
            busy={busy}
            label={
              action === "privacy"
                ? classify
                : action === "forget"
                  ? t("Forget file", "نسيان الملف")
                  : t("Save copy…", "حفظ نسخة…")
            }
            danger={action === "forget"}
          />
        ) : (
          <footer className="dialog-actions">
            <button className="btn danger-text" type="button" onClick={() => setAction("forget")}>
              <Trash2 />
              {t("Forget", "نسيان")}
            </button>
            {!session.incognito && (
              <button className="btn primary" type="button" onClick={() => setAction("extract")}>
                {t("Save outside vault", "حفظ خارج الخزنة")}
              </button>
            )}
          </footer>
        )}
      </form>
    </Dialog>
  )
}

function Confirm({
  modal,
}: {
  modal: Extract<Modal, { kind: "move" | "privacy" | "forget" | "export" }>
}) {
  const { t, session, notify, show, go, refresh } = useWorkspace()
  const { busy, submit, error } = useTask()
  const c = modal.kind === "export" ? undefined : modal.conversation
  const [project, setProject] = useState(modal.kind === "export" ? modal.project : c?.project)
  const [agreed, setAgreed] = useState(false)
  const kind = modal.kind
  const title = {
    move: t("Move conversation", "نقل المحادثة"),
    privacy: c?.sensitive
      ? t("Allow in context", "السماح في السياق")
      : t("Mark sensitive", "تحديد كحسّاس"),
    forget: t("Forget conversation", "نسيان المحادثة"),
    export: t("Export unencrypted JSON", "تصدير JSON غير مشفر"),
  }[kind]
  const save = submit(async () => {
    if (kind === "export") {
      const output = await transfer(session.id, "export", { project })
      if (!output) return
      notify(
        t("Unencrypted export saved.", "حُفظت الصادرات دون تشفير.") + " · " + bytes(output.bytes),
      )
    } else if (c) {
      if (kind === "move" && project) {
        await operate(session.id, "move", { conversation: c.id, project })
        notify(t("Conversation moved.", "نُقلت المحادثة."))
      }
      if (kind === "forget") {
        await operate(session.id, "forget", { conversation: c.id })
        go({ view: "conversations", project: c.project })
        notify(t("Conversation removed from this vault.", "أُزيلت المحادثة من هذه الخزنة."))
      }
      if (kind === "privacy") {
        await operate(session.id, "sensitivity", { conversation: c.id, sensitive: !c.sensitive })
        notify(t("Sensitivity updated.", "حُدّثت الحساسية."))
      }
      refresh()
    }
    show(null)
  })
  return (
    <Dialog title={title} busy={busy}>
      <form onSubmit={save}>
        <fieldset className="dialog-body" disabled={busy}>
          {c && (
            <strong>
              <bdi>{c.title}</bdi>
            </strong>
          )}
          {(kind === "move" || kind === "export") && (
            <label className="field">
              {t("Project", "المشروع")}
              <ProjectSelect all={kind === "export"} project={project} change={setProject} />
            </label>
          )}
          {kind === "export" && (
            <label className="check notice">
              <input
                type="checkbox"
                required
                checked={agreed}
                onChange={(e) => setAgreed(e.target.checked)}
              />
              <span>
                {t(
                  "I understand this file includes sensitive conversation text, readable without a passphrase.",
                  "أدرك أن الملف يشمل نصوص المحادثات الحساسة ويمكن قراءته دون عبارة مرور.",
                )}
              </span>
            </label>
          )}
          {kind === "forget" && (
            <p className="error">
              {t(
                "Remove this conversation, its index and all linked memories and revisions? This cannot be undone. Backups, exports and provider copies remain.",
                "إزالة المحادثة وفهرسها وكل الذكريات والإصدارات المرتبطة؟ لا يمكن التراجع عن ذلك. تبقى النسخ الاحتياطية والصادرات ونسخ المزوّد.",
              )}
            </p>
          )}
          {kind === "privacy" && (
            <p className="notice">
              {c?.sensitive
                ? t(
                    "Review the conversation before allowing excerpts in context. If a privacy check blocks sharing, import a copy with sensitive details removed.",
                    "راجع المحادثة قبل السماح باستعمال مقتطفات منها في السياق. إذا منع فحص الخصوصية المشاركة، فاستورد نسخة بعد حذف المعلومات الحساسة.",
                  )
                : t(
                    "This excludes the conversation from prepared context. It stays searchable locally and is included in full backups and exports.",
                    "تُستبعد المحادثة من السياق. تبقى قابلة للبحث محليًا وتُضمّن في النسخ الاحتياطية والصادرات.",
                  )}
            </p>
          )}
          {error}
        </fieldset>
        <FormActions
          busy={busy}
          label={title}
          danger={kind === "forget"}
          disabled={
            (kind === "move" && (!project || project === c?.project)) ||
            (kind === "export" && !agreed)
          }
        />
      </form>
    </Dialog>
  )
}

function Palette() {
  const { t, show, go, lock, projects, session } = useWorkspace()
  const [query, setQuery] = useState("")
  const [index, setIndex] = useState(0)
  const term = query.trim()
  const actions: [LucideIcon, string, () => void][] = [
    [Import, t("Import conversation", "استيراد محادثة"), () => show({ kind: "import" })],
    [Plus, t("New project", "مشروع جديد"), () => show({ kind: "project" })],
    [Brain, t("New memory", "ذكرى جديدة"), () => show({ kind: "memory" })],
    [FilePlus2, t("Add file", "إضافة ملف"), () => show({ kind: "import", file: true })],
    [Layers3, t("Build context", "إعداد السياق"), () => go({ view: "context" })],
    [Archive, t("Backups", "النسخ الاحتياطية"), () => go({ view: "backups" })],
    [ShieldCheck, t("Privacy", "الخصوصية"), () => go({ view: "privacy" })],
    [Settings2, t("Settings", "الإعدادات"), () => go({ view: "settings" })],
    [LockKeyhole, t("Lock", "قفل"), lock],
    [Database, t("Overview", "نظرة عامة"), () => go({ view: "overview" })],
  ]
  if (session.local_ai)
    actions.push([Cpu, t("Local AI", "الذكاء المحلي"), () => go({ view: "local_ai" })])
  for (const p of projects)
    actions.push([Folder, p.name, () => go({ view: "projects", project: p.id })])
  const results = actions
    .filter(([, name]) => name.toLowerCase().includes(term.toLowerCase()))
    .slice(0, 20)
  results.unshift([
    Search,
    term ? t("Search for ", "البحث عن ") + term : t("Search this vault", "البحث في هذه الخزنة"),
    () => go({ view: "search", query: term }),
  ])
  useEffect(() => {
    document.getElementById("cmd-" + index)?.scrollIntoView({ block: "nearest" })
  }, [index])
  return (
    <Dialog title={t("Quick actions", "إجراءات سريعة")}>
      <div className="palette">
        <label className="search-box">
          <Search />
          <input
            autoComplete="off"
            data-focus
            role="combobox"
            aria-controls="commands"
            aria-expanded
            aria-activedescendant={"cmd-" + index}
            dir="auto"
            aria-label={t("Find actions", "البحث عن إجراء")}
            placeholder={t("Search or run a command…", "ابحث أو نفذ أمرًا…")}
            maxLength={256}
            value={query}
            onChange={(e) => {
              setQuery(e.target.value)
              setIndex(0)
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault()
                setIndex(
                  (i) => (i + (e.key === "ArrowDown" ? 1 : -1) + results.length) % results.length,
                )
              }
              if (e.key === "Enter" && !e.nativeEvent.isComposing) {
                e.preventDefault()
                results[index]?.[2]()
              }
            }}
          />
        </label>
        <div role="listbox" id="commands" aria-label={t("Commands", "الأوامر")}>
          {results.map(([Icon, name, run], i) => (
            <button
              key={i}
              id={"cmd-" + i}
              tabIndex={-1}
              role="option"
              aria-selected={i === index}
              onClick={run}
            >
              <Icon />
              <bdi className="truncate">{name}</bdi>
              <span className="grow" />
              {i === index ? <Check /> : <ArrowRight className="direction" />}
            </button>
          ))}
        </div>
      </div>
    </Dialog>
  )
}

export function Dialogs({ modal }: { modal: Modal }) {
  switch (modal.kind) {
    case "memory":
      return <MemoryDialog modal={modal} />
    case "forget_memory":
      return <ForgetMemory memory={modal.memory} />
    case "packages":
      return <Packages project={modal.project} />
    case "palette":
      return <Palette />
    case "project":
      return <ProjectDialog edit={modal.edit} />
    case "file":
      return <FileDialog file={modal.file} />
    case "import":
      return <ImportDialog project={modal.project} file={modal.file} />
    default:
      return <Confirm modal={modal} />
  }
}
