// Loaded only by capture.mjs, never by the desktop application or the public site.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks"
import { targetAt } from "../src/Chart"

const { profiles, options, catalogs, frame, summary } = await (await fetch("/gallery.json")).json()
const profile = catalogs.universal.find(ex => ex.id === options.profile)
const id = "usb-demo"
const binding = slot => ({ id, slot, min: 0, max: 65535, center: 32767, invert: false, low: 0, high: 0, tau: 0, noise: 0 })
const device = {
  id, name: "USB Pedals · Demo", buttons: 0, pov: 0, error: null,
  axes: ["X", "Y"].map((name, slot) => ({ slot, name, min: 0, max: 65535 })),
}
const settings = {
  language: navigator.language, active: 0, options, simulator_options: {},
  favorites: ["switch-clean", "acc-attack-200", "timed-double"],
  rigs: [{ name: "SimGym", hz: 250, brake: binding(0), throttle: binding(1), buttons: {}, combined_pedals: false }],
}
const rows = [summary.mean, .83, .85, .79, .76, .82, .73, .71, .72, .68, .69, .65].map((mean, i) => ({
  options, id: 20 - i, stamp: Date.UTC(2026, 11, 18 - i, 17, 40 - i) / 1000,
  attempts: 10, completed: 10, seconds: frame.session_time,
  mean, last: i ? mean + .03 : summary.last.accuracy, best: i ? mean + .09 : summary.best,
  passed: i ? Math.max(0, 3 - Math.floor(i / 2)) : summary.passed,
  top_streak: i ? 1 : summary.top_streak, deviation: summary.deviation,
}))

let running = false
let inspecting = false
let cursor = 0
function snapshot() {
  const values = [inspecting ? .64 : 0, 0, null]
  const snap = {
    devices_seq: 1, session_id: 0, frame: null, profile: options.profile, values, error: null,
    raw: [{ id, axes: [Math.round(values[0] * 65535), 0], present: 3, down: [], valid: true }],
  }
  if (running) {
    const trace = summary.last.trace
    const [phase, progress, brake, throttle] = trace[cursor]
    const part = profile.phases[phase]
    const target = targetAt(part, progress)
    cursor = Math.min(cursor + 9, Math.floor(trace.length * .91))
    window.traceReady = cursor === Math.floor(trace.length * .91)
    snap.session_id = 1
    snap.values = [brake, throttle, null]
    snap.frame = { ...frame, stage: "Active", phase, progress, elapsed: progress * part.seconds, attempts: 9, target }
  }
  return snap
}

mockWindows("main")
mockIPC((cmd, args) => {
  switch (cmd) {
    case "get_settings": return settings
    case "get_simulators": return profiles
    case "get_exercises": return catalogs[args.simulatorId]
    case "get_snapshot": return snapshot()
    case "list_devices": return [device]
    case "inspect_devices": inspecting = args.enabled; return
    case "preview_axes": return [.64, 0, null]
    case "history_list": return rows
    case "history_detail": return summary
    case "start_training": running = true; return 1
    case "get_summary": return { ...summary, attempts: 9, completed: 9 }
    case "learn_input":
    case "save_settings": return
    case "plugin:window|is_fullscreen":
    case "plugin:window|is_maximized": return false
    default: throw new Error("Missing demo handler " + cmd)
  }
}, { shouldMockEvents: true })
await import("../src/main")
