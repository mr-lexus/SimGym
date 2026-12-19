import { useText } from "./i18n"
import { useLayoutEffect, useRef, useState } from "react"
import type { SimulatorProfile } from "./types"
import { source } from "./api"
import { Icon } from "./Icons"

export type Simulation = {
  sim: SimulatorProfile
  simulators: SimulatorProfile[]
  changeCatalog: (next: SimulatorProfile) => void
}

export const titleOf = (p: SimulatorProfile) => (p.id === "universal" ? p.name : p.game + " " + p.name)
const games: Record<string, string> = {
  ACC: "Assetto Corsa Competizione",
  AC: "Assetto Corsa",
  LMU: "Le Mans Ultimate",
  iRacing: "iRacing",
}

export function SimulatorTabs({ sim, simulators, changeCatalog }: Simulation) {
  const tr = useText()
  const [info, setInfo] = useState(false)
  const [error, setError] = useState("")
  const rail = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const row = rail.current
    const active = row?.querySelector<HTMLButtonElement>("[aria-pressed=true]")
    if (row && active) {
      const offset = active.getBoundingClientRect().left - row.getBoundingClientRect().left
      if (offset < 0 || offset + active.offsetWidth > row.clientWidth)
        row.scrollLeft += offset + active.offsetWidth / 2 - row.clientWidth / 2
    }
  }, [sim.id])
  return (
    <section className="sim-switch">
      <div className="sim-head">
        <div className="sim-tabs" ref={rail} role="group" aria-label={tr.simProfile}>
          {Array.from(new Set(simulators.map((p) => p.game))).map((game) => (
            <div className="sim-group" key={game}>
              <span>{game === "base" ? tr.profile : game === "AC" ? "Assetto Corsa" : game}</span>
              <div>
                {simulators
                  .filter((p) => p.game === game)
                  .map((p) => (
                    <button
                      key={p.id}
                      data-sim={p.id}
                      aria-pressed={p.id === sim.id}
                      aria-label={titleOf(p)}
                      title={(games[p.game] ?? tr.noGame) + " · " + p.name}
                      onClick={() => {
                        if (p.id !== sim.id) {
                          setError("")
                          changeCatalog(p)
                        }
                      }}
                    >
                      {p.name}
                    </button>
                  ))}
              </div>
            </div>
          ))}
        </div>
        <button className="sim-about" aria-expanded={info} onClick={() => setInfo(!info)}>
          <Icon name="target" size={18} />
          <span>
            {tr.peak} {tr.percent(sim.peak / 100)}
            <small>{tr.aboutProfile}</small>
          </span>
          <i>{info ? "−" : "+"}</i>
        </button>
      </div>
      {info && (
        <div className="sim-info panel">
          <div>
            <h3>
              {games[sim.game] ?? tr.noGame}
              {sim.id !== "universal" && " · " + sim.name}
            </h3>
            <p>{sim.tip}</p>
            <small>{sim.evidence}</small>
          </div>
          <div>
            <strong>
              {tr.dryTarget}
              {sim.version}
            </strong>
            <p>
              {tr.straightPeak} {tr.percent(sim.peak / 100)}
              {sim.straight != null ? " → " + tr.percent(sim.straight / 100) : ""}
              {tr.disclaimer}
            </p>
            <small>
              {sim.url ? (
                <button onClick={() => void source(sim.id).catch((e) => setError(tr.message(String(e))))}>
                  {sim.source} ↗
                </button>
              ) : (
                sim.source
              )}{" "}
              · {tr.checked(sim.checked)}
            </small>
            {error && <small role="alert">{error}</small>}
          </div>
        </div>
      )}
    </section>
  )
}
