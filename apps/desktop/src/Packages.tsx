import { useState, type FormEvent } from "react"
import { CheckCircle2 } from "lucide-react"
import { bytes } from "./format"
import { explain, transfer } from "./ipc"
import type { Inventory, MergeReport, PackageKind } from "./model"
import { useWorkspace } from "./state"
import { Dialog, FormActions, ProjectSelect } from "./ui"

type Mode = "create" | "inspect" | "merge" | "reconstruct" | "split" | "join"
type Kind = PackageKind | "incremental"
type Result = Inventory | MergeReport | { bytes: number; parts?: number }

function Report({ value }: { value: Result }) {
  const { t } = useWorkspace()
  const metrics: [string, string | number][] = []
  if ("bytes" in value) {
    metrics.push([t("Size", "الحجم"), bytes(value.bytes)])
    if (value.parts) metrics.push([t("Parts", "الأجزاء"), value.parts])
  } else {
    metrics.push(
      [t("Projects", "المشاريع"), value.projects],
      [t("Conversations", "المحادثات"), "imported" in value ? value.imported : value.conversations],
      [t("Memories", "الذكريات"), value.memories],
      [t("Files", "الملفات"), value.files],
      [t("Omitted files", "الملفات المستبعدة"), value.omitted],
    )
    if ("ok" in value) {
      metrics.push([t("Format", "التنسيق"), value.kind])
      if (value.incremental)
        metrics.push([t("Reused entries", "العناصر المعاد استخدامها"), value.reused])
    } else {
      metrics.push(
        [t("Matched originals", "الملفات الأصلية المطابقة"), value.matched],
        [t("Duplicates skipped", "العناصر المكررة المتخطاة"), value.duplicates],
        [t("Conflicts", "التعارضات"), value.conflicts],
        [t("Deferred memories", "الذكريات المؤجلة"), value.deferred_memories],
      )
    }
  }
  return (
    <section className="dialog-body">
      <h3 className="actions" role="status">
        <CheckCircle2 />
        {"bytes" in value
          ? t("Package saved", "حُفظت الحزمة")
          : "ok" in value
            ? t("Package verified", "تم التحقق من الحزمة")
            : t("Merge complete", "اكتمل الدمج")}
      </h3>
      <dl className="report">
        {metrics.map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>
              <bdi>{value}</bdi>
            </dd>
          </div>
        ))}
      </dl>
      {"ok" in value && (
        <p className="hint">
          {t(
            "Checksums confirm internal consistency. Verify the sender separately.",
            "تؤكد قيم التحقق الاتساق الداخلي. تحقّق من المرسِل بشكل مستقل.",
          )}
        </p>
      )}
      {"conflicts" in value &&
        (value.conflicts > 0 || value.omitted > 0 || value.deferred_memories > 0) && (
          <p className="notice">
            {t(
              "Review missing sources and conflicts before discarding the original package.",
              "راجع المصادر الناقصة والتعارضات قبل الاستغناء عن الحزمة الأصلية.",
            )}
          </p>
        )}
    </section>
  )
}

