import { useState, type ReactNode } from "react"
import {
  Archive,
  ArchiveRestore,
  CheckCircle2,
  Database,
  Download,
  EyeOff,
  FileJson,
  FolderLock,
  Keyboard,
  LockKeyhole,
  ShieldCheck,
  SlidersHorizontal,
  type LucideIcon,
} from "lucide-react"
import { bytes, date } from "./format"
import { explain, operate, transfer } from "./ipc"
import type { Preferences } from "./model"
import { useWorkspace } from "./state"
import { Empty, Title } from "./ui"

function Card({
  icon: Icon,
  title,
  children,
}: {
  icon: LucideIcon
  title: string
  children: ReactNode
}) {
  return (
    <section className="panel options-panel">
      <h2>
        <Icon />
        {title}
      </h2>
      {children}
    </section>
  )
}
function Row({
  title,
  detail,
  children,
}: {
  title: string
  detail?: string
  children?: ReactNode
}) {
  return (
    <div className="option-row">
      <div className="min-w-0 grow">
        <h3>{title}</h3>
        {detail && <p className="muted">{detail}</p>}
      </div>
      {children}
    </div>
  )
}

export function Settings() {
  const { session, prefs, settings, t, notify, go } = useWorkspace()
  const [busy, setBusy] = useState(false)
  async function update(values: Partial<Preferences>) {
    setBusy(true)
    try {
      await settings({ ...prefs, ...values })
    } catch (reason) {
      notify(explain(reason, t), true)
    } finally {
      setBusy(false)
    }
  }
  const shortcut = navigator.platform.includes("Mac") ? "⌘" : "Ctrl "
  return (
    <>
      <Title
        title={t("Settings", "الإعدادات")}
        subtitle={
          session.incognito
            ? t(
                "Preferences last for this temporary session.",
                "تنتهي التفضيلات بانتهاء الجلسة المؤقتة.",
              )
            : t(
                "Display and keyboard preferences are saved on this device.",
                "تُحفظ تفضيلات العرض ولوحة المفاتيح على هذا الجهاز.",
              )
        }
      />
      <fieldset className="settings-list" disabled={busy}>
        <Card title={t("Appearance and behavior", "المظهر والسلوك")} icon={SlidersHorizontal}>
          <Row title={t("Theme", "المظهر")}>
            <select
              value={prefs.theme}
              aria-label={t("Theme", "المظهر")}
              onChange={(e) => void update({ theme: e.target.value as Preferences["theme"] })}
            >
              <option value="system">{t("Follow system", "النظام")}</option>
              <option value="light">{t("Light", "فاتح")}</option>
              <option value="dark">{t("Dark", "داكن")}</option>
            </select>
          </Row>
          <Row title={t("Language", "اللغة")}>
            <select
              value={prefs.language}
              aria-label={t("Language", "اللغة")}
              onChange={(e) => void update({ language: e.target.value as Preferences["language"] })}
            >
              <option value="en">English</option>
              <option value="ar">العربية</option>
            </select>
          </Row>
          <Row
            title={t("Interaction", "التفاعل")}
            detail={t(
              "Assisted mode offers context suggestions on Overview. Passive mode keeps them hidden.",
              "يعرض الوضع المساعد اقتراحات للسياق في النظرة العامة بينما يخفيها الوضع الصامت.",
            )}
          >
            <select
              value={prefs.interaction}
              aria-label={t("Interaction", "التفاعل")}
              onChange={(e) =>
                void update({ interaction: e.target.value as Preferences["interaction"] })
              }
            >
              <option value="assisted">{t("Assisted", "مساعد")}</option>
              <option value="passive">{t("Passive", "صامت")}</option>
            </select>
          </Row>
          <Row
            title={t("Auto-lock after inactivity", "القفل التلقائي بعد عدم النشاط")}
            detail={t(
              "Locking ends temporary sessions and discards unsaved drafts.",
              "ينهي القفل الجلسات المؤقتة ويتجاهل المسودات غير المحفوظة.",
            )}
          >
            <select
              aria-label={t("Auto-lock", "القفل التلقائي")}
              value={prefs.minutes}
              onChange={(e) => void update({ minutes: +e.target.value })}
            >
              {[1, 5, 10, 15, 30, 60].map((n) => (
                <option key={n} value={n}>
                  {n} {t(n === 1 ? "minute" : "minutes", "دقيقة")}
                </option>
              ))}
            </select>
          </Row>
        </Card>
        <Card title={t("Computing and storage", "المعالجة والتخزين")} icon={Database}>
          <Row
            title={t("Lightweight mode", "الوضع الخفيف")}
            detail={t(
              "Local full-text search and context excerpts work without a model or API key.",
              "يعمل البحث النصي ومقتطفات السياق محليًا دون نموذج أو مفتاح API.",
            )}
          />
          <Row
            title={t("Storage", "التخزين")}
            detail={
              session.incognito
                ? t("In memory until the session ends.", "في الذاكرة حتى انتهاء الجلسة.")
                : t(
                    "Lock to create or open another vault. Each vault has its own location and passphrase.",
                    "اقفل التطبيق لإنشاء أو فتح خزنة أخرى. لكل خزنة موقع وعبارة مرور خاصان.",
                  )
            }
          >
            <bdi className="tag">
              {session.name || (session.incognito ? t("Temporary", "مؤقت") : "Mnemos/memory.vault")}
            </bdi>
          </Row>
          <Row title={t("Clipboard and sharing", "الحافظة والمشاركة")}>
            <button className="btn" onClick={() => go({ view: "privacy" })}>
              <ShieldCheck />
              {t("Privacy", "الخصوصية")}
            </button>
          </Row>
        </Card>
        <Card title={t("Keyboard shortcuts", "اختصارات لوحة المفاتيح")} icon={Keyboard}>
          <Row title={t("Command palette", "قائمة الأوامر")}>
            <select
              dir="ltr"
              aria-label={t("Command shortcut", "اختصار الأوامر")}
              value={prefs.search_key}
              onChange={(e) =>
                void update({ search_key: e.target.value as Preferences["search_key"] })
              }
            >
              {(["k", "j", "f"] as const).map((k) => (
                <option key={k} value={k}>
                  {shortcut}
                  {k.toUpperCase()}
                </option>
              ))}
            </select>
          </Row>
          <Row title={t("Search", "البحث")}>
            <kbd>/</kbd>
          </Row>
          <Row title={t("New project", "مشروع جديد")}>
            <kbd dir="ltr">{shortcut}N</kbd>
          </Row>
          <Row title={t("Import", "استيراد")}>
            <kbd dir="ltr">{shortcut}I</kbd>
          </Row>
          <Row title={t("Settings", "الإعدادات")}>
            <kbd dir="ltr">{shortcut},</kbd>
          </Row>
          <Row title={t("Lock", "قفل")}>
            <kbd dir="ltr">{shortcut}L</kbd>
          </Row>
        </Card>
      </fieldset>
    </>
  )
}

