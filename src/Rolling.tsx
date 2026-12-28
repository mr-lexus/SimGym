import { useLayoutEffect, useRef, useState } from "react"
import { carSource } from "./api"
import { useText, type Texts } from "./i18n"
import { Icon } from "./Icons"
import { carFor, carLabel, cars, defaultsFor, rollingOptions } from "./rollingConfig"
import type { Attempt, Exercise, Frame, Options, RollingOptions, Summary } from "./types"
import type { Painter } from "./Training"
import "./rolling.css"

function speedRange(tr: Texts, o: RollingOptions) {
  const high = o.rule === "band" ? o.speed + o.tolerance : o.speed
  return tr.number(o.speed - o.tolerance) + "–" + tr.number(high) + " " + tr.rolling.kmh
}

export function rollingConditions(tr: Texts, options: Options) {
  const o = rollingOptions(options)
  const wait =
    o.hold_min === o.hold_max
      ? tr.number(o.hold_min)
      : tr.number(o.hold_min) + "–" + tr.number(o.hold_max)
  return [
    carLabel(carFor(options)),
    tr.rolling[o.rule],
    speedRange(tr, o),
    tr.number(o.approach) + " " + tr.sec + " → " + wait + " " + tr.sec + " → " + tr.number(o.sprint) + " " + tr.sec,
    tr.sound + " " + (options.sound ? tr.on : tr.off),
    "v" + o.model_version,
  ].join(" · ")
}

type SetupProps = { profile: Exercise; options: Options; update: (next: Options) => void }

export function RollingSetup({ profile, options, update }: SetupProps) {
  const tr = useText()
  const t = tr.rolling
  const o = rollingOptions(options)
  const car = carFor(options)
  const [sourceError, setSourceError] = useState("")
  const universal = options.simulator_id === "universal"
  const list = universal ? cars : cars.filter((c) => c.profile === options.simulator_id)
  const change = (patch: Partial<RollingOptions>) => update({ ...options, rolling: { ...o, ...patch } })
  const selectCar = (id: string) => {
    setSourceError("")
    const next = list.find((c) => c.id === id)!
    change(next.profile === car.profile ? { car_id: id } : defaultsFor(id))
  }
  // Selects work with both keyboard and controller. Keep both wait limits valid on every edit.
  const setting = (
    key: "speed" | "tolerance" | "hold_min" | "hold_max" | "sprint" | "approach",
    label: string,
    min: number,
    max: number,
    step = 0.5,
  ) => {
    const values = Array.from({ length: 1 + (max - min) / step }, (_, i) => min + i * step)
    if (!values.includes(o[key])) {
      values.push(o[key])
      values.sort((a, b) => a - b)
    }
    const unit = key === "speed" || key === "tolerance" ? t.kmh : tr.sec
    return (
      <label>
        {label}
        <select
          value={o[key]}
          onChange={(e) => {
            const n = Number(e.target.value)
            if (key === "hold_min") change({ hold_min: n, hold_max: Math.max(n, o.hold_max) })
            else if (key === "hold_max") change({ hold_max: n, hold_min: Math.min(n, o.hold_min) })
            else change({ [key]: n })
          }}
        >
          {values.map((v) => (
            <option key={v} value={v}>{tr.number(v)} {unit}</option>
          ))}
        </select>
      </label>
    )
  }
  return (
    <>
      <div className="prep-top">
        <div>
          <h1>{profile.name}</h1>
          <p>{profile.hint}</p>
        </div>
        <div className="peak-stats">
          <span>
            {t.range}
            <b>{speedRange(tr, o)}</b>
          </span>
        </div>
      </div>
      <section className="rolling-setup panel">
        <div className="knobs rolling-car">
          <label>
            {t.car}
            <select value={car.id} onChange={(e) => selectCar(e.target.value)}>
              {list.map((c) => (
                <option key={c.id} value={c.id}>{universal ? carLabel(c) : c.name}</option>
              ))}
            </select>
          </label>
          <button onClick={() => change(defaultsFor(car.id))}>
            <Icon name="repeat" size={16} /> {t.reset}
          </button>
        </div>
        <div className="knobs rolling-settings">
          <label>
            {t.rule}
            <select value={o.rule} onChange={(e) => change({ rule: e.target.value as RollingOptions["rule"] })}>
              <option value="average">{t.average}</option>
              <option value="strict">{t.strict}</option>
              <option value="band">{t.band}</option>
            </select>
          </label>
          {setting("speed", tr.speed, 30, 160, 1)}
          {setting("tolerance", tr.tolerance, 0.5, 20)}
          {setting("sprint", t.measure, 1, 10)}
          {setting("hold_min", t.min, 1, 30)}
          {setting("hold_max", t.max, 1, 30)}
        </div>
        <div className="rolling-note">
          <small>
            <button type="button" className="rolling-source" onClick={() => {
              setSourceError("")
              void carSource(car.id).catch((e) => setSourceError(tr.message(String(e))))
            }}>{t.source} ↗</button>{" "}
            {car.profile.startsWith("iracing-") && "iRacing · The Bend · "}
            {o.rule === "average" && tr.averageRule(o.speed + Math.min(o.tolerance, 5))}{" "}
            {t.estimate} {car.rpm == null && !("rpm_limit" in car) && t.estimatedRpm}
          </small>
          {sourceError && <small role="alert">{sourceError}</small>}
          {car.profile === "ac-gt3" && profile.id === "rolling-brake" && (
            <small className="warning">{t.wss}</small>
          )}
        </div>
      </section>
      <div className="knobs rolling-options">
        {setting("approach", t.approach, 0, 60, 1)}
        <label>
          {tr.repeat}
          <select
            value={String(options.auto_repeat)}
            onChange={(e) => update({ ...options, auto_repeat: e.target.value === "true" })}
          >
            <option value="true">{tr.auto}</option>
            <option value="false">{tr.manual}</option>
          </select>
        </label>
        <label>
          {tr.sound}
          <select
            value={String(options.sound)}
            onChange={(e) => update({ ...options, sound: e.target.value === "true" })}
          >
            <option value="true">{tr.on}</option>
            <option value="false">{tr.off}</option>
          </select>
        </label>
      </div>
    </>
  )
}

