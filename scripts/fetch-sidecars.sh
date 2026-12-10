#!/usr/bin/env bash
# Fetches the yt-dlp and ffmpeg sidecars bundled with MyDM into apps/desktop/src-tauri/binaries/
# using Tauri's naming (<name>-<target-triple>[.exe]). Every download is checked against a
# SHA-256 pinned below, and the script stops on any mismatch.
#
#   yt-dlp  — Unlicense, official release binaries.
#   ffmpeg  — LGPL-2.1+ builds only (no --enable-gpl / --enable-nonfree):
#             Windows/Linux: BtbN/FFmpeg-Builds "lgpl" static builds (pinned dated autobuild).
#             macOS: no LGPL prebuilt exists, so it's compiled from the pinned source tarball
#             with --disable-gpl --disable-nonfree (VideoToolbox/AudioToolbox, native AAC).
#
# Usage: scripts/fetch-sidecars.sh [target-triple]   (default: rustc host triple; FORCE=1 refetches)
# Bump: change the versions below and paste the new checksums from the projects' release pages
# (yt-dlp: SHA2-256SUMS; BtbN: checksums.sha256; ffmpeg source: hash the tarball yourself).
# BtbN prunes old autobuilds after a while, so expect to bump FFMPEG_BTBN_TAG when a fetch 404s.
set -euo pipefail

YTDLP_VERSION="2026.12.06"
ytdlp_sha() { # (bash 3.2 on macOS has no associative arrays)
  case "$1" in
    yt-dlp_macos)         echo 4cc85940e10e5d7f8705d1461dba87fda6d9f703fc3ea3de978349c4492c1417 ;;
    yt-dlp.exe)           echo ac8abef21e2c2a6a341cff7969b05497aad40390b22beb5ab1bd1cdcf8792df5 ;;
    yt-dlp_linux)         echo babeaad74de6d6457ea026b3934fff8de57e0d65a353d93895957af07c427046 ;;
    yt-dlp_linux_aarch64) echo 08f4e51c5b8ed97db1a9ee4b0a30d4865472223f8ebb8684dc343f726e2cac31 ;;
  esac
}

FFMPEG_BTBN_TAG="autobuild-2026-12-09-12-43"
FFMPEG_BTBN_BUILD="ffmpeg-n9.1-16-gc287508b84"
ffmpeg_sha() {
  case "$1" in
    win64)      echo f3b13075fe36650a7c82bce4ca5a2c7f96cb1932dc84f149a89ffe16bbd5f7b9 ;;
    linux64)    echo 5ef2d6d6895e84f8008e271cf1bc2f267a344ef39cc524850e620207dd10936f ;;
    linuxarm64) echo 39a4af8a6121cdd8164788c6c01567044ea484746905509dccc9e09995a69418 ;;
  esac
}
FFMPEG_SRC_VERSION="9.1"
FFMPEG_SRC_SHA=1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/apps/desktop/src-tauri/binaries"
TRIPLE="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$OUT"
EXT=""; [[ "$TRIPLE" == *windows* ]] && EXT=.exe
if [[ -z "${FORCE:-}" && -x "$OUT/yt-dlp-$TRIPLE$EXT" && -x "$OUT/ffmpeg-$TRIPLE$EXT" ]]; then
  echo "✓ sidecars for $TRIPLE already present (FORCE=1 to refetch)"
  exit 0
fi

sha256() { if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi; }

fetch() { # url dest expected-sha
  echo "↓ $1"
  curl -fsSL --retry 3 -o "$2" "$1"
  local got; got="$(sha256 "$2")"
  if [[ "$got" != "$3" ]]; then
    echo "✗ checksum mismatch for $(basename "$2"): expected $3, got $got" >&2
    exit 1
  fi
  echo "  sha256 ok"
}

