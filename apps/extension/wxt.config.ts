import { defineConfig } from "wxt"

// SITE_POLICY (from .env.<mode>): "store" hides the widget on YouTube (Chrome Web Store
// policy); "full" allows all sites (Firefox AMO, self-distributed, developer mode).
export default defineConfig({
  modules: ["@wxt-dev/module-react"],
  manifestVersion: 3,
  zip: {
    artifactTemplate: "mydm-{{version}}-{{browser}}-{{mode}}.zip",
  },
  manifest: ({ browser }) => ({
    name: "MyDM",
    description: "Send downloads and videos to MyDM — My Download Manager.",
    permissions: ["storage", "contextMenus", "downloads", "webRequest", "cookies"],
    host_permissions: ["<all_urls>"],
    icons: { 16: "icon/16.png", 32: "icon/32.png", 48: "icon/48.png", 128: "icon/128.png" },
    web_accessible_resources: [{ resources: ["fonts/*"], matches: ["<all_urls>"] }],
    ...(browser === "firefox"
      ? {
          browser_specific_settings: {
            gecko: { id: "mydm@mydm.app", strict_min_version: "128.0" },
          },
        }
      : {}),
  }),
  vite: () => ({
    resolve: { dedupe: ["react", "react-dom"] },
  }),
})
