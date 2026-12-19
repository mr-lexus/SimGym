import { useText } from "./i18n"
import { memo, useId, useLayoutEffect, useRef, type RefObject } from "react"
import { both, fullAttack } from "./catalog"
import type { Attempt, Exercise, Options, Phase, Snapshot } from "./types"

type Point = Attempt["trace"][number]
type Props = {
  profile: Exercise
  options: Options
  overlay?: Exercise
  mini?: boolean
  focus?: number
  attempt?: Attempt
  compare?: Attempt
  live?: RefObject<((s: Snapshot) => void) | null>
  blind?: boolean
}

export function chartScale(profile: Exercise, tolerance: number) {
  const peak = Math.max(...profile.phases.flatMap((p) => p.curve.map(([, y]) => y)))
  const top = peak + tolerance
  return top <= 0.2 ? 0.2 : top <= 0.5 ? 0.5 : 1
}

export function targetAt(phase: Phase, u: number) {
  const { curve } = phase
  let i = 1
  while (i < curve.length - 1 && curve[i][0] < u) i++
  const [x0, y0] = curve[i - 1]
  const [x1, y1] = curve[i]
  if (u === x1) return y1
  return y0 + ((y1 - y0) * (u - x0)) / (x1 - x0)
}

function layout(profile: Exercise) {
  const seconds = profile.phases.reduce((v, phase) => v + phase.seconds, 0)
  let offset = 0
  return profile.phases.map((phase) => {
    const start = offset
    const width = phase.seconds / seconds
    offset += width
    return { phase, start, width }
  })
}

const ticks = [0, 0.25, 0.5, 0.75, 1]

export const Chart = memo(function Chart({ profile, options, mini, overlay, focus, ...trace }: Props) {
  const tr = useText()
  const uid = useId()
  const scale = Math.max(
    chartScale(profile, mini ? profile.precision : options.tolerance),
    overlay ? chartScale(overlay, options.tolerance) : 0,
  )
  const segments = layout(profile)
  const duration = profile.phases.reduce((v, p) => v + p.seconds, 0) / options.tempo
  const tolerance = (100 * options.tolerance) / scale

  return (
    <div
      className={mini ? "sg-plot is-mini" : "sg-plot"}
      role={mini ? undefined : "img"}
      aria-label={mini ? undefined : tr.plotLabel}
      aria-hidden={mini}
    >
      <div className="sg-field">
        {!mini &&
          ticks.map((t) => (
            <span key={t} className="sg-y" style={{ bottom: t * 100 + "%" }}>
              {tr.pressure(scale * t)}
            </span>
          ))}
        <svg viewBox="0 0 1000 100" preserveAspectRatio="none" aria-hidden="true">
          <defs>
            <clipPath id={uid + "clip"}>
              <rect width="1000" height="100" />
            </clipPath>
            {["brake", "gas"].map((id) => (
              <linearGradient
                key={id}
                id={uid + id}
                x1="0"
                x2="0"
                y1="0"
                y2="100"
                gradientUnits="userSpaceOnUse"
              >
                <stop stopColor={"var(--" + id + ")"} stopOpacity={mini ? 0.28 : 0.11} />
                <stop offset="1" stopColor={"var(--" + id + ")"} stopOpacity={mini ? 0.045 : 0.01} />
              </linearGradient>
            ))}
          </defs>
          <path
            d={ticks.map((t) => "M0 " + t * 100 + "h1000 M" + t * 1000 + " 0v100").join(" ")}
            vectorEffect="non-scaling-stroke"
            fill="none"
            stroke="#92afc6"
            opacity={mini ? 0.09 : 0.16}
          />
          {segments.map(({ phase, start, width }, i) => {
            const x = start * 1000
            const id = phase.pedal === "brake" ? "brake" : "gas"
            const points = phase.curve.map(([u, value]) => [
              x + width * u * 1000,
              100 - (100 * value) / scale,
            ])
            const line = points.join(" ")
            const high = points
              .map(([x, y]) => [
                x,
                fullAttack(phase) ? 100 - (100 * phase.curve.at(-1)![1]) / scale - tolerance : y - tolerance,
              ])
              .join(" ")
            const low = points
              .map(([x, y]) => [x, y + tolerance])
              .reverse()
              .join(" ")
            return (
              <g key={i} color={"var(--" + id + ")"}>
                {!mini && i === focus && segments.length > 1 && (
                  <rect x={x} width={1000 * width} height="100" fill="currentColor" opacity=".06" />
                )}
                {!mini && i > 0 && (
                  <path d={"M" + x + " 0V100"} className="sg-divider" vectorEffect="non-scaling-stroke" />
                )}
                <g className="sg-target">
                  <polygon
                    points={x + ",100 " + line + " " + (x + 1000 * width) + ",100"}
                    fill={"url(#" + uid + id + ")"}
                  />
                  {!mini && (
                    <g clipPath={"url(#" + uid + "clip)"}>
                      <polygon points={high + " " + low} fill="currentColor" opacity=".2" />
                      {[high, low].map((edge) => (
                        <polyline
                          key={edge}
                          points={edge}
                          className="sg-bound"
                          vectorEffect="non-scaling-stroke"
                        />
                      ))}
                    </g>
                  )}
                  <polyline
                    points={line}
                    fill="none"
                    stroke="currentColor"
                    strokeLinejoin="round"
                    strokeLinecap="round"
                    strokeWidth={mini ? 2 : 2.5}
                    vectorEffect="non-scaling-stroke"
                  />
                </g>
              </g>
            )
          })}
          {overlay &&
            layout(overlay).map(({ phase, start, width }, i) => (
              <polyline
                key={i}
                points={phase.curve
                  .map(([u, y]) => [(start + width * u) * 1000, 100 - (100 * y) / scale])
                  .join(" ")}
                vectorEffect="non-scaling-stroke"
                stroke="#d4c2ff"
                strokeWidth="2.3"
                strokeDasharray="7 5"
                strokeLinejoin="round"
                fill="none"
              />
            ))}
        </svg>
        {!mini &&
          segments.map(({ phase, start, width }, i) => (
            <div
              key={i}
              className={"sg-label" + (focus === i ? " selected" : "")}
              style={{ left: start * 100 + "%", width: width * 100 + "%" }}
              title={trace.blind ? undefined : phase.name}
            >
              <span className="sg-name">{trace.blind ? i + 1 : phase.name}</span>
              <span className="sg-index">{trace.blind ? i + 1 : phase.name}</span>
              <span className="sg-narrow">{i + 1}</span>
            </div>
          ))}
        {!mini &&
          ticks.map((t) => (
            <span key={t} className="sg-x" style={{ left: t * 100 + "%" }}>
              {tr.number(duration * t) + (" " + tr.sec)}
            </span>
          ))}
        {!mini && (trace.live || trace.attempt || trace.compare) && (
          <Trace profile={profile} options={options} {...trace} />
        )}
      </div>
    </div>
  )
})

