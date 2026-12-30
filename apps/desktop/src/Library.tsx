import { useEffect, useRef, useState } from "react"
import {
  ArrowLeft,
  Brain,
  ChevronRight,
  File,
  FileCheck2,
  FileLock2,
  FilePlus2,
  Files,
  FolderInput,
  Import,
  Layers3,
  MessagesSquare,
  Search,
  ShieldAlert,
  Trash2,
  X,
} from "lucide-react"
import { bytes, date, role, sourceName } from "./format"
import type { Conversation, Filters, Message, VaultFile } from "./model"
import { MemoryDetail } from "./Memory"
import { ConversationRows } from "./Overview"
import { useDebounce, useQuery, useWorkspace } from "./state"
import { Empty, Load, Pager, ProjectLabel, ProjectSelect, Sensitive, Title } from "./ui"

const PAGE = 30

function LibraryFilters({ value, change }: { value: Filters; change: (value: Filters) => void }) {
  const { t } = useWorkspace()
  const [source, setSource] = useState(value.source ?? "")
  const typed = useDebounce(source)
  useEffect(() => {
    if (typed.trim() !== (value.source ?? ""))
      change({ ...value, source: typed.trim() || undefined })
  }, [typed])
  const [since, setSince] = useState("")
  return (
    <div className="filters">
      <label className="field">
        {t("Project", "المشروع")}
        <ProjectSelect
          project={value.project}
          all
          change={(project) => change({ ...value, project })}
        />
      </label>
      <label className="field">
        {t("Source", "المصدر")}
        <input
          list="sources"
          dir="auto"
          value={source}
          maxLength={128}
          placeholder={t("All sources", "كل المصادر")}
          onChange={(e) => setSource(e.target.value)}
        />
        <datalist id="sources">
          {["ChatGPT", "Claude", "manual", "file", "Markdown", "JSON"].map((s) => (
            <option key={s}>{s}</option>
          ))}
        </datalist>
      </label>
      <label className="field">
        {t("Updated since", "آخر تحديث منذ")}
        <input
          type="date"
          value={since}
          onChange={(e) => {
            const date = e.target.value
            setSince(date)
            change({
              ...value,
              since: date ? Math.floor(new Date(date + "T00:00:00").getTime() / 1000) : undefined,
            })
          }}
        />
      </label>
      <button
        className="btn"
        disabled={!value.project && !source && !since}
        onClick={() => {
          setSource("")
          setSince("")
          change({})
        }}
      >
        {t("Clear", "مسح")}
      </button>
    </div>
  )
}

export function Conversations({ project }: { project?: number }) {
  const { show, t } = useWorkspace()
  const [filters, setFilters] = useState<Filters>({ project })
  const [offset, setOffset] = useState(0)
  const listing = useQuery("conversations", { ...filters, offset, limit: PAGE + 1 })
  const items = listing.data?.slice(0, PAGE)
  return (
    <>
      <Title
        title={t("Conversations", "المحادثات")}
        subtitle={t(
          "Transcripts and indexed text, most recently updated first.",
          "المحادثات والنصوص المفهرسة، الأحدث أولًا.",
        )}
      >
        <button
          className="btn primary"
          onClick={() => show({ kind: "import", project: filters.project })}
        >
          <Import />
          {t("Import", "استيراد")}
        </button>
      </Title>
      <LibraryFilters
        value={filters}
        change={(next) => {
          setFilters(next)
          setOffset(0)
        }}
      />
      <section className="panel">
        <Load {...listing} />
        {items &&
          (items.length ? (
            <ConversationRows items={items} />
          ) : (
            <Empty
              icon={MessagesSquare}
              title={t("No conversations here", "لا توجد محادثات هنا")}
              detail={t(
                "Import a transcript or try different filters.",
                "استورد محادثة أو جرّب خيارات تصفية أخرى.",
              )}
            />
          ))}
      </section>
      {items && (
        <Pager
          offset={offset}
          previous={PAGE}
          next={!!listing.data && listing.data.length > PAGE}
          count={items.length}
          set={setOffset}
        />
      )}
    </>
  )
}

