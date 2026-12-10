"use client"

import { useCallback, useEffect, useState } from "react"
import { RefreshCwIcon } from "lucide-react"
import { toast } from "sonner"

import { Alert, AlertDescription, AlertTitle } from "@mydm/ui/components/alert"
import { Badge } from "@mydm/ui/components/badge"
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
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
} from "@mydm/ui/components/field"
import { Input } from "@mydm/ui/components/input"
import {
  InputOTP,
  InputOTPGroup,
  InputOTPSlot,
} from "@mydm/ui/components/input-otp"
import { Switch } from "@mydm/ui/components/switch"
import { Textarea } from "@mydm/ui/components/textarea"
import { api, errorMessage, type BridgeStatus } from "@/lib/api"
import type { TabProps } from "./types"

const list = (s: string) =>
  s
    .split(/[\s,]+/)
    .map((x) => x.trim().replace(/^\./, "").toLowerCase())
    .filter(Boolean)

export function BrowserTab({ s, set }: TabProps) {
  const [status, setStatus] = useState<BridgeStatus | null>(null)
  const [code, setCode] = useState<string | null>(null)

  const load = useCallback(
    () =>
      api
        .bridgeStatus()
        .then(setStatus)
        .catch(() => {}),
    []
  )
  useEffect(() => {
    void load()
    const i = setInterval(load, 3000)
    return () => clearInterval(i)
  }, [load])

  const newCode = async () => {
    try {
      setCode(await api.newPairingCode())
    } catch (e) {
      toast.error(errorMessage(e))
    }
  }

  const revoke = async () => {
    await api.revokePairings()
    toast.success("All browsers unpaired")
    void load()
  }

  return (
    <div className="flex flex-col gap-4">
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            Browser extension
            <Badge variant={status?.running ? "secondary" : "outline"}>
              {status?.running
                ? `Listening on 127.0.0.1:${status.port}`
                : "Off"}
            </Badge>
          </CardTitle>
          <CardDescription>
            The MyDM extension hands browser downloads and videos to the app
            over a local, token-protected connection.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            {status?.error && (
              <Alert variant="destructive">
                <AlertTitle>Bridge isn’t running</AlertTitle>
                <AlertDescription>
                  {status.error}. Another app may be using the port — pick a
                  different one below.
                </AlertDescription>
              </Alert>
            )}
            <Field orientation="horizontal">
              <FieldContent>
                <FieldLabel htmlFor="bridge">
                  Enable browser integration
                </FieldLabel>
              </FieldContent>
              <Switch
                id="bridge"
                checked={s.bridgeEnabled}
                onCheckedChange={(v) => set({ bridgeEnabled: v })}
              />
            </Field>
            <Field>
              <FieldLabel htmlFor="port">Preferred port</FieldLabel>
              <Input
                id="port"
                type="number"
                min={1024}
                max={65000}
                value={s.bridgePort}
                onChange={(e) =>
                  set({ bridgePort: Number(e.target.value) || 47821 })
                }
              />
              <FieldDescription>
                If it’s taken, the next 9 ports are tried. The extension scans
                the same range.
              </FieldDescription>
            </Field>
          </FieldGroup>
        </CardContent>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>Pair a browser</CardTitle>
          <CardDescription>
            Open the MyDM extension popup, choose “Pair with app” and type this
            code. Codes expire after 5 minutes. {status?.pairedCount ?? 0}{" "}
            browser(s) paired.
          </CardDescription>
        </CardHeader>
        <CardContent className="flex items-center gap-4">
          {code ? (
            <InputOTP
              maxLength={6}
              value={code}
              readOnly
              aria-label="Pairing code"
            >
              <InputOTPGroup>
                {Array.from({ length: 6 }, (_, i) => (
                  <InputOTPSlot key={i} index={i} />
                ))}
              </InputOTPGroup>
            </InputOTP>
          ) : (
            <span className="text-sm text-muted-foreground">
              No active code.
            </span>
          )}
        </CardContent>
        <CardFooter className="gap-2">
          <Button onClick={newCode} disabled={!status?.running}>
            <RefreshCwIcon data-icon="inline-start" />
            {code ? "New code" : "Show pairing code"}
          </Button>
          <Button
            variant="outline"
            onClick={revoke}
            disabled={!status?.pairedCount}
          >
            Unpair all browsers
          </Button>
        </CardFooter>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>What to capture</CardTitle>
          <CardDescription>
            Browser downloads of these types are taken over by MyDM (when the
            app is running).
          </CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor="exts">File extensions</FieldLabel>
              <Textarea
                id="exts"
                rows={3}
                value={s.captureExtensions.join(" ")}
                onChange={(e) =>
                  set({ captureExtensions: list(e.target.value) })
                }
              />
            </Field>
            <Field>
              <FieldLabel htmlFor="minsize">Minimum size (KB)</FieldLabel>
              <Input
                id="minsize"
                type="number"
                min={0}
                value={s.captureMinSizeKib}
                onChange={(e) =>
                  set({
                    captureMinSizeKib: Math.max(0, Number(e.target.value) || 0),
                  })
                }
              />
              <FieldDescription>
                Smaller files stay with the browser. 0 = capture everything that
                matches.
              </FieldDescription>
            </Field>
          </FieldGroup>
        </CardContent>
      </Card>
    </div>
  )
}
