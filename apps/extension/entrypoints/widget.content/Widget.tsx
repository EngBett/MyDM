import { Alert, AlertDescription, AlertTitle } from "@mydm/ui/components/alert"
import { Button } from "@mydm/ui/components/button"
import { Popover, PopoverAnchor, PopoverContent, PopoverDescription, PopoverHeader, PopoverTitle } from "@mydm/ui/components/popover"
import { Separator } from "@mydm/ui/components/separator"
import { Spinner } from "@mydm/ui/components/spinner"
import { CheckIcon, CircleAlertIcon, DownloadIcon, EyeOffIcon, LockIcon, MusicIcon, VideoIcon, XIcon } from "lucide-react"
import { useEffect, useRef, useState, useSyncExternalStore } from "react"
import { browser } from "wxt/browser"

import type { ListResult, MediaOption, Msg, SendResult } from "@/lib/messages"

import type { VideoTracker } from "./tracker"

const ask = <T,>(m: Msg) => browser.runtime.sendMessage(m) as Promise<T>

type Phase =
  | { k: "idle" }
  | { k: "loading" }
  | { k: "list"; result: ListResult }
  | { k: "sending"; option: MediaOption }
  | { k: "sent" }
  | { k: "failed"; error: string }

export const DRM_MESSAGE = "This video is DRM-protected and can't be downloaded"

export function Widget({ tracker, container, onHideSite }: { tracker: VideoTracker; container: HTMLElement; onHideSite: () => void }) {
  const state = useSyncExternalStore(tracker.subscribe, tracker.getSnapshot)
  const [phase, setPhase] = useState<Phase>({ k: "idle" })
  const [shownFor, setShownFor] = useState<HTMLVideoElement | null>(null)
  const open = phase.k === "list" || phase.k === "loading"
  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null)

  // A different video → start over (adjusting state during render; no effect needed).
  if (state.video && state.video !== shownFor) {
    setShownFor(state.video)
    setPhase({ k: "idle" })
  }

  useEffect(() => tracker.setPinned(open || phase.k === "sending"), [open, phase.k, tracker])

  useEffect(() => {
    if (phase.k !== "sent" && phase.k !== "failed") return
    const t = setTimeout(() => setPhase({ k: "idle" }), phase.k === "sent" ? 3000 : 5000)
    return () => clearTimeout(t)
  }, [phase.k])

  if (!state.video || !state.pos || state.hidden) return null

  async function list() {
    if (state.drm) {
      setPhase({ k: "list", result: { ok: true, drm: true } })
      return
    }
    setPhase({ k: "loading" })
    const v = state.video!
    try {
      const result = await ask<ListResult>({ type: "media:list", currentSrc: v.currentSrc || v.src, pageUrl: location.href, pageTitle: document.title })
      setPhase({ k: "list", result })
    } catch (e) {
      setPhase({ k: "list", result: { ok: false, error: String(e) } })
    }
  }

  async function send(option: MediaOption, title?: string) {
    setPhase({ k: "sending", option })
    try {
      const r = await ask<SendResult>({
        type: "media:send",
        url: option.url,
        kind: option.kind,
        formatId: option.formatId,
        pageUrl: location.href,
        pageTitle: title || document.title,
      })
      setPhase(r.ok ? { k: "sent" } : { k: "failed", error: r.error })
    } catch (e) {
      setPhase({ k: "failed", error: String(e) })
    }
  }

  const label =
    phase.k === "sending" ? "Sending…" : phase.k === "sent" ? "Sent to MyDM" : phase.k === "failed" ? "Couldn't send" : "Download video"

  return (
    <div
      className="pointer-events-auto fixed flex items-center gap-0.5 rounded-lg bg-background/95 p-0.5 font-sans text-foreground shadow-lg ring-1 ring-foreground/10 backdrop-blur"
      style={{ top: state.pos.top, right: state.pos.right }}
      onPointerEnter={() => tracker.setPinned(true)}
      onPointerLeave={() => tracker.setPinned(open || phase.k === "sending")}
    >
      <Popover open={open} onOpenChange={(o) => !o && setPhase({ k: "idle" })}>
        <PopoverAnchor asChild>
          <Button
            size="sm"
            variant={phase.k === "failed" ? "destructive" : "default"}
            title={phase.k === "failed" ? phase.error : "Download with MyDM (drag to move)"}
            className="cursor-grab touch-none active:cursor-grabbing"
            onPointerDown={(e) => {
              drag.current = { x: e.clientX, y: e.clientY, moved: false }
              try {
                e.currentTarget.setPointerCapture(e.pointerId)
              } catch {
                /* synthetic/inactive pointer */
              }
            }}
            onPointerMove={(e) => {
              const d = drag.current
              if (!d) return
              const dx = e.clientX - d.x
              const dy = e.clientY - d.y
              if (!d.moved && Math.hypot(dx, dy) < 4) return
              d.moved = true
              d.x = e.clientX
              d.y = e.clientY
              tracker.drag(dx, dy)
            }}
            onPointerUp={() => {
              const moved = drag.current?.moved
              drag.current = null
              if (!moved && (phase.k === "idle" || phase.k === "failed")) void list()
            }}
          >
            {phase.k === "sending" || phase.k === "loading" ? (
              <Spinner data-icon="inline-start" />
            ) : phase.k === "sent" ? (
              <CheckIcon data-icon="inline-start" />
            ) : phase.k === "failed" ? (
              <CircleAlertIcon data-icon="inline-start" />
            ) : (
              <DownloadIcon data-icon="inline-start" />
            )}
            {label}
          </Button>
        </PopoverAnchor>
        <PopoverContent container={container} align="end" className="pointer-events-auto w-80 font-sans" onOpenAutoFocus={(e) => e.preventDefault()}>
          <MediaList phase={phase} onPick={send} onHideSite={onHideSite} />
        </PopoverContent>
      </Popover>
      <Button size="icon-sm" variant="ghost" title="Hide for this video" aria-label="Hide" onClick={() => tracker.dismiss()}>
        <XIcon />
      </Button>
    </div>
  )
}

