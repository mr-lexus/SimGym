export type Pedal = "brake" | "throttle"
export type Control = Pedal
export type Group =
  | "threshold"
  | "ramp"
  | "hold"
  | "steps"
  | "brake"
  | "timedTrail"
  | "gas"
  | "switch"
  | "rollingStart"
  | "accAttack"
  | "accHold"
  | "accRelease"
  | "accMicro"
export type Stage = "Prepare" | "Countdown" | "Armed" | "Active" | "Feedback" | "Paused" | "Results"
export type SimulatorProfile = {
  id: string
  game: string
  name: string
  version: number
  peak: number
  release: number
  throttle: number
  tip: string
  evidence: string
  source: string
  url: string | null
  checked: string
}
export type RollingOptions = {
  car_id: string
  model_version: number
  speed: number
  tolerance: number
  rule: "average" | "strict" | "band"
  approach: number
  hold_min: number
  hold_max: number
  sprint: number
}
export type Options = {
  rolling?: RollingOptions
  simulator_id: string
  profile_version: number
  mode: "free" | "stability" | "memory" | "warmup" | "drill" | "offset"
  phase: number | null
  delay: number
  auto_repeat: boolean
  hints: "full" | "brief" | "hidden"
  sound: boolean
  alternate: boolean
  profile: string
  side: number
  tempo: number
  tolerance: number
  signal: boolean
  angle: number
}
export type Binding = {
  id: string
  slot: number
  min: number
  max: number
  center: number
  invert: boolean
  low: number
  high: number
  tau: number
  noise: number
}
export type Key = { id: string; code: number }
export type Rig = Record<Control, Binding | null> & {
  combined_pedals: boolean
  name: string
  hz: number
  buttons: Record<string, Key>
}
export type Settings = {
  language: string | null
  version: number
  active: number
  rigs: Rig[]
  options: Options
  simulator_options: Record<string, Options>
  favorites: string[]
}
export type Phase = {
  peak_attack?: boolean
  kind?: "standard" | "attack" | "hold" | "release" | "micro" | "trail" | "coast" | "exit"
  name: string
  pedal: Pedal
  seconds: number
  curve: [number, number][]
}
export type Exercise = {
  label_values?: Record<string, number>
  id: string
  group: Group
  name: string
  precision: number
  phases: Phase[]
  level: number
  hint: string
}
export type Axis = { slot: number; name: string; min: number; max: number }
export type Device = {
  id: string
  name: string
  axes: Axis[]
  buttons: number
  pov: number
  error: string | null
}
export type Reading = { id: string; axes: number[]; present: number; down: number[]; valid: boolean }
export type Frame = {
  rolling?: {
    speed: number
    speed_rate: number
    average_speed: number | null
    rpm: number
    boost: number | null
    brake_temp: number
    target_pedal: number
  }
  hold_seconds?: number | null
  side: number
  run_id: number
  exhausted: boolean
  stage: Stage
  phase: number
  target: number
  progress: number
  elapsed: number
  attempts: number
  session_time: number
  reason: string | null
}
export type Snapshot = {
  session_id: number
  profile: string
  values: [number | null, number | null, number | null]
  frame: Frame | null
  raw: Reading[]
  error: string | null
  seq: number
  devices_seq: number
  work_us: number
  poll_ms: number
}
export type Metrics = {
  acc?: {
    scores: (number | null)[]
    checkpoints: (number | null)[]
    peak_input: number
    reached: number | null
    release_delta: number | null
  }
  name: string
  seconds: number
  expected: number
  accuracy: number
  mae: number
  peak: number
  time_in: number
  end_error: number
  speed: number | null
  roughness: number
  issues: string[]
}
export type Attempt = {
  rolling?: {
    time_in: number
    average_speed?: number | null
    green_speed: number
    end_speed: number
    pedal_time: number | null
    brake_temp: number
    rpm: number
    boost: number | null
  }
  acc?: {
    profile: Exercise
    side: number
    series: string
    scores: (number | null)[]
    release_reaction: number | null
  }
  trace: [number, number, number, number][]
  phases: Metrics[]
  accuracy: number
  mae: number
  passed: boolean
  reaction: number | null
  issues: string[]
}
export type Summary = {
  acc?: {
    worst: number | null
    series: {
      profile: string
      side: number
      accuracy: number
      passed: boolean
      issue: string | null
      hold: number | null
    }[]
    scores: (number | null)[]
    checkpoints: (number | null)[]
  }
  streak: number
  top_streak: number
  best_attempt: Attempt | null
  attempts: number
  completed: number
  passed: number
  mean: number
  best: number
  mae: number
  deviation: number | null
  issues: Record<string, number>
  last: Attempt | null
  phase_means: number[]
  phase_issues: Record<string, number>[]
}
export type HistoryRow = Pick<
  Summary,
  "attempts" | "completed" | "passed" | "deviation" | "best" | "mean" | "top_streak"
> & {
  id: number
  stamp: number
  options: Options
  seconds: number
  last: number | null
}
export const pct = (v: number) => Math.round(v * 100) + "%"
export const clock = (sec: number) =>
  [Math.floor(sec / 60), Math.floor(sec % 60)].map((n) => String(n).padStart(2, "0")).join(":")
