/**
 * Browser-only mock of the Rust commands (used when the UI runs outside Tauri).
 * Simulates progress so the table, status bar and dialogs can be developed in isolation.
 */
import type { commands } from "./bindings"
import type {
  Download_Serialize,
  ProgressEvent_Serialize,
  Queue_Serialize,
  Settings_Serialize,
} from "./bindings"

type Api = typeof commands
type Listener = (p: unknown) => void

const listeners = new Map<string, Set<Listener>>()
function emit(event: string, payload: unknown) {
  listeners.get(event)?.forEach((l) => l(payload))
}
export function mockListen(event: string, cb: Listener) {
  if (!listeners.has(event)) listeners.set(event, new Set())
  listeners.get(event)!.add(cb)
  return () => listeners.get(event)?.delete(cb)
}

const now = Date.now()
const MB = 1024 * 1024
function mk(
  i: number,
  name: string,
  size: number,
  done: number,
  status: Download_Serialize["status"],
  cat: Download_Serialize["category"]
): Download_Serialize {
  return {
    id: `mock-${i}`,
    url: `https://example.com/files/${encodeURIComponent(name)}`,
    finalUrl: null,
    fileName: name,
    saveDir: "~/Downloads",
    size,
    bytesDone: done,
    status,
    category: cat,
    kind: "file",
    resumable: true,
    etag: null,
    lastModified: null,
    mime: null,
    connections: 8,
    queueId: status === "queued" ? "main" : null,
    speedLimit: null,
    error: status === "failed" ? "HTTP 404: Not Found" : null,
    pageUrl: null,
    formatId: null,
    sha256: null,
    retries: 0,
    hadHeaders: false,
    createdAt: now - i * 3_600_000,
    completedAt: status === "completed" ? now - i * 3_000_000 : null,
  }
}

const downloads: Download_Serialize[] = [
  mk(
    1,
    "ubuntu-24.04-desktop-amd64.iso",
    5.7 * 1024 * MB,
    2.1 * 1024 * MB,
    "downloading",
    "programs"
  ),
  mk(
    2,
    "Conference keynote 1080p.mp4",
    812 * MB,
    380 * MB,
    "downloading",
    "video"
  ),
  mk(3, "annual-report-2026.pdf", 4.2 * MB, 4.2 * MB, "completed", "documents"),
  mk(
    4,
    "project-assets.zip",
    1.3 * 1024 * MB,
    220 * MB,
    "paused",
    "compressed"
  ),
  mk(5, "lofi-mix.mp3", 96 * MB, 0, "queued", "music"),
  mk(6, "old-link.bin", 0, 0, "failed", "other"),
]

let settings: Settings_Serialize = {
  launchAtStartup: false,
  theme: "system",
  closeToTray: true,
  defaultDir: "~/Downloads",
  categoryDirs: {},
  clipboardWatch: false,
  verifySha256: false,
  connections: 8,
  maxRetries: 5,
  connectTimeoutSec: 15,
  readTimeoutSec: 30,
  speedLimitBps: 1024 * 1024,
  speedLimitEnabled: false,
  minSegmentKib: 1024,
  bridgeEnabled: true,
  bridgePort: 47821,
  captureExtensions: ["zip", "exe", "mp4", "mp3", "pdf", "iso"],
  captureMinSizeKib: 0,
  ytdlpPath: null,
  ffmpegPath: null,
  preferredQuality: "best",
  preferredContainer: "mp4",
  cookieSites: [],
  notifyOnComplete: true,
  notifyOnError: true,
  allowPowerActions: false,
}

let queues: Queue_Serialize[] = [
  {
    id: "main",
    name: "Main queue",
    maxConcurrent: 3,
    schedule: {
      enabled: false,
      startTime: null,
      stopTime: null,
      days: [],
      onComplete: "none",
    },
    running: false,
    position: 0,
    items: ["mock-5"],
  },
]

if (typeof window !== "undefined") {
  setInterval(() => {
    for (const d of downloads) {
      if (d.status !== "downloading" || !d.size) continue
      const speed = d.category === "video" ? 6.5 * MB : 11 * MB
      d.bytesDone = Math.min(d.size, d.bytesDone + speed / 4)
      if (d.bytesDone >= d.size) {
        d.status = "completed"
        d.completedAt = Date.now()
        emit("download://changed", { ...d })
      }
      const ev: ProgressEvent_Serialize = {
        id: d.id,
        status: d.status,
        bytesDone: d.bytesDone,
        bytesTotal: d.size,
        speedBps: d.status === "downloading" ? speed : 0,
        etaSec:
          d.status === "downloading" ? (d.size - d.bytesDone) / speed : null,
        segments: Array.from({ length: 8 }, (_, k) => {
          const len = d.size! / 8
          return {
            start: k * len,
            end: (k + 1) * len - 1,
            done: Math.min(
              len,
              (d.bytesDone / d.size!) * len * (0.7 + (k % 3) * 0.15)
            ),
          }
        }),
        error: null,
      }
      emit("download://progress", ev)
    }
  }, 250)
}

const find = (id: string) => {
  const d = downloads.find((x) => x.id === id)
  if (!d) throw { code: "not_found", message: "not found" }
  return d
}
const setStatus = (id: string, s: Download_Serialize["status"]) => {
  const d = find(id)
  d.status = s
  emit("download://changed", { ...d })
  return null
}

