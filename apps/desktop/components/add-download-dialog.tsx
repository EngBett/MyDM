"use client"

import { useEffect, useState } from "react"
import { useRouter } from "next/navigation"
import { FolderIcon, ShieldAlertIcon } from "lucide-react"
import { toast } from "sonner"

import { Alert, AlertDescription, AlertTitle } from "@mydm/ui/components/alert"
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
} from "@mydm/ui/components/field"
import { Input } from "@mydm/ui/components/input"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupInput,
} from "@mydm/ui/components/input-group"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@mydm/ui/components/select"
import { Slider } from "@mydm/ui/components/slider"
import { Spinner } from "@mydm/ui/components/spinner"
import {
  api,
  errorMessage,
  inTauri,
  type Category,
  type MediaKind,
  type ProbeResult,
  type ResolveResponse,
} from "@/lib/api"
import { formatBytes } from "@/lib/format"
import { t, type I18nKey } from "@/lib/i18n"
import { useDownloads } from "@/stores/downloads"
import { CATEGORIES } from "./category-icon"

function looksLikeUrl(s: string) {
  try {
    const u = new URL(s.trim())
    return u.protocol === "http:" || u.protocol === "https:"
  } catch {
    return false
  }
}

function mediaKindFor(url: string, probe: ProbeResult | null): MediaKind {
  const u = url.toLowerCase()
  if (u.includes(".m3u8") || probe?.mime?.includes("mpegurl")) return "hls"
  if (u.includes(".mpd") || probe?.mime?.includes("dash+xml")) return "dash"
  if (probe?.mime?.startsWith("text/html")) return "page"
  return "file"
}

export function AddDownloadDialog() {
  const { addDialog, closeAdd } = useDownloads()
  return (
    <Dialog open={addDialog.open} onOpenChange={(o) => !o && closeAdd()}>
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>New download</DialogTitle>
          <DialogDescription>
            Paste a link to a file, an HLS/DASH manifest or a video page.
          </DialogDescription>
        </DialogHeader>
        {addDialog.open && (
          <AddDownloadForm
            initialUrl={addDialog.url ?? ""}
            initialName={addDialog.fileName ?? ""}
          />
        )}
      </DialogContent>
    </Dialog>
  )
}

