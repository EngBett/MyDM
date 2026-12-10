/** Should a browser download be handed to the app? */
export interface CaptureRules {
  enabled: boolean
  extensions: string[]
  minSizeKib: number
}

export interface DownloadLike {
  url: string
  finalUrl?: string
  filename?: string
  mime?: string
  fileSize?: number
  totalBytes?: number
}

export function extensionOf(item: DownloadLike): string | null {
  const name = item.filename || ""
  const fromName = name.split(/[\\/]/).pop()?.match(/\.([a-z0-9]{1,8})$/i)?.[1]
  if (fromName) return fromName.toLowerCase()
  for (const u of [item.finalUrl, item.url]) {
    if (!u) continue
    try {
      const m = new URL(u).pathname.match(/\.([a-z0-9]{1,8})$/i)
      if (m) return m[1]!.toLowerCase()
    } catch {
      /* ignore */
    }
  }
  return null
}

export function shouldCapture(item: DownloadLike, rules: CaptureRules): boolean {
  if (!rules.enabled) return false
  const url = item.finalUrl || item.url
  if (!/^https?:/i.test(url)) return false // blob:, data:, file: stay in the browser
  const ext = extensionOf(item)
  if (!ext || !rules.extensions.map((e) => e.toLowerCase()).includes(ext)) return false
  const size = Math.max(item.fileSize ?? -1, item.totalBytes ?? -1)
  if (rules.minSizeKib > 0 && size >= 0 && size < rules.minSizeKib * 1024) return false
  return true
}