export function Privacy() {
  const { t, session, stats, allowCopy, copyAllowed, lock } = useWorkspace()
  return (
    <>
      <Title
        title={t("Privacy", "الخصوصية")}
        subtitle={t(
          "This workspace has no remote AI or synchronization connection.",
          "لا تتصل مساحة العمل بمزامنة أو ذكاء اصطناعي بعيد.",
        )}
      >
        <button className="btn" onClick={lock}>
          <LockKeyhole />
          {session.incognito ? t("End session", "إنهاء الجلسة") : t("Lock vault", "قفل الخزنة")}
        </button>
      </Title>
      <div className="settings-list">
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
          {!session.incognito && (
            <Row
              title={t("Context sharing", "مشاركة السياق")}
              detail={t(
                "Local only disables the copy button. Manual sharing permits explicit clipboard copies until lock. Other applications may read or retain clipboard contents.",
                "يعطّل الوضع المحلي زر النسخ. تسمح المشاركة اليدوية بالنسخ الصريح حتى القفل. قد تقرأ تطبيقات أخرى محتوى الحافظة أو تحتفظ به.",
              )}
            >
              <select
                aria-label={t("Context sharing", "مشاركة السياق")}
                value={copyAllowed ? "manual" : "local"}
                onChange={(e) => allowCopy(e.target.value === "manual")}
              >
                <option value="local">{t("Local only", "محلي فقط")}</option>
                <option value="manual">{t("Manual sharing", "مشاركة يدوية")}</option>
              </select>
            </Row>
          )}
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
      </div>
    </>
  )
}

