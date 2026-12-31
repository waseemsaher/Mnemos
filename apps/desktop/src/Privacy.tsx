import { useEffect, useState, type FormEvent } from "react"
import { FolderLock, LockKeyhole, RefreshCw, ShieldCheck, SlidersHorizontal } from "lucide-react"
import { date } from "./format"
import { explain, operate } from "./ipc"
import { memoryNames } from "./Memory"
import { memoryKinds, type Access, type PrivacyReport, type Profile, type Translate } from "./model"
import { Card, Row } from "./Settings"
import { useQuery, useWorkspace } from "./state"
import { Load, Pager, ProjectSelect, Title } from "./ui"

const profiles = ["standard", "private_cloud", "local_only"] as const
const clientPattern = /^[a-zA-Z0-9_.-]{1,60}$/
type Integration = "browser" | "local-ai" | "mcp"
type Apply = (operation: Promise<unknown>) => Promise<void>

export function profileName(profile: Profile, t: Translate) {
  return {
    standard: t("Standard", "قياسي"),
    private_cloud: t("Private cloud", "سحابة خاصة"),
    local_only: t("Local only", "محلي فقط"),
  }[profile]
}

function ProfilePicker({
  report,
  change,
}: {
  report: PrivacyReport
  change: (mode: Profile) => void
}) {
  const { t, stats, allowCopy, copyAllowed } = useWorkspace()
  const [mode, setMode] = useState(report.mode)
  const descriptions = {
    standard: t(
      "Use each integration’s project permissions. No service is connected by selecting this profile.",
      "تُستخدم أذونات المشاريع لكل تكامل. لا يتصل التطبيق بأي خدمة عند اختيار هذا الوضع.",
    ),
    private_cloud: t(
      "New browser imports are marked sensitive. Existing records and provider retention settings stay unchanged.",
      "تُصنّف الواردات الجديدة من المتصفح كبيانات حساسة. لا تتغير السجلات السابقة أو إعدادات الاحتفاظ لدى المزوّد.",
    ),
    local_only: t(
      "Blocks MCP, browser context preparation and desktop clipboard sharing. Local browser search and import still follow project access.",
      "يحظر MCP وإعداد السياق في المتصفح والمشاركة عبر الحافظة. يظل البحث والاستيراد المحليان وفق أذونات المشروع.",
    ),
  }
  return (
    <Card title={t("Vault privacy", "خصوصية الخزنة")} icon={ShieldCheck}>
      <div className="privacy-summary">
        {[
          [t("Conversations", "المحادثات"), stats?.conversations],
          [t("Memories", "الذكريات"), report.memories],
          [t("Sensitive records", "السجلات الحساسة"), report.sensitive],
          [t("Exclusions", "الاستبعادات"), report.exclusions.length],
        ].map(([label, count]) => (
          <div key={label}>
            <strong>{count ?? "—"}</strong>
            <span>{label}</span>
          </div>
        ))}
      </div>
      <Row
        title={t("Confirmed handoffs", "عمليات المشاركة المؤكدة")}
        detail={t(
          "Only drafts you marked as shared count here. Token estimates use UTF-8 bytes and do not reflect provider bills.",
          "يشمل العدد ما أكدت مشاركته فقط. يعتمد تقدير الرموز على بايتات UTF-8 ولا يعكس فاتورة المزوّد.",
        )}
      >
        <span className="muted">
          <bdi>{report.confirmed_handoffs}</bdi>{" "}
          {report.confirmed_handoffs === 1 ? t("draft", "مسودة") : t("drafts", "مسودات")} ·{" "}
          <bdi>{report.confirmed_tokens}</bdi> {t("est. tokens", "رمزًا تقديريًا")}
        </span>
      </Row>
      <Row title={t("Privacy profile", "وضع الخصوصية")} detail={descriptions[mode]}>
        <select
          aria-label={t("Privacy profile", "وضع الخصوصية")}
          value={mode}
          onChange={(e) => setMode(e.target.value as Profile)}
        >
          {profiles.map((key) => (
            <option key={key} value={key}>
              {profileName(key, t)}
            </option>
          ))}
        </select>
      </Row>
      {mode !== report.mode && (
        <div className="policy-change">
          <p className="hint">
            {t(
              "Switching profiles clears desktop copy permission. Existing project grants may become active again.",
              "يؤدي تغيير وضع الخصوصية إلى إلغاء إذن النسخ وقد يعيد تفعيل أذونات المشاريع السابقة.",
            )}
          </p>
          <button className="btn" onClick={() => setMode(report.mode)}>
            {t("Cancel", "إلغاء")}
          </button>
          <button className="btn primary" onClick={() => change(mode)}>
            {t("Apply profile", "تطبيق الوضع")}
          </button>
        </div>
      )}
      <Row
        title={t("Desktop clipboard", "حافظة سطح المكتب")}
        detail={t(
          "Allow reviewed copies until lock. Other apps can read or retain clipboard contents.",
          "السماح بنسخ المعاينات المراجَعة حتى القفل. قد تقرأ تطبيقات أخرى الحافظة أو تحتفظ بمحتوياتها.",
        )}
      >
        <select
          aria-label={t("Desktop clipboard", "حافظة سطح المكتب")}
          disabled={report.mode === "local_only" || stats?.privacy !== report.mode}
          value={copyAllowed ? "manual" : "off"}
          onChange={(e) => allowCopy(e.target.value === "manual")}
        >
          <option value="off">{t("Off", "معطّل")}</option>
          <option value="manual">{t("Manual sharing", "مشاركة يدوية")}</option>
        </select>
      </Row>
    </Card>
  )
}