// Only the displayed stroke is sampled here. Scoring and the review trace come from Rust.
function Trace({ profile, options, live, attempt, compare, blind }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const cursor = useRef<HTMLDivElement>(null)
  const samples = useRef<{ id: number; points: Point[] }>({ id: -1, points: [] })

  useLayoutEffect(() => {
    const el = canvas.current!
    const ctx = el.getContext("2d")!
    const marker = cursor.current!
    const scale = chartScale(profile, options.tolerance)
    const segments = layout(profile)
    const width = options.tolerance
    const run = samples.current
    let w = 0,
      h = 0

    function draw(p: Point, prev?: Point, showCursor = false) {
      const [i, raw] = p
      const segment = segments[i]
      if (!segment) return
      const { phase, start, width: span } = segment
      const u = Math.max(0, Math.min(1, raw))
      const x = start + span * u
      const channel = phase.pedal === "brake" ? 2 : 3
      const other = channel === 2 ? 3 : 2
      const overlap = both(profile) && p[other] > width + 1e-9
      const error = targetAt(phase, u) - p[channel]
      const outside =
        overlap ||
        (fullAttack(phase) ? Math.max(error, p[channel] - phase.curve.at(-1)![1]) : Math.abs(error)) >
          width + 1e-9
      const value = Math.min(1, p[channel] / scale)
      const color = outside && !blind ? "#ffbf62" : "#f9fcff"
      if (showCursor) {
        marker.style.left = x * 100 + "%"
        marker.style.setProperty("--pos", value * 100 + "%")
        marker.style.color = color
        marker.hidden = false
      }
      if (!prev || prev[0] !== i || !w) return
      const from = (start + span * Math.max(0, Math.min(1, prev[1]))) * w
      if (overlap && !blind) {
        ctx.strokeStyle = "#ffbf6288"
        ctx.beginPath()
        ctx.moveTo(from, (1 - Math.min(1, prev[other] / scale)) * h)
        ctx.lineTo(x * w, (1 - Math.min(1, p[other] / scale)) * h)
        ctx.stroke()
      }
      ctx.strokeStyle = color
      ctx.beginPath()
      ctx.moveTo(from, (1 - Math.min(1, prev[channel] / scale)) * h)
      ctx.lineTo(x * w, (1 - value) * h)
      ctx.stroke()
    }
    function redraw() {
      const dpr = window.devicePixelRatio || 1
      w = el.clientWidth
      h = el.clientHeight - 6
      el.width = Math.round(w * dpr)
      el.height = Math.round((h + 6) * dpr)
      ctx.scale(dpr, dpr)
      ctx.translate(0, 3)
      ctx.lineCap = "round"
      ctx.lineWidth = 2.3
      marker.hidden = true
      if (compare?.trace.length) {
        ctx.strokeStyle = "#82baff"
        ctx.setLineDash([5, 6])
        ctx.beginPath()
        compare.trace.forEach(([i, u, brake, throttle], j) => {
          const segment = segments[i]
          if (!segment) return
          const x = (segment.start + segment.width * u) * w
          const actual = segment.phase.pedal === "brake" ? brake : throttle
          const y = (1 - Math.min(1, actual / scale)) * h
          if (compare.trace[j - 1]?.[0] !== i) ctx.moveTo(x, y)
          else ctx.lineTo(x, y)
        })
        ctx.stroke()
        ctx.setLineDash([])
      }
      const points = attempt?.trace ?? run.points
      points.forEach((p, i) => {
        draw(p, points[i - 1], !!live && !attempt && i === points.length - 1)
      })
    }
    const observer = new ResizeObserver(redraw)
    observer.observe(el)
    redraw()
    if (live) {
      live.current = (s) => {
        const f = s.frame
        if (!f || s.profile !== profile.id || attempt) return
        if (f.run_id !== run.id) {
          run.points = []
          run.id = f.run_id
          redraw()
        }
        if (f.stage !== "Active") return
        const point: Point = [f.phase, f.progress, s.values[0] ?? 0, s.values[1] ?? 0]
        draw(point, run.points.at(-1), true)
        run.points.push(point)
      }
    }
    return () => {
      observer.disconnect()
      if (live) live.current = null
    }
  }, [live, profile, options.tolerance, attempt, compare, blind])

  return (
    <>
      <canvas ref={canvas} />
      <div className="sg-cursor" hidden ref={cursor} />
    </>
  )
}
