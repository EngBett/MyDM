# MyDM browser extension

Sends browser downloads and on-page videos to the MyDM desktop app. Chrome and Firefox, Manifest V3, built with [WXT](https://wxt.dev).

MyDM downloads content the user has the right to access. Respect copyright and each site's terms of service. DRM-protected content is not supported.

## Builds

| Build | Command | Output | Where it goes |
|---|---|---|---|
| Chrome, Web Store | `pnpm build:chrome-store` | `.output/mydm-<v>-chrome-store.zip` | Chrome Web Store. The video widget is hidden on YouTube domains (store policy). |
| Chrome, full | `pnpm build:chrome-full` | `.output/mydm-<v>-chrome-full.zip` | Self-distribution or developer mode. Widget on all sites. |
| Firefox | `pnpm build:firefox` | `.output/mydm-<v>-firefox-full.zip` | addons.mozilla.org or self-distribution. Widget on all sites. |

`pnpm build:all` (or `pnpm ext:build` from the repo root) builds all three. The only difference between the two Chrome builds is `WXT_SITE_POLICY` (`.env.store` / `.env.full`).

## Load it unpacked (sideload)

**Chrome / Edge / Brave**
1. `pnpm build:chrome-full` (or `pnpm dev` for live reload, which opens a browser with it loaded).
2. Open `chrome://extensions` and turn on **Developer mode**.
3. Click **Load unpacked** and pick `apps/extension/.output/chrome-mv3-full` (or `chrome-mv3-store`).

**Firefox (128+)**
1. `pnpm build:firefox`.
2. Open `about:debugging#/runtime/this-firefox`, click **Load Temporary Add-on…** and pick `apps/extension/.output/firefox-mv3-full/manifest.json`.
3. Firefox treats MV3 host permissions as optional: open the add-on's **Permissions** tab in `about:addons` and allow **Access your data for all websites**. Without it the extension can't see media requests or show the widget.

Temporary add-ons are removed when Firefox restarts. For a permanent install, sign the zip through AMO (it can be unlisted).

## Pairing

1. Start MyDM and open **Settings → Browser**. It shows a 6-digit code (valid for 5 minutes).
2. Click the MyDM toolbar icon and type the code.
3. The popup shows **Connected**. The token is kept in `storage.local`. MyDM stores only its hash and accepts it only from this extension's origin.

Unpair from the popup, or revoke it in MyDM (Settings → Browser).

## What it does

- **Download capture.** When a browser download matches MyDM's file types and minimum size (set in the app), the extension sends it to MyDM with its cookies, referrer and user agent. It cancels the browser's copy only after MyDM accepts it. If MyDM isn't running, isn't paired, or capture is paused from the popup, the browser downloads the file as usual.
- **Context menu.** "Download with MyDM" on links, images, video and audio.
- **Video widget.** Hover over or play a video to get a "Download video" pill at its top-right corner. It lists the qualities MyDM found and sends the one you pick. You can drag the pill, hide it for one video, or turn it off for a site ("Don't show on this site"). It runs in every frame, picks up videos added later, and stays visible in fullscreen players. The UI lives in a shadow root with px-based styles, so page CSS can't change it.
- **DRM.** A detection-only script watches for EME (`requestMediaKeySystemAccess` / `setMediaKeys`). If a page uses EME, or a manifest declares encryption, the widget shows "This video is DRM-protected and can't be downloaded". The extension never interferes with DRM.

## Permissions and why they're needed

| Permission | Why |
|---|---|
| `downloads` | See new browser downloads, and cancel or erase the browser's copy once MyDM has accepted it. |
| `webRequest` | Watch response headers (read-only, non-blocking) to find media files and HLS/DASH manifests the page loads, so the widget can offer them. |
| `cookies` | Send the site's cookies with a captured download so files behind a login still work. They are read only when you send something to MyDM, and they go only to the local app. |
| `contextMenus` | The "Download with MyDM" menu item. |
| `storage` | The pairing token, recent captures, the pause switch, sites where the widget is hidden, and per-tab media lists (`storage.session`, cleared when the tab navigates or closes). |
| host permission `<all_urls>` | Needed by `webRequest` and `cookies` on any site, and to run the widget content scripts on pages that have video. |

The extension talks only to `http://127.0.0.1:47821–47830`, the MyDM app on your own machine. It has no analytics, loads no remote code, and makes no other network requests.

## Testing locally

```bash
pnpm fixtures:media   # once: generates HLS/DASH/MP4 test media with ffmpeg
pnpm fixtures         # http://127.0.0.1:8787 → test pages for each widget scenario
pnpm --filter @mydm/extension test
```
