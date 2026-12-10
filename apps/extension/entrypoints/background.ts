/**
 * Service worker:
 *  - sniffs media requests (non-blocking webRequest) into a per-tab list in storage.session
 *  - hands matching browser downloads to MyDM (cancelling the browser copy only on success)
 *  - "Download with MyDM" context menu
 *  - answers the content-script widget and the popup
 * MV3 workers get killed at any time, so nothing important lives in globals.
 */
import type { CaptureRequest, MediaKind, ResolveResponse } from "@mydm/protocol"
import { browser, type Browser } from "wxt/browser"
import { defineBackground } from "wxt/utils/define-background"

import * as bridge from "@/lib/bridge"
import { shouldCapture, type CaptureRules } from "@/lib/capture"
import type { Capture, ListResult, MediaOption, Msg, PopupState, SendResult } from "@/lib/messages"
import { sitePolicy } from "@/lib/site-policy"
import { candidatesForVideo, mergeCandidate, toCandidate, type Candidate } from "@/lib/sniff"

const tabKey = (tabId: number) => `tab:${tabId}`
const drmKey = (tabId: number) => `drm:${tabId}`

async function getTab(tabId: number): Promise<Candidate[]> {
  return ((await browser.storage.session.get(tabKey(tabId)))[tabKey(tabId)] as Candidate[] | undefined) ?? []
}

// Serialise writes per tab so concurrent responses don't clobber each other.
const writeChains = new Map<number, Promise<void>>()
function updateTab(tabId: number, fn: (l: Candidate[]) => Candidate[]) {
  const prev = writeChains.get(tabId) ?? Promise.resolve()
  const next = prev
    .then(async () => {
      const list = fn(await getTab(tabId))
      await browser.storage.session.set({ [tabKey(tabId)]: list })
    })
    .catch(() => {})
  writeChains.set(tabId, next)
  return next
}

async function clearTab(tabId: number) {
  await browser.storage.session.remove([tabKey(tabId), drmKey(tabId)])
}

function headerValue(headers: Browser.webRequest.HttpHeader[] | undefined, name: string): string | undefined {
  return headers?.find((h) => h.name.toLowerCase() === name)?.value
}

// Request headers seen per request id (only needed until the response starts).
const reqHeaders = new Map<string, Record<string, string>>()

async function cookieHeader(url: string): Promise<string | undefined> {
  try {
    const cookies = await browser.cookies.getAll({ url })
    if (!cookies.length) return undefined
    return cookies.map((c) => `${c.name}=${c.value}`).join("; ")
  } catch {
    return undefined
  }
}

async function headersFor(url: string, referer: string | undefined, extra: Record<string, string> = {}) {
  const h: Record<string, string> = { "User-Agent": navigator.userAgent, ...extra }
  if (referer) h.Referer = referer
  const cookie = await cookieHeader(url)
  if (cookie) h.Cookie = cookie
  return h
}

async function recent(): Promise<Capture[]> {
  return ((await browser.storage.local.get("recent")).recent as Capture[] | undefined) ?? []
}
async function addRecent(c: Capture) {
  await browser.storage.local.set({ recent: [c, ...(await recent())].slice(0, 20) })
}
async function paused(): Promise<boolean> {
  return ((await browser.storage.local.get("paused")).paused as boolean | undefined) ?? false
}

let rulesCache: { rules: CaptureRules; at: number } | null = null
async function captureRules(): Promise<CaptureRules | null> {
  if (rulesCache && Date.now() - rulesCache.at < 30_000) return rulesCache.rules
  try {
    rulesCache = { rules: await bridge.rules(), at: Date.now() }
    return rulesCache.rules
  } catch {
    return null
  }
}

function fileNameOf(url: string): string {
  try {
    return decodeURIComponent(new URL(url).pathname.split("/").pop() || url)
  } catch {
    return url
  }
}

async function send(req: CaptureRequest): Promise<SendResult> {
  try {
    const id = await bridge.capture(req)
    await addRecent({ at: Date.now(), fileName: req.filenameHint || req.pageTitle || fileNameOf(req.url), url: req.url, id })
    return { ok: true, id }
  } catch (e) {
    const error = e instanceof Error ? e.message : String(e)
    await addRecent({ at: Date.now(), fileName: fileNameOf(req.url), url: req.url, error })
    return { ok: false, error }
  }
}

