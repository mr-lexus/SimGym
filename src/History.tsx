import { useText, type Texts } from "./i18n"
import { useState } from "react"
import { bestRow, categoryOf, comparable, effective, movement } from "./catalog"
import { Icon } from "./Icons"
import { clock, type Exercise, type HistoryRow, type Options } from "./types"
import { rollingConditions } from "./Rolling"
import { carFor } from "./rollingConfig"
import "./history.css"

type Props = {
  rows: HistoryRow[]
  all: Exercise[]
  review: (row: HistoryRow) => void
  home: () => void
}

const exerciseKey = (o: Options) => o.profile

function conditions(tr: Texts, p: Exercise, o: Options) {
  if (p.group === "rollingStart") return rollingConditions(tr, o)
  const hints = { full: tr.withHints, brief: tr.brief, hidden: tr.noHints }
  const task =
    o.mode === "drill" && o.phase !== null
      ? tr.phase + " " + (o.phase + 1) + " · " + p.phases[0].name
      : tr.modes[o.mode]
  const labels = [task, tr.number(o.tempo) + "×", tr.width(o)]
  if (!o.profile_version) labels.push(tr.archive)
  if (movement(p)) labels.push(o.signal ? tr.onCue : tr.byMotion)
  labels.push(hints[o.hints])
  return labels.join(" · ")
}

function Trend({ rows }: { rows: HistoryRow[] }) {
  const tr = useText()
  const completed = rows.filter((r) => r.completed)
  const series = completed.slice(0, 20).reverse()
  const last = series.at(-1)
  if (!last) return <p className="progress-note">{tr.finishForMean}</p>
  const delta = Math.round((last.mean - series[0].mean) * 1000) / 10
  const low = Math.min(80, Math.floor(Math.min(...series.map((r) => r.mean)) * 10) * 10)
  const top = Math.max(low + 20, Math.ceil(Math.max(...series.map((r) => r.mean)) * 10) * 10)
  const points = series.map((r, i) => ({
    x: (i * 100) / (series.length - 1 || 1),
    y: (100 * (top - r.mean * 100)) / (top - low),
  }))
  const line = points.map(({ x, y }) => x + "," + y).join(" ")
  return (
    <section className="progress-trend">
      <div className="row split">
        <h3>
          {tr.meanAccuracy}
          {completed.length > 20 && <small> {tr.last20}</small>}
        </h3>
        <div className="row">
          {series.length > 1 && (
            <span className={delta > 0 ? "positive" : delta < 0 ? "negative" : "muted"} title={tr.trendDelta}>
              {delta > 0 ? "+" : ""}
              {tr.number(delta)} {tr.points}
            </span>
          )}
          <strong>{tr.percent(last.mean)}</strong>
        </div>
      </div>
      {series.length === 1 ? (
        <p className="progress-note">{tr.repeatToCompare}</p>
      ) : (
        <>
          <div
            className="progress-plot"
            role="img"
            aria-label={tr.trendLabel + " " + series.map((r) => tr.percent(r.mean)).join(", ")}
          >
            {[0, 50, 100].map((y) => (
              <span className="progress-grid" key={y} style={{ top: y + "%" }}>
                <span>{top - ((top - low) * y) / 100}%</span>
              </span>
            ))}
            <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
              <defs>
                <linearGradient id="progress-fill" x1="0" x2="0" y1="0" y2="1">
                  <stop stopColor="currentColor" stopOpacity=".23" />
                  <stop offset="1" stopColor="currentColor" stopOpacity=".01" />
                </linearGradient>
              </defs>
              <polygon points={"0,100 " + line + " 100,100"} fill="url(#progress-fill)" />
              <polyline
                points={line}
                fill="none"
                stroke="currentColor"
                strokeWidth="2.5"
                vectorEffect="non-scaling-stroke"
                strokeLinejoin="round"
              />
            </svg>
            {points.map(({ x, y }, i) => (
              <span
                className="progress-dot"
                key={series[i].id}
                style={{ left: x + "%", top: y + "%" }}
                title={tr.date(series[i]) + " · " + tr.time(series[i]) + " · " + tr.percent(series[i].mean)}
              />
            ))}
          </div>
          <div className="row split progress-axis">
            <span>
              {tr.date(series[0])} · {tr.time(series[0])}
            </span>
            <span>
              {tr.date(last)} · {tr.time(last)}
            </span>
          </div>
        </>
      )}
    </section>
  )
}

