//! Streaming media (HLS/DASH/site pages) via the yt-dlp and ffmpeg sidecars,
//! plus DRM detection. **No DRM circumvention exists here**: DRM-protected media is
//! detected and refused.

pub mod drm;
pub mod tools;
pub mod update;
pub mod ytdlp;
