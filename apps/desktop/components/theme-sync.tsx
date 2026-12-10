"use client"

import { useEffect } from "react"
import { useTheme } from "next-themes"

import { useDownloads } from "@/stores/downloads"

/** Keeps next-themes in step with the theme saved in Settings. */
export function ThemeSync() {
  const theme = useDownloads((s) => s.settings?.theme)
  const { setTheme } = useTheme()
  useEffect(() => {
    if (theme) setTheme(theme)
  }, [theme, setTheme])
  return null
}
