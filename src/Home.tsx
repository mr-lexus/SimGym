import { useText } from "./i18n"
import { useLayoutEffect, useRef, useState, type RefObject } from "react"
import {
  pct,
  type Settings,
  type Device,
  type Options,
  type Exercise,
  type HistoryRow,
  type Snapshot,
} from "./types"
import {
  families,
  sections,
  type Scope,
  programOptions,
  programs,
  bestRow,
  comparable,
  missing,
  required,
  selected,
} from "./catalog"
import { Chart } from "./Chart"
import { carFor, rollingOptions } from "./rollingConfig"
import { SimulatorTabs, titleOf, type Simulation } from "./Simulators"
import { Icon } from "./Icons"

export type Filter = { scope: Scope; level: number; gear: string; variants: Record<string, string> }
export const initialFilter: Filter = { scope: "all", level: 0, gear: "all", variants: {} }
function cards(all: Exercise[], filter: Filter, s: Settings, devices: Device[]) {
  const { scope, level, gear } = filter
  const byId = new Map(all.map((p) => [p.id, p]))
  return families
    .filter((f) => scope === "all" || scope === "favorites" || scope === f.skill)
    .map((f) => {
      const variants = f.variants
        .map((id) => byId.get(id)!)
        .filter(
          (p) =>
            (scope !== "favorites" || s.favorites.includes(p.id)) &&
            (!level || level === p.level) &&
            (gear === "all" ||
              (gear === "ready"
                ? !missing(p, s.rigs[s.active], devices)
                : gear === "both"
                  ? required(p).length === 2
                  : required(p).length === 1 && required(p)[0] === gear)),
        )
      const preferred = filter.variants[f.id] ?? s.options.profile
      const p = variants.find((x) => x.id === preferred) ?? variants[0]
      return { f, variants, p }
    })
    .filter((c) => c.variants.length)
}
export function selection(all: Exercise[], filter: Filter, s: Settings, devices: Device[]) {
  return cards(all, filter, s, devices).flatMap((c) => c.variants)
}
type Props = Simulation & {
  settings: Settings
  all: Exercise[]
  devices: Device[]
  history: HistoryRow[]
  open: (o: Options) => void
  favorite: (id: string) => void
  quick: () => void
  warmup: () => void
  setup: () => void
  filter: Filter
  filterBy: (f: Filter) => void
  restore: string
  scrollPosition: RefObject<number>
  paint: RefObject<((s: Snapshot) => void) | null>
}

function Monitor({ paint, setup, settings }: Pick<Props, "paint" | "setup" | "settings">) {
  const tr = useText()
  const root = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => {
    const meters = Array.from(root.current!.querySelectorAll<HTMLElement>(".meter"))
    paint.current = (s) => {
      meters.forEach((meter, i) => {
        const x = s.values[i]
        meter.style.setProperty("--amount", x === null ? "0%" : pct(x))
        meter.querySelector("b")!.textContent = x === null ? "—" : tr.percent(x)
      })
    }
    return () => {
      paint.current = null
    }
  }, [paint, tr])
  return (
    <button className="monitor" ref={root} onClick={setup} title={tr.setup}>
      <span className="row split">
        <strong>
          <Icon name="gear" size={16} /> {tr.hardware}
        </strong>
        <small>
          {settings.rigs[settings.active].hz} {tr.hz}
        </small>
      </span>
      {[tr.brake, tr.throttle].map((label) => (
        <span className="meter" key={label}>
          {label}
          <span />
          <b>—</b>
        </span>
      ))}
    </button>
  )
}

export function Level({ level }: { level: number }) {
  const tr = useText()
  return (
    <span className={"difficulty level-" + level}>
      <svg width="16" height="13" viewBox="0 0 16 13" fill="currentColor">
        {[1, 2, 3].map((i) => (
          <rect
            key={i}
            x={5 * i - 4}
            y={12 - 3.5 * i}
            width="3.3"
            height={3.5 * i}
            rx=".7"
            opacity={level >= i ? 1 : 0.24}
          />
        ))}
      </svg>
      {tr.levels[level]}
    </span>
  )
}
export function Favorite({ active, toggle }: { active: boolean; toggle: () => void }) {
  const tr = useText()
  return (
    <button
      className="save-star"
      aria-label={active ? tr.unfavorite : tr.favorite}
      aria-pressed={active}
      onClick={toggle}
    >
      <Icon name="star" size={18} />
    </button>
  )
}

function SprintLines() {
  return (
    <svg
      className="sprint-lines"
      aria-hidden="true"
      viewBox="0 0 420 150"
      preserveAspectRatio="xMidYMid slice"
      fill="none"
    >
      {Array.from({ length: 15 }, (_, i) => (
        <path
          key={i}
          stroke="currentColor"
          opacity={i === 5 ? 0.85 : 0.22}
          strokeWidth={i === 5 ? 2.5 : 1}
          d={
            "M-12 " +
            (65 + i * 7) +
            " Q85 " +
            (65 + i * 7) +
            " 128 " +
            (139 - i * 5) +
            " T260 " +
            (88 - i * 5) +
            " T445 " +
            (38 + i * 8)
          }
        />
      ))}
    </svg>
  )
}

