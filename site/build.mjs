import { readFile, writeFile, mkdir, access } from "node:fs/promises"
import { deepStrictEqual } from "node:assert"
import { createHash } from "node:crypto"

const root = new URL("../", import.meta.url)
const file = name => new URL(name, root)
const read = name => readFile(file(name), "utf8")
const json = async name => JSON.parse(await read(name))
const languages = { en: "English", ru: "Русский", es: "Español", fr: "Français", de: "Deutsch" }
const base = "https://mr-lexus.github.io/SimGym/"
const repo = "https://github.com/mr-lexus/SimGym"
const { version } = await json("package.json")
const tag = "v" + version + "-beta.1"
const release = repo + "/releases/tag/" + tag
const asset = repo + "/releases/download/" + tag + "/"
const setup = asset + "SimGym_" + version + "_x64-setup.exe"
const drill = (await json("src-tauri/resources/exercises.json")).find(item => item.id === "switch-clean")
const profiles = await json("src-tauri/resources/simulators.json")
const brakePeak = Math.max(...drill.phases.filter(p => p.pedal === "brake").flatMap(p => p.curve.map(([,y]) => y)))
const referencePeak = profiles.find(p => p.id === "universal").peak
const screenIds = ["library", "training", "setup", "compare", "results", "progress"]
const trainingIndex = screenIds.indexOf("training")
const sections = ["training", "gallery", "profiles", "start", "faq"]
const folder = lang => lang === "en" ? "" : lang + "/"
const pad = num => String(num).padStart(2, "0")
const hash = data => createHash("sha256").update(data).digest("hex").slice(0, 10)
const css = "style.css?v=" + hash((await read("docs/style.css")).replaceAll("\r", ""))
const js = "site.js?v=" + hash((await read("docs/site.js")).replaceAll("\r", ""))
const cover = "media/share.jpg?v=" + hash(await readFile(file("docs/media/share.jpg")))
const paths = {
  globe: '<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/>',
  down: '<path d="M6 9l6 6 6-6"/>',
  menu: '<path d="M2 5h20M2 12h20M2 19h20"/>',
  close: '<path d="M5 5l14 14M19 5 5 19"/>',
  arrow: '<path d="M4 12h16m-7-7 7 7-7 7"/>',
  external: '<path d="M6 18 18 6M6 6h12v12"/>',
  download: '<path d="M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4"/>',
  windows: '<path fill="currentColor" stroke="none" d="M2 2h9.2v9.2H2zm10.8 0H22v9.2h-9.2zM2 12.8h9.2V22H2zm10.8 0H22V22h-9.2z"/>',
  play: '<path fill="currentColor" d="m7 4 13 8-13 8z"/>',
  pause: '<path stroke-width="4" d="M8 5v14M16 5v14"/>',
  expand: '<path d="M9 4H4v5m11-5h5v5M4 15v5h5m6 0h5v-5"/>',
  github: '<path stroke="none" fill="currentColor" d="M12 .7A11.55 11.55 0 0 0 8.36 23.2c.58.1.79-.25.79-.56v-2.16c-3.22.7-3.9-1.37-3.9-1.37-.52-1.34-1.28-1.7-1.28-1.7-1.05-.72.08-.71.08-.71 1.17.08 1.78 1.2 1.78 1.2 1.04 1.77 2.71 1.26 3.38.96.11-.75.41-1.26.74-1.55-2.57-.29-5.27-1.29-5.27-5.72 0-1.27.45-2.3 1.19-3.11-.12-.29-.52-1.47.11-3.07 0 0 .97-.31 3.18 1.19a11 11 0 0 1 5.79 0c2.2-1.5 3.18-1.19 3.18-1.19.63 1.6.23 2.78.11 3.07.74.81 1.19 1.84 1.19 3.11 0 4.44-2.71 5.42-5.29 5.71.42.36.79 1.07.79 2.16v3.18c0 .31.21.67.8.56A11.55 11.55 0 0 0 12 .7Z"/>',
  signal: '<path d="M1 17h4l4-12 5 15 3-9h6"/>',
  wheel: '<circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="2"/><path d="M2.2 10h6l2 1m11.6-1h-6l-2 1m-2.5 3L10 21m3-7 1 7"/>',
  levels: '<path d="M4 20v-4h3v4zm7 0V10h3v10zm7 0V4h3v16z"/>',
  flag: '<path d="M3 22V4m0 1c7-6 10 5 18-1v11c-8 6-11-5-18 1"/>',
}
const icon = name => `<svg class="icon ${name}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[name]}</svg>`
const brand = `<a class="brand" href="#top" aria-label="SimGym"><svg viewBox="60 130 410 252" aria-hidden="true">${(await read("public/mark.svg")).match(/<path[^>]+>/)[0]}</svg><span>Sim<span>Gym</span></span></a>`
const duration = drill.phases.reduce((v,p) => v + p.seconds, 0)
function plot() {
  let offset = 0
  return drill.phases.map(p => {
    const points = p.curve.map(([u,val]) => [Math.round(1000 * (offset + u * p.seconds) / duration), 100 - val * 100])
    offset += p.seconds
    return `<g class="${p.pedal}"><polygon points="${points[0][0]},100 ${points.join(" ")} ${points.at(-1)[0]},100" fill="url(#${p.pedal})"/>
      <polyline points="${points.join(" ")}" fill="none" stroke="currentColor" stroke-width="3" vector-effect="non-scaling-stroke" stroke-linejoin="round"/></g>`
  }).join("")
}

