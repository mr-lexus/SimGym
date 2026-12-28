import { useText } from "./i18n"
import { useState, useEffect, useLayoutEffect, useRef, type RefObject } from "react"
import {
  pct,
  type Settings,
  type Device,
  type Options,
  type Pedal,
  type Exercise,
  type Snapshot,
  type Summary,
} from "./types"
import {
  familyOf,
  type Skill,
  type Scope,
  selected,
  missing,
  movement,
  programOptions,
  required,
  warmups,
} from "./catalog"
import { Chart, targetAt } from "./Chart"
import { SimulatorTabs, titleOf, type Simulation } from "./Simulators"
import { exercises } from "./api"
import { Icon } from "./Icons"
import { Favorite, Level } from "./Home"
import { RollingSetup } from "./Rolling"

type Props = Simulation & {
  all: Exercise[]
  p: Exercise
  o: Options
  settings: Settings
  devices: Device[]
  update: (o: Options) => void
  favorite: (id: string) => void
  back: () => void
  scope: Scope
  showCategory: (skill: Skill) => void
  starting: boolean
  launch: () => void
  setup: () => void
  paint: RefObject<((s: Snapshot) => void) | null>
}
const tempos = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2]
const tolerances = [0.005, 0.01, 0.015, 0.02, 0.025, 0.03, 0.035, 0.04, 0.05, 0.06, 0.07, 0.08, 0.09, 0.1]
const choices = (list: number[], v: number) => (list.includes(v) ? list : [...list, v].sort((a, b) => a - b))

function Inputs({ p, paint }: Pick<Props, "p" | "paint">) {
  const tr = useText()
  const root = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const bars = Array.from(root.current!.querySelectorAll<HTMLElement>(".in-bar"))
    paint.current = (s) => {
      bars.forEach((bar) => {
        const i = Number(bar.dataset.slot)
        const x = s.values[i]
        bar.querySelector("b")!.textContent = x == null ? "—" : tr.percent(x)
        bar.style.setProperty("--amount", x == null ? "0%" : pct(x))
      })
    }
    return () => {
      paint.current = null
    }
  }, [paint, p, tr])
  return (
    <div ref={root} className="input-strip">
      {required(p).map((k) => (
        <div key={k} className={"in-bar need-" + k} data-slot={k === "brake" ? 0 : 1}>
          <Icon name="pedal" size={17} />
          {tr[k]}
          <span />
          <b>—</b>
        </div>
      ))}
    </div>
  )
}

function pedalPeak(exercise: Exercise, pedal: Pedal) {
  const phases = exercise.phases.filter((p) => p.pedal === pedal)
  return Math.max(0, ...phases.flatMap((p) => p.curve.map(([, y]) => y)))
}

function Comparison({ a, b }: { a: Exercise; b: Exercise }) {
  const tr = useText()
  const peak = pedalPeak(a, "brake")
  const release = a.phases.findIndex((x) => x.pedal === "brake" && targetAt(x, 0) > targetAt(x, 1))
  const gas = a.phases.findIndex((x) => x.pedal === "throttle" && targetAt(x, 1) > targetAt(x, 0))
  const at = (i: number, u = 0.5) => [targetAt(a.phases[i], u), targetAt(b.phases[i], u)] as const
  const pair = (label: string, x: number, y: number) => (
    <span>
      {label} <b>{tr.pressure(x)}</b> <em>{tr.pressure(y)}</em>
    </span>
  )
  return (
    <div className="sim-values">
      {peak > 0 && pair(tr.brakePeak, peak, pedalPeak(b, "brake"))}
      {release >= 0 && pair(tr.releaseMid, ...at(release))}
      {gas >= 0 && pair(tr.gasMid, ...at(gas))}
    </div>
  )
}

