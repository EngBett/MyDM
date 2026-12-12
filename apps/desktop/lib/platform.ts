/**
 * Inline script for <head>: sets data-platform="macos" | "windows" | "linux" on
 * <html> before first paint (WKWebView, WebView2 and WebKitGTK all report the
 * OS in the user agent). The `macos:` / `windows:` / `linux:` Tailwind variants
 * key off it, so window chrome matches the OS with no flash.
 */
export const platformScript = `(function(){var u=navigator.userAgent;document.documentElement.dataset.platform=/Mac OS X|Macintosh/i.test(u)?"macos":/Windows/i.test(u)?"windows":"linux"})()`
