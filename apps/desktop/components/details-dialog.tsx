"use client"

import { useEffect, useState } from "react"
import { Area, AreaChart, XAxis, YAxis } from "recharts"
import { AlertTriangleIcon, FolderOpenIcon, RotateCcwIcon } from "lucide-react"

import { Alert, AlertDescription, AlertTitle } from "@mydm/ui/components/alert"
import { Button } from "@mydm/ui/components/button"
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
} from "@mydm/ui/components/chart"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@mydm/ui/components/dialog"
import { ScrollArea } from "@mydm/ui/components/scroll-area"
import { Skeleton } from "@mydm/ui/components/skeleton"
import {
  Table,
  TableBody,
  TableCell,
  TableRow,
} from "@mydm/ui/components/table"
import {
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from "@mydm/ui/components/tabs"
import { actions } from "@/lib/actions"
import { api, type DownloadDetails } from "@/lib/api"
import { formatBytes, formatEta, formatSpeed, percent } from "@/lib/format"
import { useDownloads } from "@/stores/downloads"
import { StatusBadge } from "./downloads-table"

const chartConfig = {
  speed: { label: "Speed", color: "var(--chart-1)" },
} satisfies ChartConfig

/** One bar, one coloured block per segment showing how much of it is done. */
function SegmentBar({
  segments,
  total,
}: {
  segments: { start: number; end: number; done: number }[]
  total: number
}) {
  if (!total || segments.length === 0) return null
  return (
    <div
      className="relative h-4 w-full overflow-hidden rounded-sm bg-muted"
      role="img"
      aria-label="Segment progress"
    >
      {segments.map((s, i) => {
        const left = (s.start / total) * 100
        const width = (Math.min(s.done, s.end - s.start + 1) / total) * 100
        return (
          <div
            key={i}
            className="absolute inset-y-0 border-r border-background bg-primary"
            style={{ left: `${left}%`, width: `${width}%` }}
          />
        )
      })}
      {segments.map((s, i) => (
        <div
          key={`b${i}`}
          className="absolute inset-y-0 w-px bg-border"
          style={{ left: `${(s.start / total) * 100}%` }}
        />
      ))}
    </div>
  )
}

export function DetailsDialog() {
  const { detailsId, openDetails, downloads, progress } = useDownloads()
  const [loaded, setDetails] = useState<DownloadDetails | null>(null)
  const details = loaded && loaded.download.id === detailsId ? loaded : null
  const d = detailsId ? downloads[detailsId] : undefined
  const p = detailsId ? progress[detailsId] : undefined

  useEffect(() => {
    if (!detailsId) return
    let stop = false
    const load = () =>
      api
        .getDownloadDetails(detailsId)
        .then((x) => !stop && setDetails(x))
        .catch(() => {})
    void load()
    const i = setInterval(load, 1000)
    return () => {
      stop = true
      clearInterval(i)
    }
  }, [detailsId])

  const segments = p?.segments ?? details?.segments ?? []
  const total = d?.size ?? 0
  const history = (details?.speedHistory ?? []).map((speed, i) => ({
    i,
    speed,
  }))

  return (
    <Dialog open={!!detailsId} onOpenChange={(o) => !o && openDetails(null)}>
      <DialogContent className="sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle className="truncate pr-6">
            {d?.fileName ?? "Download"}
          </DialogTitle>
          <DialogDescription className="truncate">{d?.url}</DialogDescription>
        </DialogHeader>
        {!d ? (
          <Skeleton className="h-40 w-full" />
        ) : (
          <Tabs defaultValue="progress">
            <TabsList>
              <TabsTrigger value="progress">Progress</TabsTrigger>
              <TabsTrigger value="request">Request</TabsTrigger>
              <TabsTrigger value="log">Log</TabsTrigger>
            </TabsList>
            <TabsContent value="progress" className="flex flex-col gap-4">
              {d.error && (
                <Alert variant="destructive">
                  <AlertTriangleIcon />
                  <AlertTitle>
                    {d.status === "failed" ? "Download failed" : "Error"}
                  </AlertTitle>
                  <AlertDescription>{d.error}</AlertDescription>
                </Alert>
              )}
              <div className="grid grid-cols-4 gap-3 text-sm">
                <Stat
                  label="Status"
                  value={<StatusBadge status={d.status} />}
                />
                <Stat
                  label="Downloaded"
                  value={`${formatBytes(d.bytesDone)} / ${formatBytes(d.size)}`}
                />
                <Stat label="Speed" value={formatSpeed(p?.speedBps)} />
                <Stat label="Time left" value={formatEta(p?.etaSec)} />
                <Stat
                  label="Progress"
                  value={
                    d.size ? `${percent(d.bytesDone, d.size).toFixed(1)}%` : "—"
                  }
                />
                <Stat label="Connections" value={String(d.connections)} />
                <Stat label="Retries" value={String(d.retries)} />
                <Stat label="Resumable" value={d.resumable ? "Yes" : "No"} />
              </div>
              <div className="flex flex-col gap-1.5">
                <span className="text-xs text-muted-foreground">
                  Segments ({segments.length})
                </span>
                {segments.length ? (
                  <SegmentBar segments={segments} total={total} />
                ) : (
                  <span className="text-sm text-muted-foreground">
                    Single stream
                  </span>
                )}
              </div>
              {history.length > 1 && (
                <div className="flex flex-col gap-1.5">
                  <span className="text-xs text-muted-foreground">
                    Speed (last {history.length}s)
                  </span>
                  <ChartContainer config={chartConfig} className="h-28 w-full">
                    <AreaChart
                      data={history}
                      margin={{ left: 0, right: 0, top: 4, bottom: 0 }}
                    >
                      <XAxis dataKey="i" hide />
                      <YAxis hide />
                      <ChartTooltip
                        content={
                          <ChartTooltipContent
                            hideLabel
                            formatter={(v) => formatSpeed(Number(v))}
                          />
                        }
                      />
                      <Area
                        dataKey="speed"
                        type="monotone"
                        fill="var(--color-speed)"
                        fillOpacity={0.25}
                        stroke="var(--color-speed)"
                        isAnimationActive={false}
                      />
                    </AreaChart>
                  </ChartContainer>
                </div>
              )}
            </TabsContent>
            <TabsContent value="request">
              <Table>
                <TableBody>
                  <Row k="URL" v={d.url} />
                  {d.finalUrl && d.finalUrl !== d.url && (
                    <Row k="Final URL" v={d.finalUrl} />
                  )}
                  <Row k="Saved to" v={`${d.saveDir}`} />
                  <Row
                    k="Type"
                    v={`${d.kind}${d.mime ? ` · ${d.mime}` : ""}`}
                  />
                  {d.etag && <Row k="ETag" v={d.etag} />}
                  {d.lastModified && (
                    <Row k="Last-Modified" v={d.lastModified} />
                  )}
                  {d.sha256 && <Row k="SHA-256" v={d.sha256} />}
                  {(details?.headers ?? []).map(([k, v]) => (
                    <Row key={k} k={k} v={v} />
                  ))}
                  {d.hadHeaders && !details?.headers.length && (
                    <Row
                      k="Headers"
                      v="Captured from the browser but not kept after restart (kept in memory only)."
                    />
                  )}
                </TableBody>
              </Table>
            </TabsContent>
            <TabsContent value="log">
              <ScrollArea className="h-64 rounded-md border">
                <pre className="p-3 font-mono text-xs leading-relaxed whitespace-pre-wrap">
                  {(details?.log ?? []).join("\n") || "No log yet."}
                </pre>
              </ScrollArea>
            </TabsContent>
          </Tabs>
        )}
        <DialogFooter>
          {d?.error?.includes("changed on the server") && (
            <Button variant="outline" onClick={() => actions.restart([d.id])}>
              <RotateCcwIcon data-icon="inline-start" />
              Restart download
            </Button>
          )}
          {d && (
            <Button variant="outline" onClick={() => actions.openFolder(d.id)}>
              <FolderOpenIcon data-icon="inline-start" />
              Show in folder
            </Button>
          )}
          <Button onClick={() => openDetails(null)}>Close</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function Stat({ label, value }: { label: string; value: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-0.5">
      <span className="text-xs text-muted-foreground">{label}</span>
      <span className="truncate tabular-nums">{value}</span>
    </div>
  )
}

function Row({ k, v }: { k: string; v: string }) {
  return (
    <TableRow>
      <TableCell className="w-32 align-top text-muted-foreground">
        {k}
      </TableCell>
      <TableCell className="font-mono text-xs break-all whitespace-normal">
        {v}
      </TableCell>
    </TableRow>
  )
}