function page(lang,t,app) {
  const prefix = lang === "en" ? "./" : "../"
  const url = base + folder(lang)
  const drillLabel = app.exercises[drill.id]
  const number = new Intl.NumberFormat(lang,{maximumFractionDigits:2}).format
  const percent = new Intl.NumberFormat(lang, { style: "percent", maximumFractionDigits: 1 }).format
  const profileLead = t.profileLead.replace("{drill}", drillLabel.name).replace("{fraction}", percent(brakePeak))
  const targets = profiles.map(p => {
    // Same brake scaling as SimulatorProfile::adapt, rounded as in the app.
    const value = brakePeak * (p.peak / referencePeak)
    return {
      ...p, ...app.simulators[p.id],
      title: p.id === "universal" ? app.universal : p.game + " " + p.name,
      target: Math.round((value + Number.EPSILON) * 1000) / 1000,
      selected: p.id === "acc-gt3",
    }
  })
  const label = (n,title) => `<p class="label"><i aria-hidden="true"></i>${n ? pad(n) + " &nbsp;/&nbsp; " : ""}${title}</p>`
  const download = `<a class="button primary" href="${setup}">${icon("windows")}${t.download}${icon("download")}</a>`
  const meta = `<div class="meta"><a href="${release}">${tag}</a><span>Windows 10 / 11 · x64</span><span>285 MiB</span></div>`
  const arrows = `<button class="prev" aria-label="${t.previous}">${icon("arrow")}</button><button class="next" aria-label="${t.next}">${icon("arrow")}</button>`
  const pictures = screenIds.map((name,i) => [`${prefix}media/${lang}/${name}.png`, ...t.shots[i]])
  const faq = (items,open) => items.map(([q,a],i) =>
    `<details${open && !i ? " open" : ""}><summary>${open ? '<span>'+pad(i+1)+'</span>' : ''}${q}</summary><p>${a}</p></details>`).join("\n")
  const data = drill.phases.map(({pedal,seconds,curve}) => ({pedal,seconds,curve}))
  return `<!doctype html>
<!-- Generated by npm run site. Edit site/build.mjs and site/${lang}.json. -->
<html lang="${lang}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${t.title}</title>
  <meta name="description" content="${t.intro}">
  <meta name="theme-color" content="#090a0b">
  <link rel="canonical" href="${url}">
  ${Object.keys(languages).map(l => `<link rel="alternate" hreflang="${l}" href="${base + folder(l)}">`).join("\n  ")}
  <link rel="alternate" hreflang="x-default" href="${base}">
  <meta property="og:type" content="website">
  <meta property="og:title" content="${t.title}">
  <meta property="og:description" content="${t.intro}">
  <meta property="og:url" content="${url}">
  <meta property="og:image" content="${base + cover}">
  <meta property="og:image:alt" content="SimGym · ${t.kicker}">
  <meta name="twitter:card" content="summary_large_image">
  <link rel="icon" href="${prefix}mark.svg" type="image/svg+xml">
  <link rel="preload" as="font" type="font/woff2" crossorigin href="${prefix}fonts/roboto-condensed-${lang === "ru" ? "cyrillic" : "latin"}.woff2">
  <link rel="stylesheet" href="${prefix + css}">
  <script defer src="${prefix + js}"></script>
</head>
<body id="top">
  <a class="skip" href="#training">${t.skip}</a>
  <header>
    <div class="wrap bar">
      ${brand}
      <nav id="nav" aria-label="${t.menu}">${sections.map((s,i)=>`<a href="#${s}">${t.nav[i]}</a>`).join("")}</nav>
      <div class="tools">
        <details class="language">
          <summary aria-label="${t.language}">${icon("globe")}${lang.toUpperCase()}${icon("down")}</summary>
          <div>${Object.entries(languages).map(([l,name]) => `<a href="${prefix + folder(l)}" lang="${l}" hreflang="${l}"${l===lang?' aria-current="page"':''}>${name}</a>`).join("")}</div>
        </details>
        <a class="source" href="${repo}" aria-label="GitHub">${icon("github")}<span>GitHub</span>${icon("external")}</a>
        <button id="menu" aria-label="${t.menu}" aria-expanded="false" aria-controls="nav">${icon("menu")}${icon("close")}</button>
      </div>
    </div>
  </header>
  <main>
    <section class="hero" aria-label="SimGym">
      <div class="wrap hero-content">
        <div class="copy">
          ${label(0,t.kicker)}
          <h1>${t.hero[0]}<br><em>${t.hero[1]}</em></h1>
          <p class="intro">${t.intro}</p>
          <div class="actions">${download}<a href="#training" class="button outline" id="try">${icon("play")}${t.watch}</a></div>
          ${meta}
        </div>
        <button class="preview" data-screen="${trainingIndex}" aria-label="${t.zoom} · ${drillLabel.name}" aria-describedby="hint" aria-haspopup="dialog">
          <img width="1440" height="900" fetchpriority="high" src="${pictures[trainingIndex][0]}" alt="${drillLabel.name}">
          <span id="hint">${t.preview}${icon("expand")}</span>
        </button>
      </div>
    </section>
    <div class="stats"><dl class="wrap">
      ${[Object.keys(app.exercises).length,profiles.length,3,Object.keys(app.programs).length].map((v,i)=>`<div>${icon(["signal","wheel","levels","flag"][i])}<dt>${t.stats[i]}</dt><dd>${v}</dd></div>`).join("\n      ")}
    </dl></div>

    <section id="training" class="wrap block">
      <div class="heading"><div>${label(1,t.demo)}<h2>${drillLabel.name}</h2></div><p>${t.demoLead}</p></div>
      <div class="trainer">
        <div class="readings"><span class="brake">${app.brake} <b>0%</b></span><span class="throttle">${app.throttle} <b>0%</b></span><span class="time">0.00 / ${number(duration)} ${app.sec}</span></div>
        <div class="plot">
          <div class="y-axis">${[100,75,50,25,0].map(y=>`<span>${y}%</span>`).join("")}</div>
          <svg viewBox="0 0 1000 100" preserveAspectRatio="none" aria-hidden="true">
            <defs>${["brake","throttle"].map(p=>`<linearGradient id="${p}" class="${p}" x2="0" y2="1"><stop stop-color="currentColor" stop-opacity=".38"/><stop offset="1" stop-color="currentColor" stop-opacity=".02"/></linearGradient>`).join("")}</defs>
            ${plot()}
          </svg>
          <div class="needle"></div>
          <input type="range" min="0" step="1" max="${duration*1000}" value="0" aria-label="${t.time}">
        </div>
        <div class="x-axis">${Array.from({length:8},(_,i)=>`<span>${number(i/2)} ${app.sec}</span>`).join("")}</div>
        <div class="phases">
          <button class="toggle" aria-label="${t.play}" data-play="${t.play}" data-pause="${t.pause}">${icon("play")}${icon("pause")}</button>
          ${drillLabel.phases.map((name,i)=>`<button data-cue="${t.cues[i]}" aria-pressed="${!i}"><span>${pad(i+1)}</span>${name}</button>`).join("")}
        </div>
        <p class="cue">${t.cues[0]}</p>
      </div>
      <script type="application/json" id="curve">${JSON.stringify(data)}</script>
    </section>

    <section id="gallery" class="shade"><div class="wrap block">
      <div class="heading"><div>${label(2,t.nav[1])}<h2>${t.gallery}</h2></div><p>${t.galleryLead}</p></div>
      <div class="showcase">
        <div class="selector" role="group" aria-label="${t.screens}">
          ${t.shots.map(([title,desc],i)=>`<button aria-pressed="${!i}"><span>${pad(i+1)}</span><strong>${title}</strong><small>${desc}</small></button>`).join("\n          ")}
        </div>
        <button class="screen" aria-label="${t.zoom}"><img width="1440" height="900" loading="lazy" src="${pictures[0][0]}" alt="${t.shots[0][0]}">${icon("expand")}</button>
      </div>
    </div></section>

    <section id="profiles" class="wrap block">
      <div class="heading"><div>${label(3,t.profiles)}<h2>${t.profileTitle}</h2></div><p>${profileLead}</p></div>
      <div class="sim-list">
        ${targets.map(p => `<button aria-pressed="${p.selected}" aria-controls="profile-${p.id}"><span>${p.title}</span><b>${percent(p.target)}</b></button>`).join("\n        ")}
        <div class="sim-info" aria-live="polite">
          ${targets.map(p => `<article id="profile-${p.id}"${p.selected ? "" : " hidden"}>
            <h3>${p.title}</h3>
            <dl>
              <div><dt>${t.peak}</dt><dd>${percent(p.target)}</dd></div>
              <div><dt>${app.profilePeak}</dt><dd>${percent(p.peak / 100)}</dd></div>
            </dl>
            <div class="scale" style="--peak:${Math.round(p.target * 1000) / 10}%"></div>
            <p>${p.evidence}</p>
            <a href="${p.url ?? repo + "/blob/" + tag + "/src-tauri/resources/exercises.json"}">${p.source} ${icon("external")}</a>
          </article>`).join("\n          ")}
        </div>
      </div>
      <p class="profile-note">${t.profileNote}</p>
    </section>

    <section id="tips" class="shade"><div class="wrap block split">
      <div>${label(4,t.advice)}<h2>${t.tipsTitle}</h2></div><div class="accordion">${faq(t.tips,true)}</div>
    </div></section>

    <section id="start" class="wrap block">
      ${label(5,t.nav[3])}<h2>${t.start}</h2>
      <ol class="steps">${t.steps.map(([title,desc],i)=>`<li><span>${pad(i+1)}</span><h3>${title}</h3><p>${desc}</p></li>`).join("")}</ol>
    </section>
    <section id="faq" class="wrap block split"><div>${label(6,"FAQ")}<h2>${t.faq}</h2></div><div class="accordion">${faq(t.questions,false)}</div></section>
    <section class="finish"><div class="wrap">
      <h2>${t.final}</h2>${download}${meta}
      <div class="links"><a href="${asset}simgym.exe">${t.portable} · 11 MiB ${icon("download")}</a><a href="${release}">${t.notes} ${icon("external")}</a></div>
    </div></section>
  </main>
  <footer class="wrap">${brand}<a href="${repo}">GitHub</a><a href="${repo}/issues">${t.issues}</a><a href="${repo}/blob/main/LICENSE">Apache-2.0</a><a href="#top">${t.top} ↑</a></footer>
  <dialog aria-label="${t.nav[1]}">
    <div class="viewer">
      <div class="viewer-bar"><span></span><a target="_blank" rel="noopener" aria-label="${t.zoom}" title="${t.zoom}">${icon("expand")}</a><button aria-label="${t.close}">${icon("close")}</button></div>
      <div class="stage">${arrows}<img alt=""></div>
      <p></p>
      <div class="thumbs">${pictures.map(([src,title,desc])=>`<button aria-label="${title}" data-desc="${desc}"><img alt="" loading="lazy" src="${src}"></button>`).join("")}</div>
    </div>
  </dialog>
</body>
</html>
`
}

function shape(value) {
  if (Array.isArray(value)) return value.map(shape)
  if (typeof value !== "object") return typeof value
  return Object.fromEntries(Object.entries(value).map(([key,v])=>[key,shape(v)]))
}
const expected = shape(await json("site/en.json"))
for (const lang of Object.keys(languages)) {
  const t = await json("site/" + lang + ".json")
  deepStrictEqual(shape(t), expected, lang)
  const app = await json("src/locales/" + lang + ".json")
  const html = page(lang,t,app)
  const output = "docs/" + folder(lang) + "index.html"
  for(const name of screenIds) await access(file("docs/media/" + lang + "/" + name + ".png"))
  if(process.argv.includes("--check")) {
    if((await read(output)).replaceAll("\r","") !== html) throw new Error("Run npm run site: " + output)
  } else {
    await mkdir(file("docs/" + folder(lang)), { recursive: true })
    await writeFile(file(output),html)
  }
}
