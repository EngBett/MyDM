/**
 * Runs in the page's MAIN world at document_start and only *observes* EME usage so the widget can
 * say "This video is DRM-protected". It never alters, intercepts or bypasses any DRM behaviour:
 * the original functions are always called unchanged.
 */
import { defineContentScript } from "wxt/utils/define-content-script"

export default defineContentScript({
  matches: ["<all_urls>"],
  allFrames: true,
  runAt: "document_start",
  world: "MAIN",
  main() {
    // The DOM attribute covers EME calls made before the widget script (document_idle) listens.
    const notify = () => {
      document.documentElement.setAttribute("data-mydm-eme", "1")
      window.postMessage({ source: "mydm-eme", type: "drm" }, "*")
    }
    const nav = navigator as Navigator & { requestMediaKeySystemAccess?: Navigator["requestMediaKeySystemAccess"] }
    const original = nav.requestMediaKeySystemAccess
    if (typeof original === "function") {
      nav.requestMediaKeySystemAccess = function (this: Navigator, ...args: Parameters<Navigator["requestMediaKeySystemAccess"]>) {
        notify()
        return original.apply(this, args)
      }
    }
    const proto = window.HTMLMediaElement?.prototype
    const setKeys = proto?.setMediaKeys
    if (proto && typeof setKeys === "function") {
      proto.setMediaKeys = function (this: HTMLMediaElement, keys: MediaKeys | null) {
        if (keys) notify()
        return setKeys.call(this, keys)
      }
    }
    // Legacy prefixed EME.
    document.addEventListener("webkitneedkey", notify, true)
    document.addEventListener("encrypted", notify, true)
  },
})