export function Prepare({
  p,
  o,
  sim,
  simulators,
  changeCatalog,
  all,
  settings,
  devices,
  update,
  favorite,
  back,
  scope,
  showCategory,
  starting,
  launch,
  setup,
  paint,
}: Props) {
  const tr = useText()
  const rig = settings.rigs[settings.active]
  const lost = missing(p, rig, devices)
  const noisy = required(p).some((k) => (rig[k]?.noise ?? 0) * 3 >= o.tolerance)
  const change = (x: Partial<Options>) => update({ ...o, ...x })
  const family = familyOf(p.id)
  const [comparison, compare] = useState("")
  const [overlay, setOverlay] = useState<{ id: string; list: Exercise[] }>()
  const [error, setError] = useState("")
  const rolling = p.group === "rollingStart"
  const compareId = rolling || comparison === sim.id ? "" : comparison
  useEffect(() => {
    if (!compareId) return
    let cancelled = false
    setError("")
    void exercises(compareId)
      .then((list) => {
        if (!cancelled) setOverlay({ id: compareId, list })
      })
      .catch((e) => {
        if (!cancelled) setError(tr.message(String(e)))
      })
    return () => {
      cancelled = true
    }
  }, [compareId, tr])
  const other = overlay?.id === compareId ? overlay.list.find((v) => v.id === p.id) : undefined
  const options = family.variants.map((id) => all.find((v) => v.id === id)!)
  const swap = (id: string) => {
    if (compareId === id) compare(sim.id)
    changeCatalog(simulators.find((v) => v.id === id)!)
  }

  const offset = o.mode === "offset"
  const reaction = p.id === "acc-reaction"
  const extra = p.id === "acc-hold-medium" ? "offset" : null
  const description = offset ? tr.offsetHint : p.hint
  const warn =
    rolling && lost === "independentRequired"
      ? tr.rolling.independent
      : lost
        ? tr.errors[lost]
        : !rolling && noisy
          ? tr.nearTolerance
          : ""
  const navigation = (
    <>
      <SimulatorTabs sim={sim} simulators={simulators} changeCatalog={(v) => swap(v.id)} />
      <div className="row prep-nav">
        <nav className="exercise-path" aria-label={tr.exercisePath}>
          <button onClick={back} className="back" title={tr.backSelection}>
            <Icon name="back" size={17} />
            {tr.scopes[scope]}
          </button>
          {scope !== family.skill && (
            <>
              <Icon name="right" size={14} />
              <button className="back" onClick={() => showCategory(family.skill)}>
                {tr.scopes[family.skill]}
              </button>
            </>
          )}
          <span className="family-name">
            <Icon name="right" size={14} />
            {tr.families[family.id]}
          </span>
        </nav>
        <select
          aria-label={tr.variation}
          value={p.id}
          onChange={(e) =>
            update(
              selected(
                o,
                all.find((v) => v.id === e.target.value)!,
              ),
            )
          }
        >
          {options.map((v) => (
            <option key={v.id} value={v.id}>
              {tr.variantLabel(v, options, o)}
            </option>
          ))}
        </select>
        <Level level={p.level} />
        <div className="compare-pick" hidden={rolling}>
          {compareId && (
            <select aria-label={tr.secondProfile} value={compareId} onChange={(e) => compare(e.target.value)}>
              {simulators
                .filter((x) => x.id !== sim.id)
                .map((x) => (
                  <option key={x.id} value={x.id}>
                    {titleOf(x)}
                  </option>
                ))}
            </select>
          )}
          <button
            aria-pressed={!!compareId}
            aria-label={compareId ? tr.closeComparison : tr.compare}
            onClick={() => compare(compareId ? "" : sim.id === "acc-gt3" ? "iracing-gt3" : "acc-gt3")}
          >
            {compareId ? <Icon name="close" size={16} /> : tr.compare}
          </button>
        </div>
        <Favorite active={settings.favorites.includes(p.id)} toggle={() => favorite(p.id)} />
      </div>
    </>
  )
  const actions = (
    <div className="prep-actions">
      <div>
        <Inputs p={p} paint={paint} />
        {warn ? (
          <small className="warning">{warn}</small>
        ) : rolling ? (
          <small>{tr.groupHints.rollingStart}</small>
        ) : (
          <small>{!movement(p) ? tr.afterCountdown : o.signal ? tr.moveIn250 : tr.moveWhenReady}</small>
        )}
      </div>
      <button className="primary" data-main disabled={starting} onClick={lost ? setup : launch}>
        <Icon name={lost ? "gear" : "play"} />{" "}
        {starting ? tr.starting : lost ? tr.configureAxes : tr.startTraining}
      </button>
    </div>
  )

  if (rolling)
    return (
      <main className="prep">
        {navigation}
        <RollingSetup profile={p} options={o} update={update} />
        {actions}
      </main>
    )
  return (
    <main className="prep">
      {navigation}
      <div className="prep-top">
        <div>
          <h1>{offset ? tr.modes[o.mode] : p.name}</h1>
          <p>{description}</p>
        </div>
        <div className="peak-stats">
          {(["brake", "throttle"] as const).map((pedal) => {
            const peak = pedalPeak(p, pedal)
            return (
              peak > 0 && (
                <span key={pedal} className={"need-" + pedal}>
                  {pedal === "brake" ? tr.brakePeak : tr.throttle}
                  <b>{tr.pressure(peak)}</b>
                </span>
              )
            )
          })}
          <span>
            {tr.timeLabel}
            <b>{tr.duration(p, o)}</b>
          </span>
          <span>
            {tr.tolerance}
            <b>{tr.width(o)}</b>
          </span>
        </div>
      </div>
      <section className="setup-curve panel">
        <div className="plot-key">
          {required(p).map((k) => (
            <span key={k} className={"need-" + k}>
              <i />
              {tr[k]}
            </span>
          ))}
          {other ? (
            <small className="compare-key">
              <b>{titleOf(sim)}</b>
              <em>{titleOf(simulators.find((v) => v.id === compareId)!)}</em>
            </small>
          ) : (
            <small>{compareId ? error || tr.loading : tr.groupHints[p.group]}</small>
          )}
        </div>
        <div className="prep-plot">
          <Chart profile={p} options={o} overlay={other} />
        </div>
        {other && <Comparison a={p} b={other} />}
      </section>
      <div className="mode-select">
        {(["free", "stability", "memory"] as const).map((m) => (
          <button key={m} aria-pressed={o.mode === m} onClick={() => change({ mode: m })}>
            {tr.modes[m]}
          </button>
        ))}
        {extra && (
          <button aria-pressed={o.mode === extra} onClick={() => update(programOptions(o, extra))}>
            {tr.modes[extra]}
          </button>
        )}
        <small>
          {offset
            ? tr.attempts15
            : o.mode === "stability"
              ? tr.series10
              : o.mode === "memory"
                ? tr.fadeHints
                : tr.unlimited}
        </small>
      </div>
      <div className="knobs">
        <label>
          {tr.tempo}
          <select disabled={offset} value={o.tempo} onChange={(e) => change({ tempo: +e.target.value })}>
            {choices(tempos, o.tempo).map((n) => (
              <option key={n} value={n}>
                {tr.number(n)}×
              </option>
            ))}
          </select>
        </label>
        <label>
          {tr.tolerance}
          <select value={o.tolerance} onChange={(e) => change({ tolerance: +e.target.value })}>
            {choices(tolerances, o.tolerance).map((n) => (
              <option key={n} value={n}>
                {tr.width({ ...o, tolerance: n })}
              </option>
            ))}
          </select>
        </label>
        {movement(p) && (
          <label>
            {tr.startMode}
            <select
              disabled={reaction || offset}
              value={String(o.signal)}
              onChange={(e) => change({ signal: e.target.value === "true" })}
            >
              <option value="false">{tr.byMotion}</option>
              <option value="true">{tr.onCue}</option>
            </select>
          </label>
        )}
        <label>
          {tr.delay}
          <select value={o.delay} onChange={(e) => change({ delay: +e.target.value })}>
            {[0, 1, 2, 3].map((n) => (
              <option value={n} key={n}>
                {n} {tr.sec}
              </option>
            ))}
          </select>
        </label>
        <label>
          {tr.repeat}
          <select
            value={String(o.auto_repeat)}
            onChange={(e) => change({ auto_repeat: e.target.value === "true" })}
          >
            <option value="true">{tr.auto}</option>
            <option value="false">{tr.manual}</option>
          </select>
        </label>
        <label>
          {tr.hints}
          <select value={o.hints} onChange={(e) => change({ hints: e.target.value as Options["hints"] })}>
            <option value="full">{tr.full}</option>
            <option value="brief">{tr.brief}</option>
            <option value="hidden">{tr.hidden}</option>
          </select>
        </label>
        <label>
          {tr.sound}
          <select value={String(o.sound)} onChange={(e) => change({ sound: e.target.value === "true" })}>
            <option value="true">{tr.on}</option>
            <option value="false">{tr.off}</option>
          </select>
        </label>
      </div>
      {actions}
    </main>
  )
}

