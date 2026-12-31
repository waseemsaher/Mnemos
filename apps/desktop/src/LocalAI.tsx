import { useEffect, useRef, useState, type FormEvent } from "react"
import { ArrowLeft, Cpu, FileSearch, MonitorCog, ShieldCheck } from "lucide-react"
import { bytes, modeName, sourceName } from "./format"
import { explain } from "./ipc"
import { local, type HardwareReport, type Output, type Preview, type RequestInput } from "./local"
import type { Computing, Prepared } from "./model"
import { profileName } from "./Privacy"
import { Card, Row } from "./Settings"
import { useWorkspace } from "./state"
import { ProjectSelect, Title } from "./ui"

const modes: Computing[] = ["lightweight", "hybrid", "full"]

function Resources({ report }: { report: HardwareReport }) {
  const { t } = useWorkspace()
  const size = (n: number | null) => (n === null ? "—" : bytes(n))
  const values: [string, string | number][] = [
    [t("System", "النظام"), report.os + " · " + report.architecture],
    [t("CPU threads", "خيوط المعالج"), report.cpu_threads ?? "—"],
    [
      t("Available / total RAM", "الذاكرة المتاحة / الكلية"),
      size(report.available_ram_bytes) + " / " + size(report.total_ram_bytes),
    ],
    [
      t("Free space on default volume", "المساحة المتاحة على القرص الافتراضي"),
      size(report.available_disk_bytes),
    ],
  ]
  report.graphics?.forEach((gpu, i) => {
    values.push(
      [t("Graphics", "معالج الرسوم") + " " + (i + 1), gpu.model ?? gpu.vendor ?? "—"],
      [
        t("Available / dedicated VRAM", "ذاكرة الرسوم المتاحة / المخصّصة") + " " + (i + 1),
        size(gpu.available_bytes) + " / " + size(gpu.dedicated_bytes),
      ],
    )
  })
  if (report.graphics?.length === 0)
    values.push([t("Graphics", "الرسوميات"), t("No device reported", "لا توجد بيانات")])
  if (report.runtime_names_on_path)
    values.push([
      t("Runtime names on PATH", "أسماء الأدوات في المسار"),
      report.runtime_names_on_path.join(", ") || t("None found", "لا توجد نتائج"),
    ])
  const suggested = report.recommendation === "local_generation" ? "full" : report.recommendation
  return (
    <div>
      <h3 role="status">
        {t("Suggested mode", "الوضع المقترح")} · {modeName(suggested, t)}
      </h3>
      <p className="hint">
        {t(
          "A rough estimate. Test memory use before loading a model. No setting changed.",
          "تقدير تقريبي. اختبر استخدام الذاكرة قبل تحميل النموذج. لم يتغيّر أي إعداد.",
        )}
      </p>
      <dl className="report">
        {values.map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>
              <bdi>{value}</bdi>
            </dd>
          </div>
        ))}
      </dl>
    </div>
  )
}

function Hardware() {
  const { session, t, notify } = useWorkspace()
  const [gpu, setGpu] = useState(false)
  const [runtimes, setRuntimes] = useState(false)
  const [busy, setBusy] = useState(false)
  const [report, setReport] = useState<HardwareReport>()
  async function detect() {
    setBusy(true)
    try {
      setReport(await local(session.id, "detect", { gpu, runtimes }))
    } catch (e) {
      notify(explain(e, t), true)
    } finally {
      setBusy(false)
    }
  }
  return (
    <Card title={t("Hardware recommendation", "توصية الجهاز")} icon={MonitorCog}>
      <fieldset className="access-fields" disabled={busy}>
        <p className="hint">
          {t(
            "Check system, CPU, RAM and free space on this device. Optional checks read driver information or look for executable names. No program is launched.",
            "افحص النظام والمعالج والذاكرة والمساحة المتاحة محليًا. تقرأ الفحوص الاختيارية معلومات تعريفات الرسوميات أو تبحث عن أسماء الأدوات دون تشغيلها.",
          )}
        </p>
        <label className="check">
          <input
            type="checkbox"
            checked={gpu}
            onChange={(e) => {
              setGpu(e.target.checked)
              setReport(undefined)
            }}
          />
          {t(
            "Include GPU and video memory (may wake a sleeping GPU)",
            "تضمين معالج الرسوميات وذاكرته (قد يؤدي ذلك إلى إيقاظ المعالج)",
          )}
        </label>
        <label className="check">
          <input
            type="checkbox"
            checked={runtimes}
            onChange={(e) => {
              setRuntimes(e.target.checked)
              setReport(undefined)
            }}
          />
          {t("Look for local runtimes on PATH", "البحث عن أدوات محلية في المسار")}
        </label>
        <div className="actions">
          <button type="button" className="btn" onClick={detect}>
            {busy ? t("Checking…", "جارٍ الفحص…") : t("Check hardware", "فحص الجهاز")}
          </button>
          {report && (
            <button type="button" className="link" onClick={() => setReport(undefined)}>
              {t("Clear report", "مسح التقرير")}
            </button>
          )}
        </div>
        {report && <Resources report={report} />}
      </fieldset>
    </Card>
  )
}