// Sites where the page URL (not sniffed segments) should be resolved by yt-dlp.
const PAGE_SITES = /(^|\.)(youtube\.com|youtu\.be|vimeo\.com|dailymotion\.com|twitch\.tv|tiktok\.com|twitter\.com|x\.com|instagram\.com|facebook\.com|reddit\.com|soundcloud\.com|bilibili\.com)$/i

function formatSize(n?: number | null) {
  if (!n) return undefined
  const u = ["B", "KB", "MB", "GB"]
  let i = 0
  while (n >= 1024 && i < u.length - 1) {
    n /= 1024
    i++
  }
  return `${n.toFixed(n >= 100 ? 0 : 1)} ${u[i]}`
}

function optionsFrom(r: ResolveResponse, url: string, kind: MediaKind): MediaOption[] {
  return r.formats.map((f) => ({
    url,
    kind,
    formatId: f.id,
    label: f.label,
    detail: formatSize(f.filesize),
    audioOnly: f.audioOnly,
  }))
}

async function listMedia(msg: Extract<Msg, { type: "media:list" }>, sender: Browser.runtime.MessageSender): Promise<ListResult> {
  const tabId = sender.tab?.id
  if (tabId === undefined) return { ok: false, error: "no tab" }
  if ((await browser.storage.session.get(drmKey(tabId)))[drmKey(tabId)]) return { ok: true, drm: true }
  const st = await bridge.status()
  if (!st.running) return { ok: false, error: "MyDM isn't running", appMissing: true }
  if (!st.paired) return { ok: false, error: "Pair the extension with MyDM first", needsPairing: true }

  const list = await getTab(tabId)
  const cands = candidatesForVideo(msg.currentSrc, sender.frameId ?? 0, list)
  const host = (() => {
    try {
      return new URL(msg.pageUrl).hostname
    } catch {
      return ""
    }
  })()
  try {
    const manifest = cands.find((c) => c.kind === "hls" || c.kind === "dash")
    if (PAGE_SITES.test(host) || (!manifest && !cands.some((c) => c.kind === "file"))) {
      const r = await bridge.resolve({ url: msg.pageUrl, kind: "page", pageUrl: msg.pageUrl, headers: await headersFor(msg.pageUrl, undefined) })
      if (r.drm) return { ok: true, drm: true }
      return { ok: true, drm: false, title: r.title, options: optionsFrom(r, msg.pageUrl, "page") }
    }
    if (manifest) {
      const r = await bridge.resolve({
        url: manifest.url,
        kind: manifest.kind,
        pageUrl: msg.pageUrl,
        headers: await headersFor(manifest.url, manifest.headers.Referer ?? msg.pageUrl, manifest.headers["User-Agent"] ? { "User-Agent": manifest.headers["User-Agent"] } : {}),
      })
      if (r.drm) return { ok: true, drm: true }
      return { ok: true, drm: false, title: r.title || msg.pageTitle, options: optionsFrom(r, manifest.url, manifest.kind) }
    }
    const options: MediaOption[] = cands
      .filter((c) => c.kind === "file")
      .map((c) => {
        const ext = fileNameOf(c.url).split(".").pop()?.toUpperCase() ?? "Video"
        return { url: c.url, kind: "file" as const, label: `Original ${ext.length <= 4 ? ext : "file"}`, detail: formatSize(c.size) }
      })
    return { ok: true, drm: false, title: msg.pageTitle, options }
  } catch (e) {
    return { ok: false, error: e instanceof Error ? e.message : String(e) }
  }
}

async function popupState(): Promise<PopupState> {
  const st = await bridge.status()
  return { ...st, paused: await paused(), recent: await recent(), policy: sitePolicy() }
}

