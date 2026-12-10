# Build Spec: IDM-style Download Manager (Tauri + Next.js + shadcn/ui)

> **For Claude Code.** This is the full spec for a desktop download manager in the spirit of Internet Download Manager (IDM), plus a companion browser extension that shows a "Download this video" widget on pages that play video.
> Work through the phases **in order**. Finish each phase's acceptance criteria, run the tests, and commit before starting the next. If something in this spec is wrong or impossible, say so and propose the closest working alternative rather than silently skipping it.

App name: **MyDM** (My Download Manager). Use this name consistently everywhere: window title, installer, tray, extension name, package names (`mydm`).

---

## Before you start (required setup)

1. **Make sure the shadcn/ui skill is installed.** If it isn't, install it with:
   ```bash
   npx skills add shadcn/ui
   ```
   Use this skill for all shadcn/ui work in this project (desktop app, shared `packages/ui`, and the extension widget).

2. **Create the Next.js app with the shadcn preset** (run this inside `apps/` so it becomes `apps/desktop`):
   ```bash
   npx shadcn@latest init --preset b3lV3g4LQ --template next
   ```
   Keep the theme, style, fonts and colours this preset sets up: they define the product's design language. Then adapt the generated app for Tauri (static export etc., see §1).

---

## 0. Ground rules for the build

- **Monorepo, pnpm workspaces.** TypeScript strict mode everywhere; Rust 2021 edition, `cargo clippy -- -D warnings` clean.
- **Design language: shadcn/ui**, using the theme from preset `b3lV3g4LQ` (Tailwind v4, light + dark themes, the icon library the preset picks). The desktop app *and* the extension's in-page widget must look like the same product.
- **Never** implement DRM circumvention (Widevine, PlayReady, FairPlay, SAMPLE-AES with a license server). Detect DRM and show a clear "This video is DRM-protected and can't be downloaded" state instead.
- Everything the bridge exposes binds to **127.0.0.1 only** and requires a pairing token.
- Keep secrets (cookies, tokens) out of logs.
- Commit after each phase with a clear message. Keep a `CHANGELOG.md`.
- Write a root `CLAUDE.md` in phase 1 that summarises the commands (dev, build, test, lint) and the architecture below, so later sessions have context.

### Assumed answers to open questions (change here if needed)
| Question | Assumption |
|---|---|
| Browsers | Chrome/Chromium (incl. Edge, Brave) **and** Firefox |
| OS | Windows first, but keep macOS and Linux building in CI |
| YouTube & similar sites | Supported through the bundled **yt-dlp** sidecar |

---

## 1. Architecture

```
┌──────────────────────────┐    HTTP + token on    ┌───────────────────────────────────┐
│ Browser extension (WXT)  │    127.0.0.1:<port>   │ Tauri v2 desktop app              │
│ • content script:        │ ────────────────────▶ │ • Next.js (static export) UI      │
│   finds <video>, shows   │                       │   shadcn/ui                       │
│   floating widget        │ ◀──────────────────── │ • Rust core: download engine,     │
│ • service worker:        │   status / progress   │   queue, scheduler, SQLite        │
│   sniffs media requests  │                       │ • Bridge server (axum)            │
│ • popup: pairing, list   │                       │ • Sidecars: yt-dlp, ffmpeg        │
└──────────────────────────┘                       └───────────────────────────────────┘
```

