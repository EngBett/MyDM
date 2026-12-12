"use client"

import { useEffect, useState } from "react"
import { CopyIcon, MinusIcon, SquareIcon, XIcon } from "lucide-react"

import { Button } from "@mydm/ui/components/button"
import { SidebarTrigger, useSidebar } from "@mydm/ui/components/sidebar"
import { cn } from "@mydm/ui/lib/utils"
import { inTauri } from "@/lib/api"

async function win() {
  const { getCurrentWindow } = await import("@tauri-apps/api/window")
  return getCurrentWindow()
}

/**
 * Window title bar. The whole bar is a drag region; double-click to maximize is
 * handled by Tauri's drag-region script.
 *
 * - macOS: the native traffic lights are drawn over the top-left corner
 *   (`titleBarStyle: Overlay` in tauri.macos.conf.json), so no caption buttons here.
 * - Windows: flat 46px caption buttons on the right, red close on hover.
 * - Linux: small round buttons on the right, GNOME/Adwaita-style.
 */
export function TitleBar({ title }: { title?: string }) {
  const [maximized, setMaximized] = useState(false)
  const { state } = useSidebar()

  useEffect(() => {
    if (!inTauri()) return
    let off: (() => void) | undefined
    void win().then(async (w) => {
      setMaximized(await w.isMaximized())
      off = await w.onResized(async () => setMaximized(await w.isMaximized()))
    })
    return () => off?.()
  }, [])

  const act =
    (fn: (w: Awaited<ReturnType<typeof win>>) => Promise<void>) => () => {
      if (inTauri()) void win().then(fn)
    }

  const caption = cn(
    "h-full rounded-none",
    "windows:w-[46px]",
    "linux:size-6 linux:rounded-full linux:bg-muted linux:hover:bg-accent"
  )

  return (
    <header
      data-tauri-drag-region
      className={cn(
        "flex h-10 shrink-0 items-center gap-2 border-b bg-background pl-2 select-none",
        // With the sidebar collapsed to icons, the traffic lights overhang into this bar.
        state === "collapsed" && "macos:pl-12"
      )}
    >
      <SidebarTrigger />
      <span
        data-tauri-drag-region
        className="flex-1 truncate text-sm font-medium text-muted-foreground"
      >
        {title}
      </span>
      <div className="flex h-full items-stretch macos:hidden linux:items-center linux:gap-3 linux:pr-3">
        <Button
          variant="ghost"
          size="icon"
          className={caption}
          aria-label="Minimize"
          onClick={act((w) => w.minimize())}
        >
          <MinusIcon />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          className={caption}
          aria-label={maximized ? "Restore" : "Maximize"}
          onClick={act((w) => w.toggleMaximize())}
        >
          {maximized ? <CopyIcon /> : <SquareIcon />}
        </Button>
        <Button
          variant="ghost"
          size="icon"
          className={cn(
            caption,
            "windows:hover:bg-destructive! windows:hover:text-white!"
          )}
          aria-label="Close"
          onClick={act((w) => w.close())}
        >
          <XIcon />
        </Button>
      </div>
    </header>
  )
}