type DashboardProps = {
  frame: Frame
  options: Options
  last: Attempt | null
  live: Painter
  resume: () => void
}

export function RollingDashboard({ frame, options, last, live, resume }: DashboardProps) {
  const tr = useText()
  const t = tr.rolling
  const o = rollingOptions(options)
  const root = useRef<HTMLDivElement>(null)
  const two = options.profile === "rolling-brake"
  const green = frame.stage === "Armed" || frame.stage === "Active"
  const prepare = frame.stage === "Prepare"
  const low = o.speed - o.tolerance
  const high = o.rule === "band" ? o.speed + o.tolerance : o.speed
  const target = tr.pressure(frame.rolling?.target_pedal ?? 0)
  useLayoutEffect(() => {
    const panel = root.current
    if (!panel) return
    const instruction = panel.querySelector("h1")!
    const remaining = panel.querySelector(".rolling-remaining")
    const mean = panel.querySelector<HTMLElement>(".rolling-mean")!
    const speed = panel.querySelector(".rolling-speed strong")!
    const pointer = panel.querySelector<HTMLElement>(".rolling-band")!
    const status = panel.querySelector(".rolling-status")!
    const progress = panel.querySelector<HTMLElement>(".rolling-time span")!
    const rpm = panel.querySelector(".rolling-rpm")!
    const temp = panel.querySelector(".rolling-temp")!
    const boost = panel.querySelector(".rolling-boost")
    live.current = ({ frame: f }) => {
      const v = f?.rolling
      if (!v || !f || f.stage !== frame.stage) return
      speed.textContent = tr.fixed(v.speed)
      rpm.textContent = tr.number(Math.round(v.rpm))
      temp.textContent = tr.number(Math.round(v.brake_temp))
      if (boost && v.boost != null) boost.textContent = tr.percent(v.boost)
      if (green) {
        delete panel.dataset.warning
        progress.style.transform = "scaleX(" + f.progress + ")"
        status.textContent = tr.seconds(f.elapsed) + " / " + tr.seconds(o.sprint)
      } else {
        // Put the allowed interval in the centre third of the gauge.
        const position = (1 + (v.speed - low) / (high - low)) / 3
        pointer.style.setProperty("--position", Math.max(0, Math.min(1, position)) * 100 + "%")
        // Give the driver a little notice when the current rate of change
        // would take the car outside the band in the next 0.6 seconds.
        const forecast = v.speed + v.speed_rate * 0.6
        const fast = forecast > high
        const slow = forecast < low
        const outside = v.speed > high || v.speed < low
        panel.dataset.warning = outside ? "outside" : fast || slow ? "near" : "none"
        const correction = fast
          ? two ? tr.errors.addBrake : tr.errors.easeGas
          : slow ? two ? tr.errors.easeBrake : tr.errors.addGas
          : v.speed < low ? t.low : v.speed > high ? t.high : ""
        if (prepare) {
          panel.style.setProperty("--approach", String(f.progress))
          if (remaining) remaining.textContent = tr.number(Math.ceil(o.approach * (1 - f.progress))) + " " + tr.sec
          instruction.textContent = tr.message(f.reason) || correction || t.holdSpeed
        } else {
          instruction.textContent = correction || tr.waitCue
          status.textContent = outside
            ? (v.speed < low ? "−" : "+") + tr.fixed(v.speed < low ? low - v.speed : v.speed - high) + " " + t.kmh
            : tr.inRange
          if (o.rule === "average" && v.average_speed != null) {
            const over = v.average_speed > high
            mean.dataset.over = String(over)
            mean.textContent = (over ? t.meanHigh : t.mean) + " " + tr.fixed(v.average_speed) + " " + t.kmh
          }
        }
      }
    }
    return () => {
      live.current = null
    }
  }, [live, frame.stage, low, high, prepare, green, tr, t, two, o.approach, o.rule, o.sprint])

  if (frame.stage === "Paused")
    return (
      <div className="sg-guidance">
        <h1>{tr.pause}</h1>
        <p>{tr.message(frame.reason)}</p>
        <button className="primary" data-main onClick={resume}>
          {tr.resume} <Icon name="arrow" />
        </button>
      </div>
    )
  if (frame.stage === "Feedback")
    return last ? <RollingReport attempt={last} /> : <div className="sg-guidance">{tr.loading}</div>
  return (
    <div ref={root} className="rolling-dash">
      <div className="rolling-lights" data-light={prepare ? "off" : green ? "go" : "wait"} aria-hidden={!prepare}>
        {prepare && o.approach > 0 ? (
          <div className="rolling-approach">
            <b>{t.approach}</b>
            <span>{t.practice}</span>
            <b className="rolling-remaining" />
          </div>
        ) : <><i /><i /><i /><i /><i /></>}
      </div>
      <h1 className={green ? "rolling-go" : ""}>
        {prepare
          ? tr.message(frame.reason) || t.holdSpeed
          : green ? two ? t.release : t.full : tr.waitCue}
      </h1>
      <div className="rolling-speed">
        {!green && o.rule !== "band" && <b className="rolling-limit">{tr.number(o.speed)}</b>}
        <strong>—</strong>
        <span>{t.kmh}</span>
      </div>
      <div className="rolling-band" hidden={green}><span /></div>
      <div className="rolling-time" hidden={!green}><span /></div>
      <div className="rolling-target">
        {!green && <b>{speedRange(tr, o)}</b>}
        <span className="rolling-status">
          {prepare && (two ? t.full + " · " + tr.brake : tr.throttle) + " ≈ " + target}
        </span>
      </div>
      <div className="rolling-sensors">
        <span className="rolling-mean" hidden={prepare || green || o.rule !== "average"} />
        <span>≈ <b className="rolling-rpm" /> {t.rpm}</span>
        {frame.rolling?.boost != null && <span>{t.boost} <b className="rolling-boost" /></span>}
        <span>{t.brakes} <b className="rolling-temp" /> °C</span>
      </div>
    </div>
  )
}

