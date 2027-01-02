import { invoke } from "@tauri-apps/api/core"
import type {
  Choice,
  Operations,
  Pending,
  Preferences,
  Session,
  Start,
  Transfers,
  Translate,
} from "./model"

export const bootstrap = () => invoke<Start>("startup")
export const choose = (kind: Choice) => invoke<Pending | null>("choose", { kind })
export const unlock = (selection: number, phrase: string, minutes: number) =>
  invoke<Session>("unlock", { selection, phrase, minutes })
export const lock = (id: number) => invoke<void>("lock", { id })
export const activity = (id: number, minutes: number) => invoke<void>("activity", { id, minutes })
export const savePreferences = (id: number, preferences: Preferences) =>
  invoke<void>("save_preferences", { id, preferences })

export function operate<Key extends keyof Operations>(
  id: number,
  op: Key,
  input: Operations[Key][0],
) {
  return invoke<Operations[Key][1]>("operate", { id, request: { op, ...input } })
}

export function transfer<Key extends keyof Transfers>(
  id: number,
  op: Key,
  input: Transfers[Key][0],
) {
  return invoke<Transfers[Key][1] | null>("transfer", { id, request: { op, ...input } })
}

// Never show arbitrary error details from databases, native dialogs or documents.
export function explain(error: unknown, t: Translate) {
  switch (error) {
    case "disabled":
      return t(
        "This tool is unavailable in the current session or computing mode.",
        "هذه الأداة غير متاحة في الجلسة الحالية أو وضع المعالجة المحدد.",
      )
    case "model":
      return t(
        "Use an installed local model in name:tag or namespace/name:tag format. Remote hosts and file paths are unsupported.",
        "استخدم نموذجًا محليًا مثبّتًا بصيغة name:tag أو namespace/name:tag. لا تُقبل المضيفات البعيدة أو مسارات الملفات.",
      )
    case "scope":
      return t(
        "Couldn’t prepare a request. Check project access, eligible text and input limits.",
        "تعذّر إعداد الطلب. تحقّق من أذونات المشروع والنص المؤهل وحدود الإدخال.",
      )
    case "stale":
      return t(
        "Approval no longer matches. Check current permissions and prepare a new preview.",
        "لم تَعُد الموافقة مطابقة. تحقّق من الأذونات الحالية وأعد المعاينة.",
      )
    case "length":
      return t(
        "Use a passphrase of 12–1,024 UTF-8 bytes.",
        "استخدم عبارة مرور من 12 إلى 1024 بايت بترميز UTF-8.",
      )
    case "mismatch":
      return t("The two passphrases must match.", "عبارتا المرور غير متطابقتين.")
    case "unlock":
      return t(
        "Couldn’t unlock. Check the passphrase and file permissions. On Linux and macOS the vault must be owner-only.",
        "تعذّر الفتح. راجع عبارة المرور وأذونات الملف. يجب حصر الوصول بالمالك على لينكس وماك.",
      )
    case "selection":
      return t("Choose the vault again.", "اختر الخزنة مرة أخرى.")
    case "location":
      return t("Select a local file in a folder you can access.", "اختر ملفًا محليًا في مجلد متاح.")
    case "create":
      return t(
        "Couldn’t create this vault. Choose a new filename in a writable folder.",
        "تعذّر إنشاء الخزنة. اختر اسمًا جديدًا في مجلد متاح للكتابة.",
      )
    case "restore":
      return t(
        "Restore failed. Check your passphrase and backup, then choose a new destination.",
        "تعذّرت الاستعادة. راجع النسخة وعبارة المرور ثم اختر وجهة جديدة.",
      )
    case "transfer":
      return t(
        "Couldn’t transfer this file. Check its format, permissions and available space. Choose a new name when saving.",
        "تعذّر نقل الملف. افحص التنسيق والأذونات والمساحة. اختر اسمًا جديدًا عند الحفظ.",
      )
    case "locked":
      return t("Your vault has locked.", "أُغلقت الخزنة.")
    case "settings":
      return t("Couldn’t save these settings.", "تعذّر حفظ الإعدادات.")
    case "duplicate":
      return t(
        "This project name is in use. Edit its aliases from Projects.",
        "اسم المشروع مستخدم. عدّل الأسماء البديلة من المشاريع.",
      )
    case "clipboard":
      return t(
        "Clipboard unavailable. Select the text and copy it manually.",
        "الحافظة غير متاحة. حدّد النص وانسخه يدويًا.",
      )
    case "operation":
      return t(
        "Couldn’t complete the request. Check the input and try again.",
        "تعذّر تنفيذ الطلب. راجع البيانات وحاول مرة أخرى.",
      )
    default:
      return t(
        "Cannot reach the local vault. Reopen Mnemos and try again.",
        "تعذّر الوصول إلى الخزنة المحلية. أعد فتح التطبيق ثم حاول مرة أخرى.",
      )
  }
}
