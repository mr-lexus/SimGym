"use strict"

const one = selector => document.querySelector(selector)
const all = selector => [...document.querySelectorAll(selector)]
const menu = one("#menu")
const language = one(".language")
function navigation(open) {
  menu.setAttribute("aria-expanded", String(open))
  one("#nav").classList.toggle("open", open)
}
menu.onclick = () => navigation(menu.getAttribute("aria-expanded") !== "true")
document.addEventListener("click", event => {
  if (!event.target.closest(".language")) language.open = false
  if (!event.target.closest("#menu")) navigation(false)
})
document.addEventListener("keydown", event => {
  if (event.key === "Escape") {
    language.open = false
    navigation(false)
  }
})
for (const link of all(".language a")) {
  link.addEventListener("click", () => { link.hash = location.hash })
}

function setupDrill() {
  const phases = JSON.parse(one("#curve").textContent)
  const buttons = all(".phases [data-cue]")
  const play = one(".toggle")
  const range = one(".plot input")
  const needle = one(".needle")
  const units = one(".time").textContent.split(" / ")[1]
  const format = new Intl.NumberFormat(document.documentElement.lang, { minimumFractionDigits: 2, maximumFractionDigits: 2 })
  const brake = one(".readings .brake b")
  const throttle = one(".readings .throttle b")
  let total = 0
  for (const phase of phases) {
    phase.start = total
    total += phase.seconds * 1000
  }
  let current = -1
  let frame = null
  let position = 0
  function seek(ms) {
    position = Math.min(total, Math.max(0,ms))
    const i = phases.findLastIndex(p => p.start <= position)
    const phase = phases[i]
    const u = (position - phase.start) / (phase.seconds * 1000)
    const points = phase.curve
    let j = 1
    while (j < points.length - 1 && points[j][0] < u) j++
    const [x0, y0] = points[j - 1]
    const [x1, y1] = points[j]
    const value = y0 + (y1-y0) * (u-x0) / (x1-x0)
    const pressure = Math.round(100 * value) + "%"
    needle.style.left = 100 * position / total + "%"
    needle.style.setProperty("--pressure", value * 100 + "%")
    needle.className = "needle " + phase.pedal
    brake.textContent = phase.pedal === "brake" ? pressure : "0%"
    throttle.textContent = phase.pedal === "throttle" ? pressure : "0%"
    one(".time").textContent = format.format(position / 1000) + " / " + units
    range.value = position
    range.setAttribute("aria-valuetext", buttons[i].lastChild.textContent + " · " + pressure + " · " + one(".time").textContent)
    if (i !== current) {
      buttons.forEach((button,k) => button.setAttribute("aria-pressed", String(i === k)))
      one(".cue").textContent = buttons[i].dataset.cue
      current = i
    }
  }
  function stop() {
    cancelAnimationFrame(frame)
    frame = null
    play.classList.remove("playing")
    play.setAttribute("aria-label", play.dataset.play)
  }
  function start() {
    stop()
    if (position === total) seek(0)
    const since = performance.now() - position
    play.classList.add("playing")
    play.setAttribute("aria-label", play.dataset.pause)
    function tick(now) {
      seek(now - since)
      if (position >= total) stop()
      else frame = requestAnimationFrame(tick)
    }
    frame = requestAnimationFrame(tick)
  }
  buttons.forEach((button,i) => {
    button.onclick = () => {
      stop()
      seek(phases[i].start + 500 * phases[i].seconds)
    }
  })
  play.onclick = () => frame === null ? start() : stop()
  range.oninput = () => { stop(); seek(Number(range.value)) }
  range.onpointerdown = stop
  one("#try").addEventListener("click", () => { seek(0); start() })
  document.addEventListener("visibilitychange", () => { if (document.hidden) stop() })
  seek(1250)
}

function swipe(element, move) {
  let start
  element.addEventListener("touchstart", e => {
    start = e.touches.length === 1 ? e.touches[0] : null
  }, { passive: true })
  element.addEventListener("touchend", e => {
    if (!start) return
    const end = e.changedTouches[0]
    const x = end.clientX - start.clientX
    if (Math.abs(x) > 48 && Math.abs(x) > Math.abs(end.clientY - start.clientY) * 1.5) move(x < 0 ? 1 : -1)
    start = null
  })
}

function setupGallery() {
  const photos = all(".gear img")
  const thumbnails = all(".thumbs button")
  const dialog = one("dialog")
  const stage = one(".stage img")
  const preview = one(".screen img")
  const choices = all(".selector button")
  const screenCount = choices.length
  let screen = 0
  let photo = 0
  let index = 0

  function setPhoto(step) {
    photo = (photo + step + photos.length) % photos.length
    photos.forEach((img,i) => { img.hidden = i !== photo })
    one(".gear-zoom span").textContent = photos[photo].alt
    one(".counter b").textContent = String(photo + 1).padStart(2, "0")
    one(".counter i").style.setProperty("--slide", photo)
  }
  function setScreen(i) {
    screen = i
    preview.src = thumbnails[i].firstElementChild.src
    preview.alt = thumbnails[i].getAttribute("aria-label")
    choices.forEach((button,k) => button.setAttribute("aria-pressed", String(k === i)))
  }
  function view(i) {
    index = (i + thumbnails.length) % thumbnails.length
    const thumb = thumbnails[index]
    stage.src = thumb.firstElementChild.src
    stage.alt = thumb.getAttribute("aria-label")
    one(".viewer-bar a").href = stage.src
    one(".viewer-bar span").textContent = String(index + 1).padStart(2,"0") + " / " + String(thumbnails.length).padStart(2,"0") + " · " + stage.alt
    one(".viewer p").textContent = thumb.dataset.desc
    thumbnails.forEach((button,k) => button.setAttribute("aria-pressed", String(k === index)))
    if (!dialog.open) dialog.showModal()
    thumb.scrollIntoView({ block: "nearest", inline: "nearest" })
  }
  const move = step => view(index + step)
  one(".carousel .prev").onclick = () => setPhoto(-1)
  one(".carousel .next").onclick = () => setPhoto(1)
  one(".gear-zoom").onclick = () => view(screenCount + photo)
  swipe(one(".hero-inner"), setPhoto)
  one(".screen").onclick = () => view(screen)
  choices.forEach((button,i) => { button.onclick = () => setScreen(i) })
  all(".equipment button").forEach((button,i) => { button.onclick = () => view(screenCount + i) })
  thumbnails.forEach((button,i) => { button.onclick = () => view(i) })
  one(".viewer-bar button").onclick = () => dialog.close()
  one(".stage .prev").onclick = () => move(-1)
  one(".stage .next").onclick = () => move(1)
  dialog.addEventListener("keydown", e => {
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      e.preventDefault()
      move(e.key === "ArrowLeft" ? -1 : 1)
    }
  })
  swipe(one(".stage"), move)
  dialog.addEventListener("click", e => { if (e.target === dialog) dialog.close() })
}

const profiles = all(".sim-list button")
for (const button of profiles) {
  button.onclick = () => {
    profiles.forEach(b => b.setAttribute("aria-pressed", String(b === button)))
    one(".sim-info h3").textContent = button.dataset.title
    one(".sim-info b").textContent = button.dataset.peak + "%"
    one(".sim-info p").textContent = button.dataset.tip
    one(".scale").style.setProperty("--peak", button.dataset.peak + "%")
  }
}
setupDrill()
setupGallery()
