import type { NextConfig } from "next"

// Tauri serves static files: no server runtime, no image optimisation.
const nextConfig: NextConfig = {
  output: "export",
  images: { unoptimized: true },
  transpilePackages: ["@mydm/ui", "@mydm/protocol"],
  devIndicators: false,
}

export default nextConfig
