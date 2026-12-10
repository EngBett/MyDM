"use client"

import { useMemo, useRef, useState } from "react"
import {
  flexRender,
  getCoreRowModel,
  getSortedRowModel,
  useReactTable,
  type ColumnDef,
  type SortingState,
} from "@tanstack/react-table"
import {
  ArrowDownIcon,
  ArrowUpIcon,
  CopyIcon,
  FolderOpenIcon,
  InfoIcon,
  ExternalLinkIcon,
  InboxIcon,
  ListOrderedIcon,
  PauseIcon,
  PlayIcon,
  RotateCcwIcon,
  SquareIcon,
  Trash2Icon,
} from "lucide-react"

import { Badge } from "@mydm/ui/components/badge"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuGroup,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuShortcut,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
} from "@mydm/ui/components/context-menu"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
  EmptyContent,
} from "@mydm/ui/components/empty"
import { Button } from "@mydm/ui/components/button"
import { Progress } from "@mydm/ui/components/progress"
import { Skeleton } from "@mydm/ui/components/skeleton"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@mydm/ui/components/table"
import { cn } from "@mydm/ui/lib/utils"
import { actions } from "@/lib/actions"
import type { Download, Status } from "@/lib/api"
import {
  formatBytes,
  formatDate,
  formatEta,
  formatSpeed,
  percent,
} from "@/lib/format"
import { t, type I18nKey } from "@/lib/i18n"
import { matchesFilter, useDownloads } from "@/stores/downloads"
import { CATEGORY_ICONS } from "./category-icon"
import { RemoveDialog } from "./remove-dialog"

const STATUS_VARIANT: Record<
  Status,
  "default" | "secondary" | "outline" | "destructive"
> = {
  queued: "outline",
  probing: "secondary",
  downloading: "default",
  merging: "secondary",
  paused: "outline",
  completed: "secondary",
  failed: "destructive",
}

export function StatusBadge({ status }: { status: Status }) {
  return (
    <Badge variant={STATUS_VARIANT[status]}>
      {t(`status.${status}` as I18nKey)}
    </Badge>
  )
}

