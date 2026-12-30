import { useState } from "react"
import {
  Archive,
  ArrowLeft,
  ArrowRight,
  Brain,
  Boxes,
  ChevronRight,
  Edit3,
  FilePlus2,
  Files,
  Folder,
  HardDrive,
  Import,
  Layers3,
  MessageSquare,
  MessagesSquare,
  Plus,
  Search,
  Upload,
  type LucideIcon,
} from "lucide-react"
import { bytes, date, projectTone, sourceName } from "./format"
import type { Conversation, Project } from "./model"
import { useQuery, useWorkspace } from "./state"
import { Empty, Load, Pager, ProjectLabel, Sensitive, Title } from "./ui"

export function ConversationRows({
  items,
  hideProject = false,
}: {
  items: Conversation[]
  hideProject?: boolean
}) {
  const { t, prefs, go } = useWorkspace()
  return (
    <ul className="conversation-rows">
      {items.map((c) => (
        <li key={c.id}>
          <button
            className="list-button"
            onClick={() =>
              go(c.memory ? { view: "memory", id: c.id } : { view: "thread", conversation: c.id })
            }
          >
            <span className="tile compact neutral">
              {c.memory ? <Brain /> : c.file_id ? <Files /> : <MessageSquare />}
            </span>
            <span className="row-label min-w-0 grow">
              <span className="flex gap-1.5 items-center">
                <bdi className="truncate">{c.title}</bdi>
                {c.sensitive && <Sensitive />}
              </span>
              <span className="meta">
                <bdi className="truncate">{sourceName(c.source, t)}</bdi>
                <span>·</span>
                <span className="nowrap">
                  {c.messages.toLocaleString(prefs.language)}{" "}
                  {t(c.messages === 1 ? "message" : "messages", "رسالة")}
                </span>
              </span>
            </span>
            {!hideProject && <ProjectLabel id={c.project} />}
            <time className="list-date">{date(c.updated, prefs.language)}</time>
            <ChevronRight className="direction arrow" />
          </button>
        </li>
      ))}
    </ul>
  )
}

function SectionHeader({ title, onClick }: { title: string; onClick?: () => void }) {
  const { t } = useWorkspace()
  return (
    <div className="section-heading">
      <h2>{title}</h2>
      {onClick && (
        <button className="link" onClick={onClick}>
          {t("View all", "عرض الكل")}
          <ArrowRight className="direction" />
        </button>
      )}
    </div>
  )
}

function ProjectRows({ items }: { items: Project[] }) {
  const { go, t } = useWorkspace()
  return (
    <ul className="project-rows">
      {items.map((p) => (
        <li key={p.id}>
          <button className="list-button" onClick={() => go({ view: "projects", project: p.id })}>
            <span className={"tile compact " + projectTone(p.id)}>
              <Folder />
            </span>
            <span className="row-label min-w-0 grow">
              <bdi className="truncate">{p.name}</bdi>
              <span className="meta">
                {p.conversations}{" "}
                {t(p.conversations === 1 ? "conversation" : "conversations", "محادثة")} · {p.files}{" "}
                {t(p.files === 1 ? "file" : "files", "ملف")}
              </span>
            </span>
            <ChevronRight className="direction arrow" />
          </button>
        </li>
      ))}
    </ul>
  )
}

