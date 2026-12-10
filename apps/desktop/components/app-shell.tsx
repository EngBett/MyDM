"use client"

import { useEffect, useState } from "react"
import { toast } from "sonner"

import { SidebarInset, SidebarProvider } from "@mydm/ui/components/sidebar"
import { Toaster } from "@mydm/ui/components/sonner"
import { TooltipProvider } from "@mydm/ui/components/tooltip"
import { cn } from "@mydm/ui/lib/utils"
import { errorMessage, EVENTS, on, type Download } from "@/lib/api"
import { useDownloads } from "@/stores/downloads"
import { useShortcuts } from "@/hooks/use-shortcuts"
import { AddDownloadDialog } from "./add-download-dialog"
import { AppSidebar } from "./app-sidebar"
import { DetailsDialog } from "./details-dialog"
import { QueueFinishedDialog } from "./queue-finished-dialog"
import { QueuesDialog } from "./queues-dialog"
import { ThemeSync } from "./theme-sync"

function extractUrl(dt: DataTransfer): string | null {
  const uri = dt.getData("text/uri-list") || dt.getData("text/plain")
  const first = uri
    .split(/\r?\n/)
    .map((s) => s.trim())
    .find((s) => s && !s.startsWith("#"))
  if (!first) return null
  try {
    const u = new URL(first)
    return u.protocol === "http:" || u.protocol === "https:"
      ? u.toString()
      : null
  } catch {
    return null
  }
}

export function AppShell({ children }: { children: React.ReactNode }) {
  const [dragging, setDragging] = useState(false)
  useShortcuts()

  useEffect(() => {
    let cleanup: (() => void) | undefined
    useDownloads
      .getState()
      .init()
      .then((off) => (cleanup = off))
      .catch((e) => toast.error(`Couldn't load downloads: ${errorMessage(e)}`))

    const subs = [
      on<{ url: string; fileName: string }>(
        EVENTS.clipboardUrl,
        ({ url, fileName }) => {
          toast(`Download ${fileName}?`, {
            description: url,
            duration: 10_000,
            action: {
              label: "Download",
              onClick: () => useDownloads.getState().openAdd({ url }),
            },
          })
        }
      ),
      on<string>(EVENTS.openUrl, (url) =>
        useDownloads.getState().openAdd({ url })
      ),
      on<Download>(EVENTS.captured, (d) =>
        toast.success("Received from browser", { description: d.fileName })
      ),
    ]
    return () => {
      cleanup?.()
      subs.forEach((p) => void p.then((off) => off()))
    }
  }, [])

  return (
    <TooltipProvider delayDuration={400}>
      <ThemeSync />
      <SidebarProvider className="h-svh overflow-hidden">
        <AppSidebar />
        <SidebarInset
          className={cn(
            "min-w-0 overflow-hidden",
            dragging && "ring-2 ring-primary ring-inset"
          )}
          onDragOver={(e) => {
            if (
              e.dataTransfer.types.some(
                (t) => t === "text/uri-list" || t === "text/plain"
              )
            ) {
              e.preventDefault()
              setDragging(true)
            }
          }}
          onDragLeave={() => setDragging(false)}
          onDrop={(e) => {
            setDragging(false)
            const url = extractUrl(e.dataTransfer)
            if (url) {
              e.preventDefault()
              useDownloads.getState().openAdd({ url })
            }
          }}
        >
          {children}
        </SidebarInset>
      </SidebarProvider>
      <AddDownloadDialog />
      <DetailsDialog />
      <QueuesDialog />
      <QueueFinishedDialog />
      <Toaster position="bottom-right" richColors={false} closeButton />
    </TooltipProvider>
  )
}
