import { useText, type Texts } from "./i18n"
import { useLayoutEffect, useRef, useState, type RefObject } from "react"
import { Chart, chartScale } from "./Chart"
import { both, categoryOf, fullAttack, movement } from "./catalog"
import { Coach, Breakdown, RoundList } from "./AccResults"
import { Icon } from "./Icons"
import { cue } from "./sound"
import { RollingDashboard, RollingResults } from "./Rolling"
import { carFor, carLabel } from "./rollingConfig"
import {
  clock,
  type Attempt,
  type Exercise,
  type Frame,
  type Metrics,
  type Options,
  type Snapshot,
  type Summary,
} from "./types"
import "./training.css"

export { unlockSound } from "./sound"

export type Painter = RefObject<((s: Snapshot) => void) | null>
type SessionProps = {
  simName: string
  profile: Exercise
  options: Options
  frame: Frame
  summary: Summary | null
  dispatch: (a: string) => void
  warmup?: string
}
type TrainingProps = SessionProps & { paint: Painter; snapshot: Snapshot }
type ResultsProps = SessionProps & {
  exercises: Exercise[]
  recommend: (id: string) => void
  drill: (phase: number) => void
  onReturn?: () => void
  record?: Attempt
  backLabel?: string
}

function hintLevel(options: Options, attempt: number) {
  const preferred = options.hints === "hidden" ? 3 : options.hints === "brief" ? 1 : 0
  if (options.mode !== "memory") return preferred
  return Math.max(preferred, Math.min(3, Math.floor(attempt / 2)))
}

function correction(tr: Texts, err: number, brief: boolean) {
  const arrow = err > 0 ? "↓ " : "↑ "
  const text = err > 0 ? tr.releaseBy + " " : tr.pressBy + " "
  return arrow + (brief ? "" : text) + tr.pp(Math.abs(err))
}

function Legend({ profile, best }: { profile: Exercise; best?: string }) {
  const tr = useText()
  return (
    <div className="sg-legend">
      {profile.phases.some((p) => p.pedal === "brake") && (
        <span>
          <i className="red" />
          {tr.brake}
        </span>
      )}
      {profile.phases.some((p) => p.pedal === "throttle") && (
        <span>
          <i className="green" />
          {tr.throttle}
        </span>
      )}
      <span>
        <i className="sg-white" />
        {tr.actual}
      </span>
      <span className="sg-miss">
        <i />
        {tr.outside}
      </span>
      {best && (
        <span className="sg-best">
          <i />
          {best}
        </span>
      )}
    </div>
  )
}

