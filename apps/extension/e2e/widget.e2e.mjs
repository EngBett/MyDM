// Browser smoke test for the video widget, run in Chrome for Testing (Puppeteer) with the
// unpacked `chrome-full` build loaded.
//
//   pnpm build:chrome-full && pnpm fixtures:media     (once)
//   pnpm fixtures                                     (another terminal; http://127.0.0.1:8787)
//   pnpm --filter @mydm/extension e2e
//
// Checks: the pill appears on hover (direct, late-inserted, iframe, HLS via hls.js); looks the
// same under hostile page CSS; the EME page shows the DRM message; the click flow reaches the
// service worker (with the desktop app closed it must say "MyDM isn't running").
// Screenshots go to e2e/out/.
import { mkdirSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"

import puppeteer from "puppeteer"

const here = dirname(fileURLToPath(import.meta.url))
const EXT = join(here, "../.output/chrome-mv3-full")
const OUT = join(here, "out")
const BASE = process.env.FIXTURES ?? "http://127.0.0.1:8787"
mkdirSync(OUT, { recursive: true })

const results = []
const check = (name, ok, detail = "") => {
  results.push({ name, ok })
  console.log(`${ok ? "✓" : "✗"} ${name}${detail ? ` — ${detail}` : ""}`)
}

const browser = await puppeteer.launch({
  headless: process.env.HEADFUL ? false : true,
  enableExtensions: [EXT],
  args: ["--autoplay-policy=no-user-gesture-required"],
  defaultViewport: { width: 1200, height: 800 },
})

/** Hover the first <video> in `frame` and return pill metrics from its shadow root. */
async function hoverAndMeasure(page, frame = page.mainFrame()) {
  const video = await frame.waitForSelector("video", { timeout: 10_000 })
  await frame.waitForFunction((v) => v.getBoundingClientRect().height > 90, { timeout: 10_000 }, video)
  const box = await video.boundingBox()
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await page.mouse.move(box.x + box.width / 2 + 5, box.y + box.height / 2 + 5)
  await frame.waitForFunction(
    () => document.querySelector("mydm-widget")?.shadowRoot?.querySelector("button"),
    { timeout: 5_000 },
  )
  return frame.evaluate(() => {
    const host = document.querySelector("mydm-widget")
    const btn = host.shadowRoot.querySelector("button")
    const r = btn.getBoundingClientRect()
    const v = document.querySelector("video").getBoundingClientRect()
    const cs = getComputedStyle(btn)
    return {
      text: btn.textContent.trim(),
      width: Math.round(r.width),
      height: Math.round(r.height),
      fontSize: cs.fontSize,
      fontFamily: cs.fontFamily,
      color: cs.color,
      bg: cs.backgroundColor,
      // pill sits inside the video's top-right corner
      inCorner: r.right <= v.right && r.right > v.right - 40 && r.top >= v.top && r.top < v.top + 40,
    }
  })
}

async function popoverText(page, frame = page.mainFrame()) {
  const r = await frame.evaluate(() => {
    const b = document.querySelector("mydm-widget").shadowRoot.querySelector("button").getBoundingClientRect()
    return { x: b.x + b.width / 2, y: b.y + b.height / 2 }
  })
  await page.mouse.click(r.x, r.y)
  await frame.waitForFunction(
    () => {
      const c = document.querySelector("mydm-widget")?.shadowRoot?.querySelector("[data-slot=popover-content]")
      return c && !c.textContent.includes("Looking for streams")
    },
    { timeout: 15_000 },
  )
  return frame.evaluate(() => document.querySelector("mydm-widget").shadowRoot.querySelector("[data-slot=popover-content]").textContent)
}

try {
  const page = await browser.newPage()

  await page.goto(`${BASE}/video/direct.html`)
  const ref = await hoverAndMeasure(page)
  check("direct: pill on hover", ref.text === "Download video" && ref.inCorner, JSON.stringify(ref))
  await page.screenshot({ path: join(OUT, "direct.png") })
  const txt = await popoverText(page)
  check("direct: click reaches the service worker", /MyDM isn't running|Pair|Original|Best quality/.test(txt), txt.slice(0, 80))
  await page.screenshot({ path: join(OUT, "direct-popover.png") })

  await page.goto(`${BASE}/video/hostile-css.html`)
  const hostile = await hoverAndMeasure(page)
  const same = ["text", "width", "height", "fontSize", "fontFamily", "color", "bg"].every((k) => hostile[k] === ref[k])
  check("hostile CSS: pill identical", same, same ? "" : JSON.stringify({ ref, hostile }))
  await page.screenshot({ path: join(OUT, "hostile-css.png") })

  await page.goto(`${BASE}/video/late-video.html`)
  await new Promise((r) => setTimeout(r, 3500))
  const late = await hoverAndMeasure(page)
  check("late video: MutationObserver picks it up", late.text === "Download video")

  await page.goto(`${BASE}/video/iframe.html`)
  const frameHandle = await page.waitForSelector("iframe")
  const frame = await frameHandle.contentFrame()
  const inFrame = await hoverAndMeasure(page, frame)
  check("iframe: widget runs in all frames", inFrame.text === "Download video")

  await page.goto(`${BASE}/video/drm.html`)
  await hoverAndMeasure(page)
  const drm = await popoverText(page)
  check("EME page: DRM message", drm.includes("This video is DRM-protected and can't be downloaded"), drm.slice(0, 80))
  await page.screenshot({ path: join(OUT, "drm.png") })

  // Popup (opened as a page): with the app closed it must say so.
  const sw = await browser.waitForTarget((t) => t.type() === "service_worker" && t.url().startsWith("chrome-extension://"))
  const extId = new URL(sw.url()).host
  const popup = await browser.newPage()
  await popup.setViewport({ width: 360, height: 420, deviceScaleFactor: 2 })
  await popup.goto(`chrome-extension://${extId}/popup.html`)
  await popup.waitForFunction(() => document.body.innerText.includes("Capture browser downloads"), { timeout: 10_000 })
  const popupText = await popup.evaluate(() => document.body.innerText)
  check("popup: shows app status", /App not running|Connected|Not paired/.test(popupText))
  await popup.screenshot({ path: join(OUT, "popup.png") })
  await popup.close()

  if (!process.env.OFFLINE) {
    await page.goto(`${BASE}/video/hls.html`)
    await page.evaluate(() => document.querySelector("video").play().catch(() => {}))
    const hls = await hoverAndMeasure(page)
    check("HLS (hls.js, blob: src): pill on hover", hls.text === "Download video")
  }
} catch (e) {
  check("unexpected error", false, e.stack)
} finally {
  await browser.close()
}

const failed = results.filter((r) => !r.ok).length
console.log(`\n${results.length - failed}/${results.length} passed`)
process.exit(failed ? 1 : 0)