function milliseconds(tr: Texts, seconds: number | null) {
  return seconds == null ? "—" : tr.number(Math.round(1000 * seconds)) + " " + tr.ms
}

function issueLabel(tr: Texts, issue: string) {
  if (issue === "UnderPress") return tr.rolling.incomplete
  if (issue === "ThrottleLift") return tr.rolling.lift
  return tr.issues[issue]
}

export function RollingReport({ attempt }: { attempt: Attempt }) {
  const tr = useText()
  const t = tr.rolling
  const r = attempt.rolling
  if (!r) return <p>{tr.noData}</p>
  const gain = r.end_speed - r.green_speed
  const metrics = [
    [tr.timeIn, tr.pressure(r.time_in)],
    [tr.reaction, milliseconds(tr, attempt.reaction)],
    [t.movement, milliseconds(tr, r.pedal_time)],
    [t.green, tr.fixed(r.green_speed) + " " + t.kmh],
    [tr.rolling.endSpeed, tr.fixed(r.end_speed) + " " + t.kmh],
    [t.gain, (gain > 0 ? "+" : "") + tr.fixed(gain) + " " + t.kmh],
  ]
  return (
    <div className="rolling-report">
      <h2 className={attempt.passed ? "rolling-go" : "negative"}>
        {attempt.passed ? tr.pass : tr.fail} · {tr.percent(attempt.accuracy)}
      </h2>
      {attempt.issues.length > 0 && (
        <p className="warning">{attempt.issues.map((issue) => issueLabel(tr, issue)).join(" · ")}</p>
      )}
      <div className="rolling-metrics">
        {metrics.map(([label, value]) => (
          <div key={label}>
            <small>{label}</small>
            <strong>{value}</strong>
          </div>
        ))}
      </div>
      <div className="rolling-sensors">
        {r.average_speed != null && <span>{t.mean} <b>{tr.fixed(r.average_speed)}</b> {t.kmh}</span>}
        <span>{t.green}</span>
        <span>≈ {tr.number(Math.round(r.rpm))} {t.rpm}</span>
        {r.boost != null && <span>{t.boost} {tr.percent(r.boost)}</span>}
        <span>{t.brakes} {tr.number(Math.round(r.brake_temp))} °C</span>
      </div>
    </div>
  )
}

