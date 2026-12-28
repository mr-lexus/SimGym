import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react"
import { TextContext, isLanguage, languages, textFor, useText } from "./i18n"
import { createRoot } from "react-dom/client"
import { listen } from "@tauri-apps/api/event"
import "./style.css"
import { Icon } from "./Icons"
import { Hardware } from "./Hardware"
import { Home, initialFilter, selection } from "./Home"
import { Prepare, Warmup, type Block } from "./Prepare"
import { History } from "./History"
import { familyOf, bestRow, effective, missing, selected, warmups } from "./catalog"
import { Training, Results, unlockSound } from "./Training"
import type {
  Attempt,
  Device,
  Exercise,
  Settings,
  SimulatorProfile,
  Snapshot,
  Summary,
  Options,
  Frame,
  HistoryRow,
} from "./types"
import * as api from "./api"
import { currentModel, rollingOptions } from "./rollingConfig"
import "./library.css"
import "./acc.css"
import "./simulators.css"
import { SimulatorTabs, titleOf } from "./Simulators"

const empty: Snapshot = {
  profile: "",
  session_id: 0,
  frame: null,
  values: [null, null, null],
  raw: [],
  error: null,
  seq: 0,
  poll_ms: 0,
  work_us: 0,
  devices_seq: 0,
}
type Page = "home" | "prepare" | "warmup" | "history"
type Run = { id: number; o: Options; parent?: Options; blocks?: Block[] }
type Review = { o: Options; summary: Summary; seconds: number }

function navigate(key: string) {
  const elements = Array.from(
    document.querySelectorAll<HTMLElement>(
      "button:not(:disabled), select:not(:disabled),input:not(:disabled),summary",
    ),
  ).filter((c) => c.offsetParent && !c.closest(".window-controls"))
  const current = document.activeElement as HTMLElement
  const main = document.querySelector<HTMLElement>("[data-main]") ?? elements[0]
  function focus(next: HTMLElement | undefined) {
    if (!next) return
    next.dataset.navFocus = "true"
    next.focus({ preventScroll: true })
    next.scrollIntoView({ block: "nearest" })
  }
  if (key === "start") {
    // The controller already changes these settings with left/right.
    const target = elements.includes(current) && !current.matches(".knobs select") ? current : main
    target?.click()
    return
  }
  if (current instanceof HTMLSelectElement && (key === "left" || key === "right")) {
    const choices = Array.from(current.options).filter((c) => !c.disabled)
    const n = choices.length
    if (!n) return
    const index = choices.indexOf(current.options[current.selectedIndex])
    current.value = choices[(index + (key === "left" ? -1 : 1) + n) % n].value
    current.dispatchEvent(new Event("change", { bubbles: true }))
    return
  }
  // The controller has no Tab key. Walk adjacent selects with up/down,
  // and use left/right to adjust the highlighted value.
  const vertical = key === "up" || key === "down"
  const sign = key === "up" || key === "left" ? -1 : 1
  if (vertical && current instanceof HTMLSelectElement) {
    const neighbor = elements[elements.indexOf(current) + sign]
    if (neighbor instanceof HTMLSelectElement) {
      focus(neighbor)
      return
    }
  }
  const rail = document.querySelector<HTMLElement>(".sidebar nav [aria-pressed=true]")
  if (rail && current.closest(".sidebar") && key === "right") {
    focus(document.querySelector<HTMLElement>("[data-profile]") ?? main)
    return
  }
  let next = main
  if (elements.includes(current)) {
    const rect = current.getBoundingClientRect()
    let best = Infinity
    next = current
    for (const c of elements) {
      if (c === current || c.matches(".program .save-star")) continue
      const b = c.getBoundingClientRect()
      if (rail && current.hasAttribute("data-profile")) {
        if (!vertical && (!c.hasAttribute("data-profile") || Math.abs(b.top - rect.top) > 2)) continue
        if (vertical && c.closest(".sidebar")) continue
      }
      const dx = b.left + b.width / 2 - rect.left - rect.width / 2
      const dy = b.top + b.height / 2 - rect.top - rect.height / 2
      const along = sign * (vertical ? dy : dx)
      const cross = Math.abs(vertical ? dx : dy)
      if (along <= 4 || (vertical && b.top < rect.bottom - 6 && b.bottom > rect.top + 6)) continue
      const distance = along + cross * 2
      if (distance < best) {
        best = distance
        next = c
      }
    }
  }
  if (next === current && key === "left" && rail) next = rail
  focus(next)
}

