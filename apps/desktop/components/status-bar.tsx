"use client"

import { useEffect, useState } from "react"
import {
  ArrowDownToLineIcon,
  GaugeIcon,
  PlugIcon,
  PlugZapIcon,
} from "lucide-react"

import { Badge } from "@mydm/ui/components/badge"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@mydm/ui/components/tooltip"
import { api, type BridgeStatus } from "@/lib/api"
import { formatSpeed } from "@/lib/format"
import { t } from "@/lib/i18n"
import { isActive, useDownloads } from "@/stores/downloads"

export function StatusBar() {
  const { downloads, progress, settings } = useDownloads()
  const [bridge, setBridge] = useState<BridgeStatus | null>(null)
  const active = Object.values(downloads).filter(isActive).length
  const speed = Object.values(progress).reduce(
    (a, p) => a + (p.speedBps || 0),
    0
  )

  useEffect(() => {
    const load = () =>
      api
        .bridgeStatus()
        .then(setBridge)
        .catch(() => {})
    void load()
    const i = setInterval(load, 5000)
    return () => clearInterval(i)
  }, [])

  return (
    <footer className="flex h-8 shrink-0 items-center gap-4 border-t px-3 text-xs text-muted-foreground">
      <span className="flex items-center gap-1.5 tabular-nums">
        <ArrowDownToLineIcon className="size-3.5" />
        {formatSpeed(speed)}
      </span>
      <span className="tabular-nums">
        {active} {t("statusbar.active")}
      </span>
      {settings?.speedLimitEnabled && (
        <Badge variant="outline">
          <GaugeIcon data-icon="inline-start" />
          {t("statusbar.limit")} {formatSpeed(settings.speedLimitBps)}
        </Badge>
      )}
      <div className="flex-1" />
      <Tooltip>
        <TooltipTrigger asChild>
          <span className="flex items-center gap-1.5">
            {bridge?.running ? (
              <PlugZapIcon className="size-3.5" />
            ) : (
              <PlugIcon className="size-3.5" />
            )}
            {bridge?.running
              ? `Browser bridge :${bridge.port}`
              : "Browser bridge off"}
          </span>
        </TooltipTrigger>
        <TooltipContent>
          {bridge?.error ??
            `${bridge?.pairedCount ?? 0} paired browser(s). Pair in Settings → Browser integration.`}
        </TooltipContent>
      </Tooltip>
    </footer>
  )
}
