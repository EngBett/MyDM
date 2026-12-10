/** Chrome Web Store build: no widget on YouTube domains. */
export type SitePolicy = "store" | "full"

const STORE_BLOCKED = ["youtube.com", "youtu.be", "youtube-nocookie.com", "youtubekids.com", "music.youtube.com"]

export function sitePolicy(): SitePolicy {
  return import.meta.env.WXT_SITE_POLICY === "store" ? "store" : "full"
}

export function blockedByPolicy(hostname: string, policy: SitePolicy = sitePolicy()): boolean {
  if (policy === "full") return false
  const h = hostname.toLowerCase().replace(/\.$/, "")
  return STORE_BLOCKED.some((d) => h === d || h.endsWith(`.${d}`))
}