export function Home({
  sim,
  simulators,
  changeCatalog,
  settings: s,
  devices,
  all,
  history,
  open,
  quick,
  warmup,
  setup,
  favorite,
  filter,
  filterBy,
  restore,
  scrollPosition,
  paint,
}: Props) {
  const tr = useText()
  const { scope, level, gear } = filter
  const list = cards(all, filter, s, devices)
  const variantCount = list.reduce((n, c) => n + c.variants.length, 0)
  const last = all.find((p) => p.id === s.options.profile)!
  const lastProgram = programs.find((p) => p.mode === s.options.mode && p.profile === last.id)
  const favorites = families.filter((f) => f.variants.some((id) => s.favorites.includes(id))).length
  const continued = history.some((r) => r.options.profile === last.id)
  const area = useRef<HTMLDivElement>(null)
  const [hadRestore] = useState(restore)
  useLayoutEffect(() => {
    const shelf = area.current!
    shelf.scrollTop = scrollPosition.current
    const button = shelf.querySelector<HTMLButtonElement>('[data-profile="' + hadRestore + '"]')
    if (button) {
      const card = button.getBoundingClientRect()
      const top = shelf.querySelector(".shelf-head")!.getBoundingClientRect().bottom
      if (card.top >= top && card.bottom <= shelf.getBoundingClientRect().bottom)
        button.focus({ preventScroll: true })
    }
    return () => {
      scrollPosition.current = shelf.scrollTop
    }
  }, [hadRestore, scrollPosition])
  function choose(partial: Partial<Filter>) {
    filterBy({ ...filter, ...partial })
    area.current?.scrollTo(0, 0)
  }
  function section(g: Scope) {
    return (
      <button key={g} aria-pressed={scope === g} onClick={() => choose({ scope: g })}>
        <Icon name={g === "all" ? "grid" : g === "favorites" ? "star" : g} size={17} />
        {tr.scopes[g]}
        <small>
          {g === "all"
            ? families.length
            : g === "favorites"
              ? favorites
              : families.filter((f) => f.skill === g).length}
        </small>
      </button>
    )
  }
  const filtered = level !== 0 || gear !== "all"
  const main = scope === "all" && !filtered
  const resetFilters = filtered && (scope !== "favorites" || favorites > 0)
  return (
    <main className="library">
      <aside className="sidebar">
        <nav aria-label={tr.categories}>
          {section("all")}
          {section("favorites")}
          <p className="eyebrow">{tr.pedals}</p>
          {sections.map(section)}
        </nav>
        <Monitor settings={s} paint={paint} setup={setup} />
      </aside>
      <div className="shelf" ref={area}>
        <SimulatorTabs sim={sim} simulators={simulators} changeCatalog={changeCatalog} />
        {main && (
          <div className="shortcuts">
            <div className="launchpad">
              {sim.id === "universal" ? <SprintLines /> : <Apex />}
              <div>
                <span className="eyebrow">{continued ? tr.continueTraining : tr.quickStart}</span>
                <h2>{lastProgram ? tr.programs[lastProgram.profile].name : last.name}</h2>
                <small>
                  {titleOf(sim)}　·　{tr.duration(last, s.options)}
                  　·　{last.group === "rollingStart" ? carFor(s.options).name : tr.width(s.options)}
                </small>
              </div>
              <button className="primary" data-main onClick={quick}>
                <Icon name="play" size={17} />
                {tr.start}
              </button>
            </div>
            <button className="warmup-link" onClick={warmup}>
              <span className="bolt">
                <Icon name="warmup" size={24} />
              </span>
              <span>
                {tr.warmup}
                <small>{tr.warmupDuration}</small>
              </span>
              <Icon name="right" />
            </button>
          </div>
        )}
        {main && (
          <div className="acc-programs">
            {programs.map((item) => (
              <button
                key={item.profile}
                onClick={() => {
                  const target = all.find((p) => p.id === item.profile)!
                  open(programOptions(selected(s.options, target), item.mode))
                }}
              >
                <Icon name={item.icon} size={20} />
                <span>
                  {tr.programs[item.profile].name}
                  <small>{tr.programs[item.profile].detail}</small>
                </span>
              </button>
            ))}
          </div>
        )}
        <div className="shelf-head">
          <h1>
            {tr.scopes[scope]} <span>{list.length}</span>{" "}
            <small className="variant-count">
              {variantCount} {tr.variants}
            </small>
          </h1>
          <div className="row">
            <strong className="active-sim">{titleOf(sim)}</strong>
            <select
              aria-label={tr.difficulty}
              value={level}
              onChange={(e) => choose({ level: +e.target.value })}
            >
              {tr.levels.map((text, i) => (
                <option value={i} key={i}>
                  {text}
                </option>
              ))}
            </select>
            <select aria-label={tr.hardware} value={gear} onChange={(e) => choose({ gear: e.target.value })}>
              <option value="all">{tr.allPedals}</option>
              <option value="brake">{tr.brakeOnly}</option>
              <option value="throttle">{tr.throttleOnly}</option>
              <option value="both">{tr.both}</option>
              <option value="ready">{tr.ready}</option>
            </select>
          </div>
        </div>
        {!list.length ? (
          <section className="empty-list panel">
            <Icon name={scope === "favorites" ? "star" : "grid"} size={32} />
            <h3>{scope === "favorites" && !favorites ? tr.emptyFavorites : tr.emptySearch}</h3>
            <p>{scope === "favorites" && !s.favorites.length ? tr.starHint : tr.filtersHint}</p>
            <button
              data-main
              onClick={() =>
                choose(
                  resetFilters ? { level: 0, gear: "all" } : { ...initialFilter, variants: filter.variants },
                )
              }
            >
              {resetFilters ? tr.resetFilters : tr.allExercises}
            </button>
          </section>
        ) : (
          <div className="card-grid">
            {list.map(({ p, f, variants }, i) => {
              const o = selected(s.options, p)
              const prev = history.find((r) => comparable(r, p, o))
              const best = bestRow(history, p, o)
              const axes = required(p)
              const favoriteActive = s.favorites.includes(p.id)
              return (
                <article className="program" key={f.id}>
                  <button
                    data-profile={p.id}
                    data-main={!main && i === 0 ? true : undefined}
                    onClick={() => open(o)}
                    title={p.hint}
                  >
                    <span className="tagline">
                      <Level level={p.level} />
                      <span>·</span>
                      {scope === "all" || scope === "favorites"
                        ? tr.scopes[f.skill]
                        : variants.length + (" " + tr.variants)}
                    </span>
                    <strong>{tr.families[f.id]}</strong>
                    <div className="spark">
                      {o.rolling && p.group === "rollingStart" ? (
                        <svg viewBox="0 0 240 72" width="100%" height="100%" aria-hidden="true">
                          <path d="M0 39H146V55H0Z" fill="var(--accent)" opacity=".12" />
                          <path d="M146 5V68" stroke="#66717b" strokeDasharray="3 4" />
                          <path d="M0 48Q40 44 66 48T138 47H155Q173 47 188 37L239 6" fill="none" stroke="var(--accent)" strokeWidth="2.5" />
                          {[0, 1, 2, 3, 4].map((n) => (
                            <circle key={n} cx={14 + 17 * n} cy="15" r="5" fill="var(--accent)" />
                          ))}
                        </svg>
                      ) : <Chart mini profile={p} options={o} />}
                    </div>
                    <span className="facts">
                      <span>
                        <Icon name="clock" size={14} />
                        {tr.duration(p, o)}
                      </span>
                      <span>{p.group === "rollingStart"
                        ? tr.number(rollingOptions(o).speed) + " " + tr.rolling.kmh
                        : tr.width(o)}</span>
                      <span
                        className="axes"
                        aria-label={axes.map((a) => (a === "brake" ? tr.brake : tr.throttle)).join(", ")}
                      >
                        {axes.map((a) => (
                          <span key={a} className={"need-" + a}>
                            <Icon name="pedal" size={17} />
                          </span>
                        ))}
                      </span>
                    </span>
                    {prev && (
                      <span className="past">
                        {tr.last} {prev.last == null ? "—" : tr.percent(prev.last)}{" "}
                        <b>
                          {tr.best} {best ? tr.percent(best.best) : "—"}
                        </b>
                      </span>
                    )}
                  </button>
                  <select
                    className="variant-select"
                    title={variants.length + (" " + tr.variantsTitle + " ") + tr.variantLabel(p, variants, o)}
                    aria-label={tr.variant + " " + tr.families[f.id]}
                    value={p.id}
                    onChange={(e) =>
                      filterBy({ ...filter, variants: { ...filter.variants, [f.id]: e.target.value } })
                    }
                  >
                    {variants.map((v) => (
                      <option key={v.id} value={v.id}>
                        {tr.variantLabel(v, variants, o)}
                      </option>
                    ))}
                  </select>
                  <Favorite active={favoriteActive} toggle={() => favorite(p.id)} />
                </article>
              )
            })}
          </div>
        )}
      </div>
    </main>
  )
}

function Apex() {
  const line = "M -10 210 C 105 205 87 52 194 49 S 282 174 448 75"
  return (
    <svg
      className="acc-apex"
      viewBox="0 0 430 170"
      preserveAspectRatio="xMidYMid slice"
      fill="none"
      aria-hidden="true"
    >
      {Array.from({ length: 16 }, (_, i) => (
        <path
          key={i}
          d={line}
          transform={"translate(" + -5 * i + " " + (i * 6 - 65) + ")"}
          stroke="currentColor"
          opacity={0.1 + i * 0.019}
          strokeWidth="1.4"
        />
      ))}
      <path d={line} stroke="#251918" strokeWidth="32" />
      <path d={line} stroke="#f66136" strokeWidth="24" strokeDasharray="9 7" />
      <path d={line} stroke="#331f1b" strokeWidth="18" />
      <path d={line} stroke="#ffaf65" strokeWidth="2" />
      <circle cx="194" cy="49" r="7" stroke="#ffe0a6" strokeWidth="2" fill="#ff5c34" />
    </svg>
  )
}