export function Overview() {
  const { t, projects, prefs, stats, go, show, session } = useWorkspace()
  const recent = useQuery("conversations", { limit: 7, offset: 0 })
  const format = (n?: number) => n?.toLocaleString(prefs.language) ?? "—"
  const metrics: [LucideIcon, string, string, string][] = [
    [MessagesSquare, t("Conversations", "المحادثات"), format(stats?.conversations), "violet"],
    [MessageSquare, t("Messages", "الرسائل"), format(stats?.messages), "teal"],
    [Files, t("Files", "الملفات"), format(stats?.files), "blue"],
    [HardDrive, t("Storage", "التخزين"), stats ? bytes(stats.bytes) : "—", "amber"],
  ]
  const hasProjects = projects.length > 0
  const prompt = prefs.interaction === "assisted" && (stats?.conversations ?? 0) > 0
  return (
    <>
      <Title
        title={t("Overview", "نظرة عامة")}
        subtitle={new Intl.DateTimeFormat(prefs.language, {
          weekday: "long",
          month: "long",
          day: "numeric",
          year: "numeric",
        }).format(new Date())}
      >
        <button className="btn" onClick={() => show({ kind: "project" })}>
          <Plus />
          {t("New project", "مشروع جديد")}
        </button>
        <button className="btn primary" onClick={() => show({ kind: "import" })}>
          <Import />
          {t("Import", "استيراد")}
        </button>
      </Title>
      <div className="metrics">
        {metrics.map(([Icon, title, value, tone]) => (
          <div className="metric" key={title}>
            <div className={"tile " + tone}>
              <Icon />
            </div>
            <div className="stat">
              <div className="muted">{title}</div>
              <bdi>{value}</bdi>
            </div>
          </div>
        ))}
      </div>
      <div className="overview-grid">
        <section className="panel recent">
          <SectionHeader
            title={t("Recent conversations", "محادثات حديثة")}
            onClick={() => go({ view: "conversations" })}
          />
          <Load {...recent} />
          {recent.data &&
            (recent.data.length ? (
              <ConversationRows items={recent.data} />
            ) : (
              <Empty
                icon={MessagesSquare}
                title={t("Bring your conversations together", "اجمع محادثاتك في مكان واحد")}
                detail={t(
                  "Paste a transcript or import an export from ChatGPT, Claude or another tool.",
                  "الصق محادثة أو استورد ملفًا مُصدّرًا من ChatGPT أو Claude أو أداة أخرى.",
                )}
              >
                <button className="btn primary" onClick={() => show({ kind: "import" })}>
                  <Upload />
                  {t("Import a conversation", "استيراد محادثة")}
                </button>
              </Empty>
            ))}
        </section>
        <div className="grid gap-5 content-start">
          {prompt && (
            <section className="panel suggestion">
              <div className="tile violet">
                <Layers3 />
              </div>
              <h2>{t("Continue your work", "تابع عملك")}</h2>
              <p>
                {t(
                  "Prepare a short, editable handoff from one project.",
                  "أعدّ سياقًا قصيرًا قابلًا للتعديل من مشروع واحد.",
                )}
              </p>
              <button
                className="link"
                onClick={() => go({ view: "context", project: recent.data?.[0]?.project })}
              >
                {t("Build context", "إعداد السياق")}
                <ArrowRight className="direction" />
              </button>
            </section>
          )}
          <section className="panel">
            <SectionHeader
              title={t("Projects", "المشاريع")}
              onClick={() => go({ view: "projects" })}
            />
            {hasProjects ? (
              <ProjectRows items={projects.slice(0, 3)} />
            ) : (
              <Empty icon={Folder} title={t("Organize by project", "نظّم حسب المشروع")}>
                <button className="btn" onClick={() => show({ kind: "project" })}>
                  <Plus />
                  {t("Create a project", "أنشئ مشروعًا")}
                </button>
              </Empty>
            )}
          </section>
          {!session.incognito && (
            <button
              className="panel backup-link list-button"
              onClick={() => go({ view: "backups" })}
            >
              <Archive />
              <span className="row-label min-w-0 grow">
                {t("Encrypted backup", "نسخة احتياطية مشفرة")}
                <span className="meta">
                  {stats?.last_backup
                    ? date(stats.last_backup, prefs.language, true)
                    : t("No backup recorded", "لا توجد نسخة مسجلة")}
                </span>
              </span>
              <ChevronRight className="direction arrow" />
            </button>
          )}
        </div>
      </div>
    </>
  )
}