### Repository layout
```
mydm/
├─ apps/
│  ├─ desktop/                 # Next.js frontend (static export)
│  │  ├─ app/ components/ lib/ hooks/ stores/
│  │  └─ src-tauri/            # Rust: Tauri app + engine
│  │     ├─ src/
│  │     │  ├─ main.rs / lib.rs
│  │     │  ├─ commands/       # #[tauri::command] handlers
│  │     │  ├─ engine/         # segmented HTTP downloader
│  │     │  ├─ media/          # yt-dlp + ffmpeg integration, DRM detection
│  │     │  ├─ queue/          # queue + scheduler
│  │     │  ├─ db/             # SQLite (sqlx) + migrations
│  │     │  ├─ bridge/         # axum server for the extension
│  │     │  ├─ clipboard.rs  tray.rs  settings.rs  events.rs
│  │     ├─ binaries/          # sidecars, named with target triple
│  │     ├─ capabilities/      # Tauri v2 permissions
│  │     └─ tauri.conf.json
│  └─ extension/               # WXT (MV3) for Chrome + Firefox
├─ packages/
│  ├─ ui/                      # shared shadcn components + Tailwind theme tokens
│  └─ protocol/                # shared TS types for bridge messages (+ zod schemas)
├─ test-fixtures/              # local test server + sample media
├─ CLAUDE.md  BUILD_SPEC.md  CHANGELOG.md
└─ pnpm-workspace.yaml
```

### Key technology choices
| Area | Choice |
|---|---|
| Desktop shell | Tauri **v2** |
| Frontend | Next.js (App Router) with `output: 'export'`, `images.unoptimized: true`, client components only |
| UI | shadcn/ui, Tailwind v4, lucide-react, `sonner` toasts, TanStack Table, Zustand for client state |
| Typed IPC | `tauri-specta` (generate TS bindings for commands + events) |
| HTTP engine | `tokio`, `reqwest` (rustls, stream), `governor` (rate limiting) |
| Storage | SQLite via `sqlx` with migrations |
| Bridge | `axum` on 127.0.0.1 |
| Tauri plugins | `single-instance`, `notification`, `dialog`, `opener`, `clipboard-manager`, `shell` (sidecars), `autostart`, `window-state`, `deep-link` (optional) |
| Extension | **WXT** framework, React, Tailwind, shadow-root UI |
| Media | **yt-dlp** and **ffmpeg** as Tauri sidecars |

### Next.js static export constraints (important)
Tauri serves static files; there is no Node server at runtime. Therefore:
- No API routes, route handlers, server actions, middleware, SSR, or `next/image` optimisation.
- Dynamic routes need `generateStaticParams` or should be avoided; prefer query params / client state (e.g. `/download?id=…`) or in-page dialogs.
- All data comes from Rust via `invoke()` and Tauri events.
- `tauri.conf.json`: `build.frontendDist: "../out"`, `build.devUrl: "http://localhost:3000"`, `beforeDevCommand: "pnpm dev"`, `beforeBuildCommand: "pnpm build"`.

---

## 2. Phases

### Phase 1: Monorepo + app shell
**Build**
- pnpm workspace, `packages/ui` with shadcn initialised (Tailwind v4, CSS variables, dark mode via `next-themes`), `packages/protocol`.
- `apps/desktop`: created with `npx shadcn@latest init --preset b3lV3g4LQ --template next` (see "Before you start"), then switched to static export and wired into Tauri v2. `packages/ui` and the extension reuse this preset's theme tokens.
- Custom window chrome: `decorations: false`, a shadcn-styled title bar with drag region and min/max/close buttons; remember window size/position (`window-state`).
- Main layout (IDM-like, but modern):
  - **Sidebar** (shadcn `Sidebar`): All, Downloading, Completed, Unfinished, Queued, plus categories (Video, Music, Documents, Compressed, Programs, Other).
  - **Toolbar**: Add URL, Resume, Pause, Stop, Delete, Start queue, Stop queue, Settings.
  - **Downloads table** (TanStack Table + shadcn `Table`): file icon, name, size, progress (`Progress`), speed, time left, status, date added. Sortable, multi-select, right-click context menu (`ContextMenu`).
  - Status bar: global speed, active count.
- Fake data for now from a Zustand store.
- Root `CLAUDE.md`.

**Accept when**: `pnpm tauri dev` opens the styled window; light/dark toggle works; table renders mock rows; `pnpm tauri build` produces an installer.

