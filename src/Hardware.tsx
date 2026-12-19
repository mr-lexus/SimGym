import { useText } from "./i18n"
import { useEffect, useRef, useState } from "react"
import {
  type Control,
  type Binding,
  type Device,
  type Settings,
  type Rig,
  type Reading,
  type Snapshot,
} from "./types"
import { Icon } from "./Icons"
import * as api from "./api"

const axisList: Control[] = ["brake", "throttle"]
const directInputAxes = ["X", "Y", "Z", "RX", "RY", "RZ"]
const padKeys = ["A", "B", "X", "Y", "LB", "RB", "Back", "Start", "LS", "RS"]
const buttonName = (id: string, n: number, label: string) =>
  n >= 128
    ? "POV " + (1 + Math.floor((n - 128) / 4)) + " " + "↑→↓←"[n % 4]
    : id.startsWith("xinput:") && padKeys[n]
      ? padKeys[n]
      : label + " " + (n + 1)
const rest = (b: Binding) => (b.invert ? b.max : b.min)
const pressed = (b: Binding) => (b.invert ? b.min : b.max)
function calibrated(b: Binding, first: number, last: number): Binding {
  return {
    ...b,
    min: Math.min(first, last),
    max: Math.max(first, last),
    invert: first === last ? b.invert : first > last,
  }
}
const axisId = (id: string, n: number) => id + ":" + n
type Capture = {
  mode: "axis" | "noise" | "button"
  name: string
  until: number
  initial: Reading[]
  min: number
  max: number
}
type Props = {
  initial: Settings
  devices: Device[]
  snap: Snapshot
  close: (s?: Settings) => Promise<void>
  fail: (e: unknown) => void
}

