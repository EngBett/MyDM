import { Alert, AlertDescription, AlertTitle } from "@mydm/ui/components/alert"
import { Badge } from "@mydm/ui/components/badge"
import { Button } from "@mydm/ui/components/button"
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "@mydm/ui/components/empty"
import { Field, FieldContent, FieldDescription, FieldGroup, FieldLabel } from "@mydm/ui/components/field"
import { InputOTP, InputOTPGroup, InputOTPSlot } from "@mydm/ui/components/input-otp"
import { Separator } from "@mydm/ui/components/separator"
import { Spinner } from "@mydm/ui/components/spinner"
import { Switch } from "@mydm/ui/components/switch"
import { CheckCircle2Icon, CircleAlertIcon, LinkIcon, PlugZapIcon, UnlinkIcon } from "lucide-react"
import { useCallback, useEffect, useState } from "react"
import { browser } from "wxt/browser"

import type { Msg, PopupState } from "@/lib/messages"

const ask = <T,>(m: Msg) => browser.runtime.sendMessage(m) as Promise<T>

function timeAgo(t: number) {
  const s = Math.round((Date.now() - t) / 1000)
  if (s < 60) return "just now"
  if (s < 3600) return `${Math.floor(s / 60)} min ago`
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`
  return new Date(t).toLocaleDateString()
}

export function App() {
  const [state, setState] = useState<PopupState | null>(null)
  const [code, setCode] = useState("")
  const [pairing, setPairing] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const refresh = useCallback(() => ask<PopupState>({ type: "popup:state" }).then(setState), [])
  useEffect(() => {
    void refresh()
  }, [refresh])

  async function pair(value: string) {
    setPairing(true)
    setError(null)
    const r = await ask<{ ok: boolean; error?: string }>({ type: "popup:pair", code: value })
    setPairing(false)
    setCode("")
    if (!r.ok) setError(r.error ?? "Pairing failed")
    await refresh()
  }

  return (
    <div className="flex w-90 flex-col gap-3 bg-background p-4 text-foreground">
      <header className="flex items-center gap-2">
        <img src="/icon/32.png" alt="" className="size-6" />
        <h1 className="font-heading text-base font-semibold">MyDM</h1>
        <div className="ml-auto">
          {!state ? (
            <Spinner />
          ) : !state.running ? (
            <Badge variant="destructive">App not running</Badge>
          ) : state.paired ? (
            <Badge variant="secondary">
              <CheckCircle2Icon data-icon="inline-start" />
              Connected
            </Badge>
          ) : (
            <Badge variant="outline">Not paired</Badge>
          )}
        </div>
      </header>

      {state && !state.running && (
        <Alert>
          <PlugZapIcon />
          <AlertTitle>Start MyDM</AlertTitle>
          <AlertDescription>
            The desktop app isn't running. Downloads stay in the browser until it is.
          </AlertDescription>
        </Alert>
      )}

      {state?.running && !state.paired && (
        <FieldGroup>
          <Field>
            <FieldLabel htmlFor="code">Pairing code</FieldLabel>
            <FieldDescription>In MyDM open Settings → Browser and enter the 6-digit code shown there.</FieldDescription>
            <InputOTP
              id="code"
              maxLength={6}
              value={code}
              onChange={setCode}
              onComplete={(v) => void pair(v)}
              disabled={pairing}
              autoFocus
            >
              <InputOTPGroup>
                {Array.from({ length: 6 }, (_, i) => (
                  <InputOTPSlot key={i} index={i} />
                ))}
              </InputOTPGroup>
            </InputOTP>
          </Field>
          {error && (
            <Alert variant="destructive">
              <CircleAlertIcon />
              <AlertTitle>{error}</AlertTitle>
            </Alert>
          )}
          <Button disabled={code.length !== 6 || pairing} onClick={() => void pair(code)}>
            {pairing ? <Spinner data-icon="inline-start" /> : <LinkIcon data-icon="inline-start" />}
            Pair
          </Button>
        </FieldGroup>
      )}

      {state && (
        <>
          <Field orientation="horizontal">
            <FieldContent>
              <FieldLabel htmlFor="intercept">Capture browser downloads</FieldLabel>
              <FieldDescription>Hand matching file types to MyDM.</FieldDescription>
            </FieldContent>
            <Switch
              id="intercept"
              checked={!state.paused}
              onCheckedChange={async (on) => {
                await ask({ type: "popup:setPaused", paused: !on })
                await refresh()
              }}
            />
          </Field>
          <Separator />
          <section className="flex flex-col gap-2">
            <h2 className="text-xs font-medium text-muted-foreground">Recent captures</h2>
            {state.recent.length === 0 ? (
              <Empty className="py-4">
                <EmptyHeader>
                  <EmptyTitle>Nothing yet</EmptyTitle>
                  <EmptyDescription>Downloads and videos you send to MyDM appear here.</EmptyDescription>
                </EmptyHeader>
              </Empty>
            ) : (
              <ul className="flex max-h-56 flex-col gap-1 overflow-y-auto">
                {state.recent.map((c) => (
                  <li key={`${c.at}-${c.url}`} className="flex items-center gap-2 text-sm" title={c.url}>
                    {c.error ? (
                      <CircleAlertIcon className="shrink-0 text-destructive" />
                    ) : (
                      <CheckCircle2Icon className="shrink-0 text-primary" />
                    )}
                    <span className="min-w-0 flex-1 truncate">{c.fileName}</span>
                    <span className="shrink-0 text-xs text-muted-foreground">{c.error ? "failed" : timeAgo(c.at)}</span>
                  </li>
                ))}
              </ul>
            )}
          </section>
          {state.paired && (
            <>
              <Separator />
              <div className="flex items-center justify-between text-xs text-muted-foreground">
                <span>
                  {state.policy === "store" ? "Store build" : "Full build"}
                  {state.port ? ` · port ${state.port}` : ""}
                </span>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={async () => {
                    await ask({ type: "popup:unpair" })
                    await refresh()
                  }}
                >
                  <UnlinkIcon data-icon="inline-start" />
                  Unpair
                </Button>
              </div>
            </>
          )}
        </>
      )}
    </div>
  )
}