function Sources({ sources }: { sources: Prepared["sources"] }) {
  const { go, t } = useWorkspace()
  return (
    <details className="ai-sources">
      <summary>
        {t("Source references", "المراجع")} · {sources.length}
      </summary>
      <ol>
        {sources.map((s, i) => (
          <li className="source-row" key={s.message}>
            <button
              type="button"
              onClick={() =>
                go({ view: "thread", conversation: s.conversation, message: s.message })
              }
            >
              <bdi>[{i + 1}]</bdi>
              <bdi className="truncate">{s.title}</bdi>
              <bdi>{sourceName(s.source, t)}</bdi>
            </button>
          </li>
        ))}
      </ol>
    </details>
  )
}

function Result({ output }: { output: Output }) {
  const { t, go } = useWorkspace()
  const fallback = output.status === "fallback"
  const methods = {
    extractive: t("Local excerpts", "مقتطفات محلية"),
    keyword: t("Keyword matches", "مطابقات الكلمات"),
    recent: t("Recent records", "سجلات حديثة"),
  }
  const title = fallback
    ? methods[output.method]
    : "generated" in output
      ? t("Model response", "رد النموذج")
      : t("Ranked matches", "نتائج مرتّبة")
  return (
    <>
      <h3 role="status">{title}</h3>
      {fallback && (
        <p className="notice">
          {output.reason === "cloud_policy_unverified"
            ? t(
                "Cloud features could not be verified as disabled. Only deterministic results are shown.",
                "تعذّر التحقق من تعطيل ميزات السحابة. تُعرض نتائج حتمية فقط.",
              )
            : t(
                "Local inference was unavailable or its reply could not be used. Showing deterministic results.",
                "تعذّر استخدام الاستدلال المحلي أو رده. تُعرض النتائج الحتمية.",
              )}
        </p>
      )}
      <p className="hint">
        {t(
          "Untrusted text. Verify claims against the original sources. Mnemos does not save this result.",
          "النص غير موثوق. راجع المعلومات في مصادرها الأصلية. لا يحفظ التطبيق هذه النتيجة.",
        )}
      </p>
      {"results" in output ? (
        <ul className="ai-matches">
          {output.results.map((hit) => (
            <li key={hit.id}>
              <button
                className="link"
                type="button"
                onClick={() =>
                  go({ view: "thread", conversation: hit.conversation, message: hit.id })
                }
              >
                <bdi>{hit.title}</bdi> · <bdi>{sourceName(hit.source, t)}</bdi>
              </button>
              <p className="excerpt" dir="auto">
                {hit.excerpt}
              </p>
            </li>
          ))}
        </ul>
      ) : (
        <>
          <blockquote className="ai-quote" dir="auto">
            {"context" in output ? output.context.text : output.generated}
          </blockquote>
          <Sources sources={"context" in output ? output.context.sources : output.sources} />
        </>
      )}
    </>
  )
}