export function Training({
  profile,
  options,
  simName,
  frame: f,
  summary,
  dispatch,
  paint,
  snapshot,
  warmup,
}: TrainingProps) {
  const tr = useText()
  const o = options
  const variable = profile.id === "acc-hold-variable" && o.mode !== "drill"
  const waitingForRelease = variable && f.stage === "Active" && f.phase === 1
  const releaseCue = variable && f.stage === "Armed" && f.phase === 2
  const [gaugesOnly, toggle] = useState(false)
  const root = useRef<HTMLElement>(null)
  const plot = useRef<Painter["current"]>(null)
  const rolling = profile.group === "rollingStart"
  const phase = profile.phases[rolling ? 0 : f.phase]
  const scale = rolling ? 1 : chartScale(profile, o.tolerance)
  const meterActive = (id: string) => rolling ? id === "throttle" || both(profile) : id === phase.pedal
  const pause = f.stage === "Paused"
  const review = f.stage === "Feedback"
  const active = f.stage === "Active"
  const armed = f.stage === "Armed"
  const countdown = f.stage === "Countdown"
  const last = review && summary?.attempts === f.attempts ? summary.last : null
  const level = hintLevel(o, f.attempts - Number(review))
  const hidden = active && level === 3
  const fading = active && level === 2
  const countdownStart = rolling || o.signal || !movement(profile)
  const waiting = f.stage === "Prepare" ? 0.3 + o.delay : 1
  const remaining = Math.max(0.1, Math.ceil(10 * (waiting - f.elapsed)) / 10)
  const duration = phase.seconds / o.tempo
  const pedal = tr[phase.pedal]
  const releasing = phase.curve[0][1] > phase.curve[1][1]
  const attempts = f.attempts + Number(!review)
  const timer =
    o.mode === "warmup" ? clock(Math.ceil(Math.max(0, 60 - f.session_time))) : clock(f.session_time)
  const signaled = useRef(-1)
  const released = useRef(-1)

  useLayoutEffect(() => {
    if (!o.sound) return
    if (variable && f.phase === 2 && (armed || active) && released.current !== f.run_id) {
      released.current = f.run_id
      cue("release")
    } else if (f.stage === "Countdown" || (f.stage === "Prepare" && !countdownStart && !f.reason)) {
      cue("ready")
    } else if ((f.stage === "Armed" || f.stage === "Active") && signaled.current !== f.run_id) {
      cue("go")
      signaled.current = f.run_id
    } else if (f.stage === "Feedback") cue("finish")
  }, [f.stage, f.run_id, f.reason, o.sound, countdownStart, variable, armed, active, f.phase])

  useLayoutEffect(() => {
    const r = root.current!
    const bars = Array.from(r.querySelectorAll<HTMLElement>(".sg-meter"))
    const digits = bars.map((e) => e.querySelector("strong")!)
    const guide = r.querySelector<HTMLElement>(".sg-guide")!
    const target = r.querySelector(".sg-goal")!
    const ramp = r.querySelector<HTMLElement>(".sg-progress > span")!
    const elapsed = profile.phases.slice(0, f.phase).reduce((sum, p) => sum + p.seconds, 0)
    const total = profile.phases.reduce((sum, p) => sum + p.seconds, 0)
    paint.current = (s) => {
      const frame = s.frame
      if (!frame || s.profile !== profile.id || frame.phase !== f.phase || frame.stage !== f.stage) return
      plot.current?.(s)
      bars.forEach((bar, i) => {
        const value = s.values[i] ?? 0
        bar.style.setProperty("--amount", Math.min(1, value / scale) * 100 + "%")
        digits[i].textContent = s.values[i] == null ? "—" : tr.pressure(value)
      })
      if (rolling) return
      const v = s.values[phase.pedal === "brake" ? 0 : 1] ?? 0
      const desired = armed ? phase.curve.at(-1)![1] : frame.target
      const ahead = fullAttack(phase) && active
      const peak = phase.curve.at(-1)![1]
      const err = v - desired
      const inactive = phase.pedal === "brake" ? 1 : 0
      const overlap = both(profile) && (s.values[inactive] ?? 0) > o.tolerance + 1e-9
      const good = !overlap && (ahead ? Math.max(-err, v - peak) : Math.abs(err)) <= o.tolerance + 1e-9
      const low = Math.max(0, desired - o.tolerance)
      const high = Math.min(scale, (ahead ? peak : desired) + o.tolerance)
      const progress = (elapsed + phase.seconds * frame.progress) / total
      r.style.setProperty("--target", (100 * desired) / scale + "%")
      r.style.setProperty("--low", (100 * low) / scale + "%")
      r.style.setProperty("--band", (100 * (high - low)) / scale + "%")
      r.style.setProperty("--visibility", String(hidden ? 0 : fading ? Math.max(0, 1 - 1.5 * progress) : 1))
      guide.dataset.good = String(good)
      if (overlap) guide.textContent = inactive === 1 ? tr.liftGas : tr.liftBrake
      else if (good) guide.textContent = level === 0 ? tr.inRange : "✓"
      else guide.textContent = correction(tr, err, level > 0)
      target.textContent = tr.pressure(ahead ? peak : desired)
      ramp.style.transform = "scaleX(" + progress + ")"
    }
    paint.current(snapshot)
    return () => {
      paint.current = null
    }
  }, [paint, f.phase, f.stage, phase, profile, scale, o.tolerance, armed, hidden, fading, level, tr, rolling])

  return (
    <main
      className={
        "sg-run" +
        (gaugesOnly ? " is-scales" : "") +
        (waitingForRelease ? " wait-release" : "") +
        (releaseCue ? " release-now" : "")
      }
      ref={root}
    >
      <div className="row split sg-top">
        <div>
          <div className="eyebrow">
            {simName} · {rolling
              ? o.simulator_id === "universal" ? carLabel(carFor(o)) : carFor(o).name
              : tr.scopes[categoryOf(profile.id)] + " · " + (warmup || tr.modes[o.mode])}
          </div>
          <h2>{hidden || fading ? tr.byMemory : profile.name}</h2>
        </div>
        <div className="row sg-counters">
          {o.mode === "memory" && <span className="positive">{tr.hintNames[level]}</span>}
          {o.mode === "offset" && (
            <span>
              {tr.release} {attempts <= 5 ? tr.normal : attempts <= 10 ? tr.earlier100 : tr.earlier200}
            </span>
          )}
          <span>
            {tr.attempt}{" "}
            <b>
              {attempts}
              {o.mode === "stability" && " / 10"}
              {o.mode === "offset" && " / 15"}
            </b>
          </span>
          <span>
            {tr.streak} <b>{summary?.streak ?? 0}</b>
          </span>
          <span className="mono">{timer}</span>
          {!rolling && (
            <button aria-pressed={gaugesOnly} onClick={() => toggle(!gaugesOnly)}>
              {gaugesOnly ? tr.withGraph : tr.gauges}
            </button>
          )}
        </div>
      </div>
      <div className="sg-board">
        {(["brake", "throttle"] as const).map((id) => (
          <section key={id} className={"sg-meter sg-" + id + (meterActive(id) ? " is-current" : "")}>
            <span className="eyebrow">{tr[id]}</span>
            <strong>—</strong>
            <div className="sg-gauge">
              <div className="sg-fill" />
              <div className="sg-grid" />
              <div className="sg-value" />
              {rolling && f.rolling && (f.stage === "Prepare" || countdown) &&
                id === (both(profile) ? "brake" : "throttle") && (
                  <div className="sg-line" style={{ bottom: 100 * f.rolling.target_pedal + "%" }} />
                )}
              {!rolling && !pause && !review && phase.pedal === id && (
                <>
                  <div className="sg-band" />
                  <div className="sg-line" />
                </>
              )}
              {[1, 0.75, 0.5, 0.25, 0].map((y) => (
                <span key={y} style={{ bottom: y * 100 + "%" }}>
                  {tr.number(y * scale * 100)}
                </span>
              ))}
            </div>
          </section>
        ))}
        <section className="sg-center">
          {rolling ? (
            <RollingDashboard
              frame={f}
              options={o}
              last={last}
              live={plot}
              resume={() => dispatch("resume")}
            />
          ) : (
            <>
              <div className="sg-guidance">
                {pause && (
                  <>
                    <h1>{tr.pause}</h1>
                    <p>{tr.message(f.reason)}</p>
                    <button className="primary" data-main onClick={() => dispatch("resume")}>
                      {tr.resume} <Icon name="arrow" />
                    </button>
                  </>
                )}
                {review && last && (
                  <>
                    <h1 className={last.passed ? "positive" : "negative"}>
                      {last.passed ? tr.pass : tr.fail}
                      {last.phases.length > 0 && <span> · {tr.percent(last.accuracy)}</span>}
                    </h1>
                    <p>
                      {last.issues
                        .slice(0, 2)
                        .map((k) => tr.issues[k])
                        .join(" · ") || tr.allPassed}
                    </p>
                    {last.acc?.release_reaction != null && (
                      <span>
                        {tr.releaseReaction} {Math.round(last.acc.release_reaction * 1000)} {tr.ms}
                      </span>
                    )}
                    {last.reaction != null && (
                      <span className="muted">
                        {tr.reaction} {Math.round(last.reaction * 1000)} {tr.ms}
                      </span>
                    )}
                  </>
                )}
                <div hidden={review || pause}>
                  <div className="sg-step">
                    <span className="eyebrow">
                      {tr.phase} {f.phase + 1} / {profile.phases.length}
                    </span>
                    {active && !waitingForRelease && !hidden && (
                      <span className="mono">
                        {tr.seconds(f.elapsed)} / {tr.seconds(duration)}
                      </span>
                    )}
                  </div>
                  <h1>
                    {releaseCue
                      ? tr.releaseNow
                      : waitingForRelease
                        ? tr.waitCue
                        : hidden || fading
                          ? pedal
                          : active
                            ? phase.name
                            : armed
                              ? releasing
                                ? tr.releasing
                                : tr.pressing
                              : countdown
                                ? tr.startsIn + " " + tr.fixed(remaining) + (" " + tr.sec)
                                : tr.initialPosition}
                  </h1>
                  <div className="sg-correction" hidden={hidden}>
                    <span>
                      {pedal} <b className="sg-goal" />
                    </span>
                    <span className="sg-guide" hidden={!active} />
                    {!active && (
                      <span>
                        {releaseCue
                          ? tr.onCue
                          : armed
                            ? tr.within + " " + tr.seconds(duration)
                            : countdown
                              ? tr.hold
                              : tr.message(f.reason) || tr.hold + " " + tr.fixed(remaining) + (" " + tr.sec)}
                      </span>
                    )}
                  </div>
                </div>
              </div>
              <div className="sg-live-plot" hidden={gaugesOnly}>
                <Chart
                  profile={profile}
                  options={o}
                  focus={active ? f.phase : undefined}
                  live={plot}
                  attempt={last ?? undefined}
                  blind={hidden || fading}
                />
                <div className="sg-key">
                  <Legend profile={profile} />
                  <span>
                    {tr.tolerancePlus}
                    {tr.pp(o.tolerance)}
                  </span>
                </div>
              </div>
              <div className="sg-progress">
                <span />
              </div>
            </>
          )}
        </section>
      </div>
      <div className="row sg-controls">
        {!pause && !(review && !o.auto_repeat) && (
          <button onClick={() => dispatch("pause")}>
            <Icon name="pause" />
            {tr.pause}
          </button>
        )}
        <button
          data-main={review && !o.auto_repeat ? true : undefined}
          className={review && !o.auto_repeat ? "primary" : ""}
          onClick={() => dispatch("repeat")}
        >
          <Icon name="repeat" />
          {tr.repeat}
        </button>
        {o.mode !== "offset" && (
          <button onClick={() => dispatch("next")}>
            <Icon name="forward" />
            {tr.next}
          </button>
        )}
        <button onClick={() => dispatch("stop")}>
          <Icon name="stop" />
          {tr.stop}
        </button>
      </div>
    </main>
  )
}

