import type { Settings } from "@/lib/api"

export type TabProps = { s: Settings; set: (patch: Partial<Settings>) => void }
