"use client"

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
  FieldGroup,
  FieldLabel,
} from "@mydm/ui/components/field"
import { Switch } from "@mydm/ui/components/switch"
import type { TabProps } from "./types"

export function NotificationsTab({ s, set }: TabProps) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>System notifications</CardTitle>
        <CardDescription>
          Shown by your operating system, even when MyDM is in the tray.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <FieldGroup>
          <Field orientation="horizontal">
            <FieldContent>
              <FieldLabel htmlFor="n-done">
                When a download completes
              </FieldLabel>
            </FieldContent>
            <Switch
              id="n-done"
              checked={s.notifyOnComplete}
              onCheckedChange={(v) => set({ notifyOnComplete: v })}
            />
          </Field>
          <Field orientation="horizontal">
            <FieldContent>
              <FieldLabel htmlFor="n-err">When a download fails</FieldLabel>
            </FieldContent>
            <Switch
              id="n-err"
              checked={s.notifyOnError}
              onCheckedChange={(v) => set({ notifyOnError: v })}
            />
          </Field>
        </FieldGroup>
      </CardContent>
    </Card>
  )
}
