// Run from the project root with node site/check-rolling.mjs. No hardware or user data required.
import assert from "node:assert/strict"
import { chromium } from "playwright"
import { readFileSync } from "node:fs"
import { createServer } from "vite"

// Use the actual frontend and catalogs. Only Tauri commands, timing and pedal samples are simulated.
const entry = `
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks"
import profiles from "/src-tauri/resources/simulators.json"
import drills from "/src-tauri/resources/exercises.json"
import acc from "/src-tauri/resources/acc.json"
import { cars, defaultsFor } from "/src/rollingConfig"

const [a, b] = cars.filter(c => c.profile === "acc-gt3" && c.turbo)
const options = {
  profile: "rolling-gas", simulator_id: a.profile, profile_version: 1, mode: "free",
  phase: null, delay: 0, auto_repeat: false, hints: "full", sound: false, alternate: false,
  side: 1, tempo: 1, tolerance: .04, signal: false, angle: 90, rolling: defaultsFor(a.id),
}
const id = "usb-demo"
const binding = slot => ({ id, slot, noise: 0 })
const device = { id, name: "USB Pedals", error: null, axes: [binding(0), binding(1)] }
let settings = JSON.parse(localStorage.getItem("sim")) || {
  language: navigator.language, active: 0,
  options: { ...options, profile: "brake-linear", rolling: undefined, tempo: 1.5 },
  simulator_options: {}, favorites: [],
  rigs: [{ name: "SimGym", hz: 250, brake: binding(0), throttle: binding(1), buttons: {} }],
}
const rolling = { time_in: .97, average_speed: 68.7, green_speed: 69.9, end_speed: 116.4, pedal_time: .09, brake_temp: 67, rpm: 4205, boost: .97 }
const attempt = { rolling, passed: true, accuracy: .97, reaction: .18, issues: [], trace: [], phases: [] }
const summary = { attempts: 1, completed: 1, passed: 1, best: .97, mean: .97, last: attempt,
  best_attempt: attempt, top_streak: 1, streak: 1, mae: 0, issues: {}, phase_means: [], phase_issues: [], deviation: null }
const row = (id, car, sprint, best) => ({
  ...summary, id, stamp: 1700000000, seconds: 9, last: best, best, mean: best,
  options: { ...options, rolling: { ...defaultsFor(car.id), sprint } },
})
let session_id = 0
window.stage = null
window.ack = 0
window.speed = 69.9
window.rate = 0
window.average = 68.7
const done = () => ["Feedback", "Results"].includes(window.stage)
const two = () => settings.options.profile === "rolling-brake"
const pedals = () => {
  if (window.stage === "Active" || done()) return [0, 1, null]
  return two() ? [.371, 1, null] : [0, .158, null]
}
mockWindows("main")
mockIPC((cmd, args) => {
  switch (cmd) {
    case "open_car_source": window.carSource = args.carId; return
    case "get_settings": return settings
    case "get_simulators": return profiles
    case "get_exercises": return [...drills, ...acc]
    case "list_devices": return [device]
    case "save_settings":
      settings = args.settings
      localStorage.setItem("sim", JSON.stringify(settings))
      return
    case "history_list": return [row(3, a, 3, .97), row(2, b, 3, .98), row(1, a, 4, .99)]
    case "history_detail": return summary
    case "get_summary": return done() ? summary : { ...summary, attempts: 0, last: null }
    case "start_training":
      window.stage = "Prepare"
      window.hint = two() ? "addBrake" : "addGas"
      return ++session_id
    case "green_shown": window.ack++; return
    case "training_action": window.stage = null; return
    case "get_snapshot": return {
      devices_seq: 1, session_id, profile: settings.options.profile, values: pedals(), raw: [], error: null,
      frame: window.stage && {
        phase: 0, stage: window.stage, attempts: done() ? 1 : 0, session_time: 5.2, progress: .4,
        elapsed: 1.2, run_id: 3, target: 0,
        reason: window.stage === "Paused" ? "inputGap" : window.stage === "Prepare" ? window.hint : null,
        rolling: { speed: window.stage === "Active" ? 110.6 : window.speed, speed_rate: window.rate, average_speed: window.average, rpm: 4205, boost: .97, brake_temp: 67, target_pedal: two() ? .371 : .158 },
      },
    }
    case "plugin:window|is_fullscreen":
    case "plugin:window|is_maximized": return false
    default: throw new Error("Missing mock " + cmd)
  }
}, { shouldMockEvents: true })
await import("/src/main")
`