function MediaList({
  phase,
  onPick,
  onHideSite,
}: {
  phase: Phase
  onPick: (o: MediaOption, title?: string) => void
  onHideSite: () => void
}) {
  if (phase.k === "loading")
    return (
      <div className="flex items-center gap-2 p-1 text-muted-foreground">
        <Spinner />
        Looking for streams…
      </div>
    )
  if (phase.k !== "list") return null
  const r = phase.result
  return (
    <>
      {!r.ok ? (
        <Alert variant="destructive">
          <CircleAlertIcon />
          <AlertTitle>{r.error}</AlertTitle>
          {(r.needsPairing || r.appMissing) && (
            <AlertDescription>
              {r.appMissing ? "Start the MyDM desktop app and try again." : "Click the MyDM toolbar icon to pair."}
            </AlertDescription>
          )}
        </Alert>
      ) : r.drm ? (
        <Alert>
          <LockIcon />
          <AlertTitle>{DRM_MESSAGE}</AlertTitle>
        </Alert>
      ) : r.options.length === 0 ? (
        <Alert>
          <CircleAlertIcon />
          <AlertTitle>No downloadable stream found</AlertTitle>
          <AlertDescription>Start playing the video, then try again.</AlertDescription>
        </Alert>
      ) : (
        <>
          <PopoverHeader>
            <PopoverTitle className="line-clamp-2">{r.title || "Download video"}</PopoverTitle>
            <PopoverDescription>Choose a quality to send to MyDM.</PopoverDescription>
          </PopoverHeader>
          <ul className="-mx-1 flex max-h-72 flex-col overflow-y-auto">
            {r.options.map((o) => (
              <li key={`${o.url}#${o.formatId ?? ""}`}>
                <Button variant="ghost" className="w-full justify-start" onClick={() => onPick(o, r.title)}>
                  {o.audioOnly ? <MusicIcon data-icon="inline-start" /> : <VideoIcon data-icon="inline-start" />}
                  <span className="truncate">{o.label}</span>
                  {o.detail && <span className="ml-auto pl-2 text-muted-foreground tabular-nums">{o.detail}</span>}
                </Button>
              </li>
            ))}
          </ul>
        </>
      )}
      <Separator />
      <Button variant="link" size="xs" className="self-start px-0 text-muted-foreground" onClick={onHideSite}>
        <EyeOffIcon data-icon="inline-start" />
        Don&apos;t show on this site
      </Button>
    </>
  )
}
