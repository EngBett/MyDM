/** Client for the desktop app's local bridge (127.0.0.1 only). Runs in the service worker. */
import {
  BRIDGE_PORT_RANGE,
  CaptureResponse,
  DEFAULT_BRIDGE_PORT,
  HealthResponse,
  PairResponse,
  ResolveResponse,
  type CaptureRequest,
  type ResolveRequest,
} from "@mydm/protocol"
import { browser } from "wxt/browser"

import type { CaptureRules } from "./capture"

const KEY = "bridge"
interface Stored {
  token?: string
  port?: number
}

export class BridgeError extends Error {
  constructor(
    message: string,
    public status = 0,
  ) {
    super(message)
  }
}

async function stored(): Promise<Stored> {
  return ((await browser.storage.local.get(KEY))[KEY] as Stored | undefined) ?? {}
}
async function save(s: Stored) {
  await browser.storage.local.set({ [KEY]: s })
}

async function fetchJson(url: string, init: RequestInit = {}, timeoutMs = 4000): Promise<Response> {
  const ctl = new AbortController()
  const t = setTimeout(() => ctl.abort(), timeoutMs)
  try {
    return await fetch(url, { ...init, signal: ctl.signal })
  } finally {
    clearTimeout(t)
  }
}

async function health(port: number): Promise<boolean> {
  try {
    const r = await fetchJson(`http://127.0.0.1:${port}/health`, {}, 800)
    if (!r.ok) return false
    return HealthResponse.safeParse(await r.json()).success
  } catch {
    return false
  }
}

let cachedPort: { port: number; at: number } | null = null

/** Find the app: last known port first, then the 10-port range. Cached for 10 s. */
export async function findApp(): Promise<number | null> {
  if (cachedPort && Date.now() - cachedPort.at < 10_000) return cachedPort.port
  const s = await stored()
  const ports = [s.port, ...Array.from({ length: BRIDGE_PORT_RANGE }, (_, i) => DEFAULT_BRIDGE_PORT + i)].filter(
    (p, i, a): p is number => !!p && a.indexOf(p) === i,
  )
  for (const p of ports) {
    if (await health(p)) {
      cachedPort = { port: p, at: Date.now() }
      if (s.port !== p) await save({ ...s, port: p })
      return p
    }
  }
  cachedPort = null
  return null
}

export async function status(): Promise<{ running: boolean; paired: boolean; port: number | null }> {
  const port = await findApp()
  const s = await stored()
  return { running: port !== null, paired: !!s.token, port }
}

export async function pair(code: string): Promise<void> {
  const port = await findApp()
  if (port === null) throw new BridgeError("MyDM isn't running")
  const r = await fetchJson(`http://127.0.0.1:${port}/pair`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ code }),
  })
  if (!r.ok) throw new BridgeError(r.status === 403 ? "Wrong or expired code" : `Pairing failed (${r.status})`, r.status)
  const { token } = PairResponse.parse(await r.json())
  await save({ ...(await stored()), token, port })
}

export async function unpair() {
  await save({ ...(await stored()), token: undefined })
}

async function authed(path: string, init: RequestInit = {}, timeoutMs = 8000): Promise<Response> {
  const port = await findApp()
  if (port === null) throw new BridgeError("MyDM isn't running")
  const { token } = await stored()
  if (!token) throw new BridgeError("Not paired with MyDM", 401)
  const r = await fetchJson(
    `http://127.0.0.1:${port}${path}`,
    { ...init, headers: { ...(init.headers ?? {}), Authorization: `Bearer ${token}`, "Content-Type": "application/json" } },
    timeoutMs,
  )
  if (r.status === 401) throw new BridgeError("Pairing was revoked — pair again", 401)
  if (!r.ok) {
    const body = (await r.json().catch(() => ({}))) as { error?: string }
    throw new BridgeError(body.error ?? `MyDM error ${r.status}`, r.status)
  }
  return r
}

export async function capture(req: CaptureRequest): Promise<string> {
  const r = await authed("/downloads", { method: "POST", body: JSON.stringify(req) }, 15_000)
  return CaptureResponse.parse(await r.json()).id
}

export async function resolve(req: ResolveRequest): Promise<ResolveResponse> {
  const r = await authed("/media/resolve", { method: "POST", body: JSON.stringify(req) }, 70_000)
  return ResolveResponse.parse(await r.json())
}

export async function rules(): Promise<CaptureRules> {
  const r = await authed("/capture-rules")
  return (await r.json()) as CaptureRules
}

export async function downloadStatus(id: string): Promise<{ status: string; bytesDone: number; bytesTotal?: number | null }> {
  const r = await authed(`/downloads/${encodeURIComponent(id)}`)
  return (await r.json()) as { status: string; bytesDone: number; bytesTotal?: number | null }
}