function ProjectDetail({ project }: { project: Project }) {
  const { t, go, show, session } = useWorkspace()
  const items = useQuery("conversations", { project: project.id, offset: 0, limit: 8 })
  return (
    <>
      <button className="link back" onClick={() => go({ view: "projects" })}>
        <ArrowLeft className="direction" />
        {t("Projects", "المشاريع")}
      </button>
      <Title
        title={<bdi>{project.name}</bdi>}
        subtitle={
          <>
            {project.conversations} {t("conversations", "محادثة")} · {project.files}{" "}
            {t("files", "ملف")}
          </>
        }
      >
        <button className="btn" onClick={() => show({ kind: "import", project: project.id })}>
          <Import />
          {t("Import", "استيراد")}
        </button>
        <button
          className="btn primary"
          onClick={() => go({ view: "context", project: project.id })}
        >
          <Layers3 />
          {t("Build context", "إعداد السياق")}
        </button>
      </Title>
      <div className="panel aliases">
        <div className="min-w-0 grow">
          <h2>{t("Search aliases", "أسماء البحث البديلة")}</h2>
          <div className="flex flex-wrap gap-2">
            {project.aliases.length ? (
              project.aliases.map((a, i) => (
                <bdi className="tag" key={i}>
                  {a}
                </bdi>
              ))
            ) : (
              <p className="muted">
                {t(
                  "Add alternate project names in any language.",
                  "أضف أسماءً بديلة للمشروع بأي لغة.",
                )}
              </p>
            )}
          </div>
        </div>
        <button className="btn" onClick={() => show({ kind: "project", edit: project })}>
          <Edit3 />
          {t("Edit aliases", "تعديل الأسماء")}
        </button>
      </div>
      <div className="actions project-actions">
        <button className="btn" onClick={() => go({ view: "search", project: project.id })}>
          <Search />
          {t("Search project", "البحث في المشروع")}
        </button>
        <button className="btn" onClick={() => go({ view: "memories", project: project.id })}>
          <Brain />
          {t("Memories", "الذكريات")}
        </button>
        <button className="btn" onClick={() => go({ view: "files", project: project.id })}>
          <Files />
          {t("Project files", "ملفات المشروع")}
        </button>
        <button
          className="btn"
          onClick={() => show({ kind: "import", file: true, project: project.id })}
        >
          <FilePlus2 />
          {t("Add file", "إضافة ملف")}
        </button>
        {!session.incognito && (
          <button className="btn" onClick={() => show({ kind: "packages", project: project.id })}>
            <Archive />
            {t("Portable ZIP", "حزمة ZIP")}
          </button>
        )}
        {!session.incognito && (
          <button className="btn" onClick={() => show({ kind: "export", project: project.id })}>
            <Archive />
            {t("Export JSON", "تصدير JSON")}
          </button>
        )}
      </div>
      <section className="panel">
        <SectionHeader
          title={t("Recent conversations", "محادثات حديثة")}
          onClick={() => go({ view: "conversations", project: project.id })}
        />
        <Load {...items} />
        {items.data &&
          (items.data.length > 0 ? (
            <ConversationRows items={items.data} hideProject />
          ) : (
            <Empty icon={MessagesSquare} title={t("No conversations yet", "لا توجد محادثات بعد")} />
          ))}
      </section>
    </>
  )
}

export function Projects({ project }: { project?: number }) {
  const { t, projects, show } = useWorkspace()
  const selected = projects.find((item) => item.id === project)
  const [query, setQuery] = useState("")
  const [offset, setOffset] = useState(0)
  if (selected) return <ProjectDetail project={selected} />
  const term = query.trim().toLowerCase()
  const filtered = projects.filter((p) =>
    [p.name, ...p.aliases].some((s) => s.toLowerCase().includes(term)),
  )
  const page = filtered.slice(offset, offset + 25)
  return (
    <>
      <Title
        title={t("Projects", "المشاريع")}
        subtitle={t(
          "Group related conversations and files for a focused handoff.",
          "اجمع المحادثات والملفات المرتبطة معًا.",
        )}
      >
        <button className="btn primary" onClick={() => show({ kind: "project" })}>
          <Plus />
          {t("New project", "مشروع جديد")}
        </button>
      </Title>
      <label className="search-box">
        <Search />
        <input
          type="search"
          placeholder={t("Filter by project name or alias", "تصفية بالاسم أو الاسم البديل")}
          aria-label={t("Filter projects", "تصفية المشاريع")}
          dir="auto"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value)
            setOffset(0)
          }}
        />
      </label>
      <section className="panel">
        {page.length ? (
          <ProjectRows items={page} />
        ) : (
          <Empty
            icon={Boxes}
            title={
              query
                ? t("No matching projects", "لا توجد مشاريع مطابقة")
                : t("Create your first project", "أنشئ مشروعك الأول")
            }
          >
            {!query && (
              <button className="btn" onClick={() => show({ kind: "project" })}>
                <Plus />
                {t("Create project", "إنشاء مشروع")}
              </button>
            )}
          </Empty>
        )}
      </section>
      <Pager
        offset={offset}
        count={page.length}
        previous={25}
        next={offset + page.length < filtered.length}
        set={setOffset}
      />
    </>
  )
}