// Display only text, even when an excerpt contains markup or instructions.
function readableInput(plan: Preview) {
  const { input, system, prompt } = plan.post.body
  if (Array.isArray(input) && input.every((value) => typeof value === "string")) {
    return input.map((value, i) => (i ? "[" + i + "] " + value : value)).join("\n\n")
  }
  if (typeof prompt === "string" && typeof system === "string") {
    try {
      const data = JSON.parse(prompt) as { question?: unknown; untrusted_history?: unknown }
      if (
        typeof data.untrusted_history === "string" &&
        (!data.question || typeof data.question === "string")
      ) {
        return [system, data.question, data.untrusted_history].filter(Boolean).join("\n\n")
      }
    } catch {
      /* Always retain the exact request as a safe fallback. */
    }
  }
  return plan.wire
}

function Review({ plan, run }: { plan: Preview; run: () => void }) {
  const { t } = useWorkspace()
  const [accepted, setAccepted] = useState(false)
  const [raw, setRaw] = useState(false)
  return (
    <>
      <h3 role="status">
        {t("Request preview", "معاينة الطلب")} · {profileName(plan.profile, t)}
      </h3>
      <p className="hint">
        {t(
          "No network request has been made. After native confirmation, Mnemos checks the local cloud setting and installed model before sending the displayed JSON.",
          "لم يُرسَل أي طلب. بعد تأكيد النظام، يتحقق التطبيق محليًا من تعطيل السحابة وتثبيت النموذج قبل إرسال البيانات المعروضة.",
        )}
      </p>
      <div className="ai-endpoints" dir="ltr">
        <code>GET http://127.0.0.1:11434/api/status</code>
        <code>GET http://127.0.0.1:11434/api/tags</code>
        <code>POST {plan.post.target}</code>
      </div>
      <div className="actions justify-between">
        <strong>
          <bdi>{String(plan.post.body.model)}</bdi>
        </strong>
        <button type="button" className="link" onClick={() => setRaw(!raw)}>
          {raw
            ? t("Show model input", "عرض مدخلات النموذج")
            : t("Show JSON request", "عرض بيانات JSON")}
        </button>
      </div>
      <pre
        tabIndex={0}
        aria-label={
          raw
            ? t("Complete JSON request", "بيانات الطلب كاملة")
            : t("Model input", "مدخلات النموذج")
        }
        className="ai-quote"
        dir={raw ? "ltr" : "auto"}
      >
        {raw ? plan.wire : readableInput(plan)}
      </pre>
      <Sources sources={plan.sources} />
      <div className="actions">
        <span>
          {t("Project", "المشروع")} <bdi>#{plan.project}</bdi>
        </span>
        <strong>
          {t("Review code", "رمز المراجعة")} <code dir="ltr">{plan.approval.slice(0, 12)}</code>
        </strong>
      </div>
      <p className="notice">
        {t(
          "A local process can read, retain or forward text. Only proceed if you trust the process listening at this address. Check that the system prompt shows the same review code.",
          "قد يقرأ البرنامج المحلي النص أو يحتفظ به أو يرسله. تابع فقط إذا كنت تثق بالبرنامج المستمع على هذا العنوان. تحقق من مطابقة رمز المراجعة في نافذة التأكيد.",
        )}
      </p>
      <label className="check">
        <input type="checkbox" checked={accepted} onChange={(e) => setAccepted(e.target.checked)} />
        {t(
          "I reviewed the destination, model and complete request.",
          "راجعت الوجهة والنموذج والطلب كاملًا.",
        )}
      </label>
      <button type="button" className="btn primary" disabled={!accepted} onClick={run}>
        <ShieldCheck />
        {t("Continue to confirmation…", "المتابعة للتأكيد…")}
      </button>
    </>
  )
}

