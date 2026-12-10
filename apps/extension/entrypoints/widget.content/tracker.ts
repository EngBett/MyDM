/**
 * Tracks <video> elements on the page and decides which one the widget belongs to:
 * the video under the pointer, or (for a few seconds) one that just started playing.
 * Exposes a tiny external store for React (useSyncExternalStore).
 */

export interface WidgetState {
  video: HTMLVideoElement | null
  /** Top-right corner of the video in viewport coordinates, plus the user's drag offset. */
  pos: { top: number; right: number } | null
  /** Video is fullscreen itself (we can't overlay it). */
  hidden: boolean
  drm: boolean
}

const MIN_W = 160
const MIN_H = 90
const PLAY_SHOW_MS = 4000

export class VideoTracker {
  private state: WidgetState = { video: null, pos: null, hidden: false, drm: false }
  private listeners = new Set<() => void>()
  private videos = new Set<HTMLVideoElement>()
  private offsets = new WeakMap<HTMLVideoElement, { dx: number; dy: number }>()
  private dismissed = new WeakSet<HTMLVideoElement>()
  private hovered: HTMLVideoElement | null = null
  private playing: { v: HTMLVideoElement; until: number } | null = null
  /** Pointer is over the widget itself / popover open: keep it visible. */
  private pinned = false
  private raf = 0
  private observer: MutationObserver

  constructor(
    private signal: AbortSignal,
    private onFirstVideo: () => void,
  ) {
    this.observer = new MutationObserver((records) => {
      for (const r of records)
        for (const n of r.addedNodes) if (n instanceof Element) this.scan(n)
    })
    this.observer.observe(document.documentElement, { childList: true, subtree: true })
    signal.addEventListener("abort", () => {
      this.observer.disconnect()
      cancelAnimationFrame(this.raf)
    })
    this.scan(document.documentElement)

    const opts = { capture: true, passive: true, signal }
    document.addEventListener("pointermove", (e) => this.onPointer(e.clientX, e.clientY), opts)
    document.addEventListener("play", (e) => this.onPlay(e.target), opts)
    document.addEventListener("playing", (e) => this.onPlay(e.target), opts)
    window.addEventListener("scroll", () => this.tick(), opts)
    window.addEventListener("resize", () => this.tick(), opts)
  }

  subscribe = (fn: () => void) => {
    this.listeners.add(fn)
    return () => this.listeners.delete(fn)
  }
  getSnapshot = () => this.state

  private set(patch: Partial<WidgetState>) {
    const next = { ...this.state, ...patch }
    const p = next.pos
    const q = this.state.pos
    if (
      next.video === this.state.video &&
      next.hidden === this.state.hidden &&
      next.drm === this.state.drm &&
      (p === q || (p && q && Math.abs(p.top - q.top) < 0.5 && Math.abs(p.right - q.right) < 0.5))
    )
      return
    this.state = next
    for (const fn of this.listeners) fn()
  }

  private scan(root: Element) {
    const found = root instanceof HTMLVideoElement ? [root] : Array.from(root.querySelectorAll("video"))
    for (const v of found) {
      if (this.videos.has(v)) continue
      this.videos.add(v)
      if (this.videos.size === 1) this.onFirstVideo()
    }
  }

  private eligible(v: HTMLVideoElement) {
    if (!v.isConnected || this.dismissed.has(v)) return false
    const r = v.getBoundingClientRect()
    return r.width >= MIN_W && r.height >= MIN_H
  }

  private onPointer(x: number, y: number) {
    let hit: HTMLVideoElement | null = null
    for (const v of this.videos) {
      if (!v.isConnected) {
        this.videos.delete(v)
        continue
      }
      const r = v.getBoundingClientRect()
      if (x >= r.left && x <= r.right && y >= r.top && y <= r.bottom && this.eligible(v)) {
        // Prefer the smallest (innermost) video under the pointer.
        if (!hit || r.width * r.height < hit.getBoundingClientRect().width * hit.getBoundingClientRect().height) hit = v
      }
    }
    if (hit !== this.hovered) {
      this.hovered = hit
      this.tick()
    }
  }

  private onPlay(t: EventTarget | null) {
    if (!(t instanceof HTMLVideoElement)) return
    this.scan(t)
    if (!this.eligible(t)) return
    this.playing = { v: t, until: Date.now() + PLAY_SHOW_MS }
    this.tick()
    setTimeout(() => this.tick(), PLAY_SHOW_MS + 50)
  }

  setPinned(p: boolean) {
    this.pinned = p
    this.tick()
  }

  setDrm() {
    this.set({ drm: true })
  }

  dismiss() {
    if (this.state.video) this.dismissed.add(this.state.video)
    this.pinned = false
    this.hovered = null
    this.playing = null
    this.tick()
  }

  drag(dx: number, dy: number) {
    const v = this.state.video
    if (!v) return
    const o = this.offsets.get(v) ?? { dx: 0, dy: 0 }
    this.offsets.set(v, { dx: o.dx + dx, dy: o.dy + dy })
    this.tick()
  }

  /** Recompute which video is active and where the pill goes; loops on rAF while visible. */
  tick = () => {
    cancelAnimationFrame(this.raf)
    let v: HTMLVideoElement | null = null
    if (this.pinned && this.state.video?.isConnected) v = this.state.video
    else if (this.hovered && this.eligible(this.hovered)) v = this.hovered
    else if (this.playing && Date.now() < this.playing.until && this.eligible(this.playing.v)) v = this.playing.v

    if (!v) {
      this.set({ video: null, pos: null, hidden: false })
      return
    }
    const fs = document.fullscreenElement
    const r = v.getBoundingClientRect()
    const o = this.offsets.get(v) ?? { dx: 0, dy: 0 }
    const top = Math.min(Math.max(r.top + 8 + o.dy, 4), window.innerHeight - 40)
    const right = Math.min(Math.max(window.innerWidth - r.right + 8 - o.dx, 4), window.innerWidth - 60)
    this.set({ video: v, pos: { top, right }, hidden: fs === v })
    this.raf = requestAnimationFrame(this.tick)
  }
}