### Phase 2: Rust download engine (the core)
**Build** in `src-tauri/src/engine/`:
1. **Probe**: `HEAD` (fall back to `GET` with `Range: bytes=0-0` if HEAD is refused). Determine: final URL after redirects, total size, `Accept-Ranges`, `ETag`, `Last-Modified`, filename (from `Content-Disposition` → URL path → fallback), MIME type → category.
2. **Segmented download** when ranges are supported:
   - Default 8 connections (configurable 1–32).
   - Pre-allocate `<name>.mydm-part` with `set_len`; each segment writes at its offset (positional writes: `FileExt::write_at` on Unix, `seek_write` on Windows, wrapped in one helper).
   - **Dynamic segmentation (IDM-style)**: when a connection finishes, split the largest remaining segment in half and start a new connection on the second half, down to a minimum segment size (e.g. 1 MiB).
   - Single-connection streaming fallback when ranges aren't supported or size is unknown.
3. **Pause / resume / cancel**: per-download `CancellationToken`. Persist segment offsets to SQLite at most every 1 s and on pause. On resume, re-probe and verify `ETag`/`Last-Modified`/size; if changed, ask the user to restart.
4. **Resilience**: retries with exponential backoff + jitter per segment (configurable, default 5); handle 429/503 `Retry-After`; timeouts for connect and read idle.
5. **Speed limit**: global and per-download token buckets (`governor`).
6. **Custom request context**: each job may carry headers (`Referer`, `User-Agent`, `Cookie`, `Authorization`) from the extension. Store them encrypted-at-rest or in memory only (prefer memory + re-capture on resume; document the choice).
7. **Finish**: rename `.mydm-part` → final name, resolving collisions (`name (1).ext`); optional SHA-256; notification; "open file / open folder" actions.
8. **Progress events**: emit `download://progress` throttled to ~4/s per download with bytes done, speed (EMA-smoothed), ETA, per-segment state (for a segment bar in the details dialog).

**Tauri commands** (typed with `tauri-specta`): `probe_url`, `add_download`, `pause`, `resume`, `cancel`, `remove(delete_file: bool)`, `list_downloads`, `get_download`, `open_file`, `open_folder`, `set_speed_limit`.

**Accept when**: Rust unit + integration tests pass against the local fixture server (§4): multi-segment download is byte-identical to the source; pause/resume after app restart works; server without range support still downloads; a server that drops connections mid-stream recovers via retry; speed limit is within ±10%.

### Phase 3: Queue, persistence, desktop integration
**Build**
- SQLite schema (migrations): `downloads`, `segments`, `queues`, `queue_items`, `settings`, `history`.
- **Queues**: a default "Main queue" plus user queues; max concurrent downloads per queue; drag-to-reorder in the UI; **scheduler** (start/stop at times, days of week; optional "shut down / sleep when done" behind a confirmation setting).
- **New download dialog** (shadcn `Dialog`): URL, probed filename/size/type, save folder (`dialog` plugin), category, connection count, "start now / add to queue".
- **Download details dialog**: segment progress bar, headers used, retries, log tail.
- **Settings page** (`Tabs`): General (startup with OS, theme, default folder per category), Connections (count, retries, timeouts, speed limit), Browser integration (pairing, port, enabled file types/min size), Media (yt-dlp/ffmpeg paths, version, update button, preferred quality/container), Notifications.
- **System tray**: show/hide, pause all, resume all, global speed limit toggle, quit. Close-to-tray option.
- **Clipboard watcher** (opt-in): when a copied URL matches enabled file types, show a toast "Download <file>?".
- **Single instance**: second launch focuses the existing window and forwards any URL argument.
- Replace mock data with real data end to end.

**Accept when**: queued downloads respect concurrency; scheduler starts/stops a queue at a set time (test with a 1-minute schedule); state survives restart; tray and clipboard features work.

