# Changelog

All notable changes to MyDM. Format: [Keep a Changelog](https://keepachangelog.com/).

## [Unreleased]

### Window chrome per OS
- macOS: native traffic lights over the title bar (`titleBarStyle: Overlay` in `tauri.macos.conf.json`) instead of Windows-style buttons; the sidebar header and title bar leave room for them.
- Windows: 46px caption buttons, red close on hover (also fixed in dark mode). Linux: round GNOME-style buttons.
- `data-platform` is set on `<html>` before first paint, and the `macos:` / `windows:` / `linux:` Tailwind variants key off it.
- Fix: double-clicking the title bar maximized and then immediately restored the window (Tauri's drag region already handles double-click).

### Phase 7 — Polish, packaging, CI
- GitHub Actions: `ci.yml` runs lint and typecheck, plus TS and Rust tests (including HLS/DASH) on Linux, macOS and Windows, checks that the generated bindings are current, and builds the extension zips. `release.yml` runs `tauri-action` for macOS arm64/x64, Windows and Linux with sidecars, attaches the extension zips, and creates a draft release.
- Root README: screenshots, install, pairing, building, auto-update setup (keys aren't committed), troubleshooting, legal note.
- Extension e2e smoke test (`pnpm --filter @mydm/extension e2e`) in Chrome for Testing: hover pill, hostile CSS, late video, iframe, HLS, EME/DRM message, popover reaching the service worker.
- Fix: the extension's Tailwind build didn't scan `packages/ui`, so the widget and popup were missing most component styles.
- Fix: the EME detection signal was lost when a page called EME before the widget script loaded.

### Phase 6 — Sidecars and licensing
- `scripts/fetch-sidecars.sh`: yt-dlp 2026.12.06 and LGPL FFmpeg 9.1 at pinned SHA-256s (BtbN LGPL builds for Windows/Linux; compiled from source with `--disable-gpl --disable-nonfree` on macOS). It refuses GPL/nonfree builds.
- `tauri.sidecars.conf.json` adds `bundle.externalBin`; `pnpm build` uses it.
- `THIRD_PARTY_NOTICES.md` (yt-dlp Unlicense, FFmpeg LGPL-2.1+ with source and build configuration, fonts, libraries).
- The "Audio only · MP3" option is hidden when the active ffmpeg has no MP3 encoder (the LGPL macOS build).
- Fixture pages moved to `/video/*.html` to match the spec.

### Phase 6 — HLS/DASH via yt-dlp + ffmpeg (tests)
- `test-fixtures/scripts/generate-media.sh` (`pnpm fixtures:media`): synthetic MP4, HLS with 2 renditions and DASH with 2 video representations plus audio, all from ffmpeg `testsrc2`.
- `tests/media.rs`: lists HLS renditions and downloads the chosen one; DASH "best" merges video and audio; DRM HLS/DASH manifests are refused. Output is checked with `ffprobe`.
- The yt-dlp progress test now uses real recorded output instead of synthetic lines.

### Phase 4–5 — Browser extension and video widget
- WXT MV3 extension for Chrome and Firefox, in three builds: `chrome-store` (widget hidden on YouTube), `chrome-full` and `firefox`.
- Bridge client: finds the app on ports 47821–47830, pairs with a 6-digit code, keeps the bearer token in `storage.local`.
- Download capture: hands browser downloads that match the app's capture rules to MyDM (with cookies, referrer and UA) and cancels the browser copy only after MyDM accepts it. Pause switch in the popup.
- Context menu "Download with MyDM" on links, images, video and audio.
- Media sniffing with non-blocking `webRequest`. Each tab's candidates are kept in `storage.session`, deduplicated by byte range, with HLS/DASH segments ignored. The list is cleared on navigation.
- Floating "Download video" widget: shadow root, px-only CSS (PostCSS rem→px, `:root`→`:host`, `@property` fallbacks). Shows on hover or play, can be dragged, hidden per video or per site, works in all frames and on late-inserted videos, and moves into the fullscreen element. Quality list comes from yt-dlp (page URL or sniffed manifest) or direct files.
- Detection-only EME hook in the page's MAIN world. The widget then shows "This video is DRM-protected and can't be downloaded".
- Popup: connection status, pairing (InputOTP), recent captures, unpair.
- Fixture server: `/video/*.html` test pages (direct, HLS via hls.js, DASH via dash.js, late video, iframe, hostile CSS, EME, cookie-protected download); `/` redirects to the index.
- Bridge integration tests (`tests/bridge.rs`).
- `PopoverContent` takes a `container` prop so popovers can portal into a shadow root.

### Phase 3 — Queues, scheduler, tray, clipboard, settings
- Queues with per-queue concurrency, drag-to-reorder, schedule (start/stop time and weekdays), and an on-complete action (sleep or shut down after a cancellable 60 s warning). `due_actions` is pure and unit-tested.
- Tray menu (show/hide, pause all, resume all, speed-limit toggle, quit), close-to-tray, single instance, window state saved.
- Clipboard watcher offers to download copied URLs. Drag URLs onto the window to add them.
- Settings: General, Connections, Browser integration (pairing code, capture rules), Media (yt-dlp/ffmpeg paths, update yt-dlp), Notifications. Start at login with autostart.

### Phase 2 — Rust download engine
- Probe (HEAD → `Range: bytes=0-0` fallback), filename from Content-Disposition/URL/MIME, categories.
- Segmented downloads (default 8 connections, 1–32) into a pre-allocated `.mydm-part` with positional writes.
- IDM-style dynamic segmentation (split the largest remaining segment, 1 MiB minimum by default).
- Single-connection fallback for servers without ranges / unknown size.
- Pause / resume / cancel / restart; offsets persisted ≤1/s and on pause; resume verifies ETag/Last-Modified/size.
- Retries with exponential backoff + jitter, `Retry-After` on 429/503, connect + read-idle timeouts.
- Global and per-download speed limits (`governor`).
- In-memory request headers from the extension; SHA-256 (optional); collision-free final names.
- Progress events (~4/s) with EMA speed, ETA and per-segment state.
- Typed Tauri commands via tauri-specta; SQLite schema + migrations; queue manager + scheduler;
  bridge server; yt-dlp media pipeline and DRM detection (wired up in later phases).
- Fixture server (`test-fixtures`) and integration tests.

### Phase 1 — Monorepo + app shell
- pnpm workspace, `packages/ui` (shadcn preset b3lV3g4LQ), `packages/protocol` (zod), Next.js static export app.
- Tauri v2 shell: frameless window with a custom title bar, IDM-style layout (sidebar categories and queues, toolbar, TanStack downloads table, status bar), Add URL and details dialogs (segment map, speed chart, log), context menu, multi-select, keyboard shortcuts, light and dark themes.
- Typed commands and events via tauri-specta (`lib/bindings.ts` is generated). A mock backend lets the UI run in a plain browser.
- Least-privilege capabilities (no shell plugin; sidecars run from Rust) and a strict CSP.