export function Hardware({ initial, devices, snap, close, fail }: Props) {
  const tr = useText()
  const [settings, setSettings] = useState(initial)
  const otherMode = useRef(new Map<number, Pick<Rig, "brake" | "throttle">>())
  const [tab, setTab] = useState<"axes" | "buttons">("axes")
  const [control, select] = useState<Control>("brake")
  const [capture, listen] = useState<Capture | null>(null)
  const [msg, message] = useState("")
  const [preview, show] = useState<Snapshot["values"]>([null, null, null])
  const rig = settings.rigs[settings.active]
  const labels: Record<string, string> = tr.controls
  const combined = rig.combined_pedals
  const b = rig[control]
  const dev = devices.find((d) => d.id === b?.id)
  // DirectInput names follow the Windows language. Keep the driver's name in the tooltip.
  function axisName(d: Device, a: Device["axes"][number]) {
    if (d.id.startsWith("xinput:")) return a.name
    const axis = directInputAxes[a.slot]
    return axis ? tr.axis + " " + axis : tr.slider + " " + (a.slot - directInputAxes.length + 1)
  }
  const raw = snap.raw.find((d) => d.valid && d.id === b?.id)
  const value = b && raw && raw.present & (1 << b.slot) ? raw.axes[b.slot] : undefined
  const change = (x: Partial<Rig>) =>
    setSettings((s) => ({ ...s, rigs: s.rigs.map((r, i) => (i === s.active ? { ...r, ...x } : r)) }))
  function cancel() {
    listen(null)
    message("")
  }
  function bind(binding: Binding | null) {
    change({ [control]: binding })
  }
  function setPair(point: "neutral" | Control, value: number) {
    if (!rig.brake || !rig.throttle) return
    const center = point === "neutral" ? value : rest(rig.brake)
    function half(axis: Binding, pedal: Control) {
      // An unrecorded endpoint must follow neutral until that pedal is pressed.
      const end = point === pedal ? value : axis.min === axis.max ? center : pressed(axis)
      return calibrated({ ...axis, center }, center, end)
    }
    change({
      brake: half(rig.brake, "brake"),
      throttle: half(rig.throttle, "throttle"),
    })
  }
  function newPair(axis: Binding | null) {
    const empty = axis && { ...axis, min: axis.center, max: axis.center }
    change({ combined_pedals: true, brake: empty, throttle: empty && { ...empty, invert: true } })
  }
  function toggleCombined() {
    cancel()
    const saved = otherMode.current.get(settings.active)
    otherMode.current.set(settings.active, { brake: rig.brake, throttle: rig.throttle })
    if (saved) change({ ...saved, combined_pedals: !combined })
    else if (combined) change({ combined_pedals: false, brake: null, throttle: null })
    else newPair(b)
  }
  function endpoint(k: "min" | "max", value: number) {
    if (!b) return
    bind(calibrated(b, k === "min" ? value : rest(b), k === "max" ? value : pressed(b)))
  }
  function assign(key: string) {
    cancel()
    for (const d of devices)
      for (const a of d.axes)
        if (key === axisId(d.id, a.slot)) {
          const setAxis = combined ? newPair : bind
          setAxis({
            id: d.id,
            slot: a.slot,
            min: a.min,
            max: a.max,
            center: Math.round((a.max + a.min) / 2),
            invert: false,
            low: 0.01,
            high: 0,
            tau: 0,
            noise: 0,
          })
          return
        }
    if (combined) newPair(null)
    else bind(null)
  }
  function begin(mode: Capture["mode"], name: string) {
    listen({
      mode,
      name,
      until: performance.now() + (mode === "noise" ? 1500 : 6000),
      initial: snap.raw,
      min: Infinity,
      max: -Infinity,
    })
    message(mode === "noise" ? tr.holdStill : mode === "axis" ? tr.moveAxis : tr.pressButton)
  }
  useEffect(() => {
    if (tab === "buttons") return
    let stale = false
    void api
      .preview(rig)
      .then((a) => {
        if (!stale) show(a)
      })
      .catch(fail)
    return () => {
      stale = true
    }
  }, [rig, tab, snap.seq, fail])
  useEffect(() => {
    void api.learning(capture !== null).catch(fail)
    return () => {
      if (capture) void api.learning(false).catch(fail)
    }
  }, [capture, fail])
  useEffect(() => {
    if (!capture) return
    if (capture.mode === "noise" && value !== undefined) {
      capture.min = Math.min(value, capture.min)
      capture.max = Math.max(value, capture.max)
    }
    if (performance.now() > capture.until) {
      listen(null)
      if (capture.mode === "noise" && b && isFinite(capture.min) && b.max > b.min) {
        const noise = (capture.max - capture.min) / (b.max - b.min)
        if (noise > 0.05) {
          message(tr.noisyAxis)
          return
        }
        bind({ ...b, noise })
        message(tr.noiseRange + " " + tr.fixed(noise * 100, 2) + (" " + tr.points))
      } else message(tr.noSignal)
      return
    }
    if (capture.mode === "noise") return
    const candidates: { key: string; amount: number }[] = []
    for (const r of snap.raw) {
      const base = capture.initial.find((x) => x.id === r.id && x.valid)
      const d = devices.find((d) => d.id === r.id)
      if (!r.valid || !base || !d) continue
      if (capture.mode === "button") {
        const code = r.down.find((n) => !base.down.includes(n))
        if (code === undefined) continue
        const occupied = Object.entries(rig.buttons).find(
          ([key, k]) => key !== capture.name && k.id === r.id && k.code === code,
        )
        listen(null)
        if (occupied) {
          message(tr.occupied + " " + labels[occupied[0]])
          return
        }
        change({ buttons: { ...rig.buttons, [capture.name]: { id: r.id, code } } })
        message("")
        return
      }
      for (const a of d.axes) {
        if (!(base.present & r.present & (1 << a.slot))) continue
        const amount = Math.abs(r.axes[a.slot] - base.axes[a.slot]) / (a.max - a.min)
        if (amount > 0.05) candidates.push({ key: axisId(r.id, a.slot), amount })
      }
    }
    candidates.sort((a, b) => b.amount - a.amount)
    if (candidates.length && candidates[0].amount > (candidates[1]?.amount ?? 0) * 1.8)
      assign(candidates[0].key)
  }, [snap.seq, capture])
  const switches = ["axes", "buttons"] as const
  const real = preview[control === "brake" ? 0 : 1]
  function addProfile() {
    cancel()
    const n = settings.rigs.length + 1
    const next: Rig = {
      name: tr.profile + " " + n,
      combined_pedals: false,
      brake: null,
      throttle: null,
      hz: 250,
      buttons: {},
    }
    setSettings({ ...settings, active: n - 1, rigs: [...settings.rigs, next] })
  }
  return (
    <main className="setup">
      <div className="headline">
        <h1>{tr.hardware}</h1>
        <div className="row">
          <select
            aria-label={tr.rigLabel}
            value={settings.active}
            onChange={(e) => {
              cancel()
              setSettings({ ...settings, active: +e.target.value })
            }}
          >
            {settings.rigs.map((r, i) => (
              <option value={i} key={i}>
                {r.name}
              </option>
            ))}
          </select>
          <button
            className="square"
            title={tr.createRig}
            disabled={settings.rigs.length >= 32}
            onClick={addProfile}
          >
            <Icon name="plus" />
          </button>
        </div>
      </div>
      <div className="setup-grid">
        <aside className="hardware-side">
          <label>
            {tr.rigName}
            <input value={rig.name} maxLength={40} onChange={(e) => change({ name: e.target.value })} />
          </label>
          <label>
            {tr.rate}
            <select value={rig.hz} onChange={(e) => change({ hz: +e.target.value })}>
              {[250, 500, 1000].map((n) => (
                <option key={n} value={n}>
                  {n} {tr.hz}
                </option>
              ))}
            </select>
          </label>
          <div className="eyebrow">
            {tr.devices} {devices.length}
          </div>
          {devices.map((d) => (
            <div key={d.id} className="device">
              <strong>
                <i className={d.error ? "red" : "green"} />
                {d.name}
              </strong>
              <small>
                {tr.axes} {d.axes.length} {tr.buttonsCount} {d.buttons} · POV {d.pov}
              </small>
              {d.error && <small className="warning">{tr.message(d.error)}</small>}
            </div>
          ))}
          {!devices.length && <p className="warning">{tr.plugIn}</p>}
        </aside>
        <section className="panel equipment">
          <nav className="tabs">
            {switches.map((t) => (
              <button
                key={t}
                aria-pressed={tab === t}
                onClick={() => {
                  cancel()
                  setTab(t)
                }}
              >
                {tr[t]}
              </button>
            ))}
            {tab === "axes" && (
              <label className="checkbox combined">
                <input type="checkbox" checked={combined} onChange={toggleCombined} />
                {tr.combined}
              </label>
            )}
          </nav>
          {tab === "axes" && (
            <>
              <div className="segment">
                {axisList.map((k) => (
                  <button
                    key={k}
                    aria-pressed={k === control}
                    onClick={() => {
                      cancel()
                      select(k)
                    }}
                  >
                    {tr[k]} {rig[k] && rig[k].min < rig[k].max ? "✓" : ""}
                  </button>
                ))}
              </div>
              <div className="row selector">
                <select
                  aria-label={tr.axis}
                  title={dev?.axes.find((a) => a.slot === b?.slot)?.name}
                  value={b ? axisId(b.id, b.slot) : ""}
                  onChange={(e) => assign(e.target.value)}
                >
                  <option value="">{tr.notAssigned}</option>
                  {b && !dev?.axes.some((a) => a.slot === b.slot) && (
                    <option value={axisId(b.id, b.slot)}>{tr.disconnected}</option>
                  )}
                  {devices.map((d) => (
                    <optgroup key={d.id} label={d.name} disabled={!!d.error}>
                      {d.axes.map((a) => (
                        <option key={a.slot} value={axisId(d.id, a.slot)} title={a.name}>
                          {d.name} · {axisName(d, a)} [{a.slot + 1}]
                        </option>
                      ))}
                    </optgroup>
                  ))}
                </select>
                <button
                  disabled={!!capture || !snap.raw.some((r) => r.valid && r.present)}
                  onClick={() => begin("axis", control)}
                >
                  {tr.detectAxis}
                </button>
              </div>
              {b ? (
                <>
                  <div className="readout">
                    <span>
                      {tr.signal} <b>{value ?? "—"}</b>
                    </span>
                    <meter min={0} max={1} value={real ?? 0} />
                    <strong>{real == null ? "—" : tr.percent(real)}</strong>
                  </div>
                  {combined && rig.brake && rig.throttle ? (
                    <>
                      <p className="hint">{tr.pairHint}</p>
                      <div className="params calibration paired">
                        {(["neutral", "brake", "throttle"] as const).map((point) => (
                          <div className="endpoint" key={point}>
                            <label>
                              {tr[point]}
                              <input
                                type="number"
                                value={point === "neutral" ? rest(rig.brake!) : pressed(rig[point]!)}
                                onChange={(e) => setPair(point, +e.target.value)}
                              />
                            </label>
                            <button disabled={value === undefined} onClick={() => setPair(point, value!)}>
                              {tr.record}
                            </button>
                          </div>
                        ))}
                      </div>
                    </>
                  ) : (
                    <>
                      <p className="hint">{tr.calibration}</p>
                      <div className="params calibration">
                        {(["min", "max"] as const).map((k) => (
                          <div className="endpoint" key={k}>
                            <label>
                              {k === "min" ? tr.released : tr.pressed}
                              <input
                                type="number"
                                value={!b.invert ? b[k] : k === "min" ? b.max : b.min}
                                onChange={(e) => endpoint(k, +e.target.value)}
                              />
                            </label>
                            <button disabled={value === undefined} onClick={() => endpoint(k, value!)}>
                              {tr.record}
                            </button>
                          </div>
                        ))}
                      </div>
                    </>
                  )}
                  <div className="params calibration">
                    {(["low", "high", "tau"] as const).map((k) => (
                      <label key={k}>
                        {k === "low" ? tr.deadLow : k === "high" ? tr.deadHigh : tr.filter}
                        <input
                          type="number"
                          min={0}
                          max={25}
                          value={Number((b[k] * (k === "tau" ? 1 : 100)).toFixed(2))}
                          onChange={(e) => bind({ ...b, [k]: +e.target.value / (k === "tau" ? 1 : 100) })}
                        />
                      </label>
                    ))}
                  </div>
                  <div className="row split">
                    {combined ? (
                      <small>{tr.pairLimit}</small>
                    ) : (
                      <label className="checkbox">
                        <input
                          type="checkbox"
                          checked={b.invert}
                          onChange={() => bind({ ...b, invert: !b.invert })}
                        />
                        {tr.invert}
                      </label>
                    )}
                    <button
                      disabled={!!capture || value === undefined}
                      onClick={() => begin("noise", control)}
                    >
                      {tr.measure} {tr.fixed(b.noise * 100, 2)}%
                    </button>
                  </div>
                </>
              ) : (
                <p className="empty">{tr.chooseAxis}</p>
              )}
            </>
          )}
          {tab === "buttons" && (
            <div className="mapping">
              {Object.entries(labels).map(([k, label]) => {
                const key = rig.buttons[k]
                return (
                  <div className="row split" key={k}>
                    <span>{label}</span>
                    <button
                      className={capture?.name === k ? "listening" : ""}
                      title={
                        key ? (devices.find((d) => d.id === key.id)?.name ?? tr.disconnected) : undefined
                      }
                      data-offline={!!key && !devices.some((d) => d.id === key.id && !d.error)}
                      onClick={() => begin("button", k)}
                    >
                      {capture?.name === k
                        ? tr.listening
                        : key
                          ? buttonName(key.id, key.code, tr.button)
                          : tr.assign}
                    </button>
                    {key && (
                      <button
                        aria-label={tr.remove + " " + label}
                        className="clear"
                        onClick={() => {
                          const copy = { ...rig.buttons }
                          delete copy[k]
                          change({ buttons: copy })
                        }}
                      >
                        <Icon name="close" size={14} />
                      </button>
                    )}
                  </div>
                )
              })}
            </div>
          )}
          {msg && (
            <div className="notice">
              {msg}
              {capture && <button onClick={cancel}>{tr.cancel}</button>}
            </div>
          )}
        </section>
      </div>
      <div className="row end">
        <button onClick={() => void close()}>{tr.cancel}</button>
        <button className="primary" disabled={!!capture} onClick={() => void close(settings)}>
          <Icon name="check" />
          {tr.save}
        </button>
      </div>
    </main>
  )
}
