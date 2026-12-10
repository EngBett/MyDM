/** Media sniffing: pure helpers used by the service worker (unit-tested). */
import { classifyMedia, type MediaKind } from "@mydm/protocol"

export interface Candidate {
  url: string
  kind: MediaKind
  frameId: number
  contentType?: string
  size?: number
  /** Referer / User-Agent seen on the request. Cookies are read via the cookies API when sending. */
  headers: Record<string, string>
  at: number
}

const SEGMENT_EXT = /\.(ts|m4s|m4f|m4v|aac|vtt|webvtt|cmfv|cmfa|fmp4)(\?|$)/i
const SEGMENT_TYPES = ["video/mp2t", "video/iso.segment", "audio/iso.segment", "text/vtt"]

export function isSegment(url: string, contentType?: string): boolean {
  const ct = (contentType ?? "").split(";")[0]!.trim().toLowerCase()
  if (SEGMENT_TYPES.includes(ct)) return true
  try {
    const p = new URL(url).pathname
    return SEGMENT_EXT.test(p) || /\/(seg|segment|chunk|frag)[-_]?\d+/i.test(p)
  } catch {
    return false
  }
}

/** Strip volatile query params (byte ranges, tokens stay) to detect "the same file". */
export function fileKey(url: string): string {
  try {
    const u = new URL(url)
    for (const k of ["range", "bytestart", "byteend", "rn", "rbuf"]) u.searchParams.delete(k)
    u.hash = ""
    return u.toString()
  } catch {
    return url
  }
}

export interface ResponseInfo {
  url: string
  frameId: number
  contentType?: string
  contentLength?: number
  /** e.g. "bytes 0-1023/52428800" */
  contentRange?: string
  statusCode: number
}

/** Decide whether a response is a media candidate; returns null for non-media and HLS/DASH segments. */
export function toCandidate(r: ResponseInfo, headers: Record<string, string>, now = Date.now()): Candidate | null {
  if (r.statusCode >= 400) return null
  if (r.url.startsWith("blob:") || r.url.startsWith("data:")) return null
  const kind = classifyMedia(r.url, r.contentType)
  if (!kind) return null
  if (kind === "file" && isSegment(r.url, r.contentType)) return null
  let size = r.contentLength
  const total = r.contentRange?.match(/\/(\d+)\s*$/)
  if (total) size = Number(total[1])
  if (kind === "file" && size !== undefined && size < 64 * 1024 && !r.contentRange) return null // thumbnails, beacons
  return { url: r.url, kind, frameId: r.frameId, contentType: r.contentType, size, headers, at: now }
}

/** Add a candidate to a tab's list: dedupe byte-range chunks of the same file, newest first, capped. */
export function mergeCandidate(list: Candidate[], c: Candidate, max = 50): Candidate[] {
  const key = fileKey(c.url)
  const existing = list.find((x) => fileKey(x.url) === key)
  if (existing) {
    existing.size = Math.max(existing.size ?? 0, c.size ?? 0) || existing.size
    existing.at = c.at
    return list
  }
  return [c, ...list].slice(0, max)
}

/**
 * Candidates for one <video>: match `currentSrc` when it's a real URL; for `blob:` (MSE players)
 * use the manifests seen in that frame (falling back to the whole tab).
 */
export function candidatesForVideo(currentSrc: string, frameId: number, list: Candidate[]): Candidate[] {
  if (currentSrc && /^https?:/.test(currentSrc)) {
    const key = fileKey(currentSrc)
    const exact = list.filter((c) => fileKey(c.url) === key)
    if (exact.length) return exact
    const kind = classifyMedia(currentSrc)
    return [{ url: currentSrc, kind: kind ?? "file", frameId, headers: {}, at: Date.now() }]
  }
  const manifests = list.filter((c) => c.kind === "hls" || c.kind === "dash")
  const inFrame = manifests.filter((c) => c.frameId === frameId)
  if (inFrame.length) return inFrame
  if (manifests.length) return manifests
  return list.filter((c) => c.kind === "file" && c.frameId === frameId)
}