function WindowControls({ fail }: { fail: (error: unknown) => void }) {
  const tr = useText()
  const [{ maximized, fullscreen }, setState] = useState({ maximized: false, fullscreen: false })
  useEffect(() => {
    const refresh = () => void api.windowState().then(setState).catch(fail)
    refresh()
    window.addEventListener("resize", refresh)
    return () => window.removeEventListener("resize", refresh)
  }, [fail])

  if (fullscreen) return null
  const label = maximized ? tr.restore : tr.maximize
  return (
    <div className="window-controls" role="group" aria-label={tr.windowControls}>
      <button
        title={tr.minimize}
        aria-label={tr.minimize}
        onClick={() => void api.windowAction("minimize").catch(fail)}
      >
        <Icon name="minimize" size={16} />
      </button>
      <button
        title={label}
        aria-label={label}
        onClick={() => void api.windowAction("toggleMaximize").catch(fail)}
      >
        <Icon name={maximized ? "restore" : "maximize"} size={16} />
      </button>
      <button
        title={tr.close}
        aria-label={tr.close}
        onClick={() => void api.windowAction("close").catch(fail)}
      >
        <Icon name="close" size={19} />
      </button>
    </div>
  )
}

function App() {
  const [settings, configure] = useState<Settings>()
  const [rawCatalog, catalog] = useState<Exercise[]>([])
  const [devices, connect] = useState<Device[]>([])
  const [page, setPage] = useState<Page>("home")
  const [filter, filterBy] = useState(initialFilter)
  const shelfPosition = useRef(0)
  const [setup, inspect] = useState(false)
  const [draft, setDraft] = useState<Options>()
  const [rawSimulators, setSimulators] = useState<SimulatorProfile[]>([])
  const [minutes, setMinutes] = useState(10)
  const [finished, setFinished] = useState<Block[]>()
  const [run, setRun] = useState<Run>()
  const [review, setReview] = useState<Review>()
  const [summary, report] = useState<Summary | null>(null)
  const [rows, setRows] = useState<HistoryRow[]>([])
  const [record, setRecord] = useState<Attempt>()
  const [error, warn] = useState("")
  const [snap, display] = useState(empty)
  const fail = useCallback((e: unknown) => warn(String(e)), [])
  const refresh = useCallback(() => void api.historyList().then(setRows).catch(fail), [fail])
  const paint = useRef<((s: Snapshot) => void) | null>(null)
  const onControl = useRef<(key: string) => void>(() => {})
  const latest = useRef(empty)
  const busy = useRef(false)
  const [pending, setPending] = useState<"save" | "start" | null>(null)
  const [queuedStart, queueStart] = useState(false)
  const requestId = useRef(0)
  const skip = useRef(false)
  const handled = useRef(0)
  const language = settings?.language
  const tr = useMemo(() => textFor(language), [language])
  const simulators = useMemo(() => rawSimulators.map(tr.simulator), [tr, rawSimulators])
  const all = useMemo(() => rawCatalog.map((ex) => tr.exercise(ex)), [tr, rawCatalog])
  useLayoutEffect(() => {
    document.documentElement.lang = tr.code
  }, [tr])
  const sim = simulators.find((s) => s.id === settings?.options.simulator_id)
  const history = useMemo(() => rows.filter((r) => r.options.simulator_id === sim?.id), [rows, sim])
  const program = warmups
  const length = minutes
  const o = review?.o ?? run?.o ?? draft ?? settings?.options
  const f = run && run.id === snap.session_id ? snap.frame : null
  const currentId = o?.profile
  const hold = f?.hold_seconds
  const p = useMemo(() => {
    const source = all.find((p) => p.id === currentId)
    if (!o || !source) return
    if (hold != null)
      return { ...source, phases: source.phases.map((x, i) => (i === 1 ? { ...x, seconds: hold } : x)) }
    return effective(source, o)
  }, [all, o, currentId, hold])
  const done = f?.stage === "Results"
  const active = !!run && !done
  const loaded = !!settings

  // Acknowledge the React commit that actually switches the lamps to green.
  // An old session or a delayed acknowledgement cannot start another run.
  const cueSession = f?.rolling && f.stage === "Armed" ? run?.id : undefined
  const cueRun = f?.run_id
  useLayoutEffect(() => {
    if (cueSession !== undefined && cueRun !== undefined)
      void api.greenShown(cueSession, cueRun).catch(fail)
  }, [cueSession, cueRun, fail])

  useEffect(() => {
    let cancelled = false
    void api
      .load()
      .then(([s, p, d, sims]) => {
        if (cancelled) return
        configure(s)
        setSimulators(sims)
        catalog(p)
        connect(d)
        refresh()
      })
      .catch(fail)
    const stop = listen<string>("control", (e) => onControl.current(e.payload))
    void stop.catch(fail)
    const keyboard = (e: KeyboardEvent) => {
      if (e.key === "F11") {
        e.preventDefault()
        void api.fullscreen().catch(fail)
        return
      }
      if (e.key === "Escape" && !e.repeat) onControl.current("back")
      if (
        e.altKey ||
        e.ctrlKey ||
        e.metaKey ||
        e.target instanceof HTMLInputElement ||
        (e.target instanceof HTMLSelectElement && (!e.target.dataset.navFocus || !e.key.startsWith("Arrow")))
      )
        return
      if (e.key.startsWith("Arrow")) {
        e.preventDefault()
        onControl.current(e.key.slice(5).toLowerCase())
      } else if (e.key === " " && !(e.target instanceof HTMLButtonElement)) {
        e.preventDefault()
        if (!e.repeat) onControl.current("space")
      }
    }
    window.addEventListener("keydown", keyboard)
    return () => {
      cancelled = true
      void stop.then((fn) => fn())
      window.removeEventListener("keydown", keyboard)
    }
  }, [fail, refresh])

  useEffect(() => {
    if (!loaded) return
    let cancelled = false,
      animation = 0,
      next = 0,
      uiTime = 0,
      deviceVersion = -1
    const loop = async (time: number) => {
      if (cancelled) return
      if (time >= next) {
        next =
          time + (setup ? 33 : latest.current.frame && latest.current.frame.stage !== "Results" ? 7.8 : 55)
        try {
          const s = await api.snapshot()
          if (cancelled) return
          const last = latest.current
          latest.current = s
          if (s.devices_seq !== deviceVersion) {
            deviceVersion = s.devices_seq
            void api.devices().then(connect).catch(fail)
          }
          const newSession = s.session_id !== last.session_id
          const stageChanged = s.frame?.stage !== last.frame?.stage
          if (
            s.frame &&
            (newSession ||
              s.frame.attempts !== last.frame?.attempts ||
              (s.frame.stage === "Results" && stageChanged))
          ) {
            void api
              .results()
              .then((summary) => {
                if (
                  latest.current.session_id === s.session_id &&
                  latest.current.frame?.attempts === summary.attempts
                )
                  report(summary)
              })
              .catch(fail)
            if (s.frame.stage === "Results") refresh()
          }
          const changed =
            newSession || s.error !== last.error || stageChanged || s.frame?.phase !== last.frame?.phase
          if (changed || (time >= uiTime && (setup || (s.frame && s.frame.stage !== "Results")))) {
            display(s)
            uiTime = time + (setup ? 32 : 90)
          }
          paint.current?.(s)
        } catch (e) {
          fail(e)
          next = time + 1000
        }
      }
      if (!cancelled) animation = requestAnimationFrame(loop)
    }
    animation = requestAnimationFrame(loop)
    return () => {
      cancelled = true
      cancelAnimationFrame(animation)
    }
  }, [loaded, setup, fail, refresh])

  async function guard(fn: () => Promise<void>, task: "save" | "start" | null = null) {
    if (busy.current) return
    busy.current = true
    setPending(task)
    warn("")
    try {
      await fn()
    } catch (e) {
      queueStart(false)
      fail(e)
    } finally {
      busy.current = false
      setPending(null)
    }
  }
  async function persist(s: Settings) {
    await api.save(s)
    configure(s)
  }
  async function close(s?: Settings) {
    await guard(async () => {
      if (s) await persist(s)
      await api.inspect(false)
      inspect(false)
    })
  }
  function hardware() {
    if (setup) return void close()
    void guard(async () => {
      await api.inspect(true)
      inspect(true)
    })
  }
  function favorite(id: string) {
    if (!settings) return
    const favorites = settings.favorites.includes(id)
      ? settings.favorites.filter((x) => x !== id)
      : [...settings.favorites, id]
    void guard(() => persist({ ...settings, favorites }), "save")
  }
  function changeCatalog(next: SimulatorProfile) {
    if (!settings || run || review || setup || busy.current) return
    const inPrep = page === "prepare"
    const current = inPrep && draft ? draft : settings.options
    const saved = settings.simulator_options[next.id]
    const options: Options = {
      ...current,
      ...(!inPrep && saved ? { sound: saved.sound, delay: saved.delay, hints: saved.hints } : {}),
      simulator_id: next.id,
      profile_version: next.version,
      rolling: saved?.rolling,
    }
    if (options.profile.startsWith("rolling-")) options.rolling = rollingOptions(options)
    void guard(async () => {
      const list = await api.exercises(next.id)
      const updated = {
        ...settings,
        options,
        simulator_options: {
          ...settings.simulator_options,
          [current.simulator_id]: current,
          [next.id]: options,
        },
      }
      await api.save(updated)
      catalog(list)
      configure(updated)
      setDraft(inPrep ? options : undefined)
    }, "save")
  }
  function rememberVariant(options: Options) {
    const family = familyOf(options.profile)
    filterBy((prev) => ({ ...prev, variants: { ...prev.variants, [family.id]: options.profile } }))
    setDraft(options)
  }
  function updatePreparation(options: Options) {
    rememberVariant(options)
    if (!settings || !options.rolling || options.rolling === settings.options.rolling) return
    // Save edits to the current tab even when the driver leaves without launching.
    const current = { ...settings.options, rolling: options.rolling }
    const updated = {
      ...settings,
      options: current,
      simulator_options: { ...settings.simulator_options, [current.simulator_id]: current },
    }
    configure(updated)
    void api.save(updated).catch(fail)
  }
  function open(options: Options) {
    if (busy.current || !sim) return
    requestId.current++
    rememberVariant({ ...options, simulator_id: sim.id, profile_version: sim.version })
    setPage("prepare")
  }
  function go(to: Page) {
    requestId.current++
    queueStart(false)
    if (run) {
      void api.action("home").catch(fail)
      refresh()
    }
    setRun(undefined)
    setReview(undefined)
    setFinished(undefined)
    setPage(to)
  }
  function blockOptions(index: number): Options {
    const profile = all.find((p) => p.id === program[index])!
    return {
      ...selected(settings!.options, profile),
      mode: "warmup",
      tempo: 1,
      delay: 0,
      signal: false,
      tolerance: profile.precision,
      auto_repeat: true,
      hints: "full",
    }
  }
  function launch(options: Options, blocks?: Block[], parent?: Options) {
    if (!settings || !sim) return
    options = { ...currentModel(options), simulator_id: sim.id, profile_version: sim.version }
    const profile = effective(
      all.find((p) => p.id === options.profile)!,
      options,
    )
    if (options.sound) unlockSound()
    void guard(async () => {
      const request = ++requestId.current
      if (
        !blocks &&
        !parent &&
        options.mode !== "drill" &&
        options.mode !== "warmup" &&
        JSON.stringify(settings.options) !== JSON.stringify(options)
      ) {
        await persist({
          ...settings,
          options,
          simulator_options: { ...settings.simulator_options, [options.simulator_id]: options },
        })
      }
      if (request !== requestId.current) return
      const id = await api.start(options)
      if (request !== requestId.current) {
        await api.action("home")
        setRun(undefined)
        return
      }
      skip.current = false
      setRecord(undefined)
      const best = bestRow(rows, profile, options)
      if (best)
        void api
          .historyDetail(best.id)
          .then((s) => {
            if (request === requestId.current) setRecord(s.best_attempt ?? undefined)
          })
          .catch(fail)
      setRun({ id, o: options, blocks, parent })
      setReview(undefined)
      setFinished(undefined)
      if (!blocks && !parent) setDraft(options)
      if (latest.current.session_id !== id) report(null)
    }, "start")
  }
  function showReview(item: Review) {
    const request = ++requestId.current
    const base = all.find((x) => x.id === item.o.profile)
    if (!base) {
      warn(tr.noProfile)
      return
    }
    const best = bestRow(rows, effective(base, item.o), item.o)
    setRecord(undefined)
    setReview(item)
    if (best)
      void api
        .historyDetail(best.id)
        .then((s) => {
          if (request === requestId.current) setRecord(s.best_attempt ?? undefined)
        })
        .catch(fail)
  }
  function next() {
    if (!settings || !sim || !p || !o) return
    if (run?.blocks) {
      skip.current = true
      void api.action("stop").catch(fail)
      return
    }
    if (run && run.o.mode === "offset") return
    const list = selection(all, filter, settings, devices)
    if (!list.length) return
    const i = list.findIndex((v) => v.id === p.id)
    const upcoming = list[(i + 1) % list.length]
    const options = selected(o, upcoming)
    const rig = settings.rigs[settings.active]
    if (!review && run && !missing(upcoming, rig, devices)) {
      launch(options)
    } else {
      go("home")
      open(options)
    }
  }
  function dispatch(key: string) {
    if (!o) return
    if (key === "pause" || key === "stop") requestId.current++
    if (key === "next") next()
    else if (key === "home") go("home")
    else if (key === "start") {
      if (o.mode === "warmup") launch({ ...o, mode: "free" })
      else launch(o, undefined, run?.parent)
    } else void api.action(key).catch(fail)
  }
  function back() {
    if (setup) void close()
    else if (review) {
      requestId.current++
      setReview(undefined)
    } else if (active) dispatch("pause")
    else go("home")
  }
  useLayoutEffect(() => {
    // Use the committed catalog and options, never the closure from before a tab switch.
    if (queuedStart && !pending) {
      queueStart(false)
      if (page === "prepare" && o && !setup && !run && !review) {
        if (document.hasFocus()) launch(o)
        else warn(tr.retryFocus)
      }
    }
    onControl.current = (key) => {
      if (!isLanguage(language)) {
        if (["up", "down", "left", "right"].includes(key)) navigate(key)
        else if (
          ["start", "space"].includes(key) &&
          document.activeElement?.matches(".language-options button")
        )
          navigate("start")
        return
      }
      if (key === "back") back()
      else if (key === "next" && !setup && (run || page === "prepare" || page === "home")) next()
      else if (key === "space" && active) {
        dispatch(f?.stage === "Paused" ? "resume" : f?.stage === "Feedback" ? "repeat" : "pause")
      } else if (!active || f?.stage === "Paused") {
        if (["space", "up", "down", "left", "right", "start"].includes(key))
          navigate(key === "space" ? "start" : key)
      }
    }
    if (!done || !run?.blocks || handled.current === run.id || !summary || summary.attempts !== f?.attempts)
      return
    handled.current = run.id
    const blocks = [...run.blocks, { id: run.o.profile, summary, seconds: f.session_time }]
    const advance = (skip.current || f.exhausted) && blocks.length < length
    setRun(undefined)
    setFinished(blocks)
    setPage("warmup")
    void api.action("home").catch(fail)
    if (advance) launch(blockOptions(blocks.length), blocks)
  })
  useLayoutEffect(() => {
    window.scrollTo(0, 0)
    if (page !== "home" || run || review || setup) {
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur()
    }
  }, [page, run, review, setup])

  if (!settings || !sim || !p || !o)
    return (
      <TextContext.Provider value={tr}>
        <div className="loading" data-tauri-drag-region>
          <WindowControls fail={fail} />
          <img src="/mark.svg" alt="" />
          {tr.message(error) || tr.loadingApp}
        </div>
      </TextContext.Provider>
    )
  function chooseLanguage(value: string) {
    if (!settings || !isLanguage(value) || value === language) return
    void guard(() => persist({ ...settings, language: value }), "save")
  }
  if (!isLanguage(language))
    return (
      <TextContext.Provider value={tr}>
        <main className="loading welcome" data-tauri-drag-region>
          <WindowControls fail={fail} />
          <img src="/mark.svg" alt="" />
          <h1>
            Sim<span>Gym</span>
          </h1>
          <h2>{tr.chooseLanguage}</h2>
          <div className="language-options">
            {Object.entries(languages).map(([id, name]) => (
              <button
                key={id}
                lang={id}
                data-main={id === tr.code || undefined}
                disabled={!!pending}
                onClick={() => chooseLanguage(id)}
              >
                <span>{id.toUpperCase()}</span>
                {name}
                <Icon name="arrow" size={16} />
              </button>
            ))}
          </div>
          {error && (
            <p className="warning" role="alert">
              {tr.message(error)}
            </p>
          )}
        </main>
      </TextContext.Provider>
    )
  const rig = settings.rigs[settings.active]
  const bound = devices.find((d) => [rig.brake, rig.throttle].some((a) => a?.id === d.id)) ?? devices[0]
  const library = !setup && !run && !review && page === "home"
  const archive: Frame | undefined = review
    ? {
        stage: "Results",
        phase: 0,
        run_id: 0,
        exhausted: false,
        target: 0,
        progress: 0,
        elapsed: 0,
        side: o.side,
        reason: null,
        attempts: review.summary.attempts,
        session_time: review.seconds,
      }
    : undefined
  const whole = run?.parent ?? { ...o, phase: null, mode: "free" as const }
  const reviewTitle = page === "warmup" ? tr.toWarmup : tr.toProgress
  const inSession = !!run || !!review
  return (
    <TextContext.Provider value={tr}>
      <div
        className={"app" + (library ? " wide" : "") + (!setup ? " gt3" : "")}
        data-game={setup ? undefined : sim.game}
      >
        <header data-tauri-drag-region>
          <button
            className="brand"
            onClick={() => (setup || active ? back() : go("home"))}
            aria-label="SimGym"
          >
            <img src="/mark.svg" alt="" />
            <span>
              Sim<span>Gym</span>
            </span>
          </button>
          {!inSession && !setup && (
            <div className="top-tabs" data-tauri-drag-region>
              <button aria-pressed={page === "home" || page === "prepare"} onClick={() => go("home")}>
                <Icon name="grid" size={16} />
                {tr.library}
              </button>
              <button aria-pressed={page === "warmup"} onClick={() => go("warmup")}>
                <Icon name="warmup" size={17} />
                {tr.warmup}
              </button>
              <button aria-pressed={page === "history"} onClick={() => go("history")}>
                <Icon name="history" size={17} />
                {tr.progress}
              </button>
            </div>
          )}
          <div className="row tools" data-tauri-drag-region>
            <span className="device-status" data-tauri-drag-region>
              <i className={bound && !bound.error ? "green" : "gray"} />
              {bound?.name ?? tr.noDevices}
              {devices.length > 1 && " +" + (devices.length - 1)}
            </span>
            {!inSession && !setup && (
              <select
                className="language-switch"
                value={language}
                title={tr.chooseLanguage}
                aria-label={tr.chooseLanguage}
                disabled={!!pending}
                onChange={(e) => chooseLanguage(e.target.value)}
              >
                {Object.entries(languages).map(([id, name]) => (
                  <option lang={id} key={id} value={id}>
                    {name}
                  </option>
                ))}
              </select>
            )}
            {!inSession && (
              <button
                className="square"
                title={setup ? tr.back : tr.hardware}
                aria-label={setup ? tr.back : tr.hardware}
                onClick={hardware}
              >
                <Icon name={setup ? "back" : "gear"} />
              </button>
            )}
            <button
              className="square"
              title={tr.fullscreenKey}
              aria-label={tr.fullscreen}
              onClick={() => void api.fullscreen().catch(fail)}
            >
              <Icon name="full" />
            </button>
          </div>
          <WindowControls fail={fail} />
        </header>
        {(error || snap.error) && (
          <div className="toast" role="alert">
            {tr.message(error || snap.error)}
            <button
              aria-label={tr.close}
              onClick={() => {
                warn("")
                if (snap.error) dispatch("clear_error")
              }}
            >
              <Icon name="close" />
            </button>
          </div>
        )}
        {setup ? (
          <Hardware initial={settings} devices={devices} snap={snap} close={close} fail={fail} />
        ) : archive || done ? (
          <Results
            simName={titleOf(sim)}
            exercises={all}
            key={run?.id ?? "archive"}
            profile={p}
            options={o}
            frame={archive ?? f!}
            summary={review?.summary ?? summary}
            dispatch={(a) => (review && a === "home" ? back() : dispatch(a))}
            backLabel={review ? reviewTitle : undefined}
            record={record}
            drill={(phase) => launch({ ...o, mode: "drill", phase }, undefined, whole)}
            recommend={(id) => {
              const target = all.find((x) => x.id === id)!
              const next: Options = { ...selected(o, target), mode: "free", tempo: 1, hints: "full" }
              if (id === "acc-reaction") {
                next.mode = "stability"
                next.signal = true
              }
              go("home")
              if (missing(target, rig, devices)) open(next)
              else launch(next)
            }}
            onReturn={o.mode === "drill" ? () => launch(whole) : undefined}
            warmup={o.mode === "warmup" ? tr.warmup : undefined}
          />
        ) : run ? (
          f ? (
            <Training
              simName={titleOf(sim)}
              key={run.id}
              profile={p}
              options={o}
              frame={f}
              summary={summary}
              snapshot={snap}
              paint={paint}
              dispatch={dispatch}
              warmup={run.blocks ? tr.warmup + " " + (run.blocks.length + 1) + " / " + length : undefined}
            />
          ) : null
        ) : page === "history" ? (
          <div className="sim-history">
            <SimulatorTabs sim={sim} simulators={simulators} changeCatalog={changeCatalog} />
            <History
              key={sim.id}
              rows={history}
              all={all}
              home={() => go("home")}
              review={(row) =>
                void guard(async () =>
                  showReview({
                    o: row.options,
                    summary: await api.historyDetail(row.id),
                    seconds: row.seconds,
                  }),
                )
              }
            />
          </div>
        ) : page === "warmup" ? (
          <Warmup
            simName={titleOf(sim)}
            all={all}
            minutes={length}
            setMinutes={setMinutes}
            back={back}
            settings={settings}
            devices={devices}
            setup={hardware}
            start={() => launch(blockOptions(0), [])}
            resume={
              finished && finished.length < length
                ? () => launch(blockOptions(finished.length), finished)
                : undefined
            }
            finished={finished}
            review={(block) =>
              showReview({
                o: blockOptions(program.indexOf(block.id)),
                summary: block.summary,
                seconds: block.seconds,
              })
            }
          />
        ) : page === "prepare" ? (
          <Prepare
            all={all}
            sim={sim}
            simulators={simulators}
            changeCatalog={changeCatalog}
            p={p}
            o={o}
            settings={settings}
            devices={devices}
            update={updatePreparation}
            back={back}
            favorite={favorite}
            starting={queuedStart || pending === "start"}
            scope={filter.scope}
            showCategory={(scope) => {
              shelfPosition.current = 0
              filterBy({ ...initialFilter, scope, variants: filter.variants })
              go("home")
            }}
            launch={() => {
              if (pending === "save") queueStart(true)
              else launch(o)
            }}
            setup={hardware}
            paint={paint}
          />
        ) : (
          <Home
            sim={sim}
            simulators={simulators}
            changeCatalog={changeCatalog}
            settings={settings}
            devices={devices}
            history={history}
            all={all}
            filter={filter}
            filterBy={filterBy}
            quick={() => {
              const profile = all.find((p) => p.id === settings.options.profile)!
              const options = selected(settings.options, profile)
              if (missing(profile, rig, devices)) open(options)
              else launch(options)
            }}
            open={open}
            warmup={() => go("warmup")}
            favorite={favorite}
            setup={hardware}
            restore={draft?.profile ?? ""}
            scrollPosition={shelfPosition}
            paint={paint}
          />
        )}
      </div>
    </TextContext.Provider>
  )
}

createRoot(document.getElementById("root")!).render(<App />)