// Update the displayed state once at expiry. The core checks the deadline on every request.
function useExpired(expires?: number | null) {
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    if (!expires || expires * 1000 <= now) return
    const timer = window.setTimeout(
      () => setNow(Date.now()),
      Math.min(2_000_000_000, Math.max(0, expires * 1000 - Date.now() + 10)),
    )
    return () => clearTimeout(timer)
  }, [expires, now])
  return !!expires && expires * 1000 <= now
}

function Grants({
  client,
  project,
  report,
  apply,
}: {
  client: string
  project: number
  report: PrivacyReport
  apply: Apply
}) {
  const { session, t, prefs } = useWorkspace()
  const mcp = client.startsWith("mcp:")
  const grant = report.permissions.find((g) => g.project === project && g.client === client)
  const expired = useExpired(grant?.expires)
  const initial: Access = client === "browser" ? "write" : client === "local-ai" ? "read" : "deny"
  const access = expired ? "deny" : (grant?.access ?? initial)
  const [choice, setChoice] = useState<Access>("deny")
  const [minutes, setMinutes] = useState(60)
  const [permanent, setPermanent] = useState(false)
  const authorizing = choice === "read" || choice === "write"
  const held = report.mode === "local_only" && mcp
  const labels: Record<Access, string> = {
    deny: t("Deny", "رفض"),
    ask: t("Ask first", "اسأل أولًا"),
    read: t("Read only", "قراءة فقط"),
    write: mcp ? t("Read and propose", "قراءة واقتراح") : t("Read and import", "قراءة واستيراد"),
  }
  function submit(e: FormEvent) {
    e.preventDefault()
    if (held && authorizing) return
    void apply(
      operate(session.id, "permit", {
        project,
        client,
        access: choice,
        minutes: authorizing && (mcp || !permanent) ? minutes : undefined,
      }),
    )
  }
  return (
    <>
      <div className="current-access">
        <div>
          <span className="muted">{t("Current access", "الإذن الحالي")}</span>
          <strong data-testid="access">{labels[access]}</strong>
        </div>
        <span className="tag">
          {!grant
            ? t("Default", "افتراضي")
            : expired
              ? t("Expired", "منتهي")
              : grant.expires
                ? date(grant.expires, prefs.language, true)
                : t("Until changed", "حتى التغيير")}
        </span>
      </div>
      {held && (
        <p className="notice">
          {t(
            "Local only blocks all MCP requests while this profile is active.",
            "يحظر الوضع المحلي جميع طلبات MCP أثناء تفعيله.",
          )}
        </p>
      )}
      <form onSubmit={submit} className="access-form">
        <div className="two-fields">
          <label className="field">
            {t("New permission", "الإذن الجديد")}
            <select
              value={choice}
              onChange={(e) => {
                setChoice(e.target.value as Access)
                setPermanent(false)
              }}
            >
              {(["deny", "ask", "read", "write"] as const)
                .filter((a) => !(a === "write" && client === "local-ai"))
                .map((a) => (
                  <option key={a} value={a} disabled={held && (a === "read" || a === "write")}>
                    {labels[a]}
                  </option>
                ))}
            </select>
          </label>
          {authorizing && (
            <label className="field">
              {t("Duration in minutes", "المدة بالدقائق")}
              <input
                type="number"
                min={1}
                max={43200}
                required
                disabled={permanent}
                value={minutes || ""}
                onChange={(e) => setMinutes(+e.target.value)}
              />
            </label>
          )}
        </div>
        {authorizing && !mcp && (
          <label className="check">
            <input
              type="checkbox"
              checked={permanent}
              onChange={(e) => setPermanent(e.target.checked)}
            />
            {t("Keep this permission until I change it", "الإبقاء على هذا الإذن حتى أغيّره")}
          </label>
        )}
        <p className="hint">
          {choice === "ask"
            ? t(
                "The integration stays blocked until you approve a new grant here. No prompt is sent.",
                "يبقى التكامل محظورًا إلى أن تمنحه إذنًا جديدًا هنا. لن تُرسل مطالبة.",
              )
            : choice === "deny"
              ? t(
                  "Deny immediately blocks new requests from this client for this project.",
                  "يمنع الرفض فورًا الطلبات الجديدة من هذا العميل لهذا المشروع.",
                )
              : choice === "write" && mcp
                ? t(
                    "Proposals are saved as sensitive suggestions. Only grant access to a trusted client.",
                    "تُحفظ الاقتراحات كبيانات حساسة. امنح الإذن لعميل موثوق فقط.",
                  )
                : t(
                    "Grants apply to eligible content. Expired permissions deny access until renewed.",
                    "تشمل الأذونات المحتوى المؤهل فقط. يُمنع الوصول عند انتهاء الإذن حتى تجديده.",
                  )}
        </p>
        <button className="btn primary" type="submit" disabled={held && authorizing}>
          {t("Save permission", "حفظ الإذن")}
        </button>
      </form>
    </>
  )
}

