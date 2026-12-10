# MyDM — My Download Manager

A fast, segmented download manager for Windows, macOS and Linux, with a browser extension for Chrome and Firefox that adds a **Download video** button to videos on web pages.

MyDM is free and open source under the [MIT License](LICENSE). The source is at [github.com/EngBett/MyDM](https://github.com/EngBett/MyDM).

![MyDM main window](docs/screenshots/main.png)

> **Legal note.** MyDM downloads content the user has the right to access. Respect copyright and each site's terms of service. DRM-protected content is not supported.

## Features

- **Segmented downloads**: up to 32 connections per file (8 by default), with IDM-style dynamic splitting so fast connections take over work from slow ones.
- **Pause and resume**, including after quitting the app. If the server's file changed (ETag, Last-Modified or size), MyDM says so instead of saving a corrupted file.
- **Retries** with backoff that honors `Retry-After`. Global and per-download speed limits.
- **Queues and scheduler**: start and stop times, weekdays, how many downloads run at once, and what to do when a queue finishes (nothing, sleep or shut down, after a 60-second warning you can cancel).
- **Categories**: Video, Music, Documents, Compressed, Programs and Other, each with its own save folder.
- **Video and streams**: HLS, DASH and supported video sites through the bundled [yt-dlp](https://github.com/yt-dlp/yt-dlp) and an LGPL [FFmpeg](https://ffmpeg.org), with a quality menu and audio-only options.
- **Browser extension**: catches browser downloads, adds "Download with MyDM" to the context menu, and shows a floating **Download video** button that works on any site and survives hostile page CSS.
- **Tray icon, clipboard watcher, notifications**, light and dark themes, and keyboard shortcuts (Ctrl/⌘+N add, Space pause/resume, Del remove, Ctrl/⌘+A select all).

| | |
|---|---|
| ![Add download](docs/screenshots/add-download.png) | ![Dark theme](docs/screenshots/main-dark.png) |
| ![Browser settings](docs/screenshots/settings-browser.png) | ![Video widget](docs/screenshots/widget.png) |
| ![Extension popup](docs/screenshots/popup.png) | ![DRM message](docs/screenshots/widget-drm.png) |

## Install

### App

Download the installer for your platform from [Releases](https://github.com/EngBett/MyDM/releases): `.dmg` (macOS), `.msi` or `-setup.exe` (Windows), `.AppImage`, `.deb` or `.rpm` (Linux).

- **macOS:** Unsigned builds are blocked by Gatekeeper the first time. Right-click MyDM.app, choose **Open**, then confirm.
- **Windows:** SmartScreen may warn about an unknown publisher. Choose **More info → Run anyway**.

### Browser extension

From the release page: `mydm-<version>-chrome-full.zip` (Chrome, Edge, Brave) or `mydm-<version>-firefox-full.zip`. See [apps/extension/README.md](apps/extension/README.md) for sideloading steps, the two Chrome builds, and why each permission is needed.

### Pairing the extension with the app

1. Start MyDM and open **Settings → Browser integration → Show pairing code**.
2. Click the MyDM icon in the browser toolbar and type the 6-digit code. The code expires after 5 minutes.
3. The popup shows **Connected**. Browser downloads of the file types listed in Settings now go to MyDM, and videos get the **Download video** button.

## Build from source

Prerequisites: Node 22+, pnpm 9 (`corepack enable`), Rust (installed automatically from `rust-toolchain.toml`), and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS. For media tests you also need `ffmpeg`, `ffprobe` and `yt-dlp` on PATH.

```bash
pnpm install
pnpm dev                 # run the desktop app (Tauri + Next.js, hot reload)
pnpm ext:dev             # run the extension in a fresh Chrome profile
pnpm --filter @mydm/desktop dev   # UI only, with mock data, at http://localhost:1430

pnpm test                # TypeScript (vitest) + Rust tests
pnpm lint                # eslint + clippy -D warnings
pnpm typecheck

pnpm build               # fetch sidecars (pinned, SHA-256-checked) and build installers
pnpm ext:build           # extension zips: chrome-store, chrome-full, firefox
```

Installers end up in `target/release/bundle/`. The extension zips end up in `apps/extension/.output/`.

`pnpm build` runs [`scripts/fetch-sidecars.sh`](scripts/fetch-sidecars.sh) first. It downloads yt-dlp and an LGPL FFmpeg for the current platform and checks each against a pinned SHA-256. On macOS it compiles FFmpeg from source, which takes a few minutes the first time. To build without bundled sidecars, use `pnpm build:nosidecars`; MyDM then uses `yt-dlp`/`ffmpeg` from PATH or Settings → Media.

### Testing against local fixtures

```bash
pnpm fixtures:media      # generate synthetic HLS/DASH/MP4 test media with ffmpeg (once)
pnpm fixtures            # http://127.0.0.1:8787: test files and widget test pages
pnpm --filter @mydm/extension e2e   # widget smoke test in Chrome for Testing (needs the two above + build:chrome-full)
```

### Auto-update (maintainers)

The app includes `tauri-plugin-updater`. The config in `apps/desktop/src-tauri/tauri.conf.json` is a stub: placeholder endpoint and public key, with `createUpdaterArtifacts: false`. To turn it on:

1. Generate a key pair: `pnpm tauri signer generate -w ~/.tauri/mydm.key`. **Never commit the private key.**
2. Put the public key in `plugins.updater.pubkey` and set `endpoints` to your update JSON, for example `https://github.com/EngBett/MyDM/releases/latest/download/latest.json`.
3. Set `bundle.createUpdaterArtifacts` to `true`.
4. Add the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` repository secrets. The release workflow passes them to `tauri-action`, which signs the artifacts and uploads `latest.json`.

### Releases

Push a tag like `v0.2.0`. The [release workflow](.github/workflows/release.yml) builds installers for macOS (Apple Silicon and Intel), Windows and Linux, attaches the three extension zips, and creates a **draft** GitHub release. Code signing and notarization need your own certificates; add them as secrets (see the comments in the workflow).

## Troubleshooting

**The extension says "MyDM isn't running" but the app is open.**
- The app listens on `127.0.0.1:47821`. If that port is busy it tries the next 9 ports, and the extension scans the same range. The port in use is shown in **Settings → Browser integration** and in the status bar.
- If all 10 ports are taken, free one or change **Preferred port**.
- Check that **Enable browser integration** is on.

**Port already in use.** Find the process with `lsof -i :47821` (macOS/Linux) or `netstat -ano | findstr 47821` (Windows), or pick another preferred port.

**Firewall prompts.** MyDM listens only on the loopback address `127.0.0.1`, so it isn't reachable from your network. If a firewall asks anyway, allowing local connections is enough. Nothing has to be opened to the outside.

**Extension not connected / "Pairing was revoked".** Pair again: the code is in Settings → Browser integration. "Unpair all browsers" in the app revokes every paired browser.

**Firefox shows no button on videos.** Firefox treats MV3 host permissions as optional. In `about:addons` → MyDM → Permissions, allow access to all websites.

**No button on YouTube in Chrome.** That's the Chrome Web Store build, which follows store policy. The `chrome-full` build, the Firefox build, and pasting the link into **Add URL** all work.

**A video site stopped working.** Settings → Media → **Update yt-dlp** downloads the latest release (checksum-verified) without reinstalling MyDM.

**"This video is DRM-protected and can't be downloaded."** That is intended. MyDM doesn't support DRM-protected content.

**A resumed download failed with "the file on the server changed".** The server now serves a different file. Open the download's details and choose **Restart download**.

## Privacy and security

- The bridge to the extension binds only to `127.0.0.1`, requires a pairing token (stored hashed), and accepts requests only from the paired extension's origin. Web pages can't talk to it.
- Cookies and authorization headers from the browser are kept **in memory only**, used for that download, and never logged. After a restart you need to send the download from the browser again.
- The app's webview has no shell access. yt-dlp and FFmpeg run from Rust with fixed arguments.
- No telemetry or analytics.

## Contributing

MyDM is open source and contributions are welcome. Open an issue to report a bug or suggest a feature, or send a pull request. Before submitting, run `pnpm lint` and `pnpm test`, and add a line to [CHANGELOG.md](CHANGELOG.md). [CLAUDE.md](CLAUDE.md) describes the architecture and conventions.

## License

MyDM is released under the [MIT License](LICENSE). Bundled third-party components keep their own licenses: FFmpeg is LGPL-2.1+ and yt-dlp is Unlicense. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Project layout

See [CLAUDE.md](CLAUDE.md) for the architecture, [BUILD_SPEC.md](BUILD_SPEC.md) for the full specification, [CHANGELOG.md](CHANGELOG.md) for history, and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for licenses (FFmpeg is LGPL, yt-dlp is Unlicense).
