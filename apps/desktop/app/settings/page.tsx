"use client"

import { useState, useSyncExternalStore } from "react"
import { toast } from "sonner"

import { Button } from "@mydm/ui/components/button"
import { Skeleton } from "@mydm/ui/components/skeleton"
import {
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from "@mydm/ui/components/tabs"
import { BrowserTab } from "@/components/settings/browser-tab"
import { ConnectionsTab } from "@/components/settings/connections-tab"
import { GeneralTab } from "@/components/settings/general-tab"
import { MediaTab } from "@/components/settings/media-tab"
import { NotificationsTab } from "@/components/settings/notifications-tab"
import { TitleBar } from "@/components/title-bar"
import { api, errorMessage, type Settings } from "@/lib/api"
import { t } from "@/lib/i18n"
import { useDownloads } from "@/stores/downloads"

const TABS = [
  "general",
  "connections",
  "browser",
  "media",
  "notifications",
] as const

export default function SettingsPage() {
  const saved = useDownloads((s) => s.settings)
  const setSettings = useDownloads((s) => s.setSettings)
  const [edits, setDraft] = useState<Settings | null>(null)
  const draft = edits ?? saved
  const urlTab = useSyncExternalStore(
    () => () => {},
    () => new URLSearchParams(window.location.search).get("tab"),
    () => null
  )
  const [chosenTab, setTab] = useState<string | null>(null)
  const tab =
    chosenTab ??
    (urlTab && (TABS as readonly string[]).includes(urlTab)
      ? urlTab
      : "general")
  const [saving, setSaving] = useState(false)

  const dirty =
    draft && saved && JSON.stringify(draft) !== JSON.stringify(saved)

  const save = async () => {
    if (!draft) return
    setSaving(true)
    try {
      const s = await api.saveSettings(draft)
      setSettings(s)
      setDraft(null)
      toast.success(t("toast.saved"))
    } catch (e) {
      toast.error(errorMessage(e))
    } finally {
      setSaving(false)
    }
  }

  const set = (patch: Partial<Settings>) =>
    setDraft((d) => {
      const base = d ?? saved
      return base ? { ...base, ...patch } : base
    })

  return (
    <div className="flex h-full flex-col">
      <TitleBar title={t("tb.settings")} />
      <div className="min-h-0 flex-1 overflow-auto">
        <div className="mx-auto flex max-w-3xl flex-col gap-6 p-6">
          {!draft ? (
            <Skeleton className="h-96 w-full" />
          ) : (
            <Tabs value={tab} onValueChange={setTab}>
              <TabsList>
                <TabsTrigger value="general">General</TabsTrigger>
                <TabsTrigger value="connections">Connections</TabsTrigger>
                <TabsTrigger value="browser">Browser integration</TabsTrigger>
                <TabsTrigger value="media">Media</TabsTrigger>
                <TabsTrigger value="notifications">Notifications</TabsTrigger>
              </TabsList>
              <TabsContent value="general">
                <GeneralTab s={draft} set={set} />
              </TabsContent>
              <TabsContent value="connections">
                <ConnectionsTab s={draft} set={set} />
              </TabsContent>
              <TabsContent value="browser">
                <BrowserTab s={draft} set={set} />
              </TabsContent>
              <TabsContent value="media">
                <MediaTab s={draft} set={set} />
              </TabsContent>
              <TabsContent value="notifications">
                <NotificationsTab s={draft} set={set} />
              </TabsContent>
            </Tabs>
          )}
        </div>
      </div>
      <div className="flex shrink-0 items-center justify-end gap-2 border-t px-6 py-3">
        {dirty && (
          <span className="mr-auto text-sm text-muted-foreground">
            Unsaved changes
          </span>
        )}
        <Button
          variant="outline"
          disabled={!dirty}
          onClick={() => setDraft(null)}
        >
          Discard
        </Button>
        <Button disabled={!dirty || saving} onClick={save}>
          Save
        </Button>
      </div>
    </div>
  )
}