export default defineBackground(() => {
  // ---------- media sniffing ----------
  const filter: Browser.webRequest.RequestFilter = { urls: ["<all_urls>"] }
  const extra = (["requestHeaders"] as string[]).concat(import.meta.env.FIREFOX ? [] : ["extraHeaders"])
  browser.webRequest.onBeforeSendHeaders.addListener(
    (d) => {
      if (d.tabId < 0) return undefined
      const h: Record<string, string> = {}
      const ref = headerValue(d.requestHeaders, "referer")
      const ua = headerValue(d.requestHeaders, "user-agent")
      if (ref) h.Referer = ref
      if (ua) h["User-Agent"] = ua
      reqHeaders.set(d.requestId, h)
      if (reqHeaders.size > 500) reqHeaders.delete(reqHeaders.keys().next().value!)
      return undefined
    },
    filter,
    extra as never,
  )
  browser.webRequest.onResponseStarted.addListener(
    (d) => {
      const headers = reqHeaders.get(d.requestId) ?? {}
      reqHeaders.delete(d.requestId)
      if (d.tabId < 0) return
      const len = headerValue(d.responseHeaders, "content-length")
      const c = toCandidate(
        {
          url: d.url,
          frameId: d.frameId,
          contentType: headerValue(d.responseHeaders, "content-type"),
          contentLength: len ? Number(len) : undefined,
          contentRange: headerValue(d.responseHeaders, "content-range"),
          statusCode: d.statusCode,
        },
        headers,
      )
      if (c) void updateTab(d.tabId, (l) => mergeCandidate(l, c))
    },
    filter,
    ["responseHeaders"],
  )

  // Clear a tab's list on navigation / close.
  browser.tabs.onUpdated.addListener((tabId, info) => {
    if (info.status === "loading" && info.url) void clearTab(tabId)
  })
  browser.tabs.onRemoved.addListener((tabId) => void clearTab(tabId))

  // ---------- download interception ----------
  browser.downloads.onCreated.addListener(async (item) => {
    if (await paused()) return
    const st = await bridge.status()
    if (!st.running || !st.paired) return // app closed → let the browser download normally
    const rules = await captureRules()
    if (!rules || !shouldCapture(item, rules)) return
    const url = item.finalUrl || item.url
    const res = await send({
      url,
      kind: "file",
      pageUrl: item.referrer || "",
      filenameHint: item.filename ? item.filename.split(/[\\/]/).pop() : undefined,
      headers: await headersFor(url, item.referrer || undefined),
    })
    if (res.ok) {
      try {
        await browser.downloads.cancel(item.id)
        await browser.downloads.erase({ id: item.id })
      } catch {
        /* already finished */
      }
    }
  })

  // ---------- context menu ----------
  browser.runtime.onInstalled.addListener(() => {
    browser.contextMenus.create({
      id: "mydm-download",
      title: "Download with MyDM",
      contexts: ["link", "image", "video", "audio"],
    })
  })
  browser.contextMenus.onClicked.addListener(async (info, tab) => {
    if (info.menuItemId !== "mydm-download") return
    const url = info.linkUrl || info.srcUrl
    if (!url || !/^https?:/.test(url)) return
    const pageUrl = info.pageUrl || tab?.url || ""
    await send({ url, kind: "file", pageUrl, pageTitle: tab?.title, headers: await headersFor(url, pageUrl) })
  })

  // ---------- messages ----------
  browser.runtime.onMessage.addListener((raw, sender, sendResponse) => {
    const msg = raw as Msg
    const reply = (p: Promise<unknown>) => {
      p.then(sendResponse, (e) => sendResponse({ ok: false, error: String(e) }))
      return true
    }
    switch (msg.type) {
      case "media:list":
        return reply(listMedia(msg, sender))
      case "media:send":
        return reply(
          (async () =>
            send({
              url: msg.url,
              kind: msg.kind,
              pageUrl: msg.pageUrl,
              pageTitle: msg.pageTitle,
              formatId: msg.formatId,
              filenameHint: msg.filenameHint,
              headers: await headersFor(msg.url, msg.pageUrl),
            }))(),
        )
      case "media:status":
        return reply(bridge.downloadStatus(msg.id))
      case "drm:detected":
        if (sender.tab?.id !== undefined) void browser.storage.session.set({ [drmKey(sender.tab.id)]: true })
        return false
      case "popup:state":
        return reply(popupState())
      case "popup:pair":
        return reply(bridge.pair(msg.code).then(() => ({ ok: true }), (e: Error) => ({ ok: false, error: e.message })))
      case "popup:unpair":
        return reply(bridge.unpair().then(() => ({ ok: true })))
      case "popup:setPaused":
        return reply(browser.storage.local.set({ paused: msg.paused }).then(() => ({ ok: true })))
    }
    return false
  })
})