function Exclusions({
  client,
  project,
  report,
  apply,
}: {
  client: string
  project: number
  report: PrivacyReport
  apply: Apply
}) {
  const { session, t } = useWorkspace()
  const [scope, setScope] = useState<"category" | "item">("category")
  const [kind, setKind] = useState("conversation")
  const [offset, setOffset] = useState(0)
  const [item, setItem] = useState(0)
  const items = useQuery("conversations", { project, limit: 21, offset }, scope === "item")
  const list = items.data?.slice(0, 20) ?? []
  const blocked = report.exclusions.filter((e) => e.project === project && e.client === client)
  const titles: Record<string, string> = {
    ...memoryNames(t),
    memory: t("All memories", "جميع الذكريات"),
    conversation: t("Conversations", "المحادثات"),
    attachment: t("Indexed files", "الملفات المفهرسة"),
  }
  const selected = scope === "item" ? list.find((c) => c.id === item) : undefined
  const excluded = blocked.some((e) =>
    scope === "category" ? e.kind === kind : e.conversation === item,
  )
  function toggle() {
    if (scope === "item" && !selected) return
    void apply(
      operate(session.id, "exclude", {
        client,
        project,
        kind: scope === "category" ? kind : undefined,
        conversation: selected?.id,
        blocked: !excluded,
      }),
    )
  }
  return (
    <div className="exclusions">
      <h3>
        {t("Retrieval exclusions", "استبعادات الاسترجاع")} · {blocked.length}
      </h3>
      <p className="hint">
        {t(
          "Hide records from this client. Lifting an exclusion preserves other restrictions and sensitivity.",
          "أخفِ سجلات عن هذا العميل. رفع الاستبعاد يُبقي القيود الأخرى وتصنيف الحساسية.",
        )}
      </p>
      <div className="two-fields">
        <label className="field">
          {t("Exclude by", "الاستبعاد حسب")}
          <select value={scope} onChange={(e) => setScope(e.target.value as "category" | "item")}>
            <option value="category">{t("Category", "الفئة")}</option>
            <option value="item">{t("Individual record", "سجل محدد")}</option>
          </select>
        </label>
        {scope === "category" ? (
          <label className="field">
            {t("Category", "الفئة")}
            <select value={kind} onChange={(e) => setKind(e.target.value)}>
              {["conversation", "attachment", "memory", ...memoryKinds].map((key) => (
                <option key={key} value={key}>
                  {titles[key]}
                  {blocked.some((e) => e.kind === key) ? " · " + t("Excluded", "مستبعد") : ""}
                </option>
              ))}
            </select>
          </label>
        ) : (
          <label className="field">
            {t("Record", "السجل")}
            <select value={item || ""} onChange={(e) => setItem(+e.target.value)}>
              <option value="" disabled>
                {t("Choose a record", "اختر سجلًا")}
              </option>
              {list.map((c) => (
                <option key={c.id} value={c.id} dir="auto">
                  #{c.id} · {c.title}
                  {blocked.some((e) => e.conversation === c.id)
                    ? " · " + t("Excluded", "مستبعد")
                    : ""}
                </option>
              ))}
            </select>
          </label>
        )}
      </div>
      {scope === "item" && (
        <>
          <Load pending={items.pending} error={items.error} />
          <Pager
            offset={offset}
            count={list.length}
            next={(items.data?.length ?? 0) > 20}
            previous={20}
            set={(n) => {
              setOffset(n)
              setItem(0)
            }}
          />
        </>
      )}
      <button className="btn" disabled={scope === "item" && !selected} onClick={toggle}>
        {excluded
          ? t("Remove exclusion", "إزالة الاستبعاد")
          : t("Exclude from retrieval", "استبعاد من الاسترجاع")}
      </button>
    </div>
  )
}

