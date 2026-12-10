"use client"

import { toast } from "sonner"

import { api, errorMessage } from "./api"
import { t } from "./i18n"
import { useDownloads } from "@/stores/downloads"

async function each(
  ids: string[],
  fn: (id: string) => Promise<unknown>,
  done: string
) {
  if (ids.length === 0) return
  const results = await Promise.allSettled(ids.map(fn))
  const failed = results.filter(
    (r) => r.status === "rejected"
  ) as PromiseRejectedResult[]
  if (failed.length) toast.error(errorMessage(failed[0]!.reason))
  else toast.success(ids.length > 1 ? `${done} · ${ids.length}` : done)
}

export const actions = {
  pause: (ids: string[]) => each(ids, (id) => api.pause(id), t("toast.paused")),
  resume: (ids: string[]) =>
    each(ids, (id) => api.resume(id), t("toast.resumed")),
  stop: (ids: string[]) =>
    each(ids, (id) => api.cancel(id), t("toast.stopped")),
  restart: (ids: string[]) =>
    each(ids, (id) => api.restartDownload(id), "Restarted"),
  remove: (ids: string[], deleteFile: boolean) =>
    each(ids, (id) => api.remove(id, deleteFile), t("toast.removed")),
  /** Space: pause what's running, resume what isn't. */
  toggle: (ids: string[]) => {
    const { downloads } = useDownloads.getState()
    const running = ids.filter((id) =>
      ["downloading", "probing", "merging", "queued"].includes(
        downloads[id]?.status ?? ""
      )
    )
    return running.length ? actions.pause(running) : actions.resume(ids)
  },
  openFile: async (id: string) => {
    try {
      await api.openFile(id)
    } catch (e) {
      toast.error(errorMessage(e))
    }
  },
  openFolder: async (id: string) => {
    try {
      await api.openFolder(id)
    } catch (e) {
      toast.error(errorMessage(e))
    }
  },
  copyUrl: async (url: string) => {
    try {
      await navigator.clipboard.writeText(url)
      toast.success(t("toast.copied"))
    } catch (e) {
      toast.error(errorMessage(e))
    }
  },
  startQueue: async (id: string) => {
    try {
      await api.startQueue(id)
      await useDownloads.getState().refreshQueues()
      toast.success("Queue started")
    } catch (e) {
      toast.error(errorMessage(e))
    }
  },
  stopQueue: async (id: string) => {
    try {
      await api.stopQueue(id)
      await useDownloads.getState().refreshQueues()
      toast.success("Queue stopped")
    } catch (e) {
      toast.error(errorMessage(e))
    }
  },
  moveToQueue: async (ids: string[], queueId: string | null) =>
    each(
      ids,
      (id) => api.moveToQueue(id, queueId),
      queueId ? "Moved to queue" : "Removed from queue"
    ),
}
