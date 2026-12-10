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
  FieldDescription,
  FieldGroup,
  FieldLabel,
} from "@mydm/ui/components/field"
import { Input } from "@mydm/ui/components/input"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
  InputGroupText,
} from "@mydm/ui/components/input-group"
import { Slider } from "@mydm/ui/components/slider"
import { Switch } from "@mydm/ui/components/switch"
import type { TabProps } from "./types"

const num = (v: string, min: number, max: number) =>
  Math.min(max, Math.max(min, Math.round(Number(v) || min)))

export function ConnectionsTab({ s, set }: TabProps) {
  return (
    <div className="flex flex-col gap-4">
      <Card>
        <CardHeader>
          <CardTitle>Connections</CardTitle>
          <CardDescription>
            Multi-connection downloads split files into segments fetched in
            parallel.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <Field>
              <FieldLabel>Connections per download: {s.connections}</FieldLabel>
              <Slider
                min={1}
                max={32}
                step={1}
                value={[s.connections]}
                onValueChange={(v) => set({ connections: v[0] ?? 8 })}
              />
            </Field>
            <div className="grid grid-cols-2 gap-4">
              <Field>
                <FieldLabel htmlFor="retries">Retries per segment</FieldLabel>
                <Input
                  id="retries"
                  type="number"
                  min={0}
                  max={50}
                  value={s.maxRetries}
                  onChange={(e) =>
                    set({ maxRetries: num(e.target.value, 0, 50) })
                  }
                />
              </Field>
              <Field>
                <FieldLabel htmlFor="minseg">Minimum segment</FieldLabel>
                <InputGroup>
                  <InputGroupInput
                    id="minseg"
                    type="number"
                    min={64}
                    value={s.minSegmentKib}
                    onChange={(e) =>
                      set({ minSegmentKib: num(e.target.value, 64, 65536) })
                    }
                  />
                  <InputGroupAddon align="inline-end">
                    <InputGroupText>KiB</InputGroupText>
                  </InputGroupAddon>
                </InputGroup>
              </Field>
              <Field>
                <FieldLabel htmlFor="cto">Connect timeout</FieldLabel>
                <InputGroup>
                  <InputGroupInput
                    id="cto"
                    type="number"
                    min={1}
                    value={s.connectTimeoutSec}
                    onChange={(e) =>
                      set({ connectTimeoutSec: num(e.target.value, 1, 300) })
                    }
                  />
                  <InputGroupAddon align="inline-end">
                    <InputGroupText>s</InputGroupText>
                  </InputGroupAddon>
                </InputGroup>
              </Field>
              <Field>
                <FieldLabel htmlFor="rto">Read idle timeout</FieldLabel>
                <InputGroup>
                  <InputGroupInput
                    id="rto"
                    type="number"
                    min={1}
                    value={s.readTimeoutSec}
                    onChange={(e) =>
                      set({ readTimeoutSec: num(e.target.value, 1, 600) })
                    }
                  />
                  <InputGroupAddon align="inline-end">
                    <InputGroupText>s</InputGroupText>
                  </InputGroupAddon>
                </InputGroup>
              </Field>
            </div>
          </FieldGroup>
        </CardContent>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>Speed limit</CardTitle>
          <CardDescription>
            A global cap shared by all downloads. Also toggled from the tray.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <Field orientation="horizontal">
              <FieldContent>
                <FieldLabel htmlFor="limit-on">Limit download speed</FieldLabel>
              </FieldContent>
              <Switch
                id="limit-on"
                checked={s.speedLimitEnabled}
                onCheckedChange={(v) => set({ speedLimitEnabled: v })}
              />
            </Field>
            <Field data-disabled={!s.speedLimitEnabled || undefined}>
              <FieldLabel htmlFor="limit">Maximum</FieldLabel>
              <InputGroup>
                <InputGroupInput
                  id="limit"
                  type="number"
                  min={1}
                  disabled={!s.speedLimitEnabled}
                  value={Math.round(s.speedLimitBps / 1024)}
                  onChange={(e) =>
                    set({
                      speedLimitBps: num(e.target.value, 1, 10_000_000) * 1024,
                    })
                  }
                />
                <InputGroupAddon align="inline-end">
                  <InputGroupText>KB/s</InputGroupText>
                </InputGroupAddon>
              </InputGroup>
              <FieldDescription>1024 KB/s = 1 MB/s.</FieldDescription>
            </Field>
          </FieldGroup>
        </CardContent>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>Integrity</CardTitle>
        </CardHeader>
        <CardContent>
          <Field orientation="horizontal">
            <FieldContent>
              <FieldLabel htmlFor="sha">
                Compute SHA-256 when a download finishes
              </FieldLabel>
              <FieldDescription>
                Shown in the download’s details.
              </FieldDescription>
            </FieldContent>
            <Switch
              id="sha"
              checked={s.verifySha256}
              onCheckedChange={(v) => set({ verifySha256: v })}
            />
          </Field>
        </CardContent>
      </Card>
    </div>
  )
}