// Highlight text nodes only. Never interpolate the source or query into HTML.
function Highlight({ text, query }: { text: string; query: string }) {
  function normalize(s: string) {
    return s
      .toLowerCase()
      .replace(/[إأآٱ]/g, "ا")
      .replaceAll("ى", "ي")
      .replace(/[ـ\u064b-\u065f\u0670]/g, "")
  }
  const terms =
    normalize(query)
      .match(/[\p{L}\p{N}]+/gu)
      ?.slice(0, 24) ?? []
  const parts = text.split(/([\p{L}\p{N}\p{M}]+)/gu)
  return parts.map((s, i) =>
    terms.some((term) => normalize(s).startsWith(term)) ? <mark key={i}>{s}</mark> : s,
  )
}

export function SearchView({ project, initial }: { project?: number; initial?: string }) {
  const { t, prefs, go, projects } = useWorkspace()
  const [filters, setFilters] = useState<Filters>({ project })
  const [query, setQuery] = useState(initial ?? "")
  const [offset, setOffset] = useState(0)
  const ready = useDebounce(query.trim())
  const active = ready === query.trim() && /[\p{L}\p{N}]/u.test(ready)
  const matches = useQuery("search", { ...filters, query: ready, offset, limit: PAGE + 1 }, active)
  const hits = matches.data?.slice(0, PAGE)
  return (
    <>
      <Title
        title={t("Search", "البحث")}
        subtitle={t(
          "Find messages and documents in this vault, including sensitive items.",
          "ابحث عن الرسائل والمستندات في هذه الخزنة بما فيها العناصر الحسّاسة.",
        )}
      />
      <div className="search-box large">
        <Search />
        <input
          id="library-search"
          type="search"
          autoFocus
          dir="auto"
          aria-label={t("Search vault", "البحث في الخزنة")}
          placeholder={t(
            "Search messages, files or project aliases…",
            "ابحث في الرسائل والملفات وأسماء المشاريع…",
          )}
          maxLength={256}
          value={query}
          onChange={(e) => {
            setQuery(e.target.value)
            setOffset(0)
          }}
        />
        {query && (
          <button
            className="icon-btn small"
            aria-label={t("Clear search", "مسح البحث")}
            onClick={() => {
              setQuery("")
              setOffset(0)
            }}
          >
            <X />
          </button>
        )}
      </div>
      <LibraryFilters
        value={filters}
        change={(next) => {
          setFilters(next)
          setOffset(0)
        }}
      />
      <Load {...matches} />
      {!query.trim() && (
        <Empty
          icon={Search}
          title={t("Search in English or Arabic", "ابحث بالعربية أو الإنجليزية")}
          detail={t(
            "Enter a word or select a project to search by name.",
            "اكتب كلمة أو اختر مشروعًا للبحث باسمه.",
          )}
        >
          {projects.slice(0, 4).map((p) => (
            <button
              key={p.id}
              className="btn"
              onClick={() => {
                setQuery(p.name)
                setFilters({ project: p.id })
                setOffset(0)
              }}
            >
              <ProjectLabel id={p.id} />
            </button>
          ))}
        </Empty>
      )}
      {query.trim() && !/[\p{L}\p{N}]/u.test(query) && (
        <p className="hint">
          {t("Include at least one letter or number.", "اكتب حرفًا أو رقمًا واحدًا على الأقل.")}
        </p>
      )}
      {hits &&
        (hits.length === 0 ? (
          <Empty
            icon={Search}
            title={t("No matches", "لا توجد نتائج")}
            detail={t(
              "Check the source label or try a shorter phrase.",
              "راجع اسم المصدر أو جرّب عبارة أقصر.",
            )}
          />
        ) : (
          <ul className="panel hits">
            {hits.map((h) => (
              <li key={h.id}>
                <button
                  onClick={() =>
                    go({ view: "thread", conversation: h.conversation, message: h.id })
                  }
                >
                  <span className="flex items-center gap-2">
                    <strong className="truncate" dir="auto">
                      {h.title}
                    </strong>
                    {h.sensitive && <Sensitive />}
                    <span className="grow" />
                    <ProjectLabel id={h.project} />
                  </span>
                  <span className="excerpt" dir="auto">
                    <Highlight text={h.excerpt} query={ready} />
                  </span>
                  <span className="meta">
                    <bdi>{sourceName(h.source, t)}</bdi> · {role(h.role, t)}
                    {h.timestamp !== null && <> · {date(h.timestamp, prefs.language, true)}</>}
                    <span className="grow" />
                    <bdi>#{h.id}</bdi>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        ))}
      {hits && (
        <Pager
          offset={offset}
          previous={PAGE}
          next={!!matches.data && matches.data.length > PAGE}
          count={hits.length}
          set={setOffset}
        />
      )}
    </>
  )
}

function MessageBlock({ message, focus }: { message: Message; focus: boolean }) {
  const { t, prefs } = useWorkspace()
  const ref = useRef<HTMLElement>(null)
  const [expanded, setExpanded] = useState(false)
  useEffect(() => {
    if (focus) ref.current?.scrollIntoView({ block: "center" })
  }, [focus])
  const max = 12000
  const long = message.content.length > max
  return (
    <article ref={ref} className={"message" + (focus ? " focused" : "")}>
      <header>
        <span className={"speaker " + (message.role === "user" ? "violet" : "teal")}>
          {role(message.role, t)}
        </span>
        <bdi className="muted">#{message.id}</bdi>
        <time className="muted">{date(message.timestamp, prefs.language, true)}</time>
      </header>
      <p dir="auto">{long && !expanded ? message.content.slice(0, max) + "…" : message.content}</p>
      {long && (
        <button className="link mt-3" onClick={() => setExpanded((x) => !x)}>
          {expanded ? t("Collapse", "طي") : t("Show entire message", "عرض الرسالة كاملة")}
        </button>
      )}
    </article>
  )
}

function Transcript({
  conversation,
  offset: initial,
  focus,
}: {
  conversation: Conversation
  offset: number
  focus?: number
}) {
  const { go, show, t, prefs } = useWorkspace()
  const [offset, setOffset] = useState(initial)
  const [previous, setPrevious] = useState<number[]>([])
  const listing = useQuery("messages", { conversation: conversation.id, offset, limit: PAGE })
  const messages = listing.data ?? []
  const header = useRef<HTMLDivElement>(null)
  const c = conversation
  return (
    <>
      <div ref={header} />
      <button
        className="link back"
        onClick={() => go({ view: "conversations", project: c.project })}
      >
        <ArrowLeft className="direction" />
        {t("Conversations", "المحادثات")}
      </button>
      <Title
        title={<bdi>{c.title}</bdi>}
        subtitle={
          <span className="meta flex-wrap">
            <ProjectLabel id={c.project} /> · <bdi>{sourceName(c.source, t)}</bdi> · {c.messages}{" "}
            {t("messages", "رسالة")} · {date(c.updated, prefs.language, true)}
            {c.sensitive && <Sensitive />}
          </span>
        }
      >
        <button className="btn" onClick={() => show({ kind: "memory", source: c })}>
          <Brain />
          {t("Save memory", "حفظ ذكرى")}
        </button>
        <button className="btn" onClick={() => show({ kind: "move", conversation: c })}>
          <FolderInput />
          {t("Move", "نقل")}
        </button>
        <button className="btn" onClick={() => show({ kind: "privacy", conversation: c })}>
          <ShieldAlert />
          {c.sensitive ? t("Sensitive", "حسّاس") : t("Mark sensitive", "تحديد كحسّاس")}
        </button>
        {c.file_id ? (
          <button className="btn" onClick={() => go({ view: "files", project: c.project })}>
            <Files />
            {t("Files", "الملفات")}
          </button>
        ) : (
          <button
            className="icon-btn danger-text"
            aria-label={t("Forget conversation", "نسيان المحادثة")}
            title={t("Forget conversation", "نسيان المحادثة")}
            onClick={() => show({ kind: "forget", conversation: c })}
          >
            <Trash2 />
          </button>
        )}
        {!c.sensitive && (
          <button
            className="btn primary"
            onClick={() => go({ view: "context", project: c.project, conversation: c })}
          >
            <Layers3 />
            {t("Build context", "إعداد السياق")}
          </button>
        )}
      </Title>
      {c.sensitive && (
        <p className="hint mb-4">
          {t(
            "Sensitive conversations stay out of prepared context.",
            "تُستبعد المحادثات الحساسة من السياق المُعدّ.",
          )}
        </p>
      )}
      <section className="panel">
        <Load {...listing} />
        {messages.map((m) => (
          <MessageBlock key={m.id} message={m} focus={focus === m.id} />
        ))}
      </section>
      <Pager
        offset={offset}
        count={messages.length}
        next={messages.length > 0 && offset + messages.length < c.messages}
        previous={offset - (previous.at(-1) ?? Math.max(offset - PAGE, 0))}
        set={(next) => {
          setPrevious((p) => (next > offset ? [...p, offset] : p.slice(0, -1)))
          setOffset(next)
          header.current?.scrollIntoView()
        }}
      />
    </>
  )
}

export function Thread({ conversation, message }: { conversation: number; message?: number }) {
  const info = useQuery("conversation", { conversation })
  const position = useQuery("message_position", { conversation, message: message ?? 0 }, !!message)
  if (info.data?.memory) return <MemoryDetail id={conversation} />
  return (
    <>
      <Load {...info} />
      <Load {...position} />
      {info.data && (!message || position.data) && (
        <Transcript conversation={info.data} offset={position.data?.offset ?? 0} focus={message} />
      )}
    </>
  )
}

export function FileStatus({ file }: { file: VaultFile }) {
  const { t } = useWorkspace()
  return (
    <span className="file-status">
      {file.protected ? (
        <>
          <FileLock2 />
          {t("Protected", "محمي")}
        </>
      ) : file.indexed ? (
        <>
          <FileCheck2 />
          {t("Indexed", "مفهرس")}
        </>
      ) : (
        <>
          <File />
          {t("Stored only", "مخزّن فقط")}
        </>
      )}
    </span>
  )
}

export function FilesView({ project: initial }: { project?: number }) {
  const { show, t } = useWorkspace()
  const [project, setProject] = useState(initial)
  const [offset, setOffset] = useState(0)
  const listing = useQuery("files", { project, offset, limit: PAGE + 1 })
  const items = listing.data?.slice(0, PAGE)
  return (
    <>
      <Title
        title={t("Files", "الملفات")}
        subtitle={t("Managed copies and their indexing status.", "النسخ المُدارة وحالة الفهرسة.")}
      >
        <button
          className="btn primary"
          onClick={() => show({ kind: "import", project, file: true })}
        >
          <FilePlus2 />
          {t("Add file", "إضافة ملف")}
        </button>
      </Title>
      <div className="actions mb-5">
        <ProjectSelect
          project={project}
          all
          change={(value) => {
            setProject(value)
            setOffset(0)
          }}
        />
      </div>
      <div className="panel">
        <Load {...listing} />
        {items &&
          (items.length ? (
            <ul className="conversation-rows">
              {items.map((file) => (
                <li key={file.id}>
                  <button className="list-button" onClick={() => show({ kind: "file", file })}>
                    <span className="tile compact blue">
                      <File />
                    </span>
                    <span className="row-label min-w-0 grow">
                      <bdi className="truncate">{file.name}</bdi>
                      <span className="meta">
                        <bdi>{bytes(file.size)}</bdi>
                        <bdi>v{file.version}</bdi>
                        {file.sensitive && <Sensitive />}
                      </span>
                    </span>
                    <ProjectLabel id={file.project} />
                    <FileStatus file={file} />
                    <ChevronRight className="direction arrow" />
                  </button>
                </li>
              ))}
            </ul>
          ) : (
            <Empty
              icon={Files}
              title={t("No files yet", "لا توجد ملفات بعد")}
              detail={t(
                "Import text to index it locally or keep a binary attachment.",
                "استورد نصًا لفهرسته محليًا أو احتفظ بمرفق ثنائي.",
              )}
            />
          ))}
      </div>
      {items && (
        <Pager
          offset={offset}
          count={items.length}
          previous={PAGE}
          next={!!listing.data && listing.data.length > PAGE}
          set={setOffset}
        />
      )}
    </>
  )
}
