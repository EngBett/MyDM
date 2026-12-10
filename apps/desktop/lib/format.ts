const UNITS = ["B", "KB", "MB", "GB", "TB"]

export function formatBytes(n: number | null | undefined, digits = 1): string {
  if (n == null || !Number.isFinite(n)) return "—"
  if (n < 1024) return `${n} B`
  let i = 0
  let v = n
  while (v >= 1024 && i < UNITS.length - 1) {
    v /= 1024
    i++
  }
  return `${v.toFixed(v >= 100 ? 0 : digits)} ${UNITS[i]}`
}

export function formatSpeed(bps: number | null | undefined): string {
  if (!bps) return "—"
  return `${formatBytes(bps)}/s`
}

export function formatEta(sec: number | null | undefined): string {
  if (sec == null || !Number.isFinite(sec)) return "—"
  if (sec < 60) return `${Math.max(1, Math.round(sec))}s`
  const m = Math.floor(sec / 60)
  if (m < 60) return `${m}m ${Math.round(sec % 60)}s`
  const h = Math.floor(m / 60)
  if (h < 48) return `${h}h ${m % 60}m`
  return `${Math.floor(h / 24)}d`
}

export function formatDate(ms: number): string {
  const d = new Date(ms)
  const today = new Date()
  const sameDay = d.toDateString() === today.toDateString()
  return sameDay
    ? d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })
    : d.toLocaleDateString(undefined, {
        year: "numeric",
        month: "short",
        day: "numeric",
      })
}

export function percent(
  done: number,
  total: number | null | undefined
): number {
  if (!total) return 0
  return Math.min(100, (done / total) * 100)
}

/** Parse "2.5 MB/s"-ish input from settings into bytes/s. Accepts KB, MB. */
export function parseRate(input: string): number | null {
  const m = input.trim().match(/^(\d+(?:\.\d+)?)\s*(k|kb|m|mb)?(?:\/s)?$/i)
  if (!m) return null
  const n = parseFloat(m[1]!)
  const unit = (m[2] ?? "kb").toLowerCase()
  return Math.round(n * (unit.startsWith("m") ? 1024 * 1024 : 1024))
}