export function Backups() {
  const { t, prefs, session, stats, show, refresh, notify, lock } = useWorkspace()
  const [action, setAction] = useState<"backup" | "verify" | null>(null)
  async function run(next: "backup" | "verify") {
    if (action || session.incognito) return
    setAction(next)
    try {
      if (next === "verify") {
        await operate(session.id, "verify", undefined)
        notify(
          t("The current vault passed integrity checks.", "اجتازت الخزنة الحالية فحوص السلامة."),
        )
      } else {
        const result = await transfer(session.id, "backup", undefined)
        if (result) {
          refresh()
          notify(t("Encrypted backup saved", "حُفظت النسخة المشفرة") + " · " + bytes(result.bytes))
        }
      }
    } catch (reason) {
      notify(explain(reason, t), true)
    } finally {
      setAction(null)
    }
  }
  if (session.incognito)
    return (
      <Empty
        icon={EyeOff}
        title={t("Backups are off", "النسخ الاحتياطي معطل")}
        detail={t(
          "Incognito sessions are temporary. Exports and restoration are unavailable.",
          "الجلسات الخفية مؤقتة. التصدير والاستعادة غير متاحين.",
        )}
      />
    )
  return (
    <>
      <Title
        title={t("Backups", "النسخ الاحتياطية")}
        subtitle={t(
          "Preserve the complete vault or export portable conversations.",
          "احتفظ بالخزنة كاملة أو صدّر المحادثات بصيغة محمولة.",
        )}
      />
      <fieldset className="settings-list" disabled={!!action}>
        <Card title={t("Recovery", "الاستعادة")} icon={Archive}>
          <Row
            title={t("Full encrypted snapshot", "نسخة كاملة مشفرة")}
            detail={t(
              "Includes sensitive records and files. Use a new filename. Keep a separate copy of the original passphrase.",
              "تشمل السجلات والملفات الحساسة. اختر اسمًا جديدًا واحتفظ بعبارة المرور الأصلية بشكل منفصل.",
            )}
          >
            <button className="btn primary" onClick={() => void run("backup")}>
              <Download />
              {action === "backup" ? t("Saving…", "جارٍ الحفظ…") : t("Save backup", "حفظ نسخة")}
            </button>
          </Row>
          <Row
            title={t("Last backup recorded", "آخر نسخة مسجلة")}
            detail={
              stats?.last_backup
                ? date(stats.last_backup, prefs.language, true)
                : t("No snapshot recorded in this vault.", "لا توجد نسخة مسجلة في هذه الخزنة.")
            }
          />
          <Row
            title={t("Verify current vault", "فحص الخزنة الحالية")}
            detail={t(
              "Check the active database. Test a backup separately by restoring it into a new vault.",
              "افحص قاعدة البيانات النشطة. اختبر النسخة باستعادتها في خزنة جديدة.",
            )}
          >
            <button className="btn" onClick={() => void run("verify")}>
              <CheckCircle2 />
              {action === "verify" ? t("Checking…", "جارٍ الفحص…") : t("Verify", "فحص")}
            </button>
          </Row>
          <Row
            title={t("Restore into a fresh vault", "استعادة في خزنة جديدة")}
            detail={t(
              "Lock first. Choose Restore, then select the backup and a new location. Enter the original passphrase.",
              "اقفل أولًا ثم اختر استعادة وحدد النسخة وموقعًا جديدًا. أدخل عبارة المرور الأصلية.",
            )}
          >
            <button className="btn" onClick={lock}>
              <ArchiveRestore />
              {t("Lock to restore", "قفل للاستعادة")}
            </button>
          </Row>
        </Card>
        <Card title={t("Data portability", "نقل البيانات")} icon={FileJson}>
          <Row
            title={t("Portable ZIP packages", "حزم ZIP المحمولة")}
            detail={t(
              "Create, check or merge selected projects. Find missing originals and manage split archives.",
              "أنشئ المشاريع المحددة أو افحصها أو ادمجها. اعثر على الملفات الأصلية الناقصة وأدر الأرشيفات المجزّأة.",
            )}
          >
            <button className="btn" onClick={() => show({ kind: "packages" })}>
              <Archive />
              {t("Manage packages", "إدارة الحزم")}
            </button>
          </Row>
          <Row
            title={t("Unencrypted JSON", "ملف JSON غير مشفر")}
            detail={t(
              "Conversation text can include sensitive items. Attachment binaries are excluded.",
              "قد يشمل النص عناصر حساسة. لا تُضمّن المرفقات الثنائية.",
            )}
          >
            <button className="btn" onClick={() => show({ kind: "export" })}>
              <FileJson />
              {t("Export JSON", "تصدير JSON")}
            </button>
          </Row>
        </Card>
      </fieldset>
    </>
  )
}
