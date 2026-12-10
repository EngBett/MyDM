# Changelog

All notable changes to MyDM. Format: [Keep a Changelog](https://keepachangelog.com/).

## [Unreleased]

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
