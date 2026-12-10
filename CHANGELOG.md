# Changelog

All notable changes to MyDM. Format: [Keep a Changelog](https://keepachangelog.com/).

## [Unreleased]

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
- Fixture server: `/pages/*` test pages (direct, HLS via hls.js, DASH via dash.js, late video, iframe, hostile CSS, EME, cookie-protected download); `/` redirects there.
- Bridge integration tests (`tests/bridge.rs`).
- `PopoverContent` takes a `container` prop so popovers can portal into a shadow root.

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