EXE=""
case "$TRIPLE" in
  *-apple-darwin)               YT=yt-dlp_macos;          FF=src ;;
  x86_64-pc-windows-*)          YT=yt-dlp.exe;            FF=win64; EXE=.exe ;;
  x86_64-unknown-linux-gnu)     YT=yt-dlp_linux;          FF=linux64 ;;
  aarch64-unknown-linux-gnu)    YT=yt-dlp_linux_aarch64;  FF=linuxarm64 ;;
  *) echo "unsupported target $TRIPLE" >&2; exit 1 ;;
esac

# --- yt-dlp ---------------------------------------------------------------------------------
fetch "https://github.com/yt-dlp/yt-dlp/releases/download/$YTDLP_VERSION/$YT" "$WORK/$YT" "$(ytdlp_sha "$YT")"
install -m 755 "$WORK/$YT" "$OUT/yt-dlp-$TRIPLE$EXE"

# --- ffmpeg (LGPL) ----------------------------------------------------------------------------
if [[ "$FF" == src ]]; then
  # Universal macOS build isn't needed: Tauri bundles one triple per build.
  case "$TRIPLE" in aarch64-*) ARCH=arm64 ;; *) ARCH=x86_64 ;; esac
  fetch "https://ffmpeg.org/releases/ffmpeg-$FFMPEG_SRC_VERSION.tar.xz" "$WORK/ffmpeg.tar.xz" "$FFMPEG_SRC_SHA"
  tar -xJf "$WORK/ffmpeg.tar.xz" -C "$WORK"
  pushd "$WORK/ffmpeg-$FFMPEG_SRC_VERSION" >/dev/null
  echo "⚙ building LGPL ffmpeg $FFMPEG_SRC_VERSION for $ARCH (a few minutes)…"
  ./configure --arch="$ARCH" --target-os=darwin --enable-cross-compile \
    --extra-cflags="-arch $ARCH -mmacosx-version-min=11.0" --extra-ldflags="-arch $ARCH -mmacosx-version-min=11.0" \
    --disable-gpl --disable-nonfree --disable-debug --disable-doc --disable-ffplay --disable-ffprobe \
    --disable-autodetect --enable-videotoolbox --enable-audiotoolbox --enable-zlib --enable-bzlib >/dev/null
  make -j"$(sysctl -n hw.ncpu)" ffmpeg >/dev/null
  install -m 755 ffmpeg "$OUT/ffmpeg-$TRIPLE"
  popd >/dev/null
else
  if [[ "$FF" == win64 ]]; then ARCHIVE="$FFMPEG_BTBN_BUILD-$FF-lgpl-9.1.zip"; else ARCHIVE="$FFMPEG_BTBN_BUILD-$FF-lgpl-9.1.tar.xz"; fi
  fetch "https://github.com/BtbN/FFmpeg-Builds/releases/download/$FFMPEG_BTBN_TAG/$ARCHIVE" "$WORK/$ARCHIVE" "$(ffmpeg_sha "$FF")"
  if [[ "$ARCHIVE" == *.zip ]]; then unzip -q "$WORK/$ARCHIVE" -d "$WORK"; else tar -xJf "$WORK/$ARCHIVE" -C "$WORK"; fi
  install -m 755 "$WORK/${ARCHIVE%.zip}"/bin/ffmpeg$EXE "$OUT/ffmpeg-$TRIPLE$EXE" 2>/dev/null \
    || install -m 755 "$WORK/${ARCHIVE%.tar.xz}"/bin/ffmpeg$EXE "$OUT/ffmpeg-$TRIPLE$EXE"
fi

# Refuse to ship a GPL/nonfree build by accident.
if [[ "$EXE" == "" || "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* ]]; then
  CONF="$("$OUT/ffmpeg-$TRIPLE$EXE" -hide_banner -buildconf 2>/dev/null || true)"
  if grep -qE -- "--enable-(gpl|nonfree)" <<<"$CONF"; then
    echo "✗ ffmpeg was built with --enable-gpl/--enable-nonfree; refusing" >&2
    rm -f "$OUT/ffmpeg-$TRIPLE$EXE"
    exit 1
  fi
fi

echo "✓ sidecars for $TRIPLE in apps/desktop/src-tauri/binaries/"
ls -l "$OUT"
