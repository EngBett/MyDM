/**
 * Floating "Download video" widget. Runs in every frame, finds <video> elements (including ones
 * added later), and shows a pill at the video's top-right on hover/play. The UI lives in a shadow
 * root so page CSS can't break it (and ours can't leak out).
 */
import "./style.css"

import { createRoot, type Root } from "react-dom/client"
import { browser } from "wxt/browser"
import { createShadowRootUi } from "wxt/utils/content-script-ui/shadow-root"
import { defineContentScript } from "wxt/utils/define-content-script"

import { blockedByPolicy } from "@/lib/site-policy"

import { VideoTracker } from "./tracker"
import { Widget } from "./Widget"

const HIDDEN_KEY = "hiddenSites"

async function hiddenSites(): Promise<string[]> {
  return ((await browser.storage.local.get(HIDDEN_KEY))[HIDDEN_KEY] as string[] | undefined) ?? []
}

/** @font-face must live in the document (it's ignored inside shadow roots). */
function injectFont() {
  if (document.getElementById("mydm-font")) return
  const style = document.createElement("style")
  style.id = "mydm-font"
  style.textContent = `@font-face{font-family:"Source Sans 3 Variable";font-style:normal;font-display:swap;font-weight:200 900;src:url("${browser.runtime.getURL("/fonts/source-sans-3-latin-wght-normal.woff2" as never)}") format("woff2-variations");}`
  ;(document.head ?? document.documentElement).appendChild(style)
}

export default defineContentScript({
  matches: ["<all_urls>"],
  allFrames: true,
  runAt: "document_idle",
  cssInjectionMode: "ui",
  async main(ctx) {
    const host = location.hostname
    if (blockedByPolicy(host)) return
    if ((await hiddenSites()).includes(host)) return

    const abort = new AbortController()
    ctx.onInvalidated(() => abort.abort())

    let mounted = false
    const tracker = new VideoTracker(abort.signal, () => {
      if (!mounted) {
        mounted = true
        void mount()
      }
    })

    // DRM signal from the MAIN-world EME observer (attribute = it fired before we loaded).
    const markDrm = () => {
      tracker.setDrm()
      void browser.runtime.sendMessage({ type: "drm:detected" }).catch(() => {})
    }
    if (document.documentElement.hasAttribute("data-mydm-eme")) markDrm()
    window.addEventListener(
      "message",
      (e) => {
        if (e.source !== window || (e.data as { source?: string })?.source !== "mydm-eme") return
        markDrm()
      },
      { signal: abort.signal },
    )

    async function mount() {
      injectFont()
      const ui = await createShadowRootUi<Root>(ctx, {
        name: "mydm-widget",
        position: "inline",
        anchor: "html",
        append: "last",
        isolateEvents: ["keydown", "keyup", "keypress"],
        onMount(container) {
          if (window.matchMedia("(prefers-color-scheme: dark)").matches) container.classList.add("dark")
          const root = createRoot(container)
          root.render(
            <Widget
              tracker={tracker}
              container={container}
              onHideSite={async () => {
                await browser.storage.local.set({ [HIDDEN_KEY]: [...new Set([...(await hiddenSites()), host])] })
                ui.remove()
                abort.abort()
              }}
            />,
          )
          return root
        },
        onRemove(root) {
          root?.unmount()
        },
      })
      ui.mount()

      // Fullscreen: move the overlay into the fullscreen element so it stays visible.
      document.addEventListener(
        "fullscreenchange",
        () => {
          const fs = document.fullscreenElement
          const target = fs && !(fs instanceof HTMLVideoElement) ? fs : document.documentElement
          if (ui.shadowHost.parentElement !== target) target.appendChild(ui.shadowHost)
          tracker.tick()
        },
        { signal: abort.signal },
      )
    }
  },
})
