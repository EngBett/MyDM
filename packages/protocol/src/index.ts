/**
 * Shared bridge protocol between the MyDM browser extension and the desktop app.
 * Mirrored in Rust: apps/desktop/src-tauri/src/bridge/protocol.rs (serde, camelCase).
 */
import { z } from "zod"

export const DEFAULT_BRIDGE_PORT = 47821
export const BRIDGE_PORT_RANGE = 10 // 47821..47830

export const MediaKind = z.enum(["file", "hls", "dash", "page"])
export type MediaKind = z.infer<typeof MediaKind>

export const CaptureRequest = z.object({
  /** file URL, manifest URL, or page URL (kind 'page') */
  url: z.string().url(),
  kind: MediaKind,
  pageUrl: z.string(),
  pageTitle: z.string().optional(),
  filenameHint: z.string().optional(),
  /** Referer, User-Agent, Cookie (only when allowed) */
  headers: z.record(z.string(), z.string()),
  /** chosen rendition from /media/resolve */
  formatId: z.string().optional(),
})
export type CaptureRequest = z.infer<typeof CaptureRequest>

export const MediaFormat = z.object({
  id: z.string(),
  label: z.string(),
  width: z.number().optional(),
  height: z.number().optional(),
  ext: z.string(),
  vcodec: z.string().optional(),
  acodec: z.string().optional(),
  filesize: z.number().optional(),
  audioOnly: z.boolean(),
})
export type MediaFormat = z.infer<typeof MediaFormat>

export const ResolveRequest = z.object({
  url: z.string().url(),
  kind: MediaKind,
  pageUrl: z.string(),
  headers: z.record(z.string(), z.string()),
})
export type ResolveRequest = z.infer<typeof ResolveRequest>

export const ResolveResponse = z.object({
  title: z.string(),
  drm: z.boolean(),
  formats: z.array(MediaFormat),
})
export type ResolveResponse = z.infer<typeof ResolveResponse>

export const DownloadStatus = z.enum([
  "queued",
  "probing",
  "downloading",
  "merging",
  "paused",
  "completed",
  "failed",
])
export type DownloadStatus = z.infer<typeof DownloadStatus>

export const SegmentProgress = z.object({
  start: z.number(),
  end: z.number(),
  done: z.number(),
})
export type SegmentProgress = z.infer<typeof SegmentProgress>

export const ProgressEvent = z.object({
  id: z.string(),
  status: DownloadStatus,
  bytesDone: z.number(),
  bytesTotal: z.number().optional(),
  speedBps: z.number(),
  etaSec: z.number().optional(),
  segments: z.array(SegmentProgress).optional(),
  error: z.string().optional(),
})
export type ProgressEvent = z.infer<typeof ProgressEvent>

export const PairRequest = z.object({ code: z.string().regex(/^\d{6}$/) })
export type PairRequest = z.infer<typeof PairRequest>

export const PairResponse = z.object({ token: z.string(), appVersion: z.string() })
export type PairResponse = z.infer<typeof PairResponse>

export const HealthResponse = z.object({
  app: z.literal("mydm"),
  version: z.string(),
  paired: z.boolean(),
})
export type HealthResponse = z.infer<typeof HealthResponse>

export const CaptureResponse = z.object({ id: z.string() })
export type CaptureResponse = z.infer<typeof CaptureResponse>

export const ErrorResponse = z.object({ error: z.string() })
export type ErrorResponse = z.infer<typeof ErrorResponse>

/** Media detection helpers shared by the extension (and documented for Rust). */
export const MEDIA_CONTENT_TYPES = [
  "application/vnd.apple.mpegurl",
  "application/x-mpegurl",
  "application/dash+xml",
] as const

export const MEDIA_EXTENSIONS = [".mp4", ".webm", ".mkv", ".m3u8", ".mpd", ".mp3", ".m4a"] as const

export function classifyMedia(url: string, contentType?: string): MediaKind | null {
  const ct = (contentType ?? "").split(";")[0]!.trim().toLowerCase()
  let path = ""
  try {
    path = new URL(url).pathname.toLowerCase()
  } catch {
    return null
  }
  if (ct === "application/vnd.apple.mpegurl" || ct === "application/x-mpegurl" || path.endsWith(".m3u8"))
    return "hls"
  if (ct === "application/dash+xml" || path.endsWith(".mpd")) return "dash"
  if (ct.startsWith("video/") || ct.startsWith("audio/")) return "file"
  if (MEDIA_EXTENSIONS.some((e) => path.endsWith(e))) return "file"
  return null
}
