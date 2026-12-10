"use client"

import Link from "next/link"
import { useState } from "react"
import {
  ListEndIcon,
  PauseIcon,
  PlayIcon,
  PlusIcon,
  SearchIcon,
  SettingsIcon,
  SquareIcon,
  Trash2Icon,
  ListXIcon,
  type LucideIcon,
} from "lucide-react"

import { Button } from "@mydm/ui/components/button"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@mydm/ui/components/input-group"
import { Kbd } from "@mydm/ui/components/kbd"
import { Separator } from "@mydm/ui/components/separator"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@mydm/ui/components/tooltip"
import { actions } from "@/lib/actions"
import { t } from "@/lib/i18n"
import { useDownloads } from "@/stores/downloads"
import { RemoveDialog } from "./remove-dialog"

function Tool({
  icon: Icon,
  label,
  onClick,
  disabled,
  shortcut,
  primary,
  id,
}: {
  icon: LucideIcon
  label: string
  onClick?: () => void
  disabled?: boolean
  shortcut?: string
  primary?: boolean
  id?: string
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          variant={primary ? "default" : "ghost"}
          size="sm"
          onClick={onClick}
          disabled={disabled}
          data-shortcut={id}
        >
          <Icon data-icon="inline-start" />
          <span className="max-lg:sr-only">{label}</span>
        </Button>
      </TooltipTrigger>
      <TooltipContent>
        {label} {shortcut && <Kbd>{shortcut}</Kbd>}
      </TooltipContent>
    </Tooltip>
  )
}

export function Toolbar() {
  const { selection, downloads, filter, queues, openAdd, search, setSearch } =
    useDownloads()
  const [removeOpen, setRemoveOpen] = useState(false)
  const selected = selection.map((id) => downloads[id]).filter(Boolean)
  const canResume = selected.some((d) =>
    ["paused", "failed", "queued"].includes(d!.status)
  )
  const canPause = selected.some((d) =>
    ["downloading", "probing", "merging", "queued"].includes(d!.status)
  )
  const canStop = selected.some((d) => d!.status !== "completed")
  const queueId = filter.kind === "queue" ? filter.id : "main"
  const queue = queues.find((q) => q.id === queueId)

  return (
    <div className="flex shrink-0 items-center gap-1 border-b px-2 py-1.5">
      <Tool
        icon={PlusIcon}
        label={t("tb.add")}
        shortcut="Ctrl N"
        primary
        onClick={() => openAdd()}
      />
      <Separator
        orientation="vertical"
        className="mx-1 data-[orientation=vertical]:h-5"
      />
      <Tool
        icon={PlayIcon}
        label={t("tb.resume")}
        disabled={!canResume}
        onClick={() => actions.resume(selection)}
      />
      <Tool
        icon={PauseIcon}
        label={t("tb.pause")}
        shortcut="Space"
        disabled={!canPause}
        onClick={() => actions.pause(selection)}
      />
      <Tool
        icon={SquareIcon}
        label={t("tb.stop")}
        disabled={!canStop}
        onClick={() => actions.stop(selection)}
      />
      <Tool
        icon={Trash2Icon}
        id="delete"
        label={t("tb.delete")}
        shortcut="Del"
        disabled={!selection.length}
        onClick={() => setRemoveOpen(true)}
      />
      <Separator
        orientation="vertical"
        className="mx-1 data-[orientation=vertical]:h-5"
      />
      <Tool
        icon={ListEndIcon}
        label={t("tb.startQueue")}
        disabled={!queue || queue.running}
        onClick={() => queue && actions.startQueue(queue.id)}
      />
      <Tool
        icon={ListXIcon}
        label={t("tb.stopQueue")}
        disabled={!queue || !queue.running}
        onClick={() => queue && actions.stopQueue(queue.id)}
      />
      <div className="flex-1" />
      <InputGroup className="max-w-56">
        <InputGroupAddon>
          <SearchIcon />
        </InputGroupAddon>
        <InputGroupInput
          placeholder="Filter…"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          aria-label="Filter downloads"
        />
      </InputGroup>
      <Tooltip>
        <TooltipTrigger asChild>
          <Button variant="ghost" size="icon-sm" asChild>
            <Link href="/settings" aria-label={t("tb.settings")}>
              <SettingsIcon />
            </Link>
          </Button>
        </TooltipTrigger>
        <TooltipContent>{t("tb.settings")}</TooltipContent>
      </Tooltip>
      <RemoveDialog
        open={removeOpen}
        onOpenChange={setRemoveOpen}
        ids={selection}
      />
    </div>
  )
}