export type Block = { id: string; summary: Summary; seconds: number }
type WarmProps = Pick<Props, "settings" | "devices" | "setup" | "back"> & {
  all: Exercise[]
  simName: string
  minutes: number
  setMinutes: (m: number) => void
  start: () => void
  resume?: () => void
  finished?: Block[]
  review: (b: Block) => void
}
export function Warmup({
  simName,
  settings,
  devices,
  all,
  minutes,
  setMinutes,
  start,
  resume,
  setup,
  back,
  finished,
  review,
}: WarmProps) {
  const tr = useText()
  const program = warmups.slice(0, minutes).map((id) => all.find((p) => p.id === id)!)
  const rig = settings.rigs[settings.active]
  const lost = program.map((p) => missing(p, rig, devices)).find(Boolean)
  return (
    <main className="plan">
      <button className="back" onClick={back}>
        <Icon name="back" size={17} />
        {tr.library}
      </button>
      <div className="row split">
        <h1>{finished ? tr.warmupResults : tr.warmupTitle + " " + simName}</h1>
        {!finished && (
          <div className="mode-select">
            {[5, 10, 15].map((n) => (
              <button key={n} aria-pressed={minutes === n} onClick={() => setMinutes(n)}>
                {n} {tr.min}
              </button>
            ))}
          </div>
        )}
      </div>
      <p>
        {finished
          ? tr.warmupStats(
              finished.length,
              minutes,
              finished.reduce((a, b) => a + b.summary.attempts, 0),
            )
          : tr.warmupHint}
      </p>
      <div className="blocks">
        {(finished ? program.slice(0, finished.length) : program).map((p, i) => {
          const b = finished?.[i]
          const content = (
            <>
              <span className="mono">{String(i + 1).padStart(2, "0")}</span>
              <div className="tiny">
                <Chart mini profile={p} options={settings.options} />
              </div>
              <strong>{p.name}</strong>
              {b ? (
                <>
                  <small>
                    {tr.pass} {b.summary.passed} {tr.of} {b.summary.attempts}
                  </small>
                  <b>{b.summary.completed ? tr.percent(b.summary.mean) : "—"}</b>
                  <Icon name="right" />
                </>
              ) : (
                <small>{tr.minuteBlock}</small>
              )}
            </>
          )
          return b ? (
            <button key={p.id} onClick={() => review(b)}>
              {content}
            </button>
          ) : (
            <div key={p.id}>{content}</div>
          )
        })}
      </div>
      <div className="row split">
        <span className="warning">{lost ? tr.errors[lost] : ""}</span>
        <div className="row">
          {resume && !lost && <button onClick={start}>{tr.restart}</button>}
          <button className="primary" data-main onClick={lost ? setup : (resume ?? start)}>
            {lost ? tr.configureAxes : resume ? tr.resumeWarmup : finished ? tr.restart : tr.startWarmup}
            <Icon name="arrow" />
          </button>
        </div>
      </div>
    </main>
  )
}