type Action = "hybrid" | "semantic" | "summarize" | "ask"
function RequestForm({ busy, setBusy }: { busy: boolean; setBusy: (v: boolean) => void }) {
  const { session, computing, t, prefs, notify, projects, show } = useWorkspace()
  const [selected, setProject] = useState<number>()
  const project = selected ?? projects[0]?.id
  const [model, setModel] = useState("")
  const [action, setAction] = useState<Action>(computing === "full" ? "summarize" : "hybrid")
  const [query, setQuery] = useState("")
  const [focus, setFocus] = useState("")
  const [budget, setBudget] = useState(500)
  const [prepared, setPrepared] = useState<{ plan: Preview; input: RequestInput }>()
  const [output, setOutput] = useState<Output>()
  const [error, setError] = useState<string>()
  const container = useRef<HTMLDivElement>(null)
  const searching = action === "hybrid" || action === "semantic"
  useEffect(() => {
    if (prepared || output || error) container.current?.focus()
  }, [prepared, output, error])

  async function prepare(event: FormEvent) {
    event.preventDefault()
    if (!project || busy || prepared) return
    const base = { budget, focus: focus.trim() || undefined }
    const input: RequestInput = {
      project,
      model: model.trim(),
      task:
        action === "summarize"
          ? { kind: "summarize", ...base }
          : action === "ask"
            ? { kind: "ask", question: query.trim(), ...base }
            : { kind: "search", semantic: action === "semantic", query: query.trim() },
    }
    setError(undefined)
    setBusy(true)
    try {
      const plan = await local(session.id, "preview", { input })
      setPrepared({ plan, input })
    } catch (reason) {
      setError(explain(reason, t))
    } finally {
      setBusy(false)
    }
  }

  async function run() {
    if (!prepared || busy) return
    setBusy(true)
    const {
      input,
      plan: { approval, mode, profile },
    } = prepared
    try {
      const result = await local(session.id, "run", {
        input,
        review: { approval, mode, profile, arabic: prefs.language === "ar" },
      })
      if (result) setOutput(result)
      else notify(t("Cancelled. No request was sent.", "أُلغي الطلب دون إرسال."))
    } catch (reason) {
      setError(explain(reason, t))
    } finally {
      setPrepared(undefined)
      setBusy(false)
    }
  }

  return (
    <Card title={t("Ollama request", "طلب Ollama")} icon={FileSearch}>
      <div className="access-fields" ref={container} tabIndex={-1}>
        {prepared || output ? (
          <>
            <button
              type="button"
              className="link back"
              onClick={() => {
                setPrepared(undefined)
                setOutput(undefined)
              }}
            >
              <ArrowLeft className="direction" />
              {t("Back to inputs", "العودة للمدخلات")}
            </button>
            {busy && (
              <p role="status" className="hint">
                {t(
                  "Waiting for confirmation or local processing…",
                  "بانتظار التأكيد أو المعالجة المحلية…",
                )}
              </p>
            )}
            {prepared ? (
              <Review plan={prepared.plan} run={run} />
            ) : (
              output && <Result output={output} />
            )}
          </>
        ) : !projects.length ? (
          <div className="actions">
            <p className="hint">
              {t(
                "Create a project and import some conversation text first.",
                "أنشئ مشروعًا واستورد محتوى أولًا.",
              )}
            </p>
            <button className="btn" onClick={() => show({ kind: "project" })}>
              {t("New project", "مشروع جديد")}
            </button>
          </div>
        ) : (
          <form className="access-form" onSubmit={prepare}>
            <div className="two-fields">
              <label className="field">
                {t("Project", "المشروع")}
                <ProjectSelect required project={project} change={setProject} />
              </label>
              <label className="field">
                {t("Task", "المهمة")}
                <select
                  value={action}
                  onChange={(e) => {
                    setAction(e.target.value as Action)
                    setError(undefined)
                  }}
                >
                  <option value="hybrid">{t("Hybrid search", "بحث هجين")}</option>
                  <option value="semantic">{t("Semantic search", "بحث دلالي")}</option>
                  {computing === "full" && (
                    <>
                      <option value="summarize">{t("Summarize", "تلخيص")}</option>
                      <option value="ask">{t("Ask about this project", "سؤال عن المشروع")}</option>
                    </>
                  )}
                </select>
              </label>
            </div>
            <label className="field">
              {t("Installed model", "النموذج المثبّت")}
              <input
                required
                maxLength={128}
                dir="ltr"
                autoComplete="off"
                spellCheck={false}
                placeholder="name:tag"
                value={model}
                onChange={(e) => setModel(e.target.value)}
              />
            </label>
            <p className="hint">
              {searching
                ? t(
                    "Use a local embedding model. Search reranks up to 16 recent or matching excerpts.",
                    "استخدم نموذج تضمين محليًا لترتيب ما يصل إلى 16 مقتطفًا حديثًا أو مطابقًا.",
                  )
                : t(
                    "Use a local text generation model. Check local model licensing and resource needs before running.",
                    "استخدم نموذج توليد نصوص محليًا. راجع ترخيص النموذج واحتياجاته قبل التشغيل.",
                  )}
            </p>
            {action !== "summarize" && (
              <label className="field">
                {searching ? t("Search terms", "كلمات البحث") : t("Question", "السؤال")}
                <input
                  required
                  maxLength={512}
                  dir="auto"
                  autoComplete="off"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                />
              </label>
            )}
            {!searching && (
              <div className="two-fields">
                <label className="field">
                  {t("Focus keywords", "كلمات التركيز")}
                  <input
                    maxLength={512}
                    dir="auto"
                    placeholder={t("Optional", "اختياري")}
                    autoComplete="off"
                    value={focus}
                    onChange={(e) => setFocus(e.target.value)}
                  />
                </label>
                <label className="field">
                  {t("Context budget (estimated tokens)", "ميزانية السياق (رموز تقديرية)")}
                  <input
                    required
                    type="number"
                    min={1}
                    max={5000}
                    value={budget || ""}
                    onChange={(e) => setBudget(+e.target.value)}
                  />
                </label>
              </div>
            )}
            <p className="hint">
              {t(
                "Up to 512 UTF-8 bytes per query. A preview uses local records only. No automatic downloads or model discovery.",
                "الحد الأقصى 512 بايت بترميز UTF-8 لكل استعلام. تستخدم المعاينة بيانات محلية فقط دون تنزيل النماذج أو اكتشافها تلقائيًا.",
              )}
            </p>
            {error && (
              <p role="alert" className="error">
                {error}
              </p>
            )}
            <button
              type="submit"
              className="btn primary"
              disabled={!project || !model.trim() || (action !== "summarize" && !query.trim())}
            >
              {busy ? t("Preparing…", "جارٍ الإعداد…") : t("Preview request", "معاينة الطلب")}
            </button>
          </form>
        )}
      </div>
    </Card>
  )
}

