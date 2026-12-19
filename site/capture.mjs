import { execFileSync } from "node:child_process"
import assert from "node:assert/strict"
import { mkdir } from "node:fs/promises"
import { chromium } from "playwright"
import { createServer } from "vite"

const data = execFileSync("cargo", ["run", "--quiet", "--locked", "--manifest-path", "src-tauri/Cargo.toml", "--example", "gallery"], { maxBuffer: 8e6 })
const { profiles, catalogs, options } = JSON.parse(data)
const server = await createServer({
  server: { host: "127.0.0.1", port: 1421, strictPort: false, hmr: false },
  plugins: [{
    name: "gallery-entry",
    transformIndexHtml: { order: "pre", handler: html => html.replace("/src/main.tsx", "/site/demo.js") },
  }],
})
await server.listen()
const browser = await chromium.launch({ channel: "chrome" })
try {
  for (const language of ["en", "ru", "de", "es", "fr"]) {
    const path = "docs/media/" + language
    await mkdir(path, { recursive: true })
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, locale: language, timezoneId: "UTC" })
    page.setDefaultTimeout(7500)
    page.on("pageerror", e => console.error(e))
    page.on("console", m => { if (m.type() === "error") console.error(m.text()) })
    await page.route("**/gallery.json", route => route.fulfill({ contentType: "application/json", body: data }))
    const click = selector => page.locator(selector).click()
    async function shot(name, selector) {
      await page.locator(selector).first().waitFor()
      await page.mouse.move(0, 0)
      await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))))
      if (await page.locator("[role=alert]").count()) throw new Error(await page.locator("[role=alert]").first().innerText())
      await page.screenshot({ path: path + "/" + name + ".png", animations: "disabled" })
    }
    await page.goto(server.resolvedUrls.local[0])
    await shot("library", ".library .program")
    await click(".monitor")
    await shot("setup", ".setup .readout")
    await click("header .tools button:first-of-type")
    await click(".top-tabs button:last-child")
    await shot("progress", ".progress-plot")
    await click("button.progress-cols[data-main]")
    await shot("results", ".sg-results canvas")
    await click("header .brand")
    await click("header .brand")
    await click(".acc-programs button:last-child")
    await click('[data-sim="acc-gt3"]')
    await page.waitForSelector('[data-sim="acc-gt3"][aria-pressed=true]')
    await click(".compare-pick button")
    await shot("compare", ".compare-key")
    await click(".compare-pick button")
    const percent = new Intl.NumberFormat(language, { style: "percent", maximumFractionDigits: 1 }).format
    await click(".sim-about")
    for (const { id, peak } of profiles) {
      const tab = '[data-sim="' + id + '"]'
      await click(tab)
      await page.waitForSelector(tab + '[aria-pressed=true]')
      const drill = catalogs[id].find(ex => ex.id === options.profile)
      // Check the graph-derived peak against the target in the Rust drill instructions.
      const target = percent(drill.label_values.b65)
      assert.equal(await page.locator(".peak-stats .need-brake b").textContent(), target)
      assert.ok((await page.locator(".prep-top p").textContent()).includes(target))
      const maximum = await page.locator(".sim-info b").textContent()
      assert.ok(maximum.endsWith(percent(peak / 100) + ".") && !maximum.includes("→"))
    }
    await click(".sim-about")
    await click("header .brand")
    await click('[data-sim="universal"]')
    await page.waitForSelector('[data-sim="universal"][aria-pressed=true]')
    await click(".launchpad button.primary")
    await page.waitForFunction(() => window.traceReady)
    await shot("training", ".sg-run .sg-cursor")
    await page.close()
    console.log("Captured " + language)
  }
} finally {
  await browser.close()
  await server.close()
}