function Empty({ home }: Pick<Props, "home">) {
  const tr = useText()
  return (
    <main className="progress-empty">
      <div className="progress-flag" aria-hidden="true">
        <svg viewBox="0 0 80 80" fill="none">
          <path d="M12 69 26 10" stroke="currentColor" strokeWidth="4" strokeLinecap="round" />
          <g transform="translate(30 12) skewX(-13)">
            {[0, 1, 2, 3].map((y) =>
              [0, 1, 2, 3, 4].map((x) => (
                <rect
                  x={9 * x}
                  y={9 * y}
                  width="9"
                  height="9"
                  key={y * 5 + x}
                  fill="currentColor"
                  opacity={(x + y) % 2 ? 0.14 : 1}
                />
              )),
            )}
          </g>
        </svg>
      </div>
      <div className="eyebrow">{tr.progressCaption}</div>
      <h1>{tr.firstAttempt}</h1>
      <p>{tr.historyHint}</p>
      <button data-main className="primary" onClick={home}>
        {tr.chooseExercise} <Icon name="arrow" />
      </button>
    </main>
  )
}

export function History({ rows, all, review, home }: Props) {
  const tr = useText()
  const [picked, pick] = useState<number>()
  const [filtered, filter] = useState(false)
  const [limit, setLimit] = useState(20)
  const catalog = new Map(all.map((p) => [p.id, p]))
  const available = rows.filter((r) => catalog.has(r.options.profile))
  const selected = available.find((r) => r.id === picked) ?? available[0]
  if (!selected) return <Empty home={home} />

  const o = selected.options
  const base = catalog.get(o.profile)!
  const p = effective(base, o)
  const exercises = new Set(available.map((r) => exerciseKey(r.options)))
  const variants: HistoryRow[] = []
  for (const r of available) {
    if (
      exerciseKey(r.options) === exerciseKey(o) &&
      !variants.some((v) => comparable(r, effective(base, v.options), v.options))
    )
      variants.push(r)
  }
  const matches = available.filter((r) => comparable(r, p, o))
  const record = bestRow(matches, p, o)
  const streak = matches.reduce((max, r) => Math.max(max, r.top_streak), 0)
  const passed = matches.reduce((sum, r) => sum + r.passed, 0)
  const attempts = matches.reduce((sum, r) => sum + r.attempts, 0)
  const visible = filtered ? matches : available
  const total = Math.floor(available.reduce((sum, r) => sum + r.seconds, 0))
  function choose(id: number) {
    pick(id)
    filter(true)
    setLimit(20)
  }
  return (
    <main className="progress-page">
      <div className="row split progress-heading">
        <h1>{tr.progress}</h1>
        <span className="row muted">
          <Icon name="clock" size={17} />
          {tr.total} {total >= 3600 && Math.floor(total / 3600) + (" " + tr.hour + " ")}
          {Math.floor((total % 3600) / 60)} {tr.min} {total % 60} {tr.sec}
        </span>
      </div>
      <div className="progress-controls">
        <select
          aria-label={tr.exerciseLabel}
          value={exerciseKey(o)}
          onChange={(e) => choose(available.find((r) => exerciseKey(r.options) === e.target.value)!.id)}
        >
          {[...exercises].map((id) => (
            <option value={id} key={id}>
              {catalog.get(id)!.name}
            </option>
          ))}
        </select>
        <select
          aria-label={tr.conditions}
          value={selected.id}
          title={conditions(tr, p, o)}
          onChange={(e) => choose(+e.target.value)}
        >
          {variants.map((r) => (
            <option value={r.id} key={r.id}>
              {conditions(tr, effective(base, r.options), r.options)}
            </option>
          ))}
        </select>
      </div>
      <div className="panel progress-overview">
        <Trend rows={matches} />
        <section className="progress-stats">
          {record ? (
            <button className="progress-record" onClick={() => review(record)}>
              <span>
                <Icon name="star" size={15} />
                {tr.personalBest}
              </span>
              <strong>{tr.percent(record.best)}</strong>
              <small>{tr.date(record)}</small>
              <Icon name="right" />
            </button>
          ) : (
            <p className="muted">{tr.noRecord}</p>
          )}
          <div className="row split">
            <span>{tr.bestStreak}</span>
            <strong>{tr.streakText(streak)}</strong>
          </div>
          <div className="row split">
            <span>{tr.passed}</span>
            <strong>
              {passed} {tr.of} {attempts}
            </strong>
          </div>
        </section>
      </div>
      <div className="row split progress-heading">
        <h2>
          {tr.history} <span>{visible.length}</span>
        </h2>
        <button
          className="progress-filter"
          aria-pressed={filtered}
          onClick={() => {
            filter(!filtered)
            setLimit(20)
          }}
        >
          {filtered && <Icon name="check" size={15} />}
          {tr.matchingOnly}
        </button>
      </div>
      <section className="progress-list">
        <div className="progress-cols">
          <span>{tr.dateLabel}</span>
          <span>{tr.exerciseLabel}</span>
          <span>{visible.some((row) => row.options.profile.startsWith("rolling-")) ? tr.conditions : tr.paceWidth}</span>
          <span>{tr.passed}</span>
          <span>{tr.accuracy}</span>
          <span>{tr.best}</span>
        </div>
        {visible.slice(0, limit).map((row, i) => {
          const item = effective(catalog.get(row.options.profile)!, row.options)
          const rolling = item.group === "rollingStart" ? row.options.rolling : undefined
          return (
            <button
              key={row.id}
              className="progress-cols"
              data-main={i === 0 || undefined}
              title={conditions(tr, item, row.options)}
              onClick={() => review(row)}
            >
              <span>
                {tr.date(row)}
                <small>
                  {tr.time(row)} · {clock(row.seconds)}
                </small>
              </span>
              <span className="progress-exercise">
                <Icon name={item.group} />
                <span>
                  {item.name}
                  <small>
                    {rolling
                      ? carFor(row.options).name
                      : (row.options.mode === "drill" ? item.phases[0].name : tr.scopes[categoryOf(item.id)]) +
                        " · " + tr.modes[row.options.mode]}
                  </small>
                </span>
              </span>
              <span>
                {rolling ? (
                  <>{tr.number(rolling.speed)} {tr.rolling.kmh}<small>{tr.number(rolling.sprint)} {tr.sec}</small></>
                ) : (
                  <>{tr.number(row.options.tempo)}×<small>{tr.width(row.options)}</small></>
                )}
              </span>
              <span>
                {row.passed} / {row.attempts}
              </span>
              <span>
                {row.completed ? tr.percent(row.mean) : "—"}
                {row.deviation !== null && (
                  <small title={tr.accuracySpread}>
                    σ {tr.number(row.deviation * 100)} {tr.points}
                  </small>
                )}
              </span>
              <span className={row.id === record?.id ? "positive" : ""}>
                {row.completed ? tr.percent(row.best) : "—"}
              </span>
              <Icon name="right" size={17} />
            </button>
          )
        })}
      </section>
      <div className="row split progress-heading">
        <button onClick={home}>
          <Icon name="back" />
          {tr.toLibrary}
        </button>
        {visible.length > limit && <button onClick={() => setLimit(limit + 20)}>{tr.showMore}</button>}
      </div>
    </main>
  )
}
