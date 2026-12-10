"use client"

import { DownloadsTable } from "@/components/downloads-table"
import { StatusBar } from "@/components/status-bar"
import { TitleBar } from "@/components/title-bar"
import { Toolbar } from "@/components/toolbar"
import { t, type I18nKey } from "@/lib/i18n"
import { useDownloads, type Filter } from "@/stores/downloads"

function title(f: Filter, queueName?: string) {
  switch (f.kind) {
    case "category":
      return t(`cat.${f.category}` as I18nKey)
    case "queue":
      return queueName ?? "Queue"
    default:
      return t(`nav.${f.kind}` as I18nKey)
  }
}

export default function Home() {
  const filter = useDownloads((s) => s.filter)
  const queues = useDownloads((s) => s.queues)
  const queueName =
    filter.kind === "queue"
      ? queues.find((q) => q.id === filter.id)?.name
      : undefined
  return (
    <div className="flex h-full flex-col">
      <TitleBar title={title(filter, queueName)} />
      <Toolbar />
      <DownloadsTable />
      <StatusBar />
    </div>
  )
}
