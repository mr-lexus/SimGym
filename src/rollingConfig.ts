import presets from "../src-tauri/resources/rolling-presets.json"
import profiles from "../src-tauri/resources/simulators.json"
import type { Options, RollingOptions } from "./types"

// Keep the full catalog and its source URLs in a separate bundled asset.
export const { default: cars } = await import("../src-tauri/resources/rolling-cars.json")
export type Car = (typeof cars)[number]

export function carLabel(car: Car) {
  const sim = profiles.find((p) => p.id === car.profile)!
  return sim.game + " " + sim.name + " · " + car.name
}

export function carFor(o: Options) {
  const allowed = (c: Car) => o.simulator_id === "universal" || c.profile === o.simulator_id
  return cars.find((c) => c.id === o.rolling?.car_id && allowed(c)) ?? cars.find(allowed)!
}

export function defaultsFor(car_id: string): RollingOptions {
  const car = cars.find((c) => c.id === car_id)!
  const { profiles, model_version, sprint, approach } = presets
  const preset = profiles[car.profile as keyof typeof profiles]
  return { car_id, model_version, sprint, approach, ...preset, rule: preset.rule as RollingOptions["rule"] }
}

// Keep the rules of an archived run on retry, but use the current engine.
export function currentModel(o: Options): Options {
  const prior = o.rolling
  if (!prior || prior.model_version === presets.model_version) return o
  return { ...o, rolling: { ...prior, model_version: presets.model_version, approach: presets.approach } }
}

export function rollingOptions(o: Options): RollingOptions {
  const car = carFor(o)
  return o.rolling?.car_id === car.id ? o.rolling : defaultsFor(car.id)
}