function ProjectRules({ report, apply }: { report: PrivacyReport; apply: Apply }) {
  const { t, projects, show } = useWorkspace()
  const [selected, setSelected] = useState<number>()
  const [integration, setIntegration] = useState<Integration>("browser")
  const [suffix, setSuffix] = useState("")
  const project = selected ?? projects[0]?.id
  const clients = new Set(
    [...report.permissions, ...report.exclusions]
      .filter((r) => r.project === project && r.client.startsWith("mcp:"))
      .map((r) => r.client.slice(4)),
  )
  const client =
    integration === "mcp" ? (clientPattern.test(suffix) ? "mcp:" + suffix : null) : integration
  return (
    <Card title={t("Project access", "الوصول إلى المشروع")} icon={SlidersHorizontal}>
      {projects.length === 0 ? (
        <Row title={t("Add a project first", "أضف مشروعًا أولًا")}>
          <button className="btn" onClick={() => show({ kind: "project" })}>
            {t("New project", "مشروع جديد")}
          </button>
        </Row>
      ) : (
        <div className="access-fields">
          <div className="two-fields">
            <label className="field">
              {t("Project", "المشروع")}
              <ProjectSelect
                project={project}
                change={(id) => {
                  setSelected(id)
                  setSuffix("")
                }}
              />
            </label>
            <label className="field">
              {t("Integration", "التكامل")}
              <select
                value={integration}
                onChange={(e) => setIntegration(e.target.value as Integration)}
              >
                <option value="browser">{t("Browser extension", "إضافة المتصفح")}</option>
                <option value="local-ai">{t("Local AI", "الذكاء المحلي")}</option>
                <option value="mcp">{t("MCP client", "عميل MCP")}</option>
              </select>
            </label>
          </div>
          {integration === "mcp" && (
            <>
              <label className="field">
                {t("MCP client name", "اسم عميل MCP")}
                <input
                  aria-describedby="name-help"
                  aria-invalid={suffix !== "" && !client}
                  dir="ltr"
                  spellCheck={false}
                  autoComplete="off"
                  value={suffix}
                  maxLength={60}
                  onChange={(e) => setSuffix(e.target.value)}
                  placeholder="workbench"
                />
              </label>
              <p className="hint" id="name-help">
                {t(
                  "Use the configured client label without the mcp: prefix. Choose up to 60 letters A–Z or a–z, digits, dots, underscores or hyphens.",
                  "استخدم الاسم المُعدّ للعميل دون البادئة mcp: حتى 60 حرفًا إنجليزيًا أو رقمًا أو نقطة أو شرطة أو شرطة سفلية.",
                )}
              </p>
              {clients.size > 0 && (
                <div className="actions">
                  <span className="muted">{t("Configured clients", "العملاء المسجلون")}</span>
                  {[...clients].map((name) => (
                    <button
                      className="btn compact"
                      type="button"
                      key={name}
                      onClick={() => setSuffix(name)}
                    >
                      <bdi>{name}</bdi>
                    </button>
                  ))}
                </div>
              )}
            </>
          )}
          {project && client && (
            <>
              <Grants
                key={JSON.stringify([
                  project,
                  client,
                  report.mode,
                  report.permissions.find((g) => g.project === project && g.client === client),
                ])}
                report={report}
                apply={apply}
                client={client}
                project={project}
              />
              <Exclusions
                key={JSON.stringify([project, client])}
                report={report}
                apply={apply}
                client={client}
                project={project}
              />
            </>
          )}
        </div>
      )}
    </Card>
  )
}

