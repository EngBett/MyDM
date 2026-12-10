#!/usr/bin/env bash
# Generates small synthetic test media (ffmpeg testsrc) into static/video/media/ (gitignored):
#   sample.mp4                      direct progressive file
#   hls/master.m3u8                 HLS, 2 renditions (360p, 240p) + audio muxed
#   dash/manifest.mpd               DASH, 2 video representations + 1 audio
# Usage: bash test-fixtures/scripts/generate-media.sh [seconds]
set -euo pipefail
cd "$(dirname "$0")/.."
DUR="${1:-12}"
OUT=static/video/media
command -v ffmpeg >/dev/null || { echo "ffmpeg not found on PATH" >&2; exit 1; }
rm -rf "$OUT" && mkdir -p "$OUT/hls" "$OUT/dash"

SRC=(-f lavfi -i "testsrc2=size=640x360:rate=25:duration=${DUR}" -f lavfi -i "sine=frequency=440:sample_rate=44100:duration=${DUR}")
ENC=(-c:v libx264 -preset veryfast -profile:v main -pix_fmt yuv420p -g 50 -keyint_min 50 -sc_threshold 0 -c:a aac -b:a 96k)
Q=(-hide_banner -loglevel error -y)

echo "→ sample.mp4"
ffmpeg "${Q[@]}" "${SRC[@]}" "${ENC[@]}" -b:v 600k -movflags +faststart "$OUT/sample.mp4"

echo "→ HLS (2 renditions)"
ffmpeg "${Q[@]}" "${SRC[@]}" \
  -filter_complex "[0:v]split=2[a][b];[a]scale=640:360[v0];[b]scale=426:240[v1]" \
  -map "[v0]" -map 1:a -map "[v1]" -map 1:a "${ENC[@]}" \
  -b:v:0 700k -b:v:1 300k \
  -f hls -hls_time 2 -hls_playlist_type vod -hls_segment_filename "$OUT/hls/v%v/seg%03d.ts" \
  -master_pl_name master.m3u8 -var_stream_map "v:0,a:0,name:360p v:1,a:1,name:240p" \
  "$OUT/hls/v%v/index.m3u8"

echo "→ DASH (2 video representations + audio)"
ffmpeg "${Q[@]}" "${SRC[@]}" \
  -filter_complex "[0:v]split=2[a][b];[a]scale=640:360[v0];[b]scale=426:240[v1]" \
  -map "[v0]" -map "[v1]" -map 1:a "${ENC[@]}" \
  -b:v:0 700k -b:v:1 300k \
  -f dash -seg_duration 2 -use_template 1 -use_timeline 0 -adaptation_sets "id=0,streams=v id=1,streams=a" \
  "$OUT/dash/manifest.mpd"

echo "✓ media in test-fixtures/$OUT"
