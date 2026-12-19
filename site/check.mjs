import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { chromium } from "playwright"
import { fileURLToPath } from "node:url"

const base = "https://mr-lexus.github.io/SimGym/"
const live = process.argv.includes("--live")
const profiles = JSON.parse(readFileSync("src-tauri/resources/simulators.json", "utf8"))
const {version} = JSON.parse(readFileSync("package.json", "utf8"))
const release = "https://github.com/mr-lexus/SimGym/releases/download/v" + version + "-beta.1/"
execFileSync(process.execPath, ["site/build.mjs", "--check"], { stdio: "inherit" })
const browser = await chromium.launch({ channel: "chrome" })
const languages = ["en","ru","es","fr","de"]
const widths = [320,390,540,760,768,920,1024,1280,1440,1920]

async function check(language) {
  const page = await browser.newPage({ reducedMotion: "reduce", hasTouch: true })
  const errors = []
  page.setDefaultTimeout(7500)
  page.on("pageerror", e => errors.push(e.message))
  page.on("response", r => { if (!r.ok() && r.status() >= 400) errors.push(r.url()) })
  if (!live) {
    // Serve files from disk at their real Pages URL, including its case-sensitive subpath.
    await page.route(base + "**", async route => {
      const url = new URL(route.request().url())
      const relative = url.pathname.slice("/SimGym/".length)
      const name = !relative || relative.endsWith("/") ? relative + "index.html" : relative
      await route.fulfill({ path: fileURLToPath(new URL("../docs/" + name, import.meta.url)) })
    })
  }
  const get = selector => page.locator(selector)
  const click = selector => get(selector).click()
  try {
    const url = base + (language === "en" ? "" : language + "/")
    await page.goto(url)
    assert.equal(await get("html").getAttribute("lang"), language)
    assert.equal(await get('link[rel="canonical"]').getAttribute("href"), url)
    assert.equal(await get(".language a").count(), 5)
    assert.equal(await get("#faq details").count(), 6)
    assert.equal(await get(".sim-list button").count(), 10)
    assert.equal(await get(".hero .primary").getAttribute("href"), release + "SimGym_" + version + "_x64-setup.exe")
    assert.equal(await get(".finish .links a").first().getAttribute("href"), release + "simgym.exe")
    const screens = ["library","training","setup","compare","results","progress"]
    const images = await get(".thumbs img").evaluateAll(items => items.map(img => img.src))
    assert.deepEqual(images, screens.map(name => base + "media/" + language + "/" + name + ".png"))
    assert.deepEqual(await page.evaluate(async () => {
      await Promise.all([...document.images].filter(img=>img.hasAttribute("src")).map(img => {
        img.loading = "eager"
        return img.decode()
      }))
      await document.fonts.ready
      return [...document.querySelectorAll('a[href^="#"]')].filter(a => !document.getElementById(a.hash.slice(1))).map(a=>a.hash)
    }), [])
    for (const width of widths) {
      await page.setViewportSize({ width, height: 850 })
      const issues = await page.evaluate(async () => {
        await document.fonts.ready
        return [...document.querySelectorAll("html,h1,h2,.bar,.actions,.preview,.stats dl div,.phases button, .selector button,.sim-list button,.language summary,footer")]
          .filter(el => el.scrollWidth > el.clientWidth + 2 || el.getBoundingClientRect().right > innerWidth + 1)
          .map(el => [el.tagName,el.className,el.scrollWidth,el.clientWidth])
      })
      assert.deepEqual(issues, [], language + " width " + width + " " + JSON.stringify(issues))
    }
    await page.setViewportSize({ width: 390, height: 844 })
    assert.equal(await get(".preview img").evaluate(img => img.src), images[1])
    assert.equal(await get(".preview img").getAttribute("alt"), await get("#training h2").textContent())
    await click(".preview")
    assert.equal(await get(".stage img").getAttribute("src"), images[1])
    await click(".viewer-bar button")
    await click("#menu")
    await click('#nav a[href="#training"]')
    assert.equal(await get("#menu").getAttribute("aria-expanded"), "false")
    await click(".phases [data-cue]:nth-child(3)")
    assert.equal(await get(".readings .brake b").innerText(), "65%")
    await click(".toggle")
    await page.waitForFunction(() => Number(document.querySelector(".plot input").value) > 1000)
    await click(".toggle")
    await get(".plot input").press("End")
    assert.equal(await get(".readings .throttle b").innerText(), "80%")
    await click(".selector button:nth-child(3)")
    await click(".screen")
    assert.ok((await get(".stage img").getAttribute("src")).endsWith(language + "/setup.png"))
    await page.keyboard.press("ArrowRight")
    assert.ok((await get(".stage img").getAttribute("src")).endsWith("/compare.png"))
    await page.evaluate(() => {
      const element = document.querySelector(".stage")
      for (const [type,x] of [["touchstart",280],["touchend",80]]) {
        const touch = new Touch({identifier:1,target:element,clientX:x,clientY:180})
        element.dispatchEvent(new TouchEvent(type,{ touches: type === "touchstart" ? [touch] : [], changedTouches:[touch] }))
      }
    })
    assert.ok((await get(".stage img").getAttribute("src")).endsWith("/results.png"))
    await click(".thumbs button:last-child")
    await click(".stage .next")
    assert.equal(await get(".stage img").getAttribute("src"), images[0])
    await click(".stage .prev")
    assert.equal(await get(".stage img").getAttribute("src"), images.at(-1))
    await page.keyboard.press("Escape")
    assert.equal(await get("dialog").isVisible(), false)
    const percent = new Intl.NumberFormat(language, { style: "percent", maximumFractionDigits: 1 }).format
    const lead = await get("#profiles .heading > p").textContent()
    assert.ok(lead.includes(await get("#training h2").textContent()) && lead.includes(percent(0.65)))
    for (const profile of profiles) {
      const option = get('[aria-controls="profile-' + profile.id + '"]')
      await option.click()
      const panel = get(".sim-info article:visible")
      assert.equal(await panel.getAttribute("id"), "profile-" + profile.id)
      const expected = percent(profile.peak * 65 / 10000)
      assert.equal(await option.locator("b").textContent(), expected)
      assert.deepEqual(await panel.locator("dd").allTextContents(), [expected, percent(profile.peak / 100)])
      if (profile.url) assert.equal(await panel.locator("a").getAttribute("href"), profile.url)
    }
    await click("#faq details:last-child summary")
    assert.equal(await get("#faq details:last-child p").isVisible(), true)
    await page.setViewportSize({width:1440,height:900})
    await click(".language summary")
    const next = languages[(languages.indexOf(language) + 1) % languages.length]
    await click('.language a[lang="' + next + '"]')
    await page.waitForSelector('html[lang="' + next + '"]')
    assert.equal(new URL(page.url()).hash,"#training")
    assert.deepEqual(errors, [])
    console.log("OK", url, widths.length, "sizes")
  } finally {
    await page.close()
  }
}
try {
  for (const lang of languages) await check(lang)
} finally {
  await browser.close()
}
