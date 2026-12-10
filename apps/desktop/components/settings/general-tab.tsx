"use client"

import { FolderIcon } from "lucide-react"

import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@mydm/ui/components/card"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
} from "@mydm/ui/components/field"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupInput,
} from "@mydm/ui/components/input-group"
import { Switch } from "@mydm/ui/components/switch"
import { ToggleGroup, ToggleGroupItem } from "@mydm/ui/components/toggle-group"
import { CATEGORIES } from "@/components/category-icon"
import { inTauri } from "@/lib/api"
import { t, type I18nKey } from "@/lib/i18n"
import type { TabProps } from "./types"

async function pickDir(current: string): Promise<string | null> {
  if (!inTauri()) return null
  const { open } = await import("@tauri-apps/plugin-dialog")
  const d = await open({ directory: true, defaultPath: current || undefined })
  return typeof d === "string" ? d : null
}

function DirInput({
  id,
  value,
  placeholder,
  onChange,
}: {
  id: string
  value: string
  placeholder?: string
  onChange: (v: string) => void
}) {
  return (
    <InputGroup>
      <InputGroupInput
        id={id}
        value={value}
        placeholder={placeholder}
        onChange={(e) => onChange(e.target.value)}
      />
      <InputGroupAddon align="inline-end">
        <InputGroupButton
          disabled={!inTauri()}
          onClick={async () => {
            const d = await pickDir(value || placeholder || "")
            if (d) onChange(d)
          }}
        >
          <FolderIcon data-icon="inline-start" />
          Browse
        </InputGroupButton>
      </InputGroupAddon>
    </InputGroup>
  )
}

export function GeneralTab({ s, set }: TabProps) {
  return (
    <div className="flex flex-col gap-4">
      <Card>
        <CardHeader>
          <CardTitle>Startup & appearance</CardTitle>
          <CardDescription>How MyDM starts and looks.</CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <Field orientation="horizontal">
              <FieldContent>
                <FieldLabel htmlFor="startup">Start with the system</FieldLabel>
                <FieldDescription>
                  Launch minimized to the tray when you log in.
                </FieldDescription>
              </FieldContent>
              <Switch
                id="startup"
                checked={s.launchAtStartup}
                onCheckedChange={(v) => set({ launchAtStartup: v })}
              />
            </Field>
            <Field orientation="horizontal">
              <FieldContent>
                <FieldLabel htmlFor="tray">Close to tray</FieldLabel>
                <FieldDescription>
                  Closing the window keeps downloads running in the tray.
                </FieldDescription>
              </FieldContent>
              <Switch
                id="tray"
                checked={s.closeToTray}
                onCheckedChange={(v) => set({ closeToTray: v })}
              />
            </Field>
            <Field orientation="horizontal">
              <FieldContent>
                <FieldLabel htmlFor="clip">Watch the clipboard</FieldLabel>
                <FieldDescription>
                  Offer to download when you copy a link to an enabled file
                  type.
                </FieldDescription>
              </FieldContent>
              <Switch
                id="clip"
                checked={s.clipboardWatch}
                onCheckedChange={(v) => set({ clipboardWatch: v })}
              />
            </Field>
            <Field>
              <FieldLabel>Theme</FieldLabel>
              <ToggleGroup
                type="single"
                variant="outline"
                value={s.theme}
                onValueChange={(v) => v && set({ theme: v })}
              >
                <ToggleGroupItem value="system">System</ToggleGroupItem>
                <ToggleGroupItem value="light">Light</ToggleGroupItem>
                <ToggleGroupItem value="dark">Dark</ToggleGroupItem>
              </ToggleGroup>
            </Field>
          </FieldGroup>
        </CardContent>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>Folders</CardTitle>
          <CardDescription>
            Where finished files go. Category folders override the default.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor="dir-default">Default folder</FieldLabel>
              <DirInput
                id="dir-default"
                value={s.defaultDir}
                onChange={(v) => set({ defaultDir: v })}
              />
            </Field>
            {CATEGORIES.map((c) => (
              <Field key={c}>
                <FieldLabel htmlFor={`dir-${c}`}>
                  {t(`cat.${c}` as I18nKey)}
                </FieldLabel>
                <DirInput
                  id={`dir-${c}`}
                  value={s.categoryDirs[c] ?? ""}
                  placeholder={s.defaultDir}
                  onChange={(v) =>
                    set({ categoryDirs: { ...s.categoryDirs, [c]: v } })
                  }
                />
              </Field>
            ))}
          </FieldGroup>
        </CardContent>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>When a queue finishes</CardTitle>
        </CardHeader>
        <CardContent>
          <Field orientation="horizontal">
            <FieldContent>
              <FieldLabel htmlFor="power">Allow power actions</FieldLabel>
              <FieldDescription>
                Lets queues sleep or shut down the computer when done (always
                after a 60 s cancellable countdown).
              </FieldDescription>
            </FieldContent>
            <Switch
              id="power"
              checked={s.allowPowerActions}
              onCheckedChange={(v) => set({ allowPowerActions: v })}
            />
          </Field>
        </CardContent>
      </Card>
    </div>
  )
}
