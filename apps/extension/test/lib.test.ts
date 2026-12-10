import { describe, expect, it } from "vitest"

import { extensionOf, shouldCapture } from "../lib/capture"
import { blockedByPolicy } from "../lib/site-policy"
import { candidatesForVideo, isSegment, mergeCandidate, toCandidate, type Candidate } from "../lib/sniff"

const rules = { enabled: true, extensions: ["zip", "mp4"], minSizeKib: 100 }

describe("capture rules", () => {
  it("matches extension and size", () => {
    expect(extensionOf({ url: "https://a.test/x/file.ZIP?x=1" })).toBe("zip")
    expect(shouldCapture({ url: "https://a.test/a.zip", fileSize: 1e6 }, rules)).toBe(true)
    expect(shouldCapture({ url: "https://a.test/a.zip", fileSize: 1000 }, rules)).toBe(false)
    expect(shouldCapture({ url: "https://a.test/a.zip", fileSize: -1 }, rules)).toBe(true)
    expect(shouldCapture({ url: "https://a.test/a.exe" }, rules)).toBe(false)
    expect(shouldCapture({ url: "blob:https://a.test/123", filename: "a.zip" }, rules)).toBe(false)
    expect(shouldCapture({ url: "https://a.test/a.zip" }, { ...rules, enabled: false })).toBe(false)
  })
})

describe("site policy", () => {
  it("blocks YouTube only in the store build", () => {
    expect(blockedByPolicy("www.youtube.com", "store")).toBe(true)
    expect(blockedByPolicy("m.youtube.com", "store")).toBe(true)
    expect(blockedByPolicy("youtu.be", "store")).toBe(true)
    expect(blockedByPolicy("notyoutube.com", "store")).toBe(false)
    expect(blockedByPolicy("www.youtube.com", "full")).toBe(false)
  })
})

describe("sniffing", () => {
  const resp = (url: string, ct?: string, len?: number, range?: string) =>
    toCandidate({ url, frameId: 0, contentType: ct, contentLength: len, contentRange: range, statusCode: 200 }, {}, 1)

  it("classifies media and ignores segments/small files", () => {
    expect(resp("https://a.test/master.m3u8", "application/vnd.apple.mpegurl")?.kind).toBe("hls")
    expect(resp("https://a.test/manifest.mpd")?.kind).toBe("dash")
    expect(resp("https://a.test/v.mp4", "video/mp4", 5e6)?.kind).toBe("file")
    expect(resp("https://a.test/seg-1.ts", "video/mp2t", 5e5)).toBeNull()
    expect(resp("https://a.test/chunk.m4s", "video/mp4", 5e5)).toBeNull()
    expect(resp("https://a.test/thumb.mp4", "video/mp4", 1000)).toBeNull()
    expect(resp("https://a.test/page.html", "text/html", 5e5)).toBeNull()
    expect(isSegment("https://cdn.test/v/segment_12.mp4")).toBe(true)
  })

  it("dedupes byte-range chunks and reads total size from Content-Range", () => {
    let list: Candidate[] = []
    list = mergeCandidate(list, resp("https://a.test/v.mp4", "video/mp4", 1024, "bytes 0-1023/52428800")!)
    list = mergeCandidate(list, resp("https://a.test/v.mp4", "video/mp4", 1024, "bytes 1024-2047/52428800")!)
    expect(list).toHaveLength(1)
    expect(list[0]!.size).toBe(52428800)
  })

  it("links a video to its candidates", () => {
    const list: Candidate[] = [
      { url: "https://a.test/master.m3u8", kind: "hls", frameId: 0, headers: {}, at: 1 },
      { url: "https://b.test/x.mp4", kind: "file", frameId: 3, headers: {}, at: 1 },
    ]
    expect(candidatesForVideo("blob:https://a.test/uuid", 0, list).map((c) => c.kind)).toEqual(["hls"])
    expect(candidatesForVideo("https://b.test/x.mp4", 3, list)[0]!.url).toBe("https://b.test/x.mp4")
    expect(candidatesForVideo("https://c.test/new.webm", 0, list)[0]!.url).toBe("https://c.test/new.webm")
  })
})