const server = await createServer({
  server: { host: "127.0.0.1", port: 1458, strictPort: false, hmr: false },
  plugins: [{
    name: "rolling-check",
    transformIndexHtml: {
      order: "pre",
      handler: html => html.replace('src="/src/main.tsx">', ">" + entry),
    },
  }],
})

async function check(browser, locale) {
  const page = await browser.newPage({ viewport: { width: 900, height: 640 }, locale })
  const errors = []
  const labels = JSON.parse(readFileSync("src/locales/" + locale + ".json", "utf8"))
  page.on("pageerror", e => errors.push(e.message))
  page.setDefaultTimeout(7500)
  const get = selector => page.locator(selector)
  const tab = async id => {
    await get(`[data-sim="${id}"]`).click()
    await page.waitForSelector(`[data-sim="${id}"][aria-pressed=true]`)
  }
  const screen = async selector => {
    await page.waitForSelector(selector)
    assert.equal(await get("[role=alert]").count(), 0)
    const size = await page.evaluate(() => [document.documentElement.scrollWidth - innerWidth, document.documentElement.scrollHeight - innerHeight])
    assert.deepEqual(size, [0, 0], locale + " " + selector + " overflow " + size)
  }
  const stage = async (value, selector) => {
    await page.evaluate(v => window.stage = v, value)
    await screen(selector)
  }
  const variants = get(".prep-nav > select")
  const controls = get(".rolling-settings select")
  const approach = get(".rolling-options select").first()
  const verify = async (i, n) => assert.equal(await controls.nth(i).inputValue(), String(n))
  await page.goto(server.resolvedUrls.local[0])
  await get("[data-profile=rolling-gas]").click()
  await screen(".rolling-setup")
  await verify(1, 70)
  await verify(2, 5)
  await verify(0, "average")
  assert.equal(await approach.inputValue(), "8")
  await approach.selectOption("15")
  await controls.nth(0).selectOption("strict")
  await get(".rolling-source").click()
  assert.equal(await page.evaluate(() => window.carSource), await get(".rolling-car select").inputValue())
  await controls.nth(1).selectOption("75")
  await controls.nth(3).selectOption("4")
  await tab("universal")
  await get(".rolling-car select").selectOption(await get('.rolling-car [value^="acc-gt3-"]').first().getAttribute("value"))
  await verify(1, 70)
  await controls.nth(1).selectOption("71")
  await tab("acc-gt3")
  await page.reload()
  await get("[data-profile=rolling-gas]").click()
  await verify(1, 75)
  await verify(3, 4)
  await verify(0, "strict")
  assert.equal(await approach.inputValue(), "15")
  await tab("universal")
  await verify(1, 71)
  await get(".rolling-car button").click()
  await verify(1, 70)
  await tab("acc-gt3")
  await verify(1, 75)
  await get(".rolling-car button").click()
  await verify(3, 3)
  await verify(0, "average")
  assert.equal(await approach.inputValue(), "8")

  for (const [index, technique] of ["rolling-brake", "rolling-gas"].entries()) {
    await variants.selectOption(technique)
    if (!index) {
      await tab("ac-gt3")
      await screen(".rolling-note .warning")
      await tab("acc-gt3")
    }
    assert.equal(await get(".prep .in-bar").count(), 2 - index)
    await get(".prep-actions .primary").click()
    await screen(".rolling-lights[data-light=off]")
    await screen(technique === "rolling-brake" ? ".sg-brake .sg-line" : ".sg-throttle .sg-line")
    const instruction = get(".rolling-dash h1")
    const reason = technique === "rolling-brake" ? "addBrake" : "addGas"
    assert.equal(await instruction.innerText(), labels.errors[reason])
    assert.match(await get(".rolling-status").innerText(), /≈/)
    await page.evaluate(() => window.hint = null)
    await instruction.filter({ hasText: labels.rolling.holdSpeed }).waitFor()
    await page.waitForFunction(() => document.querySelector(".rolling-dash").style.getPropertyValue("--approach") === "0.4")
    assert.match(await get(".rolling-remaining").innerText(), /5/)
    await stage("Countdown", ".rolling-lights[data-light=wait]")
    await page.evaluate(() => window.rate = 1.5)
    await screen('.rolling-dash[data-warning="near"]')
    await page.evaluate(() => { window.speed = 71.2; window.average = 70.4 })
    await screen('.rolling-dash[data-warning="outside"]')
    await screen('.rolling-mean[data-over="true"]')
    assert.match(await get(".rolling-status").innerText(), /\+1[,.]2/)
    assert.equal(await instruction.innerText(), technique === "rolling-brake" ? labels.errors.addBrake : labels.errors.easeGas)
    await page.evaluate(() => { window.speed = 69.9; window.average = 68.7; window.rate = 0 })
    await screen('.rolling-dash[data-warning="none"]')
    await screen('.rolling-mean[data-over="false"]')
    assert.equal(await instruction.innerText(), labels.waitCue)
    await stage("Armed", ".rolling-lights[data-light=go]")
    await stage("Active", ".rolling-time")
    assert.equal(await get(".sg-gauge .sg-line").count(), 0)
    await page.waitForFunction(() => document.querySelector(".rolling-speed strong").innerText.startsWith("110"))
    assert.equal(await page.evaluate(() => window.ack), index + 1)
    await stage("Paused", ".sg-guidance button")
    await stage("Feedback", ".rolling-report")
    await stage("Results", ".sg-results .rolling-report")
    assert.match(await get(".rolling-metrics").innerText(), /180/)
    await get(".sg-actions button:first-child").click()
    await page.setViewportSize({ width: 1280, height: 820 })
    await get(`[data-profile=${technique}]`).click()
  }

  await page.evaluate(() => {
    const s = JSON.parse(localStorage.getItem("sim"))
    s.rigs[0].combined_pedals = true
    localStorage.setItem("sim", JSON.stringify(s))
  })
  await page.reload()
  await get("[data-profile=rolling-gas]").click()
  await variants.selectOption("rolling-brake")
  await screen(".prep-actions .warning")
  await variants.selectOption("rolling-gas")
  assert.equal(await get(".prep-actions .warning").count(), 0)
  await get("header .brand").click()
  await get(".top-tabs button:last-child").click()
  await page.waitForSelector(".progress-record")
  const conditions = get(".progress-controls select").last()
  assert.equal(await conditions.locator("option").count(), 3)
  for (const [id, score] of [["1", "99"], ["2", "98"], ["3", "97"]]) {
    await conditions.selectOption(id)
    assert.equal(await get("button.progress-cols").count(), 1)
    assert.ok((await get(".progress-record strong").innerText()).includes(score))
  }
  await get(".progress-record").click()
  await screen(".sg-results .rolling-report")
  assert.equal(await get(".rolling-best").count(), 2)
  assert.deepEqual(errors, [])
  await page.close()
  console.log(locale, "rolling starts OK")
}

let browser
try {
  await server.listen()
  browser = await chromium.launch({ channel: "chrome" })
  for (const locale of ["ru", "en", "de", "es", "fr"]) await check(browser, locale)
} finally {
  await browser?.close()
  await server.close()
}
