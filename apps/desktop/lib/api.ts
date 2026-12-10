/**
 * Typed access to the Rust side. Inside Tauri this is the tauri-specta generated
 * `commands`; in a plain browser (`pnpm --filter @mydm/desktop dev`) it falls back to an
 * in-memory mock so the UI can be developed without the shell.
 */
import { isTauri } from "@tauri-apps/api/core"
import { listen, type UnlistenFn } from "@tauri-apps/api/event"

import {
  commands,
  type BridgeStatus_Serialize,
  type Category,
  type CommandError,
  type DownloadDetails_Serialize,
  type Download_Serialize,
  type MediaFormat_Serialize,
  type MediaKind,
  type NewDownload_Deserialize,
  type ProbeResult_Serialize,
  type ProgressEvent_Serialize,
  type Queue_Serialize,
  type ResolveResponse_Serialize,
  type Schedule_Serialize,
  type Settings_Serialize,
  type Status,
  type ToolInfo_Serialize,
} from "./bindings"
import { mockCommands, mockListen } from "./mock"

export type Download = Download_Serialize
export type DownloadDetails = DownloadDetails_Serialize
export type ProgressEvent = ProgressEvent_Serialize
export type ProbeResult = ProbeResult_Serialize
export type Queue = Queue_Serialize
export type Schedule = Schedule_Serialize
export type Settings = Settings_Serialize
export type BridgeStatus = BridgeStatus_Serialize
export type ToolInfo = ToolInfo_Serialize
export type ResolveResponse = ResolveResponse_Serialize
export type MediaFormat = MediaFormat_Serialize
export type NewDownload = NewDownload_Deserialize
export type { Category, MediaKind, Status }

export const inTauri = (): boolean => typeof window !== "undefined" && isTauri()

export type Api = typeof commands

export const api: Api = new Proxy({} as Api, {
  get(_t, key: keyof Api) {
    return inTauri() ? commands[key] : mockCommands[key]
  },
})

export const EVENTS = {
  progress: "download://progress",
  changed: "download://changed",
  removed: "download://removed",
  queueFinished: "queue://finished",
  captured: "bridge://captured",
  clipboardUrl: "clipboard://url",
  openUrl: "app://open-url",
  settingsChanged: "settings://changed",
} as const

export function on<T>(
  event: string,
  cb: (payload: T) => void
): Promise<UnlistenFn> {
  if (inTauri()) return listen<T>(event, (e) => cb(e.payload))
  return Promise.resolve(mockListen(event, cb as (p: unknown) => void))
}

export function errorMessage(e: unknown): string {
  if (e && typeof e === "object" && "message" in e)
    return String((e as CommandError).message)
  return String(e)
}

export function errorCode(e: unknown): string | undefined {
  if (e && typeof e === "object" && "code" in e)
    return String((e as CommandError).code)
  return undefined
}
