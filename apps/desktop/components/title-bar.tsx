"use client"

import { useEffect, useState } from "react"
import { CopyIcon, MinusIcon, SquareIcon, XIcon } from "lucide-react"

import { Button } from "@mydm/ui/components/button"
import { SidebarTrigger } from "@mydm/ui/components/sidebar"
import { inTauri } from "@/lib/api"

async function win() {
  const { getCurrentWindow } = await import("@tauri-apps/api/window")
  return getCurrentWindow()
}

/** Custom window chrome (decorations: false). The whole bar is a drag region. */
export function TitleBar({ title }: { title?: string }) {
  const [maximized, setMaximized] = useState(false)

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

  return (
    <header
      data-tauri-drag-region
      className="flex h-10 shrink-0 items-center gap-2 border-b bg-background pl-2 select-none"
      onDoubleClick={act((w) => w.toggleMaximize())}
    >
      <SidebarTrigger />
      <span
        data-tauri-drag-region
        className="flex-1 truncate text-sm font-medium text-muted-foreground"
      >
        {title}
      </span>
      <div
        className="flex h-full items-stretch"
        onDoubleClick={(e) => e.stopPropagation()}
      >
        <Button
          variant="ghost"
          size="icon"
          className="h-full rounded-none"
          aria-label="Minimize"
          onClick={act((w) => w.minimize())}
        >
          <MinusIcon />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          className="h-full rounded-none"
          aria-label={maximized ? "Restore" : "Maximize"}
          onClick={act((w) => w.toggleMaximize())}
        >
          {maximized ? <CopyIcon /> : <SquareIcon />}
        </Button>
        <Button
          variant="ghost"
          size="icon"
          className="h-full rounded-none hover:bg-destructive hover:text-white"
          aria-label="Close"
          onClick={act((w) => w.close())}
        >
          <XIcon />
        </Button>
      </div>
    </header>
  )
}
