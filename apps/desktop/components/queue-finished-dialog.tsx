"use client"

import { useEffect, useState } from "react"
import { toast } from "sonner"

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@mydm/ui/components/alert-dialog"
import { api, errorMessage, EVENTS, on, type Queue } from "@/lib/api"
import { useDownloads } from "@/stores/downloads"

const COUNTDOWN = 60

/** "Shut down / sleep when done": confirmation with a cancellable countdown. */
export function QueueFinishedDialog() {
  const [queue, setQueue] = useState<Queue | null>(null)
  const [left, setLeft] = useState(COUNTDOWN)
  const allow = useDownloads((s) => s.settings?.allowPowerActions ?? false)

  useEffect(() => {
    const p = on<Queue>(EVENTS.queueFinished, (q) => {
      void useDownloads.getState().refreshQueues()
      toast.success(`Queue “${q.name}” finished`)
      if (
        q.schedule.onComplete !== "none" &&
        useDownloads.getState().settings?.allowPowerActions
      ) {
        setLeft(COUNTDOWN)
        setQueue(q)
      }
    })
    return () => void p.then((off) => off())
  }, [])

  const action = queue?.schedule.onComplete

  const fire = () => {
    const a = action
    setQueue(null)
    if (a && a !== "none" && allow)
      api.powerAction(a).catch((e) => toast.error(errorMessage(e)))
  }

  useEffect(() => {
    if (!queue) return
    const timer = setTimeout(
      () => (left <= 1 ? fire() : setLeft(left - 1)),
      1000
    )
    return () => clearTimeout(timer)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [queue, left])

  return (
    <AlertDialog open={!!queue} onOpenChange={(o) => !o && setQueue(null)}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            {action === "shutdown" ? "Shutting down" : "Going to sleep"} in{" "}
            {left}s
          </AlertDialogTitle>
          <AlertDialogDescription>
            Queue “{queue?.name}” finished. Cancel to keep the computer on.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            onClick={(e) => {
              e.preventDefault()
              fire()
            }}
          >
            {action === "shutdown" ? "Shut down now" : "Sleep now"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
