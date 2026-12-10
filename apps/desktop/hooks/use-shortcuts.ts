"use client"

import { useEffect } from "react"

import { actions } from "@/lib/actions"
import { useDownloads } from "@/stores/downloads"

function typing(target: EventTarget | null) {
  if (!(target instanceof HTMLElement)) return false
  return (
    target.isContentEditable ||
    ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)
  )
}

/** Ctrl/⌘+N add URL · Space pause/resume · Del remove · Ctrl/⌘+A select all. */
export function useShortcuts() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const s = useDownloads.getState()
      const mod = e.ctrlKey || e.metaKey
      if (mod && e.key.toLowerCase() === "n") {
        e.preventDefault()
        s.openAdd()
        return
      }
      if (
        typing(e.target) ||
        document.querySelector("[role=dialog],[role=alertdialog],[role=menu]")
      )
        return
      if (e.key === " " && s.selection.length) {
        e.preventDefault()
        void actions.toggle(s.selection)
      } else if (
        (e.key === "Delete" || e.key === "Backspace") &&
        s.selection.length
      ) {
        e.preventDefault()
        // Confirm through the toolbar's dialog.
        document
          .querySelector<HTMLButtonElement>("[data-shortcut=delete]")
          ?.click()
      } else if (mod && e.key.toLowerCase() === "a") {
        e.preventDefault()
        s.setSelection(Object.keys(s.downloads))
      } else if (e.key === "Escape") {
        s.setSelection([])
      }
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [])
}