export function Packages({ project: initial }: { project?: number }) {
  const { session, t, show, refresh } = useWorkspace()
  const [mode, setMode] = useState<Mode>("create")
  const [project, setProject] = useState(initial)
  const [kind, setKind] = useState<Kind>("full")
  const [isDelta, setDelta] = useState(false)
  const [size, setSize] = useState(64)
  const [accepted, setAccepted] = useState(false)
  const [busy, setBusy] = useState(false)
  const [result, setResult] = useState<Result | null>(null)
  const [failure, setFailure] = useState<string | null>(null)
  const modes: Record<Mode, string> = {
    create: t("Create a package", "إنشاء حزمة"),
    inspect: t("Verify a package", "فحص حزمة"),
    merge: t("Merge into this vault", "الدمج في هذه الخزنة"),
    reconstruct: t("Merge with local originals", "الدمج مع ملفات محلية"),
    split: t("Split a package", "تجزئة حزمة"),
    join: t("Reassemble parts", "تجميع الأجزاء"),
  }
  const kinds: Record<Kind, string> = {
    full: t("Full", "كاملة"),
    lightweight: t("Lightweight", "خفيفة"),
    context: t("Context only", "السياق فقط"),
    incremental: t("Incremental", "تزايدية"),
  }
  const hints: Record<Kind, string> = {
    full: t(
      "Includes transcripts, memories and available attachments. Protected file contents stay in the vault.",
      "تشمل المحادثات والذكريات والمرفقات المتاحة. تبقى محتويات الملفات المحمية في الخزنة.",
    ),
    lightweight: t(
      "Includes transcripts and memories with a file inventory instead of attachment bytes.",
      "تشمل المحادثات والذكريات وقائمة بالملفات دون محتوياتها.",
    ),
    context: t(
      "Includes project names and selected excerpts. Check the package for private details before sharing.",
      "تشمل أسماء المشاريع ومقتطفات محددة. راجع التفاصيل الخاصة قبل المشاركة.",
    ),
    incremental: t(
      "Choose the full base ZIP, then a new destination. Keep both files together to restore later.",
      "اختر حزمة ZIP الأساسية الكاملة ثم وجهة جديدة. احتفظ بالملفين معًا للاستعادة لاحقًا.",
    ),
  }
  const merge = mode === "merge" || mode === "reconstruct"
  const writing = mode === "create" || mode === "split" || mode === "join"
  async function run(): Promise<Result | null> {
    const id = session.id
    switch (mode) {
      case "create":
        return kind === "incremental"
          ? transfer(id, "incremental", { project })
          : transfer(id, "portable", { project, kind })
      case "inspect":
        return transfer(id, isDelta ? "verify_incremental" : "verify_portable", undefined)
      case "merge":
        return transfer(id, isDelta ? "import_incremental" : "import_portable", undefined)
      case "reconstruct":
        return transfer(id, "reconstruct", undefined)
      case "split":
        return transfer(id, "split_portable", { part_mib: size })
      case "join":
        return transfer(id, "join_portable", undefined)
    }
  }
  async function submit(event: FormEvent) {
    event.preventDefault()
    if (busy || session.incognito || (mode !== "inspect" && !accepted)) return
    setBusy(true)
    setFailure(null)
    try {
      const output = await run()
      setResult(output)
      if (output && merge) refresh()
    } catch (reason) {
      setFailure(explain(reason, t))
    } finally {
      setBusy(false)
    }
  }
  return (
    <Dialog title={t("Portable ZIP packages", "حزم ZIP المحمولة")} wide busy={busy}>
      {result ? (
        <>
          <Report value={result} />
          <footer className="dialog-actions">
            <button
              type="button"
              className="btn"
              onClick={() => {
                setResult(null)
                setAccepted(false)
              }}
            >
              {t("Another operation", "عملية أخرى")}
            </button>
            <button type="button" className="btn primary" onClick={() => show(null)}>
              {t("Done", "تم")}
            </button>
          </footer>
        </>
      ) : (
        <form onSubmit={submit}>
          <fieldset disabled={busy} className="dialog-body">
            <label className="field">
              {t("Operation", "العملية")}
              <select
                data-focus
                value={mode}
                onChange={(e) => {
                  setMode(e.target.value as Mode)
                  setAccepted(false)
                  setFailure(null)
                  setDelta(false)
                }}
              >
                {Object.entries(modes).map(([key, name]) => (
                  <option key={key} value={key}>
                    {name}
                  </option>
                ))}
              </select>
            </label>
            {mode === "create" && (
              <>
                <div className="two-fields">
                  <label className="field">
                    {t("Project", "المشروع")}
                    <ProjectSelect
                      all
                      project={project}
                      change={(id) => {
                        setProject(id)
                        setAccepted(false)
                      }}
                    />
                  </label>
                  <label className="field">
                    {t("Package type", "نوع الحزمة")}
                    <select
                      value={kind}
                      onChange={(e) => {
                        setKind(e.target.value as Kind)
                        setAccepted(false)
                      }}
                    >
                      {Object.entries(kinds).map(([key, name]) => (
                        <option value={key} key={key}>
                          {name}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>
                <p className="hint">{hints[kind]}</p>
              </>
            )}
            {(mode === "merge" || mode === "inspect") && (
              <>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={isDelta}
                    onChange={(e) => {
                      setDelta(e.target.checked)
                      setAccepted(false)
                    }}
                  />
                  {t("Incremental package", "حزمة تزايدية")}
                </label>
                {isDelta && (
                  <p className="hint">
                    {t(
                      "Select the full base ZIP first, then the incremental ZIP.",
                      "اختر الحزمة الأساسية الكاملة أولًا ثم الحزمة التزايدية.",
                    )}
                  </p>
                )}
              </>
            )}
            {mode === "reconstruct" && (
              <p className="notice">
                {t(
                  "Choose a lightweight ZIP and one local folder. Only direct children are checked by name, size and SHA-256. Protected files stay excluded.",
                  "اختر حزمة خفيفة ومجلدًا محليًا واحدًا. تُفحص الملفات المباشرة بالاسم والحجم وSHA-256. تُستبعد الملفات المحمية.",
                )}
              </p>
            )}
            {mode === "split" && (
              <>
                <label className="field">
                  {t("Part size (MiB)", "حجم الجزء (ميبي بايت)")}
                  <input
                    type="number"
                    min={1}
                    max={128}
                    required
                    value={size || ""}
                    onChange={(e) => setSize(+e.target.value)}
                  />
                </label>
                <p className="hint">
                  {t(
                    "Select a standalone package, then a parent folder. A new Mnemos-Volumes folder will hold the parts and checksums.",
                    "اختر حزمة مستقلة ثم مجلدًا رئيسيًا. يُنشأ مجلد Mnemos-Volumes لحفظ الأجزاء وقيم التحقق.",
                  )}
                </p>
              </>
            )}
            {mode === "join" && (
              <p className="hint">
                {t(
                  "Select the folder containing volumes.json, then choose a new ZIP filename.",
                  "اختر المجلد الذي يحتوي على volumes.json ثم اسم ملف ZIP جديد.",
                )}
              </p>
            )}
            {merge && (
              <p className="hint">
                {t(
                  "Projects with matching names are combined. Merged records, including duplicate files and transcripts already in this vault, are marked sensitive. Back up first or use a new vault.",
                  "تُدمج المشاريع المتطابقة في الاسم. تُصنّف السجلات المدمجة كحساسة، بما فيها الملفات والمحادثات المكررة الموجودة هنا. احتفظ بنسخة احتياطية أو استخدم خزنة جديدة.",
                )}
              </p>
            )}
            {mode !== "inspect" && (
              <label className="check notice">
                <input
                  type="checkbox"
                  checked={accepted}
                  required
                  onChange={(e) => setAccepted(e.target.checked)}
                />
                {writing
                  ? t(
                      "I understand this creates unencrypted files that may include sensitive data.",
                      "أدرك أن هذا ينشئ ملفات غير مشفرة قد تتضمن بيانات حساسة.",
                    )
                  : t(
                      "I authorize merging this package into the current vault.",
                      "أُجيز دمج هذه الحزمة في الخزنة الحالية.",
                    )}
              </label>
            )}
            {failure && (
              <p role="alert" className="error">
                {failure}
              </p>
            )}
          </fieldset>
          <FormActions
            busy={busy}
            disabled={mode !== "inspect" && !accepted}
            label={
              mode === "create"
                ? t("Save package…", "حفظ الحزمة…")
                : t("Select files…", "اختيار الملفات…")
            }
          />
        </form>
      )}
    </Dialog>
  )
}