type ResultsProps = {
  profile: Exercise
  options: Options
  summary: Summary
  simName: string
  record?: Attempt
  dispatch: (action: string) => void
  backLabel?: string
}

export function RollingResults({ profile, options, summary, simName, record, dispatch, backLabel }: ResultsProps) {
  const tr = useText()
  const comparisons = [[tr.sessionBest, summary.best_attempt], [tr.personalBest, record]] as const
  const stats = [
    [tr.passed, summary.passed + " / " + summary.attempts],
    [tr.meanAccuracy, summary.completed ? tr.percent(summary.mean) : "—"],
    [tr.bestStreak, summary.top_streak],
  ]
  return (
    <main className="sg-results">
      <div className="sg-top">
        <div className="eyebrow">{options.simulator_id === "universal" && simName + " · "}{rollingConditions(tr, options)}</div>
        <h1>{tr.results} <span className="muted">/ {profile.name}</span></h1>
      </div>
      <div className="sg-review">
        <section className="panel">
          <h3>{tr.lastAttempt}</h3>
          {summary.last ? <RollingReport attempt={summary.last} /> : <p>{tr.noAttemptsYet}</p>}
        </section>
        <section className="panel">
          {stats.map(([label, value]) => (
            <div className="row split" key={label}><span>{label}</span><b>{value}</b></div>
          ))}
          {comparisons.map(([label, a]) =>
            a?.rolling ? (
              <div className="rolling-best" key={label}>
                <div className="row split"><h3>{label}</h3><b className="positive">{tr.percent(a.accuracy)}</b></div>
                <dl>
                  <dt>{tr.reaction}</dt>
                  <dd>{milliseconds(tr, a.reaction)}</dd>
                  <dt>{tr.rolling.movement}</dt>
                  <dd>{milliseconds(tr, a.rolling.pedal_time)}</dd>
                  <dt>{tr.rolling.endSpeed}</dt>
                  <dd>{tr.fixed(a.rolling.end_speed)} {tr.rolling.kmh}</dd>
                </dl>
              </div>
            ) : null,
          )}
        </section>
      </div>
      <div className="row sg-actions">
        <button onClick={() => dispatch("home")}>
          <Icon name="back" /> {backLabel || tr.toLibrary}
        </button>
        <button data-main className="primary" onClick={() => dispatch("start")}>
          {tr.startAgain} <Icon name="repeat" />
        </button>
      </div>
    </main>
  )
}