export function DownloadsTable() {
  const {
    downloads,
    progress,
    queues,
    filter,
    selection,
    setSelection,
    search,
    loaded,
    openDetails,
    openAdd,
  } = useDownloads()
  const [sorting, setSorting] = useState<SortingState>([
    { id: "added", desc: true },
  ])
  const [removeIds, setRemoveIds] = useState<string[] | null>(null)
  const anchor = useRef<string | null>(null)

  const data = useMemo(() => {
    const q = search.trim().toLowerCase()
    return Object.values(downloads).filter(
      (d) =>
        matchesFilter(d, filter, queues) &&
        (!q ||
          d.fileName.toLowerCase().includes(q) ||
          d.url.toLowerCase().includes(q))
    )
  }, [downloads, filter, queues, search])

  const columns = useMemo<ColumnDef<Download>[]>(
    () => [
      {
        id: "name",
        accessorKey: "fileName",
        header: t("col.name"),
        size: 320,
        cell: ({ row }) => {
          const Icon = CATEGORY_ICONS[row.original.category]
          return (
            <div className="flex min-w-0 items-center gap-2">
              <Icon className="size-4 shrink-0 text-muted-foreground" />
              <span className="truncate" title={row.original.fileName}>
                {row.original.fileName}
              </span>
            </div>
          )
        },
      },
      {
        id: "size",
        accessorFn: (d) => d.size ?? -1,
        header: t("col.size"),
        size: 90,
        cell: ({ row }) => (
          <span className="tabular-nums">{formatBytes(row.original.size)}</span>
        ),
      },
      {
        id: "progress",
        accessorFn: (d) => percent(d.bytesDone, d.size),
        header: t("col.progress"),
        size: 150,
        cell: ({ row }) => {
          const d = row.original
          const pct =
            d.status === "completed" ? 100 : percent(d.bytesDone, d.size)
          return (
            <div className="flex items-center gap-2">
              <Progress
                value={pct}
                className="w-20"
                aria-label={`${pct.toFixed(0)}%`}
              />
              <span className="w-10 text-right text-xs text-muted-foreground tabular-nums">
                {d.size ? `${pct.toFixed(0)}%` : formatBytes(d.bytesDone)}
              </span>
            </div>
          )
        },
      },
      {
        id: "speed",
        accessorFn: (d) => progress[d.id]?.speedBps ?? 0,
        header: t("col.speed"),
        size: 90,
        cell: ({ row }) => (
          <span className="tabular-nums">
            {formatSpeed(progress[row.original.id]?.speedBps)}
          </span>
        ),
      },
      {
        id: "eta",
        accessorFn: (d) => progress[d.id]?.etaSec ?? Number.MAX_SAFE_INTEGER,
        header: t("col.eta"),
        size: 80,
        cell: ({ row }) => (
          <span className="tabular-nums">
            {formatEta(progress[row.original.id]?.etaSec)}
          </span>
        ),
      },
      {
        id: "status",
        accessorKey: "status",
        header: t("col.status"),
        size: 110,
        cell: ({ row }) => (
          <span title={row.original.error ?? undefined}>
            <StatusBadge status={row.original.status} />
          </span>
        ),
      },
      {
        id: "added",
        accessorKey: "createdAt",
        header: t("col.added"),
        size: 110,
        cell: ({ row }) => (
          <span className="text-muted-foreground tabular-nums">
            {formatDate(row.original.createdAt)}
          </span>
        ),
      },
    ],
    [progress]
  )

  const table = useReactTable({
    data,
    columns,
    state: { sorting },
    onSortingChange: setSorting,
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getRowId: (d) => d.id,
  })
  const rows = table.getRowModel().rows

  const onRowClick = (e: React.MouseEvent, id: string) => {
    if (e.shiftKey && anchor.current) {
      const ids = rows.map((r) => r.id)
      const [a, b] = [ids.indexOf(anchor.current), ids.indexOf(id)].sort(
        (x, y) => x - y
      )
      setSelection(ids.slice(a, b + 1))
      return
    }
    anchor.current = id
    if (e.metaKey || e.ctrlKey) {
      setSelection(
        selection.includes(id)
          ? selection.filter((x) => x !== id)
          : [...selection, id]
      )
    } else {
      setSelection([id])
    }
  }

  const onContext = (id: string) => {
    if (!selection.includes(id)) {
      anchor.current = id
      setSelection([id])
    }
  }

  if (!loaded) {
    return (
      <div className="flex flex-col gap-2 p-4">
        {Array.from({ length: 6 }, (_, i) => (
          <Skeleton key={i} className="h-8 w-full" />
        ))}
      </div>
    )
  }

  if (data.length === 0) {
    const none = Object.keys(downloads).length === 0
    return (
      <Empty className="flex-1">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <InboxIcon />
          </EmptyMedia>
          <EmptyTitle>
            {none ? t("empty.title") : t("empty.filtered")}
          </EmptyTitle>
          <EmptyDescription>
            {none ? t("empty.body") : t("empty.filteredBody")}
          </EmptyDescription>
        </EmptyHeader>
        {none && (
          <EmptyContent>
            <Button onClick={() => openAdd()}>{t("tb.add")}</Button>
          </EmptyContent>
        )}
      </Empty>
    )
  }

  const sel = selection
    .map((id) => downloads[id])
    .filter((d): d is Download => !!d)
  const single = sel.length === 1 ? sel[0] : undefined

  return (
    <div className="min-h-0 flex-1 overflow-auto">
      <Table className="table-fixed">
        <TableHeader className="sticky top-0 z-10 bg-background">
          {table.getHeaderGroups().map((hg) => (
            <TableRow key={hg.id}>
              {hg.headers.map((h) => (
                <TableHead
                  key={h.id}
                  style={{ width: h.getSize() }}
                  aria-sort={
                    h.column.getIsSorted() === "asc"
                      ? "ascending"
                      : h.column.getIsSorted() === "desc"
                        ? "descending"
                        : "none"
                  }
                >
                  <button
                    type="button"
                    className="inline-flex items-center gap-1 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
                    onClick={h.column.getToggleSortingHandler()}
                  >
                    {flexRender(h.column.columnDef.header, h.getContext())}
                    {h.column.getIsSorted() === "asc" && (
                      <ArrowUpIcon className="size-3" />
                    )}
                    {h.column.getIsSorted() === "desc" && (
                      <ArrowDownIcon className="size-3" />
                    )}
                  </button>
                </TableHead>
              ))}
            </TableRow>
          ))}
        </TableHeader>
        <TableBody>
          {rows.map((row) => (
            <ContextMenu key={row.id}>
              <ContextMenuTrigger asChild>
                <TableRow
                  data-state={
                    selection.includes(row.id) ? "selected" : undefined
                  }
                  className={cn("cursor-default select-none")}
                  tabIndex={0}
                  onClick={(e) => onRowClick(e, row.id)}
                  onDoubleClick={() =>
                    row.original.status === "completed"
                      ? actions.openFile(row.id)
                      : openDetails(row.id)
                  }
                  onContextMenu={() => onContext(row.id)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") openDetails(row.id)
                  }}
                >
                  {row.getVisibleCells().map((cell) => (
                    <TableCell key={cell.id} className="truncate">
                      {flexRender(
                        cell.column.columnDef.cell,
                        cell.getContext()
                      )}
                    </TableCell>
                  ))}
                </TableRow>
              </ContextMenuTrigger>
              <ContextMenuContent className="w-56">
                <ContextMenuGroup>
                  {single?.status === "completed" && (
                    <ContextMenuItem
                      onSelect={() => actions.openFile(single.id)}
                    >
                      <ExternalLinkIcon />
                      Open file
                    </ContextMenuItem>
                  )}
                  {single && (
                    <ContextMenuItem
                      onSelect={() => actions.openFolder(single.id)}
                    >
                      <FolderOpenIcon />
                      Show in folder
                    </ContextMenuItem>
                  )}
                  {single && (
                    <ContextMenuItem onSelect={() => openDetails(single.id)}>
                      <InfoIcon />
                      Details
                      <ContextMenuShortcut>↵</ContextMenuShortcut>
                    </ContextMenuItem>
                  )}
                </ContextMenuGroup>
                <ContextMenuSeparator />
                <ContextMenuGroup>
                  <ContextMenuItem onSelect={() => actions.resume(selection)}>
                    <PlayIcon />
                    {t("tb.resume")}
                  </ContextMenuItem>
                  <ContextMenuItem onSelect={() => actions.pause(selection)}>
                    <PauseIcon />
                    {t("tb.pause")}
                    <ContextMenuShortcut>Space</ContextMenuShortcut>
                  </ContextMenuItem>
                  <ContextMenuItem onSelect={() => actions.stop(selection)}>
                    <SquareIcon />
                    {t("tb.stop")}
                  </ContextMenuItem>
                  <ContextMenuItem onSelect={() => actions.restart(selection)}>
                    <RotateCcwIcon />
                    Restart
                  </ContextMenuItem>
                </ContextMenuGroup>
                <ContextMenuSeparator />
                <ContextMenuGroup>
                  <ContextMenuSub>
                    <ContextMenuSubTrigger>
                      <ListOrderedIcon />
                      Move to queue
                    </ContextMenuSubTrigger>
                    <ContextMenuSubContent>
                      <ContextMenuGroup>
                        {queues.map((q) => (
                          <ContextMenuItem
                            key={q.id}
                            onSelect={() =>
                              actions.moveToQueue(selection, q.id)
                            }
                          >
                            {q.name}
                          </ContextMenuItem>
                        ))}
                        <ContextMenuItem
                          onSelect={() => actions.moveToQueue(selection, null)}
                        >
                          No queue
                        </ContextMenuItem>
                      </ContextMenuGroup>
                    </ContextMenuSubContent>
                  </ContextMenuSub>
                  {single && (
                    <ContextMenuItem
                      onSelect={() => actions.copyUrl(single.url)}
                    >
                      <CopyIcon />
                      Copy link
                    </ContextMenuItem>
                  )}
                </ContextMenuGroup>
                <ContextMenuSeparator />
                <ContextMenuGroup>
                  <ContextMenuItem
                    variant="destructive"
                    onSelect={() => setRemoveIds(selection)}
                  >
                    <Trash2Icon />
                    {t("tb.delete")}
                    <ContextMenuShortcut>Del</ContextMenuShortcut>
                  </ContextMenuItem>
                </ContextMenuGroup>
              </ContextMenuContent>
            </ContextMenu>
          ))}
        </TableBody>
      </Table>
      <RemoveDialog
        open={removeIds !== null}
        onOpenChange={(o) => !o && setRemoveIds(null)}
        ids={removeIds ?? []}
      />
    </div>
  )
}