function recommendation(tr: Texts, m: Metrics | undefined, tolerance: number) {
  if (!m) return tr.finishPhase
  const problem = m.issues.find((k) => k !== "Outside")
  if (problem) return tr.tips[problem] ?? tr.tips.Outside
  if (Math.abs(m.end_error) > tolerance) {
    return tr.endCorrection(m.end_error)
  }
  if (m.accuracy < 0.8) return tr.tips.Outside
  return tr.repeatPhase
}

function PhaseDetails({ m }: { m: Metrics }) {
  const tr = useText()
  return (
    <details className="sg-details" open={m.acc != null}>
      <summary>{tr.phaseMetrics}</summary>
      <dl>
        {m.acc && (
          <>
            <dt>{tr.pedalPeak}</dt>
            <dd>{tr.pressure(m.acc.peak_input)}</dd>
          </>
        )}
        {m.acc?.reached != null && (
          <>
            <dt>{tr.buildUp}</dt>
            <dd>
              {Math.round(m.acc.reached * 1000)} {tr.ms}
            </dd>
          </>
        )}
        {m.acc?.release_delta != null && (
          <>
            <dt>{tr.releaseDelta}</dt>
            <dd>
              {Math.round(m.acc.release_delta * 1000)} {tr.ms}
            </dd>
          </>
        )}
        <dt>{tr.timeIn}</dt>
        <dd>{tr.percent(m.time_in)}</dd>
        <dt>{tr.peakError}</dt>
        <dd>{tr.pp(m.peak)}</dd>
        <dt>{tr.atEnd}</dt>
        <dd>{tr.pp(m.end_error)}</dd>
        <dt>{tr.jerks}</dt>
        <dd>{tr.pp(m.roughness)}</dd>
        {m.speed != null && (
          <>
            <dt>{tr.speed}</dt>
            <dd>
              {tr.pp(m.speed)}
              {tr.perSecond}
            </dd>
          </>
        )}
      </dl>
      {m.issues.length > 0 && <p>{m.issues.map((k) => tr.issues[k]).join(" · ")}</p>}
    </details>
  )
}

