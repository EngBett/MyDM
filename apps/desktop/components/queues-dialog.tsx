"use client"

import { useState } from "react"
import { GripVerticalIcon, PlusIcon, Trash2Icon } from "lucide-react"
import { toast } from "sonner"

import { Button } from "@mydm/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@mydm/ui/components/dialog"
import {
  Field,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldSet,
  FieldLegend,
} from "@mydm/ui/components/field"
import { Input } from "@mydm/ui/components/input"
import { ScrollArea } from "@mydm/ui/components/scroll-area"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@mydm/ui/components/select"
import { Separator } from "@mydm/ui/components/separator"
import { Switch } from "@mydm/ui/components/switch"
import { ToggleGroup, ToggleGroupItem } from "@mydm/ui/components/toggle-group"
import { cn } from "@mydm/ui/lib/utils"
import { api, errorMessage, type Queue } from "@/lib/api"
import { useDownloads } from "@/stores/downloads"
import { StatusBadge } from "./downloads-table"

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]

const blank = (): Queue => ({
  id: "",
  name: "New queue",
  maxConcurrent: 2,
  schedule: {
    enabled: false,
    startTime: null,
    stopTime: null,
    days: [],
    onComplete: "none",
  },
  running: false,
  position: 0,
  items: [],
})

export function QueuesDialog() {
  const {
    queuesOpen,
    setQueuesOpen,
    queues,
    refreshQueues,
    downloads,
    settings,
  } = useDownloads()
  const [selectedId, setSelectedId] = useState<string>("main")
  /** Unsaved edits per queue id ("" = a new queue). */
  const [edits, setEdits] = useState<Record<string, Queue>>({})
  const [dragIdx, setDragIdx] = useState<number | null>(null)
  const draft: Queue | null =
    edits[selectedId] ??
    queues.find((x) => x.id === selectedId) ??
    queues[0] ??
    null
  const setDraft = (q: Queue) => setEdits((e) => ({ ...e, [selectedId]: q }))
  const close = (o: boolean) => {
    setQueuesOpen(o)
    if (!o) setEdits({})
  }

  const save = async () => {
    if (!draft) return
    try {
      const saved = await api.saveQueue(draft)
      if (draft.items.length) await api.reorderQueue(saved.id, draft.items)
      await refreshQueues()
      setEdits((e) => {
        const n = { ...e }
        delete n[selectedId]
        return n
      })
      setSelectedId(saved.id)
      toast.success("Queue saved")
    } catch (e) {
      toast.error(errorMessage(e))
    }
  }

  const remove = async () => {
    if (!draft?.id) return
    try {
      await api.deleteQueue(draft.id)
      await refreshQueues()
      setSelectedId("main")
      toast.success("Queue deleted")
    } catch (e) {
      toast.error(errorMessage(e))
    }
  }

  const sched = draft?.schedule
  const setSched = (patch: Partial<Queue["schedule"]>) =>
    draft && setDraft({ ...draft, schedule: { ...draft.schedule, ...patch } })

  const onDrop = (to: number) => {
    if (!draft || dragIdx === null || dragIdx === to) return
    const items = [...draft.items]
    const [moved] = items.splice(dragIdx, 1)
    items.splice(to, 0, moved!)
    setDraft({ ...draft, items })
    setDragIdx(null)
  }

  return (
    <Dialog open={queuesOpen} onOpenChange={close}>
      <DialogContent className="sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle>Queues</DialogTitle>
          <DialogDescription>
            Limit how many downloads run at once and schedule when a queue
            starts or stops.
          </DialogDescription>
        </DialogHeader>
        <div className="flex min-h-96 gap-4">
          <div className="flex w-44 shrink-0 flex-col gap-1">
            {queues.map((q) => (
              <Button
                key={q.id}
                variant={q.id === selectedId ? "secondary" : "ghost"}
                className="justify-start"
                onClick={() => setSelectedId(q.id)}
              >
                <span className="truncate">{q.name}</span>
              </Button>
            ))}
            <Button
              variant={selectedId === "" ? "secondary" : "ghost"}
              className="justify-start"
              onClick={() => {
                setEdits((e) => ({ ...e, "": e[""] ?? blank() }))
                setSelectedId("")
              }}
            >
              <PlusIcon data-icon="inline-start" />
              New queue
            </Button>
          </div>
          <Separator orientation="vertical" />
          {draft && sched && (
            <div className="flex min-w-0 flex-1 flex-col gap-4">
              <FieldGroup>
                <div className="grid grid-cols-[1fr_8rem] gap-4">
                  <Field>
                    <FieldLabel htmlFor="q-name">Name</FieldLabel>
                    <Input
                      id="q-name"
                      value={draft.name}
                      onChange={(e) =>
                        setDraft({ ...draft, name: e.target.value })
                      }
                    />
                  </Field>
                  <Field>
                    <FieldLabel htmlFor="q-max">Max at once</FieldLabel>
                    <Input
                      id="q-max"
                      type="number"
                      min={1}
                      max={32}
                      value={draft.maxConcurrent}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          maxConcurrent: Number(e.target.value) || 1,
                        })
                      }
                    />
                  </Field>
                </div>
                <FieldSet>
                  <FieldLegend variant="label">Schedule</FieldLegend>
                  <Field orientation="horizontal">
                    <Switch
                      id="q-sched"
                      checked={sched.enabled}
                      onCheckedChange={(v) => setSched({ enabled: v })}
                    />
                    <FieldLabel htmlFor="q-sched">
                      Start and stop this queue automatically
                    </FieldLabel>
                  </Field>
                  <div className="grid grid-cols-3 gap-4">
                    <Field data-disabled={!sched.enabled || undefined}>
                      <FieldLabel htmlFor="q-start">Start at</FieldLabel>
                      <Input
                        id="q-start"
                        type="time"
                        disabled={!sched.enabled}
                        value={sched.startTime ?? ""}
                        onChange={(e) =>
                          setSched({ startTime: e.target.value || null })
                        }
                      />
                    </Field>
                    <Field data-disabled={!sched.enabled || undefined}>
                      <FieldLabel htmlFor="q-stop">Stop at</FieldLabel>
                      <Input
                        id="q-stop"
                        type="time"
                        disabled={!sched.enabled}
                        value={sched.stopTime ?? ""}
                        onChange={(e) =>
                          setSched({ stopTime: e.target.value || null })
                        }
                      />
                    </Field>
                    <Field>
                      <FieldLabel>When done</FieldLabel>
                      <Select
                        value={sched.onComplete}
                        onValueChange={(v) =>
                          setSched({
                            onComplete: v as Queue["schedule"]["onComplete"],
                          })
                        }
                      >
                        <SelectTrigger className="w-full">
                          <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                          <SelectGroup>
                            <SelectItem value="none">Do nothing</SelectItem>
                            <SelectItem
                              value="sleep"
                              disabled={!settings?.allowPowerActions}
                            >
                              Sleep
                            </SelectItem>
                            <SelectItem
                              value="shutdown"
                              disabled={!settings?.allowPowerActions}
                            >
                              Shut down
                            </SelectItem>
                          </SelectGroup>
                        </SelectContent>
                      </Select>
                    </Field>
                  </div>
                  <ToggleGroup
                    type="multiple"
                    variant="outline"
                    size="sm"
                    disabled={!sched.enabled}
                    value={sched.days.map(String)}
                    onValueChange={(v) =>
                      setSched({ days: v.map(Number).sort() })
                    }
                    aria-label="Days"
                  >
                    {DAYS.map((d, i) => (
                      <ToggleGroupItem key={d} value={String(i)}>
                        {d}
                      </ToggleGroupItem>
                    ))}
                  </ToggleGroup>
                  <FieldDescription>
                    No days selected = every day. Sleep/shut down need “Allow
                    power actions” in Settings and show a 60 s countdown first.
                  </FieldDescription>
                </FieldSet>
              </FieldGroup>
              <div className="flex min-h-0 flex-1 flex-col gap-1.5">
                <span className="text-sm font-medium">
                  Order (drag to reorder)
                </span>
                <ScrollArea className="h-40 rounded-md border">
                  {draft.items.length === 0 ? (
                    <p className="p-3 text-sm text-muted-foreground">
                      No downloads in this queue. Use “Add to queue” or
                      right-click → Move to queue.
                    </p>
                  ) : (
                    <ol className="flex flex-col p-1">
                      {draft.items.map((id, i) => {
                        const d = downloads[id]
                        return (
                          <li
                            key={id}
                            draggable
                            onDragStart={() => setDragIdx(i)}
                            onDragOver={(e) => e.preventDefault()}
                            onDrop={() => onDrop(i)}
                            className={cn(
                              "flex cursor-grab items-center gap-2 rounded-sm px-2 py-1.5 text-sm hover:bg-muted",
                              dragIdx === i && "opacity-50"
                            )}
                          >
                            <GripVerticalIcon className="size-4 text-muted-foreground" />
                            <span className="w-5 text-muted-foreground tabular-nums">
                              {i + 1}
                            </span>
                            <span className="flex-1 truncate">
                              {d?.fileName ?? id}
                            </span>
                            {d && <StatusBadge status={d.status} />}
                          </li>
                        )
                      })}
                    </ol>
                  )}
                </ScrollArea>
              </div>
            </div>
          )}
        </div>
        <DialogFooter>
          {draft?.id && draft.id !== "main" && (
            <Button variant="destructive" onClick={remove} className="mr-auto">
              <Trash2Icon data-icon="inline-start" />
              Delete queue
            </Button>
          )}
          <Button variant="outline" onClick={() => close(false)}>
            Close
          </Button>
          <Button onClick={save} disabled={!draft}>
            Save
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