let seq = 100
export const mockCommands: Api = {
  probeUrl: async (url) => {
    const name = decodeURIComponent(
      new URL(url).pathname.split("/").pop() || "download"
    )
    return {
      url,
      finalUrl: url,
      fileName: name,
      size: 42 * MB,
      resumable: true,
      etag: null,
      lastModified: null,
      mime: null,
      category: "other",
    }
  },
  addDownload: async (req) => {
    const d = mk(
      seq++,
      req.fileName || req.url.split("/").pop() || "download",
      42 * MB,
      0,
      req.start ? "downloading" : "queued",
      req.category ?? "other"
    )
    d.url = req.url
    d.createdAt = Date.now()
    downloads.unshift(d)
    emit("download://changed", { ...d })
    return d
  },
  pause: async (id) => setStatus(id, "paused"),
  resume: async (id) => setStatus(id, "downloading"),
  cancel: async (id) => {
    const d = find(id)
    d.bytesDone = 0
    d.error = "Cancelled"
    return setStatus(id, "failed")
  },
  restartDownload: async (id) => {
    find(id).bytesDone = 0
    return setStatus(id, "downloading")
  },
  remove: async (id) => {
    const i = downloads.findIndex((d) => d.id === id)
    if (i >= 0) downloads.splice(i, 1)
    emit("download://removed", id)
    return null
  },
  listDownloads: async () => downloads.map((d) => ({ ...d })),
  getDownload: async (id) => ({ ...find(id) }),
  getDownloadDetails: async (id) => {
    const d = find(id)
    return {
      download: { ...d },
      segments: d.size
        ? Array.from({ length: 8 }, (_, k) => ({
            start: (k * d.size!) / 8,
            end: ((k + 1) * d.size!) / 8 - 1,
            done: ((d.bytesDone / d.size!) * d.size!) / 8,
          }))
        : [],
      headers: [
        ["Referer", "https://example.com/"],
        ["Cookie", "<redacted, 48 bytes>"],
      ],
      log: [
        "12:00:01 added",
        "12:00:01 probe: size=… ranges=true",
        "12:00:02 segmented: 8 connection(s), 8 segment(s)",
      ],
      speedHistory: Array.from(
        { length: 60 },
        (_, i) => (6 + Math.sin(i / 5) * 2) * MB
      ),
    }
  },
  openFile: async () => null,
  openFolder: async () => null,
  setSpeedLimit: async (id, bps) => {
    if (!id) {
      settings = {
        ...settings,
        speedLimitEnabled: bps != null,
        speedLimitBps: bps ?? settings.speedLimitBps,
      }
      emit("settings://changed", settings)
    }
    return null
  },
  pauseAll: async () => {
    downloads
      .filter((d) => d.status === "downloading")
      .forEach((d) => setStatus(d.id, "paused"))
    return null
  },
  resumeAll: async () => {
    downloads
      .filter((d) => d.status === "paused")
      .forEach((d) => setStatus(d.id, "downloading"))
    return null
  },
  getSettings: async () => settings,
  saveSettings: async (s) => {
    settings = s as Settings_Serialize
    return settings
  },
  listQueues: async () => queues,
  saveQueue: async (q) => {
    const queue = { ...(q as Queue_Serialize), id: q.id || `q-${seq++}` }
    queues = [...queues.filter((x) => x.id !== queue.id), queue]
    return queue
  },
  deleteQueue: async (id) => {
    queues = queues.filter((q) => q.id !== id)
    return null
  },
  reorderQueue: async (id, items) => {
    queues = queues.map((q) => (q.id === id ? { ...q, items } : q))
    return null
  },
  moveToQueue: async () => null,
  startQueue: async (id) => {
    queues = queues.map((q) => (q.id === id ? { ...q, running: true } : q))
    return null
  },
  stopQueue: async (id) => {
    queues = queues.map((q) => (q.id === id ? { ...q, running: false } : q))
    return null
  },
  bridgeStatus: async () => ({
    running: true,
    port: 47821,
    error: null,
    pairedCount: 0,
    code: null,
  }),
  newPairingCode: async () => "482913",
  revokePairings: async () => null,
  mediaToolsInfo: async () => ({
    ytdlpPath: "/usr/local/bin/yt-dlp",
    ytdlpVersion: "2026.11.01",
    ffmpegPath: "/usr/local/bin/ffmpeg",
    ffmpegVersion: "7.1",
  }),
  updateYtdlp: async () => ({
    ytdlpPath: "/usr/local/bin/yt-dlp",
    ytdlpVersion: "2026.12.01",
    ffmpegPath: "/usr/local/bin/ffmpeg",
    ffmpegVersion: "7.1",
  }),
  resolveMedia: async () => ({
    title: "Sample video",
    drm: false,
    formats: [
      {
        id: "best",
        label: "Best quality",
        width: null,
        height: null,
        ext: "mp4",
        vcodec: null,
        acodec: null,
        filesize: null,
        audioOnly: false,
      },
      {
        id: "720",
        label: "720p MP4",
        width: 1280,
        height: 720,
        ext: "mp4",
        vcodec: "avc1",
        acodec: null,
        filesize: 80 * MB,
        audioOnly: false,
      },
      {
        id: "audio-m4a",
        label: "Audio only · M4A",
        width: null,
        height: null,
        ext: "m4a",
        vcodec: null,
        acodec: null,
        filesize: null,
        audioOnly: true,
      },
    ],
  }),
  powerAction: async () => null,
}
