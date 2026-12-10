/** Minimal i18n: one dictionary per locale; English only for now. */
const en = {
  appName: "MyDM",
  "nav.all": "All downloads",
  "nav.downloading": "Downloading",
  "nav.completed": "Completed",
  "nav.unfinished": "Unfinished",
  "nav.queued": "Queued",
  "nav.categories": "Categories",
  "nav.queues": "Queues",
  "cat.video": "Video",
  "cat.music": "Music",
  "cat.documents": "Documents",
  "cat.compressed": "Compressed",
  "cat.programs": "Programs",
  "cat.other": "Other",
  "tb.add": "Add URL",
  "tb.resume": "Resume",
  "tb.pause": "Pause",
  "tb.stop": "Stop",
  "tb.delete": "Delete",
  "tb.startQueue": "Start queue",
  "tb.stopQueue": "Stop queue",
  "tb.settings": "Settings",
  "col.name": "Name",
  "col.size": "Size",
  "col.progress": "Progress",
  "col.speed": "Speed",
  "col.eta": "Time left",
  "col.status": "Status",
  "col.added": "Added",
  "status.queued": "Queued",
  "status.probing": "Connecting",
  "status.downloading": "Downloading",
  "status.merging": "Merging",
  "status.paused": "Paused",
  "status.completed": "Completed",
  "status.failed": "Failed",
  "empty.title": "No downloads yet",
  "empty.body":
    "Paste a link with Add URL, drop a link on the window, or send one from the browser extension.",
  "empty.filtered": "Nothing here",
  "empty.filteredBody": "No downloads match this view.",
  "statusbar.active": "active",
  "statusbar.limit": "Limit",
  "toast.added": "Download added",
  "toast.paused": "Paused",
  "toast.resumed": "Resumed",
  "toast.stopped": "Stopped",
  "toast.removed": "Removed",
  "toast.copied": "Link copied",
  "toast.saved": "Settings saved",
  drm: "This video is DRM-protected and can't be downloaded",
} as const

export type I18nKey = keyof typeof en
const dict: Record<I18nKey, string> = en

export function t(
  key: I18nKey,
  vars?: Record<string, string | number>
): string {
  let s: string = dict[key] ?? key
  if (vars)
    for (const [k, v] of Object.entries(vars))
      s = s.replaceAll(`{${k}}`, String(v))
  return s
}
