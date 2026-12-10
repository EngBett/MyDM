import type { MediaFormat, MediaKind } from "@mydm/protocol"

/** Content script ⇄ service worker messages. */
export type Msg =
  | { type: "media:list"; currentSrc: string; pageUrl: string; pageTitle: string }
  | { type: "media:send"; url: string; kind: MediaKind; pageUrl: string; pageTitle: string; formatId?: string; filenameHint?: string }
  | { type: "media:status"; id: string }
  | { type: "drm:detected" }
  | { type: "popup:state" }
  | { type: "popup:pair"; code: string }
  | { type: "popup:unpair" }
  | { type: "popup:setPaused"; paused: boolean }

export interface MediaOption {
  /** What to send: a direct file, a manifest + formatId, or the page URL + formatId (yt-dlp). */
  url: string
  kind: MediaKind
  formatId?: string
  label: string
  detail?: string
  audioOnly?: boolean
}

export type ListResult =
  | { ok: true; drm: false; title?: string; options: MediaOption[] }
  | { ok: true; drm: true }
  | { ok: false; error: string; needsPairing?: boolean; appMissing?: boolean }

export type SendResult = { ok: true; id: string } | { ok: false; error: string }

export interface Capture {
  at: number
  fileName: string
  url: string
  id?: string
  error?: string
}

export interface PopupState {
  running: boolean
  paired: boolean
  port: number | null
  paused: boolean
  recent: Capture[]
  policy: "store" | "full"
}

export type { MediaFormat }