function AddDownloadForm({
  initialUrl,
  initialName,
}: {
  initialUrl: string
  initialName: string
}) {
  const { closeAdd, settings, queues } = useDownloads()
  const router = useRouter()
  const [url, setUrl] = useState(initialUrl)
  const [probeState, setProbe] = useState<ProbeResult | null>(null)
  const [probing, setProbing] = useState(false)
  const [probeErr, setProbeError] = useState<{
    url: string
    msg: string
  } | null>(null)
  const [fileName, setFileName] = useState(initialName)
  const [category, setCategory] = useState<Category>("other")
  const [saveDir, setSaveDir] = useState("")
  const [connections, setConnections] = useState(settings?.connections ?? 8)
  const [queueId, setQueueId] = useState("main")
  const [media, setMedia] = useState<ResolveResponse | null>(null)
  const [formatId, setFormatId] = useState("best")
  const [resolving, setResolving] = useState(false)
  const [submitting, setSubmitting] = useState(false)

  const probe = probeState && probeState.url === url.trim() ? probeState : null
  const probeError =
    probeErr && probeErr.url === url.trim() ? probeErr.msg : null
  const kind = mediaKindFor(url, probe)

  useEffect(() => {
    if (initialUrl) return
    navigator.clipboard
      ?.readText()
      .then((c) => looksLikeUrl(c) && setUrl((u) => u || c.trim()))
      .catch(() => {})
  }, [initialUrl])

  // Probe shortly after the URL changes.
  useEffect(() => {
    if (!looksLikeUrl(url)) return
    const target = url.trim()
    let cancelled = false
    const timer = setTimeout(async () => {
      setProbing(true)
      try {
        const p = await api.probeUrl(target)
        if (cancelled) return
        setProbe(p)
        setFileName((n) => n || p.fileName)
        setCategory(p.category)
      } catch (e) {
        if (!cancelled) setProbeError({ url: target, msg: errorMessage(e) })
      } finally {
        if (!cancelled) setProbing(false)
      }
    }, 350)
    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  }, [url])

  const dirFor = (c: Category) =>
    settings?.categoryDirs?.[c] || settings?.defaultDir || ""
  const effectiveDir = saveDir || dirFor(category)

  const browse = async () => {
    if (!inTauri()) return
    const { open } = await import("@tauri-apps/plugin-dialog")
    const dir = await open({ directory: true, defaultPath: effectiveDir })
    if (typeof dir === "string") setSaveDir(dir)
  }

  const resolve = async () => {
    setResolving(true)
    try {
      const r = await api.resolveMedia(url.trim())
      setMedia(r)
      if (r.title && (!fileName || fileName === probe?.fileName))
        setFileName(r.title)
    } catch (e) {
      toast.error(errorMessage(e), {
        action: {
          label: "Settings",
          onClick: () => {
            closeAdd()
            router.push("/settings?tab=media")
          },
        },
      })
    } finally {
      setResolving(false)
    }
  }

  const submit = async (start: boolean) => {
    setSubmitting(true)
    try {
      const isMedia = kind !== "file" || media !== null
      await api.addDownload({
        url: url.trim(),
        fileName: fileName || null,
        saveDir: saveDir || null,
        category: isMedia ? "video" : category,
        connections,
        start,
        queueId: start ? null : queueId,
        headers: {},
        kind: media ? (kind === "file" ? "page" : kind) : kind,
        pageUrl: null,
        formatId: media ? formatId : null,
        sizeHint: probe?.size ?? null,
      })
      toast.success(t("toast.added"), { description: fileName || url })
      closeAdd()
    } catch (e) {
      toast.error(errorMessage(e))
    } finally {
      setSubmitting(false)
    }
  }

  const valid = looksLikeUrl(url) && !(media?.drm ?? false)

  return (
    <>
      <FieldGroup>
        <Field data-invalid={!!probeError || undefined}>
          <FieldLabel htmlFor="dl-url">URL</FieldLabel>
          <InputGroup>
            <InputGroupInput
              id="dl-url"
              autoFocus
              placeholder="https://…"
              value={url}
              onChange={(e) => {
                setUrl(e.target.value)
                setFileName("")
                setMedia(null)
              }}
              aria-invalid={!!probeError || undefined}
            />
            {probing && (
              <InputGroupAddon align="inline-end">
                <Spinner />
              </InputGroupAddon>
            )}
          </InputGroup>
          {probeError ? (
            <FieldDescription>{probeError}</FieldDescription>
          ) : probe ? (
            <FieldDescription>
              {formatBytes(probe.size)} · {probe.mime ?? "unknown type"} ·{" "}
              {probe.resumable
                ? "resumable, multi-connection"
                : "single connection"}
            </FieldDescription>
          ) : null}
        </Field>

        {(kind !== "file" || media) && (
          <Field>
            <FieldLabel>Quality</FieldLabel>
            {media?.drm ? (
              <Alert variant="destructive">
                <ShieldAlertIcon />
                <AlertTitle>DRM-protected</AlertTitle>
                <AlertDescription>{t("drm")}</AlertDescription>
              </Alert>
            ) : media ? (
              <Select value={formatId} onValueChange={setFormatId}>
                <SelectTrigger className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    {media.formats.map((f) => (
                      <SelectItem key={f.id} value={f.id}>
                        {f.label}
                        {f.filesize ? ` · ${formatBytes(f.filesize)}` : ""}
                      </SelectItem>
                    ))}
                  </SelectGroup>
                </SelectContent>
              </Select>
            ) : (
              <Button
                variant="outline"
                onClick={resolve}
                disabled={resolving || !valid}
              >
                {resolving && <Spinner data-icon="inline-start" />}
                List available qualities (yt-dlp)
              </Button>
            )}
          </Field>
        )}

        <div className="grid grid-cols-2 gap-4">
          <Field>
            <FieldLabel htmlFor="dl-name">File name</FieldLabel>
            <Input
              id="dl-name"
              value={fileName}
              onChange={(e) => setFileName(e.target.value)}
              placeholder="Detected automatically"
            />
          </Field>
          <Field>
            <FieldLabel>Category</FieldLabel>
            <Select
              value={category}
              onValueChange={(v) => setCategory(v as Category)}
            >
              <SelectTrigger className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectGroup>
                  {CATEGORIES.map((c) => (
                    <SelectItem key={c} value={c}>
                      {t(`cat.${c}` as I18nKey)}
                    </SelectItem>
                  ))}
                </SelectGroup>
              </SelectContent>
            </Select>
          </Field>
        </div>

        <Field>
          <FieldLabel htmlFor="dl-dir">Save to</FieldLabel>
          <InputGroup>
            <InputGroupInput
              id="dl-dir"
              value={effectiveDir}
              onChange={(e) => setSaveDir(e.target.value)}
            />
            <InputGroupAddon align="inline-end">
              <InputGroupButton onClick={browse} disabled={!inTauri()}>
                <FolderIcon data-icon="inline-start" />
                Browse
              </InputGroupButton>
            </InputGroupAddon>
          </InputGroup>
        </Field>

        <div className="grid grid-cols-2 gap-4">
          <Field>
            <FieldLabel>Connections: {connections}</FieldLabel>
            <Slider
              min={1}
              max={32}
              step={1}
              value={[connections]}
              onValueChange={(v) => setConnections(v[0] ?? 8)}
            />
          </Field>
          <Field>
            <FieldLabel>Queue (for “Add to queue”)</FieldLabel>
            <Select value={queueId} onValueChange={setQueueId}>
              <SelectTrigger className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectGroup>
                  {queues.map((q) => (
                    <SelectItem key={q.id} value={q.id}>
                      {q.name}
                    </SelectItem>
                  ))}
                </SelectGroup>
              </SelectContent>
            </Select>
          </Field>
        </div>
      </FieldGroup>
      <DialogFooter>
        <Button
          variant="outline"
          onClick={() => submit(false)}
          disabled={!valid || submitting}
        >
          Add to queue
        </Button>
        <Button onClick={() => submit(true)} disabled={!valid || submitting}>
          {submitting && <Spinner data-icon="inline-start" />}
          Start now
        </Button>
      </DialogFooter>
    </>
  )
}