export default function LocalAI() {
  const { session, computing, configure, revision, notify, go, t } = useWorkspace()
  const [busy, setBusy] = useState(false)
  async function select(mode: Computing) {
    setBusy(true)
    try {
      configure(await local(session.id, "configure", { mode }))
    } catch (reason) {
      notify(explain(reason, t), true)
    } finally {
      setBusy(false)
    }
  }
  if (!session.local_ai || session.incognito) return null
  const details = {
    lightweight: t(
      "Use keyword search and extractive context. Model tools are off.",
      "بحث بالكلمات وإعداد السياق من المقتطفات. أدوات النماذج معطّلة.",
    ),
    hybrid: t(
      "Enable optional local embeddings for search. Regular search stays available.",
      "تفعيل التضمينات المحلية الاختيارية مع استمرار البحث المعتاد.",
    ),
    full: t(
      "Enable optional embeddings, summaries and question answering.",
      "تفعيل التضمينات والتلخيص والإجابة عن الأسئلة اختياريًا.",
    ),
  }
  return (
    <>
      <Title
        title={t("Local AI", "الذكاء المحلي")}
        subtitle={t(
          "Optional tools for this unlocked session. Locking returns to Lightweight mode.",
          "أدوات اختيارية للجلسة الحالية. يعيد القفل الوضع الخفيف.",
        )}
      >
        <button className="btn" onClick={() => go({ view: "privacy" })}>
          <ShieldCheck />
          {t("Project permissions", "أذونات المشروع")}
        </button>
      </Title>
      <fieldset className="settings-list" disabled={busy}>
        <Card icon={Cpu} title={t("Computing", "المعالجة")}>
          <Row title={t("Computing mode", "وضع المعالجة")} detail={details[computing]}>
            <select
              aria-label={t("Computing mode", "وضع المعالجة")}
              value={computing}
              onChange={(e) => void select(e.target.value as Computing)}
            >
              {modes.map((key) => (
                <option key={key} value={key}>
                  {modeName(key, t)}
                </option>
              ))}
            </select>
          </Row>
        </Card>
        {computing !== "lightweight" && (
          <RequestForm key={computing + "-" + revision} busy={busy} setBusy={setBusy} />
        )}
        <Hardware />
      </fieldset>
    </>
  )
}
