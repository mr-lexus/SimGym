import { invoke } from "@tauri-apps/api/core"
import { getCurrentWindow } from "@tauri-apps/api/window"
import type {
  SimulatorProfile,
  Device,
  Exercise,
  Rig,
  Settings,
  Snapshot,
  Summary,
  Options,
  HistoryRow,
} from "./types"

const catalogs = new Map<string, Exercise[]>()
export async function exercises(simulatorId: string) {
  const cached = catalogs.get(simulatorId)
  if (cached) return cached
  const list = await invoke<Exercise[]>("get_exercises", { simulatorId })
  catalogs.set(simulatorId, list)
  return list
}
export async function load() {
  const [settings, simulators, controllers] = await Promise.all([
    invoke<Settings>("get_settings"),
    invoke<SimulatorProfile[]>("get_simulators"),
    devices(),
  ])
  return [settings, await exercises(settings.options.simulator_id), controllers, simulators] as const
}
export const source = (simulatorId: string) => invoke<void>("open_source", { simulatorId })
export const carSource = (carId: string) => invoke<void>("open_car_source", { carId })
export async function devices() {
  const list = await invoke<Device[]>("list_devices")
  // The enumeration order may change when a different USB device is plugged in.
  return list.map((device) => {
    const ids = list
      .filter((d) => d.name === device.name)
      .map((d) => d.id)
      .sort()
    return ids.length < 2 ? device : { ...device, name: device.name + " #" + (ids.indexOf(device.id) + 1) }
  })
}
export const snapshot = () => invoke<Snapshot>("get_snapshot")
export const greenShown = (sessionId: number, runId: number) =>
  invoke<void>("green_shown", { sessionId, runId })
export const results = () => invoke<Summary>("get_summary")
export const historyList = () => invoke<HistoryRow[]>("history_list")
export const historyDetail = (id: number) => invoke<Summary>("history_detail", { id })
export const start = (options: Options) => invoke<number>("start_training", { options })
export const save = (settings: Settings) => invoke<void>("save_settings", { settings })
export const action = (action: string) => invoke<void>("training_action", { action })
export const inspect = (enabled: boolean) => invoke<void>("inspect_devices", { enabled })
export const learning = (enabled: boolean) => invoke<void>("learn_input", { enabled })
export const preview = (rig: Rig) => invoke<Snapshot["values"]>("preview_axes", { rig })
export const windowAction = (action: "minimize" | "toggleMaximize" | "close") => getCurrentWindow()[action]()
export async function windowState() {
  const w = getCurrentWindow()
  const [maximized, fullscreen] = await Promise.all([w.isMaximized(), w.isFullscreen()])
  return { maximized, fullscreen }
}
export async function fullscreen() {
  const w = getCurrentWindow()
  await w.setFullscreen(!(await w.isFullscreen()))
}