function samePhases(a: Exercise, b: Exercise) {
  // Display names may differ across versions or languages.
  const goal = (p: Exercise) =>
    p.phases.map(({ pedal, seconds, curve, kind, peak_attack }) => [pedal, seconds, curve, kind, peak_attack])
  return a.id === b.id && JSON.stringify(goal(a)) === JSON.stringify(goal(b))
}

export function Results({
  exercises,
  profile: base,
  options,
  simName,
  summary: s,
  frame,
  dispatch,
  drill,
  onReturn,
  record,
  warmup,
  backLabel,
  recommend,
}: ResultsProps) {
  const tr = useText()
  const [picked, pick] = useState<number>()
  const [choice, setCompare] = useState<string>()
  const ended =
    !backLabel &&
    (frame.exhausted ||
      (options.mode === "stability" && frame.attempts === 10) ||
      (options.mode === "offset" && frame.attempts === 15))
  useLayoutEffect(() => {
    if (ended && options.sound) cue("finish")
  }, [ended, options.sound])
  if (!s || s.attempts !== frame.attempts) return null

  if (base.group === "rollingStart")
    return (
      <RollingResults
        profile={base}
        options={options}
        summary={s}
        simName={simName}
        record={record}
        dispatch={dispatch}
        backLabel={backLabel}
      />
    )

  const last = s.last
  const saved = last?.acc?.profile
  const profile = saved ? tr.exercise(saved, options.phase, base.label_values) : base
  const sameGoal = (a?: Attempt | null) =>
    !last?.acc || (a?.acc && samePhases(last.acc.profile, a.acc.profile))
  const sessionBest = sameGoal(s.best_attempt) ? s.best_attempt : null
  if (!sameGoal(record)) record = undefined
  const compare =
    choice ?? (sessionBest?.trace.length ? "session" : record?.trace.length ? "personal" : "none")
  const best = compare === "session" ? sessionBest : compare === "personal" ? record : null
  const comparison = best?.trace.length ? best : undefined
  const weakest = s.phase_means.indexOf(Math.min(...s.phase_means))
  const selected = picked ?? Math.max(0, weakest)
  const m = last?.phases[selected]
  const recurring = Object.entries(s.phase_issues?.[selected] ?? {})
    .filter(([name, count]) => name !== "Outside" && count >= 2 && count * 3 >= s.completed)
    .sort((a, b) => b[1] - a[1])[0]
  const errors = Object.entries(s.issues).sort((a, b) => b[1] - a[1])
  const stats = [
    [tr.passed, s.passed + " / " + s.attempts],
    [tr.meanAccuracy, s.completed ? tr.percent(s.mean) : "—"],
    [tr.best, s.completed ? tr.percent(s.best) : "—"],
    [tr.bestStreak, s.top_streak],
    s.acc?.worst != null
      ? [tr.worst, tr.percent(s.acc.worst)]
      : [tr.meanError, s.completed ? tr.pp(s.mae) : "—"],
    [tr.spread, s.deviation == null ? tr.fiveRequired : tr.pp(s.deviation)],
  ]
  const issue = last?.issues[0]

  return (
    <main className="sg-results">
      <div className="row split sg-top">
        <div>
          <div className="eyebrow">
            {simName} · {tr.scopes[categoryOf(profile.id)]} · {warmup || tr.modes[options.mode]}
          </div>
          <h1>
            {tr.results} <span className="muted">/ {profile.name}</span>
          </h1>
        </div>
        <span className="mono">
          {s.completed} {tr.completed} {clock(frame.session_time)}
        </span>
      </div>
      <section className="sg-stats panel">
        {stats.map(([name, value]) => (
          <div key={name}>
            <span>{name}</span>
            <b className={s.deviation == null && name === tr.spread ? "sg-small" : undefined}>{value}</b>
          </div>
        ))}
      </section>
      {s.acc && <Coach simName={simName} summary={s} exercises={exercises} recommend={recommend} />}
      <div className="sg-review">
        <section className="panel sg-analysis">
          <div className="row split">
            <h3>{tr.lastAttempt}</h3>
            {last?.trace.length ? (
              <select
                aria-label={tr.compareWith}
                value={compare}
                onChange={(e) => setCompare(e.target.value)}
              >
                <option value="session" disabled={!sessionBest?.trace.length}>
                  {tr.sessionBest}
                </option>
                {record?.trace.length ? <option value="personal">{tr.personalBest}</option> : null}
                <option value="none">{tr.noComparison}</option>
              </select>
            ) : null}
          </div>
          <div className="sg-verdict">
            {last ? (
              <>
                <b className={last.passed ? "positive" : "negative"}>
                  {last.passed ? tr.pass : tr.fail} {last.phases.length > 0 && tr.percent(last.accuracy)}
                </b>
                {last.reaction != null && (
                  <span>
                    {tr.reaction} {Math.round(last.reaction * 1000)} {tr.ms}
                  </span>
                )}
                {last.acc?.release_reaction != null && (
                  <span>
                    {tr.releasedAfter} {Math.round(last.acc.release_reaction * 1000)} {tr.ms}
                  </span>
                )}
                {issue && <span>{tr.issues[issue]}</span>}
              </>
            ) : (
              <span>{tr.noAttemptsYet}</span>
            )}
          </div>
          <div className="sg-analysis-plot">
            <Chart
              profile={profile}
              options={options}
              focus={selected}
              attempt={last ?? undefined}
              compare={comparison}
            />
          </div>
          <Legend
            profile={profile}
            best={
              comparison
                ? (compare === "personal" ? tr.recordLabel + " " : tr.best + " ") +
                  tr.percent(comparison.accuracy)
                : undefined
            }
          />
          {s.acc && <Breakdown summary={s} />}
          <details className="sg-details">
            <summary>
              {tr.sessionErrors} {errors.length}
            </summary>
            {errors.length ? (
              errors.map(([k, count]) => (
                <div key={k} className="row split">
                  <span>{tr.issues[k]}</span>
                  <b>{count}</b>
                </div>
              ))
            ) : (
              <span>{s.completed ? tr.noErrors : tr.noData}</span>
            )}
          </details>
        </section>
        <section className="panel sg-breakdown">
          <div className="row split">
            <h3>{tr.phaseReview}</h3>
            {weakest === selected && s.phase_means.length > 1 && s.phase_means[selected] < 1 && (
              <span className="warning">{tr.weakPhase}</span>
            )}
          </div>
          <select aria-label={tr.selectReview} value={selected} onChange={(e) => pick(+e.target.value)}>
            {profile.phases.map((p, i) => (
              <option key={i} value={i}>
                {i + 1}. {p.name}
              </option>
            ))}
          </select>
          <dl>
            <dt>{tr.sessionMean}</dt>
            <dd>{s.phase_means[selected] == null ? "—" : tr.percent(s.phase_means[selected])}</dd>
            <dt>{tr.lastAttempt}</dt>
            <dd>{m ? tr.percent(m.accuracy) : "—"}</dd>
            <dt>{tr.timeTarget}</dt>
            <dd>{m ? tr.seconds(m.seconds) + " / " + tr.seconds(m.expected) : "—"}</dd>
            <dt>{tr.meanError}</dt>
            <dd>{m ? tr.pp(m.mae) : "—"}</dd>
          </dl>
          {m && <PhaseDetails m={m} />}
          <div className="sg-advice">
            <div className="eyebrow">{tr.nextStep}</div>
            {recurring ? (
              <p>
                {tr.problemCount(tr.issues[recurring[0]], recurring[1], s.completed)}. {tr.tips[recurring[0]]}
              </p>
            ) : (
              <p>
                {issue && (!m || issue === "Reaction")
                  ? (tr.tips[issue] ?? tr.tips.Outside)
                  : recommendation(tr, m, options.tolerance)}
              </p>
            )}
          </div>
          {profile.phases.length > 1 && !onReturn && options.mode !== "offset" && (
            <button onClick={() => drill(selected)}>
              {tr.drillPhase} <Icon name="arrow" />
            </button>
          )}
          {onReturn && (
            <button onClick={onReturn}>
              <Icon name="back" />
              {tr.wholeExercise}
            </button>
          )}
        </section>
      </div>
      {s.acc && <RoundList name={profile.name} summary={s} mode={options.mode} />}
      <div className="row sg-actions">
        <button onClick={() => dispatch("home")}>
          <Icon name="back" />
          {backLabel || tr.toLibrary}
        </button>
        <button data-main className="primary" onClick={() => dispatch("start")}>
          {warmup || options.mode === "warmup" ? tr.repeatTask : tr.startAgain} <Icon name="repeat" />
        </button>
      </div>
    </main>
  )
}
