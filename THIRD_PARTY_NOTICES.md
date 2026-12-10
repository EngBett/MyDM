# Third-party notices

MyDM is distributed with, or depends on, the third-party software listed below. Each component keeps its own license.

## Bundled executables (sidecars)

These ship as separate programs next to the MyDM executable. MyDM runs them as child processes with fixed arguments and doesn't link against them. `scripts/fetch-sidecars.sh` downloads them and checks each one against a pinned SHA-256.

### yt-dlp

- Version: 2026.12.06 (pinned in `scripts/fetch-sidecars.sh`). The app can update itself to a newer release; downloads are checked against the release's `SHA2-256SUMS` and stored in the app-data folder.
- License: [The Unlicense](https://github.com/yt-dlp/yt-dlp/blob/master/LICENSE) (public domain).
- Source: https://github.com/yt-dlp/yt-dlp
- The PyInstaller builds include a Python runtime and other libraries under their own permissive licenses. See the `THIRD_PARTY_LICENSES.txt` in each yt-dlp release.

### FFmpeg

- Version: 9.1
- License: **GNU Lesser General Public License v2.1 or later** (LGPL-2.1+). MyDM ships **only** LGPL builds: none are configured with `--enable-gpl` or `--enable-nonfree`, and `fetch-sidecars.sh` checks `ffmpeg -buildconf` and stops if either flag is present.
- Windows / Linux builds: [BtbN/FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds) `lgpl` static builds, release `autobuild-2026-12-09-12-43`, build `ffmpeg-n9.1-16-gc287508b84`. The build scripts and the sources of every included library are linked from that repository.
- macOS build: compiled by `fetch-sidecars.sh` from the official source tarball `https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz` (SHA-256 `1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433`) with `--disable-gpl --disable-nonfree --disable-autodetect --enable-videotoolbox --enable-audiotoolbox --enable-zlib --enable-bzlib`.
- Source code: https://ffmpeg.org/download.html. On request we provide the exact source and build configuration for any FFmpeg binary we distributed, for at least three years after we distributed it.
- FFmpeg is a trademark of Fabrice Bellard, originator of the FFmpeg project.

LGPL compliance: FFmpeg is a separate executable in the application bundle, so users can replace it with their own build. Settings → Media → ffmpeg path also lets you point MyDM at any other ffmpeg.

The full LGPL-2.1 text is at https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html and in the FFmpeg source as `COPYING.LGPLv2.1`.

## Fonts

- **Source Sans 3** (Adobe), [SIL Open Font License 1.1](https://github.com/adobe-fonts/source-sans/blob/release/LICENSE.md), bundled in the desktop app and the extension through `@fontsource-variable/source-sans-3`.

## Libraries compiled into MyDM

The desktop app and the extension are built from open-source libraries under permissive licenses (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, MPL-2.0 for some Rust crates used unmodified). Main ones:

| Component | License |
|---|---|
| Tauri and its plugins | MIT OR Apache-2.0 |
| tokio, reqwest, axum, tower-http, hyper, rustls | MIT (rustls: Apache-2.0 OR ISC OR MIT) |
| sqlx / SQLite | MIT OR Apache-2.0 / Public domain |
| governor, serde, specta, tauri-specta | MIT (OR Apache-2.0) |
| React, Next.js | MIT |
| Radix UI, shadcn/ui components | MIT |
| TanStack Table, Zustand, sonner, recharts, zod | MIT |
| lucide-react | ISC |
| Tailwind CSS | MIT |
| WXT | MIT |

Full machine-generated lists:

```bash
cargo install cargo-about && cargo about generate about.hbs   # Rust crates
pnpm licenses list --prod                                     # npm packages
```

## Test-only (not distributed)

The fixture pages under `test-fixtures/static/pages` load **hls.js** (Apache-2.0) and **dash.js** (BSD-3-Clause) from jsDelivr for manual testing. Neither is part of the app or the extension.
