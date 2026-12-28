import { createContext, useContext } from "react"
import type { Exercise, HistoryRow, Options, SimulatorProfile } from "./types"
import { rollingOptions } from "./rollingConfig"
import ru from "./locales/ru.json"
import en from "./locales/en.json"
import es from "./locales/es.json"
import fr from "./locales/fr.json"
import de from "./locales/de.json"

export const languages = { ru: "Русский", en: "English", es: "Español", fr: "Français", de: "Deutsch" }
type Language = keyof typeof languages
const dictionaries: Record<Language, typeof ru> = { ru, en, es, fr, de }

export function isLanguage(value: unknown): value is Language {
  return typeof value === "string" && Object.hasOwn(languages, value)
}

function fill(template: string, values: Record<string, string | number>) {
  return template.replace(/\{([^}]+)\}/g, (_, key) => String(values[key]))
}

export function textFor(language?: string | null) {
  const preferred = navigator.language.split("-")[0]
  const code = isLanguage(language) ? language : isLanguage(preferred) ? preferred : "en"
  const t = dictionaries[code]
  const number = new Intl.NumberFormat(code, { maximumFractionDigits: 2 }).format
  const decimals = [1, 2].map(
    (n) =>
      new Intl.NumberFormat(code, {
        minimumFractionDigits: n,
        maximumFractionDigits: n,
      }).format,
  )
  const fixed = (n: number, precision: 1 | 2 = 1) => decimals[precision - 1](n)
  const percent = new Intl.NumberFormat(code, { style: "percent", maximumFractionDigits: 0 }).format
  const precise = new Intl.NumberFormat(code, { style: "percent", maximumFractionDigits: 1 }).format
  const pressure = (value: number) => precise(Math.round((value + Number.EPSILON) * 1000) / 1000)
  const pp = (v: number) => fixed(100 * v) + " " + t.points
  const date = new Intl.DateTimeFormat(code, { day: "numeric", month: "short", year: "numeric" })
  const time = new Intl.DateTimeFormat(code, { hour: "2-digit", minute: "2-digit" })
  const duration = (p: Exercise, o: Options) => {
    if (p.group === "rollingStart") {
      const { approach, hold_min, hold_max, sprint } = rollingOptions(o)
      const minimum = number(approach + hold_min + sprint)
      return minimum + (hold_max > hold_min ? "–" + number(approach + hold_max + sprint) : "") + " " + t.sec
    }
    const seconds = p.phases.reduce((v, phase) => v + phase.seconds, 0)
    if (p.id === "acc-hold-variable" && o.mode !== "drill") {
      const base = (seconds - p.phases[1].seconds) / o.tempo
      return number(base + 0.5) + "–" + number(base + 2) + " " + t.sec
    }
    return number(seconds / o.tempo) + " " + t.sec
  }

  function exercise(ex: Exercise, drill: number | null = null, fallback?: Exercise["label_values"]) {
    const labels = t.exercises[ex.id as keyof typeof t.exercises]
    if (!labels) return ex
    // Older history entries predate label_values. Keep their recorded curves and times.
    const values = ex.label_values ?? fallback ?? {}
    const label = (template: string) =>
      template.replace(/\{([^}]+)\}/g, (token, key) => (values[key] == null ? token : pressure(values[key])))
    return {
      ...ex,
      name: label(labels.name),
      hint: label(labels.hint),
      phases: ex.phases.map((p, i) => ({
        ...p,
        name: label(labels.phases[drill ?? i] ?? p.name),
      })),
    }
  }

  function simulator(p: SimulatorProfile) {
    return {
      ...p,
      ...t.simulators[p.id as keyof typeof t.simulators],
      ...(p.id === "universal" ? { game: "base", name: t.universal } : {}),
    }
  }
  function message(value: string | null) {
    if (!value) return ""
    const [key, ...details] = value.split("|")
    if (!Object.hasOwn(t.errors, key)) return value
    const detail = details.join("|")
    return t.errors[key as keyof typeof t.errors] + (detail ? " · " + detail : "")
  }
  const issues: Record<string, string> = t.issues
  const tips: Record<string, string> = t.tips
  const families: Record<string, string> = t.families
  return {
    ...t,
    code,
    number,
    fixed,
    percent,
    pressure,
    pp,
    duration,
    exercise,
    simulator,
    message,
    issues,
    tips,
    families,
    date: (r: HistoryRow) => date.format(r.stamp * 1000),
    time: (r: HistoryRow) => time.format(r.stamp * 1000),
    checked: (iso: string) => date.format(new Date(iso + "T00:00:00")),
    seconds: (n: number) => fixed(n, 2) + " " + t.sec,
    averageRule: (max: number) => fill(t.rolling.averageRule, { n: number(max) + " " + t.rolling.kmh }),
    width: (o: Options) => "±" + number(o.tolerance * 100) + " " + t.points,
    variantLabel: (p: Exercise, variants: Exercise[], o: Options) =>
      variants.some((v) => v.id !== p.id && v.name === p.name) ? p.name + " · " + duration(p, o) : p.name,
    streakText: (n: number) => fill(t.streakTemplate, { n }),
    spreadHint: (n: number) => fill(t.spreadTemplate, { n }),
    problemCount: (issue: string, n: number, total: number) => fill(t.problemTemplate, { issue, n, total }),
    endCorrection: (delta: number) => fill(delta > 0 ? t.reduce : t.increase, { n: pp(Math.abs(delta)) }),
    warmupStats: (n: number, total: number, attempts: number) =>
      fill(t.warmupTemplate, { n, total, attempts }),
  }
}
export type Texts = ReturnType<typeof textFor>
export const TextContext = createContext(textFor("en"))
export const useText = () => useContext(TextContext)
