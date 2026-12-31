import type { Computing, Translate } from "./model"

export function tokens(text: string) {
  return Math.ceil(new TextEncoder().encode(text).length / 3)
}

export function bytes(n: number) {
  const units = ["B", "KiB", "MiB", "GiB", "TiB"]
  const i = Math.max(0, Math.min(units.length - 1, Math.floor(Math.log2(Math.max(1, n)) / 10)))
  return `${+(n / 1024 ** i).toFixed(1)} ${units[i]}`
}

export function date(unix: number | null, lang: string, time = false) {
  if (unix === null) return "—"
  const d = new Date(unix * 1000)
  if (Number.isNaN(+d)) return "—"
  const today = new Date()
  return new Intl.DateTimeFormat(lang, {
    month: "short",
    day: "numeric",
    year: today.getFullYear() === d.getFullYear() ? undefined : "numeric",
    hour: time ? "numeric" : undefined,
    minute: time ? "2-digit" : undefined,
  }).format(d)
}

export function projectTone(id: number) {
  return ["violet", "teal", "amber", "blue", "rose"][(id - 1) % 5] ?? "violet"
}

export function role(name: string, t: Translate) {
  switch (name.toLowerCase()) {
    case "assistant":
      return t("Assistant", "المساعد")
    case "user":
      return t("You", "أنت")
    case "system":
      return t("System", "النظام")
    case "unknown":
      return t("Unattributed", "بدون نسبة")
    case "tool":
      return t("Tool", "أداة")
    case "document":
      return t("Document", "مستند")
    default:
      return name
  }
}

export function sourceName(source: string, t: Translate) {
  switch (source.toLowerCase()) {
    case "chatgpt":
      return "ChatGPT"
    case "claude":
      return "Claude"
    case "manual":
      return t("Manual", "يدوي")
    case "transcript":
      return t("Timestamped chat", "محادثة مؤرّخة")
    case "file":
      return t("File", "ملف")
    case "text":
    case "txt":
      return t("Text", "نص")
    case "md":
    case "markdown":
      return "Markdown"
    case "json":
      return "JSON"
    case "jsonl":
      return "JSONL"
    default:
      return source
  }
}

export function modeName(mode: Computing, t: Translate) {
  return {
    lightweight: t("Lightweight", "خفيف"),
    hybrid: t("Hybrid", "هجين"),
    full: t("Full local AI", "ذكاء محلي كامل"),
  }[mode]
}
