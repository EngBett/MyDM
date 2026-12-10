"use client"

import { useEffect, useState } from "react"
import { DownloadIcon } from "lucide-react"
import { toast } from "sonner"

import { Button } from "@mydm/ui/components/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@mydm/ui/components/card"
import {
  Field,
  FieldDescription,
  FieldGroup,
  FieldLabel,
} from "@mydm/ui/components/field"
import { Input } from "@mydm/ui/components/input"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@mydm/ui/components/select"
import { Spinner } from "@mydm/ui/components/spinner"
import { Textarea } from "@mydm/ui/components/textarea"
import { api, errorMessage, type ToolInfo } from "@/lib/api"
import type { TabProps } from "./types"

export function MediaTab({ s, set }: TabProps) {
  const [info, setInfo] = useState<ToolInfo | null>(null)
  const [updating, setUpdating] = useState(false)

  useEffect(() => {
    api
      .mediaToolsInfo()
      .then(setInfo)
      .catch(() => {})
  }, [s.ytdlpPath, s.ffmpegPath])

  const update = async () => {
    setUpdating(true)
    try {
      const i = await api.updateYtdlp()
      setInfo(i)
      toast.success(`yt-dlp updated to ${i.ytdlpVersion ?? "latest"}`)
    } catch (e) {
      toast.error(errorMessage(e))
    } finally {
      setUpdating(false)
    }
  }

  return (
    <div className="flex flex-col gap-4">
      <Card>
        <CardHeader>
          <CardTitle>yt-dlp & ffmpeg</CardTitle>
          <CardDescription>
            Used for HLS/DASH streams and video sites. Sites change often —
            update yt-dlp when extraction fails.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor="ytdlp">yt-dlp path</FieldLabel>
              <Input
                id="ytdlp"
                placeholder={info?.ytdlpPath ?? "Bundled / auto-detected"}
                value={s.ytdlpPath ?? ""}
                onChange={(e) => set({ ytdlpPath: e.target.value || null })}
              />
              <FieldDescription>
                {info?.ytdlpVersion
                  ? `Using ${info.ytdlpPath} (version ${info.ytdlpVersion})`
                  : "yt-dlp not found."}
              </FieldDescription>
            </Field>
            <Field>
              <FieldLabel htmlFor="ffmpeg">ffmpeg path</FieldLabel>
              <Input
                id="ffmpeg"
                placeholder={info?.ffmpegPath ?? "Bundled / auto-detected"}
                value={s.ffmpegPath ?? ""}
                onChange={(e) => set({ ffmpegPath: e.target.value || null })}
              />
              <FieldDescription>
                {info?.ffmpegVersion
                  ? `Using ${info.ffmpegPath} (version ${info.ffmpegVersion})`
                  : "ffmpeg not found — merging streams won't work."}
              </FieldDescription>
            </Field>
          </FieldGroup>
        </CardContent>
        <CardFooter>
          <Button variant="outline" onClick={update} disabled={updating}>
            {updating ? (
              <Spinner data-icon="inline-start" />
            ) : (
              <DownloadIcon data-icon="inline-start" />
            )}
            Update yt-dlp
          </Button>
        </CardFooter>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>Defaults</CardTitle>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <div className="grid grid-cols-2 gap-4">
              <Field>
                <FieldLabel>Preferred quality</FieldLabel>
                <Select
                  value={s.preferredQuality}
                  onValueChange={(v) => set({ preferredQuality: v })}
                >
                  <SelectTrigger className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      <SelectItem value="best">Best available</SelectItem>
                      <SelectItem value="1080">1080p</SelectItem>
                      <SelectItem value="720">720p</SelectItem>
                      <SelectItem value="480">480p</SelectItem>
                      <SelectItem value="audio">Audio only</SelectItem>
                    </SelectGroup>
                  </SelectContent>
                </Select>
              </Field>
              <Field>
                <FieldLabel>Container</FieldLabel>
                <Select
                  value={s.preferredContainer}
                  onValueChange={(v) => set({ preferredContainer: v })}
                >
                  <SelectTrigger className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      <SelectItem value="mp4">
                        MP4 (falls back to MKV)
                      </SelectItem>
                      <SelectItem value="mkv">MKV</SelectItem>
                    </SelectGroup>
                  </SelectContent>
                </Select>
              </Field>
            </div>
            <Field>
              <FieldLabel htmlFor="cookie-sites">
                Use browser cookies for these sites
              </FieldLabel>
              <Textarea
                id="cookie-sites"
                rows={2}
                placeholder="example.com"
                value={s.cookieSites.join(" ")}
                onChange={(e) =>
                  set({
                    cookieSites: e.target.value.split(/[\s,]+/).filter(Boolean),
                  })
                }
              />
              <FieldDescription>
                For video sites, browser cookies are only passed to yt-dlp for
                hosts listed here (e.g. for videos you can only see when signed
                in).
              </FieldDescription>
            </Field>
          </FieldGroup>
        </CardContent>
      </Card>
    </div>
  )
}
