"use client"

import { create } from "zustand"

import {
  api,
  EVENTS,
  on,
  type Category,
  type Download,
  type ProgressEvent,
  type Queue,
  type Settings,
} from "@/lib/api"

export type Filter =
  | { kind: "all" }
  | { kind: "downloading" }
  | { kind: "completed" }
  | { kind: "unfinished" }
  | { kind: "queued" }
  | { kind: "category"; category: Category }
  | { kind: "queue"; id: string }

export type AddDialogState = { open: boolean; url?: string; fileName?: string }

interface DownloadsState {
  loaded: boolean
  downloads: Record<string, Download>
  progress: Record<string, ProgressEvent>
  queues: Queue[]
  settings: Settings | null
  filter: Filter
  selection: string[]
  search: string
  addDialog: AddDialogState
  detailsId: string | null
  queuesOpen: boolean

  init: () => Promise<() => void>
  refresh: () => Promise<void>
  refreshQueues: () => Promise<void>
  setFilter: (f: Filter) => void
  setSelection: (ids: string[]) => void
  setSearch: (s: string) => void
  openAdd: (s?: Omit<AddDialogState, "open">) => void
  closeAdd: () => void
  openDetails: (id: string | null) => void
  setQueuesOpen: (o: boolean) => void
  setSettings: (s: Settings) => void
}

export const useDownloads = create<DownloadsState>((set, get) => ({
  loaded: false,
  downloads: {},
  progress: {},
  queues: [],
  settings: null,
  filter: { kind: "all" },
  selection: [],
  search: "",
  addDialog: { open: false },
  detailsId: null,
  queuesOpen: false,

  refresh: async () => {
    const list = await api.listDownloads()
    set({
      downloads: Object.fromEntries(list.map((d) => [d.id, d])),
      loaded: true,
    })
  },
  refreshQueues: async () => set({ queues: await api.listQueues() }),

  init: async () => {
    const [list, queues, settings] = await Promise.all([
      api.listDownloads(),
      api.listQueues(),
      api.getSettings(),
    ])
    set({
      downloads: Object.fromEntries(list.map((d) => [d.id, d])),
      queues,
      settings,
      loaded: true,
    })
    const offs = await Promise.all([
      on<ProgressEvent>(EVENTS.progress, (p) => {
        set((s) => {
          const d = s.downloads[p.id]
          const downloads = d
            ? {
                ...s.downloads,
                [p.id]: {
                  ...d,
                  bytesDone: p.bytesDone,
                  size: p.bytesTotal ?? d.size,
                  status: p.status,
                },
              }
            : s.downloads
          return { progress: { ...s.progress, [p.id]: p }, downloads }
        })
      }),
      on<Download>(EVENTS.changed, (d) => {
        set((s) => {
          const progress = { ...s.progress }
          if (!["downloading", "probing", "merging"].includes(d.status))
            delete progress[d.id]
          return { downloads: { ...s.downloads, [d.id]: d }, progress }
        })
        // queue membership may have changed
        void get().refreshQueues()
      }),
      on<string>(EVENTS.removed, (id) => {
        set((s) => {
          const downloads = { ...s.downloads }
          delete downloads[id]
          return { downloads, selection: s.selection.filter((x) => x !== id) }
        })
        void get().refreshQueues()
      }),
      on<Settings>(EVENTS.settingsChanged, (settings) => set({ settings })),
    ])
    return () => offs.forEach((off) => off())
  },

  setFilter: (filter) => set({ filter, selection: [] }),
  setSelection: (selection) => set({ selection }),
  setSearch: (search) => set({ search }),
  openAdd: (s) => set({ addDialog: { open: true, ...s } }),
  closeAdd: () => set({ addDialog: { open: false } }),
  openDetails: (detailsId) => set({ detailsId }),
  setQueuesOpen: (queuesOpen) => set({ queuesOpen }),
  setSettings: (settings) => set({ settings }),
}))

const ACTIVE = new Set(["downloading", "probing", "merging"])

export function matchesFilter(
  d: Download,
  f: Filter,
  queues: Queue[]
): boolean {
  switch (f.kind) {
    case "all":
      return true
    case "downloading":
      return ACTIVE.has(d.status)
    case "completed":
      return d.status === "completed"
    case "unfinished":
      return d.status !== "completed"
    case "queued":
      return d.status === "queued"
    case "category":
      return d.category === f.category
    case "queue":
      return queues.find((q) => q.id === f.id)?.items.includes(d.id) ?? false
  }
}

export function isActive(d: Download) {
  return ACTIVE.has(d.status)
}