### Phase 4: Bridge server + extension v1 (direct files)
**Bridge (Rust, `bridge/`)**
- `axum` server on `127.0.0.1`, preferred port **47821**, fall back to the next free port in a small range; write the active port into settings.
- **Pairing**: the app shows a 6-digit code + generates a random 256-bit token. The extension popup asks for the code, calls `POST /pair` with it, receives the token, stores it in `storage.local`. All other endpoints require `Authorization: Bearer <token>`.
- Check the `Origin` header: allow only `chrome-extension://<id>` / `moz-extension://<id>` values recorded at pairing time. Reject everything else (prevents web pages from driving the app).
- Endpoints: `GET /health`, `POST /pair`, `POST /downloads` (url, filename hint, headers, page url, media kind), `GET /downloads/:id`, `POST /media/resolve` (phase 6).
- Rate-limit and size-limit request bodies.

**Extension (`apps/extension`, WXT, MV3)**
- Targets: Chrome MV3 and Firefox MV3 from one codebase.
- Permissions: `storage`, `contextMenus`, `downloads`, `webRequest`, `cookies`, host permissions `<all_urls>`. Justify each in the README (store reviewers ask).
- **Download interception (IDM's core trick)**: listen to `downloads.onCreated`; if the file type/size matches settings and the app is reachable, cancel the browser download and send it to the app (with cookies + referrer). If the app is not running, let the browser download proceed.
- Context menu: "Download with MyDM" on links, images, video, audio.
- Popup (shadcn-styled): connection status, pairing flow, recent captures, "pause interception" toggle.

**Accept when**: clicking a `.zip`/`.mp4` link in the browser hands it to the app with the right cookies (test on a fixture page that requires a cookie); with the app closed, the browser downloads normally; a request from a plain web page origin is rejected by the bridge.

### Phase 5: Extension v2 (the video widget)
**Content script**
- Detect `<video>` (and `<audio>`, optionally) elements, including ones added later: `MutationObserver` + checks inside same-origin iframes (`all_frames: true`).
- Render the widget with WXT `createShadowRootUi` so site CSS can't leak in. Use the shared `packages/ui` components and theme tokens.
  - **Tailwind-in-shadow-DOM gotchas**: inject the compiled CSS into the shadow root (`cssInjectionMode: 'ui'`); `rem` units follow the *page's* `<html>` font size, so convert to `px` for the widget (e.g. a PostCSS rem→px step) to stay consistent on every site; set `:host { all: initial }`.
- Widget behaviour (like IDM's floating panel):
  - A small pill ("⬇ Download video") anchored to the top-right of the video, appearing on hover/play, draggable, with a close (×) and "don't show on this site".
  - Clicking opens a compact `Popover`/menu listing detected streams: quality, format, size if known (e.g. "1080p MP4 · 412 MB", "720p", "Audio only").
  - Choosing one sends it to the app; the pill shows progress briefly, then "Sent to MyDM".
  - Reposition on scroll/resize/fullscreen; hide in fullscreen unless hovered.

**Service worker (media sniffing)**
- `webRequest.onBeforeSendHeaders` / `onResponseStarted` (non-blocking, which MV3 allows) on all URLs; flag media by `Content-Type` (`video/*`, `audio/*`, `application/vnd.apple.mpegurl`, `application/x-mpegURL`, `application/dash+xml`) and extension (`.mp4 .webm .mkv .m3u8 .mpd .mp3 .m4a`).
- Keep a per-tab, per-frame list of candidates with their request headers (Referer, Cookie, UA), size from `Content-Length`. Ignore small byte-range chunks of a file already seen; group HLS/DASH segments under their manifest.
- Persist the per-tab list to `storage.session` (MV3 service workers get killed; don't rely on globals).
- Link each `<video>` to its candidates: match `currentSrc` when it isn't `blob:`; otherwise use the manifests seen in that tab/frame.
- Clear a tab's list on navigation.

**Accept when**: on the fixture pages (direct MP4, HLS via hls.js, DASH via dash.js) the pill appears over the player, lists streams, and the app receives the correct URL + headers; the widget looks identical on a page with aggressive global CSS (fixture `hostile-css.html`).

### Phase 6: The hard parts (streaming media, sites, DRM, store policy)
**6a. Sidecars**
- Bundle `yt-dlp` and `ffmpeg` via `bundle.externalBin` (`binaries/yt-dlp-<target-triple>`, `binaries/ffmpeg-<target-triple>`); add a script `scripts/fetch-sidecars.(ts|ps1|sh)` that downloads the right binaries per platform **with pinned versions and SHA-256 checks**.
- Allow them in `capabilities/` (`shell:allow-execute` / `shell:allow-spawn` with `sidecar: true`, args restricted where practical).
- **ffmpeg licence**: use an **LGPL** build unless the project is GPL. Document this in `THIRD_PARTY_NOTICES.md` (yt-dlp is Unlicense).
- **Updating yt-dlp** (sites change constantly): Settings → "Update yt-dlp" downloads the latest release into the app-data directory (verify checksum), and the app prefers that copy over the bundled one. Never write into the install directory.

**6b. HLS / DASH pipeline**
- On a manifest URL, `POST /media/resolve` → Rust runs `yt-dlp -J --no-playlist` with the captured headers (`--add-header`, `--referer`, cookies via a temp Netscape cookie file deleted afterwards) to list formats. Return them to the widget/app as the quality menu.
- Download chosen format with yt-dlp: `--ffmpeg-location <sidecar>`, `-f <format_id>` (or `bv*+ba/b` for "best"), `--newline`, `--progress-template` with a JSON template → parse stdout into the same `download://progress` events as the native engine so the UI is unified.
- Pause = stop the process; resume = rerun (yt-dlp resumes `.part` files and fragments). Cancel cleans temp files.
- Output container: MP4 when codecs allow (`--merge-output-format mp4`), else MKV; optional "audio only → m4a/mp3" via ffmpeg.

**6c. Site support (YouTube etc.)**
- When the user clicks the widget on a page whose URL yt-dlp supports, resolve the **page URL** (not the sniffed blob/segments) with yt-dlp; it handles signature/n-parameter scrambling. Pass the browser's cookies for that site only when the user enables "use browser cookies for this site".
- Show a friendly error with "Update yt-dlp" when extraction fails (most failures are fixed by updating).

**6d. DRM detection (do not bypass)**
- Flag as DRM-protected when: an HLS manifest has `#EXT-X-KEY` with `METHOD=SAMPLE-AES`/`SAMPLE-AES-CTR` or a `KEYFORMAT` of Widevine/PlayReady/FairPlay; a DASH MPD has `<ContentProtection>` with a DRM scheme ID; the page uses EME (`navigator.requestMediaKeySystemAccess` was called / `video.mediaKeys` is set: detect from the content script via a small injected main-world script); or yt-dlp reports DRM.
- The widget then shows a disabled state: "DRM-protected: can't be downloaded". No workaround code, no hints.

**6e. Browser store policy**
- The Chrome Web Store rejects extensions that download from YouTube. Add a build flag `SITE_POLICY=store|full`:
  - `store` (Chrome Web Store build): the widget does not appear on YouTube domains.
  - `full` (Firefox AMO / self-distributed / developer mode): all sites.
- Document both builds and sideloading steps in `apps/extension/README.md`.

**Accept when**: fixture HLS and DASH streams download and merge into a playable MP4 (verify with `ffprobe` in tests); an AES-128-free fixture and a fake-DRM fixture manifest are classified correctly; quality menu lists ≥2 renditions for the fixture; progress parsing from yt-dlp is unit-tested with recorded output.

### Phase 7: Polish, packaging, CI
- Keyboard shortcuts (Ctrl+N add URL, Space pause/resume, Del remove), drag-and-drop URLs/links onto the window, empty states, skeletons, toasts for every user action, accessible focus states.
- Optional: "speed graph" in the details dialog using shadcn Charts.
- i18n-ready strings (simple dictionary; English only is fine).
- Auto-update for the app via `tauri-plugin-updater` (config stubbed; signing keys documented, not committed).
- GitHub Actions: lint + test (TS and Rust) on Windows, macOS and Linux; `tauri-action` builds installers; WXT builds `chrome-store`, `chrome-full`, `firefox` zips as artifacts.
- `README.md` with screenshots, install steps, pairing steps, troubleshooting (port in use, firewall, extension not connected).

**Accept when**: CI is green on all three OSes and produces installers + extension zips.

---

## 3. Shared protocol (`packages/protocol`)
Define once, use from extension and (mirrored) Rust. Validate with zod on the TS side and serde on the Rust side.

```ts
type MediaKind = 'file' | 'hls' | 'dash' | 'page';

interface CaptureRequest {
  url: string;              // file URL, manifest URL, or page URL (kind 'page')
  kind: MediaKind;
  pageUrl: string;
  pageTitle?: string;
  filenameHint?: string;
  headers: Record<string, string>; // Referer, User-Agent, Cookie (only when allowed)
  formatId?: string;        // chosen rendition from /media/resolve
}

interface MediaFormat {
  id: string; label: string;      // "1080p MP4"
  width?: number; height?: number;
  ext: string; vcodec?: string; acodec?: string;
  filesize?: number; audioOnly: boolean;
}

interface ResolveResponse { title: string; drm: boolean; formats: MediaFormat[]; }

interface ProgressEvent {
  id: string; status: 'queued'|'probing'|'downloading'|'merging'|'paused'|'completed'|'failed';
  bytesDone: number; bytesTotal?: number; speedBps: number; etaSec?: number;
  segments?: { start: number; end: number; done: number }[];
  error?: string;
}
```

---

## 4. Test fixtures (`test-fixtures/`)
A small local server (Node or Rust, your choice) started by tests, serving:
- `/file/big.bin` with range support; `/file/norange.bin` without; `/file/flaky.bin` that drops the connection at random points; `/file/slow.bin` throttled; `/file/cookie-required.bin` returning 403 without a cookie; `/file/changes.bin` whose ETag changes (resume must detect it).
- `/video/direct.html`: a page with an MP4 `<video>`.
- `/video/hls.html` (hls.js) and `/video/dash.html` (dash.js) with **locally generated** streams: create them in a setup script with ffmpeg from a synthetic test pattern (`-f lavfi -i testsrc`), 2–3 renditions. No copyrighted media in the repo.
- `/video/drm-fake.m3u8` and `/video/drm-fake.mpd` containing DRM markers (no real content) for classification tests.
- `/video/hostile-css.html`: a page with aggressive global CSS to prove the shadow-root widget is isolated.
- `/video/late-video.html`: inserts the `<video>` after 3 s (tests the MutationObserver).

---

## 5. Security checklist (verify before finishing)
- [ ] Bridge binds only to 127.0.0.1; token required; Origin allow-list enforced; body size limits.
- [ ] Tauri capabilities are least-privilege (no blanket `shell:allow-execute`; sidecars only).
- [ ] CSP set in `tauri.conf.json`; no remote scripts in the UI.
- [ ] Cookies/tokens never logged; temp cookie files deleted; headers held in memory unless the user opts into persisting them.
- [ ] Downloaded sidecars are checksum-verified.
- [ ] Filenames sanitised (no path traversal, reserved Windows names, over-long names).
- [ ] No DRM-circumvention code paths exist.

## 6. Legal note to include in the README
MyDM downloads content the user has the right to access. Respect copyright and each site's terms of service. DRM-protected content is not supported.

---

## 7. How to work through this
1. Read this whole file, then create `CLAUDE.md` and a task list mirroring the phases.
2. Implement one phase at a time; after each, run lint + tests, update `CHANGELOG.md`, commit.
3. Ask me before: changing the core stack, adding a paid/closed dependency, or anything that would ship a GPL component in a way that affects licensing.
4. At the end, give me a short report: what works, what's stubbed, known issues, and the exact commands to run the app and load the extension.
