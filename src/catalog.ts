import { type Control, type Device, type Exercise, type HistoryRow, type Options, type Rig } from "./types"

import { rollingOptions } from "./rollingConfig"
import definitions from "../src-tauri/resources/families.json"

export const sections = ["threshold", "hold", "brake", "gas", "switch"] as const
export type Skill = (typeof sections)[number]
export type Scope = "all" | "favorites" | Skill
export type ExerciseFamily = { id: string; skill: Skill; variants: string[] }
export const families = definitions
  .filter((f) => sections.some((s) => f.skill === s))
  .map(({ variants, skill }) => ({ id: variants[0], skill: skill as Skill, variants }))
export function familyOf(id: string) {
  return families.find((f) => f.variants.includes(id))!
}
export function categoryOf(id: string) {
  return familyOf(id).skill
}
export const programs = [
  { profile: "acc-hold-medium", mode: "offset", icon: "clock" },
  { profile: "acc-hold-variable", mode: "free", icon: "target" },
  { profile: "timed-double", mode: "memory", icon: "hidden" },
  { profile: "switch-clean", mode: "stability", icon: "flag" },
] as const
export function programOptions(o: Options, mode: Options["mode"]): Options {
  return {
    ...o,
    mode,
    auto_repeat: true,
    hints: "full",
    ...(mode === "offset" ? { tempo: 1, signal: true } : {}),
  }
}
export const warmups = [
  "threshold-60",
  "hold-35",
  "timed-long",
  "gas-open",
  "switch-clean",
  "ramp-wave",
  "steps-up",
  "brake-progressive",
  "gas-hold",
  "switch-coast",
  "threshold-80",
  "steps-mixed",
  "timed-double",
  "gas-return",
  "switch-hairpin",
]
export const fullAttack = (phase: Exercise["phases"][number]) =>
  phase.peak_attack ?? (phase.kind === "attack" && phase.curve.at(-1)?.[1] === 1)
export const both = (p: Exercise) => p.group === "switch" || p.id === "rolling-brake"
export const movement = (p: Exercise) => {
  const phase = p.phases[0]
  return phase.curve[0][1] !== phase.curve[1][1]
}
export const required = (p: Exercise) =>
  (["brake", "throttle"] as Control[]).filter((k) => both(p) || p.phases.some((x) => x.pedal === k))
export function missing(p: Exercise, rig: Rig, devices: Device[]) {
  if (rig.combined_pedals && required(p).length === 2) return "independentRequired"
  const lost = required(p).filter((key) => {
    const b = rig[key]
    return !b || !devices.some((d) => !d.error && d.id === b.id && d.axes.some((a) => a.slot === b.slot))
  })
  if (lost.length === 2) return "needBoth"
  if (lost.length === 0) return null
  return lost[0] === "brake" ? "needBrake" : "needThrottle"
}

export function selected(o: Options, p: Exercise): Options {
  const same = p.id === o.profile
  const special = o.mode === "offset"
  return {
    ...o,
    profile: p.id,
    tolerance: p.id === o.profile ? o.tolerance : p.precision,
    phase: null,
    alternate: false,
    side: 1,
    mode: o.mode === "drill" || o.mode === "warmup" || (!same && special) ? "free" : o.mode,
    ...(p.group === "rollingStart" ? { mode: "free" as const, rolling: rollingOptions(o) } : {}),
    ...(!same && p.id === "acc-reaction" ? { mode: "stability", signal: true } : {}),
  }
}
export function effective(p: Exercise, o: Options) {
  if (o.mode !== "drill" || o.phase === null || !p.phases[o.phase]) return p
  return { ...p, phases: [p.phases[o.phase]] }
}

// A record on a slower curve or a wider corridor is not a comparable attempt.
export function comparable(row: HistoryRow, p: Exercise, o: Options) {
  const r = row.options
  if (r.simulator_id !== o.simulator_id || r.profile_version !== o.profile_version || r.profile !== o.profile)
    return false
  if (p.group === "rollingStart") {
    const a = r.rolling
    const b = o.rolling
    return (
      !!a && !!b &&
      a.car_id === b.car_id &&
      a.model_version === b.model_version &&
      a.speed === b.speed &&
      a.rule === b.rule &&
      a.approach === b.approach &&
      a.tolerance === b.tolerance &&
      a.hold_min === b.hold_min &&
      a.hold_max === b.hold_max &&
      a.sprint === b.sprint &&
      r.sound === o.sound
    )
  }
  return (
    r.tempo === o.tempo &&
    r.tolerance === o.tolerance &&
    r.hints === o.hints &&
    r.mode === o.mode &&
    r.phase === o.phase &&
    (!movement(p) || r.signal === o.signal)
  )
}
export function bestRow(rows: HistoryRow[], p: Exercise, o: Options) {
  let best: HistoryRow | undefined
  for (const row of rows)
    if (row.completed && (!best || row.best > best.best) && comparable(row, p, o)) best = row
  return best
}