export function Privacy() {
  const { t, session, stats, allowCopy, lock, notify, refresh, revision } = useWorkspace()
  const [report, setReport] = useState<PrivacyReport>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<unknown>()
  useEffect(() => {
    if (session.incognito) return
    let active = true
    setError(undefined)
    setBusy(true)
    operate(session.id, "privacy", {})
      .then(
        (value) => {
          if (active) setReport(value)
        },
        (reason) => {
          if (active) setError(reason)
        },
      )
      .finally(() => {
        if (active) setBusy(false)
      })
    return () => {
      active = false
    }
  }, [session.id, session.incognito, revision])
  async function apply(operation: Promise<unknown>) {
    setBusy(true)
    try {
      await operation
      setReport(await operate(session.id, "privacy", {}))
      notify(t("Permissions updated", "حُدِّثت الأذونات"))
    } catch (reason) {
      notify(explain(reason, t), true)
      refresh()
    } finally {
      setBusy(false)
    }
  }
  async function change(mode: Profile) {
    setBusy(true)
    allowCopy(false)
    try {
      setReport(await operate(session.id, "privacy", { mode }))
      notify(t("Privacy profile updated", "حُدِّث وضع الخصوصية"))
      refresh()
    } catch (reason) {
      notify(explain(reason, t), true)
    } finally {
      setBusy(false)
    }
  }
  return (
    <>
      <Title
        title={t("Privacy", "الخصوصية")}
        subtitle={t(
          "Choose what trusted integrations can use in this vault.",
          "حدّد ما يمكن للتكاملات الموثوقة استخدامه من هذه الخزنة.",
        )}
      >
        {!session.incognito && (
          <button className="btn" disabled={busy} onClick={refresh}>
            <RefreshCw />
            {t("Refresh", "تحديث")}
          </button>
        )}
        <button className="btn" onClick={lock}>
          <LockKeyhole />
          {session.incognito ? t("End session", "إنهاء الجلسة") : t("Lock vault", "قفل الخزنة")}
        </button>
      </Title>
      <fieldset className="settings-list" disabled={busy}>
        {!session.incognito && (
          <>
            <Load pending={busy && !report} error={error} />
            {report && !error && (
              <>
                <ProfilePicker
                  key={report.mode}
                  report={report}
                  change={(mode) => void change(mode)}
                />
                <ProjectRules report={report} apply={apply} />
              </>
            )}
          </>
        )}
        <Card title={t("Current session", "الجلسة الحالية")} icon={ShieldCheck}>
          <Row
            title={
              session.incognito ? t("Incognito", "تصفّح خفي") : t("Encrypted vault", "خزنة مشفرة")
            }
            detail={
              session.incognito
                ? t(
                    "This separate, in-memory workspace is discarded on lock or close. Backup, export and clipboard integration are off.",
                    "تُحذف مساحة العمل المؤقتة المنفصلة من الذاكرة عند القفل أو الإغلاق. النسخ الاحتياطي والتصدير والحافظة معطلة.",
                  )
                : t(
                    "This vault uses SQLCipher. Use a separate vault for another account or workplace.",
                    "تستخدم الخزنة SQLCipher. استخدم خزنة منفصلة لحساب آخر أو للعمل.",
                  )
            }
          >
            <span className="tag">
              {stats?.conversations ?? "—"} {t("conversations", "محادثة")}
            </span>
          </Row>
          <Row
            title={t("Sensitive items", "العناصر الحساسة")}
            detail={t(
              "Sensitive conversations remain searchable in the vault. Context preparation excludes them. Basic pattern checks can miss secrets. Review every preview and export.",
              "تبقى المحادثات الحساسة متاحة للبحث في الخزنة وتُستبعد من السياق. قد تفوت آليات الكشف بعض الأسرار. راجع كل معاينة وتصدير.",
            )}
          />
          <Row
            title={t("External services", "الخدمات الخارجية")}
            detail={t(
              "Mnemos cannot change provider history, training, retention or the network activity of other apps.",
              "لا يمكن للتطبيق التحكم في سجل المزوّد والتدريب والاحتفاظ بالبيانات أو نشاط الشبكة لتطبيقات أخرى.",
            )}
          />
        </Card>
        <Card title={t("Your data", "بياناتك")} icon={FolderLock}>
          <Row
            title={t("Account boundaries", "حدود الحسابات")}
            detail={t(
              "Open one vault at a time. Projects in the same vault share an access boundary.",
              "افتح خزنة واحدة كل مرة. تشترك المشاريع داخل الخزنة نفسها في حدود الوصول.",
            )}
          />
          <Row
            title={t("Forget an item", "نسيان عنصر")}
            detail={t(
              "Open a conversation or file to remove it and its local index. Existing backups, exports, clipboard history and provider copies remain separate.",
              "افتح المحادثة أو الملف لإزالته مع فهرسه المحلي. تبقى النسخ الاحتياطية والصادرات وسجل الحافظة ونسخ المزوّد منفصلة.",
            )}
          />
          {!session.incognito && (
            <Row
              title={t("Incognito", "تصفّح خفي")}
              detail={t(
                "Lock the vault and choose an incognito session from the welcome screen. Existing vaults stay closed.",
                "اقفل الخزنة واختر الجلسة الخفية من شاشة الترحيب. تبقى الخزن الأخرى مغلقة.",
              )}
            />
          )}
        </Card>
      </fieldset>
    </>
  )
}
